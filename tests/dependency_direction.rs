//! The rules and data of the game do not depend on how the game is shown,
//! heard, stored or put together (`specification/CODE-STRUCTURE.md`, Dependency
//! direction). This test checks the source: no other area under `src/` names
//! one of the areas of [`OUTER`], in its tests neither. As no area outside the
//! list names one inside it, none reaches one through another area either.
//!
//! A new area is held to this from its first line; one that shows, plays or
//! stores the game joins the list.

use std::fs;
use std::path::{Path, PathBuf};

/// The areas that show the game, make it heard, store it, send it to other
/// computers or put it together.
const OUTER: [&str; 17] = [
    "app",
    "debug_worldgen",
    "frame_rate",
    "glass",
    "hud",
    "menu",
    "mods",
    "multiplayer",
    "protocol",
    "render",
    "save",
    "server",
    "settings",
    "sound",
    "storage",
    "text",
    "theme",
];

/// What is at the top of `src/` and is no area.
const NO_AREA: [&str; 3] = ["bin", "lib", "main"];

fn rust_files(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

/// A word or a sign of the source, with the number of its line.
type Token = (usize, String);

/// Where the string that starts at `at` with a quote ends: the place after its
/// closing quote.
fn after_string(chars: &[char], mut at: usize) -> usize {
    at += 1;
    while at < chars.len() && chars[at] != '"' {
        at += if chars[at] == '\\' { 2 } else { 1 };
    }
    at + 1
}

/// Where the raw string whose `r` is at `at` ends, if there is one.
fn after_raw_string(chars: &[char], at: usize) -> Option<usize> {
    let hashes = chars[at + 1..].iter().take_while(|c| **c == '#').count();
    let open = at + 1 + hashes;
    if chars.get(open) != Some(&'"') {
        return None;
    }
    let mut end = open + 1;
    while end < chars.len() {
        let closes = chars[end] == '"'
            && chars[end + 1..].iter().take_while(|c| **c == '#').count() >= hashes;
        if closes {
            break;
        }
        end += 1;
    }
    Some(end + 1 + hashes)
}

/// The words and signs of `source`, without its comments and its text in
/// quotes.
fn tokens(source: &str) -> Vec<Token> {
    let chars: Vec<char> = source.chars().collect();
    let next_is = |at: usize, c: char| chars.get(at + 1) == Some(&c);
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut found = Vec::new();
    let mut line = 1;
    let mut at = 0;
    while at < chars.len() {
        let start = at;
        match chars[at] {
            '/' if next_is(at, '/') => {
                while at < chars.len() && chars[at] != '\n' {
                    at += 1;
                }
            }
            '/' if next_is(at, '*') => {
                let mut open = 1;
                at += 2;
                while at < chars.len() && open > 0 {
                    if chars[at] == '*' && next_is(at, '/') {
                        open -= 1;
                        at += 2;
                    } else if chars[at] == '/' && next_is(at, '*') {
                        open += 1;
                        at += 2;
                    } else {
                        at += 1;
                    }
                }
            }
            '"' => at = after_string(&chars, at),
            '\'' if next_is(at, '\\') => {
                at += 3;
                while at < chars.len() && chars[at] != '\'' {
                    at += 1;
                }
                at += 1;
            }
            '\'' if chars.get(at + 2) == Some(&'\'') => at += 3,
            'r' if after_raw_string(&chars, at).is_some() => {
                at = after_raw_string(&chars, at).unwrap_or(chars.len());
            }
            c if is_word(c) => {
                while at < chars.len() && is_word(chars[at]) {
                    at += 1;
                }
                found.push((line, chars[start..at].iter().collect()));
            }
            ':' if next_is(at, ':') => {
                at += 2;
                found.push((line, "::".to_owned()));
            }
            c => {
                at += 1;
                if !c.is_whitespace() {
                    found.push((line, c.to_string()));
                }
            }
        }
        at = at.min(chars.len());
        line += chars[start..at].iter().filter(|c| **c == '\n').count();
    }
    found
}

/// The modules of the library root that `source` names, each with the number
/// of its line. `depth` is how many modules below the root the file is: a path
/// of that many `super` leads to the root too.
fn named_from_the_root(source: &str, depth: usize) -> Vec<Token> {
    let tokens = tokens(source);
    let word = |at: usize| tokens.get(at).map_or("", |(_, word)| word.as_str());
    let mut named = Vec::new();
    let mut at = 0;
    while at < tokens.len() {
        // The place after a path to the root and its `::`.
        let mut after = at;
        if word(at) == "crate" && word(at + 1) == "::" {
            after = at + 2;
        } else {
            while word(after) == "super" && word(after + 1) == "::" {
                after += 2;
            }
            if (after - at) / 2 < depth {
                after = at;
            }
        }
        if after == at {
            at += 1;
            continue;
        }
        at = after;
        if word(at) != "{" {
            named.extend(tokens.get(at).cloned());
            continue;
        }
        let mut open = 0;
        loop {
            match word(at) {
                "{" => open += 1,
                "}" => open -= 1,
                "" => break,
                _ if open == 1 && matches!(word(at - 1), "{" | ",") => {
                    named.push(tokens[at].clone());
                }
                _ => {}
            }
            at += 1;
            if open == 0 {
                break;
            }
        }
    }
    named
}

/// The area of the file `path`, given from `src/`, and how many modules below
/// the root it is.
fn area_and_depth(path: &Path) -> (String, usize) {
    let mut parts: Vec<String> = path
        .with_extension("")
        .iter()
        .map(|part| part.to_string_lossy().into_owned())
        .collect();
    parts.retain(|part| part != "mod");
    (parts.first().cloned().unwrap_or_default(), parts.len())
}

#[test]
fn the_rules_name_no_area_that_shows_plays_or_stores_the_game() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    files.sort();

    let mut areas = Vec::new();
    let mut wrong = Vec::new();
    for file in &files {
        let path = file.strip_prefix(&src).unwrap_or(file);
        let (area, depth) = area_and_depth(path);
        areas.push(area.clone());
        if OUTER.contains(&area.as_str()) || NO_AREA.contains(&area.as_str()) {
            continue;
        }
        let source = fs::read_to_string(file).unwrap_or_default();
        for (line, name) in named_from_the_root(&source, depth) {
            if OUTER.contains(&name.as_str()) {
                wrong.push(format!("src/{}:{line} names `{name}`", path.display()));
            }
        }
    }

    assert!(
        wrong.is_empty(),
        "the rules of the game must not depend on how it is shown, heard, stored or put \
         together; let the outer area use the rule instead:\n{}",
        wrong.join("\n")
    );
    for outer in OUTER {
        assert!(
            areas.iter().any(|area| area == outer),
            "`{outer}` is no area of src/ any more; take it off the list"
        );
    }
}

#[test]
fn every_way_to_name_an_area_is_found() {
    let source = r##"
        use crate::sound::play;
        use crate::{hud::{slots, menu}, blocks::shape, render};
        // use crate::text;
        /* crate::text /* nested */ crate::text */
        const QUOTE: char = '"';
        const TEXT: &str = "crate::text \" crate::text";
        const RAW: &str = r#"crate::text " crate::text"#;
        fn act<'a>(it: &'a str) { super::super::save::store(it) }
        use super::theme;
    "##;
    let found: Vec<(usize, String)> = named_from_the_root(source, 2);
    let found: Vec<(usize, &str)> = found.iter().map(|(l, n)| (*l, n.as_str())).collect();
    assert_eq!(
        found,
        [
            (2, "sound"),
            (3, "hud"),
            (3, "blocks"),
            (3, "render"),
            (9, "save"),
        ]
    );
}

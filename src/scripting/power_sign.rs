//! Finds the sign `^` in a script (issue #1248). It raises to a power with the arithmetic of the
//! system, whose last digits differ from one computer to another, and nothing can take its place
//! while a script runs. So a script that uses it is refused before it runs.

use mlua::{Function, Lua, MultiValue, Value};

use super::measured::LONGEST_SOURCE;

/// Why the script `source`, which the compiler accepts, is refused: it uses `^`.
pub(super) fn refusal(source: &str) -> Option<String> {
    let line = first_line_with_it(source.as_bytes())?;
    Some(format!(
        "line {line}: the sign ^ is not available, because its result differs from one computer \
         to another; use math.pow(base, exponent)"
    ))
}

/// Makes `loadstring` of `lua` refuse a text that uses the sign as well.
pub(super) fn refuse_in_loadstring(lua: &Lua) -> mlua::Result<()> {
    let load: Function = lua.globals().get("loadstring")?;
    let checked = lua.create_function(move |_, (text, name): (String, Option<String>)| {
        if text.len() > LONGEST_SOURCE {
            let message = format!("loadstring takes at most {LONGEST_SOURCE} bytes");
            return Err(mlua::Error::runtime(message));
        }
        let loaded: MultiValue = load.call((text.as_str(), name))?;
        match (loaded.front(), refusal(&text)) {
            (Some(Value::Function(_)), Some(refusal)) => Err(mlua::Error::runtime(refusal)),
            _ => Ok(loaded),
        }
    })?;
    lua.globals().set("loadstring", checked)
}

/// The line, counted from 1, of the first `^` in `source` that is not in a text or a comment.
/// `source` has no error of grammar, so every text and comment in it ends.
fn first_line_with_it(source: &[u8]) -> Option<usize> {
    // For each text in back quotes around this place: how many braces are open in its `{...}`.
    let mut inside: Vec<usize> = Vec::new();
    let mut at = 0;
    while let Some(&byte) = source.get(at) {
        let rest = source.get(at..).unwrap_or_default();
        at += match byte {
            b'^' => {
                let before = source.get(..at).unwrap_or_default();
                return Some(1 + before.iter().filter(|&&byte| byte == b'\n').count());
            }
            b'"' | b'\'' => 1 + length_to(rest.get(1..), &[byte]),
            b'[' => long_text(rest).unwrap_or(1),
            b'-' if rest.starts_with(b"--") => {
                let comment = rest.get(2..).unwrap_or_default();
                2 + long_text(comment).unwrap_or_else(|| {
                    let end = comment.iter().position(|&byte| byte == b'\n');
                    end.unwrap_or(comment.len())
                })
            }
            b'`' => back_quotes(rest, &mut inside),
            b'{' => {
                if let Some(open) = inside.last_mut() {
                    *open += 1;
                }
                1
            }
            b'}' => match inside.last_mut() {
                // The end of a `{...}`: the text in back quotes goes on.
                Some(0) => {
                    inside.pop();
                    back_quotes(rest, &mut inside)
                }
                Some(open) => {
                    *open -= 1;
                    1
                }
                None => 1,
            },
            _ => 1,
        };
    }
    None
}

/// The length of a piece of a text in back quotes, from the sign before it to the one after it:
/// the back quote that ends the text, or a `{`, which is noted in `inside`.
fn back_quotes(rest: &[u8], inside: &mut Vec<usize>) -> usize {
    let length = 1 + length_to(rest.get(1..), b"`{");
    if rest.get(length - 1) == Some(&b'{') {
        inside.push(0);
    }
    length
}

/// How far it is in `text` to the first of `ends`, with it. A backslash takes away the meaning of
/// the sign after it.
fn length_to(text: Option<&[u8]>, ends: &[u8]) -> usize {
    let text = text.unwrap_or_default();
    let mut at = 0;
    while let Some(byte) = text.get(at) {
        at += if *byte == b'\\' { 2 } else { 1 };
        if ends.contains(byte) {
            break;
        }
    }
    at
}

/// The length of the text in long brackets, `[[...]]` or `[=[...]=]`, that `rest` starts with.
fn long_text(rest: &[u8]) -> Option<usize> {
    let after = rest.strip_prefix(b"[")?;
    let signs = after.iter().take_while(|&&byte| byte == b'=').count();
    if after.get(signs) != Some(&b'[') {
        return None;
    }
    let mut end = vec![b'='; signs + 2];
    end[0] = b']';
    end[signs + 1] = b']';
    let start = signs + 2;
    let text = rest.get(start..).unwrap_or_default();
    let length = text.windows(end.len()).position(|part| part == end);
    Some(length.map_or(rest.len(), |length| start + length + end.len()))
}

#[cfg(test)]
mod tests {
    use super::first_line_with_it;
    use crate::scripting::Script;

    /// Pieces of a script, each with the line of its `^`, if it uses it.
    const PIECES: [(&str, Option<usize>); 20] = [
        ("a = 2 ^ 3", Some(1)),
        ("a = 1\na ^= 2", Some(2)),
        ("a = { `{ { 2 ^ 3 } }` }", Some(1)),
        ("a = `^ {`{ 1 } ^`} ^ { a^2 }`", Some(1)),
        ("a = \"\\\"\" .. 2^2", Some(1)),
        ("a = t[t[1]^2]", Some(1)),
        ("a = [==[ ]] ]=] ]==] .. 2^2", Some(1)),
        ("a = 5 - -2^2", Some(1)),
        ("--[[ ^\n ]] a = 2^2", Some(2)),
        ("a = '\\\\' .. 2^2", Some(1)),
        ("a = \"^\" .. '^'", None),
        ("a = '\\'^' .. \"\\\"^\"", None),
        ("a = '\\\n^'", None),
        ("a = [[ ^ \" ]]", None),
        ("a = [=[ ]] ^ ]=]", None),
        ("-- it's ^", None),
        ("--[==[ ]] ^\n ^ ]==]", None),
        ("a = `^ \\` ^ \\{ ^ {'^'} ^`", None),
        ("a = `\\u{5E} ^ {t[1]} ^ { {} } ^`", None),
        ("a = { 1, { 2 } }", None),
    ];

    #[test]
    fn the_sign_is_found_where_it_raises_to_a_power_and_nowhere_else() {
        // Issue #1248: a sign inside a text or a comment is no reason to refuse a script.
        let lua = mlua::Lua::new();
        for (first, in_first) in PIECES {
            for (second, in_second) in PIECES {
                let source = format!("{first}\n{second}\n");
                let compiled = lua.load(&source).into_function();
                assert!(compiled.is_ok(), "the pieces are right scripts: {source}");
                let lines = 1 + first.matches('\n').count();
                let expected = in_first.or(in_second.map(|line| lines + line));
                assert_eq!(first_line_with_it(source.as_bytes()), expected, "{source}");
            }
        }
    }

    #[test]
    fn a_script_cannot_reach_the_sign_through_other_code_it_loads() {
        // Issue #1248: no script can use the sign.
        let text = "assert(loadstring('return 2 ^ 3'))";
        assert!(Script::load("sly", text).is_err(), "a text was loaded");
        let harmless = "text = '^' assert(loadstring('text = text .. 2'))() assert(text == '^2')";
        assert_eq!(Script::load("honest", harmless).err(), None);
    }

    #[test]
    fn a_script_cannot_run_a_file_by_giving_a_text_the_name_of_the_file_next_to_it() {
        // Issue #1248: no script can use the sign; AGENTS.md rule 35: a mod is untrusted.
        let folder = std::env::temp_dir().join(format!("wanderlands-sly-{}", std::process::id()));
        let written = std::fs::create_dir_all(&folder)
            .and_then(|()| std::fs::write(folder.join("near.lua"), "return 1"))
            .and_then(|()| std::fs::write(folder.join("other.lua"), "return 2 ^ 3"));
        let near = folder.join("near").display().to_string().replace('\\', "/");
        let source = format!("assert(loadstring(\"return require('./other')\", '@{near}'))()");
        let loaded = Script::load("sly", &source).err();
        let _ = std::fs::remove_dir_all(&folder);
        assert!(written.is_ok(), "the files can be written");
        assert!(loaded.is_some(), "the file was run");
    }

    #[test]
    fn a_script_that_is_already_compiled_is_refused() {
        // Issue #1248: the sign cannot be found in it.
        let compiled = mlua::chunk::Compiler::new().compile("return 2 ^ 3");
        let compiled = compiled.unwrap_or_default();
        // The compiled form of so short a script is a text as well, as a mod file must be.
        let refused = String::from_utf8(compiled).map(|it| Script::load("compiled", &it).is_err());
        assert_eq!(refused, Ok(true));
    }
}

//! The fonts in `assets/fonts/` (issue #232, `TOOLS.md`, Fonts): each font
//! file has its licence text, `OFL.txt`, in the same directory (`AGENTS.md`
//! rule 21), and for now only fonts for the Latin set are there.

use std::fs;
use std::path::{Path, PathBuf};

/// File extensions of font files (`TOOLS.md`, Fonts: the release's TTF or OTF,
/// and the other formats a font release ships).
const FONT_EXTENSIONS: [&str; 5] = ["ttf", "otf", "ttc", "woff", "woff2"];

fn font_files(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            font_files(&path, found);
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| FONT_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
        {
            found.push(path);
        }
    }
}

fn fonts() -> Vec<PathBuf> {
    let mut found = Vec::new();
    font_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fonts"),
        &mut found,
    );
    found
}

#[test]
fn every_font_has_its_licence_text_beside_it() {
    let fonts = fonts();
    assert!(!fonts.is_empty(), "the interface font is in assets/fonts");
    for font in fonts {
        let licence = font.with_file_name("OFL.txt");
        let text = fs::read_to_string(&licence).unwrap_or_default();
        assert!(
            text.contains("SIL OPEN FONT LICENSE Version 1.1"),
            "{} has the OFL-1.1 text beside it in {}",
            font.display(),
            licence.display()
        );
    }
}

#[test]
fn only_the_latin_set_is_added() {
    let fonts = fonts();
    assert!(!fonts.is_empty(), "the interface font is in assets/fonts");
    for font in fonts {
        let name = font
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default();
        assert!(
            name.ends_with("-latin"),
            "{} is not a Latin set; fonts for other languages come later",
            font.display()
        );
    }
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(name: &str) -> String {
    fs::read_to_string(root().join(name)).unwrap_or_default()
}

/// The paths under `assets/fonts/` a document names, for example
/// `assets/fonts/ark-pixel-12px/<file>.otf` or the folder `assets/fonts/ark-pixel-12px/`.
/// A pattern with a placeholder (`assets/fonts/<name>/<file>.ttf`) names nothing.
fn named_paths(text: &str) -> Vec<String> {
    const PREFIX: &str = "assets/fonts/";
    text.match_indices(PREFIX)
        .map(|(start, _)| {
            text[start..]
                .split(|c: char| !(c.is_ascii_alphanumeric() || "-_./<>".contains(c)))
                .next()
                .unwrap_or_default()
                .trim_end_matches('.')
                .to_string()
        })
        .filter(|path| !path.contains('<'))
        .collect()
}

/// The font files a document names in full. A folder alone is not a named file.
fn named_font_paths(text: &str) -> Vec<String> {
    named_paths(text)
        .into_iter()
        .filter(|path| {
            Path::new(path)
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| FONT_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
        })
        .collect()
}

/// The font folders a document names, each with its trailing `/`.
fn named_font_folders(text: &str) -> Vec<String> {
    named_paths(text)
        .into_iter()
        .filter(|path| path.ends_with('/'))
        .collect()
}

#[test]
fn every_font_is_named_in_the_attribution_by_its_path() {
    let attribution = read("ATTRIBUTION.md");
    let named = named_font_paths(&attribution);
    for font in fonts() {
        let relative = font
            .strip_prefix(root())
            .unwrap_or(&font)
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        assert!(
            named.contains(&relative),
            "{relative} has no line naming its path in ATTRIBUTION.md (AGENTS.md rule 21)"
        );
    }
}

#[test]
fn the_font_files_the_documents_name_exist() {
    let mut count = 0;
    for document in ["TOOLS.md", "WORK.md", "ATTRIBUTION.md"] {
        for path in named_font_paths(&read(document)) {
            count += 1;
            assert!(
                root().join(&path).is_file(),
                "{document} names {path}, which is not in the repository"
            );
        }
    }
    assert!(count > 0, "the documents name the interface font's file");
}

#[test]
fn the_work_list_names_the_folder_of_every_font() {
    let folders = named_font_folders(&read("WORK.md"));
    assert!(
        !folders.is_empty(),
        "WORK.md names the interface font's folder"
    );
    for folder in &folders {
        let mut found = Vec::new();
        font_files(&root().join(folder), &mut found);
        assert!(
            !found.is_empty(),
            "WORK.md names {folder}, which holds no font file"
        );
    }
    for font in fonts() {
        let relative = font
            .parent()
            .and_then(|dir| dir.strip_prefix(root()).ok())
            .map(|dir| {
                format!(
                    "{}/",
                    dir.to_string_lossy()
                        .replace(std::path::MAIN_SEPARATOR, "/")
                )
            })
            .unwrap_or_default();
        assert!(
            folders.contains(&relative),
            "{relative} holds {} but WORK.md does not name that folder",
            font.display()
        );
    }
}

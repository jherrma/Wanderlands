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

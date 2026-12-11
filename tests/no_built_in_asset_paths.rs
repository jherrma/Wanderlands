//! Nothing in the game names a built-in asset file directly (`AGENTS.md`
//! rule 48; issue #11, first acceptance point). Every asset is found by its
//! logical name through the asset lookup, whose tables of built-in assets are
//! the one place that names their files. This test checks the source: no other
//! file under `src/` names a file in `assets/`, embeds a file or has the
//! extension of an asset format.

use std::fs;
use std::path::{Path, PathBuf};

/// The one file allowed to name built-in asset files.
const LOOKUP: &str = "assets/built_in.rs";

/// Ways code can name or embed an asset file: a path into `assets/`, an
/// embedded file, or a file extension of a format the game loads (`TOOLS.md`:
/// PNG, glTF/GLB, OGG/WAV, SVG, TTF/OTF fonts, JPEG, WGSL shaders). Extensions
/// are matched in lower case anywhere in a line, so `.GLB`, `.glb#Scene0` and
/// `fonts/x/y.ttf` are caught as well as a plain `.png"`.
const FILE_NAMES: [&str; 14] = [
    "assets/",
    "include_bytes!",
    "include_str!",
    ".png",
    ".gltf",
    ".glb",
    ".ogg",
    ".wav",
    ".svg",
    ".ttf",
    ".otf",
    ".jpg",
    ".jpeg",
    ".wgsl",
];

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

#[test]
fn no_code_but_the_lookup_names_an_asset_file() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    assert!(
        files.iter().any(|file| file.ends_with(LOOKUP)),
        "the asset lookup is src/{LOOKUP}"
    );

    for file in files.iter().filter(|file| !file.ends_with(LOOKUP)) {
        let source = fs::read_to_string(file).unwrap_or_default();
        for (number, text) in source.lines().enumerate() {
            let line = text.to_lowercase();
            if line.trim_start().starts_with("//") {
                continue;
            }
            for name in FILE_NAMES {
                assert!(
                    !line.contains(name),
                    "{}:{} has {name:?}; load the asset by its logical name instead",
                    file.display(),
                    number + 1
                );
            }
        }
    }
}

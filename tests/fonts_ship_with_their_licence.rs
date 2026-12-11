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

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    let pair = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes([pair[0], pair[1]]))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16_at(bytes, at)?) << 16 | u32::from(u16_at(bytes, at + 2)?))
}

/// The family names a font file gives itself: name 1 of its `name` table, as
/// the OpenType specification lays the file out. Ark ships one build per set
/// (`TOOLS.md`, Fonts), and that name, not the file name, says which set the
/// file holds.
fn family_names(bytes: &[u8]) -> Vec<String> {
    let mut names = Vec::new();
    let tables = u16_at(bytes, 4).unwrap_or(0);
    let name_table = (0..usize::from(tables)).find_map(|i| {
        let record = 12 + 16 * i;
        if bytes.get(record..record + 4)? == b"name" {
            usize::try_from(u32_at(bytes, record + 8)?).ok()
        } else {
            None
        }
    });
    let Some(table) = name_table else {
        return names;
    };
    let (Some(count), Some(strings)) = (u16_at(bytes, table + 2), u16_at(bytes, table + 4)) else {
        return names;
    };
    for i in 0..usize::from(count) {
        let record = table + 6 + 12 * i;
        let (Some(platform), Some(name_id), Some(length), Some(offset)) = (
            u16_at(bytes, record),
            u16_at(bytes, record + 6),
            u16_at(bytes, record + 8),
            u16_at(bytes, record + 10),
        ) else {
            continue;
        };
        let start = table + usize::from(strings) + usize::from(offset);
        let Some(raw) = bytes.get(start..start + usize::from(length)) else {
            continue;
        };
        if name_id != 1 {
            continue;
        }
        names.push(match platform {
            // Unicode and Windows names: UTF-16, big-endian.
            0 | 3 => String::from_utf16_lossy(
                &raw.as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| u16::from_be_bytes(*pair))
                    .collect::<Vec<_>>(),
            ),
            // Macintosh names: one byte per character.
            _ => raw.iter().map(|&byte| char::from(byte)).collect(),
        });
    }
    names
}

/// Why a font file is not the Latin set, if it is not: both its file name and
/// every family name it gives itself must end in the set's name, `latin`.
fn not_the_latin_set(path: &Path, bytes: &[u8]) -> Option<String> {
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    if !stem.ends_with("-latin") {
        return Some(format!("{} is not named as the Latin set", path.display()));
    }
    let names = family_names(bytes);
    if names.is_empty()
        || !names
            .iter()
            .all(|name| name.split_whitespace().last() == Some("latin"))
    {
        return Some(format!(
            "{} calls itself {names:?}, which is not the Latin set",
            path.display()
        ));
    }
    None
}

#[test]
fn only_the_latin_set_is_added() {
    let fonts = fonts();
    assert!(!fonts.is_empty(), "the interface font is in assets/fonts");
    for font in fonts {
        let bytes = fs::read(&font).unwrap_or_default();
        assert_eq!(
            not_the_latin_set(&font, &bytes),
            None,
            "fonts for other languages come later"
        );
    }
}

/// `bytes` with every `from` replaced by `to`, which has the same length, so
/// the file keeps its layout.
fn replaced(bytes: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let mut out = bytes.to_vec();
    let mut at = 0;
    while at + from.len() <= out.len() {
        if &out[at..at + from.len()] == from {
            out[at..at + from.len()].copy_from_slice(to);
            at += from.len();
        } else {
            at += 1;
        }
    }
    out
}

fn utf16(text: &[u8]) -> Vec<u8> {
    text.iter().flat_map(|&byte| [0, byte]).collect()
}

#[test]
fn a_font_of_another_set_under_the_latin_file_name_is_found_out() {
    // The shipped font, made to call itself Ark's simplified Chinese build
    // (`zh_cn`, as long as `latin`), and kept under the Latin file name.
    let font = fonts().into_iter().next().unwrap_or_default();
    let shipped = fs::read(&font).unwrap_or_default();
    let other_set = replaced(
        &replaced(&shipped, b"latin", b"zh_cn"),
        &utf16(b"latin"),
        &utf16(b"zh_cn"),
    );
    assert!(
        !family_names(&other_set).is_empty(),
        "the copy still has its family names"
    );
    assert!(
        not_the_latin_set(&font, &other_set).is_some(),
        "{} holding another set passes as the Latin set",
        font.display()
    );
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

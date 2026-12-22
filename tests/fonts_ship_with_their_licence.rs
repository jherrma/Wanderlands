//! The fonts in `assets/fonts/` (issue #232, `TOOLS.md`, Fonts): each font
//! file has its licence text, `OFL.txt`, in the same directory (`AGENTS.md`
//! rule 21), and for now only fonts for the Latin set and the two typefaces of the
//! interface are there.

use std::fs;
use std::path::{Path, PathBuf};

/// File extensions of font files (`TOOLS.md`, Fonts: the release's TTF or OTF,
/// and the other formats a font release ships). Each of them needs its
/// licence and attribution.
const FONT_EXTENSIONS: [&str; 6] = ["ttf", "otf", "ttc", "otc", "woff", "woff2"];

/// File extensions of the font files the game loads, which the Latin set check
/// reads. `TOOLS.md`, Fonts: the game loads outline TTF or OTF files, and its
/// font lookup also reads font collections (`ttc`, `otc`). WOFF and WOFF2 are
/// compressed: the game cannot load them and `family_names` cannot read them.
const LOADED_FONT_EXTENSIONS: [&str; 4] = ["ttf", "otf", "ttc", "otc"];

/// The fonts of `fonts` the Latin set check reads: only the kinds the game
/// loads, not the compressed ones.
fn fonts_the_latin_check_reads(fonts: Vec<PathBuf>) -> Vec<PathBuf> {
    fonts
        .into_iter()
        .filter(|font| has_extension(font, &LOADED_FONT_EXTENSIONS))
        .collect()
}

/// Whether `path` has one of `extensions`, in any case.
fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| extensions.contains(&ext.to_lowercase().as_str()))
}

fn font_files(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            font_files(&path, found);
        } else if has_extension(&path, &FONT_EXTENSIONS) {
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
    Some(u32::from(u16_at(bytes, at)?) << 16 | u32::from(u16_at(bytes, at.checked_add(2)?)?))
}

/// Where each font of a file starts: a font collection (`ttcf`) lists its
/// fonts' offsets after its count, a single font starts at 0 (OpenType
/// specification, Font collections). A collection whose list is cut off has
/// no readable fonts.
fn face_offsets(bytes: &[u8]) -> Vec<usize> {
    if !bytes.starts_with(b"ttcf") {
        return vec![0];
    }
    let Some(count) = u32_at(bytes, 8) else {
        return Vec::new();
    };
    (0..count)
        .map(|face| {
            let entry = usize::try_from(face)
                .ok()?
                .checked_mul(4)?
                .checked_add(12)?;
            usize::try_from(u32_at(bytes, entry)?).ok()
        })
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

/// The family names a font file gives itself, from every font in it: name 1
/// of each font's `name` table, as the OpenType specification lays the file
/// out. Ark ships one build per set (`TOOLS.md`, Fonts), and that name, not
/// the file name, says which set the file holds.
fn family_names(bytes: &[u8]) -> Vec<String> {
    face_offsets(bytes)
        .into_iter()
        .flat_map(|start| face_family_names(bytes, start))
        .collect()
}

/// The family names of the font whose table directory starts at `start`.
fn face_family_names(bytes: &[u8], start: usize) -> Vec<String> {
    let mut names = Vec::new();
    let tables = start
        .checked_add(4)
        .and_then(|at| u16_at(bytes, at))
        .unwrap_or(0);
    let name_table = (0..usize::from(tables)).find_map(|i| {
        let record = start.checked_add(12)?.checked_add(16 * i)?;
        if bytes.get(record..record.checked_add(4)?)? == b"name" {
            usize::try_from(u32_at(bytes, record.checked_add(8)?)?).ok()
        } else {
            None
        }
    });
    let Some(table) = name_table else {
        return names;
    };
    let (Some(count), Some(strings)) = (
        table.checked_add(2).and_then(|at| u16_at(bytes, at)),
        table.checked_add(4).and_then(|at| u16_at(bytes, at)),
    ) else {
        return names;
    };
    for i in 0..usize::from(count) {
        let Some(record) = table.checked_add(6 + 12 * i) else {
            continue;
        };
        let (Some(platform), Some(name_id), Some(length), Some(offset)) = (
            u16_at(bytes, record),
            record.checked_add(6).and_then(|at| u16_at(bytes, at)),
            record.checked_add(8).and_then(|at| u16_at(bytes, at)),
            record.checked_add(10).and_then(|at| u16_at(bytes, at)),
        ) else {
            continue;
        };
        let Some(text) = table.checked_add(usize::from(strings) + usize::from(offset)) else {
            continue;
        };
        let Some(raw) = text
            .checked_add(usize::from(length))
            .and_then(|end| bytes.get(text..end))
        else {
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

/// The two typefaces of the interface (`TOOLS.md`, Fonts), by the family name
/// their files give themselves. They ship as one build for every script, so
/// they have no Latin set.
const INTERFACE_FAMILIES: [&str; 2] = ["Inter Variable", "Liberation Mono"];

/// Whether every font in a file belongs to a typeface of the interface.
fn is_an_interface_typeface(bytes: &[u8]) -> bool {
    let names = family_names(bytes);
    !names.is_empty()
        && names
            .iter()
            .all(|name| INTERFACE_FAMILIES.contains(&name.as_str()))
}

#[test]
fn only_the_interface_typefaces_and_the_latin_set_are_added() {
    let fonts = fonts_the_latin_check_reads(fonts());
    assert!(!fonts.is_empty(), "the interface font is in assets/fonts");
    for font in fonts {
        let bytes = fs::read(&font).unwrap_or_default();
        if is_an_interface_typeface(&bytes) {
            continue;
        }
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

/// A shipped single font (a TTF or OTF file that is not a collection) and its
/// bytes, whatever order the directory lists the fonts in and whatever other
/// kinds ship beside it.
fn single_font() -> (PathBuf, Vec<u8>) {
    let mut singles: Vec<_> = fonts()
        .into_iter()
        .filter(|font| has_extension(font, &["ttf", "otf"]))
        .map(|font| {
            let bytes = fs::read(&font).unwrap_or_default();
            (font, bytes)
        })
        .filter(|(_, bytes)| !bytes.starts_with(b"ttcf"))
        .collect();
    singles.sort();
    assert!(!singles.is_empty(), "a single TTF or OTF font is shipped");
    singles.swap_remove(0)
}

#[test]
fn a_font_of_another_set_under_the_latin_file_name_is_found_out() {
    // The shipped font, made to call itself Ark's simplified Chinese build
    // (`zh_cn`, as long as `latin`), and kept under the Latin file name.
    let (font, shipped) = single_font();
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

/// `font`, a single font, as a font collection of that one font: a 16 byte
/// header (`ttcf`, version 1.0, one font, which starts at 16) in front of it,
/// and every table offset in the font's table directory moved up by 16 to
/// keep pointing at the same bytes (OpenType specification, Font collections).
fn collection_of(font: &[u8]) -> Vec<u8> {
    const HEADER: u32 = 16;
    let mut out = b"ttcf".to_vec();
    for field in [0x0001_0000, 1, HEADER] {
        out.extend_from_slice(&u32::to_be_bytes(field));
    }
    out.extend_from_slice(font);
    let tables = usize::from(u16_at(font, 4).unwrap_or(0));
    for i in 0..tables {
        let at = usize::try_from(HEADER).unwrap_or(0) + 12 + 16 * i + 8;
        let moved = u32_at(&out, at).unwrap_or(0) + HEADER;
        out[at..at + 4].copy_from_slice(&moved.to_be_bytes());
    }
    out
}

#[test]
fn a_latin_font_in_a_collection_passes_as_the_latin_set() {
    let (font, shipped) = single_font();
    let collection = collection_of(&shipped);
    assert_eq!(
        family_names(&collection),
        family_names(&shipped),
        "the collection holds the one font, so it gives the same family names"
    );
    let path = font.with_extension("ttc");
    assert_eq!(
        not_the_latin_set(&path, &collection),
        None,
        "{} holds the Latin font and is named as the Latin set",
        path.display()
    );
}

#[test]
fn a_font_of_another_set_in_a_collection_is_found_out() {
    let (font, shipped) = single_font();
    let other_set = replaced(
        &replaced(&collection_of(&shipped), b"latin", b"zh_cn"),
        &utf16(b"latin"),
        &utf16(b"zh_cn"),
    );
    let path = font.with_extension("ttc");
    assert!(
        !family_names(&other_set).is_empty(),
        "the copy still has its family names"
    );
    let found = not_the_latin_set(&path, &other_set);
    assert!(
        found
            .as_ref()
            .is_some_and(|why| why.contains(&path.display().to_string())),
        "{} holding another set is found out and the failure names the file, got {found:?}",
        path.display()
    );
}

#[test]
fn the_latin_check_reads_the_kinds_the_game_loads_and_not_the_compressed_ones() {
    let kinds = ["otf", "ttf", "ttc", "otc", "TTF", "woff", "woff2", "WOFF2"];
    let shipped: Vec<PathBuf> = kinds
        .iter()
        .map(|kind| PathBuf::from(format!("ark-pixel-12px-proportional-latin.{kind}")))
        .collect();
    assert_eq!(
        fonts_the_latin_check_reads(shipped.clone()),
        shipped[..5],
        "the loaded kinds are read, in any case, and the compressed ones are not"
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
        .filter(|path| has_extension(Path::new(path), &FONT_EXTENSIONS))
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

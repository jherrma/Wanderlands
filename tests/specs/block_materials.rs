//! Every block kind sounds like the material the table in
//! `game-mechanics/SOUND.md` (Block materials) gives it. The table is read
//! from the spec, so a change of the spec without the code, or of the code
//! without the spec, fails here.

use std::fs;
use std::path::Path;

use wanderlands::blocks::material::{Material, material};

/// The rows of the Block materials table: the material's name and its block
/// kinds, as written.
fn table() -> Vec<(String, Vec<String>)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("game-mechanics/SOUND.md");
    let Ok(text) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    text.lines()
        .skip_while(|line| *line != "## Block materials")
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .filter(|line| line.starts_with("| ") && !line.starts_with("| Material "))
        .filter_map(|line| {
            let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
            let [name, kinds] = cells[..] else {
                return None;
            };
            let kinds = kinds
                .split(", ")
                // The flower kinds are named in FLOWERS.md, not here; the
                // unit tests of the material check them.
                .filter(|kind| !kind.starts_with("every flower kind"))
                .map(str::to_owned)
                .collect();
            Some((name.to_owned(), kinds))
        })
        .collect()
}

/// The material the table names, `None` for the material None.
fn named(name: &str) -> Option<Material> {
    Material::ALL
        .into_iter()
        .find(|material| material.key() == name.to_lowercase())
}

#[test]
fn the_table_names_every_material_once_and_the_material_none() {
    let mut names: Vec<String> = table().into_iter().map(|(name, _)| name).collect();
    names.sort_unstable();
    let mut expected: Vec<String> = Material::ALL
        .iter()
        .map(|material| material.key().to_owned())
        .chain(["none".to_owned()])
        .collect();
    expected.sort_unstable();
    let names: Vec<String> = names.iter().map(|name| name.to_lowercase()).collect();
    assert_eq!(names, expected, "the rows of SOUND.md, Block materials");
}

#[test]
fn every_block_kind_sounds_like_its_material_in_the_spec() {
    for (name, kinds) in table() {
        for kind in kinds {
            // Water and lava are fluids; every other kind is a block (game-mechanics/BLOCKS.md, Ids).
            let id_kind = if matches!(kind.as_str(), "water" | "lava") {
                "fluid"
            } else {
                "block"
            };
            let id = format!("wanderlands:{id_kind}:{kind}");
            assert_eq!(material(&id), named(&name), "{id}");
        }
    }
}

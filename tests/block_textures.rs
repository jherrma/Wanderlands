//! Every texture a block kind names is a built-in asset of 16 by 16 pixels
//! (`game-mechanics/ART-STYLE.md`), found by its logical name as the game
//! finds it. The block kinds own their texture names; the pictures belong to
//! the assets, so these checks sit outside both.

use std::collections::HashSet;

use wanderlands::assets::built_in::BuiltIn;
use wanderlands::assets::lookup::AssetSource;
use wanderlands::blocks::def::{BLOCKS, Face};
use wanderlands::blocks::kinds::furnace::Furnace;
use wanderlands::blocks::kinds::leaves::Leaves;
use wanderlands::blocks::kinds::stairs::Stairs;
use wanderlands::blocks::kinds::stone::STONE_BLOCKS;
use wanderlands::blocks::kinds::wood::{WoodBlock, WoodKind};
use wanderlands::blocks::tree_type::TreeType;

/// Width and height from a PNG's header chunk.
fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    if png.get(..8)? != b"\x89PNG\r\n\x1a\n" || png.get(12..16)? != b"IHDR" {
        return None;
    }
    let word = |at: usize| png.get(at..at + 4)?.try_into().ok().map(u32::from_be_bytes);
    Some((word(16)?, word(20)?))
}

fn assert_16_by_16(name: &str) {
    let png = BuiltIn.bytes(name).unwrap_or_default();
    assert_eq!(png_size(png), Some((16, 16)), "{name} is a 16 by 16 PNG");
}

#[test]
fn every_named_texture_of_the_block_table_is_16_by_16() {
    for def in BLOCKS {
        for face in [Face::Top, Face::Bottom, Face::Side] {
            if let Some(name) = def.face_texture(face) {
                assert_16_by_16(name);
            }
        }
    }
}

#[test]
fn stone_cobblestone_and_every_ore_have_a_16_by_16_texture() {
    // Each texture is found by its logical name, `namespace:block/name`.
    for def in STONE_BLOCKS {
        assert_16_by_16(&def.id.replacen(':', ":block/", 1));
    }
}

#[test]
fn every_furnace_face_has_a_16_by_16_texture() {
    let cold = Furnace::default();
    let burning = Furnace {
        burning: true,
        ..Furnace::default()
    };
    for name in [
        cold.side_texture(),
        cold.front_texture(),
        burning.front_texture(),
    ] {
        assert_16_by_16(name);
    }
}

#[test]
fn a_burning_furnace_front_is_its_own_picture() {
    let cold = Furnace::default();
    let burning = Furnace {
        burning: true,
        ..Furnace::default()
    };
    assert_ne!(
        BuiltIn.bytes(cold.front_texture()),
        BuiltIn.bytes(burning.front_texture()),
        "the lit front is its own picture"
    );
}

#[test]
fn every_log_and_planks_texture_is_16_by_16() {
    // game-mechanics/ART-STYLE.md: 16 by 16 pixels per block face.
    for block in WoodBlock::all() {
        assert_16_by_16(block.texture());
    }
}

#[test]
fn the_leaves_of_each_tree_type_are_their_own_16_by_16_picture() {
    // specification/BLOCKS.md: each looks like its tree.
    let mut pictures = HashSet::new();
    for leaves in Leaves::all() {
        let name = leaves.texture();
        assert_16_by_16(name);
        let bytes = BuiltIn.bytes(name).unwrap_or_default();
        assert!(pictures.insert(bytes), "{name} looks like another");
    }
}

#[test]
fn the_planks_texture_of_wooden_stairs_is_a_built_in_asset() {
    for tree in TreeType::ALL {
        let planks = WoodBlock {
            kind: WoodKind::Planks,
            tree,
        }
        .texture();
        assert_eq!(Stairs::Wooden(tree).texture(), Some(planks));
        assert!(
            BuiltIn.bytes(planks).is_some(),
            "{planks} is a built-in asset"
        );
    }
}

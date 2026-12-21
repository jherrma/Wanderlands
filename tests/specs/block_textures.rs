//! Every texture a block kind names is a built-in asset of 16 by 16 pixels
//! (`game-mechanics/ART-STYLE.md`), found by its logical name as the game
//! finds it. The block kinds own their texture names; the pictures belong to
//! the assets, so these checks sit outside both.

use std::collections::HashSet;

use wanderlands::assets::built_in::BuiltIn;
use wanderlands::assets::lookup::{AssetLookup, AssetSource};
use wanderlands::blocks::def::{Face, blocks};
use wanderlands::blocks::kinds::glass;
use wanderlands::blocks::kinds::leaves::Leaves;
use wanderlands::blocks::kinds::plants::Plant;
use wanderlands::blocks::kinds::torch;
use wanderlands::blocks::times::BREAK_STAGES;
use wanderlands::render::cracks::crack_texture;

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
    for def in blocks() {
        for face in [Face::Top, Face::Bottom, Face::Side] {
            if let Some(name) = def.face_texture(face) {
                assert_16_by_16(name);
            }
        }
    }
}

/// The alpha of every pixel of a texture, as the game decodes it (RGBA, 8
/// bits a channel).
fn alpha_of(name: &str) -> Vec<u8> {
    let image = AssetLookup::default().texture(name);
    let data = image.data.unwrap_or_default();
    assert_eq!(data.len(), 16 * 16 * 4, "{name} decodes to 16 by 16 RGBA");
    data.chunks(4).map(|pixel| pixel[3]).collect()
}

#[test]
fn the_leaves_of_each_tree_type_have_gaps_the_view_passes_through() {
    // specification/BLOCKS.md: leaves are transparent in part, so sight
    // passes through them in part (Block properties, Transparent). The
    // gaps are fully clear and the leaf pixels fully covered, so the block
    // is drawn cut out, and most of the face is leaf.
    for leaves in Leaves::all() {
        let name = leaves.texture();
        let alpha = alpha_of(name);
        let clear = alpha.iter().filter(|&&a| a == 0).count();
        assert!(clear > 0, "{name} has gaps");
        assert!(clear < alpha.len() / 2, "{name} is mostly leaf");
        assert!(
            alpha.iter().all(|&a| a == 0 || a == 255),
            "{name}: every pixel is either a gap or leaf, none half clear"
        );
    }
}

#[test]
fn the_glass_is_clear_inside_so_the_view_passes_through() {
    // specification/BLOCKS.md, Glass block: transparent, light and sight
    // pass through it. The inside is fully clear and drawn cut out, so
    // there are no half clear pixels.
    let alpha = alpha_of(glass::TEXTURE);
    let inside = |x: usize, y: usize| alpha[y * 16 + x];
    assert_eq!(inside(8, 8), 0, "the middle of the glass is clear");
    let clear = alpha.iter().filter(|&&a| a == 0).count();
    assert!(clear > alpha.len() / 2, "the glass is mostly clear");
    assert!(
        alpha.iter().all(|&a| a == 0 || a == 255),
        "every pixel is either clear or covered, none half clear"
    );
}

#[test]
fn every_plant_is_its_own_16_by_16_picture_drawn_cut_out() {
    // game-mechanics/BLOCKS.md, Blocks: plants: two crossed pictures with
    // clear parts, through which the blocks behind show; each kind its own
    // look (specification/BLOCKS.md, Plants).
    let mut pictures = HashSet::new();
    for plant in Plant::ALL {
        let name = plant.texture();
        assert_16_by_16(name);
        let alpha = alpha_of(name);
        let clear = alpha.iter().filter(|&&a| a == 0).count();
        assert!(clear > alpha.len() / 4, "{name} is mostly clear");
        assert!(clear < alpha.len(), "{name} shows a plant");
        assert!(
            alpha.iter().all(|&a| a == 0 || a == 255),
            "{name}: every pixel is clear or covered, none half clear"
        );
        assert!(
            pictures.insert(BuiltIn.bytes(name).unwrap_or_default()),
            "{name} is a picture of its own"
        );
    }
}

#[test]
fn the_torch_is_a_16_by_16_picture_drawn_cut_out() {
    // game-mechanics/BLOCKS.md, Blocks: the torch is a small block and
    // transparent: a picture with clear parts, through which the blocks
    // behind show.
    let name = torch::TEXTURE;
    assert_16_by_16(name);
    let alpha = alpha_of(name);
    let clear = alpha.iter().filter(|&&a| a == 0).count();
    assert!(clear > alpha.len() / 4, "{name} is mostly clear");
    assert!(clear < alpha.len(), "{name} shows a torch");
    assert!(
        alpha.iter().all(|&a| a == 0 || a == 255),
        "{name}: every pixel is clear or covered, none half clear"
    );
}

#[test]
fn every_crack_stage_is_a_16_by_16_built_in_texture() {
    // game-mechanics/BREAKING-TIMES.md, Break progress: one picture per
    // stage, drawn over a block face (ART-STYLE.md: 16 by 16 pixels).
    for stage in 1..=BREAK_STAGES {
        assert_16_by_16(&crack_texture(stage));
    }
}

/// The pixels of a crack stage that are mostly covered, as the game decodes
/// the texture (RGBA, 8 bits a channel), and the pixels left fully clear.
fn crack_pixels(stage: u32) -> (HashSet<usize>, usize) {
    let image = AssetLookup::default().texture(&crack_texture(stage));
    let data = image.data.unwrap_or_default();
    assert_eq!(
        data.len(),
        16 * 16 * 4,
        "stage {stage} decodes to 16 by 16 RGBA"
    );
    let alpha: Vec<u8> = data.chunks(4).map(|pixel| pixel[3]).collect();
    let crack = (0..alpha.len()).filter(|&i| alpha[i] >= 128).collect();
    let clear = alpha.iter().filter(|&&a| a == 0).count();
    (crack, clear)
}

#[test]
fn the_crack_grows_from_stage_to_stage() {
    // specification/BLOCKS.md, Breaking rules: steps that grow until the
    // block breaks. Each stage keeps the crack of the stage before it.
    let (mut before, _) = crack_pixels(1);
    assert!(!before.is_empty(), "stage 1 shows a crack");
    for stage in 2..=BREAK_STAGES {
        let (crack, _) = crack_pixels(stage);
        assert!(
            before.is_subset(&crack),
            "stage {stage} keeps the crack of stage {}",
            stage - 1
        );
        assert!(crack.len() > before.len(), "stage {stage} grows");
        before = crack;
    }
}

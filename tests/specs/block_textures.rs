//! Every texture a block kind names is a built-in asset of 16 by 16 pixels
//! (`game-mechanics/ART-STYLE.md`), found by its logical name as the game
//! finds it. The block kinds own their texture names; the pictures belong to
//! the assets, so these checks sit outside both.

use std::collections::HashSet;

use wanderlands::assets::built_in::BuiltIn;
use wanderlands::assets::lookup::{AssetLookup, AssetSource};
use wanderlands::blocks::breaking::face_texture;
use wanderlands::blocks::def::{BLOCKS, Face};
use wanderlands::blocks::kinds::bedrock::BEDROCK;
use wanderlands::blocks::kinds::cloud::CLOUD;
use wanderlands::blocks::kinds::furnace::Furnace;
use wanderlands::blocks::kinds::glass;
use wanderlands::blocks::kinds::leaves::Leaves;
use wanderlands::blocks::kinds::plants::Plant;
use wanderlands::blocks::kinds::stairs::Stairs;
use wanderlands::blocks::kinds::stone::STONE_BLOCKS;
use wanderlands::blocks::kinds::torch;
use wanderlands::blocks::kinds::wood::{Log, WoodBlock, WoodKind};
use wanderlands::blocks::times::BREAK_STAGES;
use wanderlands::blocks::tree_type::TreeType;
use wanderlands::faces::FACES;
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
fn every_bedrock_face_has_a_16_by_16_texture() {
    for face in [Face::Top, Face::Bottom, Face::Side] {
        let name = face_texture(BEDROCK.id, face).unwrap_or_default();
        assert_16_by_16(&name);
    }
}

#[test]
fn every_cloud_face_has_a_16_by_16_texture() {
    for face in [Face::Top, Face::Bottom, Face::Side] {
        let name = face_texture(CLOUD.id, face).unwrap_or_default();
        assert_16_by_16(&name);
    }
}

#[test]
fn the_cloud_is_plain_white() {
    // specification/BLOCKS.md, Sky: a plain white block.
    let lookup = AssetLookup::new(Vec::new());
    let image = lookup.texture(CLOUD.texture);
    let pixels = image.data.unwrap_or_default();
    assert!(!pixels.is_empty(), "the cloud texture has pixels");
    assert!(
        pixels.iter().all(|&channel| channel == u8::MAX),
        "every pixel of the cloud is opaque white"
    );
}

#[test]
fn sand_gravel_bedrock_and_obsidian_are_each_their_own_picture() {
    // Issues #138 and #139: told apart at a glance, from each other and from
    // stone, so no two of them are the same picture.
    let mut pictures = HashSet::new();
    for id in [
        "wanderlands:sand",
        "wanderlands:gravel",
        "wanderlands:bedrock",
        "wanderlands:obsidian",
        "wanderlands:stone",
    ] {
        let name = face_texture(id, Face::Top).unwrap_or_default();
        let bytes = BuiltIn.bytes(&name).unwrap_or_default();
        assert!(!bytes.is_empty(), "{id} has a built-in texture");
        assert!(pictures.insert(bytes), "{id} looks like another");
    }
}

#[test]
fn every_furnace_face_has_a_16_by_16_texture() {
    let cold = Furnace::default();
    let burning = Furnace {
        burn_left: 1,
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
        burn_left: 1,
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
fn every_face_of_every_log_is_16_by_16() {
    // game-mechanics/ART-STYLE.md: 16 by 16 pixels per block face; the rings
    // and the bark of each tree type, in each orientation.
    for tree in TreeType::ALL {
        assert_16_by_16(Log::top_texture(tree));
        assert_16_by_16(Log::side_texture(tree));
    }
    for log in Log::all() {
        for normal in FACES {
            assert_16_by_16(log.face_texture(normal));
        }
    }
}

#[test]
fn the_log_textures_of_each_tree_type_differ_from_those_of_the_others() {
    // specification/BLOCKS.md, Trees: the player tells the woods apart.
    for a in TreeType::ALL {
        for b in TreeType::ALL.into_iter().filter(|&b| b != a) {
            for (name_a, name_b) in [
                (Log::top_texture(a), Log::top_texture(b)),
                (Log::side_texture(a), Log::side_texture(b)),
            ] {
                assert_ne!(
                    BuiltIn.bytes(name_a).unwrap_or_default(),
                    BuiltIn.bytes(name_b).unwrap_or_default(),
                    "{name_a} looks like {name_b}"
                );
            }
        }
    }
}

#[test]
fn a_log_shows_rings_and_bark_as_two_pictures_and_planks_as_a_third() {
    // Issue #140: rings on top, bark on the sides; planks look different
    // from the log of their tree.
    for tree in TreeType::ALL {
        let planks = WoodBlock {
            kind: WoodKind::Planks,
            tree,
        }
        .texture();
        let names = [Log::top_texture(tree), Log::side_texture(tree), planks];
        let pictures: HashSet<_> = names
            .iter()
            .map(|name| BuiltIn.bytes(name).unwrap_or_default())
            .collect();
        assert!(!pictures.contains(&[][..]), "{names:?} are built-in assets");
        assert_eq!(pictures.len(), 3, "{names:?} are three different pictures");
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
fn every_glass_face_has_a_16_by_16_texture() {
    for face in [Face::Top, Face::Bottom, Face::Side] {
        let name = face_texture(glass::ID, face).unwrap_or_default();
        assert_16_by_16(&name);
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
fn the_glass_has_a_visible_edge_all_around() {
    // Issue #147: a glass block is clear inside, but its edge shows, so it
    // can be seen in the world. The one pixel border is fully covered.
    let alpha = alpha_of(glass::TEXTURE);
    for i in 0..16 {
        for (x, y) in [(i, 0), (i, 15), (0, i), (15, i)] {
            assert_eq!(alpha[y * 16 + x], 255, "edge pixel ({x}, {y}) is visible");
        }
    }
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

#[test]
fn every_crack_stage_leaves_most_of_the_face_showing() {
    // The stages are drawn over the block's own face, so the picture is
    // clear where there is no crack.
    for stage in 1..=BREAK_STAGES {
        let (_, clear) = crack_pixels(stage);
        assert!(clear >= 16 * 16 / 2, "stage {stage}: {clear} clear pixels");
    }
}

//! Every texture a block kind names is a built-in asset of 16 by 16 pixels
//! (`game-mechanics/ART-STYLE.md`), found by its logical name as the game
//! finds it. The block kinds own their texture names; the pictures belong to
//! the assets, so these checks sit outside both.

use std::collections::HashSet;

use bevy::math::IVec3;

use wanderlands::assets::built_in::BuiltIn;
use wanderlands::assets::lookup::{AssetLookup, AssetSource};
use wanderlands::blocks::breaking::block_face_texture;
use wanderlands::blocks::def::{Face, blocks};
use wanderlands::blocks::family::{Family, family};
use wanderlands::blocks::kinds::chest;
use wanderlands::blocks::kinds::crops::{self, Crop, GROWN_STAGE};
use wanderlands::blocks::kinds::furnace;
use wanderlands::blocks::kinds::glass;
use wanderlands::blocks::kinds::leaves::Leaves;
use wanderlands::blocks::kinds::plants::Plant;
use wanderlands::blocks::kinds::torch;
use wanderlands::blocks::state::{BlockStates, FACING, LIT, TREE_TYPE};
use wanderlands::blocks::times::BREAK_STAGES;
use wanderlands::blocks::tree_type::TreeType;
use wanderlands::items::icons::icon_texture;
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

/// Every block kind of the game spec (`game-mechanics/BLOCKS.md`, Blocks: ids
/// and states; the small flowers from `game-mechanics/FLOWERS.md`), but air,
/// which is empty space, and water and lava, which are fluids.
const SPEC_BLOCKS: &[&str] = &[
    "wanderlands:block:dirt",
    "wanderlands:block:grass_block",
    "wanderlands:block:tilled_dirt",
    "wanderlands:block:stone",
    "wanderlands:block:cobblestone",
    "wanderlands:block:sand",
    "wanderlands:block:gravel",
    "wanderlands:block:bedrock",
    "wanderlands:block:coal_ore",
    "wanderlands:block:copper_ore",
    "wanderlands:block:iron_ore",
    "wanderlands:block:gold_ore",
    "wanderlands:block:diamond_ore",
    "wanderlands:block:log",
    "wanderlands:block:leaves",
    "wanderlands:block:sapling",
    "wanderlands:block:planks",
    "wanderlands:block:grass",
    "wanderlands:block:high_grass",
    "wanderlands:block:dandelion",
    "wanderlands:block:poppy",
    "wanderlands:block:azure_bluet",
    "wanderlands:block:red_tulip",
    "wanderlands:block:orange_tulip",
    "wanderlands:block:white_tulip",
    "wanderlands:block:pink_tulip",
    "wanderlands:block:oxeye_daisy",
    "wanderlands:block:cornflower",
    "wanderlands:block:potato_crop",
    "wanderlands:block:carrot_crop",
    "wanderlands:block:wheat_crop",
    "wanderlands:block:obsidian",
    "wanderlands:block:fire",
    "wanderlands:block:workbench",
    "wanderlands:block:furnace",
    "wanderlands:block:chest",
    "wanderlands:block:torch",
    "wanderlands:block:bed",
    "wanderlands:block:fence",
    "wanderlands:block:fence_gate",
    "wanderlands:block:wooden_door",
    "wanderlands:block:wooden_stairs",
    "wanderlands:block:stone_stairs",
    "wanderlands:block:glass",
    "wanderlands:block:glass_pane",
    "wanderlands:block:snow",
    "wanderlands:block:snow_block",
    "wanderlands:block:cloud",
];

/// The block kinds the game defines that still show the placeholder on a
/// face, each part of issue #798. The list only shrinks: the check below
/// fails when a kind on it gets its textures, so that it leaves the list,
/// and when a kind not on it loses one.
const NOT_YET: &[&str] = &["wanderlands:block:fire"];

/// The states a block of the kind `id` is checked in: every tree type for
/// the kinds with a tree-type state, every growth stage for a crop, wet
/// and dry for tilled dirt, every facing lit and unlit for the furnace, every
/// facing for the chest, and no state for the rest (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
fn checked_states(id: &str) -> Vec<BlockStates> {
    let with_tree = |tree: &TreeType| BlockStates::new().with(TREE_TYPE, tree.state_value());
    match id {
        "wanderlands:block:log"
        | "wanderlands:block:leaves"
        | "wanderlands:block:sapling"
        | "wanderlands:block:planks"
        | "wanderlands:block:wooden_stairs" => TreeType::ALL
            .iter()
            .filter_map(|tree| with_tree(tree).ok())
            .collect(),
        _ if Crop::from_id(id).is_some() => (0..=GROWN_STAGE).map(crops::stage_states).collect(),
        crops::TILLED_DIRT_ID => [false, true]
            .map(|wet| crops::with_wet(&BlockStates::new(), wet))
            .to_vec(),
        // Its front follows its facing and its lit state.
        furnace::FURNACE_ID => ["north", "south", "east", "west"]
            .into_iter()
            .flat_map(|facing| {
                ["yes", "no"].into_iter().filter_map(move |lit| {
                    BlockStates::new()
                        .with(FACING, facing)
                        .and_then(|states| states.with(LIT, lit))
                        .ok()
                })
            })
            .collect(),
        chest::CHEST_ID => ["north", "south", "east", "west"]
            .into_iter()
            .filter_map(|facing| BlockStates::new().with(FACING, facing).ok())
            .collect(),
        _ => vec![BlockStates::new()],
    }
}

/// Whether each of the six faces of a furnace or a chest in the states
/// `states`, its front included, shows a built-in texture; `true` for every
/// other kind, which has no front.
fn front_and_sides_shown(id: &str, states: &BlockStates) -> bool {
    let face_texture = match id {
        furnace::FURNACE_ID => furnace::face_texture,
        chest::CHEST_ID => chest::face_texture,
        _ => return true,
    };
    [
        IVec3::X,
        IVec3::NEG_X,
        IVec3::Y,
        IVec3::NEG_Y,
        IVec3::Z,
        IVec3::NEG_Z,
    ]
    .into_iter()
    .all(|normal| BuiltIn::find(face_texture(states, normal)).is_some())
}

#[test]
fn every_block_kind_the_game_defines_shows_its_own_texture_on_every_face() {
    // Issue #798: every block the game defines shows a texture of its own
    // on all of its faces, in every state its look follows, and no
    // placeholder. A kind of the spec the game does not define yet is
    // skipped.
    let mut missing: Vec<&str> = Vec::new();
    for &id in SPEC_BLOCKS {
        if family(id) == Family::Other {
            continue;
        }
        let shown = checked_states(id).iter().all(|states| {
            [Face::Top, Face::Bottom, Face::Side]
                .into_iter()
                .all(|face| {
                    block_face_texture(id, states, face)
                        .is_some_and(|name| BuiltIn::find(&name).is_some())
                })
                && front_and_sides_shown(id, states)
        });
        if !shown {
            missing.push(id);
        }
    }
    missing.sort_unstable();
    let mut expected = NOT_YET.to_vec();
    expected.sort_unstable();
    assert_eq!(
        missing, expected,
        "the kinds without a texture on some face are exactly those still listed as not yet done"
    );
}

#[test]
fn every_block_picture_is_drawn_in_a_few_flat_tones() {
    // game-mechanics/ART-STYLE.md, Block textures: look: a material has
    // three tones, with no in-between tones and no gradients. No picture
    // shows more than three materials (the furnace's fire in its opening in
    // stone), so none has more than nine colours.
    let mut names: HashSet<String> = HashSet::new();
    for &id in SPEC_BLOCKS {
        for states in checked_states(id) {
            for face in [Face::Top, Face::Bottom, Face::Side] {
                names.extend(block_face_texture(id, &states, face));
            }
        }
    }
    names.insert(furnace::FRONT_LIT_TEXTURE.to_owned());
    let chests = [
        chest::FRONT_TEXTURE,
        chest::FRONT_LEFT_TEXTURE,
        chest::FRONT_RIGHT_TEXTURE,
        chest::BACK_LEFT_TEXTURE,
        chest::BACK_RIGHT_TEXTURE,
        chest::TOP_NORTH_TEXTURE,
        chest::TOP_EAST_TEXTURE,
        chest::TOP_SOUTH_TEXTURE,
        chest::TOP_WEST_TEXTURE,
    ];
    for name in chests {
        assert!(BuiltIn::find(name).is_some(), "{name} has a picture");
        names.insert(name.to_owned());
    }
    let mut shaded = Vec::new();
    for name in names.iter().filter(|name| BuiltIn::find(name).is_some()) {
        let data = AssetLookup::default()
            .texture(name)
            .data
            .unwrap_or_default();
        let colours: HashSet<&[u8]> = data.chunks(4).filter(|pixel| pixel[3] > 0).collect();
        if colours.is_empty() || colours.len() > 9 {
            shaded.push((name, colours.len()));
        }
    }
    assert!(names.len() > SPEC_BLOCKS.len(), "the pictures were found");
    assert!(shaded.is_empty(), "not flat, with colours: {shaded:?}");
}

/// The items of the game spec that are placed as blocks
/// (`specification/ITEMS.md`, Block items; `game-mechanics/BLOCKS.md`, Ids:
/// a block item has its block's descriptor with the kind `item`).
const SPEC_BLOCK_ITEMS: &[&str] = &[
    "wanderlands:item:dirt",
    "wanderlands:item:stone",
    "wanderlands:item:cobblestone",
    "wanderlands:item:sand",
    "wanderlands:item:gravel",
    "wanderlands:item:log",
    "wanderlands:item:leaves",
    "wanderlands:item:sapling",
    "wanderlands:item:planks",
    "wanderlands:item:dandelion",
    "wanderlands:item:poppy",
    "wanderlands:item:azure_bluet",
    "wanderlands:item:red_tulip",
    "wanderlands:item:orange_tulip",
    "wanderlands:item:white_tulip",
    "wanderlands:item:pink_tulip",
    "wanderlands:item:oxeye_daisy",
    "wanderlands:item:cornflower",
    "wanderlands:item:obsidian",
    "wanderlands:item:workbench",
    "wanderlands:item:furnace",
    "wanderlands:item:chest",
    "wanderlands:item:torch",
    "wanderlands:item:bed",
    "wanderlands:item:fence",
    "wanderlands:item:fence_gate",
    "wanderlands:item:wooden_door",
    "wanderlands:item:wooden_stairs",
    "wanderlands:item:stone_stairs",
    "wanderlands:item:glass",
    "wanderlands:item:glass_pane",
    "wanderlands:item:snow",
    "wanderlands:item:snow_block",
];

#[test]
fn every_block_item_shows_a_picture() {
    // Issue #798: every item made from a block shows a picture of its own,
    // in every tree type for the items with one, and never its name.
    let missing: Vec<&str> = SPEC_BLOCK_ITEMS
        .iter()
        .copied()
        .filter(|&id| {
            let block = id.replacen(":item:", ":block:", 1);
            !checked_states(&block).iter().all(|states| {
                icon_texture(id, states).is_some_and(|name| BuiltIn::find(&name).is_some())
            })
        })
        .collect();
    assert!(missing.is_empty(), "no picture: {missing:?}");
}

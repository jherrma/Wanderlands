//! The breaking and placing rules of a block kind, asked by its full id:
//! whether it can be broken, how long that takes, what it gives, whether the
//! player can place it and which texture it shows. Each answer is read from
//! the block's own table (`def`, `kinds`); nothing here states a time, a drop
//! or a property of its own.
//!
//! Logs, planks and leaves break by their id alone: their tree type changes
//! only their look, not their breaking time or what they give (issue #522).
//! A broken log or planks block gives the item of its kind in the block's
//! tree type ([`drop_stack`]). Kinds whose rules need a state the
//! world does not keep yet (saplings, wooden stairs, the facing of stairs,
//! the growth of plants) are not answered here yet: they never break and
//! cannot be placed until the world holds their state.

use std::time::Duration;

use crate::blocks::def::{self, Face};
use crate::blocks::family::{Family, family};
use crate::blocks::kinds::bed;
use crate::blocks::kinds::bedrock::BEDROCK;
use crate::blocks::kinds::cloud::CLOUD;
use crate::blocks::kinds::crops::{self, Crop};
use crate::blocks::kinds::fence;
use crate::blocks::kinds::furnace;
use crate::blocks::kinds::glass;
use crate::blocks::kinds::leaves::{self, DropDraws};
use crate::blocks::kinds::plants::{Plant, PlantDrop};
use crate::blocks::kinds::snow;
use crate::blocks::kinds::stone;
use crate::blocks::kinds::torch;
use crate::blocks::kinds::wood::{Log, WoodBlock, WoodKind};
use crate::blocks::state::{BlockStates, TREE_TYPE};
use crate::items::stack::ItemStack;
use crate::items::tools::Tool;
use crate::modes::GameMode;

/// The id of water (`game-mechanics/BLOCKS.md`, Ids).
pub const WATER_ID: &str = "wanderlands:fluid_water";
/// The id of lava (`game-mechanics/BLOCKS.md`, Ids).
pub const LAVA_ID: &str = "wanderlands:fluid_lava";

/// How long breaking the block `id` takes with `tool` (`None` is the hand)
/// in `mode`, or `None` if it is never broken. Bedrock, the cloud, water
/// and lava are never broken, whatever breaks them and in every game mode
/// (`game-mechanics/BREAKING-TIMES.md`, row "Bedrock, water, lava";
/// `specification/GAME-MODES.md`, Creative).
pub fn break_time(id: &str, tool: Option<Tool>, mode: GameMode) -> Option<Duration> {
    match family(id) {
        Family::Table(block) => Some(def::break_time(block, tool, mode)),
        Family::Stone(block) => Some(stone::break_time(block, tool, mode)),
        Family::Fence(block) => Some(fence::break_time(block, tool, mode)),
        Family::Furnace => Some(furnace::break_time(tool, mode)),
        Family::Bed => Some(bed::break_time(tool, mode)),
        Family::Glass => Some(glass::break_time(tool, mode)),
        Family::Snow => Some(snow::snow_break_time(tool, mode)),
        Family::SnowBlock => Some(snow::block_break_time(tool, mode)),
        Family::Wood(wood) => Some(wood.break_time(tool, mode)),
        Family::Leaves => Some(leaves::break_time(tool, mode)),
        Family::Plant(plant) => plant.break_time(tool, mode),
        Family::Torch => Some(torch::break_time(tool, mode)),
        Family::Sapling
        | Family::WoodenStairs
        | Family::StoneStairs
        | Family::Bedrock
        | Family::Cloud
        | Family::Water
        | Family::Lava
        | Family::Fire
        | Family::Air
        | Family::Other => None,
    }
}

/// What breaking the block `id` with `tool` gives: the item's full id and
/// the count, or `None` when it gives nothing.
pub fn drop(id: &str, tool: Option<Tool>) -> Option<(&'static str, u32)> {
    match family(id) {
        Family::Table(block) => Some(def::drops(block, tool)),
        Family::Stone(block) => stone::drops(block, tool),
        Family::Fence(block) => Some(fence::drops(block, tool)),
        Family::Bed => Some(bed::drops(tool)),
        // Glass gives itself, whatever breaks it.
        Family::Glass => Some(glass::drops()),
        // Snow of one layer; [`drop_stacks`] reads the layers.
        Family::Snow => snow::snow_drops(1, tool),
        Family::SnowBlock => snow::block_drops(tool),
        // A torch gives itself, whatever breaks it.
        Family::Torch => Some(torch::drops()),
        // Logs and planks give one of themselves to the hand and every tool
        // (`WoodBlock::drops`).
        Family::Wood(wood) => Some((wood.id(), 1)),
        // A flower gives itself. The drop of high grass goes by chance and
        // is given only by [`drop_stack`], which is handed the roll; grass
        // gives nothing.
        Family::Plant(Plant::Flower(flower)) => Some((Plant::Flower(flower).id(), 1)),
        // What the scissors get from leaves goes by chance and is given only
        // by [`drop_stacks`]. A broken furnace gives itself and its contents,
        // which the furnace's own store hands out.
        Family::Plant(_)
        | Family::Leaves
        | Family::Furnace
        | Family::Sapling
        | Family::WoodenStairs
        | Family::StoneStairs
        | Family::Bedrock
        | Family::Cloud
        | Family::Water
        | Family::Lava
        | Family::Fire
        | Family::Air
        | Family::Other => None,
    }
}

/// What breaking the block `id` in the states `states` with `tool` gives,
/// as a stack, or `None` when it gives nothing. `roll` is 64 random bits
/// for a drop that goes by chance, as that of high grass. A log or planks
/// block gives the item of its own tree type (`specification/ITEMS.md`,
/// Wood and planks); its orientation is a state of the placed block only.
/// Every other item has no state.
pub fn drop_stack(
    id: &str,
    states: &BlockStates,
    tool: Option<Tool>,
    roll: u64,
) -> Option<ItemStack> {
    if let Some(plant) = Plant::from_id(id) {
        return match plant.drops(tool, roll) {
            PlantDrop::Item(item, count) => Some(ItemStack::new(item, count)),
            PlantDrop::Nothing => None,
        };
    }
    let (item, count) = drop(id, tool)?;
    let stack = ItemStack::new(item, count);
    let tree = WoodKind::from_id(id).and_then(|_| states.get(TREE_TYPE));
    match tree.map(|tree| BlockStates::new().with(TREE_TYPE, tree)) {
        Some(Ok(item_states)) => Some(stack.with_states(item_states)),
        _ => Some(stack),
    }
}

/// Every stack breaking the block `id` in the states `states` with `tool`
/// gives, as [`drop_stack`] does, with `roll` as its 64 random bits. Leaves
/// broken with the scissors give, by chance, a sapling of their tree type,
/// sticks, both or nothing (`game-mechanics/MISC.md`, Trees: leaves and
/// saplings); the hand and every other tool get nothing from them
/// (`specification/BLOCKS.md`, Breaking rules).
pub fn drop_stacks(
    id: &str,
    states: &BlockStates,
    tool: Option<Tool>,
    roll: u64,
) -> Vec<ItemStack> {
    // Snow gives a snowball for each of its layers, to a shovel.
    if family(id) == Family::Snow {
        let layers = snow::layers(states);
        return snow::snow_drops(layers, tool)
            .map(|(item, count)| ItemStack::new(item, count))
            .into_iter()
            .collect();
    }
    if family(id) == Family::Leaves {
        let draws = DropDraws::from_roll(roll);
        return leaves::drop_stacks(states, |leaves| leaves.drops(tool, draws));
    }
    // A crop gives what its growth stage gives (`game-mechanics/CROPS.md`).
    if let Some(crop) = Crop::from_id(id) {
        return crop.drops(crops::stage(states), roll);
    }
    drop_stack(id, states, tool, roll).into_iter().collect()
}

/// Whether the player can place the block `id`, by the placeable flag of its
/// table. A kind whose flag is open in the game spec is not placeable, and
/// so is a kind whose placing is not answered here yet, such as the bed.
pub fn is_placeable(id: &str) -> bool {
    match family(id) {
        Family::Table(block) => block.placeable,
        Family::Stone(block) => block.placeable == Some(true),
        Family::Fence(block) => block.placeable,
        Family::Furnace => furnace::properties().placeable,
        // Logs and planks of every tree type are placed alike.
        Family::Wood(kind) => WoodBlock::all().any(|wood| wood.kind == kind && wood.is_placeable()),
        Family::Plant(plant) => plant.is_placeable() == Some(true),
        Family::Bedrock => BEDROCK.placeable,
        Family::Glass => glass::PLACEABLE,
        Family::Snow | Family::SnowBlock => true,
        Family::Torch => torch::PLACEABLE,
        Family::Bed
        | Family::Leaves
        | Family::Sapling
        | Family::WoodenStairs
        | Family::StoneStairs
        | Family::Cloud
        | Family::Water
        | Family::Lava
        | Family::Fire
        | Family::Air
        | Family::Other => false,
    }
}

/// The logical name of the face texture of the block `id`, if it has one: the
/// texture of its top, which stands for the whole block where one picture is
/// needed. Stone, cobblestone, the ores and obsidian are named `namespace:block/name`.
pub fn texture(id: &str) -> Option<String> {
    face_texture(id, Face::Top)
}

/// The logical name of the texture `face` of the block `id` shows, if it has
/// one. Only kinds of the block tables have faces that differ; every other
/// kind shows the same texture on every face.
pub fn face_texture(id: &str, face: Face) -> Option<String> {
    match family(id) {
        Family::Table(block) => block.face_texture(face).map(str::to_owned),
        Family::Stone(block) => Some(block.id.replacen(':', ":block/", 1)),
        Family::Plant(plant) => Some(plant.texture().to_owned()),
        Family::Bedrock => Some(BEDROCK.texture.to_owned()),
        Family::Cloud => Some(CLOUD.texture.to_owned()),
        Family::Glass => Some(glass::TEXTURE.to_owned()),
        Family::Snow => Some(snow::TEXTURE.to_owned()),
        Family::SnowBlock => Some(snow::BLOCK_TEXTURE.to_owned()),
        Family::Torch => Some(torch::TEXTURE.to_owned()),
        Family::Fence(_)
        | Family::Furnace
        | Family::Bed
        | Family::Wood(_)
        | Family::Leaves
        | Family::Sapling
        | Family::WoodenStairs
        | Family::StoneStairs
        | Family::Water
        | Family::Lava
        | Family::Fire
        | Family::Air
        | Family::Other => None,
    }
}

/// The logical name of the texture `face` of an item of the kind `id` in
/// the states `states` shows, if it has one. Logs and planks show the
/// texture of their tree type, so the four tree types each look different
/// (`specification/ITEMS.md`, What an item is): a log its rings on the top
/// and the bottom and its bark on the sides. Every other kind shows the
/// texture of its kind.
pub fn item_face_texture(id: &str, states: &BlockStates, face: Face) -> Option<String> {
    let wood = states
        .get(TREE_TYPE)
        .and_then(|tree| WoodBlock::from_stored(id, tree));
    match wood {
        Some(WoodBlock {
            kind: WoodKind::Log,
            tree,
        }) if face != Face::Side => Some(Log::top_texture(tree).to_owned()),
        Some(wood) => Some(wood.texture().to_owned()),
        None => face_texture(id, face),
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::blocks::kinds::bed::BED;
    use crate::blocks::kinds::furnace::FURNACE_ID;
    use crate::blocks::kinds::plants::{Flower, Plant, WHEAT_SEEDS_ID};
    use crate::blocks::kinds::sapling::SAPLING_ID;
    use crate::blocks::kinds::stone::{COBBLESTONE_ID, STONE_ID};
    use crate::blocks::state::tree_states;
    use crate::crafting::recipes::STICK_ID;
    use crate::items::tools::{Material, ToolClass};
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const DIRT: &str = "wanderlands:dirt";
    const WOODEN_PICKAXE: Option<Tool> = Some(Tool {
        class: ToolClass::Pickaxe,
        material: Material::Wood,
    });

    fn ms(millis: u64) -> Option<Duration> {
        Some(Duration::from_millis(millis))
    }

    #[test]
    fn dirt_by_hand_takes_0_75_s() {
        // game-mechanics/BREAKING-TIMES.md, row "Dirt, sand", Hand.
        assert_eq!(break_time(DIRT, None, GameMode::Survival), ms(750));
    }

    #[test]
    fn stone_by_hand_takes_7_5_s_and_gives_nothing() {
        // game-mechanics/BREAKING-TIMES.md, row "Stone", Hand: 7.5, no drop.
        assert_eq!(break_time(STONE_ID, None, GameMode::Survival), ms(7500));
        assert_eq!(drop(STONE_ID, None), None, "no drop by hand");
    }

    #[test]
    fn stone_with_a_wooden_pickaxe_takes_1_15_s_and_gives_cobblestone() {
        // game-mechanics/BREAKING-TIMES.md, row "Stone", Wood: 1.15.
        assert_eq!(
            break_time(STONE_ID, WOODEN_PICKAXE, GameMode::Survival),
            ms(1150)
        );
        assert_eq!(drop(STONE_ID, WOODEN_PICKAXE), Some((COBBLESTONE_ID, 1)));
    }

    #[test]
    fn in_creative_every_breakable_block_breaks_at_once() {
        // specification/GAME-MODES.md, Creative.
        for id in [DIRT, STONE_ID, "wanderlands:iron_ore", FURNACE_ID, BED.id] {
            for tool in [None, WOODEN_PICKAXE] {
                assert_eq!(
                    break_time(id, tool, GameMode::Creative),
                    Some(Duration::ZERO),
                    "{id} with {tool:?}"
                );
            }
        }
    }

    const LOG: &str = "wanderlands:log";
    const PLANKS: &str = "wanderlands:planks";
    const LEAVES: &str = "wanderlands:leaves";
    const IRON_AXE: Option<Tool> = Some(Tool {
        class: ToolClass::Axe,
        material: Material::Iron,
    });
    const IRON_SCISSORS: Option<Tool> = Some(Tool {
        class: ToolClass::Scissors,
        material: Material::Iron,
    });

    #[test]
    fn a_log_breaks_by_hand_in_3_s_and_gives_a_log() {
        // Issue #522. game-mechanics/BREAKING-TIMES.md, row "Log, planks,
        // wooden stairs", Hand: 3; game-mechanics/BLOCKS.md: a log gives
        // itself to the hand and every tool.
        assert_eq!(break_time(LOG, None, GameMode::Survival), ms(3000));
        assert_eq!(drop(LOG, None), Some((LOG, 1)));
    }

    // specification/ITEMS.md, Wood and planks: the planks of every tree
    // type are one item kind with a tree-type state, and a broken planks
    // block gives planks of its own tree type.
    #[test]
    fn broken_planks_give_planks_of_their_tree_type() {
        for tree in ["oak", "birch", "beech", "pine"] {
            let states = tree_states(tree);
            assert_eq!(
                drop_stack(PLANKS, &states, None, 0),
                Some(ItemStack::new(PLANKS, 1).with_states(states.clone())),
                "{tree}"
            );
        }
    }

    // specification/BLOCKS.md, Trees: the woods of the tree types each look
    // like their tree, so the player tells them apart in the inventory.
    #[test]
    fn the_wood_items_of_each_tree_type_look_different() {
        for kind in [LOG, PLANKS] {
            let looks: std::collections::HashSet<_> = ["oak", "birch", "beech", "pine"]
                .into_iter()
                .map(|tree| item_face_texture(kind, &tree_states(tree), Face::Side))
                .collect();
            assert_eq!(looks.len(), 4, "{kind}: four looks");
            assert!(!looks.contains(&None), "{kind}: every one has a look");
        }
    }

    // specification/BLOCKS.md, Log orientation: a log shows rings on its
    // ends and bark along it; an item lies upright, rings on top.
    #[test]
    fn a_log_item_shows_rings_on_top_and_bark_on_its_sides() {
        for tree in crate::blocks::tree_type::TreeType::ALL {
            let states = tree_states(tree.state_value());
            let rings = Some(Log::top_texture(tree).to_owned());
            let bark = Some(Log::side_texture(tree).to_owned());
            assert_eq!(
                item_face_texture(LOG, &states, Face::Top),
                rings,
                "{tree:?} top"
            );
            assert_eq!(
                item_face_texture(LOG, &states, Face::Bottom),
                rings,
                "{tree:?} bottom"
            );
            assert_eq!(
                item_face_texture(LOG, &states, Face::Side),
                bark,
                "{tree:?} side"
            );
        }
    }

    // specification/ITEMS.md, Block items: an item of a kind without a tree
    // type looks like its block.
    #[test]
    fn an_item_without_a_tree_type_looks_like_its_block() {
        assert_eq!(
            item_face_texture(DIRT, &BlockStates::new(), Face::Side),
            face_texture(DIRT, Face::Side)
        );
    }

    // specification/ITEMS.md, What an item is: only a kind with states has
    // them; a block of another kind gives its item with none.
    #[test]
    fn a_block_of_a_kind_without_a_tree_type_gives_an_item_with_no_state() {
        assert_eq!(
            drop_stack(DIRT, &tree_states("oak"), None, 0),
            Some(ItemStack::new(DIRT, 1))
        );
    }

    #[test]
    fn the_axe_is_faster_on_logs_and_planks() {
        // Row "Log, planks, wooden stairs", Iron: 0.5; Wood: 1.5.
        for id in [LOG, PLANKS] {
            assert_eq!(
                break_time(id, IRON_AXE, GameMode::Survival),
                ms(500),
                "{id}"
            );
            assert_eq!(
                break_time(id, WOODEN_PICKAXE, GameMode::Survival),
                ms(3000),
                "{id}: a pickaxe counts as the hand"
            );
            assert_eq!(drop(id, IRON_AXE), Some((id, 1)), "{id}");
        }
    }

    #[test]
    fn leaves_break_in_0_3_s_with_anything_and_give_nothing_by_hand() {
        // Issue #522. Row "Leaves (every tree type)": 0.3 for the hand and
        // every tool; specification/BLOCKS.md, Breaking rules: only the
        // scissors get a drop from leaves.
        for tool in [None, IRON_AXE, WOODEN_PICKAXE, IRON_SCISSORS] {
            assert_eq!(
                break_time(LEAVES, tool, GameMode::Survival),
                ms(300),
                "{tool:?}"
            );
        }
        assert_eq!(drop(LEAVES, None), None);
        assert_eq!(drop(LEAVES, IRON_AXE), None);
    }

    /// How many of `rolls` broken leaves blocks, broken with `tool`, give a
    /// sapling, sticks, and both.
    fn leaf_drop_counts(tool: Option<Tool>, rolls: u64) -> (u64, u64, u64) {
        let (mut saplings, mut sticks, mut both) = (0, 0, 0);
        for roll in 0..rolls {
            let stacks = drop_stacks(LEAVES, &tree_states("birch"), tool, roll);
            let sapling = stacks.iter().any(|stack| stack.id == SAPLING_ID);
            let stick = stacks.iter().any(|stack| stack.id == STICK_ID);
            saplings += u64::from(sapling);
            sticks += u64::from(stick);
            both += u64::from(sapling && stick);
        }
        (saplings, sticks, both)
    }

    #[test]
    fn leaves_broken_with_the_scissors_give_a_sapling_1_in_20_and_sticks_1_in_50_drawn_apart() {
        // Issue #608; game-mechanics/MISC.md, Drops of broken leaves: a
        // sapling 1 in 20 and sticks 1 in 50, drawn apart. Of 20000 blocks
        // about 1000 give a sapling, 400 sticks and 20 both.
        let (saplings, sticks, both) = leaf_drop_counts(IRON_SCISSORS, 20_000);
        assert!((900..=1100).contains(&saplings), "saplings: {saplings}");
        assert!((340..=460).contains(&sticks), "sticks: {sticks}");
        assert!((8..=32).contains(&both), "both: {both}");
    }

    #[test]
    fn leaves_broken_with_the_scissors_give_a_sapling_of_their_tree_type_and_1_or_2_sticks() {
        // game-mechanics/MISC.md, Drops of broken leaves: a sapling of their
        // own tree type; specification/ITEMS.md, Saplings: the tree type is
        // a state of the sapling item. Sticks come 1 or 2 at a time
        // (game-mechanics/MISC.md, Trees: leaves and saplings).
        let birch = tree_states("birch");
        for roll in 0..2_000 {
            for stack in drop_stacks(LEAVES, &birch, IRON_SCISSORS, roll) {
                let sapling = stack.id == SAPLING_ID && stack.count == 1 && stack.states == birch;
                let sticks = stack.id == STICK_ID && (1..=2).contains(&stack.count);
                assert!(sapling || sticks, "{stack:?}");
            }
        }
    }

    #[test]
    fn leaves_broken_by_hand_or_with_another_tool_give_nothing_whatever_the_roll() {
        // Issue #608; specification/BLOCKS.md, Breaking rules: only the
        // scissors get a drop from leaves.
        for tool in every_breaker()
            .into_iter()
            .filter(|tool| tool.is_none_or(|tool| tool.class != ToolClass::Scissors))
        {
            assert_eq!(leaf_drop_counts(tool, 2_000), (0, 0, 0), "{tool:?}");
        }
    }

    #[test]
    fn logs_planks_and_leaves_break_at_once_in_creative() {
        // specification/GAME-MODES.md, Creative.
        for id in [LOG, PLANKS, LEAVES] {
            for tool in [None, IRON_AXE] {
                assert_eq!(
                    break_time(id, tool, GameMode::Creative),
                    Some(Duration::ZERO),
                    "{id} with {tool:?}"
                );
            }
        }
    }

    #[test]
    fn water_and_lava_carry_their_fluid_ids() {
        // game-mechanics/BLOCKS.md, Ids: a fluid's id carries the prefix
        // `fluid_` in its name part.
        assert_eq!(WATER_ID, "wanderlands:fluid_water");
        assert_eq!(LAVA_ID, "wanderlands:fluid_lava");
    }

    #[test]
    fn bedrock_water_and_lava_never_break_in_either_mode() {
        for id in [BEDROCK.id, WATER_ID, LAVA_ID] {
            for mode in [GameMode::Survival, GameMode::Creative] {
                for tool in [None, WOODEN_PICKAXE] {
                    assert_eq!(break_time(id, tool, mode), None, "{id} {mode:?} {tool:?}");
                }
            }
        }
    }

    #[test]
    fn placeable_follows_the_flag_of_each_table() {
        // game-mechanics/BLOCKS.md, Blocks: properties.
        assert!(is_placeable(STONE_ID), "stone is placeable");
        assert!(is_placeable(DIRT), "dirt is placeable");
        assert!(!is_placeable(BEDROCK.id), "bedrock is not placeable");
        for wood in WoodKind::ALL {
            assert!(is_placeable(wood.id()), "{wood:?} is placeable");
        }
        assert!(
            !is_placeable("wanderlands:coal_ore"),
            "an ore's flag is open, so it is not placed"
        );
        assert!(!is_placeable(WATER_ID), "water has no table here");
    }

    #[test]
    fn stone_has_its_texture_by_its_logical_name() {
        assert_eq!(
            texture(STONE_ID).as_deref(),
            Some("wanderlands:block/stone")
        );
        assert_eq!(
            texture(def::GRASS_BLOCK_ID).as_deref(),
            Some("wanderlands:block/grass_block")
        );
    }

    #[test]
    fn the_grass_block_is_grass_on_top_and_dirt_below() {
        // Issue #394: green on top, sides of their own, plain dirt below.
        let face = |face| face_texture(def::GRASS_BLOCK_ID, face);
        assert_eq!(face(Face::Top), texture(def::GRASS_BLOCK_ID), "top");
        assert_eq!(face(Face::Bottom), texture(DIRT), "bottom is dirt");
        assert_ne!(face(Face::Side), face(Face::Top), "sides are not the top");
        assert_ne!(face(Face::Side), texture(DIRT), "sides are not plain dirt");
    }

    #[test]
    fn dirt_shows_the_same_texture_on_every_face() {
        for face in [Face::Top, Face::Bottom, Face::Side] {
            assert_eq!(face_texture(DIRT, face), texture(DIRT), "{face:?}");
        }
    }

    /// Every breaker: the hand and a tool of every class.
    fn every_breaker() -> Vec<Option<Tool>> {
        [
            ToolClass::Pickaxe,
            ToolClass::Axe,
            ToolClass::Shovel,
            ToolClass::Hoe,
            ToolClass::Sword,
            ToolClass::Scissors,
        ]
        .into_iter()
        .map(|class| {
            Some(Tool {
                class,
                material: Material::Iron,
            })
        })
        .chain([None])
        .collect()
    }

    #[test]
    fn grass_high_grass_and_flowers_break_at_once_in_both_modes() {
        // game-mechanics/BREAKING-TIMES.md, rows "Grass, sapling, torch" and
        // "High grass, flowers": at once, with anything.
        for plant in Plant::ALL {
            for tool in every_breaker() {
                for mode in [GameMode::Survival, GameMode::Creative] {
                    assert_eq!(
                        break_time(plant.id(), tool, mode),
                        Some(Duration::ZERO),
                        "{plant:?} with {tool:?} in {mode:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_broken_flower_gives_itself_and_grass_gives_nothing() {
        // specification/BLOCKS.md, Plants; game-mechanics/BLOCKS.md, Blocks:
        // drops and tools.
        for flower in Flower::ALL {
            let id = Plant::Flower(flower).id();
            for tool in every_breaker() {
                assert_eq!(
                    drop_stack(id, &BlockStates::new(), tool, u64::MAX),
                    Some(ItemStack::new(id, 1)),
                    "{id} with {tool:?}"
                );
            }
        }
        for roll in [0, u64::MAX] {
            assert_eq!(
                drop_stack(Plant::Grass.id(), &BlockStates::new(), None, roll),
                None
            );
        }
    }

    #[test]
    fn broken_high_grass_gives_wheat_seeds_by_its_roll() {
        // game-mechanics/BLOCKS.md, Blocks: drops and tools: 1 wheat seeds
        // with a chance of 50 percent, otherwise nothing.
        let id = Plant::HighGrass.id();
        assert_eq!(
            drop_stack(id, &BlockStates::new(), None, 0),
            Some(ItemStack::new(WHEAT_SEEDS_ID, 1))
        );
        assert_eq!(drop_stack(id, &BlockStates::new(), None, u64::MAX), None);
    }

    #[test]
    fn a_grown_wheat_crop_gives_wheat_and_a_planted_one_one_seeds() {
        // game-mechanics/BLOCKS.md, Blocks: drops and tools, row "Wheat crop".
        let wheat = Crop::Wheat.id();
        let grown = drop_stacks(wheat, &crops::stage_states(crops::GROWN_STAGE), None, 0);
        assert!(
            grown.iter().any(|stack| stack.id == crops::WHEAT_ID),
            "{grown:?}"
        );
        let planted = drop_stacks(wheat, &crops::stage_states(0), None, 0);
        assert_eq!(planted, vec![ItemStack::new(WHEAT_SEEDS_ID, 1)]);
    }

    #[test]
    fn tilled_dirt_breaks_like_dirt_gives_dirt_and_is_not_placed() {
        // game-mechanics/BLOCKS.md and BREAKING-TIMES.md, rows "Tilled dirt".
        let tilled = crops::TILLED_DIRT_ID;
        for tool in every_breaker() {
            assert_eq!(
                break_time(tilled, tool, GameMode::Survival),
                break_time("wanderlands:dirt", tool, GameMode::Survival),
                "{tool:?}"
            );
            assert_eq!(
                drop(tilled, tool),
                Some(("wanderlands:dirt", 1)),
                "{tool:?}"
            );
        }
        assert!(!is_placeable(tilled), "made only with a hoe");
        for crop in Crop::ALL {
            assert!(!is_placeable(crop.id()), "{crop:?} is planted, not placed");
        }
    }

    #[test]
    fn snow_gives_a_snowball_for_each_layer_to_a_shovel_only() {
        // game-mechanics/BLOCKS.md, Blocks: snow.
        let shovel = Some(Tool {
            class: ToolClass::Shovel,
            material: Material::Stone,
        });
        let three = snow::layer_states(3);
        assert_eq!(
            drop_stacks(snow::SNOW_ID, &three, shovel, 0),
            vec![ItemStack::new(crate::items::materials::SNOWBALL_ID, 3)]
        );
        assert_eq!(drop_stacks(snow::SNOW_ID, &three, None, 0), Vec::new());
        assert_eq!(
            drop_stacks(snow::SNOW_BLOCK_ID, &BlockStates::new(), shovel, 0),
            vec![ItemStack::new(crate::items::materials::SNOWBALL_ID, 9)]
        );
        assert_eq!(
            drop_stacks(snow::SNOW_BLOCK_ID, &BlockStates::new(), None, 0),
            Vec::new()
        );
    }

    #[test]
    fn snow_and_the_snow_block_are_placed_and_only_snow_is_passable() {
        // specification/ITEMS.md, Block items: snow and the snow block.
        assert!(is_placeable(snow::SNOW_ID));
        assert!(is_placeable(snow::SNOW_BLOCK_ID));
        use crate::player::ground::Collision;
        use crate::world::block_kinds::collision_of;
        assert_eq!(collision_of(snow::SNOW_ID), Collision::Passable);
        assert_eq!(collision_of(snow::SNOW_BLOCK_ID), Collision::FULL);
    }

    #[test]
    fn every_plant_shows_its_own_picture_on_every_face() {
        for plant in Plant::ALL {
            for face in [Face::Top, Face::Bottom, Face::Side] {
                assert_eq!(
                    face_texture(plant.id(), face).as_deref(),
                    Some(plant.texture()),
                    "{plant:?} {face:?}"
                );
            }
        }
    }
}

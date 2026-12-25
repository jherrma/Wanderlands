//! The breaking and placing rules of a block kind, asked by its full id:
//! whether it can be broken, how long that takes, what it gives, whether the
//! player can place it and which texture it shows. How a block is broken and what
//! it gives is in the scripts (`data/scripts/core/blocks.lua`, `breaking.lua`); the
//! rest is read from the block's own table (`def`, `kinds`). Kinds whose placing
//! needs a state the world does not keep yet, such as stairs, cannot be placed.

use std::time::Duration;

use bevy::math::IVec3;

use crate::blocks::def::Face;
use crate::blocks::family::{Family, family};
use crate::blocks::kinds::bed;
use crate::blocks::kinds::bedrock::BEDROCK;
use crate::blocks::kinds::chest::CHEST;
use crate::blocks::kinds::cloud::CLOUD;
use crate::blocks::kinds::crops::{self, Crop};
use crate::blocks::kinds::door;
use crate::blocks::kinds::furnace;
use crate::blocks::kinds::glass;
use crate::blocks::kinds::leaves::{self, Leaves};
use crate::blocks::kinds::sapling::{SAPLING_ID, Sapling};
use crate::blocks::kinds::snow;
use crate::blocks::kinds::stairs::Stairs;
use crate::blocks::kinds::torch;
use crate::blocks::kinds::wood::{Log, WoodBlock, WoodKind};
use crate::blocks::state::BlockStates;
use crate::blocks::tree_type::{TreeType, tree_of};
use crate::ids::{block_of_item, parse_id};
use crate::items::stack::ItemStack;
use crate::items::tools::Tool;
use crate::modes::GameMode;
use crate::scripting::content::active;
use crate::tick::TICK;
use crate::worldgen::seed::{SplitMix64, mix};

/// The id of water (`game-mechanics/BLOCKS.md`, Ids).
pub const WATER_ID: &str = "wanderlands:fluid:water";
/// The id of lava (`game-mechanics/BLOCKS.md`, Ids).
pub const LAVA_ID: &str = "wanderlands:fluid:lava";

/// How long breaking the block `id` takes with `tool` (`None` is the hand)
/// in `mode`, or `None` if it is never broken. Bedrock, the cloud, water
/// and lava are never broken, whatever breaks them and in every game mode
/// (`game-mechanics/BREAKING-TIMES.md`, row "Bedrock, water, lava";
/// `specification/GAME-MODES.md`, Creative).
pub fn break_time(id: &str, tool: Option<Tool>, mode: GameMode) -> Option<Duration> {
    let ticks = active().break_ticks(id, tool, mode)?;
    Some(TICK.saturating_mul(ticks))
}

/// Whether the cackler's blast leaves the block `id` whole, as the scripts
/// define it: bedrock and obsidian survive it (`specification/MOBS.md`, The
/// cackler's blast), and so does what is never broken, whatever breaks it:
/// lava, the cloud, water, and a block the game does not know.
pub fn survives_blast(id: &str) -> bool {
    active()
        .block_data(id)
        .is_none_or(|data| data.survives_blast)
}

/// A tool with which the block `id` gives its drop, if it gives any
/// (`game-mechanics/BLOCKS.md`, Blocks: drops and tools); `None` for the hand,
/// where that gets the same.
pub fn right_tool(id: &str) -> Option<Tool> {
    active().breaking(id)?.right_tool()
}

/// Every stack breaking the block `id` in the states `states` with `tool`
/// gives, none when it gives nothing. `roll` is 64 random bits for what goes
/// by chance, as the flint of gravel or the wheat seeds of high grass.
pub fn drop_stacks(
    id: &str,
    states: &BlockStates,
    tool: Option<Tool>,
    roll: u64,
) -> Vec<ItemStack> {
    let Some(breaking) = active().breaking(id) else {
        return Vec::new();
    };
    if breaking.drops.apart {
        let mut numbers = SplitMix64(roll);
        breaking.given(states, tool, || numbers.next_u64())
    } else {
        breaking.given(states, tool, || roll)
    }
}

/// Every stack the block `id` in the states `states` gives when it goes by
/// itself, as leaves that decay: what the right tool gets of it
/// (`game-mechanics/MISC.md`, Trees: leaves and saplings). `next` gives the draws
/// for what goes by chance.
pub fn drops_by_itself(
    id: &str,
    states: &BlockStates,
    next: impl FnMut() -> u64,
) -> Vec<ItemStack> {
    let breaking = active().breaking(id);
    breaking.map_or_else(Vec::new, |breaking| {
        breaking.given(states, breaking.right_tool(), next)
    })
}

/// The random bits for what goes by chance at `pos` after `now` ticks of play,
/// such as the drop of gravel or of high grass: the same on every platform, with
/// no clock, and others at the same place at another time.
pub fn drop_roll(pos: IVec3, now: u64) -> u64 {
    let place = (u64::from(pos.x as u32) << 32 | u64::from(pos.z as u32))
        ^ u64::from(pos.y as u32).rotate_left(21);
    mix(SplitMix64(place).next_u64() ^ now)
}

/// Whether the player can place the block `id`, by the placeable flag of its
/// table. A kind whose flag is open in the game spec is not placeable, and
/// so is a kind whose placing is not answered here yet, such as stairs.
pub fn is_placeable(id: &str) -> bool {
    match family(id) {
        Family::Table(block) => block.placeable,
        Family::Stone(block) => block.placeable == Some(true),
        Family::Fence(block) => block.placeable,
        Family::Furnace => furnace::properties().placeable,
        Family::Chest => CHEST.placeable,
        // Logs and planks of every tree type are placed alike.
        Family::Wood(kind) => WoodBlock::all().any(|wood| wood.kind == kind && wood.is_placeable()),
        Family::Plant(plant) => plant.is_placeable() == Some(true),
        Family::Bedrock => BEDROCK.placeable,
        Family::Glass => glass::PLACEABLE,
        Family::Snow | Family::SnowBlock => true,
        Family::Torch => torch::PLACEABLE,
        Family::Door => true,
        Family::Bed => bed::BED.placeable,
        Family::Leaves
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
/// one. Only kinds of the block tables, the furnace, the chest and the bed
/// have faces that differ; every other kind shows the same texture on every
/// face.
pub fn face_texture(id: &str, face: Face) -> Option<String> {
    match family(id) {
        Family::Table(block) => block.face_texture(face).map(str::to_owned),
        Family::Stone(block) => {
            parse_id(block.id).map(|id| format!("{}:block/{}", id.namespace, id.descriptor))
        }
        Family::Plant(plant) => Some(plant.texture().to_owned()),
        Family::Bedrock => Some(BEDROCK.texture.to_owned()),
        Family::Cloud => Some(CLOUD.texture.to_owned()),
        Family::Glass => Some(glass::TEXTURE.to_owned()),
        Family::Snow => Some(snow::TEXTURE.to_owned()),
        Family::SnowBlock => Some(snow::BLOCK_TEXTURE.to_owned()),
        Family::Torch => Some(torch::TEXTURE.to_owned()),
        Family::Furnace => Some(
            match face {
                Face::Top | Face::Bottom => furnace::TOP_TEXTURE,
                Face::Side => furnace::SIDE_TEXTURE,
            }
            .to_owned(),
        ),
        Family::Chest => CHEST.face_texture(face).map(str::to_owned),
        Family::Fence(block) => Some(block.texture.to_owned()),
        // The lower half stands for the door; the drawn world shows each
        // half its own.
        Family::Door => Some(door::LOWER_TEXTURE.to_owned()),
        Family::Bed => Some(
            match face {
                Face::Top => bed::TOP_TEXTURE,
                Face::Side => bed::SIDE_TEXTURE,
                // The frame's underside: the oak planks.
                Face::Bottom => WoodBlock {
                    kind: WoodKind::Planks,
                    tree: TreeType::Oak,
                }
                .texture(),
            }
            .to_owned(),
        ),
        Family::StoneStairs => Stairs::Stone.texture().map(str::to_owned),
        // Their look follows their tree type: see [`block_face_texture`].
        Family::Wood(_)
        | Family::Leaves
        | Family::WoodenStairs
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
    // An item shows the texture of the block it stands for (`game-mechanics/BLOCKS.md`, Ids).
    let block = block_of_item(id);
    block_face_texture(block.as_deref().unwrap_or(id), states, face)
}

/// The logical name of the texture `face` of the block `id` in the states
/// `states` shows, if it has one. Where a block's look follows a state, it
/// follows it here: logs, planks and leaves show their tree type (a log its
/// rings on the top and the bottom), saplings and wooden stairs their tree
/// type too, a crop its growth stage, tilled dirt whether it is wet. A block of these kinds given no tree
/// type is oak (`specification/BLOCKS.md`, Trees: Oak). Every other kind
/// shows the texture of [`face_texture`].
pub fn block_face_texture(id: &str, states: &BlockStates, face: Face) -> Option<String> {
    let tree = tree_of(states);
    if let (leaves::ID, Some(tree)) = (id, tree) {
        return Some(Leaves { tree }.texture().to_owned());
    }
    if let Some(crop) = Crop::from_id(id) {
        return Some(crop.texture(crops::stage(states)).to_owned());
    }
    if id == crops::TILLED_DIRT_ID && crops::is_wet(states) {
        let wet = match face {
            Face::Top => crops::WET_TOP_TEXTURE,
            Face::Bottom | Face::Side => crops::WET_SIDE_TEXTURE,
        };
        return Some(wet.to_owned());
    }
    if let Some(tree) = tree {
        if id == SAPLING_ID {
            return Some(Sapling { tree }.texture().to_owned());
        }
        if id == Stairs::WOODEN_ID {
            return Stairs::Wooden(tree).texture().map(str::to_owned);
        }
    }
    let wood = WoodKind::from_id(id)
        .zip(tree)
        .map(|(kind, tree)| WoodBlock { kind, tree });
    match wood {
        Some(WoodBlock {
            kind: WoodKind::Log,
            tree,
        }) if face != Face::Side => Some(Log::top_texture(tree).to_owned()),
        Some(wood) => Some(wood.texture().to_owned()),
        None => face_texture(id, face),
    }
}

/// The one stack the block `id` gives to `tool` when nothing that goes by
/// chance comes, for the tests of the block kinds.
#[cfg(test)]
pub(crate) fn drop(id: &str, tool: Option<Tool>) -> Option<(&'static str, u32)> {
    let stacks = drop_stacks(id, &BlockStates::new(), tool, 1);
    assert!(stacks.len() < 2, "{id} gives {stacks:?}");
    stacks
        .first()
        .map(|stack| (crate::ids::intern(&stack.id), stack.count))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::def;
    use crate::blocks::kinds::bed::BED;
    use crate::blocks::kinds::furnace::FURNACE_ID;
    use crate::blocks::kinds::plants::{Flower, Plant, WHEAT_SEEDS_ID};
    use crate::blocks::kinds::sapling::SAPLING_ITEM_ID;
    use crate::blocks::kinds::stone::{COBBLESTONE_ITEM_ID, STONE_ID};
    use crate::blocks::state::tree_states;
    use crate::crafting::recipes::STICK_ID;
    use crate::items::tools::{Material, ToolClass};

    const DIRT: &str = "wanderlands:block:dirt";
    const WOODEN_PICKAXE: Option<Tool> = Some(Tool {
        class: ToolClass::Pickaxe,
        material: Material::Wood,
    });

    fn ms(millis: u64) -> Option<Duration> {
        Some(Duration::from_millis(millis))
    }

    #[test]
    fn stone_with_a_wooden_pickaxe_takes_1_15_s_and_gives_cobblestone() {
        // game-mechanics/BREAKING-TIMES.md, row "Stone", Wood: 1.15.
        assert_eq!(
            break_time(STONE_ID, WOODEN_PICKAXE, GameMode::Survival),
            ms(1150)
        );
        assert_eq!(
            drop(STONE_ID, WOODEN_PICKAXE),
            Some((COBBLESTONE_ITEM_ID, 1))
        );
    }

    #[test]
    fn in_creative_every_breakable_block_breaks_at_once() {
        // specification/GAME-MODES.md, Creative.
        for id in [
            DIRT,
            STONE_ID,
            "wanderlands:block:iron_ore",
            FURNACE_ID,
            BED.id,
        ] {
            for tool in [None, WOODEN_PICKAXE] {
                assert_eq!(
                    break_time(id, tool, GameMode::Creative),
                    Some(Duration::ZERO),
                    "{id} with {tool:?}"
                );
            }
        }
    }

    const PLANKS: &str = "wanderlands:block:planks";
    const LEAVES: &str = "wanderlands:block:leaves";
    const IRON_SCISSORS: Option<Tool> = Some(Tool {
        class: ToolClass::Scissors,
        material: Material::Iron,
    });

    // specification/ITEMS.md, Wood and planks: the planks of every tree
    // type are one item kind with a tree-type state, and a broken planks
    // block gives planks of its own tree type.
    #[test]
    fn broken_planks_give_planks_of_their_tree_type() {
        for tree in ["oak", "birch", "beech", "pine"] {
            let states = tree_states(tree);
            assert_eq!(
                drop_stacks(PLANKS, &states, None, 0),
                vec![ItemStack::of_block(PLANKS, 1).with_states(states.clone())],
                "{tree}"
            );
        }
    }

    #[test]
    fn a_chest_gives_itself_to_the_hand_and_to_every_tool() {
        // game-mechanics/BLOCKS.md, Blocks: drops and tools, Chest; its item
        // has no states, whichever way the chest faced.
        let chest = "wanderlands:block:chest";
        let facing = crate::blocks::kinds::chest::placed_states(0.0);
        for tool in [None, WOODEN_PICKAXE, IRON_SCISSORS] {
            assert_eq!(
                drop_stacks(chest, &facing, tool, 0),
                vec![ItemStack::new("wanderlands:item:chest", 1)],
                "{tool:?}"
            );
        }
    }

    // specification/ITEMS.md, What an item is: only a kind with states has
    // them; a block of another kind gives its item with none.
    #[test]
    fn a_block_of_a_kind_without_a_tree_type_gives_an_item_with_no_state() {
        assert_eq!(
            drop_stacks(DIRT, &tree_states("oak"), None, 0),
            vec![ItemStack::of_block(DIRT, 1)]
        );
    }

    /// How many of `rolls` broken leaves blocks, broken with `tool`, give a
    /// sapling, sticks, and both.
    fn leaf_drop_counts(tool: Option<Tool>, rolls: u64) -> (u64, u64, u64) {
        let (mut saplings, mut sticks, mut both) = (0, 0, 0);
        for roll in 0..rolls {
            let stacks = drop_stacks(LEAVES, &tree_states("birch"), tool, roll);
            let sapling = stacks.iter().any(|stack| stack.id == SAPLING_ITEM_ID);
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
                let sapling =
                    stack.id == SAPLING_ITEM_ID && stack.count == 1 && stack.states == birch;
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
            !is_placeable("wanderlands:block:coal_ore"),
            "an ore's flag is open, so it is not placed"
        );
        assert!(!is_placeable(WATER_ID), "water has no table here");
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

    /// Every breaker: the hand and a tool of every class.
    fn every_breaker() -> Vec<Option<Tool>> {
        [
            ToolClass::Pickaxe,
            ToolClass::Axe,
            ToolClass::Shovel,
            ToolClass::Hoe,
            ToolClass::Sword,
            ToolClass::Scissors,
            ToolClass::Lighter,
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
    fn every_plant_breaks_at_once_in_both_modes() {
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
    fn a_broken_sapling_gives_one_sapling_of_its_own_tree_type() {
        // specification/BLOCKS.md, Soft blocks give their drop by hand and
        // Tree type rule; game-mechanics/BLOCKS.md, Blocks: drops and tools.
        for tree in TreeType::ALL {
            let states = tree_states(tree.state_value());
            for tool in every_breaker() {
                assert_eq!(
                    drop_stacks(SAPLING_ID, &states, tool, 0),
                    vec![ItemStack::new(SAPLING_ITEM_ID, 1).with_states(states.clone())],
                    "{tree:?} with {tool:?}"
                );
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
                    drop_stacks(id, &BlockStates::new(), tool, u64::MAX),
                    vec![ItemStack::of_block(id, 1)],
                    "{id} with {tool:?}"
                );
            }
        }
        for roll in [0, u64::MAX] {
            assert_eq!(
                drop_stacks(Plant::Grass.id(), &BlockStates::new(), None, roll),
                vec![]
            );
        }
    }

    #[test]
    fn broken_high_grass_gives_wheat_seeds_by_its_roll() {
        // game-mechanics/BLOCKS.md, Blocks: drops and tools: 1 wheat seeds
        // with a chance of 50 percent, otherwise nothing.
        let id = Plant::HighGrass.id();
        assert_eq!(
            drop_stacks(id, &BlockStates::new(), None, 0),
            vec![ItemStack::new(WHEAT_SEEDS_ID, 1)]
        );
        assert_eq!(drop_stacks(id, &BlockStates::new(), None, u64::MAX), vec![]);
    }

    #[test]
    fn tilled_dirt_breaks_like_dirt_gives_dirt_and_is_not_placed() {
        // game-mechanics/BLOCKS.md and BREAKING-TIMES.md, rows "Tilled dirt".
        let tilled = crops::TILLED_DIRT_ID;
        for tool in every_breaker() {
            assert_eq!(
                break_time(tilled, tool, GameMode::Survival),
                break_time("wanderlands:block:dirt", tool, GameMode::Survival),
                "{tool:?}"
            );
            assert_eq!(
                drop(tilled, tool),
                Some(("wanderlands:item:dirt", 1)),
                "{tool:?}"
            );
        }
        assert!(!is_placeable(tilled), "made only with a hoe");
        for crop in Crop::ALL {
            assert!(!is_placeable(crop.id()), "{crop:?} is planted, not placed");
        }
    }

    #[test]
    fn a_block_given_no_tree_type_looks_like_oak() {
        // specification/BLOCKS.md, Trees: Oak: whatever has a tree type and
        // is given none is oak.
        let oak = tree_states("oak");
        for id in [
            WoodKind::Log.id(),
            WoodKind::Planks.id(),
            leaves::ID,
            SAPLING_ID,
            Stairs::WOODEN_ID,
        ] {
            for face in [Face::Top, Face::Bottom, Face::Side] {
                let plain = block_face_texture(id, &BlockStates::new(), face);
                assert!(plain.is_some(), "{id} {face:?} shows a texture");
                assert_eq!(plain, block_face_texture(id, &oak, face), "{id} {face:?}");
            }
        }
    }
}

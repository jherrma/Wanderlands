//! The breaking and placing rules of a block kind, asked by its full id:
//! whether it can be broken, how long that takes, what it gives, whether the
//! player can place it and which texture it shows. Each answer is read from
//! the block's own table (`def`, `kinds`); nothing here states a time, a drop
//! or a property of its own.
//!
//! Logs, planks and leaves break by their id alone: their tree type changes
//! only their look, not their breaking time or what they give (issue #522).
//! A broken log or planks block gives the item of its kind; the item does not
//! carry the tree type yet (issue #152). Kinds whose rules need a state the
//! world does not keep yet (saplings, wooden stairs, the facing of stairs,
//! the growth of plants) are not answered here yet: they never break and
//! cannot be placed until the world holds their state.

use std::time::Duration;

use crate::blocks::def::{self, BlockDef, Face};
use crate::blocks::kinds::bed::{self, BED};
use crate::blocks::kinds::bedrock::BEDROCK;
use crate::blocks::kinds::fence;
use crate::blocks::kinds::furnace::{self, FURNACE_ID};
use crate::blocks::kinds::leaves;
use crate::blocks::kinds::stone;
use crate::blocks::kinds::wood::WoodKind;
use crate::blocks::kinds::workbench::WORKBENCH;
use crate::items::tools::Tool;
use crate::modes::GameMode;

/// The id of water (`game-mechanics/BLOCKS.md`, Ids).
pub const WATER_ID: &str = "wanderlands:fluid_water";
/// The id of lava (`game-mechanics/BLOCKS.md`, Ids).
pub const LAVA_ID: &str = "wanderlands:fluid_lava";

/// Kinds that are never broken, whatever breaks them and in every game mode
/// (`game-mechanics/BREAKING-TIMES.md`, row "Bedrock, water, lava";
/// `specification/GAME-MODES.md`, Creative).
fn never_broken(id: &str) -> bool {
    (id == BEDROCK.id && !BEDROCK.breakable) || id == WATER_ID || id == LAVA_ID
}

/// The kinds of the block table (`def::BLOCKS`) and the workbench, which
/// shares its shape.
fn table_block(id: &str) -> Option<&'static BlockDef> {
    def::block(id).or((id == WORKBENCH.id).then_some(&WORKBENCH))
}

/// How long breaking the block `id` takes with `tool` (`None` is the hand)
/// in `mode`, or `None` if it is never broken.
pub fn break_time(id: &str, tool: Option<Tool>, mode: GameMode) -> Option<Duration> {
    if never_broken(id) {
        return None;
    }
    if let Some(block) = table_block(id) {
        return Some(def::break_time(block, tool, mode));
    }
    if let Some(block) = stone::stone_block(id) {
        return Some(stone::break_time(block, tool, mode));
    }
    if let Some(block) = fence::fence(id) {
        return Some(fence::break_time(block, tool, mode));
    }
    if id == FURNACE_ID {
        return Some(furnace::break_time(tool, mode));
    }
    if id == BED.id {
        return Some(bed::break_time(tool, mode));
    }
    if let Some(wood) = WoodKind::from_id(id) {
        return Some(wood.break_time(tool, mode));
    }
    if id == leaves::ID {
        return Some(leaves::break_time(tool, mode));
    }
    None
}

/// What breaking the block `id` with `tool` gives: the item's full id and
/// the count, or `None` when it gives nothing.
pub fn drop(id: &str, tool: Option<Tool>) -> Option<(&'static str, u32)> {
    if never_broken(id) {
        return None;
    }
    if let Some(block) = table_block(id) {
        return Some(def::drops(block, tool));
    }
    if let Some(block) = stone::stone_block(id) {
        return stone::drops(block, tool);
    }
    if let Some(block) = fence::fence(id) {
        return Some(fence::drops(block, tool));
    }
    if id == BED.id {
        return Some(bed::drops(tool));
    }
    // Logs and planks give one of themselves to the hand and every tool
    // (`WoodBlock::drops`). Leaves give nothing but to the scissors
    // (`Leaves::drops`), whose chance drops are not drawn here yet: no
    // scissors can be held in the game so far.
    if let Some(wood) = WoodKind::from_id(id) {
        return Some((wood.id(), 1));
    }
    None
}

/// Whether the player can place the block `id`, by the placeable flag of its
/// table. A kind whose flag is open in the game spec is not placeable.
pub fn is_placeable(id: &str) -> bool {
    if let Some(block) = table_block(id) {
        return block.placeable;
    }
    if let Some(block) = stone::stone_block(id) {
        return block.placeable == Some(true);
    }
    if let Some(block) = fence::fence(id) {
        return block.placeable;
    }
    if id == FURNACE_ID {
        return furnace::properties().placeable;
    }
    id == BEDROCK.id && BEDROCK.placeable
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
    if let Some(block) = table_block(id) {
        return block.face_texture(face).map(str::to_owned);
    }
    if id == BEDROCK.id {
        return Some(BEDROCK.texture.to_owned());
    }
    stone::stone_block(id).map(|block| block.id.replacen(':', ":block/", 1))
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::blocks::kinds::stone::{COBBLESTONE_ID, STONE_ID};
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
}

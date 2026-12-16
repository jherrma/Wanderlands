//! The workbench block (issue #133): its properties, drop and breaking times,
//! and what using it opens.
//!
//! The block registry (issue #14) is not on `main` yet, so the workbench is a
//! row of the same `BlockDef` shape as dirt and the grass block (`blocks`),
//! kept in its own file. Every value comes from the game spec:
//! `specification/BLOCKS.md` (Workbench), `game-mechanics/BLOCKS.md` (ids,
//! properties, drops and tools), `game-mechanics/BREAKING-TIMES.md` (Breaking
//! times) and `game-mechanics/RECIPES.md` (Recipes: grids).
//!
//! Using it with the right mouse button opens the workbench screen
//! (`crate::player::placing`); its grid is the crafting grid of the
//! inventory (`crate::inventory`) while the screen is open.

#![allow(dead_code, reason = "the furnace that burns it is not written yet")]

use std::time::Duration;

use crate::app_state::InGameOverlay;
use crate::blocks::def::{BlockDef, SideAndBottom};

use crate::items::tools::ToolClass;

use crate::blocks::times::{self, WOODEN_BLOCK_BURN_TICKS};
use crate::tick::TICK;

/// The full id of the workbench (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
pub const WORKBENCH_ID: &str = "wanderlands:workbench";

/// The workbench. Its breaking times follow from its hardness
/// (`game-mechanics/BREAKING-TIMES.md`, row "Workbench").
pub const WORKBENCH: BlockDef = BlockDef {
    id: WORKBENCH_ID,
    // game-mechanics/BLOCKS.md, Blocks: properties: solid, full, not
    // transparent, placeable, no light.
    solid: true,
    opaque: true,
    placeable: true,
    light: 0,
    falls: false,
    // game-mechanics/BLOCKS.md marks the drop "open: itself, to confirm"
    // (issue #93); the hand gives it (specification/BLOCKS.md, soft blocks).
    drop: WORKBENCH_ID,
    faster_with: ToolClass::Axe,
    hardness: times::HARDNESS_2_5,
    // Its own faces (issue #595): a work surface on top, a bench with a
    // hammer on the sides, plain oak planks below.
    texture: Some("wanderlands:block/workbench_top"),
    faces: Some(SideAndBottom {
        side: "wanderlands:block/workbench_side",
        bottom: "wanderlands:block/oak_planks",
    }),
};

/// How long one workbench burns as fuel in the furnace: 15 s, as long as a
/// fence (`WOODEN_BLOCK_BURN_TICKS`; `game-mechanics/FURNACE.md`, Fuel).
pub fn burn_time() -> Duration {
    TICK * WOODEN_BLOCK_BURN_TICKS
}

/// The workbench grid is 3 by 3 slots (`game-mechanics/RECIPES.md`, Recipes: grids).
pub const GRID_WIDTH: usize = 3;
/// See [`GRID_WIDTH`].
pub const GRID_HEIGHT: usize = 3;

/// Using a placed block with the right mouse button: a workbench opens its
/// screen, with its 3 by 3 crafting grid (`specification/BLOCKS.md`,
/// Workbench). The grid belongs to the open screen, not to the block: the
/// workbench keeps no items of its own (`game-mechanics/BLOCKS.md`, Blocks:
/// properties, Holds items). `None` for every other block id.
pub fn use_block(id: &str) -> Option<InGameOverlay> {
    (id == WORKBENCH_ID).then_some(InGameOverlay::Workbench)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::def::{break_time, drops};
    use crate::ids::{BASE_NAMESPACE, is_valid_id};
    use crate::items::tools::{Material, Tool};
    use crate::modes::GameMode;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const MATERIALS: [Material; 6] = [
        Material::Wood,
        Material::Stone,
        Material::Copper,
        Material::Iron,
        Material::Gold,
        Material::Diamond,
    ];
    const OTHER_CLASSES: [ToolClass; 5] = [
        ToolClass::Pickaxe,
        ToolClass::Shovel,
        ToolClass::Hoe,
        ToolClass::Sword,
        ToolClass::Scissors,
    ];

    fn axe(material: Material) -> Option<Tool> {
        Some(Tool {
            class: ToolClass::Axe,
            material,
        })
    }

    #[test]
    fn the_workbench_has_the_id_of_the_game_spec() {
        // game-mechanics/BLOCKS.md, Blocks: ids and states.
        assert_eq!(WORKBENCH.id, "wanderlands:workbench");
        assert!(is_valid_id(WORKBENCH.id), "the id follows the id rules");
        assert_eq!(WORKBENCH.id.split(':').next(), Some(BASE_NAMESPACE));
    }

    #[test]
    fn the_workbench_is_solid_opaque_placeable_and_dark() {
        // game-mechanics/BLOCKS.md, Blocks: properties.
        let def: &BlockDef = &WORKBENCH;
        assert!(def.solid, "the workbench is solid");
        assert!(def.opaque, "the workbench is not transparent");
        assert!(def.placeable, "the workbench can be placed");
        assert_eq!(def.light, 0, "the workbench gives no light");
    }

    #[test]
    fn broken_by_hand_the_workbench_gives_itself() {
        // specification/BLOCKS.md: a soft block gives its drop by hand;
        // game-mechanics/BLOCKS.md proposes the drop "itself, to confirm".
        assert_eq!(drops(&WORKBENCH, None), (WORKBENCH_ID, 1));
        for class in OTHER_CLASSES.into_iter().chain([ToolClass::Axe]) {
            for material in MATERIALS {
                let tool = Some(Tool { class, material });
                assert_eq!(drops(&WORKBENCH, tool), (WORKBENCH_ID, 1));
            }
        }
    }

    #[test]
    fn breaking_times_match_the_table() {
        // game-mechanics/BREAKING-TIMES.md, row "Workbench".
        assert_eq!(
            break_time(&WORKBENCH, None, GameMode::Survival),
            Duration::from_millis(3750)
        );
        let expected = [1900, 950, 750, 650, 350, 500];
        for (material, millis) in MATERIALS.into_iter().zip(expected) {
            assert_eq!(
                break_time(&WORKBENCH, axe(material), GameMode::Survival),
                Duration::from_millis(millis),
                "{material:?} axe on the workbench"
            );
        }
    }

    #[test]
    fn tools_of_other_classes_take_the_hand_time() {
        let hand = break_time(&WORKBENCH, None, GameMode::Survival);
        for class in OTHER_CLASSES {
            for material in MATERIALS {
                let tool = Some(Tool { class, material });
                assert_eq!(
                    break_time(&WORKBENCH, tool, GameMode::Survival),
                    hand,
                    "{class:?} of {material:?} on the workbench"
                );
            }
        }
    }

    #[test]
    fn the_workbench_burns_for_15_seconds() {
        // game-mechanics/FURNACE.md, Fuel.
        assert_eq!(burn_time(), Duration::from_secs(15));
    }

    #[test]
    fn using_the_workbench_opens_the_workbench_screen() {
        // specification/BLOCKS.md, Workbench: using it opens the larger
        // crafting grid.
        assert_eq!(use_block(WORKBENCH_ID), Some(InGameOverlay::Workbench));
    }

    #[test]
    fn using_another_block_opens_nothing() {
        for id in ["wanderlands:dirt", "wanderlands:planks", "", "workbench"] {
            assert_eq!(use_block(id), None, "{id:?} is not a workbench");
        }
    }
}

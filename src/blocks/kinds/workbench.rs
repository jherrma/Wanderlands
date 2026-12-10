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
//! Right-click use (issue #48) and the crafting itself (issue #159) are not
//! written yet; this file gives them the screen a used workbench opens.

#![allow(
    dead_code,
    reason = "breaking, placing, right-click use and crafting are not written yet"
)]

use std::time::Duration;

use crate::blocks::def::BlockDef;

use crate::items::tools::ToolClass;

use crate::blocks::times::WOODEN_BLOCK_BURN_TICKS;
use crate::tick::TICK;

/// The full id of the workbench (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
pub const WORKBENCH_ID: &str = "wanderlands:workbench";

/// The workbench. Ticks are the seconds of `game-mechanics/BREAKING-TIMES.md`
/// (row "Workbench") divided by 0.05.
pub const WORKBENCH: BlockDef = BlockDef {
    id: WORKBENCH_ID,
    // game-mechanics/BLOCKS.md, Blocks: properties: solid, full, not
    // transparent, placeable, no light.
    solid: true,
    opaque: true,
    placeable: true,
    light: 0,
    // game-mechanics/BLOCKS.md marks the drop "open: itself, to confirm"
    // (issue #93); the hand gives it (specification/BLOCKS.md, soft blocks).
    drop: WORKBENCH_ID,
    faster_with: ToolClass::Axe,
    // 3.75 s; axe 1.9, 0.95, 0.75, 0.65, 0.35, 0.5 s.
    hand_ticks: 75,
    tool_ticks: [38, 19, 15, 13, 7, 10],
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

/// An item stack in a slot: the item's full id and the count.
pub type Stack = (&'static str, u32);

/// The screen a used workbench opens: its 3 by 3 crafting grid. The grid
/// belongs to the open screen, not to the block: the workbench keeps no
/// items of its own (`game-mechanics/BLOCKS.md`, Blocks: properties, Holds items).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkbenchScreen {
    grid: [Option<Stack>; GRID_WIDTH * GRID_HEIGHT],
}

impl WorkbenchScreen {
    /// A newly opened screen: its grid is always empty.
    fn open() -> Self {
        WorkbenchScreen {
            grid: [None; GRID_WIDTH * GRID_HEIGHT],
        }
    }

    /// The grid's width and height, in slots.
    pub fn size(&self) -> (usize, usize) {
        (GRID_WIDTH, GRID_HEIGHT)
    }

    /// The slot in `column` and `row`, counted from the top left; `None`
    /// outside the grid.
    pub fn slot(&self, column: usize, row: usize) -> Option<&Option<Stack>> {
        self.grid.get(Self::index(column, row)?)
    }

    /// The slot in `column` and `row`, to put items in or take them out;
    /// `None` outside the grid.
    pub fn slot_mut(&mut self, column: usize, row: usize) -> Option<&mut Option<Stack>> {
        self.grid.get_mut(Self::index(column, row)?)
    }

    /// Closes the screen. Returns the items left in the grid, which go back
    /// to the player (`specification/RECIPES.md`, Crafting); the workbench
    /// keeps none of them.
    pub fn close(self) -> Vec<Stack> {
        self.grid.into_iter().flatten().collect()
    }

    fn index(column: usize, row: usize) -> Option<usize> {
        (column < GRID_WIDTH && row < GRID_HEIGHT).then_some(row * GRID_WIDTH + column)
    }
}

/// Using a placed block with the right mouse button: a workbench opens its
/// crafting grid (`specification/BLOCKS.md`, Workbench). `None` for every
/// other block id.
pub fn use_block(id: &str) -> Option<WorkbenchScreen> {
    (id == WORKBENCH_ID).then(WorkbenchScreen::open)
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

    #[expect(
        clippy::panic,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn opened() -> WorkbenchScreen {
        match use_block(WORKBENCH_ID) {
            Some(screen) => screen,
            None => panic!("using a workbench opens no screen"),
        }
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
    fn using_the_workbench_opens_a_3_by_3_grid() {
        // game-mechanics/RECIPES.md, Recipes: grids.
        let screen = opened();
        assert_eq!(screen.size(), (3, 3));
        for row in 0..3 {
            for column in 0..3 {
                assert_eq!(
                    screen.slot(column, row),
                    Some(&None),
                    "slot {column}, {row}"
                );
            }
        }
        assert_eq!(screen.slot(3, 0), None, "no fourth column");
        assert_eq!(screen.slot(0, 3), None, "no fourth row");
    }

    #[test]
    fn using_another_block_opens_nothing() {
        for id in ["wanderlands:dirt", "wanderlands:planks", "", "workbench"] {
            assert_eq!(use_block(id), None, "{id:?} is not a workbench");
        }
    }

    #[test]
    fn closing_gives_back_the_items_left_in_the_grid() {
        // specification/RECIPES.md: items left in the grid go back to the player.
        let mut screen = opened();
        for (column, row, stack) in [
            (0, 0, ("wanderlands:planks", 3)),
            (2, 2, ("wanderlands:stick", 2)),
        ] {
            if let Some(slot) = screen.slot_mut(column, row) {
                *slot = Some(stack);
            }
        }
        let mut back = screen.close();
        back.sort_unstable();
        assert_eq!(
            back,
            vec![("wanderlands:planks", 3), ("wanderlands:stick", 2)]
        );
    }

    #[test]
    fn after_closing_the_workbench_holds_no_items() {
        let mut screen = opened();
        if let Some(slot) = screen.slot_mut(1, 1) {
            *slot = Some(("wanderlands:planks", 4));
        }
        let _ = screen.close();
        assert!(
            opened().close().is_empty(),
            "a reopened workbench shows an empty grid"
        );
    }
}

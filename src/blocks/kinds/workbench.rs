//! The workbench block (issue #133): what using it opens. Its properties, drop
//! and breaking times are in the block table (`data/scripts/core/blocks.lua`).
//!
//! Every value comes from the game spec: `specification/BLOCKS.md` (Workbench),
//! `game-mechanics/BLOCKS.md` (ids, properties, drops and tools),
//! `game-mechanics/BREAKING-TIMES.md` (Breaking times) and
//! `game-mechanics/RECIPES.md` (Recipes: grids).
//!
//! Using it with the right mouse button opens the workbench screen
//! (`crate::player::placing`); its grid is the crafting grid of the
//! inventory (`crate::inventory`) while the screen is open.

/// The full id of the workbench (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
pub const WORKBENCH_ID: &str = "wanderlands:block:workbench";

/// The workbench grid is 3 by 3 slots (`game-mechanics/RECIPES.md`, Recipes: grids).
pub const GRID_WIDTH: usize = 3;
/// See [`GRID_WIDTH`].
pub const GRID_HEIGHT: usize = 3;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::breaking::drop;
    use crate::items::tools::{Material, Tool, ToolClass};

    const MATERIALS: [Material; 6] = [
        Material::Wood,
        Material::Stone,
        Material::Copper,
        Material::Iron,
        Material::Gold,
        Material::Diamond,
    ];
    const OTHER_CLASSES: [ToolClass; 6] = [
        ToolClass::Pickaxe,
        ToolClass::Shovel,
        ToolClass::Hoe,
        ToolClass::Sword,
        ToolClass::Scissors,
        ToolClass::Lighter,
    ];

    #[test]
    fn broken_by_hand_the_workbench_gives_itself() {
        // specification/BLOCKS.md: a soft block gives its drop by hand;
        // game-mechanics/BLOCKS.md proposes the drop "itself, to confirm".
        let itself = Some(("wanderlands:item:workbench", 1));
        assert_eq!(drop(WORKBENCH_ID, None), itself);
        for class in OTHER_CLASSES.into_iter().chain([ToolClass::Axe]) {
            for material in MATERIALS {
                let tool = Some(Tool { class, material });
                assert_eq!(drop(WORKBENCH_ID, tool), itself);
            }
        }
    }
}

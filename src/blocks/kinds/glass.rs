//! The glass block: a clear, solid, full block. Light and sight pass through
//! it. By hand and with every tool it breaks in 0.45 s and gives nothing, and
//! creative mode breaks it at once. The player places it like any
//! block. It does not burn, and no world generates it.
//!
//! Glass needs no tool and has no tool that is faster on it, so it is not a
//! row of the block table (`def::BLOCKS`), whose rows name a faster tool
//! class; like leaves and the bed it is a kind of its own, and the breaking
//! rules read it from here. Every value comes from the game spec:
//! `specification/BLOCKS.md` (Glass block), `game-mechanics/BLOCKS.md` (Ids,
//! properties, drops and tools) and `game-mechanics/BREAKING-TIMES.md`
//! (Breaking times, row "Glass block, glass pane"). Water and lava never
//! enter it (`specification/FLUIDS.md`); the glass pane block is issue #217.
//! A broken glass block gives nothing, so in survival the furnace, which
//! turns sand into it, is where the player gets it (`specification/RECIPES.md`,
//! The furnace).

use std::time::Duration;

use crate::blocks::times;
use crate::items::tools::Tool;
use crate::modes::GameMode;

/// The id of the glass block (`game-mechanics/BLOCKS.md`, Ids).
pub const ID: &str = "wanderlands:block:glass";

/// The logical name of the glass block's face texture, the same on every
/// face, for the asset lookup.
pub const TEXTURE: &str = "wanderlands:block/glass";

/// Whether the player can place glass (`game-mechanics/BLOCKS.md`,
/// Blocks: properties, column Placeable).
pub const PLACEABLE: bool = true;

/// How long breaking glass takes: the hand time of its hardness, for the hand
/// and for every tool, as no tool is faster on it
/// (`game-mechanics/BREAKING-TIMES.md`, row "Glass block, glass pane": "no
/// faster class; needs no tool"). In creative mode every block breaks at once.
pub fn break_time(_tool: Option<Tool>, mode: GameMode) -> Duration {
    if mode == GameMode::Creative {
        return Duration::ZERO;
    }
    times::HARDNESS_0_3.hand_time(true)
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use std::time::Duration;

    use super::*;
    use crate::blocks::breaking::{break_time, drop};
    use crate::items::tools::{Material, ToolClass};
    use crate::modes::GameMode;
    use crate::player::ground::Collision;
    use crate::world::block_kinds::collision_of;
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
    const CLASSES: [ToolClass; 6] = [
        ToolClass::Pickaxe,
        ToolClass::Axe,
        ToolClass::Shovel,
        ToolClass::Hoe,
        ToolClass::Sword,
        ToolClass::Scissors,
    ];

    /// Every breaker: the hand and each tool class in each material.
    fn every_breaker() -> Vec<Option<Tool>> {
        let tools = CLASSES.into_iter().flat_map(|class| {
            MATERIALS
                .into_iter()
                .map(move |material| Tool { class, material })
        });
        std::iter::once(None).chain(tools.map(Some)).collect()
    }

    #[test]
    fn glass_breaks_in_0_45_s_with_every_tool_of_every_material() {
        // game-mechanics/BREAKING-TIMES.md, row "Glass block, glass pane":
        // 0.45 in every column, Wood to Diamond.
        for tool in every_breaker() {
            assert_eq!(
                break_time(ID, tool, GameMode::Survival),
                Some(Duration::from_millis(450)),
                "{tool:?}"
            );
        }
    }

    #[test]
    fn glass_gives_nothing_with_every_tool() {
        // game-mechanics/BLOCKS.md, Blocks: drops and tools.
        for tool in every_breaker() {
            assert_eq!(drop(ID, tool), None, "{tool:?}");
        }
    }

    #[test]
    fn glass_is_solid_and_fills_the_whole_block() {
        // game-mechanics/BLOCKS.md, Blocks: properties and shapes: solid, a
        // full block.
        assert_eq!(collision_of(ID), Collision::FULL);
    }
}

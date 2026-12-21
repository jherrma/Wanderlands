//! Obsidian (issue #204): a dark, solid, opaque block of volcanic glass. Only
//! the diamond pickaxe gives its drop, itself; the hand and every other tool
//! break it very slowly and give nothing. The player places it like any block.
//!
//! Obsidian shares the shape of stone and the ores (a pickaxe breaks it
//! faster, and it needs a pickaxe of some material to give its drop), so it
//! is one row of their table, `stone::STONE_BLOCKS`, and the breaking rules
//! read it from there. Every value comes from the game spec:
//! `specification/BLOCKS.md` (Breaking rules, Obsidian),
//! `game-mechanics/BLOCKS.md` (Ids, properties, drops and tools),
//! `game-mechanics/OBSIDIAN.md` (Obsidian) and
//! `game-mechanics/BREAKING-TIMES.md` (Breaking times). Where obsidian forms,
//! where water touches still lava, is issue #216.

use crate::blocks::kinds::stone::{Needs, StoneDef};
use crate::blocks::times;

/// The id of obsidian (`game-mechanics/BLOCKS.md`, Ids).
pub const OBSIDIAN_ID: &str = "wanderlands:obsidian";

/// Obsidian (`game-mechanics/BLOCKS.md`, row Obsidian of each table).
pub const OBSIDIAN: StoneDef = StoneDef {
    id: OBSIDIAN_ID,
    solid: true,
    opaque: true,
    placeable: Some(true),
    drop: OBSIDIAN_ID,
    needs: Needs::DiamondPickaxe,
    hardness: times::HARDNESS_50,
};

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).

    use super::*;
    use crate::blocks::breaking::drop;
    use crate::items::tools::{Material, Tool, ToolClass};
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// The column order of the Breaking times table.
    const MATERIALS: [Material; 6] = [
        Material::Wood,
        Material::Stone,
        Material::Copper,
        Material::Iron,
        Material::Gold,
        Material::Diamond,
    ];
    const NOT_PICKAXES: [ToolClass; 5] = [
        ToolClass::Axe,
        ToolClass::Shovel,
        ToolClass::Hoe,
        ToolClass::Sword,
        ToolClass::Scissors,
    ];

    fn pickaxe(material: Material) -> Option<Tool> {
        Some(Tool {
            class: ToolClass::Pickaxe,
            material,
        })
    }

    #[test]
    fn only_the_diamond_pickaxe_gives_one_obsidian() {
        // specification/BLOCKS.md, Breaking rules: Obsidian needs a diamond
        // pickaxe; game-mechanics/OBSIDIAN.md: one obsidian.
        for material in MATERIALS {
            let expected = (material == Material::Diamond).then_some((OBSIDIAN_ID, 1));
            assert_eq!(
                drop(OBSIDIAN_ID, pickaxe(material)),
                expected,
                "{material:?} pickaxe"
            );
        }
    }

    #[test]
    fn the_hand_and_tools_other_than_a_pickaxe_give_nothing() {
        assert_eq!(drop(OBSIDIAN_ID, None), None, "by hand");
        for class in NOT_PICKAXES {
            for material in MATERIALS {
                let tool = Some(Tool { class, material });
                assert_eq!(drop(OBSIDIAN_ID, tool), None, "{tool:?}");
            }
        }
    }
}

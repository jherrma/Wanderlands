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
    use std::time::Duration;

    use super::*;
    use crate::blocks::breaking::{break_time, drop, face_texture, is_placeable};
    use crate::blocks::def::Face;
    use crate::blocks::kinds::stone::stone_block;
    use crate::ids::{BASE_NAMESPACE, is_valid_id};
    use crate::items::tools::{Material, Tool, ToolClass};
    use crate::modes::GameMode;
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

    fn survival(tool: Option<Tool>) -> Option<Duration> {
        break_time(OBSIDIAN_ID, tool, GameMode::Survival)
    }

    fn ms(millis: u64) -> Option<Duration> {
        Some(Duration::from_millis(millis))
    }

    #[test]
    fn obsidian_has_a_valid_id_under_the_base_namespace() {
        assert!(is_valid_id(OBSIDIAN.id));
        assert_eq!(OBSIDIAN.id.split(':').next(), Some(BASE_NAMESPACE));
    }

    #[test]
    fn obsidian_is_a_solid_opaque_block_the_player_places() {
        // game-mechanics/BLOCKS.md, Blocks: properties, row Obsidian.
        // Read as the breaking rules read it: from the table of pickaxe blocks.
        let def = stone_block(OBSIDIAN_ID);
        assert!(def.is_some_and(|def| def.solid), "solid");
        assert!(def.is_some_and(|def| def.opaque), "opaque");
        assert!(is_placeable(OBSIDIAN_ID), "the player places it");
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

    #[test]
    fn pickaxe_times_match_the_table() {
        // game-mechanics/BREAKING-TIMES.md, row Obsidian, Wood to Diamond:
        // 125, 62.5, 50, 41.7 and 20.85 with no drop; 9.4 with the diamond.
        let row = [125_000, 62_500, 50_000, 41_700, 20_850, 9_400];
        for (material, millis) in MATERIALS.into_iter().zip(row) {
            assert_eq!(
                survival(pickaxe(material)),
                ms(millis),
                "{material:?} pickaxe"
            );
        }
    }

    #[test]
    fn the_hand_and_tools_other_than_a_pickaxe_take_250_s() {
        // game-mechanics/BREAKING-TIMES.md, row Obsidian, Hand: 250, no drop.
        assert_eq!(survival(None), ms(250_000), "by hand");
        for class in NOT_PICKAXES {
            for material in MATERIALS {
                let tool = Some(Tool { class, material });
                assert_eq!(survival(tool), ms(250_000), "{tool:?}");
            }
        }
    }

    #[test]
    fn creative_mode_breaks_obsidian_at_once() {
        // specification/GAME-MODES.md, Creative.
        for tool in [None, pickaxe(Material::Wood), pickaxe(Material::Diamond)] {
            assert_eq!(
                break_time(OBSIDIAN_ID, tool, GameMode::Creative),
                Some(Duration::ZERO),
                "{tool:?}"
            );
        }
    }

    #[test]
    fn obsidian_shows_its_own_texture_on_every_face() {
        // Issue #139: one look on all faces, found by `namespace:block/name`.
        for face in [Face::Top, Face::Bottom, Face::Side] {
            assert_eq!(
                face_texture(OBSIDIAN_ID, face).as_deref(),
                Some("wanderlands:block/obsidian"),
                "{face:?}"
            );
        }
    }
}

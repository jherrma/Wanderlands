//! Stone, cobblestone and the five ores (issue #126): their ids and properties.
//!
//! Every value comes from the game spec: `specification/BLOCKS.md` (Breaking
//! rules, Ores), `specification/ITEMS.md` (Tools, Tool tiers),
//! `game-mechanics/BLOCKS.md` (Ids, properties, drops and tools) and
//! `game-mechanics/BREAKING-TIMES.md` (Breaking times).

use crate::scripting::content::active;

/// One block kind of this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoneDef {
    /// The full block id, `namespace:block:descriptor` (`game-mechanics/BLOCKS.md`, Ids).
    pub id: &'static str,
    /// The player stands on it and cannot walk through it.
    pub solid: bool,
    /// Light and sight do not pass through it.
    pub opaque: bool,
    /// Whether the player can place it; `None` where the game spec leaves it
    /// open (the ores, `game-mechanics/BLOCKS.md`, Blocks: properties).
    pub placeable: Option<bool>,
}

/// The id of cobblestone (`game-mechanics/BLOCKS.md`, Ids).
pub const COBBLESTONE_ID: &str = "wanderlands:block:cobblestone";
/// The id of the cobblestone item (`game-mechanics/BLOCKS.md`, Ids).
pub const COBBLESTONE_ITEM_ID: &str = "wanderlands:item:cobblestone";
/// The id of stone (`game-mechanics/BLOCKS.md`, Ids).
pub const STONE_ID: &str = "wanderlands:block:stone";
/// The id of the stone item (`game-mechanics/BLOCKS.md`, Ids).
pub const STONE_ITEM_ID: &str = "wanderlands:item:stone";

/// Stone, cobblestone, the five ores and obsidian, and the blocks mods add. They are
/// defined by scripts (`data/scripts/core/blocks.lua`).
pub fn stone_blocks() -> &'static [&'static StoneDef] {
    active().stones()
}

/// The definition of a block kind of this module, by its full id.
pub fn stone_block(id: &str) -> Option<&'static StoneDef> {
    active().stone(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::breaking::drop;
    use crate::blocks::def::blocks;
    use crate::items::tools::{Material, Tool, ToolClass};

    const STONE: &str = "wanderlands:block:stone";
    const COBBLESTONE: &str = "wanderlands:block:cobblestone";
    const COAL_ORE: &str = "wanderlands:block:coal_ore";
    const COPPER_ORE: &str = "wanderlands:block:copper_ore";
    const IRON_ORE: &str = "wanderlands:block:iron_ore";
    const GOLD_ORE: &str = "wanderlands:block:gold_ore";
    const DIAMOND_ORE: &str = "wanderlands:block:diamond_ore";

    /// The ids of `game-mechanics/BLOCKS.md` (Blocks: ids and states).
    const ALL: [&str; 7] = [
        STONE,
        COBBLESTONE,
        COAL_ORE,
        COPPER_ORE,
        IRON_ORE,
        GOLD_ORE,
        DIAMOND_ORE,
    ];
    const EASY_ORES: [&str; 3] = [COAL_ORE, COPPER_ORE, IRON_ORE];
    const HARD_ORES: [&str; 2] = [GOLD_ORE, DIAMOND_ORE];

    /// The column order of the Breaking times table.
    const MATERIALS: [Material; 6] = [
        Material::Wood,
        Material::Stone,
        Material::Copper,
        Material::Iron,
        Material::Gold,
        Material::Diamond,
    ];
    const NOT_PICKAXES: [ToolClass; 6] = [
        ToolClass::Axe,
        ToolClass::Shovel,
        ToolClass::Hoe,
        ToolClass::Sword,
        ToolClass::Scissors,
        ToolClass::Lighter,
    ];

    fn pickaxe(material: Material) -> Option<Tool> {
        Some(Tool {
            class: ToolClass::Pickaxe,
            material,
        })
    }

    #[test]
    fn block_ids_are_unique_here_and_beside_the_other_blocks() {
        for (i, a) in stone_blocks().iter().enumerate() {
            for b in &stone_blocks()[i + 1..] {
                assert_ne!(a.id, b.id, "every block kind has exactly one id");
            }
            assert!(
                blocks().iter().all(|other| other.id != a.id),
                "{} is defined twice",
                a.id
            );
        }
    }

    #[test]
    fn stone_gives_cobblestone_to_every_pickaxe() {
        for material in MATERIALS {
            assert_eq!(
                drop(STONE, pickaxe(material)),
                Some((COBBLESTONE_ITEM_ID, 1)),
                "{material:?} pickaxe on stone"
            );
        }
    }

    #[test]
    fn cobblestone_gives_itself_to_every_pickaxe() {
        for material in MATERIALS {
            assert_eq!(
                drop(COBBLESTONE, pickaxe(material)),
                Some((COBBLESTONE_ITEM_ID, 1)),
                "{material:?} pickaxe on cobblestone"
            );
        }
    }

    #[test]
    fn each_ore_drops_its_own_item() {
        // specification/BLOCKS.md, Ores. The item ids are proposed.
        let expected = [
            (COAL_ORE, "wanderlands:item:coal"),
            (COPPER_ORE, "wanderlands:item:raw_copper"),
            (IRON_ORE, "wanderlands:item:raw_iron"),
            (GOLD_ORE, "wanderlands:item:raw_gold"),
            (DIAMOND_ORE, "wanderlands:item:diamond"),
        ];
        for (ore, item) in expected {
            assert_eq!(
                drop(ore, pickaxe(Material::Diamond)),
                Some((item, 1)),
                "{ore}"
            );
        }
    }

    #[test]
    fn coal_copper_and_iron_ore_give_their_drop_to_every_pickaxe() {
        for ore in EASY_ORES {
            for material in MATERIALS {
                assert_eq!(
                    drop(ore, pickaxe(material)),
                    drop(ore, pickaxe(Material::Diamond)),
                    "{material:?} pickaxe on {ore}"
                );
            }
        }
    }

    #[test]
    fn gold_and_diamond_ore_give_their_drop_only_to_iron_gold_and_diamond() {
        for ore in HARD_ORES {
            for material in MATERIALS {
                let strong = matches!(
                    material,
                    Material::Iron | Material::Gold | Material::Diamond
                );
                assert_eq!(
                    drop(ore, pickaxe(material)).is_some(),
                    strong,
                    "{material:?} pickaxe on {ore}"
                );
            }
        }
    }

    #[test]
    fn nothing_drops_by_hand_or_with_a_tool_that_is_not_a_pickaxe() {
        for id in ALL {
            assert_eq!(drop(id, None), None, "{id} by hand");
            for class in NOT_PICKAXES {
                for material in MATERIALS {
                    let tool = Some(Tool { class, material });
                    assert_eq!(drop(id, tool), None, "{id} with {tool:?}");
                }
            }
        }
    }
}

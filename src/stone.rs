//! Stone, cobblestone and the five ores (issue #126): their ids, properties,
//! drops and breaking times.
//!
//! The block registry (issue #14) is not on `main` yet, so these kinds are a
//! small table here, beside the table of `blocks`, whose tool and id types they
//! share. Every value comes from the game spec: `specification/BLOCKS.md`
//! (Breaking rules, Ores), `specification/ITEMS.md` (Tools, Tool tiers),
//! `game-mechanics/BLOCKS.md` (Ids, properties, drops and tools) and
//! `game-mechanics/BREAKING-TIMES.md` (Breaking times).

#![allow(
    dead_code,
    reason = "breaking and drops are read by the breaking system, which is not written yet"
)]

use std::time::Duration;

use crate::blocks::{GameMode, Material, Tool, ToolClass};

/// One game tick lasts 0.05 s; breaking times are whole ticks
/// (`game-mechanics/BREAKING-TIMES.md`).
const TICK: Duration = Duration::from_millis(50);

/// Which pickaxe a block needs to give its drop (`specification/BLOCKS.md`,
/// Which pickaxe an ore needs; `specification/ITEMS.md`, Tool tiers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needs {
    /// A pickaxe of any material.
    AnyPickaxe,
    /// An iron, gold or diamond pickaxe.
    IronGoldOrDiamondPickaxe,
}

/// One block kind of this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoneDef {
    /// The full block id, `namespace:name` (`AGENTS.md`, Block and item ids).
    pub id: &'static str,
    /// The player stands on it and cannot walk through it.
    pub solid: bool,
    /// Light and sight do not pass through it.
    pub opaque: bool,
    /// Whether the player can place it; `None` where the game spec leaves it
    /// open (the ores, `game-mechanics/BLOCKS.md`, Blocks: properties).
    pub placeable: Option<bool>,
    /// The full id of the item it drops. The item ids are proposed: the game
    /// spec leaves them open (`game-mechanics/BLOCKS.md`, Blocks: drops and
    /// tools).
    pub drop: &'static str,
    /// Which pickaxe it needs to give its drop.
    pub needs: Needs,
    /// Breaking time by hand, or with a tool that is not a pickaxe, in ticks.
    /// It never gives a drop.
    pub hand_ticks: u32,
    /// Breaking time with a pickaxe, in ticks, per material in the column
    /// order of the Breaking times table: wood, stone, copper, iron, gold,
    /// diamond.
    pub pickaxe_ticks: [u32; 6],
}

/// How many items one block of this module gives when it gives its drop.
/// The ore counts are open in the game spec (`game-mechanics/BLOCKS.md`,
/// Blocks: drops and tools; issue #93). Until they are stated, every block
/// here gives one item, the table's rule for a row without a count.
pub const DROP_COUNT: u32 = 1;

/// Stone, cobblestone and the five ores. Ticks are the seconds of
/// `game-mechanics/BREAKING-TIMES.md` divided by 0.05.
pub const STONE_BLOCKS: &[StoneDef] = &[
    StoneDef {
        id: "wanderlands:stone",
        solid: true,
        opaque: true,
        placeable: Some(true),
        drop: "wanderlands:cobblestone",
        needs: Needs::AnyPickaxe,
        // 7.5 s; pickaxe 1.15, 0.6, 0.6, 0.4, 0.2, 0.3 s.
        hand_ticks: 150,
        pickaxe_ticks: [23, 12, 12, 8, 4, 6],
    },
    StoneDef {
        id: "wanderlands:cobblestone",
        solid: true,
        opaque: true,
        placeable: Some(true),
        drop: "wanderlands:cobblestone",
        needs: Needs::AnyPickaxe,
        // 10 s; pickaxe 1.5, 0.75, 0.75, 0.5, 0.25, 0.4 s.
        hand_ticks: 200,
        pickaxe_ticks: [30, 15, 15, 10, 5, 8],
    },
    StoneDef {
        id: "wanderlands:coal_ore",
        solid: true,
        opaque: true,
        placeable: None,
        drop: "wanderlands:coal",
        needs: Needs::AnyPickaxe,
        // 15 s; pickaxe 2.25, 1.15, 1.15, 0.75, 0.4, 0.6 s.
        hand_ticks: 300,
        pickaxe_ticks: [45, 23, 23, 15, 8, 12],
    },
    StoneDef {
        id: "wanderlands:copper_ore",
        solid: true,
        opaque: true,
        placeable: None,
        drop: "wanderlands:raw_copper",
        needs: Needs::AnyPickaxe,
        // 15 s; pickaxe 2.25, 1.15, 1.15, 0.75, 0.4, 0.6 s.
        hand_ticks: 300,
        pickaxe_ticks: [45, 23, 23, 15, 8, 12],
    },
    StoneDef {
        id: "wanderlands:iron_ore",
        solid: true,
        opaque: true,
        placeable: None,
        drop: "wanderlands:raw_iron",
        needs: Needs::AnyPickaxe,
        // 15 s; pickaxe 2.25, 1.15, 1.15, 0.75, 0.4, 0.6 s.
        hand_ticks: 300,
        pickaxe_ticks: [45, 23, 23, 15, 8, 12],
    },
    StoneDef {
        id: "wanderlands:gold_ore",
        solid: true,
        opaque: true,
        placeable: None,
        drop: "wanderlands:raw_gold",
        needs: Needs::IronGoldOrDiamondPickaxe,
        // 15 s; pickaxe 7.5, 3.75, 3.75 s (no drop), 0.75, 0.4, 0.6 s.
        hand_ticks: 300,
        pickaxe_ticks: [150, 75, 75, 15, 8, 12],
    },
    StoneDef {
        id: "wanderlands:diamond_ore",
        solid: true,
        opaque: true,
        placeable: None,
        drop: "wanderlands:diamond",
        needs: Needs::IronGoldOrDiamondPickaxe,
        // 15 s; pickaxe 7.5, 3.75, 3.75 s (no drop), 0.75, 0.4, 0.6 s.
        hand_ticks: 300,
        pickaxe_ticks: [150, 75, 75, 15, 8, 12],
    },
];

/// The definition of a block kind of this module, by its full id.
pub fn stone_block(id: &str) -> Option<&'static StoneDef> {
    STONE_BLOCKS.iter().find(|def| def.id == id)
}

/// Whether breaking `def` with `tool` (`None` is the hand) gives its drop.
pub fn gives_drop(def: &StoneDef, tool: Option<Tool>) -> bool {
    match tool {
        Some(Tool {
            class: ToolClass::Pickaxe,
            material,
        }) => match def.needs {
            Needs::AnyPickaxe => true,
            Needs::IronGoldOrDiamondPickaxe => {
                matches!(
                    material,
                    Material::Iron | Material::Gold | Material::Diamond
                )
            }
        },
        _ => false,
    }
}

/// What breaking `def` with `tool` gives: the item's full id and the count,
/// or `None` when the block breaks with no drop.
pub fn drops(def: &StoneDef, tool: Option<Tool>) -> Option<(&'static str, u32)> {
    gives_drop(def, tool).then_some((def.drop, DROP_COUNT))
}

/// How long `def` takes to break with `tool` (`None` is the hand).
/// A pickaxe too weak for the block breaks it in the time of its own
/// material, with no drop; a tool of another class works like the hand.
pub fn break_time(def: &StoneDef, tool: Option<Tool>, mode: GameMode) -> Duration {
    if mode == GameMode::Creative {
        return Duration::ZERO;
    }
    let ticks = match tool {
        Some(Tool {
            class: ToolClass::Pickaxe,
            material,
        }) => def.pickaxe_ticks[column(material)],
        _ => def.hand_ticks,
    };
    TICK * ticks
}

/// The column of a material in the Breaking times table.
const fn column(material: Material) -> usize {
    match material {
        Material::Wood => 0,
        Material::Stone => 1,
        Material::Copper => 2,
        Material::Iron => 3,
        Material::Gold => 4,
        Material::Diamond => 5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::{BASE_NAMESPACE, BLOCKS, is_valid_id};

    const STONE: &str = "wanderlands:stone";
    const COBBLESTONE: &str = "wanderlands:cobblestone";
    const COAL_ORE: &str = "wanderlands:coal_ore";
    const COPPER_ORE: &str = "wanderlands:copper_ore";
    const IRON_ORE: &str = "wanderlands:iron_ore";
    const GOLD_ORE: &str = "wanderlands:gold_ore";
    const DIAMOND_ORE: &str = "wanderlands:diamond_ore";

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
    const NOT_PICKAXES: [ToolClass; 5] = [
        ToolClass::Axe,
        ToolClass::Shovel,
        ToolClass::Hoe,
        ToolClass::Sword,
        ToolClass::Scissors,
    ];

    #[expect(
        clippy::panic,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn def(id: &str) -> &'static StoneDef {
        match stone_block(id) {
            Some(def) => def,
            None => panic!("{id} is not defined"),
        }
    }

    fn pickaxe(material: Material) -> Option<Tool> {
        Some(Tool {
            class: ToolClass::Pickaxe,
            material,
        })
    }

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    fn survival(id: &str, tool: Option<Tool>) -> Duration {
        break_time(def(id), tool, GameMode::Survival)
    }

    #[test]
    fn every_kind_of_the_issue_is_defined_under_the_base_namespace() {
        for id in ALL {
            let def = def(id);
            assert!(is_valid_id(def.id), "{id} follows the id rules");
            assert_eq!(def.id.split(':').next(), Some(BASE_NAMESPACE));
        }
    }

    #[test]
    fn every_drop_is_a_valid_id_in_the_base_namespace() {
        for id in ALL {
            let drop = def(id).drop;
            assert!(is_valid_id(drop), "{drop} follows the id rules");
            assert_eq!(drop.split(':').next(), Some(BASE_NAMESPACE));
        }
    }

    #[test]
    fn block_ids_are_unique_here_and_beside_the_other_blocks() {
        for (i, a) in STONE_BLOCKS.iter().enumerate() {
            for b in &STONE_BLOCKS[i + 1..] {
                assert_ne!(a.id, b.id, "every block kind has exactly one id");
            }
            assert!(
                BLOCKS.iter().all(|other| other.id != a.id),
                "{} is defined twice",
                a.id
            );
        }
    }

    #[test]
    fn every_kind_is_solid_and_opaque() {
        // game-mechanics/BLOCKS.md, Blocks: properties.
        for id in ALL {
            assert!(def(id).solid, "{id} is solid");
            assert!(def(id).opaque, "{id} is not transparent");
        }
    }

    #[test]
    fn stone_and_cobblestone_are_placeable() {
        assert_eq!(def(STONE).placeable, Some(true));
        assert_eq!(def(COBBLESTONE).placeable, Some(true));
    }

    #[test]
    fn whether_an_ore_is_placeable_stays_open() {
        // game-mechanics/BLOCKS.md, Blocks: properties, ore row: "open".
        for ore in EASY_ORES.into_iter().chain(HARD_ORES) {
            assert_eq!(def(ore).placeable, None, "{ore}");
        }
    }

    #[test]
    fn stone_gives_cobblestone_to_every_pickaxe() {
        for material in MATERIALS {
            assert_eq!(
                drops(def(STONE), pickaxe(material)),
                Some((COBBLESTONE, DROP_COUNT)),
                "{material:?} pickaxe on stone"
            );
        }
    }

    #[test]
    fn cobblestone_gives_itself_to_every_pickaxe() {
        for material in MATERIALS {
            assert_eq!(
                drops(def(COBBLESTONE), pickaxe(material)),
                Some((COBBLESTONE, DROP_COUNT)),
                "{material:?} pickaxe on cobblestone"
            );
        }
    }

    #[test]
    fn each_ore_drops_its_own_item() {
        // specification/BLOCKS.md, Ores. The item ids are proposed.
        let expected = [
            (COAL_ORE, "wanderlands:coal"),
            (COPPER_ORE, "wanderlands:raw_copper"),
            (IRON_ORE, "wanderlands:raw_iron"),
            (GOLD_ORE, "wanderlands:raw_gold"),
            (DIAMOND_ORE, "wanderlands:diamond"),
        ];
        for (ore, item) in expected {
            assert_eq!(def(ore).drop, item, "{ore}");
        }
    }

    #[test]
    fn coal_copper_and_iron_ore_give_their_drop_to_every_pickaxe() {
        for ore in EASY_ORES {
            for material in MATERIALS {
                assert_eq!(
                    drops(def(ore), pickaxe(material)),
                    Some((def(ore).drop, DROP_COUNT)),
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
                    drops(def(ore), pickaxe(material)).is_some(),
                    strong,
                    "{material:?} pickaxe on {ore}"
                );
            }
        }
    }

    #[test]
    fn nothing_drops_by_hand_or_with_a_tool_that_is_not_a_pickaxe() {
        for id in ALL {
            assert_eq!(drops(def(id), None), None, "{id} by hand");
            for class in NOT_PICKAXES {
                for material in MATERIALS {
                    let tool = Some(Tool { class, material });
                    assert_eq!(drops(def(id), tool), None, "{id} with {tool:?}");
                }
            }
        }
    }

    #[test]
    fn hand_and_other_tools_take_the_hand_time() {
        // game-mechanics/BREAKING-TIMES.md, Hand column.
        let hand = [
            (STONE, 7_500),
            (COBBLESTONE, 10_000),
            (COAL_ORE, 15_000),
            (COPPER_ORE, 15_000),
            (IRON_ORE, 15_000),
            (GOLD_ORE, 15_000),
            (DIAMOND_ORE, 15_000),
        ];
        for (id, millis) in hand {
            assert_eq!(survival(id, None), ms(millis), "{id} by hand");
            for class in NOT_PICKAXES {
                for material in MATERIALS {
                    let tool = Some(Tool { class, material });
                    assert_eq!(survival(id, tool), ms(millis), "{id} with {tool:?}");
                }
            }
        }
    }

    #[test]
    fn pickaxe_times_match_the_table() {
        // game-mechanics/BREAKING-TIMES.md, Wood to Diamond columns.
        let rows: [(&[&str], [u64; 6]); 4] = [
            (&[STONE], [1_150, 600, 600, 400, 200, 300]),
            (&[COBBLESTONE], [1_500, 750, 750, 500, 250, 400]),
            (&EASY_ORES, [2_250, 1_150, 1_150, 750, 400, 600]),
            (&HARD_ORES, [7_500, 3_750, 3_750, 750, 400, 600]),
        ];
        for (ids, row) in rows {
            for &id in ids {
                for (material, millis) in MATERIALS.into_iter().zip(row) {
                    assert_eq!(
                        survival(id, pickaxe(material)),
                        ms(millis),
                        "{material:?} pickaxe on {id}"
                    );
                }
            }
        }
    }

    #[test]
    fn every_pickaxe_is_faster_than_the_hand() {
        for id in ALL {
            let hand = survival(id, None);
            for material in MATERIALS {
                assert!(
                    survival(id, pickaxe(material)) < hand,
                    "{material:?} pickaxe on {id}"
                );
            }
        }
    }

    #[test]
    fn creative_mode_breaks_at_once() {
        // specification/BLOCKS.md, Breakable.
        for id in ALL {
            assert_eq!(
                break_time(def(id), None, GameMode::Creative),
                Duration::ZERO
            );
        }
    }

    #[test]
    fn every_kind_has_a_16_by_16_texture() {
        // game-mechanics/ART-STYLE.md: every block texture is 16 by 16 pixels.
        let textures: [(&str, &[u8]); 7] = [
            (STONE, include_bytes!("../assets/textures/blocks/stone.png")),
            (
                COBBLESTONE,
                include_bytes!("../assets/textures/blocks/cobblestone.png"),
            ),
            (
                COAL_ORE,
                include_bytes!("../assets/textures/blocks/coal_ore.png"),
            ),
            (
                COPPER_ORE,
                include_bytes!("../assets/textures/blocks/copper_ore.png"),
            ),
            (
                IRON_ORE,
                include_bytes!("../assets/textures/blocks/iron_ore.png"),
            ),
            (
                GOLD_ORE,
                include_bytes!("../assets/textures/blocks/gold_ore.png"),
            ),
            (
                DIAMOND_ORE,
                include_bytes!("../assets/textures/blocks/diamond_ore.png"),
            ),
        ];
        for (id, png) in textures {
            assert_eq!(png_size(png), Some((16, 16)), "{id}");
        }
    }

    /// Width and height from a PNG's header chunk.
    fn png_size(png: &[u8]) -> Option<(u32, u32)> {
        if png.get(..8)? != b"\x89PNG\r\n\x1a\n" || png.get(12..16)? != b"IHDR" {
            return None;
        }
        let word = |at: usize| png.get(at..at + 4)?.try_into().ok().map(u32::from_be_bytes);
        Some((word(16)?, word(20)?))
    }
}

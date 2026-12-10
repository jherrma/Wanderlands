//! The block kinds the game knows, as one table, and the rules that read it:
//! how long a block takes to break and what it drops.
//!
//! The block registry (issue #14) does not exist yet, so the definitions are a
//! small table here. Every value comes from the game spec:
//! `specification/BLOCKS.md`, `game-mechanics/BLOCKS.md` (Ids, properties,
//! drops and tools) and `game-mechanics/BREAKING-TIMES.md` (Breaking times).

#![allow(
    dead_code,
    reason = "breaking and drops are read by the breaking system, which is not written yet"
)]

use std::time::Duration;

/// The namespace of the base game (`game-mechanics/BLOCKS.md`, Ids).
pub const BASE_NAMESPACE: &str = "wanderlands";

/// One game tick lasts 0.05 s; breaking times are whole ticks
/// (`game-mechanics/BREAKING-TIMES.md`).
const TICK: Duration = Duration::from_millis(50);

/// A tool class (`specification/ITEMS.md`, Tools).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolClass {
    Pickaxe,
    Axe,
    Shovel,
    Hoe,
    Sword,
    Scissors,
}

/// A tool material, in the column order of the Breaking times table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Material {
    Wood,
    Stone,
    Copper,
    Iron,
    Gold,
    Diamond,
}

impl Material {
    const fn column(self) -> usize {
        match self {
            Material::Wood => 0,
            Material::Stone => 1,
            Material::Copper => 2,
            Material::Iron => 3,
            Material::Gold => 4,
            Material::Diamond => 5,
        }
    }
}

/// A tool in the player's hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tool {
    pub class: ToolClass,
    pub material: Material,
}

/// Whether breaking takes time or happens at once (`specification/GAME-MODES.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    Survival,
    Creative,
}

/// One block kind and its properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockDef {
    /// The full id, `namespace:name` (`AGENTS.md`, Block and item ids).
    pub id: &'static str,
    /// The player stands on it and cannot walk through it.
    pub solid: bool,
    /// Light and sight do not pass through it.
    pub opaque: bool,
    /// The player can place it from the inventory.
    pub placeable: bool,
    /// The light level it gives (`game-mechanics/LIGHT.md`).
    pub light: u8,
    /// The full id of the item it drops, one of it, whatever breaks it.
    pub drop: &'static str,
    /// The tool class that breaks it faster than the hand.
    pub faster_with: ToolClass,
    /// Breaking time by hand, in ticks.
    pub hand_ticks: u32,
    /// Breaking time with the faster tool class, in ticks, per material.
    pub tool_ticks: [u32; 6],
}

/// Dirt and the grass block (issue #125).
/// Ticks are the seconds of `game-mechanics/BREAKING-TIMES.md` divided by 0.05.
pub const BLOCKS: &[BlockDef] = &[
    BlockDef {
        id: "wanderlands:dirt",
        solid: true,
        opaque: true,
        placeable: true,
        light: 0,
        drop: "wanderlands:dirt",
        faster_with: ToolClass::Shovel,
        // 0.75 s; shovel 0.4, 0.2, 0.15, 0.15, 0.1, 0.1 s.
        hand_ticks: 15,
        tool_ticks: [8, 4, 3, 3, 2, 2],
    },
    BlockDef {
        id: "wanderlands:grass_block",
        solid: true,
        opaque: true,
        // Open in game-mechanics/BLOCKS.md; issue #125 says both can be placed.
        placeable: true,
        light: 0,
        drop: "wanderlands:dirt",
        faster_with: ToolClass::Shovel,
        // 0.9 s; shovel 0.45, 0.25, 0.2, 0.15, 0.1, 0.15 s.
        hand_ticks: 18,
        tool_ticks: [9, 5, 4, 3, 2, 3],
    },
    // Sand and gravel (issue #131). How they fall is not part of this table.
    BlockDef {
        id: "wanderlands:sand",
        solid: true,
        opaque: true,
        placeable: true,
        light: 0,
        drop: "wanderlands:sand",
        faster_with: ToolClass::Shovel,
        // 0.75 s; shovel 0.4, 0.2, 0.15, 0.15, 0.1, 0.1 s.
        hand_ticks: 15,
        tool_ticks: [8, 4, 3, 3, 2, 2],
    },
    BlockDef {
        id: "wanderlands:gravel",
        solid: true,
        opaque: true,
        placeable: true,
        light: 0,
        drop: "wanderlands:gravel",
        faster_with: ToolClass::Shovel,
        // 0.9 s; shovel 0.45, 0.25, 0.2, 0.15, 0.1, 0.15 s.
        hand_ticks: 18,
        tool_ticks: [9, 5, 4, 3, 2, 3],
    },
];

/// The definition of a block kind, by its full id.
pub fn block(id: &str) -> Option<&'static BlockDef> {
    BLOCKS.iter().find(|def| def.id == id)
}

/// How long `def` takes to break with `tool` (`None` is the hand). A tool of
/// another class than the block's faster class works like the hand.
pub fn break_time(def: &BlockDef, tool: Option<Tool>, mode: GameMode) -> Duration {
    if mode == GameMode::Creative {
        return Duration::ZERO;
    }
    let ticks = match tool {
        Some(tool) if tool.class == def.faster_with => def.tool_ticks[tool.material.column()],
        _ => def.hand_ticks,
    };
    TICK * ticks
}

/// What breaking `def` gives: the item's full id and the count. Dirt and the
/// grass block give their drop to the hand and to every tool.
pub fn drops(def: &BlockDef, tool: Option<Tool>) -> (&'static str, u32) {
    let _ = tool;
    (def.drop, 1)
}

/// Whether `id` follows the id rules of `AGENTS.md` (`## This repository`,
/// Block and item ids).
pub fn is_valid_id(id: &str) -> bool {
    let part_ok = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    };
    id.len() <= 64
        && match id.split_once(':') {
            Some((namespace, name)) => part_ok(namespace) && part_ok(name),
            None => false,
        }
}

#[cfg(test)]
mod tests {
    use super::*;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const DIRT: &str = "wanderlands:dirt";
    const GRASS_BLOCK: &str = "wanderlands:grass_block";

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
        ToolClass::Axe,
        ToolClass::Hoe,
        ToolClass::Sword,
        ToolClass::Scissors,
    ];

    #[expect(
        clippy::panic,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn def(id: &str) -> &'static BlockDef {
        match block(id) {
            Some(def) => def,
            None => panic!("{id} is not defined"),
        }
    }

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    fn shovel(material: Material) -> Option<Tool> {
        Some(Tool {
            class: ToolClass::Shovel,
            material,
        })
    }

    #[test]
    fn dirt_and_grass_block_are_defined_under_the_base_namespace() {
        for id in [DIRT, GRASS_BLOCK] {
            let def = def(id);
            assert!(is_valid_id(def.id), "{id} follows the id rules");
            assert_eq!(def.id.split(':').next(), Some(BASE_NAMESPACE));
        }
    }

    #[test]
    fn block_ids_are_unique() {
        for (i, a) in BLOCKS.iter().enumerate() {
            for b in &BLOCKS[i + 1..] {
                assert_ne!(a.id, b.id, "every block kind has exactly one id");
            }
        }
    }

    #[test]
    fn dirt_and_grass_block_are_solid_opaque_placeable_and_dark() {
        // game-mechanics/BLOCKS.md, Blocks: properties; placeable for the
        // grass block is issue #125's acceptance ("both can be placed").
        for id in [DIRT, GRASS_BLOCK] {
            let def = def(id);
            assert!(def.solid, "{id} is solid");
            assert!(def.opaque, "{id} is not transparent");
            assert!(def.placeable, "{id} can be placed");
            assert_eq!(def.light, 0, "{id} gives no light");
        }
    }

    #[test]
    fn dirt_drops_one_dirt_by_hand_and_with_every_tool() {
        let dirt = def(DIRT);
        assert_eq!(drops(dirt, None), (DIRT, 1));
        for class in OTHER_CLASSES.into_iter().chain([ToolClass::Shovel]) {
            for material in MATERIALS {
                assert_eq!(drops(dirt, Some(Tool { class, material })), (DIRT, 1));
            }
        }
    }

    #[test]
    fn grass_block_drops_dirt_never_itself() {
        let grass = def(GRASS_BLOCK);
        assert_eq!(drops(grass, None), (DIRT, 1));
        for class in OTHER_CLASSES.into_iter().chain([ToolClass::Shovel]) {
            for material in MATERIALS {
                assert_eq!(drops(grass, Some(Tool { class, material })), (DIRT, 1));
            }
        }
    }

    #[test]
    fn dirt_breaking_times_match_the_table() {
        // game-mechanics/BREAKING-TIMES.md, row "Dirt, sand".
        let dirt = def(DIRT);
        assert_eq!(break_time(dirt, None, GameMode::Survival), ms(750));
        let expected = [400, 200, 150, 150, 100, 100];
        for (material, millis) in MATERIALS.into_iter().zip(expected) {
            assert_eq!(
                break_time(dirt, shovel(material), GameMode::Survival),
                ms(millis),
                "{material:?} shovel on dirt"
            );
        }
    }

    #[test]
    fn grass_block_breaking_times_match_the_table() {
        // game-mechanics/BREAKING-TIMES.md, row "Grass block, gravel".
        let grass = def(GRASS_BLOCK);
        assert_eq!(break_time(grass, None, GameMode::Survival), ms(900));
        let expected = [450, 250, 200, 150, 100, 150];
        for (material, millis) in MATERIALS.into_iter().zip(expected) {
            assert_eq!(
                break_time(grass, shovel(material), GameMode::Survival),
                ms(millis),
                "{material:?} shovel on a grass block"
            );
        }
    }

    #[test]
    fn tools_of_other_classes_take_the_hand_time() {
        for id in [DIRT, GRASS_BLOCK] {
            let def = def(id);
            let hand = break_time(def, None, GameMode::Survival);
            for class in OTHER_CLASSES {
                for material in MATERIALS {
                    let tool = Some(Tool { class, material });
                    assert_eq!(
                        break_time(def, tool, GameMode::Survival),
                        hand,
                        "{class:?} of {material:?} on {id}"
                    );
                }
            }
        }
    }

    #[test]
    fn every_shovel_is_faster_than_the_hand() {
        for id in [DIRT, GRASS_BLOCK] {
            let def = def(id);
            let hand = break_time(def, None, GameMode::Survival);
            for material in MATERIALS {
                assert!(break_time(def, shovel(material), GameMode::Survival) < hand);
            }
        }
    }

    #[test]
    fn creative_mode_breaks_at_once() {
        for id in [DIRT, GRASS_BLOCK] {
            let def = def(id);
            assert_eq!(break_time(def, None, GameMode::Creative), Duration::ZERO);
            assert_eq!(
                break_time(def, shovel(Material::Wood), GameMode::Creative),
                Duration::ZERO
            );
        }
    }

    const SAND: &str = "wanderlands:sand";
    const GRAVEL: &str = "wanderlands:gravel";

    #[test]
    fn sand_and_gravel_are_placeable_solid_blocks_under_the_base_namespace() {
        // game-mechanics/BLOCKS.md, Blocks: ids and states and Blocks: properties.
        for id in [SAND, GRAVEL] {
            let def = def(id);
            assert!(is_valid_id(def.id), "{id} follows the id rules");
            assert_eq!(def.id.split(':').next(), Some(BASE_NAMESPACE));
            assert!(def.solid, "{id} is solid");
            assert!(def.opaque, "{id} is not transparent");
            assert!(def.placeable, "{id} can be placed");
            assert_eq!(def.light, 0, "{id} gives no light");
        }
    }

    #[test]
    fn sand_and_gravel_drop_themselves_by_hand_and_with_every_tool() {
        // game-mechanics/BLOCKS.md, Blocks: drops and tools ("itself", needs nothing).
        for id in [SAND, GRAVEL] {
            let def = def(id);
            assert_eq!(drops(def, None), (id, 1), "{id} by hand");
            for class in OTHER_CLASSES.into_iter().chain([ToolClass::Shovel]) {
                for material in MATERIALS {
                    assert_eq!(
                        drops(def, Some(Tool { class, material })),
                        (id, 1),
                        "{class:?} of {material:?} on {id}"
                    );
                }
            }
        }
    }

    #[test]
    fn sand_breaking_times_match_the_table() {
        // game-mechanics/BREAKING-TIMES.md, row "Dirt, sand".
        let sand = def(SAND);
        assert_eq!(break_time(sand, None, GameMode::Survival), ms(750));
        let expected = [400, 200, 150, 150, 100, 100];
        for (material, millis) in MATERIALS.into_iter().zip(expected) {
            assert_eq!(
                break_time(sand, shovel(material), GameMode::Survival),
                ms(millis),
                "{material:?} shovel on sand"
            );
        }
    }

    #[test]
    fn gravel_breaking_times_match_the_table() {
        // game-mechanics/BREAKING-TIMES.md, row "Grass block, gravel".
        let gravel = def(GRAVEL);
        assert_eq!(break_time(gravel, None, GameMode::Survival), ms(900));
        let expected = [450, 250, 200, 150, 100, 150];
        for (material, millis) in MATERIALS.into_iter().zip(expected) {
            assert_eq!(
                break_time(gravel, shovel(material), GameMode::Survival),
                ms(millis),
                "{material:?} shovel on gravel"
            );
        }
    }

    #[test]
    fn tools_other_than_the_shovel_take_the_hand_time_on_sand_and_gravel() {
        // specification/ITEMS.md, Tools: only the shovel is faster on sand and gravel.
        for id in [SAND, GRAVEL] {
            let def = def(id);
            let hand = break_time(def, None, GameMode::Survival);
            for class in OTHER_CLASSES {
                for material in MATERIALS {
                    let tool = Some(Tool { class, material });
                    assert_eq!(
                        break_time(def, tool, GameMode::Survival),
                        hand,
                        "{class:?} of {material:?} on {id}"
                    );
                }
            }
        }
    }

    #[test]
    fn id_rules_accept_and_reject() {
        assert!(is_valid_id("wanderlands:grass_block"));
        assert!(is_valid_id("a:b"));
        assert!(is_valid_id("pack_2:x9"));
        for bad in [
            "",
            "dirt",
            ":dirt",
            "wanderlands:",
            "wanderlands::dirt",
            "a:b:c",
            "Wanderlands:dirt",
            "wanderlands:grass-block",
            "wanderlands:grass block",
            "wanderlands:dïrt",
        ] {
            assert!(!is_valid_id(bad), "{bad:?} breaks the id rules");
        }
        let longest = format!("a:{}", "b".repeat(62));
        assert!(is_valid_id(&longest), "64 characters is allowed");
        assert!(
            !is_valid_id(&format!("{longest}b")),
            "65 characters is too long"
        );
    }
}

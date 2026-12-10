//! The logs and planks of the four tree types (issue #127): their ids, tree-type
//! state, names, properties, drops and breaking times.
//!
//! Logs are one block kind with a tree-type state, and so are planks
//! (`specification/BLOCKS.md`, Trees; `game-mechanics/BLOCKS.md`, Blocks: ids
//! and states). The tree types differ only in their look. The block registry
//! (issue #14) is not on `main` yet, so these kinds are a small table here,
//! beside the tables of `blocks` and `stone`, whose tool and id types they
//! share. Every value comes from the game spec: `game-mechanics/BLOCKS.md`
//! (properties, drops and tools) and `game-mechanics/BREAKING-TIMES.md`.

#![allow(
    dead_code,
    reason = "breaking, drops and the inventory are not written yet"
)]

use std::time::Duration;

use crate::blocks::{GameMode, Material, Tool, ToolClass};

/// One game tick lasts 0.05 s; breaking times are whole ticks
/// (`game-mechanics/BREAKING-TIMES.md`).
const TICK: Duration = Duration::from_millis(50);

/// Breaking time by hand, in ticks: 3 s (`game-mechanics/BREAKING-TIMES.md`,
/// row "Log, planks, wooden stairs"; hardness 2). The same for logs and planks.
const HAND_TICKS: u32 = 60;

/// Breaking time with an axe, in ticks, per material in the column order of the
/// Breaking times table: wood 1.5, stone 0.75, copper 0.75, iron 0.5, gold 0.25,
/// diamond 0.4 s.
const AXE_TICKS: [u32; 6] = [30, 15, 15, 10, 5, 8];

/// The four tree types of the MVP (`specification/BLOCKS.md`, Trees).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TreeType {
    Oak,
    Birch,
    Beech,
    Pine,
}

impl TreeType {
    pub const ALL: [TreeType; 4] = [
        TreeType::Oak,
        TreeType::Birch,
        TreeType::Beech,
        TreeType::Pine,
    ];

    /// The value of the tree-type state, as saves and messages store it.
    pub fn state_value(self) -> &'static str {
        match self {
            TreeType::Oak => "oak",
            TreeType::Birch => "birch",
            TreeType::Beech => "beech",
            TreeType::Pine => "pine",
        }
    }

    /// The tree type for a stored state value; `None` for an unknown value.
    pub fn from_state_value(value: &str) -> Option<TreeType> {
        TreeType::ALL
            .into_iter()
            .find(|tree| tree.state_value() == value)
    }
}

/// The two wood block kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WoodKind {
    Log,
    Planks,
}

impl WoodKind {
    pub const ALL: [WoodKind; 2] = [WoodKind::Log, WoodKind::Planks];

    /// The full id, `namespace:name`.
    pub fn id(self) -> &'static str {
        match self {
            WoodKind::Log => "wanderlands:log",
            WoodKind::Planks => "wanderlands:planks",
        }
    }

    /// The kind for a full id; `None` for any other id.
    pub fn from_id(id: &str) -> Option<WoodKind> {
        WoodKind::ALL.into_iter().find(|kind| kind.id() == id)
    }
}

/// One log or planks block, or its item: a kind and its tree-type state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WoodBlock {
    pub kind: WoodKind,
    pub tree: TreeType,
}

impl WoodBlock {
    /// Every log and planks block, eight in all.
    pub fn all() -> impl Iterator<Item = WoodBlock> {
        WoodKind::ALL
            .into_iter()
            .flat_map(|kind| TreeType::ALL.map(|tree| WoodBlock { kind, tree }))
    }

    /// The block for a stored id and tree-type state; `None` if either is unknown.
    pub fn from_stored(id: &str, tree: &str) -> Option<WoodBlock> {
        Some(WoodBlock {
            kind: WoodKind::from_id(id)?,
            tree: TreeType::from_state_value(tree)?,
        })
    }

    /// The name the player sees (English).
    pub fn name(self) -> &'static str {
        match (self.kind, self.tree) {
            (WoodKind::Log, TreeType::Oak) => "oak wood",
            (WoodKind::Log, TreeType::Birch) => "birch wood",
            (WoodKind::Log, TreeType::Beech) => "beech wood",
            (WoodKind::Log, TreeType::Pine) => "pine wood",
            (WoodKind::Planks, TreeType::Oak) => "oak planks",
            (WoodKind::Planks, TreeType::Birch) => "birch planks",
            (WoodKind::Planks, TreeType::Beech) => "beech planks",
            (WoodKind::Planks, TreeType::Pine) => "pine planks",
        }
    }

    /// Logs and planks are solid and full (`game-mechanics/BLOCKS.md`, Blocks: properties).
    pub fn is_solid(self) -> bool {
        true
    }

    /// Logs and planks can be placed (`game-mechanics/BLOCKS.md`, Blocks: properties).
    pub fn is_placeable(self) -> bool {
        true
    }

    /// What breaking it gives, by hand (`None`) or with a tool: the item and the count.
    /// Logs and planks are soft blocks: the hand and every tool get one of the
    /// same block, of the same tree type (`specification/BLOCKS.md`, Breaking rules).
    pub fn drops(self, _tool: Option<Tool>) -> Option<(WoodBlock, u32)> {
        Some((self, 1))
    }

    /// How long breaking it takes, by hand (`None`) or with a tool.
    /// The axe is faster; a tool of another class works like the hand. In
    /// creative mode every block breaks at once.
    pub fn break_time(self, tool: Option<Tool>, mode: GameMode) -> Duration {
        if mode == GameMode::Creative {
            return Duration::ZERO;
        }
        let ticks = match tool {
            Some(Tool {
                class: ToolClass::Axe,
                material,
            }) => AXE_TICKS[column(material)],
            _ => HAND_TICKS,
        };
        TICK * ticks
    }

    /// Whether two items share one inventory slot.
    /// Items of the same kind and the same state share one slot
    /// (`specification/ITEMS.md`, Inventory and stacking).
    pub fn stacks_with(self, other: WoodBlock) -> bool {
        self == other
    }

    /// The logical name of the face texture, for the asset lookup
    /// (`src/assets.rs`).
    pub fn texture(self) -> &'static str {
        match (self.kind, self.tree) {
            (WoodKind::Log, TreeType::Oak) => "wanderlands:block/oak_log",
            (WoodKind::Log, TreeType::Birch) => "wanderlands:block/birch_log",
            (WoodKind::Log, TreeType::Beech) => "wanderlands:block/beech_log",
            (WoodKind::Log, TreeType::Pine) => "wanderlands:block/pine_log",
            (WoodKind::Planks, TreeType::Oak) => "wanderlands:block/oak_planks",
            (WoodKind::Planks, TreeType::Birch) => "wanderlands:block/birch_planks",
            (WoodKind::Planks, TreeType::Beech) => "wanderlands:block/beech_planks",
            (WoodKind::Planks, TreeType::Pine) => "wanderlands:block/pine_planks",
        }
    }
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
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::assets::{AssetSource, BuiltIn};
    use crate::blocks::{BASE_NAMESPACE, is_valid_id};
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
        ToolClass::Scissors,
        ToolClass::Sword,
    ];

    /// Every breaker: the hand and every tool of every class and material.
    fn breakers() -> Vec<Option<Tool>> {
        let classes = OTHER_CLASSES.into_iter().chain([ToolClass::Axe]);
        let tools =
            classes.flat_map(|class| MATERIALS.map(|material| Some(Tool { class, material })));
        std::iter::once(None).chain(tools).collect()
    }

    #[test]
    fn the_logs_and_planks_have_the_ids_of_the_game_spec() {
        // game-mechanics/BLOCKS.md, Blocks: ids and states.
        assert_eq!(WoodKind::Log.id(), "wanderlands:log");
        assert_eq!(WoodKind::Planks.id(), "wanderlands:planks");
    }

    #[test]
    fn every_id_is_a_valid_id_in_the_wanderlands_namespace() {
        for kind in WoodKind::ALL {
            let id = kind.id();
            assert!(is_valid_id(id), "{id} breaks the id rules of AGENTS.md");
            assert_eq!(
                id.split(':').next(),
                Some(BASE_NAMESPACE),
                "{id} is a base game id"
            );
        }
    }

    #[test]
    fn the_tree_type_is_a_state_so_the_eight_blocks_share_two_ids() {
        let ids: std::collections::HashSet<_> = WoodBlock::all().map(|b| b.kind.id()).collect();
        assert_eq!(WoodBlock::all().count(), 8, "four logs and four planks");
        assert_eq!(ids.len(), 2, "one id for the logs and one for the planks");
    }

    #[test]
    fn every_block_round_trips_through_its_stored_id_and_state() {
        for block in WoodBlock::all() {
            assert_eq!(
                WoodBlock::from_stored(block.kind.id(), block.tree.state_value()),
                Some(block)
            );
        }
    }

    #[test]
    fn each_tree_type_has_its_own_state_value() {
        let values: std::collections::HashSet<_> =
            TreeType::ALL.iter().map(|t| t.state_value()).collect();
        assert_eq!(values.len(), 4);
        for value in values {
            assert!(!value.is_empty());
        }
    }

    #[test]
    fn an_unknown_id_or_tree_type_is_rejected_without_a_crash() {
        for (id, tree) in [
            ("wanderlands:log", "maple"),
            ("wanderlands:log", ""),
            ("wanderlands:stone", "oak"),
            ("log", "oak"),
            ("otherpack:log", "oak"),
            ("", ""),
            ("wanderlands:planks", "OAK"),
        ] {
            assert_eq!(WoodBlock::from_stored(id, tree), None, "{id} with {tree}");
        }
    }

    #[test]
    fn the_player_sees_the_names_of_the_spec() {
        // specification/BLOCKS.md, Trees: Names.
        let expected = [
            (WoodKind::Log, TreeType::Oak, "oak wood"),
            (WoodKind::Log, TreeType::Birch, "birch wood"),
            (WoodKind::Log, TreeType::Beech, "beech wood"),
            (WoodKind::Log, TreeType::Pine, "pine wood"),
            (WoodKind::Planks, TreeType::Oak, "oak planks"),
            (WoodKind::Planks, TreeType::Birch, "birch planks"),
            (WoodKind::Planks, TreeType::Beech, "beech planks"),
            (WoodKind::Planks, TreeType::Pine, "pine planks"),
        ];
        for (kind, tree, name) in expected {
            assert_eq!(WoodBlock { kind, tree }.name(), name);
        }
    }

    #[test]
    fn every_log_and_planks_block_is_solid_and_placeable() {
        // game-mechanics/BLOCKS.md, Blocks: properties.
        for block in WoodBlock::all() {
            assert!(block.is_solid(), "{block:?} is solid");
            assert!(block.is_placeable(), "{block:?} is placeable");
        }
    }

    #[test]
    fn every_breaker_gets_one_of_the_same_block_and_tree_type() {
        // specification/BLOCKS.md, Breaking rules: logs and planks are soft blocks;
        // game-mechanics/BLOCKS.md, Blocks: drops and tools: "itself", one item.
        for block in WoodBlock::all() {
            for tool in breakers() {
                assert_eq!(
                    block.drops(tool),
                    Some((block, 1)),
                    "{block:?} broken with {tool:?}"
                );
            }
        }
    }

    #[test]
    fn the_hand_takes_three_seconds() {
        // game-mechanics/BREAKING-TIMES.md: log, planks, hand 3 s.
        for block in WoodBlock::all() {
            assert_eq!(
                block.break_time(None, GameMode::Survival),
                Duration::from_secs(3),
                "{block:?}"
            );
        }
    }

    #[test]
    fn the_axe_takes_the_times_of_the_breaking_times_table() {
        // game-mechanics/BREAKING-TIMES.md, row "Log, planks, wooden stairs".
        let expected = [
            (Material::Wood, 1500),
            (Material::Stone, 750),
            (Material::Copper, 750),
            (Material::Iron, 500),
            (Material::Gold, 250),
            (Material::Diamond, 400),
        ];
        for block in WoodBlock::all() {
            for (material, millis) in expected {
                let axe = Tool {
                    class: ToolClass::Axe,
                    material,
                };
                assert_eq!(
                    block.break_time(Some(axe), GameMode::Survival),
                    Duration::from_millis(millis),
                    "{block:?} with a {material:?} axe"
                );
            }
        }
    }

    #[test]
    fn a_tool_of_another_class_takes_the_hand_time() {
        // game-mechanics/BREAKING-TIMES.md: a tool of another class works like the hand.
        for block in WoodBlock::all() {
            for class in OTHER_CLASSES {
                for material in MATERIALS {
                    let tool = Tool { class, material };
                    assert_eq!(
                        block.break_time(Some(tool), GameMode::Survival),
                        block.break_time(None, GameMode::Survival),
                        "{block:?} with {tool:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn items_of_different_tree_types_or_kinds_never_share_a_slot() {
        // specification/ITEMS.md: same kind and same state share one slot.
        for a in WoodBlock::all() {
            for b in WoodBlock::all() {
                assert_eq!(a.stacks_with(b), a == b, "{a:?} and {b:?}");
            }
        }
    }

    #[test]
    fn the_tree_types_break_drop_and_stack_alike() {
        for kind in WoodKind::ALL {
            let oak = WoodBlock {
                kind,
                tree: TreeType::Oak,
            };
            for tree in TreeType::ALL {
                let block = WoodBlock { kind, tree };
                assert!(block.stacks_with(block));
                assert_eq!(block.is_solid(), oak.is_solid());
                assert_eq!(block.is_placeable(), oak.is_placeable());
                for tool in breakers() {
                    assert_eq!(
                        block.break_time(tool, GameMode::Survival),
                        oak.break_time(tool, GameMode::Survival),
                        "{block:?}"
                    );
                    assert_eq!(
                        block.drops(tool).map(|(_, count)| count),
                        Some(1),
                        "{block:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn each_block_has_its_own_16_by_16_texture() {
        // game-mechanics/ART-STYLE.md: 16 by 16 pixels per block face;
        // specification/BLOCKS.md: the player tells the woods apart.
        let mut seen = std::collections::HashSet::new();
        for block in WoodBlock::all() {
            let name = block.texture();
            assert!(seen.insert(name), "{block:?} shares its texture {name}");
            let bytes = BuiltIn.bytes(name).unwrap_or_default();
            // PNG header: signature, then the IHDR width and height as big-endian u32.
            assert_eq!(
                bytes.get(..8),
                Some(&b"\x89PNG\r\n\x1a\n"[..]),
                "{name} is a PNG"
            );
            assert_eq!(
                bytes.get(16..24),
                Some(&[0, 0, 0, 16, 0, 0, 0, 16][..]),
                "{name} is 16 by 16"
            );
        }
    }

    #[test]
    fn creative_mode_breaks_at_once() {
        for block in WoodBlock::all() {
            assert_eq!(block.break_time(None, GameMode::Creative), Duration::ZERO);
        }
    }
}

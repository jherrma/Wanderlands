//! The logs and planks of the four tree types (issue #127): their ids, tree-type
//! state, names, properties, drops and breaking times; and the orientation
//! state of a log, which faces show its rings and which its bark, and the
//! orientation a placed log takes (issue #140; `game-mechanics/BLOCKS.md`,
//! Blocks: log orientation, status open).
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

use bevy::math::IVec3;

use crate::items::tools::{Tool, ToolClass};

use crate::blocks::times;
use crate::blocks::tree_type::TreeType;
use crate::modes::GameMode;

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

    /// How long breaking a log or planks block takes, by hand (`None`) or
    /// with a tool, the same for every tree type, which differ only in their
    /// look. The axe is faster; a tool of another class works like the hand.
    /// In creative mode every block breaks at once.
    pub fn break_time(self, tool: Option<Tool>, mode: GameMode) -> Duration {
        if mode == GameMode::Creative {
            return Duration::ZERO;
        }
        match tool {
            Some(Tool {
                class: ToolClass::Axe,
                material,
            }) => times::HARDNESS_2_0.tool_time(material, true),
            _ => times::HARDNESS_2_0.hand_time(true),
        }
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
        self.kind.break_time(tool, mode)
    }

    /// Whether two items share one inventory slot.
    /// Items of the same kind and the same state share one slot
    /// (`specification/ITEMS.md`, Inventory and stacking).
    pub fn stacks_with(self, other: WoodBlock) -> bool {
        self == other
    }

    /// The logical name of the texture that stands for the whole block where
    /// one picture is needed, for the asset lookup (`src/assets.rs`): the
    /// planks face, or the bark of a log. The faces of a placed log are
    /// [`Log::face_texture`].
    pub fn texture(self) -> &'static str {
        match (self.kind, self.tree) {
            (WoodKind::Log, tree) => Log::side_texture(tree),
            (WoodKind::Planks, TreeType::Oak) => "wanderlands:block/oak_planks",
            (WoodKind::Planks, TreeType::Birch) => "wanderlands:block/birch_planks",
            (WoodKind::Planks, TreeType::Beech) => "wanderlands:block/beech_planks",
            (WoodKind::Planks, TreeType::Pine) => "wanderlands:block/pine_planks",
        }
    }
}

/// The orientation of a log: the axis it runs along (`specification/BLOCKS.md`,
/// Trees, Log orientation; `game-mechanics/BLOCKS.md`, Blocks: log
/// orientation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LogAxis {
    /// Upright, along y. The logs of a grown tree are upright.
    Y,
    /// Lying along x.
    X,
    /// Lying along z.
    Z,
}

impl LogAxis {
    pub const ALL: [LogAxis; 3] = [LogAxis::Y, LogAxis::X, LogAxis::Z];

    /// The value of the orientation state, as saves and messages store it.
    pub fn state_value(self) -> &'static str {
        match self {
            LogAxis::Y => "y",
            LogAxis::X => "x",
            LogAxis::Z => "z",
        }
    }

    /// The orientation for a stored state value; `None` for an unknown value.
    pub fn from_state_value(value: &str) -> Option<LogAxis> {
        LogAxis::ALL
            .into_iter()
            .find(|axis| axis.state_value() == value)
    }

    /// A unit step along the axis.
    pub fn vector(self) -> IVec3 {
        match self {
            LogAxis::Y => IVec3::Y,
            LogAxis::X => IVec3::X,
            LogAxis::Z => IVec3::Z,
        }
    }

    /// The orientation of a log placed at `place` by a player whose feet are
    /// in the block place `feet`: upright in the player's own column (straight
    /// above or below the player), otherwise along the horizontal axis in
    /// which `place` is farther from the player; along x on a tie (open).
    pub fn placed(feet: IVec3, place: IVec3) -> LogAxis {
        // Whole distances, so no place of the grid overflows (rule 28).
        let along_x = (i64::from(place.x) - i64::from(feet.x)).unsigned_abs();
        let along_z = (i64::from(place.z) - i64::from(feet.z)).unsigned_abs();
        if along_x == 0 && along_z == 0 {
            LogAxis::Y
        } else if along_x >= along_z {
            LogAxis::X
        } else {
            LogAxis::Z
        }
    }
}

/// One placed log: its tree-type state and its orientation state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Log {
    pub tree: TreeType,
    pub axis: LogAxis,
}

impl Log {
    /// Every log: each tree type in each orientation.
    pub fn all() -> impl Iterator<Item = Log> {
        TreeType::ALL
            .into_iter()
            .flat_map(|tree| LogAxis::ALL.map(|axis| Log { tree, axis }))
    }

    /// The logical name of the rings, shown on the two ends of a log.
    pub fn top_texture(tree: TreeType) -> &'static str {
        match tree {
            TreeType::Oak => "wanderlands:block/oak_log_top",
            TreeType::Birch => "wanderlands:block/birch_log_top",
            TreeType::Beech => "wanderlands:block/beech_log_top",
            TreeType::Pine => "wanderlands:block/pine_log_top",
        }
    }

    /// The logical name of the bark, shown on the four faces along a log.
    pub fn side_texture(tree: TreeType) -> &'static str {
        match tree {
            TreeType::Oak => "wanderlands:block/oak_log_side",
            TreeType::Birch => "wanderlands:block/birch_log_side",
            TreeType::Beech => "wanderlands:block/beech_log_side",
            TreeType::Pine => "wanderlands:block/pine_log_side",
        }
    }

    /// Whether the face whose outward direction is `normal` is one of the
    /// two ends of the log, which show its rings.
    pub fn is_end(self, normal: IVec3) -> bool {
        normal != IVec3::ZERO && normal.dot(self.axis.vector()) != 0
    }

    /// The logical name of the texture the face with outward direction
    /// `normal` shows: the rings on the two ends, the bark on the other four.
    pub fn face_texture(self, normal: IVec3) -> &'static str {
        if self.is_end(normal) {
            Log::top_texture(self.tree)
        } else {
            Log::side_texture(self.tree)
        }
    }

    /// The direction in the world the up-down of the texture of the face
    /// `normal` runs along: the bark runs the length of the log. `None` for
    /// the ends, whose rings need no direction.
    pub fn grain(self, normal: IVec3) -> Option<IVec3> {
        (!self.is_end(normal)).then_some(self.axis.vector())
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::ids::{BASE_NAMESPACE, is_valid_id};
    use crate::items::tools::Material;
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
            assert!(
                is_valid_id(id),
                "{id} breaks the id rules of game-mechanics/BLOCKS.md (Ids)"
            );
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
            (Material::Copper, 600),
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
    fn each_block_has_its_own_texture() {
        // specification/BLOCKS.md: the player tells the woods apart. That
        // each texture is a 16 by 16 built-in picture is checked in
        // tests/block_textures.rs.
        let mut seen = std::collections::HashSet::new();
        for block in WoodBlock::all() {
            let name = block.texture();
            assert!(seen.insert(name), "{block:?} shares its texture {name}");
        }
    }

    const ALL_FACES: [IVec3; 6] = crate::faces::FACES;

    /// The faces of `log` that show its rings.
    fn ends(log: Log) -> Vec<IVec3> {
        ALL_FACES
            .into_iter()
            .filter(|&normal| log.face_texture(normal) == Log::top_texture(log.tree))
            .collect()
    }

    #[test]
    fn an_upright_log_shows_rings_on_top_and_bottom_and_bark_on_the_sides() {
        // game-mechanics/BLOCKS.md, Blocks: log orientation: faces.
        for tree in TreeType::ALL {
            let log = Log {
                tree,
                axis: LogAxis::Y,
            };
            assert_eq!(log.face_texture(IVec3::Y), Log::top_texture(tree), "top");
            assert_eq!(
                log.face_texture(IVec3::NEG_Y),
                Log::top_texture(tree),
                "bottom"
            );
            for side in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
                assert_eq!(log.face_texture(side), Log::side_texture(tree), "{side}");
            }
        }
    }

    #[test]
    fn a_lying_log_shows_rings_on_the_two_faces_along_its_axis_and_bark_on_the_others() {
        // game-mechanics/BLOCKS.md, Blocks: log orientation: faces.
        for tree in TreeType::ALL {
            let along_x = Log {
                tree,
                axis: LogAxis::X,
            };
            assert_eq!(
                ends(along_x),
                vec![IVec3::X, IVec3::NEG_X],
                "{tree:?} along x"
            );
            let along_z = Log {
                tree,
                axis: LogAxis::Z,
            };
            assert_eq!(
                ends(along_z),
                vec![IVec3::Z, IVec3::NEG_Z],
                "{tree:?} along z"
            );
            for log in [along_x, along_z] {
                let bark = ALL_FACES
                    .into_iter()
                    .filter(|&n| log.face_texture(n) == Log::side_texture(tree))
                    .count();
                assert_eq!(bark, 4, "{log:?} shows bark on the four other faces");
            }
        }
    }

    #[test]
    fn the_bark_runs_the_length_of_the_log() {
        // specification/BLOCKS.md, Trees, Log orientation: the bark runs the
        // length of the log; the rings need no direction.
        for log in Log::all() {
            for normal in ALL_FACES {
                let expected = (normal.dot(log.axis.vector()) == 0).then_some(log.axis.vector());
                assert_eq!(log.grain(normal), expected, "{log:?} face {normal}");
            }
        }
    }

    #[test]
    fn a_log_placed_above_the_player_is_upright() {
        // game-mechanics/BLOCKS.md, Blocks: log orientation: placing.
        let feet = IVec3::new(4, 64, -7);
        assert_eq!(LogAxis::placed(feet, IVec3::new(4, 66, -7)), LogAxis::Y);
    }

    #[test]
    fn a_log_placed_below_the_player_is_upright() {
        let feet = IVec3::new(4, 64, -7);
        assert_eq!(LogAxis::placed(feet, IVec3::new(4, 63, -7)), LogAxis::Y);
    }

    #[test]
    fn a_log_placed_beside_the_player_farther_along_x_lies_along_x() {
        let feet = IVec3::new(4, 64, -7);
        for place in [
            IVec3::new(6, 64, -7),
            IVec3::new(1, 65, -8),
            IVec3::new(7, 63, -5),
        ] {
            assert_eq!(LogAxis::placed(feet, place), LogAxis::X, "{place}");
        }
    }

    #[test]
    fn a_log_placed_beside_the_player_farther_along_z_lies_along_z() {
        let feet = IVec3::new(4, 64, -7);
        for place in [
            IVec3::new(4, 64, -5),
            IVec3::new(5, 65, -10),
            IVec3::new(2, 63, -4),
        ] {
            assert_eq!(LogAxis::placed(feet, place), LogAxis::Z, "{place}");
        }
    }

    #[test]
    fn a_log_placed_as_far_along_x_as_along_z_lies_along_x() {
        // game-mechanics/BLOCKS.md, Blocks: log orientation: tie (open).
        let feet = IVec3::new(4, 64, -7);
        assert_eq!(LogAxis::placed(feet, IVec3::new(5, 64, -8)), LogAxis::X);
    }

    #[test]
    fn placing_far_from_the_player_never_crashes() {
        // Rule 28: no overflow on the extremes of the grid.
        let corners = [IVec3::MIN, IVec3::MAX, IVec3::new(i32::MIN, 0, i32::MAX)];
        for feet in corners {
            for place in corners {
                let _ = LogAxis::placed(feet, place);
            }
        }
    }

    #[test]
    fn every_orientation_round_trips_through_its_state_value() {
        for axis in LogAxis::ALL {
            assert_eq!(LogAxis::from_state_value(axis.state_value()), Some(axis));
        }
        assert_eq!(LogAxis::from_state_value("upright"), None);
    }

    #[test]
    fn creative_mode_breaks_at_once() {
        for block in WoodBlock::all() {
            assert_eq!(block.break_time(None, GameMode::Creative), Duration::ZERO);
        }
    }
}

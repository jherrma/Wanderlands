//! The leaves of the four tree types (issue #128): their id, tree-type state,
//! names, properties, breaking time, drops and the log connection that keeps
//! them from decaying.
//!
//! Leaves are one block kind with a tree-type state (`specification/BLOCKS.md`,
//! Trees; `game-mechanics/BLOCKS.md`, Blocks: ids and states). The tree types
//! differ only in their look and in the sapling they drop. Like `wood`, this is
//! a small table beside the tables of `blocks`, `stone` and `wood`, until the
//! block registry (issue #14) takes them over. Every value comes from the game
//! spec: `game-mechanics/BLOCKS.md`, `game-mechanics/BREAKING-TIMES.md`,
//! `specification/FLUIDS.md` (Water) and `game-mechanics/MISC.md` (Trees:
//! leaves and saplings).
//!
//! Open numbers (`game-mechanics/MISC.md`, issue #94) are `None` here and are
//! not guessed: the chances of a sapling and of sticks, the stick count, the
//! greatest connection distance to a log, and the chance and timing of decay.
//! The rules that use them take them as arguments, so they can be wired in
//! once the game spec gives them.

#![allow(
    dead_code,
    reason = "breaking, drops, decay and the inventory are not written yet"
)]

use std::collections::{HashSet, VecDeque};
use std::time::Duration;

use bevy::math::IVec3;

use crate::blocks::{GameMode, Tool};
use crate::wood::TreeType;

/// The full id of the leaves kind (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
pub const ID: &str = "wanderlands:leaves";

/// One game tick lasts 0.05 s; breaking times are whole ticks
/// (`game-mechanics/BREAKING-TIMES.md`).
const TICK: Duration = Duration::from_millis(50);

/// Breaking time, in ticks, by hand and with every tool: 0.3 s
/// (`game-mechanics/BREAKING-TIMES.md`, row "Leaves"; hardness 0.2). No tool
/// class is faster on leaves (`game-mechanics/BLOCKS.md`, Blocks: drops and tools).
const BREAK_TICKS: u32 = 6;

/// The chances of what broken or decayed leaves give. Open in the game spec
/// (`game-mechanics/MISC.md`, Trees: leaves and saplings; issue #94).
pub const DROP_CHANCES: Option<DropChances> = None;

/// The greatest distance through other leaves at which leaves still count as
/// connected to a log. Open in the game spec (`game-mechanics/MISC.md`; issue #94).
pub const CONNECTION_DISTANCE: Option<u32> = None;

/// How much light passes through a block (`game-mechanics/BLOCKS.md`, Blocks:
/// properties, column "Transparent").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightPassage {
    /// Light passes through in part. How much is not a number in the game spec.
    InPart,
}

/// The chances of what broken leaves give, each from 0 to 1. A sapling and
/// sticks never come together: `game-mechanics/BLOCKS.md` (Blocks: drops and
/// tools) gives "a sapling of its tree type, or sticks; otherwise nothing".
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DropChances {
    pub sapling: f64,
    pub sticks: f64,
    pub stick_count: u32,
}

/// What broken or decayed leaves give.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeafDrop {
    Nothing,
    /// One sapling of the given tree type.
    Sapling(TreeType),
    /// This many sticks.
    Sticks(u32),
}

/// One leaves block, or its item: the tree-type state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Leaves {
    pub tree: TreeType,
}

impl Leaves {
    /// Every leaves block, four in all.
    pub fn all() -> impl Iterator<Item = Leaves> {
        TreeType::ALL.into_iter().map(|tree| Leaves { tree })
    }

    /// The block for a stored id and tree-type state; `None` if either is unknown.
    pub fn from_stored(id: &str, tree: &str) -> Option<Leaves> {
        if id != ID {
            return None;
        }
        Some(Leaves {
            tree: TreeType::from_state_value(tree)?,
        })
    }

    /// The name the player sees (English; `specification/BLOCKS.md`, Trees: Names).
    pub fn name(self) -> &'static str {
        match self.tree {
            TreeType::Oak => "oak leaves",
            TreeType::Birch => "birch leaves",
            TreeType::Beech => "beech leaves",
            TreeType::Pine => "pine needles",
        }
    }

    /// Leaves can be placed (`game-mechanics/BLOCKS.md`, Blocks: properties).
    pub fn is_placeable(self) -> bool {
        true
    }

    /// Whether the player stands on leaves; `None` while the game spec leaves
    /// it open (`game-mechanics/BLOCKS.md`, Blocks: properties; issue #93).
    pub fn is_solid(self) -> Option<bool> {
        None
    }

    /// Whether placing a block replaces leaves; `None` while the game spec
    /// leaves it open (`game-mechanics/BLOCKS.md`, Blocks: properties; issue #93).
    pub fn is_replaceable(self) -> Option<bool> {
        None
    }

    /// Light passes through leaves in part (`specification/BLOCKS.md`, Trees).
    pub fn light_passage(self) -> LightPassage {
        LightPassage::InPart
    }

    /// The light level leaves give (`game-mechanics/LIGHT.md`): none.
    pub fn light(self) -> u8 {
        0
    }

    /// Water never flows into or through leaves (`specification/FLUIDS.md`, Water).
    pub fn stops_water(self) -> bool {
        true
    }

    /// How long breaking it takes: 0.3 s by hand and with every tool. In
    /// creative mode every block breaks at once.
    pub fn break_time(self, _tool: Option<Tool>, mode: GameMode) -> Duration {
        if mode == GameMode::Creative {
            return Duration::ZERO;
        }
        TICK * BREAK_TICKS
    }

    /// What breaking or decay gives, from the game spec's chances and one
    /// random `roll` in [0, 1). `None` while the chances are open (issue #94).
    /// The tool does not matter: leaves are soft blocks (`specification/BLOCKS.md`,
    /// Breaking rules), and decayed leaves are removed like broken leaves.
    pub fn drops(self, roll: f64) -> Option<LeafDrop> {
        DROP_CHANCES.map(|chances| self.drops_with(chances, roll))
    }

    /// What breaking or decay gives with the given chances and one random
    /// `roll` in [0, 1): a sapling below `sapling`, sticks in the next
    /// `sticks`, otherwise nothing. The sapling is always of this tree type.
    pub fn drops_with(self, chances: DropChances, roll: f64) -> LeafDrop {
        if roll < chances.sapling {
            LeafDrop::Sapling(self.tree)
        } else if roll < chances.sapling + chances.sticks && chances.stick_count > 0 {
            LeafDrop::Sticks(chances.stick_count)
        } else {
            LeafDrop::Nothing
        }
    }

    /// Whether two items share one inventory slot: the same tree type only
    /// (`specification/ITEMS.md`, Inventory and stacking).
    pub fn stacks_with(self, other: Leaves) -> bool {
        self == other
    }

    /// The logical name of the face texture, for the asset lookup (`src/assets.rs`).
    pub fn texture(self) -> &'static str {
        match self.tree {
            TreeType::Oak => "wanderlands:block/oak_leaves",
            TreeType::Birch => "wanderlands:block/birch_leaves",
            TreeType::Beech => "wanderlands:block/beech_leaves",
            TreeType::Pine => "wanderlands:block/pine_leaves",
        }
    }
}

/// What a place holds, as far as the log connection of leaves is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holds {
    /// A log of any tree type.
    Log,
    /// Leaves of any tree type.
    Leaves,
    /// Anything else, or a place outside the world.
    Other,
}

/// The six places that share a face with a place.
const FACES: [IVec3; 6] = [
    IVec3::X,
    IVec3::NEG_X,
    IVec3::Y,
    IVec3::NEG_Y,
    IVec3::Z,
    IVec3::NEG_Z,
];

/// Whether the leaves at `start` are connected to a log through other leaves
/// within `max_distance` steps (`specification/BLOCKS.md`, Trees: leaves).
/// Leaves next to a log are 1 step from it; each further leaves block on the
/// way adds 1. Connected leaves never decay. The search goes from face to
/// face, only through leaves, and visits at most the places within
/// `max_distance`, so its cost is bounded.
pub fn connected_to_log(start: IVec3, max_distance: u32, at: impl Fn(IVec3) -> Holds) -> bool {
    if max_distance == 0 {
        return false;
    }
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([(start, 0u32)]);
    while let Some((pos, steps)) = queue.pop_front() {
        for face in FACES {
            let next = pos + face;
            match at(next) {
                Holds::Log => return true,
                Holds::Leaves if steps + 1 < max_distance && seen.insert(next) => {
                    queue.push_back((next, steps + 1));
                }
                _ => {}
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::assets::{AssetSource, BuiltIn};
    use crate::blocks::{BASE_NAMESPACE, Material, ToolClass, is_valid_id};
    use std::collections::HashMap;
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
        ToolClass::Scissors,
        ToolClass::Sword,
    ];

    /// Chances for the tests only; the game spec's are open (issue #94).
    const TEST_CHANCES: DropChances = DropChances {
        sapling: 0.25,
        sticks: 0.125,
        stick_count: 2,
    };

    /// Every breaker: the hand and every tool of every class and material.
    fn breakers() -> Vec<Option<Tool>> {
        let tools = CLASSES
            .into_iter()
            .flat_map(|class| MATERIALS.map(|material| Some(Tool { class, material })));
        std::iter::once(None).chain(tools).collect()
    }

    /// Rolls spread evenly over [0, 1).
    fn rolls() -> impl Iterator<Item = f64> {
        (0..1024).map(|i| f64::from(i) / 1024.0)
    }

    /// A small world: the given places hold logs or leaves, every other place
    /// holds something else.
    fn world(logs: &[IVec3], leaves: &[IVec3]) -> impl Fn(IVec3) -> Holds {
        let mut map = HashMap::new();
        for &pos in leaves {
            map.insert(pos, Holds::Leaves);
        }
        for &pos in logs {
            map.insert(pos, Holds::Log);
        }
        move |pos| map.get(&pos).copied().unwrap_or(Holds::Other)
    }

    /// A row of leaves from x = 1 to x = `len`, with a log at x = 0.
    fn row(len: i32) -> (Vec<IVec3>, Vec<IVec3>) {
        let leaves = (1..=len).map(|x| IVec3::new(x, 0, 0)).collect();
        (vec![IVec3::ZERO], leaves)
    }

    #[test]
    fn the_leaves_have_the_id_of_the_game_spec() {
        // game-mechanics/BLOCKS.md, Blocks: ids and states.
        assert_eq!(ID, "wanderlands:leaves");
        assert!(is_valid_id(ID));
        assert_eq!(ID.split(':').next(), Some(BASE_NAMESPACE));
    }

    #[test]
    fn the_tree_type_is_a_state_of_one_kind() {
        assert_eq!(Leaves::all().count(), 4);
        for leaves in Leaves::all() {
            assert_eq!(
                Leaves::from_stored(ID, leaves.tree.state_value()),
                Some(leaves)
            );
        }
    }

    #[test]
    fn an_unknown_id_or_tree_type_is_rejected_without_a_crash() {
        for (id, tree) in [
            (ID, "maple"),
            (ID, ""),
            (ID, "OAK"),
            ("wanderlands:log", "oak"),
            ("leaves", "oak"),
            ("otherpack:leaves", "oak"),
            ("", ""),
        ] {
            assert_eq!(Leaves::from_stored(id, tree), None, "{id} with {tree}");
        }
    }

    #[test]
    fn the_player_sees_the_names_of_the_spec() {
        // specification/BLOCKS.md, Trees: Names.
        let expected = [
            (TreeType::Oak, "oak leaves"),
            (TreeType::Birch, "birch leaves"),
            (TreeType::Beech, "beech leaves"),
            (TreeType::Pine, "pine needles"),
        ];
        for (tree, name) in expected {
            assert_eq!(Leaves { tree }.name(), name);
        }
    }

    #[test]
    fn leaves_let_light_through_in_part_stop_water_and_give_no_light() {
        // specification/BLOCKS.md, Trees; specification/FLUIDS.md, Water;
        // game-mechanics/BLOCKS.md, Blocks: properties.
        for leaves in Leaves::all() {
            assert_eq!(leaves.light_passage(), LightPassage::InPart);
            assert!(leaves.stops_water(), "{leaves:?} stops water");
            assert_eq!(leaves.light(), 0);
            assert!(leaves.is_placeable());
        }
    }

    #[test]
    fn what_the_spec_leaves_open_stays_open() {
        // game-mechanics/BLOCKS.md (issue #93) and game-mechanics/MISC.md (issue #94).
        for leaves in Leaves::all() {
            assert_eq!(leaves.is_solid(), None);
            assert_eq!(leaves.is_replaceable(), None);
            assert_eq!(leaves.drops(0.0), None);
        }
        assert_eq!(DROP_CHANCES, None);
        assert_eq!(CONNECTION_DISTANCE, None);
    }

    #[test]
    fn leaves_break_in_0_3_seconds_by_hand_and_with_every_tool() {
        // game-mechanics/BREAKING-TIMES.md, row "Leaves (every tree type)".
        for leaves in Leaves::all() {
            for tool in breakers() {
                assert_eq!(
                    leaves.break_time(tool, GameMode::Survival),
                    Duration::from_millis(300),
                    "{leaves:?} with {tool:?}"
                );
            }
        }
    }

    #[test]
    fn creative_mode_breaks_at_once() {
        for leaves in Leaves::all() {
            assert_eq!(leaves.break_time(None, GameMode::Creative), Duration::ZERO);
        }
    }

    #[test]
    fn leaves_give_a_sapling_of_their_own_tree_type_never_another() {
        for leaves in Leaves::all() {
            for roll in rolls() {
                if let LeafDrop::Sapling(tree) = leaves.drops_with(TEST_CHANCES, roll) {
                    assert_eq!(tree, leaves.tree, "{leaves:?} at roll {roll}");
                }
            }
        }
    }

    #[test]
    fn the_drop_follows_the_chances() {
        let leaves = Leaves {
            tree: TreeType::Beech,
        };
        let mut saplings = 0;
        let mut sticks = 0;
        let mut nothing = 0;
        for roll in rolls() {
            match leaves.drops_with(TEST_CHANCES, roll) {
                LeafDrop::Sapling(_) => saplings += 1,
                LeafDrop::Sticks(count) => {
                    assert_eq!(count, TEST_CHANCES.stick_count);
                    sticks += 1;
                }
                LeafDrop::Nothing => nothing += 1,
            }
        }
        // 1024 even rolls: a quarter, an eighth and the rest.
        assert_eq!((saplings, sticks, nothing), (256, 128, 640));
    }

    #[test]
    fn zero_chances_give_nothing() {
        let none = DropChances {
            sapling: 0.0,
            sticks: 0.0,
            stick_count: 1,
        };
        for leaves in Leaves::all() {
            for roll in rolls() {
                assert_eq!(leaves.drops_with(none, roll), LeafDrop::Nothing);
            }
        }
    }

    #[test]
    fn the_tree_types_behave_alike() {
        let oak = Leaves {
            tree: TreeType::Oak,
        };
        for leaves in Leaves::all() {
            assert_eq!(leaves.light_passage(), oak.light_passage());
            assert_eq!(leaves.stops_water(), oak.stops_water());
            assert_eq!(leaves.is_placeable(), oak.is_placeable());
            for tool in breakers() {
                assert_eq!(
                    leaves.break_time(tool, GameMode::Survival),
                    oak.break_time(tool, GameMode::Survival)
                );
            }
            for roll in rolls() {
                let same_kind = match (
                    leaves.drops_with(TEST_CHANCES, roll),
                    oak.drops_with(TEST_CHANCES, roll),
                ) {
                    (LeafDrop::Sapling(_), LeafDrop::Sapling(_)) => true,
                    (a, b) => a == b,
                };
                assert!(same_kind, "{leaves:?} at roll {roll}");
            }
        }
    }

    #[test]
    fn items_of_different_tree_types_never_share_a_slot() {
        for a in Leaves::all() {
            for b in Leaves::all() {
                assert_eq!(a.stacks_with(b), a == b);
            }
        }
    }

    #[test]
    fn each_tree_type_has_its_own_16_by_16_texture() {
        // game-mechanics/ART-STYLE.md; specification/BLOCKS.md: each looks like its tree.
        let mut seen = HashSet::new();
        let mut pictures = HashSet::new();
        for leaves in Leaves::all() {
            let name = leaves.texture();
            assert!(seen.insert(name), "{leaves:?} shares its texture {name}");
            let bytes = BuiltIn.bytes(name).unwrap_or_default();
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
            assert!(pictures.insert(bytes), "{name} looks like another");
        }
    }

    #[test]
    fn leaves_next_to_a_log_are_connected() {
        let (logs, leaves) = row(1);
        assert!(connected_to_log(IVec3::X, 1, world(&logs, &leaves)));
    }

    #[test]
    fn leaves_within_the_distance_are_connected_and_beyond_it_not() {
        let (logs, leaves) = row(8);
        let at = world(&logs, &leaves);
        for x in 1..=8 {
            let pos = IVec3::new(x, 0, 0);
            for max in 1..=8 {
                let in_reach = u32::try_from(x).is_ok_and(|x| x <= max);
                assert_eq!(
                    connected_to_log(pos, max, &at),
                    in_reach,
                    "leaves {x} steps from the log, distance {max}"
                );
            }
        }
    }

    #[test]
    fn the_connection_goes_only_through_leaves() {
        // A gap of air between the leaves and the log cuts the connection.
        let logs = [IVec3::ZERO];
        let leaves = [IVec3::new(2, 0, 0), IVec3::new(3, 0, 0)];
        assert!(!connected_to_log(
            IVec3::new(3, 0, 0),
            8,
            world(&logs, &leaves)
        ));
    }

    #[test]
    fn after_the_last_log_is_broken_no_leaves_are_connected() {
        let (_, leaves) = row(4);
        let at = world(&[], &leaves);
        for pos in leaves.iter().copied() {
            assert!(!connected_to_log(pos, 8, &at));
        }
    }

    #[test]
    fn the_connection_takes_the_shortest_way_round_a_bend() {
        // Log at the origin; leaves go up 3 and across 2, and also straight across.
        let logs = [IVec3::ZERO];
        let leaves = [
            IVec3::new(0, 1, 0),
            IVec3::new(0, 2, 0),
            IVec3::new(0, 3, 0),
            IVec3::new(1, 3, 0),
            IVec3::new(2, 3, 0),
            IVec3::new(1, 0, 0),
            IVec3::new(2, 0, 0),
            IVec3::new(2, 1, 0),
            IVec3::new(2, 2, 0),
        ];
        let at = world(&logs, &leaves);
        // (2, 3, 0) is 5 steps from the log either way round.
        assert!(connected_to_log(IVec3::new(2, 3, 0), 5, &at));
        assert!(!connected_to_log(IVec3::new(2, 3, 0), 4, &at));
    }

    #[test]
    fn the_search_stays_bounded_in_a_big_crown() {
        // Leaves everywhere and no log: the search ends after the places in reach.
        let at = |_pos: IVec3| Holds::Leaves;
        assert!(!connected_to_log(IVec3::ZERO, 6, at));
        assert!(!connected_to_log(IVec3::ZERO, 0, at));
    }
}

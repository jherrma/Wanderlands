//! The leaves of the four tree types (issue #128): their id, tree-type state,
//! names, properties, breaking time, drops, the log connection that keeps
//! them from decaying, and decay.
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
//! Randomness comes from the caller as 64-bit draws of a named, seeded stream
//! (`AGENTS.md` rule 27), never from the clock. Each draw is used as a whole
//! number: a chance of "a in b" holds when the draw modulo b is below a.
//!
//! Still open in the game spec, and so not decided here: whether leaves are
//! solid and whether they are replaceable (`game-mechanics/BLOCKS.md`, Blocks:
//! properties; issue #93), and how a player gets a leaves block as an item.

#![allow(
    dead_code,
    reason = "breaking, the world tick and the inventory do not call these rules yet"
)]

use std::collections::{HashSet, VecDeque};
use std::time::Duration;

use bevy::math::IVec3;

use crate::blocks::{GameMode, Tool, ToolClass};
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

/// Broken with the scissors, or decayed, leaves give a sapling with a chance
/// of 1 in 20 (`game-mechanics/MISC.md`, Trees: leaves and saplings).
pub const SAPLING_ONE_IN: u64 = 20;

/// ... and sticks with a chance of 1 in 50, drawn apart from the sapling.
pub const STICKS_ONE_IN: u64 = 50;

/// When sticks drop, they are 1 or 2, each with the same chance
/// (`game-mechanics/MISC.md`; status there: template, to confirm).
pub const STICK_COUNTS: [u32; 2] = [1, 2];

/// The greatest number of face-to-face steps through leaves at which leaves
/// still count as connected to a log (`game-mechanics/MISC.md`).
pub const CONNECTION_DISTANCE: u32 = 6;

/// At every tick, leaves that are not connected to a log decay with a chance
/// of `DECAY_CHANCE` in `DECAY_OUT_OF` (`game-mechanics/MISC.md`).
pub const DECAY_CHANCE: u64 = 3;
/// See [`DECAY_CHANCE`].
pub const DECAY_OUT_OF: u64 = 4096;

/// How much light passes through a block (`game-mechanics/BLOCKS.md`, Blocks:
/// properties, column "Transparent").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightPassage {
    /// Light passes through in part. How much is not a number in the game spec.
    InPart,
}

/// What broken or decayed leaves give: a sapling, sticks, both or nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LeafDrops {
    /// One sapling of this tree type, or none.
    pub sapling: Option<TreeType>,
    /// How many sticks; 0 for none.
    pub sticks: u32,
}

impl LeafDrops {
    /// Nothing at all.
    pub const NONE: LeafDrops = LeafDrops {
        sapling: None,
        sticks: 0,
    };
}

/// The three draws one broken or decayed leaves block uses: one for the
/// sapling, one for the sticks and one for the stick count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropDraws {
    pub sapling: u64,
    pub sticks: u64,
    pub stick_count: u64,
}

impl DropDraws {
    /// Three draws taken one after another from `next`.
    pub fn take(mut next: impl FnMut() -> u64) -> DropDraws {
        DropDraws {
            sapling: next(),
            sticks: next(),
            stick_count: next(),
        }
    }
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

    /// What breaking it gives. Leaves give their drop only to the scissors
    /// (`specification/BLOCKS.md`, Breaking rules); the hand and every other
    /// tool break them and they give nothing.
    pub fn drops(self, tool: Option<Tool>, draws: DropDraws) -> LeafDrops {
        match tool {
            Some(Tool {
                class: ToolClass::Scissors,
                ..
            }) => self.rolled_drops(draws),
            _ => LeafDrops::NONE,
        }
    }

    /// What decayed leaves give: the same drops, with the same chances, as
    /// leaves broken with the scissors (`game-mechanics/MISC.md`).
    pub fn decay_drops(self, draws: DropDraws) -> LeafDrops {
        self.rolled_drops(draws)
    }

    /// A sapling of this tree type with a chance of 1 in 20 and, drawn apart,
    /// 1 or 2 sticks with a chance of 1 in 50.
    fn rolled_drops(self, draws: DropDraws) -> LeafDrops {
        let sapling = draws
            .sapling
            .is_multiple_of(SAPLING_ONE_IN)
            .then_some(self.tree);
        let sticks = if draws.sticks.is_multiple_of(STICKS_ONE_IN) {
            let len = STICK_COUNTS.len() as u64;
            usize::try_from(draws.stick_count % len)
                .ok()
                .and_then(|i| STICK_COUNTS.get(i).copied())
                .unwrap_or(0)
        } else {
            0
        };
        LeafDrops { sapling, sticks }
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

/// Whether leaves decay at this tick, for one draw: never while connected to
/// a log, otherwise with a chance of 3 in 4096 (`game-mechanics/MISC.md`).
pub fn decays(connected: bool, draw: u64) -> bool {
    !connected && draw % DECAY_OUT_OF < DECAY_CHANCE
}

/// One tick of decay over the leaves at `places`: the places whose leaves
/// decay at this tick. Each leaves block takes its own draw from `next`, so
/// unconnected leaves go one after another, not all at once. Leaves connected
/// to a log within [`CONNECTION_DISTANCE`] never decay.
pub fn decay_tick(
    places: &[IVec3],
    at: impl Fn(IVec3) -> Holds,
    mut next: impl FnMut() -> u64,
) -> Vec<IVec3> {
    places
        .iter()
        .copied()
        .filter(|&place| {
            let draw = next();
            decays(connected_to_log(place, CONNECTION_DISTANCE, &at), draw)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::assets::{AssetSource, BuiltIn};
    use crate::blocks::{BASE_NAMESPACE, Material, is_valid_id};
    use std::collections::HashMap;
    use wanderlands::worldgen::WorldSeed;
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
    const SCISSORS: Option<Tool> = Some(Tool {
        class: ToolClass::Scissors,
        material: Material::Iron,
    });

    /// Every breaker: the hand and every tool of every class and material.
    fn breakers() -> Vec<Option<Tool>> {
        let tools = CLASSES
            .into_iter()
            .flat_map(|class| MATERIALS.map(|material| Some(Tool { class, material })));
        std::iter::once(None).chain(tools).collect()
    }

    /// Every breaker but the scissors.
    fn not_scissors() -> impl Iterator<Item = Option<Tool>> {
        breakers()
            .into_iter()
            .filter(|tool| !matches!(tool, Some(t) if t.class == ToolClass::Scissors))
    }

    /// Draws that give every outcome: a whole number of rounds of 20, 50 and 2.
    fn every_draw() -> impl Iterator<Item = DropDraws> {
        (0..100u64).flat_map(|sapling| {
            (0..100u64).flat_map(move |sticks| {
                (0..2u64).map(move |stick_count| DropDraws {
                    sapling,
                    sticks,
                    stick_count,
                })
            })
        })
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

    /// A cube of leaves, `side` blocks on each edge, with no log.
    fn crown(side: i32) -> Vec<IVec3> {
        (0..side)
            .flat_map(|x| (0..side).flat_map(move |y| (0..side).map(move |z| IVec3::new(x, y, z))))
            .collect()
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
    fn whether_leaves_are_solid_or_replaceable_stays_open() {
        // game-mechanics/BLOCKS.md, Blocks: properties (issue #93).
        for leaves in Leaves::all() {
            assert_eq!(leaves.is_solid(), None);
            assert_eq!(leaves.is_replaceable(), None);
        }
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
    fn the_hand_and_every_tool_but_the_scissors_get_nothing() {
        // specification/BLOCKS.md, Breaking rules: leaves give their drop only
        // to the scissors.
        for leaves in Leaves::all() {
            for tool in not_scissors() {
                for draws in every_draw().step_by(7) {
                    assert_eq!(
                        leaves.drops(tool, draws),
                        LeafDrops::NONE,
                        "{leaves:?} with {tool:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn scissors_of_any_material_get_the_drop() {
        let always = DropDraws {
            sapling: 0,
            sticks: 0,
            stick_count: 0,
        };
        for material in MATERIALS {
            let scissors = Some(Tool {
                class: ToolClass::Scissors,
                material,
            });
            let leaves = Leaves {
                tree: TreeType::Oak,
            };
            assert_ne!(
                leaves.drops(scissors, always),
                LeafDrops::NONE,
                "{material:?}"
            );
        }
    }

    #[test]
    fn with_the_scissors_a_sapling_comes_1_in_20_and_sticks_1_in_50() {
        // game-mechanics/MISC.md, Trees: leaves and saplings.
        let leaves = Leaves {
            tree: TreeType::Beech,
        };
        let total = every_draw().count();
        let saplings = every_draw()
            .filter(|&d| leaves.drops(SCISSORS, d).sapling.is_some())
            .count();
        let sticks = every_draw()
            .filter(|&d| leaves.drops(SCISSORS, d).sticks > 0)
            .count();
        assert_eq!(saplings * 20, total, "a sapling in 1 of 20 draws");
        assert_eq!(sticks * 50, total, "sticks in 1 of 50 draws");
    }

    #[test]
    fn a_sapling_and_sticks_are_drawn_apart_so_both_either_or_neither_come() {
        let leaves = Leaves {
            tree: TreeType::Oak,
        };
        let outcomes: HashSet<(bool, bool)> = every_draw()
            .map(|d| leaves.drops(SCISSORS, d))
            .map(|drops| (drops.sapling.is_some(), drops.sticks > 0))
            .collect();
        assert_eq!(outcomes.len(), 4, "both, either and neither all happen");
    }

    #[test]
    fn sticks_come_as_1_or_2_with_the_same_chance() {
        // game-mechanics/MISC.md, Stick count.
        let leaves = Leaves {
            tree: TreeType::Pine,
        };
        let counts: Vec<u32> = every_draw()
            .map(|d| leaves.drops(SCISSORS, d).sticks)
            .filter(|&n| n > 0)
            .collect();
        let ones = counts.iter().filter(|&&n| n == 1).count();
        let twos = counts.iter().filter(|&&n| n == 2).count();
        assert_eq!(ones + twos, counts.len(), "only 1 or 2 sticks");
        assert_eq!(ones, twos, "1 and 2 equally often");
    }

    #[test]
    fn leaves_give_a_sapling_of_their_own_tree_type_never_another() {
        for leaves in Leaves::all() {
            for draws in every_draw() {
                for drops in [leaves.drops(SCISSORS, draws), leaves.decay_drops(draws)] {
                    if let Some(tree) = drops.sapling {
                        assert_eq!(tree, leaves.tree, "{leaves:?} with {draws:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn decayed_leaves_give_what_leaves_broken_with_the_scissors_give() {
        // game-mechanics/MISC.md, Drops of decayed leaves.
        for leaves in Leaves::all() {
            for draws in every_draw() {
                assert_eq!(leaves.decay_drops(draws), leaves.drops(SCISSORS, draws));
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
            for draws in every_draw().step_by(3) {
                let a = leaves.decay_drops(draws);
                let b = oak.decay_drops(draws);
                assert_eq!(a.sapling.is_some(), b.sapling.is_some());
                assert_eq!(a.sticks, b.sticks);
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
    fn the_game_connects_leaves_up_to_6_steps_from_a_log() {
        // game-mechanics/MISC.md, Connection distance: at most 6 steps.
        let (logs, leaves) = row(8);
        let at = world(&logs, &leaves);
        assert!(connected_to_log(
            IVec3::new(6, 0, 0),
            CONNECTION_DISTANCE,
            &at
        ));
        assert!(!connected_to_log(
            IVec3::new(7, 0, 0),
            CONNECTION_DISTANCE,
            &at
        ));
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

    #[test]
    fn unconnected_leaves_decay_3_times_in_4096_draws() {
        // game-mechanics/MISC.md, Decay: a chance of 3 in 4096 per tick.
        let decayed = (0..4096u64).filter(|&d| decays(false, d)).count();
        assert_eq!(decayed, 3);
    }

    #[test]
    fn connected_leaves_never_decay() {
        assert!((0..4096u64).all(|d| !decays(true, d)));
        let (logs, leaves) = row(6);
        let at = world(&logs, &leaves);
        let mut stream = WorldSeed::chosen(7).stream("leaves_decay");
        for _ in 0..2000 {
            assert!(decay_tick(&leaves, &at, || stream.next_u64()).is_empty());
        }
    }

    #[test]
    fn after_the_last_log_goes_the_leaves_decay_one_after_another() {
        let leaves = crown(4);
        let at = world(&[], &leaves);
        let mut stream = WorldSeed::chosen(42).stream("leaves_decay");
        let mut left: Vec<IVec3> = leaves.clone();
        let mut ticks_with_decay = 0;
        let mut most_at_once = 0;
        for _ in 0..100_000 {
            if left.is_empty() {
                break;
            }
            let gone = decay_tick(&left, &at, || stream.next_u64());
            if !gone.is_empty() {
                ticks_with_decay += 1;
                most_at_once = most_at_once.max(gone.len());
            }
            left.retain(|place| !gone.contains(place));
        }
        assert!(left.is_empty(), "every unconnected leaves block decays");
        assert!(
            most_at_once < leaves.len() / 4,
            "not all at the same moment: at most {most_at_once} in one tick"
        );
        assert!(
            ticks_with_decay > leaves.len() / 2,
            "they go one after another"
        );
    }
}

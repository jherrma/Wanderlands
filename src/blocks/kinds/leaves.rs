//! The leaves of the four tree types (issue #128): their id, tree-type state,
//! names, properties, the log connection that keeps them from decaying, and
//! decay. What they give is in the scripts (`data/scripts/core/blocks.lua`).
//!
//! Leaves are one block kind with a tree-type state (`specification/BLOCKS.md`,
//! Trees; `game-mechanics/BLOCKS.md`, Blocks: ids and states). The tree types
//! differ only in their look and in the sapling they drop. Every value comes
//! from the game spec: `game-mechanics/BLOCKS.md`,
//! `game-mechanics/BREAKING-TIMES.md`, `specification/FLUIDS.md` (Water) and
//! `game-mechanics/MISC.md` (Trees: leaves and saplings).
//!
//! Randomness comes from the caller as 64-bit draws of a named, seeded stream
//! (`AGENTS.md` rule 27), never from the clock. Each draw is used as a whole
//! number: a chance of "a in b" holds when the draw modulo b is below a.
//!
//! Still open in the game spec, and so not decided here: whether leaves are
//! solid and whether they are replaceable (`game-mechanics/BLOCKS.md`, Blocks:
//! properties; issue #93), and how a player gets a leaves block as an item.

use std::collections::{HashSet, VecDeque};

use bevy::math::IVec3;

use crate::blocks::tree_type::TreeType;
use crate::faces::FACES;

/// The full id of the leaves kind (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
pub const ID: &str = "wanderlands:block:leaves";
/// The id of the leaves item (`game-mechanics/BLOCKS.md`, Ids).
pub const ITEM_ID: &str = "wanderlands:item:leaves";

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
    /// Light passes through in part: how much it drops is in
    /// `crate::light::dimming`.
    InPart,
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

/// Whether the leaves at `start` are connected to a log through other leaves
/// within `max_distance` steps (`specification/BLOCKS.md`, Trees: leaves).
/// Leaves next to a log are 1 step from it; each further leaves block on the
/// way adds 1. Connected leaves never decay. The search goes from face to
/// face, only through leaves, and visits at most the places within
/// `max_distance`, so its cost is bounded.
pub fn connected_to_log(start: IVec3, max_distance: u32, at: impl Fn(IVec3) -> Holds) -> bool {
    log_connected_to(start, max_distance, at).is_some()
}

/// The place of a log that the leaves at `start` are connected to, as
/// [`connected_to_log`] says; `None` when there is none.
pub fn log_connected_to(
    start: IVec3,
    max_distance: u32,
    at: impl Fn(IVec3) -> Holds,
) -> Option<IVec3> {
    if max_distance == 0 {
        return None;
    }
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([(start, 0u32)]);
    while let Some((pos, steps)) = queue.pop_front() {
        for face in FACES {
            let next = pos + face;
            match at(next) {
                Holds::Log => return Some(next),
                Holds::Leaves if steps + 1 < max_distance && seen.insert(next) => {
                    queue.push_back((next, steps + 1));
                }
                _ => {}
            }
        }
    }
    None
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
            // The connection is searched only when the draw would decay
            // unconnected leaves: the outcome is the same, and most draws
            // spare the search.
            let draw = next();
            decays(false, draw) && decays(connected_to_log(place, CONNECTION_DISTANCE, &at), draw)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::breaking::drop_stacks;
    use crate::blocks::state::BlockStates;
    use crate::items::tools::{Material, Tool, ToolClass};
    use std::collections::HashMap;

    const MATERIALS: [Material; 6] = [
        Material::Wood,
        Material::Stone,
        Material::Copper,
        Material::Iron,
        Material::Gold,
        Material::Diamond,
    ];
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
            ("wanderlands:block:log", "oak"),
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
    fn scissors_of_any_material_get_the_drop() {
        for material in MATERIALS {
            let scissors = Some(Tool {
                class: ToolClass::Scissors,
                material,
            });
            let given = |roll| drop_stacks(ID, &BlockStates::new(), scissors, roll);
            assert!((0..500).any(|roll| !given(roll).is_empty()), "{material:?}");
        }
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
}

//! Felling a tree (issue #799; `specification/BLOCKS.md`, Trees, Felling a
//! tree): a grown log broken with an axe takes every grown log joined to it
//! that is not lower with it, unless the player ducks. How long that takes
//! is in `game-mechanics/BREAKING-TIMES.md` (Felling a tree).

use std::collections::HashSet;
use std::time::Duration;

use bevy::math::IVec3;

use crate::blocks::access::BlockAccess;
use crate::blocks::kinds::wood::is_grown_log;
use crate::faces::FACES;
use crate::items::tools::{Tool, ToolClass};

/// The further logs that come down when the player breaks the block at `pos`
/// with `tool`: every grown log joined to it face to face through grown
/// logs, none of them lower than `pos`. None when the block is no grown log,
/// the tool is no axe or the player is `ducking`. The order is the same on
/// every platform.
pub(crate) fn further_logs<W: BlockAccess>(
    world: &W,
    pos: IVec3,
    tool: Option<Tool>,
    ducking: bool,
) -> Vec<IVec3> {
    let grown = |at: IVec3| {
        world
            .block_id(at)
            .is_some_and(|id| is_grown_log(id, &world.block_states(at)))
    };
    let axe = tool.is_some_and(|tool| tool.class == ToolClass::Axe);
    if ducking || !axe || !grown(pos) {
        return Vec::new();
    }
    let mut logs = vec![pos];
    let mut seen = HashSet::from([pos]);
    let mut next = 0;
    while let Some(&log) = logs.get(next) {
        next += 1;
        for face in FACES {
            let beside = log.saturating_add(face);
            if beside.y >= pos.y && seen.insert(beside) && grown(beside) {
                logs.push(beside);
            }
        }
    }
    logs.split_off(1)
}

/// How long a break takes that brings `further` more logs down with a block
/// that takes `one` by itself: half of that time more for each.
pub(super) fn felling_time(one: Duration, further: usize) -> Duration {
    let halves = u32::try_from(further).unwrap_or(u32::MAX).saturating_add(2);
    one.saturating_mul(halves) / 2
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::blocks::kinds::sapling::SAPLING_ID;
    use crate::blocks::state::tree_states;
    use crate::blocks::tree_type::TreeType;
    use crate::items::tools::Material;
    use crate::player::bonemeal::use_bonemeal;
    use crate::player::ground::{BlockEditor, Ground};
    use crate::world::streaming::MadeWorld;
    use crate::worldgen::WorldSeed;
    use crate::worldgen::features::trees::{Part, sapling_tree};

    #[test]
    fn a_tree_grown_from_a_sapling_of_any_type_comes_down_whole() {
        // specification/BLOCKS.md, Trees, Felling a tree.
        let axe = Tool {
            class: ToolClass::Axe,
            material: Material::Wood,
        };
        for tree in TreeType::ALL {
            let mut world = MadeWorld::new_world(WorldSeed::chosen(799));
            // High in the air, where no other tree is near.
            let start = world.start_feet().floor().as_ivec3();
            let foot = IVec3::new(start.x, 200, start.z);
            let states = tree_states(tree.state_value());
            assert!(world.put_block_with_states(foot, SAPLING_ID, &states));
            assert!(use_bonemeal(&mut world, foot, 5), "{tree:?} grows");
            let mut felled: BTreeSet<[i32; 3]> = further_logs(&world, foot, Some(axe), false)
                .into_iter()
                .map(|pos| pos.to_array())
                .collect();
            felled.insert(foot.to_array());
            let logs: BTreeSet<[i32; 3]> = sapling_tree(tree, 5)
                .into_iter()
                .filter(|(_, part)| *part == Part::Log)
                .map(|(offset, _)| (foot + offset).to_array())
                .collect();
            assert_eq!(felled, logs, "{tree:?}");
        }
    }
}

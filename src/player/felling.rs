//! Felling a tree (issue #799; `specification/BLOCKS.md`, Trees, Felling a
//! tree): a grown log broken with an axe takes every grown log joined to it
//! that is not lower with it, unless the player ducks. How long that takes
//! is in `game-mechanics/BREAKING-TIMES.md` (Felling a tree).

use std::collections::HashSet;
use std::time::Duration;

use bevy::math::IVec3;

use crate::blocks::access::BlockAccess;
use crate::blocks::state::YES;
use crate::faces::FACES;
use crate::items::tools::Tool;
use crate::scripting::breaking_defs::Felled;
use crate::scripting::content::active;

/// How the block `id` comes down with those joined to it, if it does, as its script says
/// (`data/scripts/core/blocks.lua`).
fn felled(id: &str) -> Option<Felled> {
    active().block_data(id)?.felled
}

/// The further logs that come down when the player breaks the block at `pos`
/// with `tool`: every grown log joined to it face to face through grown
/// logs, none of them lower than `pos`. None when the block is no grown log,
/// the tool is no axe or the player is `ducking`. Which blocks do so, what it
/// takes and whether the lower ones come too is in the scripts ([`Felled`]). The
/// order is the same on every platform.
pub(crate) fn further_logs<W: BlockAccess>(
    world: &W,
    pos: IVec3,
    tool: Option<Tool>,
    ducking: bool,
) -> Vec<IVec3> {
    let broken = world.block_id(pos);
    let Some((id, felled)) = broken.and_then(|id| Some((id, felled(id)?))) else {
        return Vec::new();
    };
    let grown = |at: IVec3| {
        world.block_id(at) == Some(id) && world.block_states(at).get(felled.state) == Some(YES)
    };
    let fells = tool.is_some_and(|tool| tool.class == felled.tool);
    if (ducking && !felled.ducking) || !fells || !grown(pos) {
        return Vec::new();
    }
    let mut logs = vec![pos];
    let mut seen = HashSet::from([pos]);
    let mut next = 0;
    while let Some(&log) = logs.get(next) {
        next += 1;
        for face in FACES {
            let beside = log.saturating_add(face);
            if (felled.lower || beside.y >= pos.y) && seen.insert(beside) && grown(beside) {
                logs.push(beside);
            }
        }
    }
    logs.split_off(1)
}

/// How long a break takes that brings `further` more logs down with the block
/// `id`, which takes `one` by itself.
pub(super) fn felling_time(id: &str, one: Duration, further: usize) -> Duration {
    let each = felled(id).map_or(0, |felled| felled.each);
    let more = u32::try_from(further)
        .unwrap_or(u32::MAX)
        .saturating_mul(each);
    one.saturating_mul(more.saturating_add(1000)) / 1000
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::blocks::kinds::sapling::SAPLING_ID;
    use crate::blocks::state::tree_states;
    use crate::blocks::tree_type::TreeType;
    use crate::items::tools::Material;
    use crate::items::tools::ToolClass;
    use crate::player::bonemeal::use_bonemeal;
    use crate::player::ground::BlockEditor;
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

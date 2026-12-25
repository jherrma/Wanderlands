//! Bonemeal (issue #167; `specification/ITEMS.md`, Bonemeal): used on a crop
//! that is not yet grown it moves the crop some growth stages on, and used on
//! a sapling it turns the sapling at once into a grown tree of its own tree
//! type. On a grown crop and on every other block it does nothing and is not
//! used up.
//!
//! The crop's soil does not matter: bonemeal works on dry tilled dirt too.

use bevy::math::IVec3;

use crate::blocks::kinds::crops::{self, Crop, GROWN_STAGE};
use crate::blocks::kinds::sapling::{SAPLING_ID, TreeSite, grow_tree};
use crate::blocks::place::{gives_way_to_trees, is_space_over};
use crate::blocks::tree_type::{TreeType, tree_of};
use crate::player::ground::BlockEditor;
use crate::worldgen::features::trees::{Part, grown_states, sapling_tree};

/// The fewest and the most growth stages one bonemeal moves a crop on
/// (`game-mechanics/CROPS.md`, Crops).
const LEAST_STAGES: u8 = 2;
const MOST_STAGES: u8 = 5;

/// Uses one bonemeal on the block at `pos`, with the random bits `roll`.
/// Returns whether it worked, so that it is used up.
pub(super) fn use_bonemeal<G: BlockEditor>(world: &mut G, pos: IVec3, roll: u64) -> bool {
    let Some(id) = world.block_id(pos) else {
        return false;
    };
    if Crop::from_id(id).is_some() {
        let stage = crops::stage(&world.block_states(pos));
        return stage < GROWN_STAGE
            && world.set_block_states(pos, &crops::stage_states(stage_after(stage, roll)));
    }
    if id != SAPLING_ID {
        return false;
    }
    let Some(tree) = tree_of(&world.block_states(pos)) else {
        return false;
    };
    let shape: Vec<(IVec3, Place)> = sapling_tree(tree, roll)
        .into_iter()
        .map(|(offset, part)| (offset, Place::Part(part)))
        .collect();
    let mut site = Site {
        world,
        sapling: pos,
        tree,
    };
    grow_tree(&mut site, pos, &shape, |place| place == Place::Free) > 0
}

/// The growth stage a crop at `stage` has after one bonemeal: a random 2 to 5
/// stages on, never past grown.
fn stage_after(stage: u8, roll: u64) -> u8 {
    let more = roll % u64::from(MOST_STAGES - LEAST_STAGES + 1);
    // Below four, so it fits.
    stage
        .saturating_add(LEAST_STAGES + more as u8)
        .min(GROWN_STAGE)
}

/// What a place holds, as far as a growing tree asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Air or a replaceable block: the tree may fill it.
    Free,
    /// Any other block, which stays, or the space over a bed, which is kept
    /// free (`specification/BLOCKS.md`, A tree with no room).
    Taken,
    /// A block of the tree.
    Part(Part),
}

/// The world around the sapling at `sapling`, which grows into a tree of type
/// `tree`.
struct Site<'a, G> {
    world: &'a mut G,
    sapling: IVec3,
    tree: TreeType,
}

impl<G: BlockEditor> TreeSite for Site<'_, G> {
    type Block = Place;

    fn block_at(&self, pos: IVec3) -> Option<Place> {
        self.world.holds(pos).then(|| {
            if self.world.block_id(pos).is_none_or(gives_way_to_trees)
                && !is_space_over(&*self.world, pos)
            {
                Place::Free
            } else {
                Place::Taken
            }
        })
    }

    fn put(&mut self, pos: IVec3, block: Place) -> bool {
        let Place::Part(part) = block else {
            return false;
        };
        let Ok(states) = grown_states(part.id(), self.tree) else {
            return false;
        };
        // The tree takes over the sapling's own place.
        if pos == self.sapling && !self.world.remove_block(pos) {
            return false;
        }
        self.world.put_block_with_states(pos, part.id(), &states)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::blocks::access::BlockAccess;
    use crate::blocks::breaking::WATER_ID;
    use crate::blocks::breaking::drop_roll;
    use crate::blocks::kinds::bed::BED;
    use crate::blocks::kinds::leaves;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::blocks::kinds::wood::WoodKind;
    use crate::blocks::state::{BlockStates, ORIENTATION, TREE_TYPE, tree_states};
    use crate::world::streaming::MadeWorld;
    use crate::worldgen::WorldSeed;

    /// A made world with a sapling of `tree` in the air high above the
    /// ground, where nothing else is near, and the sapling's place.
    fn sapling_in_the_air(tree: TreeType) -> (MadeWorld, IVec3) {
        let mut world = MadeWorld::new_world(WorldSeed::chosen(167));
        let start = world.start_feet().floor().as_ivec3();
        let at = IVec3::new(start.x, 200, start.z);
        assert!(world.put_block_with_states(at, SAPLING_ID, &tree_states(tree.state_value())));
        (world, at)
    }

    #[test]
    fn bonemeal_turns_a_sapling_into_a_grown_tree_of_its_own_type() {
        // specification/ITEMS.md, Bonemeal; issue #167.
        for tree in TreeType::ALL {
            let (mut world, at) = sapling_in_the_air(tree);
            assert!(use_bonemeal(&mut world, at, 5), "it works on {tree:?}");
            assert_eq!(world.block_id(at), Some(WoodKind::Log.id()), "{tree:?}");
            let trunk = world.block_states(at);
            assert_eq!(trunk.get(TREE_TYPE), Some(tree.state_value()));
            assert_eq!(trunk.get(ORIENTATION), Some("y"), "the log is upright");
            let shape = sapling_tree(tree, 5);
            assert!(shape.iter().any(|(_, part)| *part == Part::Leaves));
            for (offset, part) in shape {
                let pos = at + offset;
                assert_eq!(world.block_id(pos), Some(part.id()), "{tree:?} at {offset}");
                assert_eq!(
                    world.block_states(pos).get(TREE_TYPE),
                    Some(tree.state_value()),
                    "{tree:?} at {offset}"
                );
            }
        }
    }

    #[test]
    fn a_tree_with_no_room_fills_only_free_places_and_the_bonemeal_works() {
        // specification/BLOCKS.md, A tree with no room.
        let (mut world, at) = sapling_in_the_air(TreeType::Oak);
        let crown: Vec<IVec3> = sapling_tree(TreeType::Oak, 0)
            .into_iter()
            .filter(|(_, part)| *part == Part::Leaves)
            .map(|(offset, _)| at + offset)
            .collect();
        let kept = [STONE_ID, "wanderlands:block:poppy", SAPLING_ID];
        let replaced = [
            "wanderlands:block:grass",
            "wanderlands:block:high_grass",
            WATER_ID,
        ];
        let blocks: Vec<&str> = kept.into_iter().chain(replaced).collect();
        for (&pos, id) in crown.iter().zip(&blocks) {
            assert!(world.put_block_with_states(pos, id, &BlockStates::new()));
        }
        assert!(use_bonemeal(&mut world, at, 0), "it is used up");
        for (&pos, id) in crown.iter().zip(kept) {
            assert_eq!(world.block_id(pos), Some(id), "{id} stays");
        }
        for (&pos, id) in crown[kept.len()..].iter().zip(replaced) {
            assert_eq!(world.block_id(pos), Some(leaves::ID), "{id} is replaced");
        }
    }

    #[test]
    fn a_tree_leaves_the_space_over_a_bed_empty() {
        // specification/BLOCKS.md, A tree with no room;
        // game-mechanics/BLOCKS.md, Blocks: shapes: 2 blocks high.
        let (mut world, at) = sapling_in_the_air(TreeType::Oak);
        let shape = sapling_tree(TreeType::Oak, 0);
        let is_leaf = |pos: IVec3| shape.contains(&(pos - at, Part::Leaves));
        let over = |bed: IVec3| [1, 2, 3].map(|up| bed + IVec3::Y * up);
        // Below a place where the crown would reach through the whole space
        // over the bed.
        let bed = shape
            .iter()
            .map(|(offset, _)| at + *offset - IVec3::Y)
            .find(|&bed| !is_leaf(bed) && over(bed)[..2].iter().all(|&pos| is_leaf(pos)));
        assert!(bed.is_some(), "the crown is two blocks high somewhere");
        let bed = bed.unwrap_or_default();
        assert!(world.put_block(bed, BED.id));
        assert!(use_bonemeal(&mut world, at, 0));
        let [low, high, above] = over(bed);
        assert_eq!(world.block_id(low), None);
        assert_eq!(world.block_id(high), None);
        for (offset, part) in &shape {
            let pos = at + *offset;
            if ![low, high].contains(&pos) {
                assert_eq!(world.block_id(pos), Some(part.id()), "{offset} is filled");
            }
        }
        assert_eq!(world.block_id(above).is_some(), is_leaf(above));
    }

    #[test]
    fn a_crop_moves_two_to_five_stages_on_and_never_past_grown() {
        // game-mechanics/CROPS.md, Crops.
        let after =
            |stage: u8| -> BTreeSet<u8> { (0..64).map(|roll| stage_after(stage, roll)).collect() };
        assert_eq!(after(0), BTreeSet::from([2, 3, 4, 5]));
        assert_eq!(after(3), BTreeSet::from([5, 6, 7]));
        assert_eq!(after(6), BTreeSet::from([7]));
    }

    #[test]
    fn bonemeal_used_again_on_one_place_does_not_always_do_the_same() {
        // The jump is random (game-mechanics/CROPS.md, Crops), also while
        // the button is held and uses come every fourth tick.
        let place = IVec3::new(3, 66, 0);
        let jumps: BTreeSet<u8> = (0..64)
            .map(|use_| stage_after(0, drop_roll(place, use_ * 4)))
            .collect();
        assert_eq!(jumps, BTreeSet::from([2, 3, 4, 5]));
    }
}

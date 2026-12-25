//! A sapling that bonemeal is used on turns at once into a grown tree of its own tree type (issue
//! #167; `specification/ITEMS.md`, Bonemeal). That bonemeal does so, and what it does to a crop, is
//! the rule of `data/scripts/core/using.lua` ([`super::item_use`]).

use bevy::math::IVec3;

use crate::blocks::kinds::sapling::{SAPLING_ID, TreeSite, grow_tree};
use crate::blocks::place::{gives_way_to_trees, is_space_over};
use crate::blocks::tree_type::{TreeType, tree_of};
use crate::player::ground::BlockEditor;
use crate::worldgen::features::trees::{Part, grown_states, sapling_tree};

/// Grows the sapling at `pos` into a tree, with the random bits `roll`. Returns whether it grew:
/// a block that is no sapling of a known tree type does not.
pub(super) fn grow_sapling<G: BlockEditor>(world: &mut G, pos: IVec3, roll: u64) -> bool {
    if world.block_id(pos) != Some(SAPLING_ID) {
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
    use super::*;
    use crate::blocks::access::BlockAccess;
    use crate::blocks::breaking::WATER_ID;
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
            assert!(grow_sapling(&mut world, at, 5), "it works on {tree:?}");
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
        assert!(grow_sapling(&mut world, at, 0), "it is used up");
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
        assert!(grow_sapling(&mut world, at, 0));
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
}

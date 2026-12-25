//! What the block kinds ask of the place they stand in, answered by the
//! world: the block kinds decide what they do, the world gives them its blocks.

use bevy::math::IVec3;

use crate::blocks::family::{Family, family};
use crate::blocks::kinds::chest;
use crate::blocks::kinds::cloud::CLOUD;
use crate::blocks::kinds::door::{self, Door};
use crate::blocks::kinds::fence::{COLLISION_HEIGHT, FENCE_GATE_ID, FENCE_ID, GateState};
use crate::blocks::kinds::sapling::TreeSite;
use crate::blocks::kinds::stairs::Facing;
use crate::player::ground::Collision;

use super::block_world::BlockWorld;
use super::registry::BlockKind;

/// A tree grows in the blocks of the world.
impl TreeSite for BlockWorld {
    type Block = BlockKind;

    fn block_at(&self, pos: IVec3) -> Option<BlockKind> {
        self.get(pos).ok()
    }

    fn put(&mut self, pos: IVec3, block: BlockKind) -> bool {
        self.set(pos, block).is_ok()
    }
}

/// What a block of the kind `id` holds for the player's body to bump into
/// (`game-mechanics/BLOCKS.md`, Blocks: shapes): the fence and the fence gate
/// reach 1.5 blocks high, stairs are walked up, the chest is a little smaller
/// than its square, and every other block fills its square. A kind on its own has no states, so a gate is closed, as a placed
/// gate starts, a chest is a single one, and stairs face north; [`collision_in`] follows the states. Water, lava, fire and the small plants
/// (grass, high grass, flowers, saplings), the torch and the cloud are passable
/// (`game-mechanics/BLOCKS.md`, Blocks: properties).
pub fn collision_of(id: &str) -> Collision {
    match family(id) {
        // Whether snow stops the player is open in the game spec; it is
        // passable at every number of layers for now.
        Family::Water | Family::Lava | Family::Fire | Family::Torch | Family::Snow => {
            Collision::Passable
        }
        Family::Cloud if !CLOUD.solid => Collision::Passable,
        Family::Plant(plant) if !plant.is_solid() => Collision::Passable,
        Family::Fence(fence) if fence.id == FENCE_ID => Collision::of_height(COLLISION_HEIGHT),
        Family::Fence(_) => Collision::of_height(GateState::default().collision_height()),
        Family::WoodenStairs | Family::StoneStairs => Collision::Stairs {
            facing: Facing::North,
        },
        Family::Chest => {
            let (low, high) = chest::BOX;
            Collision::Part { low, high }
        }
        _ => Collision::FULL,
    }
}

/// Whether a block of the kind `id` stops the player in one of its states. A
/// door and a fence gate do, open or closed (`specification/BLOCKS.md`, Space
/// over a bed).
pub fn stops_player(id: &str) -> bool {
    collision_of(id) != Collision::Passable
}

/// What a block of the kind `id` in the states `states` holds for the body
/// to bump into: as [`collision_of`], a wooden door only its thin panel, open
/// or closed, an open fence gate nothing, a half of a large chest its part of the
/// one box over both, and stairs their base and the step on
/// the side away from where they face (`game-mechanics/BLOCKS.md`, Blocks:
/// properties; Blocks: shapes).
pub fn collision_in(id: &str, states: &crate::blocks::state::BlockStates) -> Collision {
    if id == door::ID {
        let (low, high) = Door::from_states(states).panel();
        return Collision::Part { low, high };
    }
    if id == FENCE_GATE_ID {
        return Collision::of_height(GateState::from_states(states).collision_height());
    }
    if id == chest::CHEST_ID {
        let (low, high) = chest::box_in(states);
        return Collision::Part { low, high };
    }
    match collision_of(id) {
        Collision::Stairs { .. } => Collision::Stairs {
            facing: Facing::from_states(states),
        },
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::breaking::{LAVA_ID, WATER_ID};
    use crate::blocks::kinds::leaves;
    use crate::blocks::kinds::plants::{Plant, placing_replaces};
    use crate::blocks::kinds::sapling::{SAPLING_ID, grow_tree, is_replaceable_id};
    use crate::blocks::kinds::stairs::Stairs;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::fire::FIRE_ID;
    use crate::world::block_world::HIGHEST_LEVEL;
    use crate::world::registry::{AIR, BlockRegistry};
    use bevy::math::Vec3;

    /// A world for growth tests and the kinds it uses.
    struct Grove {
        registry: BlockRegistry,
        world: BlockWorld,
        log: BlockKind,
        leaves: BlockKind,
        sapling: BlockKind,
        stone: BlockKind,
        grass: BlockKind,
    }

    #[expect(
        clippy::expect_used,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn grove() -> Grove {
        let mut registry = BlockRegistry::bootstrap();
        let mut add = |id: &str| registry.register(id).expect("a new, valid id");
        let log = add("wanderlands:block:log");
        let leaves = add(leaves::ID);
        let sapling = add(SAPLING_ID);
        let grass = add("wanderlands:block:grass");
        let stone = registry.kind(STONE_ID).expect("stone is bootstrapped");
        Grove {
            registry,
            world: BlockWorld::new(),
            log,
            leaves,
            sapling,
            stone,
            grass,
        }
    }

    impl Grove {
        fn replaceable(&self) -> impl Fn(BlockKind) -> bool + '_ {
            |kind| self.registry.id(kind).is_some_and(is_replaceable_id)
        }

        /// A test shape, the same for every tree type: a trunk of three logs
        /// and one leaves block on top and on each side of the trunk's top.
        fn shape(&self) -> Vec<(IVec3, BlockKind)> {
            let mut shape: Vec<_> = (0..3).map(|y| (IVec3::new(0, y, 0), self.log)).collect();
            for offset in [
                IVec3::new(0, 3, 0),
                IVec3::new(1, 2, 0),
                IVec3::new(-1, 2, 0),
                IVec3::new(0, 2, 1),
                IVec3::new(0, 2, -1),
            ] {
                shape.push((offset, self.leaves));
            }
            shape
        }

        fn grow(&mut self, at: IVec3) -> usize {
            let shape = self.shape();
            let registry = self.registry.clone();
            let replaceable = |kind| registry.id(kind).is_some_and(is_replaceable_id);
            grow_tree(&mut self.world, at, &shape, replaceable)
        }

        fn at(&self, pos: IVec3) -> BlockKind {
            self.world.get(pos).unwrap_or(AIR)
        }
    }

    #[test]
    fn a_sapling_with_room_grows_into_the_whole_tree() {
        let mut grove = grove();
        let at = IVec3::new(3, 65, -2);
        let _ = grove.world.set(at, grove.sapling);
        let shape = grove.shape();
        assert_eq!(grove.grow(at), shape.len(), "every place was free");
        for (offset, kind) in shape {
            assert_eq!(grove.at(at + offset), kind, "at offset {offset}");
        }
        assert_eq!(grove.at(at), grove.log, "the sapling became the trunk");
    }

    #[test]
    fn a_tree_fills_only_replaceable_places_and_removes_no_other_block() {
        // specification/BLOCKS.md, A tree with no room.
        let mut grove = grove();
        let at = IVec3::new(0, 65, 0);
        let _ = grove.world.set(at, grove.sapling);
        let blocked = IVec3::new(0, 2, 0);
        let other_sapling = IVec3::new(1, 2, 0);
        let grass = IVec3::new(-1, 2, 0);
        let _ = grove.world.set(at + blocked, grove.stone);
        let _ = grove.world.set(at + other_sapling, grove.sapling);
        let _ = grove.world.set(at + grass, grove.grass);
        let before = grove.world.clone();

        let filled = grove.grow(at);

        assert_eq!(filled, grove.shape().len() - 2, "two places were taken");
        assert_eq!(grove.at(at + blocked), grove.stone, "stone stays");
        assert_eq!(
            grove.at(at + other_sapling),
            grove.sapling,
            "another sapling stays"
        );
        assert_eq!(grove.at(at + grass), grove.leaves, "grass is replaceable");
        for (offset, _) in grove.shape() {
            let pos = at + offset;
            let was = before.get(pos).unwrap_or(AIR);
            let replaceable = grove.replaceable();
            if offset != IVec3::ZERO && !replaceable(was) {
                assert_eq!(grove.at(pos), was, "{pos} was not replaceable");
            }
        }
    }

    #[test]
    fn a_tree_at_the_top_of_the_world_grows_without_a_crash() {
        let mut grove = grove();
        let at = IVec3::new(0, HIGHEST_LEVEL - 1, 0);
        let _ = grove.world.set(at, grove.sapling);
        let filled = grove.grow(at);
        assert!(
            filled < grove.shape().len(),
            "places above the top are left out"
        );
        assert_eq!(grove.at(at), grove.log);
    }

    #[test]
    fn a_sapling_grows_the_same_tree_wherever_it_is_planted() {
        // specification/BIOMES.md: a planted tree does not need its home
        // biome. Growth asks for no biome, so the same tree grows at places
        // far apart.
        let mut grove = grove();
        let shape = grove.shape();
        for at in [IVec3::new(0, 65, 0), IVec3::new(-5000, 80, 9000)] {
            let _ = grove.world.set(at, grove.sapling);
            assert_eq!(grove.grow(at), shape.len(), "at {at}");
            for &(offset, kind) in &shape {
                assert_eq!(grove.at(at + offset), kind, "at {at} offset {offset}");
            }
        }
    }

    #[test]
    fn placing_a_block_where_a_plant_stands_removes_the_plant() {
        let mut registry = BlockRegistry::bootstrap();
        let mut world = BlockWorld::new();
        let Some(stone) = registry.kind(STONE_ID) else {
            unreachable!("the bootstrap registry holds stone");
        };
        // Grass and high grass are replaceable; flowers are not
        // (game-mechanics/BLOCKS.md, Blocks: plants).
        let replaceable = Plant::ALL
            .into_iter()
            .filter(|plant| plant.is_replaceable());
        for (i, plant) in replaceable.enumerate() {
            let pos = IVec3::new(i32::try_from(i).unwrap_or_default(), 64, 0);
            let Ok(kind) = registry.register(plant.id()) else {
                unreachable!("{} is a new, valid id", plant.id());
            };
            assert_eq!(world.set(pos, kind), Ok(()));
            let here = world.get(pos).ok().and_then(|k| registry.id(k));
            assert!(
                here.is_some_and(placing_replaces),
                "a block can be placed where {plant:?} stands"
            );
            assert_eq!(world.set(pos, stone), Ok(()));
            assert_eq!(
                world.get(pos),
                Ok(stone),
                "the block took the plant's place"
            );
        }
    }

    #[test]
    fn the_fence_and_a_closed_fence_gate_reach_one_and_a_half_blocks_high() {
        // game-mechanics/BLOCKS.md, Blocks: shapes: 1.5 blocks.
        for id in [FENCE_ID, FENCE_GATE_ID] {
            assert_eq!(collision_of(id), Collision::Box { height: 1.5 }, "{id}");
        }
    }

    #[test]
    fn wooden_and_stone_stairs_are_walked_up() {
        for id in [Stairs::WOODEN_ID, Stairs::STONE_ID] {
            assert!(matches!(collision_of(id), Collision::Stairs { .. }), "{id}");
        }
    }

    #[test]
    fn lava_and_fire_stop_nobody() {
        // game-mechanics/BLOCKS.md, Blocks: properties: both passable.
        for id in [LAVA_ID, FIRE_ID] {
            assert_eq!(collision_of(id), Collision::Passable, "{id}");
        }
    }

    #[test]
    fn water_stops_nobody() {
        // specification/BLOCKS.md and issue #197: water is passable.
        assert_eq!(collision_of(WATER_ID), Collision::Passable);
    }

    #[test]
    fn grass_high_grass_flowers_and_saplings_stop_nobody() {
        // specification/BLOCKS.md, Solid or passable: grass and high grass can
        // be walked through; Plants: flowers are passable plants;
        // game-mechanics/BLOCKS.md, Blocks: properties: the sapling too.
        assert!(Plant::ALL.contains(&Plant::Sapling));
        for plant in Plant::ALL {
            assert_eq!(collision_of(plant.id()), Collision::Passable, "{plant:?}");
        }
    }

    #[test]
    fn clouds_stop_nobody() {
        // specification/WORLD.md, Sky and clouds: players and creatures pass
        // through clouds; game-mechanics/BLOCKS.md, Blocks: properties.
        assert_eq!(collision_of(CLOUD.id), Collision::Passable);
    }

    #[test]
    fn a_chest_stops_the_player_at_its_box_a_little_smaller_than_its_square() {
        // game-mechanics/BLOCKS.md, Blocks: properties, Chest: a box 14 of 16
        // wide and deep, in the middle of its square, and 14 of 16 high.
        assert_eq!(
            collision_of("wanderlands:block:chest"),
            Collision::Part {
                low: Vec3::new(0.0625, 0.0, 0.0625),
                high: Vec3::new(0.9375, 0.875, 0.9375),
            }
        );
    }

    #[test]
    fn the_halves_of_a_large_chest_stop_the_player_up_to_each_other() {
        // game-mechanics/BLOCKS.md, Blocks: properties, Chest: a large chest is
        // one box over both places. Facing north, its left half as seen from
        // the front is the eastern one.
        use crate::blocks::state::{BlockStates, FACING, JOINED};
        for (joined, low, high) in [
            ("none", 0.0625, 0.9375),
            ("left", 0.0, 0.9375),
            ("right", 0.0625, 1.0),
        ] {
            let states = BlockStates::new()
                .with(FACING, "north")
                .and_then(|states| states.with(JOINED, joined));
            assert_eq!(
                collision_in(chest::CHEST_ID, &states.unwrap_or_default()),
                Collision::Part {
                    low: Vec3::new(low, 0.0, 0.0625),
                    high: Vec3::new(high, 0.875, 0.9375),
                },
                "{joined}"
            );
        }
    }

    #[test]
    fn other_blocks_fill_their_square() {
        assert_eq!(collision_of(STONE_ID), Collision::FULL);
    }

    #[test]
    fn an_open_fence_gate_stops_nobody_and_a_closed_one_does() {
        // specification/BLOCKS.md, Fence gate.
        use crate::blocks::state::{BlockStates, NO, OPEN, YES};
        for (value, stops) in [(YES, false), (NO, true)] {
            let states = BlockStates::new().with(OPEN, value).unwrap_or_default();
            let collision = collision_in(FENCE_GATE_ID, &states);
            assert_eq!(collision != Collision::Passable, stops, "open: {value}");
        }
    }
}

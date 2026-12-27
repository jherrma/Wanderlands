//! The world the player plays in is the made world: the chunks that world
//! generation made from the world's seed around the player, with every block
//! the player broke and placed in them and every block a save put back. The
//! player stands and walks in it, breaks and places its blocks, its sand
//! falls and its water flows, it is drawn chunk by chunk, and it is what a
//! save stores.

use bevy::prelude::*;

use crate::blocks::access::BlockAccess;
use crate::blocks::breaking::{self, LAVA_ID, WATER_ID};
use crate::blocks::crop_growth::CropWorld;
use crate::blocks::family::is_see_through;
use crate::blocks::kinds::air::AIR_ID;
use crate::blocks::kinds::bed;
use crate::blocks::kinds::crops::TILLED_DIRT_ID;
use crate::blocks::kinds::door;
use crate::blocks::kinds::fence::FENCE_GATE_ID;
use crate::blocks::kinds::plants::Plant;
use crate::blocks::kinds::snow;
use crate::blocks::leaf_decay::LeafWorld;
use crate::blocks::place::is_replaceable;
use crate::blocks::shape::{Shape, shape_at};
use crate::blocks::soil_water::{SoilWorld, Soils};
use crate::blocks::state::{BlockStates, NO_STATES};
use crate::creatures::ground::CreatureWorld;
use crate::falling::FallingWorld;
use crate::fire::{self, FIRE_ID, FireWorld};
use crate::fluids::water::{STILL, eye_in_water};
use crate::fluids::{FluidWorld, is_fluid};
use crate::inventory::drops::{ItemWorld, LyingItem};
use crate::items::stack::ItemStack;
use crate::light::BlockLight;
use crate::light::place::{self, PlaceLight};
use crate::light::world::{Cell, LitWorld};
use crate::player::ground::{BlockEditor, Collision, Ground};
use crate::player::movement::{Body, overlaps_block};
use crate::player::pointing::Sight;
use crate::worldgen::{Tuning, WorldSeed};

use super::block_kinds::collision_in;
use super::block_world::{BlockWorld, HIGHEST_LEVEL, LOWEST_LEVEL};
use super::streaming::MadeWorld;

impl MadeWorld {
    /// Takes the block at a place of a made chunk away, leaving air.
    /// Returns whether there was a block.
    fn take_away(&mut self, pos: IVec3) -> bool {
        self.block_id(pos).is_some() && self.set_block(pos, AIR_ID).is_ok()
    }

    /// Puts the block `id` at a place of a made chunk that holds air, water
    /// or a replaceable block; the block takes the place of the water
    /// (`specification/FLUIDS.md`, The player and water) or of the
    /// replaceable block ([`is_replaceable`]). Returns whether it was
    /// put there.
    fn put_into_space(&mut self, pos: IVec3, id: &str) -> bool {
        self.put_into_space_with_states(pos, id, &BlockStates::new())
    }

    /// [`MadeWorld::put_into_space`] with the states `states`.
    fn put_into_space_with_states(&mut self, pos: IVec3, id: &str, states: &BlockStates) -> bool {
        let free = self.block_id(pos).is_none_or(is_replaceable);
        if !self.holds(pos) || !free {
            return false;
        }
        self.set_block_with_states(pos, id, states).is_ok()
    }

    /// The feet of something standing on the highest block of the column of
    /// `feet`, or `feet` itself where that column is not made. A plant is
    /// passed through, so something stands on the ground under it.
    pub fn on_top(&self, feet: Vec3) -> Vec3 {
        let (x, z) = (feet.x.floor() as i32, feet.z.floor() as i32);
        (0..=HIGHEST_LEVEL)
            .rev()
            .find(|&y| {
                self.block_id(IVec3::new(x, y, z))
                    .is_some_and(|id| Plant::from_id(id).is_none())
            })
            .map_or(feet, |y| Vec3::new(feet.x, (y + 1) as f32, feet.z))
    }
}

/// The player stands in the made world.
impl Ground for MadeWorld {
    fn is_solid(&self, pos: IVec3) -> bool {
        self.block_id(pos).is_some()
    }

    fn collision(&self, pos: IVec3) -> Collision {
        self.block_id(pos).map_or(Collision::Passable, |id| {
            collision_in(id, self.block_states(pos))
        })
    }

    fn sight(&self, pos: IVec3) -> Sight {
        match self.block_id(pos) {
            Some(WATER_ID) => Sight::Water,
            Some(_) => Sight::Block,
            None => Sight::Empty,
        }
    }

    fn water_level(&self, pos: IVec3) -> Option<u8> {
        (self.block_id(pos) == Some(WATER_ID))
            .then(|| MadeWorld::fluid_level(self, pos).unwrap_or(STILL))
    }

    fn lava_level(&self, pos: IVec3) -> Option<u8> {
        (self.block_id(pos) == Some(LAVA_ID))
            .then(|| MadeWorld::fluid_level(self, pos).unwrap_or(STILL))
    }

    fn is_fire(&self, pos: IVec3) -> bool {
        self.block_id(pos) == Some(FIRE_ID)
    }

    fn is_still_fluid(&self, pos: IVec3) -> bool {
        self.block_id(pos).is_some_and(is_fluid)
            && MadeWorld::fluid_level(self, pos).is_none_or(|level| level == STILL)
    }

    fn eye_in_water(&self, eye: Vec3) -> bool {
        eye_in_water(|at| self.water(at), eye)
    }

    fn bed_squares(&self, pos: IVec3) -> Vec<IVec3> {
        bed::bed_at(self, pos)
            .map(|_| {
                std::iter::once(pos)
                    .chain(bed::other_half(self, pos))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn drops_by_hand(&self, pos: IVec3) -> bool {
        self.block_id(pos)
            .is_some_and(|id| breaking::drops_by_hand(id, self.block_states(pos)))
    }

    fn lets_through(&self, pos: IVec3) -> bool {
        self.block_id(pos)
            .is_some_and(|id| [door::ID, FENCE_GATE_ID].contains(&id))
    }

    fn start_feet(&self) -> Vec3 {
        MadeWorld::start_feet(self)
    }

    fn shape(&self, pos: IVec3) -> Shape {
        shape_at(self, pos)
    }
}

/// Creatures live in the made world.
impl CreatureWorld for MadeWorld {
    fn is_loaded(&self, pos: IVec3) -> bool {
        self.is_made(BlockWorld::chunk_of(pos))
    }

    fn settled_chunks(&self) -> Vec<IVec2> {
        self.drawable_chunks()
    }

    fn lowest(&self) -> i32 {
        LOWEST_LEVEL
    }

    fn highest_in(&self, column: IVec2) -> i32 {
        self.chunk_top(BlockWorld::chunk_of(IVec3::new(column.x, 0, column.y)))
    }

    fn light_at(&self, pos: IVec3) -> PlaceLight {
        PlaceLight::of(self, pos).unwrap_or(PlaceLight::DARK)
    }

    fn land(&self) -> (WorldSeed, Tuning) {
        (MadeWorld::seed(self), MadeWorld::tuning(self))
    }
}

/// Every area that works in the made world reads, takes away and puts its
/// blocks the same way.
impl BlockAccess for MadeWorld {
    fn block_id(&self, pos: IVec3) -> Option<&str> {
        MadeWorld::block_id(self, pos)
    }

    fn block_states(&self, pos: IVec3) -> BlockStates {
        MadeWorld::block_states(self, pos).clone()
    }

    fn holds(&self, pos: IVec3) -> bool {
        MadeWorld::holds(self, pos)
    }

    fn remove_block(&mut self, pos: IVec3) -> bool {
        self.take_away(pos)
    }

    fn put_block(&mut self, pos: IVec3, id: &str) -> bool {
        self.put_into_space(pos, id)
    }

    fn drop_item(&mut self, pos: IVec3, stack: ItemStack) {
        MadeWorld::drop_stack(self, pos, stack);
    }
}

/// The player breaks and places the blocks of the made world.
impl BlockEditor for MadeWorld {
    fn put_block_with_states(&mut self, pos: IVec3, id: &str, states: &BlockStates) -> bool {
        self.put_into_space_with_states(pos, id, states)
    }

    fn set_block_states(&mut self, pos: IVec3, states: &BlockStates) -> bool {
        let Some(id) = MadeWorld::block_id(self, pos).map(str::to_owned) else {
            return false;
        };
        self.set_block_with_states(pos, &id, states).is_ok()
    }

    fn light(&self, pos: IVec3) -> PlaceLight {
        PlaceLight::of(self, pos).unwrap_or(PlaceLight::DARK)
    }
}

/// Items lie, fall and are picked up in the made world.
impl ItemWorld for MadeWorld {
    fn lying_items(&self) -> &[LyingItem] {
        self.items()
    }

    fn lying_items_mut(&mut self) -> &mut Vec<LyingItem> {
        self.items_mut()
    }

    fn put_item(&mut self, position: Vec3, stack: ItemStack, can_pick_up: bool) {
        MadeWorld::put_item(self, position, stack, can_pick_up);
    }

    fn holds(&self, pos: IVec3) -> bool {
        MadeWorld::holds(self, pos)
    }

    fn burns(&self, pos: IVec3) -> bool {
        matches!(MadeWorld::block_id(self, pos), Some(LAVA_ID | FIRE_ID))
    }
}

/// Sand and gravel fall in the made world.
impl FallingWorld for MadeWorld {
    fn has_changed(&self) -> bool {
        self.has_touched()
    }

    fn take_changed(&mut self) -> Vec<IVec3> {
        self.take_touched()
    }

    fn overlaps(&self, place: IVec3, body: &Body) -> bool {
        // Land that is not made yet, beside a player who has just come back
        // to a saved world, may hold a block here. It counts as held until it
        // is made, in the first frame of play: the save says that the player
        // was inside a block.
        !self.is_made(BlockWorld::chunk_of(place))
            || overlaps_block(body, place, Ground::collision(self, place))
    }
}

/// Water and lava flow in the made world.
impl FluidWorld for MadeWorld {
    fn fluid_level(&self, pos: IVec3) -> Option<u8> {
        MadeWorld::fluid_level(self, pos)
    }

    fn replace(&mut self, pos: IVec3, id: Option<&str>, level: Option<u8>) -> bool {
        if !self.holds(pos) {
            return false;
        }
        let id = id.unwrap_or(AIR_ID);
        if self.set_block(pos, id).is_err() {
            return false;
        }
        // The level goes with the block: set it after the block, which
        // cleared it.
        level.is_none_or(|level| self.load_block(pos, id, &NO_STATES, Some(level)).is_ok())
    }

    fn is_loaded(&self, pos: IVec3) -> bool {
        self.is_made(BlockWorld::chunk_of(pos))
    }

    fn take_fluid_changes(&mut self) -> Vec<IVec3> {
        self.take_fluid_touched()
    }
}

/// Crops grow in the made world.
impl CropWorld for MadeWorld {
    fn seed(&self) -> WorldSeed {
        MadeWorld::seed(self)
    }

    fn crop_places(&self) -> Vec<IVec3> {
        MadeWorld::crop_places(self)
    }

    fn set_crop(&mut self, pos: IVec3, id: &str, states: &BlockStates) -> bool {
        self.set_block_with_states(pos, id, states).is_ok()
    }

    fn light_stamp(&self, chunk: IVec2) -> u64 {
        MadeWorld::chunk_block_stamp(self, chunk)
    }

    fn lights_at(&self, places: &[IVec3]) -> Vec<PlaceLight> {
        PlaceLight::of_all(self, places).unwrap_or_else(|| vec![PlaceLight::DARK; places.len()])
    }

    fn light_of_torch(&self, place: IVec3) -> Option<BlockLight> {
        place::light_of_torch(self, place, place::REACH).map(|torch| torch.light)
    }
}

/// Fire burns in the made world.
impl FireWorld for MadeWorld {
    fn seed(&self) -> WorldSeed {
        MadeWorld::seed(self)
    }

    fn fire_places(&self) -> Vec<IVec3> {
        MadeWorld::fire_places(self)
    }

    fn lava_places(&self) -> Vec<IVec3> {
        self.lava_near_flammable()
    }

    fn chunks_to_player(&self, pos: IVec3) -> Option<u32> {
        let chunk = BlockWorld::chunk_of(pos);
        let players = self.focus().iter();
        players
            .map(|&player| player.chebyshev_distance(chunk))
            .min()
    }

    /// The block stays what it is, so neither falling nor the fluids wake.
    fn set_age(&mut self, pos: IVec3, age: u8) -> bool {
        self.load_block(pos, FIRE_ID, &fire::age_states(age), None)
            .is_ok()
    }
}

/// Tilled dirt turns wet and dry in the made world.
impl SoilWorld for MadeWorld {
    fn seed(&self) -> WorldSeed {
        MadeWorld::seed(self)
    }

    fn loaded_stamp(&self, pos: IVec3) -> Option<u64> {
        let chunk = BlockWorld::chunk_of(pos);
        self.is_made(chunk)
            .then(|| MadeWorld::chunk_block_stamp(self, chunk))
    }

    fn take_soils(&mut self) -> Soils {
        std::mem::take(self.soils_mut())
    }

    fn put_soils(&mut self, soils: Soils) {
        *self.soils_mut() = soils;
    }

    /// The block stays what it is, so neither falling nor the fluids wake.
    fn set_soil(&mut self, pos: IVec3, states: &BlockStates) {
        if MadeWorld::block_id(self, pos) == Some(TILLED_DIRT_ID) {
            // The place holds this block already, so it can be put there.
            let _ = self.load_block(pos, TILLED_DIRT_ID, states, None);
        }
    }
}

/// Leaves that lost their log decay in the made world.
impl LeafWorld for MadeWorld {
    fn seed(&self) -> WorldSeed {
        MadeWorld::seed(self)
    }

    fn known(&self, pos: IVec3) -> bool {
        self.is_made(BlockWorld::chunk_of(pos))
    }

    fn take_leaf_changes(&mut self) -> Vec<IVec3> {
        self.take_leaf_touched()
    }

    fn take_loaded_leaves(&mut self) -> Vec<IVec3> {
        MadeWorld::take_loaded_leaves(self)
    }
}

impl LitWorld for MadeWorld {
    fn is_solid(&self, pos: IVec3) -> bool {
        self.block_id(pos).is_some()
    }

    fn highest_level(&self) -> i32 {
        HIGHEST_LEVEL
    }

    fn block_id(&self, pos: IVec3) -> Option<&str> {
        MadeWorld::block_id(self, pos)
    }

    fn fluid_level(&self, pos: IVec3) -> Option<u8> {
        MadeWorld::fluid_level(self, pos)
    }

    fn see_through(&self, pos: IVec3) -> bool {
        self.block_id(pos).is_some_and(is_see_through)
    }

    /// A furnace gives light only while it burns, a state of the block
    /// (`game-mechanics/LIGHT.md`, Light sources).
    fn light_given(&self, pos: IVec3) -> u8 {
        self.block_id(pos)
            .map_or(0, |id| crate::light::given(id, self.block_states(pos)))
    }

    /// Snow of eight layers lets no light pass; the layers are a state of the block.
    fn lets_light_through(&self, pos: IVec3) -> bool {
        self.block_id(pos)
            .is_none_or(|id| crate::light::lets_light_through(id, self.block_states(pos)))
    }

    /// Snow is as high as its layers, a state of the block.
    fn top_height(&self, pos: IVec3) -> f32 {
        if self.block_id(pos) == Some(snow::SNOW_ID) {
            snow::height(snow::layers(self.block_states(pos)))
        } else {
            1.0
        }
    }

    fn chunk_highest(&self, chunk: IVec2) -> i32 {
        self.chunk_top(chunk)
    }

    /// One look-up of the block in place of one for each part, which
    /// [`LitWorld::is_solid`], [`LitWorld::block_id`] and
    /// [`LitWorld::see_through`] would each make again.
    fn cell(&self, pos: IVec3) -> Cell<'_> {
        match MadeWorld::block_id(self, pos) {
            None => Cell::default(),
            Some(id) => Cell {
                solid: true,
                id: Some(id),
                see_through: is_see_through(id),
                level: MadeWorld::fluid_level(self, pos),
            },
        }
    }

    /// The blocks read a chunk at a time ([`MadeWorld::read_box`]).
    fn each_cell<'s>(&'s self, min: IVec3, max: IVec3, mut each: impl FnMut(Cell<'s>)) {
        // Whether the id met last can be seen through: neighbouring blocks
        // are mostly of one kind, and the same id is the same text in
        // memory, so its text is compared only where the kind changes
        // (issue #722).
        let mut last: Option<(&str, bool)> = None;
        self.read_box(min, max, |id, level| {
            each(match id {
                None => Cell::default(),
                Some(id) => {
                    let see_through = match last {
                        Some((known, see_through)) if std::ptr::eq(known, id) => see_through,
                        _ => {
                            let see_through = is_see_through(id);
                            last = Some((id, see_through));
                            see_through
                        }
                    };
                    Cell {
                        solid: true,
                        id: Some(id),
                        see_through,
                        level,
                    }
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::crop_growth::{self, CropGrowth, Sources};
    use crate::blocks::kinds::crops::{self, Crop};
    use crate::blocks::kinds::wood::WoodKind;
    use crate::blocks::state::{FACING, TREE_TYPE};
    use crate::player::testing::OwnPlayer;
    use crate::scripting::crops::CropScript;

    use crate::blocks::kinds::stone::STONE_ID;
    use crate::blocks::kinds::torch::ID as TORCH_ID;

    use crate::world::block_world::CHUNK_WIDTH;
    use crate::worldgen::WorldSeed;

    fn world() -> MadeWorld {
        MadeWorld::new_world(WorldSeed::chosen(31))
    }

    // specification/FLUIDS.md, Buckets: a bucket is filled from still fluid
    // only; fluid the world was made with has no level and is still.
    #[test]
    fn fluid_is_still_without_a_level_or_at_level_0() {
        let mut world = world();
        let pos = world.start_feet().floor().as_ivec3() + IVec3::Y * 20;
        for id in [WATER_ID, LAVA_ID] {
            for (level, still) in [(None, true), (Some(0), true), (Some(2), false)] {
                assert!(world.replace(pos, Some(id), level));
                assert_eq!(world.is_still_fluid(pos), still, "{id} {level:?}");
            }
        }
        assert!(world.replace(pos, Some(STONE_ID), None));
        assert!(!world.is_still_fluid(pos), "stone is no fluid");
    }

    // specification/BLOCKS.md, Breaking rules: soft blocks give their drop by
    // hand, the others only to a tool or not at all.
    #[test]
    fn only_soft_blocks_drop_by_hand() {
        let mut world = world();
        let pos = world.start_feet().floor().as_ivec3() + IVec3::Y * 20;
        assert!(!world.drops_by_hand(pos), "an empty place");
        let mut wrong = Vec::new();
        for (id, drops) in [
            ("wanderlands:block:grass_block", true),
            ("wanderlands:block:dirt", true),
            ("wanderlands:block:sand", true),
            // It gives itself or, now and then, a flint.
            ("wanderlands:block:gravel", true),
            ("wanderlands:block:log", true),
            ("wanderlands:block:chest", true),
            (STONE_ID, false),
            ("wanderlands:block:cobblestone", false),
            ("wanderlands:block:coal_ore", false),
            ("wanderlands:block:leaves", false),
            // Only now and then wheat seeds.
            ("wanderlands:block:high_grass", false),
            // Not grown yet.
            ("wanderlands:block:potato_crop", false),
            ("wanderlands:block:snow_block", false),
            ("wanderlands:block:glass", false),
            ("wanderlands:block:bedrock", false),
            (WATER_ID, false),
        ] {
            assert!(world.replace(pos, Some(id), None), "{id}");
            if world.drops_by_hand(pos) != drops {
                wrong.push(id);
            }
        }
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    // specification/PLAYER.md, Spawn point: a door and a fence gate count as a
    // way through.
    #[test]
    fn a_door_and_a_fence_gate_let_the_player_through_and_a_fence_does_not() {
        let mut world = world();
        let pos = world.start_feet().floor().as_ivec3() + IVec3::Y * 20;
        assert!(!world.lets_through(pos), "an empty place");
        for (id, through) in [
            ("wanderlands:block:wooden_door", true),
            ("wanderlands:block:fence_gate", true),
            ("wanderlands:block:fence", false),
            (STONE_ID, false),
        ] {
            assert!(world.replace(pos, Some(id), None), "{id}");
            assert_eq!(world.lets_through(pos), through, "{id}");
        }
    }

    // specification/FLUIDS.md, Lava: still and flowing lava alike are lava
    // to whoever touches them; water and empty places are not.
    #[test]
    fn still_and_flowing_lava_are_lava_to_the_player() {
        let mut world = world();
        let pos = world.start_feet().floor().as_ivec3() + IVec3::Y * 20;
        assert!(!world.is_lava(pos), "an empty place");
        for (id, level, lava) in [
            (LAVA_ID, None, true),
            (LAVA_ID, Some(4), true),
            (WATER_ID, None, false),
        ] {
            assert!(world.replace(pos, Some(id), level));
            assert_eq!(world.is_lava(pos), lava, "{id} {level:?}");
        }
    }

    // specification/FIRE.md, Fire, the player and creatures: fire hurts whoever
    // stands in it, at every age.
    #[test]
    fn fire_of_every_age_is_fire_to_the_player() {
        let mut world = world();
        let pos = world.start_feet().floor().as_ivec3() + IVec3::Y * 20;
        assert!(!world.is_fire(pos), "an empty place");
        for age in 0..=fire::OLDEST {
            let put = world.load_block(pos, FIRE_ID, &fire::age_states(age), None);
            assert_eq!(put, Ok(()));
            assert!(world.is_fire(pos), "age {age}");
        }
    }

    // specification/FLUIDS.md, Lava and the player: flowing lava pushes the
    // player, so the player meets it at the level it has in the world. Lava
    // the world was made with has no level and is still.
    #[test]
    fn lava_reaches_the_player_at_its_level() {
        let mut world = world();
        let pos = world.start_feet().floor().as_ivec3() + IVec3::Y * 20;
        for (id, level, met) in [
            (LAVA_ID, Some(4), Some(4)),
            (LAVA_ID, None, Some(0)),
            (WATER_ID, Some(4), None),
        ] {
            assert!(world.replace(pos, Some(id), level));
            assert_eq!(world.lava_level(pos), met, "{id} {level:?}");
        }
    }

    // specification/ITEMS.md, What an item is: the item a broken log drops
    // keeps its tree type while it lies on the ground.
    #[test]
    fn an_item_dropped_in_the_made_world_keeps_its_states() {
        let mut world = world();
        let at = world.start_feet().floor().as_ivec3() + IVec3::new(0, 4, 0);
        let states = crate::blocks::state::tree_states("pine");
        let stack = ItemStack::of_block(WoodKind::Log.id(), 1).with_states(states);
        BlockAccess::drop_item(&mut world, at, stack.clone());
        let lying: Vec<_> = world
            .lying_items()
            .iter()
            .map(|item| item.stack.clone())
            .collect();
        assert_eq!(lying, vec![stack]);
    }

    #[test]
    fn breaking_the_block_a_torch_is_set_on_breaks_the_torch_and_drops_it() {
        // specification/BLOCKS.md, Torch; game-mechanics/BLOCKS.md, Blocks:
        // shapes (proposed): a torch needs the block it is set on; when that
        // block is broken, the torch breaks with it and gives its drop. A
        // torch set on another block stays.
        let mut world = world();
        let support = world.start_feet().floor().as_ivec3() + IVec3::new(0, 4, 0);
        let planks = WoodKind::Planks.id();
        assert!(BlockAccess::put_block(&mut world, support, planks));
        let torch_at = |world: &mut MadeWorld, pos: IVec3, facing: &str| {
            let Ok(states) = BlockStates::new().with(FACING, facing) else {
                return;
            };
            assert!(BlockEditor::put_block_with_states(
                world, pos, TORCH_ID, &states
            ));
        };
        let on_side = support + IVec3::X;
        let on_top = support + IVec3::Y;
        let elsewhere = support + IVec3::Z;
        for place in [on_side, on_top, elsewhere] {
            // Whatever the made world holds there makes room for the torch.
            BlockAccess::remove_block(&mut world, place);
        }
        torch_at(&mut world, on_side, "east");
        torch_at(&mut world, on_top, "up");
        torch_at(&mut world, elsewhere, "up");
        let broken = crate::player::breaking::break_with_attached(
            &mut world,
            support,
            planks.to_owned(),
            None,
            0,
        );
        assert_eq!(broken.len(), 3, "the planks and the two torches on them");
        assert_eq!(
            MadeWorld::block_id(&world, on_side),
            None,
            "the side torch broke"
        );
        assert_eq!(
            MadeWorld::block_id(&world, on_top),
            None,
            "the top torch broke"
        );
        assert_eq!(
            MadeWorld::block_id(&world, elsewhere),
            Some(TORCH_ID),
            "a torch set on another block stays"
        );
        let torches: u32 = world
            .lying_items()
            .iter()
            .filter(|item| item.stack.id == crate::blocks::kinds::torch::ITEM_ID)
            .map(|item| item.stack.count)
            .sum();
        assert_eq!(torches, 2, "each broken torch lies as a torch item");
    }

    #[test]
    fn gravel_broken_again_and_again_gives_one_flint_in_ten_and_itself_otherwise() {
        // game-mechanics/BLOCKS.md, Blocks: drops and tools. The same place gives
        // other drops at other times.
        let gravel = "wanderlands:block:gravel";
        let mut world = world();
        let place = world.start_feet().floor().as_ivec3() + IVec3::new(0, 4, 0);
        BlockAccess::remove_block(&mut world, place);
        for now in 0..1000 {
            assert!(BlockAccess::put_block(&mut world, place, gravel));
            let id = gravel.to_owned();
            crate::player::breaking::break_with_attached(&mut world, place, id, None, now);
        }
        let lying = |id: &str| -> u32 {
            let items = world.lying_items().iter();
            items
                .filter(|item| item.stack.id == id)
                .map(|item| item.stack.count)
                .sum()
        };
        let flints = lying(crate::crafting::recipes::FLINT_ID);
        assert!((70..=130).contains(&flints), "{flints} flints");
        assert_eq!(flints + lying("wanderlands:item:gravel"), 1000);
    }

    #[test]
    fn a_crop_in_a_closed_room_grows_once_a_torch_in_the_next_chunk_lights_it() {
        // game-mechanics/CROPS.md, Crops: a crop is planted at light level 8
        // or more and grows at 9 or more; a torch gives 14.
        let mut world = world();
        for x in -1..=2 {
            for z in -1..=1 {
                world.make_chunk(IVec2::new(x, z));
            }
        }
        // A room of stone high up, from the chunk of the crop into the next.
        let (low, high) = (IVec3::new(10, 200, 5), IVec3::new(26, 204, 11));
        for x in low.x..=high.x {
            for y in low.y..=high.y {
                for z in low.z..=high.z {
                    let pos = IVec3::new(x, y, z);
                    if pos.cmpeq(low).any() || pos.cmpeq(high).any() {
                        assert_eq!(world.set_block(pos, STONE_ID), Ok(()));
                    }
                }
            }
        }
        let crop = IVec3::new(13, 202, 8);
        let wet = crops::with_wet(&BlockStates::new(), true);
        let soil = crop - IVec3::Y;
        assert_eq!(
            world.set_block_with_states(soil, TILLED_DIRT_ID, &wet),
            Ok(())
        );
        let planted = crops::stage_states(0);
        assert_eq!(
            world.set_block_with_states(crop, Crop::Wheat.id(), &planted),
            Ok(())
        );
        let mut growth = CropGrowth::default();
        let wait = crop_growth::wait_at(&world, crop);
        let grow = |world: &mut MadeWorld, growth: &mut CropGrowth| {
            let mut script = CropScript::default();
            let sources = Sources {
                open_sky: 15,
                torches: Vec::new(),
            };
            for now in 0..=wait {
                assert!(crop_growth::tick(world, growth, &mut script, &sources, now).is_ok());
            }
            crops::stage(world.block_states(crop))
        };
        assert_eq!(world.light(crop), PlaceLight::DARK);
        assert_eq!(grow(&mut world, &mut growth), 0, "in the dark");
        // 5 blocks away, and not at the edge of its chunk.
        let torch = crop + IVec3::X * 5;
        assert_eq!(world.set_block(torch, TORCH_ID), Ok(()));
        assert_eq!(world.light(crop).blocks, 9);
        assert_eq!(grow(&mut world, &mut growth), 1, "lit by the torch");
        assert_eq!(world.set_block(torch, AIR_ID), Ok(()));
        assert_eq!(grow(&mut world, &mut growth), 1, "dark again");
    }

    #[test]
    fn a_crop_waits_while_a_chunk_beside_its_own_is_not_made() {
        // game-mechanics/CROPS.md, Crops: a crop grows only at light level 9
        // or more, and the light is not known while a chunk it can come from
        // is missing.
        let mut world = MadeWorld::new(WorldSeed::chosen(31));
        for x in -1..=1 {
            for z in -1..=1 {
                if (x, z) != (1, 0) {
                    world.make_chunk(IVec2::new(x, z));
                }
            }
        }
        let crop = IVec3::new(13, 202, 8);
        let wet = crops::with_wet(&BlockStates::new(), true);
        let soil = crop - IVec3::Y;
        assert_eq!(
            world.set_block_with_states(soil, TILLED_DIRT_ID, &wet),
            Ok(())
        );
        let planted = crops::stage_states(0);
        assert_eq!(
            world.set_block_with_states(crop, Crop::Wheat.id(), &planted),
            Ok(())
        );
        let mut growth = CropGrowth::default();
        let wait = crop_growth::wait_at(&world, crop);
        let grow = |world: &mut MadeWorld, growth: &mut CropGrowth| {
            let mut script = CropScript::default();
            let sources = Sources {
                open_sky: 15,
                torches: Vec::new(),
            };
            for now in 0..=wait {
                assert!(crop_growth::tick(world, growth, &mut script, &sources, now).is_ok());
            }
            crops::stage(world.block_states(crop))
        };
        assert_eq!(grow(&mut world, &mut growth), 0, "a chunk is missing");
        world.make_chunk(IVec2::X);
        assert_eq!(grow(&mut world, &mut growth), 1, "all are there");
    }

    #[test]
    fn a_block_placed_with_states_keeps_them() {
        use crate::blocks::state::BlockStates;

        let mut world = world();
        // The place of the player's head at the start is air.
        let air = world.start_feet().floor().as_ivec3() + IVec3::Y;
        let Ok(states) = BlockStates::new().with(TREE_TYPE, "birch") else {
            return;
        };
        assert!(BlockEditor::put_block_with_states(
            &mut world,
            air,
            WoodKind::Planks.id(),
            &states
        ));
        assert_eq!(BlockAccess::block_states(&world, air), states);
    }

    #[test]
    fn a_block_is_not_put_where_a_torch_stands() {
        // game-mechanics/BLOCKS.md, Blocks: properties: a torch is not
        // replaceable, so a block put in its place is refused and it stays.
        let mut world = world();
        let air = world.start_feet().floor().as_ivec3() + IVec3::Y;
        assert!(BlockAccess::put_block(&mut world, air, TORCH_ID));
        assert!(
            !BlockAccess::put_block(&mut world, air, "wanderlands:block:stone"),
            "put_block"
        );
        assert!(
            !BlockEditor::put_block_with_states(
                &mut world,
                air,
                "wanderlands:block:stone",
                &BlockStates::new()
            ),
            "put_block_with_states"
        );
        assert_eq!(MadeWorld::block_id(&world, air), Some(TORCH_ID));
    }

    #[test]
    fn breaking_and_placing_change_the_made_world() {
        let mut world = world();
        let feet = world.start_feet().floor().as_ivec3();
        let ground = feet - IVec3::Y;
        let chunk = crate::world::block_world::BlockWorld::chunk_of(ground);
        assert!(!world.is_changed(chunk), "a made chunk starts unchanged");
        assert!(BlockAccess::remove_block(&mut world, ground));
        assert_eq!(MadeWorld::block_id(&world, ground), None, "broken");
        assert!(world.is_changed(chunk), "the save holds the change");
        assert!(BlockAccess::put_block(
            &mut world,
            ground,
            "wanderlands:block:furnace"
        ));
        assert_eq!(
            MadeWorld::block_id(&world, ground),
            Some("wanderlands:block:furnace")
        );
        assert!(
            !BlockAccess::put_block(&mut world, ground, "wanderlands:block:stone"),
            "a block is not placed into another"
        );
    }

    // Nothing is broken, placed or flows outside the made chunks.
    #[test]
    fn nothing_changes_outside_the_made_chunks() {
        let mut world = world();
        let far = IVec3::new(1_000_000, 70, 1_000_000);
        assert!(!BlockAccess::put_block(
            &mut world,
            far,
            "wanderlands:block:stone"
        ));
        assert!(!FluidWorld::replace(
            &mut world,
            far,
            Some(WATER_ID),
            Some(1)
        ));
        assert!(!MadeWorld::holds(&world, far));
    }

    /// Runs the fires of `world` until one burns at `pos`, for at most 300
    /// tries of the lava. Returns whether one burned there.
    fn catches_fire(world: &mut MadeWorld, pos: IVec3) -> bool {
        use crate::fire::{Done, Fires, tick};
        use crate::scripting::fire::FireScript;
        let (mut fires, mut script) = (Fires::default(), FireScript::default());
        (0..300 * 40).any(|_| {
            let ran = tick(world, None, &mut fires, &mut script, &mut Done::default());
            assert_eq!(ran, Ok(()));
            MadeWorld::block_id(world, pos) == Some(FIRE_ID)
        })
    }

    // specification/FLUIDS.md, Lava and fire: still lava starts fires, also
    // lava that world generation made and that never flowed (issue #226).
    #[test]
    fn lava_that_world_generation_made_starts_fires() {
        let mut world = world();
        let chunks: Vec<IVec2> = (0..8)
            .flat_map(|z| (0..8).map(move |x| IVec2::new(x, z)))
            .collect();
        // The lava of a cave with two empty places above it. A log above
        // those touches the place over the lava, and no lava, so that
        // putting it there sets no lava flowing.
        let found = chunks.into_iter().find_map(|chunk| {
            world.make_chunk(chunk);
            let columns = BlockWorld::chunk_columns(chunk)?;
            columns
                .into_iter()
                .flat_map(|column| (1..64).map(move |y| IVec3::new(column.x, y, column.y)))
                .find(|&pos| {
                    MadeWorld::block_id(&world, pos) == Some(LAVA_ID)
                        && (1..=2)
                            .all(|up| MadeWorld::block_id(&world, pos + IVec3::Y * up).is_none())
                })
        });
        assert!(found.is_some(), "the caves of these chunks hold open lava");
        let lava = found.unwrap_or_default();
        let log = lava + IVec3::Y * 2;
        assert_eq!(world.set_block(log, WoodKind::Log.id()), Ok(()));
        assert!(
            catches_fire(&mut world, lava + IVec3::Y),
            "a fire over the lava at {lava}"
        );
    }

    // game-mechanics/FIRE.md, Fire: starting: the 8 places around the one
    // above the lava count too, also across the edge of a chunk, and also
    // for lava a save put back.
    #[test]
    fn lava_starts_fires_across_the_edge_of_its_chunk() {
        let mut world = world();
        let start = world.start_feet().floor().as_ivec3();
        let edge = BlockWorld::chunk_of(start) * CHUNK_WIDTH + IVec2::new(CHUNK_WIDTH - 1, 8);
        let lava = IVec3::new(edge.x, HIGHEST_LEVEL - 20, edge.y);
        let fire = lava + IVec3::new(1, 1, 0);
        for (pos, id) in [(lava, LAVA_ID), (fire + IVec3::X, WoodKind::Log.id())] {
            assert_eq!(world.load_block(pos, id, &NO_STATES, None), Ok(()));
        }
        assert!(catches_fire(&mut world, fire));
    }

    // specification/FLUIDS.md, Water and the world: water waits where the
    // world beside it is not loaded and goes on when it is.
    #[test]
    fn water_beside_a_chunk_that_is_not_made_flows_into_it_once_it_is() {
        use crate::fluids::lava::Lava;
        use crate::fluids::{tick, water::Water};
        use crate::scripting::content::active;
        let mut world = MadeWorld::new(WorldSeed::chosen(31));
        world.make_chunk(IVec2::ZERO);
        // At the last column of the chunk, on a floor high in the air.
        let source = IVec3::new(CHUNK_WIDTH - 1, HIGHEST_LEVEL - 20, 8);
        assert_eq!(world.set_block(source - IVec3::Y, STONE_ID), Ok(()));
        assert!(FluidWorld::replace(
            &mut world,
            source,
            Some(WATER_ID),
            Some(0)
        ));
        let (mut lava, mut water) = (Lava::default(), Water::default());
        let mut run = |world: &mut MadeWorld| {
            for _ in 0..50 {
                tick(world, &mut lava, &mut water, active().fluids());
            }
        };
        run(&mut world);
        for dz in -1..=1 {
            for dx in -1..=1 {
                world.make_chunk(IVec2::new(dx, dz));
            }
        }
        run(&mut world);
        assert_eq!(
            MadeWorld::block_id(&world, source + IVec3::X),
            Some(WATER_ID)
        );
    }

    // Water that flows keeps its level in the made world.
    #[test]
    fn flowing_water_keeps_its_level() {
        let mut world = world();
        let above = world.start_feet().floor().as_ivec3() + IVec3::Y * 3;
        assert!(FluidWorld::replace(
            &mut world,
            above,
            Some(WATER_ID),
            Some(2)
        ));
        assert_eq!(MadeWorld::fluid_level(&world, above), Some(2));
        assert_eq!(world.fluid_levels().collect::<Vec<_>>(), [(above, 2)]);
        assert!(FluidWorld::replace(&mut world, above, None, None));
        assert_eq!(MadeWorld::fluid_level(&world, above), None);
    }

    #[test]
    fn the_eye_is_under_water_when_it_is_in_a_water_block() {
        // specification/FLUIDS.md, Air under water: air runs down only
        // while the eyes are under water.
        let mut world = world();
        let pos = world.start_feet().floor().as_ivec3() + IVec3::new(1, 3, 0);
        assert!(FluidWorld::replace(&mut world, pos, Some(WATER_ID), None));
        let inside = pos.as_vec3() + Vec3::splat(0.5);
        assert!(Ground::eye_in_water(&world, inside), "eye inside the water");
        assert!(
            !Ground::eye_in_water(&world, inside + Vec3::Y * 3.0),
            "eye in the air above it"
        );
    }

    // What drawing reads of a block in one look-up is what the world tells
    // of it part by part: for air, for ground, and for water with a level.
    #[test]
    fn the_drawn_block_is_what_the_world_holds() {
        let mut world = world();
        let feet = world.start_feet().floor().as_ivec3();
        let water = feet + IVec3::new(1, 3, 0);
        assert!(FluidWorld::replace(
            &mut world,
            water,
            Some(WATER_ID),
            Some(3)
        ));
        let places = (-2..=4).flat_map(|dy| (-1..=2).map(move |dx| feet + IVec3::new(dx, dy, 0)));
        for pos in places.chain([water]) {
            let cell = LitWorld::cell(&world, pos);
            let solid = LitWorld::is_solid(&world, pos);
            assert_eq!(cell.solid, solid, "drawn at {pos}");
            if solid {
                assert_eq!(cell.id, LitWorld::block_id(&world, pos), "id at {pos}");
                assert_eq!(
                    cell.see_through,
                    LitWorld::see_through(&world, pos),
                    "see-through at {pos}"
                );
                assert_eq!(
                    cell.level,
                    LitWorld::fluid_level(&world, pos),
                    "level at {pos}"
                );
            }
        }
        assert_eq!(
            LitWorld::cell(&world, water).level,
            Some(3),
            "the water keeps its level"
        );
    }

    // The blocks of a box read a chunk at a time are what the world tells
    // of each place by itself: across chunk borders, into a chunk that is
    // not made, below the lowest and above the highest level, and for water
    // with a level.
    #[test]
    fn a_box_read_at_once_is_what_the_world_holds_place_by_place() {
        let mut world = world();
        let feet = world.start_feet().floor().as_ivec3();
        let water = feet + IVec3::new(1, 3, 0);
        assert!(FluidWorld::replace(
            &mut world,
            water,
            Some(WATER_ID),
            Some(3)
        ));
        let made = world
            .made_chunks()
            .collect::<std::collections::HashSet<IVec2>>();
        let mut cases = vec![(feet - IVec3::new(20, 5, 20), feet + IVec3::new(20, 5, 20))];
        // A box that reaches past the made chunks on one side and past both
        // ends of the world height.
        let lowest = made.iter().map(|c| c.x).min().unwrap_or(0) * 16;
        cases.push((
            IVec3::new(lowest - 3, -2, feet.z - 2),
            IVec3::new(lowest + 2, 1, feet.z + 1),
        ));
        cases.push((
            IVec3::new(feet.x - 2, HIGHEST_LEVEL - 1, feet.z - 2),
            IVec3::new(feet.x + 1, HIGHEST_LEVEL + 2, feet.z + 1),
        ));
        for (min, max) in cases {
            let mut cells = Vec::new();
            LitWorld::each_cell(&world, min, max, |cell| cells.push(cell));
            let mut places = Vec::new();
            for y in min.y..=max.y {
                for z in min.z..=max.z {
                    for x in min.x..=max.x {
                        places.push(IVec3::new(x, y, z));
                    }
                }
            }
            assert_eq!(cells.len(), places.len(), "one block for each place");
            for (cell, pos) in cells.iter().zip(places) {
                let alone = LitWorld::cell(&world, pos);
                assert_eq!(cell.solid, alone.solid, "drawn at {pos}");
                assert_eq!(cell.id, alone.id, "id at {pos}");
                assert_eq!(cell.see_through, alone.see_through, "see-through at {pos}");
                assert_eq!(cell.level, alone.level, "level at {pos}");
            }
        }
        let mut at_water = Vec::new();
        LitWorld::each_cell(&world, water, water, |cell| at_water.push(cell));
        assert_eq!(at_water.first().and_then(|cell| cell.level), Some(3));
    }

    /// The made world with `block` put at the player's feet, if any, and
    /// a stack of sand dropped there or `beside` blocks along x, after one
    /// tick of the lying items with the player standing at its feet: the
    /// items still lying and what the player picked up.
    fn one_tick_with_sand(block: &str, beside: i32) -> (Vec<ItemStack>, Option<ItemStack>) {
        use crate::inventory::Inventory;
        use crate::inventory::drops::tick_items;
        use crate::player::movement::Body;
        use bevy::ecs::system::RunSystemOnce;
        let mut world = world();
        let feet = world.start_feet().floor().as_ivec3();
        let level = (block == LAVA_ID).then_some(crate::fluids::lava::STILL);
        assert!(FluidWorld::replace(&mut world, feet, Some(block), level));
        BlockAccess::drop_item(
            &mut world,
            feet + IVec3::X * beside,
            ItemStack::new("wanderlands:item:sand", 4),
        );
        let mut app = App::new();
        app.insert_resource(world);
        app.add_message::<crate::player::events::PlayerEvent>();
        app.give(Inventory::default());
        app.give(Body::at(feet.as_vec3() + Vec3::new(0.5, 0.0, 0.5), 0.0));
        assert!(
            app.world_mut()
                .run_system_once(tick_items::<MadeWorld>)
                .is_ok()
        );
        let lying = app.world().resource::<MadeWorld>().lying_items();
        let lying = lying.iter().map(|item| item.stack.clone()).collect();
        let picked = app.own::<Inventory>().item_in_hand().cloned();
        (lying, picked)
    }

    // specification/FLUIDS.md, Lava and items; specification/FIRE.md, Fire
    // and items; game-mechanics/MISC.md, Items on the ground: an item in
    // lava or fire is destroyed at once, so the player standing there
    // picks nothing up.
    #[test]
    fn an_item_dropped_into_lava_or_fire_is_destroyed() {
        for block in [LAVA_ID, FIRE_ID] {
            assert_eq!(one_tick_with_sand(block, 0), (vec![], None), "in {block}");
        }
    }

    // specification/FLUIDS.md, Lava and items, and issue #819: only an item
    // in lava or fire is destroyed; one next to it stays and can be picked
    // up.
    #[test]
    fn an_item_beside_lava_or_fire_stays_and_is_picked_up() {
        let sand = ItemStack::new("wanderlands:item:sand", 4);
        for block in [LAVA_ID, FIRE_ID] {
            assert_eq!(
                one_tick_with_sand(block, 1),
                (vec![], Some(sand.clone())),
                "beside {block}"
            );
        }
    }

    // specification/FLUIDS.md, The player and water; issue #237: flowing
    // water pushes an item in the direction it flows. The water spreads by
    // itself from still water at one end of a channel to the other.
    #[test]
    fn water_that_flows_down_a_channel_carries_an_item_along() {
        use crate::fluids::lava::Lava;
        use crate::fluids::tick;
        use crate::fluids::water::Water;
        use crate::inventory::drops::tick_items;
        use crate::scripting::content::active;
        use bevy::ecs::system::RunSystemOnce;
        let mut world = world();
        let start = world.start_feet().floor().as_ivec3() + IVec3::Y * 4;
        for x in -1..=6 {
            for side in -1..=1 {
                let floor = start + IVec3::new(x, -1, side);
                assert!(world.set_block(floor, STONE_ID).is_ok());
                let id = if side == 0 && (0..6).contains(&x) {
                    AIR_ID
                } else {
                    STONE_ID
                };
                assert!(world.set_block(floor + IVec3::Y, id).is_ok());
            }
        }
        assert!(FluidWorld::replace(
            &mut world,
            start,
            Some(WATER_ID),
            Some(STILL)
        ));
        let (mut lava, mut water) = (Lava::default(), Water::default());
        for _ in 0..50 {
            tick(&mut world, &mut lava, &mut water, active().fluids());
        }
        BlockAccess::drop_item(
            &mut world,
            start + IVec3::X,
            ItemStack::new("wanderlands:item:sand", 4),
        );
        let from = world.items()[0].position;
        let mut app = App::new();
        app.insert_resource(world);
        app.add_message::<crate::player::events::PlayerEvent>();
        for _ in 0..30 {
            assert!(
                app.world_mut()
                    .run_system_once(tick_items::<MadeWorld>)
                    .is_ok()
            );
        }
        let went = app.world().resource::<MadeWorld>().items()[0].position - from;
        assert!(went.x > 1.0, "carried away from the still water: {went}");
        assert_eq!(went.z, 0.0, "along the channel");
        assert!(went.y > 0.0, "afloat");
    }
}

//! The world the player plays in is the made world: the chunks that world
//! generation made from the world's seed around the player, with every block
//! the player broke and placed in them and every block a save put back. The
//! player stands and walks in it, breaks and places its blocks, its sand
//! falls and its water flows, it is drawn chunk by chunk, and it is what a
//! save stores.

use bevy::prelude::*;

use crate::blocks::breaking::WATER_ID;
use crate::blocks::kinds::air::AIR_ID;
use crate::blocks::state::NO_STATES;
use crate::falling::FallingWorld;
use crate::fluids::FluidWorld;
use crate::player::ground::{BlockEditor, Collision, Ground};
use crate::player::pointing::Sight;
use crate::render::flat_world::DrawnWorld;

use super::block_kinds::collision_of;
use super::block_world::HIGHEST_LEVEL;
use super::streaming::MadeWorld;

impl MadeWorld {
    /// Whether the block at a place is water, still or flowing.
    fn is_water(&self, pos: IVec3) -> bool {
        self.block_id(pos) == Some(WATER_ID)
    }

    /// Takes the block at a place of a made chunk away, leaving air.
    /// Returns whether there was a block.
    fn take_away(&mut self, pos: IVec3) -> bool {
        self.block_id(pos).is_some() && self.set_block(pos, AIR_ID).is_ok()
    }

    /// Puts the block `id` at a place of a made chunk that holds air or
    /// water; the block takes the place of the water
    /// (`specification/FLUIDS.md`, The player and water). Returns whether it
    /// was put there.
    fn put_into_space(&mut self, pos: IVec3, id: &str) -> bool {
        if !self.holds(pos) || (self.block_id(pos).is_some() && !self.is_water(pos)) {
            return false;
        }
        self.set_block(pos, id).is_ok()
    }

    /// The feet of something standing on the highest block of the column of
    /// `feet`, or `feet` itself where that column is not made.
    pub fn on_top(&self, feet: Vec3) -> Vec3 {
        let (x, z) = (feet.x.floor() as i32, feet.z.floor() as i32);
        (0..=HIGHEST_LEVEL)
            .rev()
            .find(|&y| self.block_id(IVec3::new(x, y, z)).is_some())
            .map_or(feet, |y| Vec3::new(feet.x, (y + 1) as f32, feet.z))
    }
}

/// The player stands in the made world.
impl Ground for MadeWorld {
    fn is_solid(&self, pos: IVec3) -> bool {
        self.block_id(pos).is_some()
    }

    fn collision(&self, pos: IVec3) -> Collision {
        self.block_id(pos).map_or(Collision::Passable, collision_of)
    }

    fn sight(&self, pos: IVec3) -> Sight {
        match self.block_id(pos) {
            Some(WATER_ID) => Sight::Water,
            Some(_) => Sight::Block,
            None => Sight::Empty,
        }
    }

    fn start_feet(&self) -> Vec3 {
        MadeWorld::start_feet(self)
    }
}

/// The player breaks and places the blocks of the made world.
impl BlockEditor for MadeWorld {
    fn block_id(&self, pos: IVec3) -> Option<String> {
        MadeWorld::block_id(self, pos).map(str::to_owned)
    }

    fn remove_block(&mut self, pos: IVec3) -> bool {
        self.take_away(pos)
    }

    fn put_block(&mut self, pos: IVec3, id: &str) -> bool {
        self.put_into_space(pos, id)
    }
}

/// Sand and gravel fall in the made world.
impl FallingWorld for MadeWorld {
    fn block_id(&self, pos: IVec3) -> Option<String> {
        MadeWorld::block_id(self, pos).map(str::to_owned)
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

    fn has_changed(&self) -> bool {
        self.has_touched()
    }

    fn take_changed(&mut self) -> Vec<IVec3> {
        self.take_touched()
    }
}

/// Water and lava flow in the made world.
impl FluidWorld for MadeWorld {
    fn block_id(&self, pos: IVec3) -> Option<String> {
        MadeWorld::block_id(self, pos).map(str::to_owned)
    }

    fn holds(&self, pos: IVec3) -> bool {
        MadeWorld::holds(self, pos)
    }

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

    fn fluid_places(&self) -> Vec<IVec3> {
        MadeWorld::fluid_places(self)
    }

    fn take_fluid_changes(&mut self) -> Vec<IVec3> {
        self.take_fluid_touched()
    }

    fn drop_item(&mut self, pos: IVec3, item: &str, count: u32) {
        MadeWorld::drop_item(self, pos, item, count);
    }
}

/// The made world is drawn chunk by chunk: every made chunk, each drawn
/// again when its stamp changes.
impl DrawnWorld for MadeWorld {
    fn is_solid(&self, pos: IVec3) -> bool {
        self.block_id(pos).is_some()
    }

    /// The made world has no square of its own; its chunks are drawn.
    fn width(&self) -> i32 {
        0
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
        self.is_water(pos)
    }

    /// Nearest to a player first, so the land around the player is drawn
    /// first (issue #498).
    fn drawn_chunks(&self) -> Vec<IVec2> {
        self.chunks_nearest_first()
    }

    fn chunk_stamp(&self, chunk: IVec2) -> u64 {
        MadeWorld::chunk_stamp(self, chunk)
    }

    fn chunk_block_stamp(&self, chunk: IVec2) -> u64 {
        MadeWorld::chunk_block_stamp(self, chunk)
    }

    fn changed_since(&self, chunk: IVec2, stamp: u64) -> Option<Vec<IVec3>> {
        MadeWorld::changed_since(self, chunk, stamp)
    }

    fn chunk_highest(&self, chunk: IVec2) -> i32 {
        self.chunk_top(chunk)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worldgen::WorldSeed;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    fn world() -> MadeWorld {
        MadeWorld::new_world(WorldSeed::chosen(31))
    }

    // Issue #499: a fluid step tells drawing the places it changed, so that
    // only the blocks around them are drawn again, not whole chunks.
    #[test]
    fn a_fluid_change_tells_drawing_only_the_places_it_changed() {
        let mut world = world();
        let feet = world.start_feet().floor().as_ivec3();
        let pos = feet + IVec3::new(0, 3, 0);
        let chunk = crate::world::block_world::BlockWorld::chunk_of(pos);
        let before = DrawnWorld::chunk_stamp(&world, chunk);
        assert!(FluidWorld::replace(
            &mut world,
            pos,
            Some(WATER_ID),
            Some(1)
        ));
        let mut places = DrawnWorld::changed_since(&world, chunk, before);
        if let Some(places) = &mut places {
            places.dedup();
        }
        assert_eq!(places, Some(vec![pos]), "only the changed place");
        let now = DrawnWorld::chunk_stamp(&world, chunk);
        assert_eq!(
            DrawnWorld::changed_since(&world, chunk, now),
            Some(Vec::new()),
            "nothing changed since"
        );
        // A chunk made beside a drawn one changes the faces along their
        // border: the drawn one is drawn again as a whole.
        let beside = chunk + IVec2::X;
        let stamp = DrawnWorld::chunk_stamp(&world, beside);
        world.make_chunk(beside + IVec2::X);
        assert_eq!(DrawnWorld::changed_since(&world, beside, stamp), None);
        // A chunk that changed more often than the world keeps track of
        // between two drawings is drawn again as a whole.
        let stamp = DrawnWorld::chunk_stamp(&world, chunk);
        for step in 0..1000u32 {
            let level = u8::try_from(1 + step % 7).ok();
            assert!(FluidWorld::replace(&mut world, pos, Some(WATER_ID), level));
        }
        assert_eq!(DrawnWorld::changed_since(&world, chunk, stamp), None);
    }

    // Issue #491: what the player breaks and places changes the made world,
    // which the save stores (`specification/WORLD.md`, Saves).
    #[test]
    fn breaking_and_placing_change_the_made_world() {
        let mut world = world();
        let feet = world.start_feet().floor().as_ivec3();
        let ground = feet - IVec3::Y;
        let chunk = crate::world::block_world::BlockWorld::chunk_of(ground);
        assert!(!world.is_changed(chunk), "a made chunk starts unchanged");
        assert!(BlockEditor::remove_block(&mut world, ground));
        assert_eq!(MadeWorld::block_id(&world, ground), None, "broken");
        assert!(world.is_changed(chunk), "the save holds the change");
        assert!(BlockEditor::put_block(
            &mut world,
            ground,
            "wanderlands:furnace"
        ));
        assert_eq!(
            MadeWorld::block_id(&world, ground),
            Some("wanderlands:furnace")
        );
        assert!(
            !BlockEditor::put_block(&mut world, ground, "wanderlands:stone"),
            "a block is not placed into another"
        );
    }

    // Nothing is broken, placed or flows outside the made chunks.
    #[test]
    fn nothing_changes_outside_the_made_chunks() {
        let mut world = world();
        let far = IVec3::new(1_000_000, 70, 1_000_000);
        assert!(!BlockEditor::put_block(
            &mut world,
            far,
            "wanderlands:stone"
        ));
        assert!(!FluidWorld::replace(
            &mut world,
            far,
            Some(WATER_ID),
            Some(1)
        ));
        assert!(!MadeWorld::holds(&world, far));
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
        assert_eq!(FluidWorld::fluid_places(&world), vec![above]);
        assert!(FluidWorld::replace(&mut world, above, None, None));
        assert_eq!(MadeWorld::fluid_level(&world, above), None);
    }

    // The made world is drawn chunk by chunk: every made chunk.
    #[test]
    fn every_made_chunk_is_drawn() {
        let world = world();
        let mut drawn = DrawnWorld::drawn_chunks(&world);
        let mut made: Vec<IVec2> = world.made_chunks().iter().copied().collect();
        drawn.sort_by_key(|c| (c.x, c.y));
        made.sort_by_key(|c| (c.x, c.y));
        assert_eq!(drawn, made);
    }
}

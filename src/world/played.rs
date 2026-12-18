//! The world the player plays in is the made world: the chunks that world
//! generation made from the world's seed around the player, with every block
//! the player broke and placed in them and every block a save put back. The
//! player stands and walks in it, breaks and places its blocks, its sand
//! falls and its water flows, it is drawn chunk by chunk, and it is what a
//! save stores.

use bevy::prelude::*;

use crate::blocks::breaking::WATER_ID;
use crate::blocks::kinds::air::AIR_ID;
use crate::blocks::kinds::leaves::{self, Leaves};
use crate::blocks::kinds::plants::{Plant, placing_replaces};
use crate::blocks::kinds::wood::{Log, LogAxis, WoodBlock, WoodKind};
use crate::blocks::leaf_decay::LeafWorld;
use crate::blocks::state::{BlockStates, NO_STATES};
use crate::blocks::state::{ORIENTATION, TREE_TYPE};
use crate::blocks::tree_type::TreeType;
use crate::falling::FallingWorld;
use crate::fluids::FluidWorld;
use crate::inventory::drops::{ItemWorld, LyingItem};
use crate::items::stack::ItemStack;
use crate::player::ground::{BlockEditor, Collision, Ground};
use crate::player::pointing::Sight;
use crate::render::clouds::CloudWorld;
use crate::render::flat_world::{Cell, DrawnWorld, face_of};
use crate::worldgen::WorldSeed;

use super::block_kinds::collision_of;
use super::block_world::{BlockWorld, HIGHEST_LEVEL};
use super::streaming::MadeWorld;

/// Whether the faces behind a block of the kind `id` stay visible: behind
/// water, leaves and plants (`game-mechanics/BLOCKS.md`, Blocks: plants).
fn seen_through(id: &str) -> bool {
    id == WATER_ID || id == leaves::ID || Plant::from_id(id).is_some()
}

impl MadeWorld {
    /// Takes the block at a place of a made chunk away, leaving air.
    /// Returns whether there was a block.
    fn take_away(&mut self, pos: IVec3) -> bool {
        self.block_id(pos).is_some() && self.set_block(pos, AIR_ID).is_ok()
    }

    /// Puts the block `id` at a place of a made chunk that holds air, water
    /// or a replaceable plant; the block takes the place of the water
    /// (`specification/FLUIDS.md`, The player and water) or of the plant
    /// (`game-mechanics/BLOCKS.md`, Blocks: plants). Returns whether it was
    /// put there.
    fn put_into_space(&mut self, pos: IVec3, id: &str) -> bool {
        self.put_into_space_with_states(pos, id, &BlockStates::new())
    }

    /// [`MadeWorld::put_into_space`] with the states `states`.
    fn put_into_space_with_states(&mut self, pos: IVec3, id: &str, states: &BlockStates) -> bool {
        let free = self
            .block_id(pos)
            .is_none_or(|here| here == WATER_ID || placing_replaces(here));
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

    fn put_block_with_states(&mut self, pos: IVec3, id: &str, states: &BlockStates) -> bool {
        self.put_into_space_with_states(pos, id, states)
    }

    fn block_states(&self, pos: IVec3) -> BlockStates {
        MadeWorld::block_states(self, pos).clone()
    }

    fn drop_item(&mut self, pos: IVec3, stack: ItemStack) {
        MadeWorld::drop_stack(self, pos, stack);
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

    fn drop_item(&mut self, pos: IVec3, item: &str, count: u32) {
        MadeWorld::drop_item(self, pos, item, count);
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

/// The clouds over the made world take their shapes from its seed.
impl CloudWorld for MadeWorld {
    fn seed(&self) -> WorldSeed {
        MadeWorld::seed(self)
    }
}

/// Leaves that lost their log decay in the made world.
impl LeafWorld for MadeWorld {
    fn seed(&self) -> WorldSeed {
        MadeWorld::seed(self)
    }

    fn block_id(&self, pos: IVec3) -> Option<&str> {
        MadeWorld::block_id(self, pos)
    }

    fn known(&self, pos: IVec3) -> bool {
        self.is_made(BlockWorld::chunk_of(pos))
    }

    fn block_states(&self, pos: IVec3) -> BlockStates {
        MadeWorld::block_states(self, pos).clone()
    }

    fn remove_block(&mut self, pos: IVec3) -> bool {
        self.take_away(pos)
    }

    fn drop_stack(&mut self, pos: IVec3, stack: ItemStack) {
        MadeWorld::drop_stack(self, pos, stack);
    }

    fn take_leaf_changes(&mut self) -> Vec<IVec3> {
        self.take_leaf_touched()
    }

    fn take_loaded_leaves(&mut self) -> Vec<IVec3> {
        MadeWorld::take_loaded_leaves(self)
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
        self.block_id(pos).is_some_and(seen_through)
    }

    /// Logs, planks and leaves show the texture of their tree type, a state
    /// of the block; a log shows its rings at its ends and its bark along it.
    fn face_look(&self, pos: IVec3, normal: IVec3) -> (Option<String>, Option<IVec3>) {
        let id = self.block_id(pos);
        let states = self.block_states(pos);
        let tree = states.get(TREE_TYPE).and_then(TreeType::from_state_value);
        match (id, tree) {
            (Some(id), Some(tree)) if id == WoodKind::Log.id() => {
                let axis = states
                    .get(ORIENTATION)
                    .and_then(LogAxis::from_state_value)
                    .unwrap_or(LogAxis::Y);
                let log = Log { tree, axis };
                (Some(log.face_texture(normal).to_owned()), log.grain(normal))
            }
            (Some(id), Some(tree)) if id == WoodKind::Planks.id() => {
                let planks = WoodBlock {
                    kind: WoodKind::Planks,
                    tree,
                };
                (Some(planks.texture().to_owned()), None)
            }
            (Some(leaves::ID), Some(tree)) => (Some(Leaves { tree }.texture().to_owned()), None),
            _ => (self.texture(pos, face_of(normal)), None),
        }
    }

    fn look_follows_states(&self, id: &str) -> bool {
        id == WoodKind::Log.id() || id == WoodKind::Planks.id() || id == leaves::ID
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

    /// The made world draws a face by its block's id alone, apart from logs
    /// and leaves, whose look follows their tree type
    /// ([`DrawnWorld::look_follows_states`]).
    fn looks_follow_ids(&self) -> bool {
        true
    }

    /// One look-up of the block in place of one for each part, which
    /// [`DrawnWorld::is_solid`], [`DrawnWorld::block_id`] and
    /// [`DrawnWorld::see_through`] would each make again.
    fn cell(&self, pos: IVec3) -> Cell<'_> {
        match MadeWorld::block_id(self, pos) {
            None => Cell::default(),
            Some(id) => Cell {
                solid: true,
                id: Some(id),
                see_through: seen_through(id),
                level: MadeWorld::fluid_level(self, pos),
            },
        }
    }

    /// The blocks read a chunk at a time ([`MadeWorld::read_box`]).
    fn cells(&self, min: IVec3, max: IVec3) -> Vec<Cell<'_>> {
        let mut cells = Vec::new();
        self.read_box(min, max, |id, level| {
            cells.push(match id {
                None => Cell::default(),
                Some(id) => Cell {
                    solid: true,
                    id: Some(id),
                    see_through: seen_through(id),
                    level,
                },
            });
        });
        cells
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

    // specification/ITEMS.md, What an item is: breaking a log gives the item
    // of its tree type, so the made world tells breaking the log's states.
    #[test]
    fn the_made_world_gives_the_states_of_a_block() {
        let mut world = world();
        let at = world.start_feet().floor().as_ivec3() + IVec3::new(0, 4, 0);
        let states = crate::blocks::state::tree_states("birch");
        assert!(
            world
                .set_block_with_states(at, WoodKind::Log.id(), &states)
                .is_ok()
        );
        assert_eq!(BlockEditor::block_states(&world, at), states);
    }

    // specification/ITEMS.md, What an item is: the item a broken log drops
    // keeps its tree type while it lies on the ground.
    #[test]
    fn an_item_dropped_in_the_made_world_keeps_its_states() {
        let mut world = world();
        let at = world.start_feet().floor().as_ivec3() + IVec3::new(0, 4, 0);
        let states = crate::blocks::state::tree_states("pine");
        let stack = ItemStack::new(WoodKind::Log.id(), 1).with_states(states);
        BlockEditor::drop_item(&mut world, at, stack.clone());
        let lying: Vec<_> = world
            .lying_items()
            .iter()
            .map(|item| item.stack.clone())
            .collect();
        assert_eq!(lying, vec![stack]);
    }

    #[test]
    fn plants_in_the_made_world_hide_nothing_behind_them_and_show_their_picture() {
        // game-mechanics/BLOCKS.md, Blocks: plants: sight passes through
        // grass, high grass and flowers; each shows its own picture.
        let mut world = world();
        let at = world.start_feet().floor().as_ivec3() + IVec3::new(0, 4, 0);
        for (i, plant) in Plant::ALL.into_iter().enumerate() {
            let pos = at + IVec3::new(i as i32, 0, 0);
            assert!(world.set_block(pos, plant.id()).is_ok(), "{plant:?}");
            assert!(DrawnWorld::see_through(&world, pos), "{plant:?}");
            assert!(DrawnWorld::cell(&world, pos).see_through, "{plant:?}");
            let (look, _) = DrawnWorld::face_look(&world, pos, IVec3::X);
            assert_eq!(look.as_deref(), Some(plant.texture()), "{plant:?}");
        }
    }

    // Issue #491: what the player breaks and places changes the made world,
    // which the save stores (`specification/WORLD.md`, Saves).
    // specification/BIOMES.md, Tree types: each tree type looks different.
    // A log and leaves in the made world show the texture of their tree type,
    // and the logs of a grown tree stand upright; the faces behind leaves
    // stay visible.
    #[test]
    fn logs_and_leaves_show_the_texture_of_their_tree_type() {
        use crate::blocks::state::BlockStates;

        let mut world = world();
        let at = world.start_feet().floor().as_ivec3() + IVec3::new(0, 4, 0);
        for (i, tree) in TreeType::ALL.into_iter().enumerate() {
            let log = at + IVec3::new(i as i32, 0, 0);
            let leaf = log + IVec3::Y;
            let Ok(states) = BlockStates::new().with(TREE_TYPE, tree.state_value()) else {
                return;
            };
            assert!(
                world
                    .set_block_with_states(log, WoodKind::Log.id(), &states)
                    .is_ok()
            );
            assert!(
                world
                    .set_block_with_states(leaf, leaves::ID, &states)
                    .is_ok()
            );
            let (top, _) = DrawnWorld::face_look(&world, log, IVec3::Y);
            let (side, along) = DrawnWorld::face_look(&world, log, IVec3::X);
            assert_eq!(top.as_deref(), Some(Log::top_texture(tree)), "{tree:?}");
            assert_eq!(side.as_deref(), Some(Log::side_texture(tree)), "{tree:?}");
            assert_eq!(along, Some(IVec3::Y), "{tree:?}: the bark runs up");
            let (leaf_look, _) = DrawnWorld::face_look(&world, leaf, IVec3::Y);
            assert_eq!(leaf_look.as_deref(), Some(Leaves { tree }.texture()));
            assert!(DrawnWorld::see_through(&world, leaf), "{tree:?} leaves");
            assert!(world.look_follows_states(leaves::ID));
        }
    }

    #[test]
    fn placed_planks_show_the_texture_of_their_tree_type() {
        // specification/ITEMS.md: planks of each tree type look different;
        // a placed planks block keeps its item's tree type.
        use crate::blocks::state::BlockStates;

        let mut world = world();
        let at = world.start_feet().floor().as_ivec3() + IVec3::new(0, 4, 0);
        for (i, tree) in TreeType::ALL.into_iter().enumerate() {
            let place = at + IVec3::new(i as i32, 0, 0);
            let Ok(states) = BlockStates::new().with(TREE_TYPE, tree.state_value()) else {
                return;
            };
            assert!(
                world
                    .set_block_with_states(place, WoodKind::Planks.id(), &states)
                    .is_ok()
            );
            let planks = WoodBlock {
                kind: WoodKind::Planks,
                tree,
            };
            for normal in [IVec3::Y, IVec3::X, IVec3::NEG_Y] {
                let (look, _) = DrawnWorld::face_look(&world, place, normal);
                assert_eq!(look.as_deref(), Some(planks.texture()), "{tree:?} {normal}");
            }
        }
        assert!(world.look_follows_states(WoodKind::Planks.id()));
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
        assert_eq!(BlockEditor::block_states(&world, air), states);
    }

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
        let mut made: Vec<IVec2> = world.made_chunks().collect();
        drawn.sort_by_key(|c| (c.x, c.y));
        made.sort_by_key(|c| (c.x, c.y));
        assert_eq!(drawn, made);
    }

    // Drawing a chunk reads every block of it and the blocks around it:
    // each block is looked up once, not once for each thing drawing needs
    // to know of it (whether it is drawn, its id, whether it is see-through).
    #[test]
    fn drawing_looks_up_a_block_once() {
        use crate::world::block_world::PLACE_LOOKUPS;

        let world = world();
        let ground = world.start_feet().floor().as_ivec3() - IVec3::Y;
        assert!(
            DrawnWorld::is_solid(&world, ground),
            "the start stands on ground"
        );
        PLACE_LOOKUPS.with(|count| count.set(0));
        let cell = DrawnWorld::cell(&world, ground);
        assert!(cell.solid, "the ground is drawn");
        assert_eq!(
            PLACE_LOOKUPS.with(std::cell::Cell::get),
            1,
            "look-ups of the block"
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
            let cell = DrawnWorld::cell(&world, pos);
            let solid = DrawnWorld::is_solid(&world, pos);
            assert_eq!(cell.solid, solid, "drawn at {pos}");
            if solid {
                assert_eq!(cell.id, DrawnWorld::block_id(&world, pos), "id at {pos}");
                assert_eq!(
                    cell.see_through,
                    DrawnWorld::see_through(&world, pos),
                    "see-through at {pos}"
                );
                assert_eq!(
                    cell.level,
                    DrawnWorld::fluid_level(&world, pos),
                    "level at {pos}"
                );
            }
        }
        assert_eq!(
            DrawnWorld::cell(&world, water).level,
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
            let cells = DrawnWorld::cells(&world, min, max);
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
                let alone = DrawnWorld::cell(&world, pos);
                assert_eq!(cell.solid, alone.solid, "drawn at {pos}");
                assert_eq!(cell.id, alone.id, "id at {pos}");
                assert_eq!(cell.see_through, alone.see_through, "see-through at {pos}");
                assert_eq!(cell.level, alone.level, "level at {pos}");
            }
        }
        let at_water = DrawnWorld::cells(&world, water, water);
        assert_eq!(at_water.first().and_then(|cell| cell.level), Some(3));
    }
}

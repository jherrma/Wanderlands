//! The world the player plays in is the made world: the chunks that world
//! generation made from the world's seed around the player, with every block
//! the player broke and placed in them and every block a save put back. The
//! player stands and walks in it, breaks and places its blocks, its sand
//! falls and its water flows, it is drawn chunk by chunk, and it is what a
//! save stores.

use bevy::prelude::*;

use crate::blocks::access::BlockAccess;
use crate::blocks::breaking::{LAVA_ID, WATER_ID, block_face_texture};
use crate::blocks::crop_growth::CropWorld;
use crate::blocks::family::is_see_through;
use crate::blocks::kinds::air::AIR_ID;
use crate::blocks::kinds::bed;
use crate::blocks::kinds::chest::{self, Joined};
use crate::blocks::kinds::crops::{self, Crop, TILLED_DIRT_ID};
use crate::blocks::kinds::door::{self, Door, Half};
use crate::blocks::kinds::fence;
use crate::blocks::kinds::furnace;
use crate::blocks::kinds::leaves::{self, Leaves};
use crate::blocks::kinds::plants::{Plant, placing_replaces};
use crate::blocks::kinds::sapling::SAPLING_ID;
use crate::blocks::kinds::snow;
use crate::blocks::kinds::stairs::{Facing, Stairs};
use crate::blocks::kinds::torch::Mount;
use crate::blocks::kinds::wood::{Log, LogAxis, WoodBlock, WoodKind};
use crate::blocks::leaf_decay::LeafWorld;
use crate::blocks::shape::{Shape, boxes_at, shape_at};
use crate::blocks::soil_water::{SoilWorld, Soils};
use crate::blocks::state::{BlockStates, NO_STATES};
use crate::blocks::state::{FACING, ORIENTATION, TREE_TYPE};
use crate::blocks::tree_type::{TreeType, tree_of};
use crate::creatures::ground::CreatureWorld;
use crate::falling::FallingWorld;
use crate::fire::{self, FIRE_ID, FireWorld};
use crate::fluids::water::{STILL, eye_in_water};
use crate::fluids::{FluidWorld, is_fluid};
use crate::hud::debug_overlay::SurveyedWorld;
use crate::inventory::drops::{ItemWorld, LyingItem};
use crate::items::stack::ItemStack;
use crate::light::BlockLight;
use crate::light::place::{self, PlaceLight};
use crate::light::world::{Cell, LitWorld};
use crate::player::ground::{BlockEditor, Collision, Ground};
use crate::player::movement::{Body, overlaps_block};
use crate::player::pointing::Sight;
use crate::render::clouds::CloudWorld;
use crate::render::flat_world::{DrawnWorld, face_of};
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
    /// replaceable block ([`placing_replaces`]). Returns whether it was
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

/// The clouds over the made world take their shapes from its seed.
impl CloudWorld for MadeWorld {
    fn seed(&self) -> WorldSeed {
        MadeWorld::seed(self)
    }
}

/// The debug overlay tells about the made world.
impl SurveyedWorld for MadeWorld {
    fn seed(&self) -> WorldSeed {
        MadeWorld::seed(self)
    }

    fn tuning(&self) -> Tuning {
        MadeWorld::tuning(self)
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

    fn set_stage(&mut self, pos: IVec3, id: &str, stage: u8) -> bool {
        self.set_block_with_states(pos, id, &crops::stage_states(stage))
            .is_ok()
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
    fn set_wet(&mut self, pos: IVec3, wet: bool) {
        if MadeWorld::block_id(self, pos) == Some(TILLED_DIRT_ID) {
            let states = crops::with_wet(MadeWorld::block_states(self, pos), wet);
            // The place holds this block already, so it can be put there.
            let _ = self.load_block(pos, TILLED_DIRT_ID, &states, None);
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

/// The made world is drawn chunk by chunk: every made chunk, each drawn
/// again when its stamp changes.
/// How many rings of chunks around the chunk a player stands in keep their
/// faces once drawn (issue #676): five by five chunks, the reach of a
/// player's hands and more.
const KEPT_FACES_RING: i64 = 2;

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

impl DrawnWorld for MadeWorld {
    /// The made world has no square of its own; its chunks are drawn.
    fn width(&self) -> i32 {
        0
    }

    /// A torch set on a side of a block, a state of the torch, leans towards
    /// that block.
    fn support_side(&self, pos: IVec3) -> IVec3 {
        self.block_states(pos)
            .get(FACING)
            .and_then(Mount::from_state_value)
            .filter(|mount| matches!(mount, Mount::Side(_)))
            .map_or(IVec3::ZERO, |mount| -mount.face())
    }

    /// A door's panel follows its facing, its hinge and whether it is open,
    /// states of the block.
    fn door(&self, pos: IVec3) -> Option<Door> {
        door::door_at(self, pos)
    }

    /// The near and the far square of a bed are states of the block.
    fn other_half_of_bed(&self, pos: IVec3) -> Option<IVec3> {
        bed::other_half(self, pos)
    }

    /// A fence follows the blocks beside it, stairs their facing, a gate
    /// whether it is open and a chest which half of a large chest it is.
    fn block_boxes(&self, pos: IVec3) -> Vec<(Vec3, Vec3)> {
        boxes_at(self, pos)
    }

    /// Logs, planks, wooden stairs, leaves and saplings show the texture of
    /// their tree type, a state of the block, oak where they are given none; a log shows its rings at
    /// its ends and its bark along it. A furnace shows its front on the side
    /// its facing names, lit while it burns, and a chest its front likewise.
    fn face_look(&self, pos: IVec3, normal: IVec3) -> (Option<String>, Option<IVec3>) {
        let id = self.block_id(pos);
        let states = self.block_states(pos);
        if id == Some(furnace::FURNACE_ID) {
            return (Some(furnace::face_texture(states, normal).to_owned()), None);
        }
        if id == Some(chest::CHEST_ID) {
            return (Some(chest::face_texture(states, normal).to_owned()), None);
        }
        if id == Some(door::ID) {
            let texture = match Door::from_states(states).half {
                Half::Lower => door::LOWER_TEXTURE,
                Half::Upper => door::UPPER_TEXTURE,
            };
            return (Some(texture.to_owned()), None);
        }
        if id.is_some_and(|id| fence::fence(id).is_some()) {
            return (Some(fence::WOOD_TEXTURE.to_owned()), None);
        }
        let tree = tree_of(states);
        match (id, tree) {
            (Some(Stairs::WOODEN_ID), Some(tree)) => {
                let texture = Stairs::Wooden(tree).texture();
                (texture.map(str::to_owned), None)
            }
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
            (Some(id), _) if Crop::from_id(id).is_some() => {
                let look = Crop::from_id(id).map(|crop| crop.texture(crops::stage(states)));
                (look.map(str::to_owned), None)
            }
            (Some(id @ (TILLED_DIRT_ID | SAPLING_ID)), _) => {
                let face = face_of(normal);
                (block_face_texture(id, states, face), None)
            }
            _ => (self.texture(pos, face_of(normal)), None),
        }
    }

    fn look_follows_states(&self, id: &str) -> bool {
        id == WoodKind::Log.id()
            || id == WoodKind::Planks.id()
            || id == Stairs::WOODEN_ID
            || id == leaves::ID
            || id == furnace::FURNACE_ID
            || id == chest::CHEST_ID
            || id == door::ID
            || id == TILLED_DIRT_ID
            || id == SAPLING_ID
            || Crop::from_id(id).is_some()
    }

    /// The tree type and the orientation of the block, the states its look
    /// follows ([`DrawnWorld::face_look`]), each as its place in the list
    /// of its values, with 0 where the block has none; for a furnace, its
    /// facing and whether it is lit; for a chest, its facing and which half of a
    /// large chest it is; for tilled dirt, whether it is wet.
    fn look_state(&self, pos: IVec3) -> u32 {
        let states = self.block_states(pos);
        let place_of = |facing: Facing| {
            Facing::ALL
                .iter()
                .position(|known| *known == facing)
                .map_or(0, |at| at as u32)
        };
        if self.block_id(pos) == Some(furnace::FURNACE_ID) {
            return place_of(furnace::facing(states)) + 4 * u32::from(furnace::is_lit(states));
        }
        if self.block_id(pos) == Some(chest::CHEST_ID) {
            return place_of(chest::facing(states)) + 4 * Joined::from_states(states) as u32;
        }
        // A door's look follows only its half.
        if self.block_id(pos) == Some(door::ID) {
            return u32::from(Door::from_states(states).half == Half::Upper);
        }
        if self.block_id(pos) == Some(TILLED_DIRT_ID) {
            return u32::from(crops::is_wet(states));
        }
        let place = |found: Option<usize>| found.map_or(0, |at| at as u32 + 1);
        let tree = place(
            states
                .get(TREE_TYPE)
                .and_then(TreeType::from_state_value)
                .and_then(|tree| TreeType::ALL.iter().position(|known| *known == tree)),
        );
        let axis = place(
            states
                .get(ORIENTATION)
                .and_then(LogAxis::from_state_value)
                .and_then(|axis| LogAxis::ALL.iter().position(|known| *known == axis)),
        );
        // A crop's growth stage: its own states, which no tree type or
        // orientation shares.
        let stage = Crop::from_id(self.block_id(pos).unwrap_or_default())
            .map_or(0, |_| u32::from(crops::stage(states)));
        tree * 4 + axis + stage * 64
    }

    /// The chunks whose eight neighbours are made too, nearest to a player
    /// first, so the land around the player is drawn first and each chunk
    /// once (issues #498 and #675).
    fn drawn_chunks(&self) -> Vec<IVec2> {
        self.drawable_chunks()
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

    /// The caves under the land are many faces that no eye on the surface
    /// sees (issue #719).
    fn hides_caves(&self) -> bool {
        true
    }

    fn drawn_layout(&self) -> Option<u64> {
        Some(self.layout())
    }

    fn latest_stamp(&self) -> Option<u64> {
        Some(MadeWorld::latest_stamp(self))
    }

    fn restamped_since(&self, stamp: u64) -> Option<Vec<IVec2>> {
        MadeWorld::restamped_since(self, stamp)
    }

    /// Only the chunks near a player keep their faces once drawn (issue
    /// #676): there the player breaks and places blocks and water flows,
    /// and a change draws again only the faces around it. A change farther
    /// out draws its chunk whole.
    fn keeps_faces(&self, chunk: IVec2) -> bool {
        super::streaming::nearness(chunk, self.focus()).0 <= KEPT_FACES_RING
    }

    /// Nothing lies below the lowest level of the world, and no player gets
    /// there (issue #678).
    fn closed_below(&self) -> bool {
        true
    }

    /// The made world draws a face by its block's id alone, apart from logs,
    /// leaves, whose look follows their states
    /// ([`DrawnWorld::look_follows_states`]).
    fn looks_follow_ids(&self) -> bool {
        true
    }

    /// The chunk and the made chunks around it, which hold every block
    /// drawing the chunk reads ([`MadeWorld::copy_around`]): the faces of
    /// the chunks of the view are worked out from it on other cores (issue
    /// #750).
    fn copy_around(&self, chunk: IVec2) -> Option<Self> {
        Some(MadeWorld::copy_around(self, chunk))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::crop_growth::{self, CropGrowth};
    use crate::blocks::kinds::sapling::Sapling;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::blocks::kinds::torch::ID as TORCH_ID;
    use crate::blocks::state::tree_states;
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
    fn plants_in_the_made_world_hide_nothing_behind_them_and_show_their_picture() {
        // game-mechanics/BLOCKS.md, Blocks: plants: sight passes through
        // grass, high grass and flowers; each shows its own picture.
        let mut world = world();
        let at = world.start_feet().floor().as_ivec3() + IVec3::new(0, 4, 0);
        for (i, plant) in Plant::ALL.into_iter().enumerate() {
            let pos = at + IVec3::new(i as i32, 0, 0);
            assert!(world.set_block(pos, plant.id()).is_ok(), "{plant:?}");
            assert!(LitWorld::see_through(&world, pos), "{plant:?}");
            assert!(LitWorld::cell(&world, pos).see_through, "{plant:?}");
            let (look, _) = DrawnWorld::face_look(&world, pos, IVec3::X);
            assert_eq!(look.as_deref(), Some(plant.texture()), "{plant:?}");
        }
    }

    #[test]
    fn a_sapling_shows_the_picture_of_its_tree_type_and_its_shape_is_that_picture() {
        // specification/BLOCKS.md, Trees: Tree type rule: each sapling looks
        // like its tree; specification/CONTROLS.md, Block highlight and
        // crosshair: a sapling is outlined by its own shape.
        let mut world = world();
        let at = world.start_feet().floor().as_ivec3() + IVec3::new(0, 4, 0);
        assert!(world.look_follows_states(SAPLING_ID));
        let mut looks = std::collections::BTreeSet::new();
        for sapling in Sapling::all() {
            let states = tree_states(sapling.tree.state_value());
            assert!(world.set_block_with_states(at, SAPLING_ID, &states).is_ok());
            let picture = sapling.texture().to_owned();
            let (look, _) = DrawnWorld::face_look(&world, at, IVec3::X);
            assert_eq!(look.as_ref(), Some(&picture), "{sapling:?}");
            assert_eq!(Ground::shape(&world, at), Shape::Crossed(picture));
            assert!(LitWorld::see_through(&world, at), "{sapling:?}");
            looks.insert(DrawnWorld::look_state(&world, at));
        }
        assert_eq!(looks.len(), 4, "drawing tells the four apart");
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
        let wait = crop_growth::wait_at(world.seed(), crop);
        let grow = |world: &mut MadeWorld, growth: &mut CropGrowth| {
            for _ in 0..=wait {
                crop_growth::tick(world, growth, 15, None);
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
        let wait = crop_growth::wait_at(world.seed(), crop);
        let grow = |world: &mut MadeWorld, growth: &mut CropGrowth| {
            for _ in 0..=wait {
                crop_growth::tick(world, growth, 15, None);
            }
            crops::stage(world.block_states(crop))
        };
        assert_eq!(grow(&mut world, &mut growth), 0, "a chunk is missing");
        world.make_chunk(IVec2::X);
        assert_eq!(grow(&mut world, &mut growth), 1, "all are there");
    }

    #[test]
    fn a_crop_shows_the_picture_of_its_stage_and_its_shape_is_that_picture() {
        // specification/BLOCKS.md, Crops: a crop is seen to grow;
        // specification/CONTROLS.md, Block highlight and crosshair: a plant is
        // outlined by its own shape, so by the picture it is drawn with.
        let mut world = world();
        let at = world.start_feet().floor().as_ivec3() + IVec3::new(0, 4, 0);
        for crop in Crop::ALL {
            for stage in 0..=crops::GROWN_STAGE {
                let states = crops::stage_states(stage);
                assert!(world.set_block_with_states(at, crop.id(), &states).is_ok());
                let picture = crop.texture(stage).to_owned();
                let (look, _) = DrawnWorld::face_look(&world, at, IVec3::X);
                assert_eq!(look.as_ref(), Some(&picture), "{crop:?} at stage {stage}");
                let shape = Ground::shape(&world, at);
                assert_eq!(shape, Shape::Crossed(picture), "{crop:?} at stage {stage}");
            }
        }
    }

    #[test]
    fn tilled_dirt_looks_wet_once_water_has_soaked_it_and_dry_again_without() {
        // specification/BLOCKS.md, Tilled dirt; game-mechanics/CROPS.md,
        // Crops: water 4 blocks away wets it and water 5 blocks away does
        // not; it turns within 32 seconds, 640 ticks.
        let mut world = world();
        let water = world.start_feet().floor().as_ivec3() + IVec3::new(0, 40, 0);
        let near = water + IVec3::new(4, 0, 0);
        let far = water + IVec3::new(5, 0, 0);
        for soil in [near, far] {
            assert!(world.set_block(soil, TILLED_DIRT_ID).is_ok());
        }
        // The tones as drawn: how bright the top of the block at `at` is.
        let brightness = |world: &MadeWorld, at| {
            let name = DrawnWorld::face_look(world, at, IVec3::Y).0;
            let image =
                crate::assets::lookup::AssetLookup::default().texture(&name.unwrap_or_default());
            let pixels = image.data.unwrap_or_default();
            pixels
                .iter()
                .map(|&channel| u64::from(channel))
                .sum::<u64>()
        };
        let dry = brightness(&world, near);
        let dry_state = DrawnWorld::look_state(&world, near);
        for (fluid, wet) in [(WATER_ID, true), (AIR_ID, false)] {
            assert!(world.set_block(water, fluid).is_ok());
            for _ in 0..640 {
                crate::blocks::soil_water::tick(&mut world);
            }
            assert_eq!(brightness(&world, near) < dry, wet, "darker when wet");
            assert_eq!(
                DrawnWorld::look_state(&world, near) != dry_state,
                wet,
                "drawing tells wet from dry, so it does not share one look"
            );
            assert_eq!(brightness(&world, far), dry, "5 blocks away stays dry");
        }
        assert!(world.look_follows_states(TILLED_DIRT_ID));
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
            assert!(LitWorld::see_through(&world, leaf), "{tree:?} leaves");
            assert!(world.look_follows_states(leaves::ID));
        }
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
    fn a_torch_on_a_side_is_drawn_towards_the_block_it_is_set_against() {
        // game-mechanics/BLOCKS.md, Blocks: the side it is set on is a state
        // of the torch. A torch that faces west is set on the block to its
        // east; one that stands on top of a block leans no way.
        let mut world = world();
        let air = world.start_feet().floor().as_ivec3() + IVec3::Y;
        let put = |world: &mut MadeWorld, facing: &str| {
            let Ok(states) = BlockStates::new().with(FACING, facing) else {
                return;
            };
            assert!(BlockEditor::put_block_with_states(
                world, air, TORCH_ID, &states
            ));
        };
        put(&mut world, "west");
        assert_eq!(DrawnWorld::support_side(&world, air), IVec3::X);
        BlockAccess::remove_block(&mut world, air);
        put(&mut world, "up");
        assert_eq!(DrawnWorld::support_side(&world, air), IVec3::ZERO);
    }

    /// A furnace placed as [`placed_by`] places a block.
    fn furnace_placed_by(world: &mut MadeWorld, toward_player: IVec3, yaw: f32) -> IVec3 {
        placed_by(world, furnace::FURNACE_ID, toward_player, yaw)
    }

    /// A block of the kind `id` placed by a player standing three blocks from
    /// it along `toward_player` and looking at it, with its view turned by
    /// `yaw`, in the air above the start.
    fn placed_by(world: &mut MadeWorld, id: &str, toward_player: IVec3, yaw: f32) -> IVec3 {
        let at = world.start_feet().floor().as_ivec3() + IVec3::new(0, 4, 0);
        let feet = (at + toward_player * 3).as_vec3() + Vec3::new(0.5, 0.0, 0.5);
        let body = crate::player::movement::Body::at(feet, yaw);
        let states = crate::player::placing::placed_states(
            id,
            &BlockStates::new(),
            &body,
            at,
            at - IVec3::Y,
        );
        assert!(states.is_some(), "{id} can be placed");
        let states = states.unwrap_or_default();
        assert_eq!(world.set_block_with_states(at, id, &states), Ok(()));
        at
    }

    const UPRIGHT: [IVec3; 4] = [IVec3::NEG_Z, IVec3::X, IVec3::Z, IVec3::NEG_X];

    #[test]
    fn a_placed_furnace_shows_its_front_toward_the_player_who_placed_it() {
        // specification/BLOCKS.md, Furnace: a placed furnace has a front, on
        // the side that faces the player who placed it; its other sides, top
        // and bottom are not the front. It does not burn yet, so the opening
        // is dark. Yaw 0 looks along -Z and a positive turn is to the left
        // (player::Body::yaw), so each player looks at the furnace.
        use std::f32::consts::{FRAC_PI_2, PI};
        for (toward_player, yaw) in [
            (IVec3::Z, 0.0),
            (IVec3::X, FRAC_PI_2),
            (IVec3::NEG_Z, PI),
            (IVec3::NEG_X, -FRAC_PI_2),
        ] {
            let mut world = world();
            let at = furnace_placed_by(&mut world, toward_player, yaw);
            let look = |normal| DrawnWorld::face_look(&world, at, normal).0;
            assert_eq!(
                look(toward_player).as_deref(),
                Some(furnace::FRONT_TEXTURE),
                "the face toward the player at {toward_player} is the dark front"
            );
            for normal in UPRIGHT.into_iter().chain([IVec3::Y, IVec3::NEG_Y]) {
                if normal == toward_player {
                    continue;
                }
                let shown = look(normal);
                assert!(
                    shown.is_some()
                        && shown.as_deref() != Some(furnace::FRONT_TEXTURE)
                        && shown.as_deref() != Some(furnace::FRONT_LIT_TEXTURE),
                    "player at {toward_player}: the face {normal} is no front but {shown:?}"
                );
            }
        }
    }

    #[test]
    fn a_placed_chest_shows_its_front_toward_the_player_who_placed_it() {
        // specification/BLOCKS.md, Chest: its front, with the latch, faces the
        // player who places it. The views are those of the furnace test above.
        use std::f32::consts::{FRAC_PI_2, PI};
        let mut looks = Vec::new();
        for (toward_player, yaw) in [
            (IVec3::Z, 0.0),
            (IVec3::X, FRAC_PI_2),
            (IVec3::NEG_Z, PI),
            (IVec3::NEG_X, -FRAC_PI_2),
        ] {
            let mut world = world();
            let at = placed_by(&mut world, chest::CHEST_ID, toward_player, yaw);
            for normal in UPRIGHT.into_iter().chain([IVec3::Y, IVec3::NEG_Y]) {
                let shown = DrawnWorld::face_look(&world, at, normal).0;
                assert!(shown.is_some(), "the face {normal} has a look");
                assert_eq!(
                    shown.as_deref() == Some(chest::FRONT_TEXTURE),
                    normal == toward_player,
                    "player at {toward_player}, the face {normal}: {shown:?}"
                );
            }
            let look = DrawnWorld::look_state(&world, at);
            assert!(
                !looks.contains(&look),
                "drawing tells the four facings apart"
            );
            looks.push(look);
        }
    }

    #[test]
    fn a_large_chest_shows_one_front_over_both_halves() {
        // specification/BLOCKS.md, Chest: a large chest is shown as one long
        // box. The top face shows the east at the left edge of its picture and
        // the south at its upper edge, so its pictures are named by the end.
        use std::f32::consts::{FRAC_PI_2, PI};
        let mut looks = Vec::new();
        for (toward_player, yaw, right, tops) in [
            (
                IVec3::Z,
                0.0,
                IVec3::X,
                [chest::TOP_WEST_TEXTURE, chest::TOP_EAST_TEXTURE],
            ),
            (
                IVec3::X,
                FRAC_PI_2,
                IVec3::NEG_Z,
                [chest::TOP_SOUTH_TEXTURE, chest::TOP_NORTH_TEXTURE],
            ),
            (
                IVec3::NEG_Z,
                PI,
                IVec3::NEG_X,
                [chest::TOP_EAST_TEXTURE, chest::TOP_WEST_TEXTURE],
            ),
            (
                IVec3::NEG_X,
                -FRAC_PI_2,
                IVec3::Z,
                [chest::TOP_NORTH_TEXTURE, chest::TOP_SOUTH_TEXTURE],
            ),
        ] {
            let mut world = world();
            let left = placed_by(&mut world, chest::CHEST_ID, toward_player, yaw);
            let states = BlockAccess::block_states(&world, left);
            let single = DrawnWorld::look_state(&world, left);
            let set = world.set_block_with_states(left + right, chest::CHEST_ID, &states);
            assert_eq!(set, Ok(()));
            chest::join_placed(&mut world, left + right);
            let halves = [
                (left, chest::FRONT_LEFT_TEXTURE, chest::BACK_RIGHT_TEXTURE),
                (
                    left + right,
                    chest::FRONT_RIGHT_TEXTURE,
                    chest::BACK_LEFT_TEXTURE,
                ),
            ];
            looks.push(single);
            for ((at, front, back), top) in halves.into_iter().zip(tops) {
                let look = |normal| DrawnWorld::face_look(&world, at, normal).0;
                for (normal, wanted) in [
                    (toward_player, front),
                    (-toward_player, back),
                    (IVec3::Y, top),
                    (IVec3::NEG_Y, chest::BOTTOM_TEXTURE),
                    (right, chest::SIDE_TEXTURE),
                    (-right, chest::SIDE_TEXTURE),
                ] {
                    assert_eq!(
                        look(normal).as_deref(),
                        Some(wanted),
                        "player at {toward_player}, {at}, the face {normal}"
                    );
                }
                looks.push(DrawnWorld::look_state(&world, at));
            }
        }
        let count = looks.len();
        looks.sort_unstable();
        looks.dedup();
        assert_eq!(looks.len(), count, "drawing tells all of them apart");
    }

    #[test]
    fn a_burning_furnace_shows_its_front_lit_and_a_cold_one_dark() {
        // specification/BLOCKS.md, Furnace: while it burns, its front looks
        // lit; while it does not burn, the opening is dark. Burning is its
        // state lit (game-mechanics/BLOCKS.md, Blocks: ids and states).
        let mut world = world();
        let at = furnace_placed_by(&mut world, IVec3::X, std::f32::consts::FRAC_PI_2);
        let cold = BlockAccess::block_states(&world, at);
        let cold_look = DrawnWorld::look_state(&world, at);
        assert!(BlockEditor::set_block_states(
            &mut world,
            at,
            &furnace::with_lit(&cold, true)
        ));
        assert_eq!(
            DrawnWorld::face_look(&world, at, IVec3::X).0.as_deref(),
            Some(furnace::FRONT_LIT_TEXTURE),
            "lit front"
        );
        assert_ne!(
            DrawnWorld::look_state(&world, at),
            cold_look,
            "drawing tells a lit furnace from a cold one, so it is drawn anew"
        );
        assert!(BlockEditor::set_block_states(
            &mut world,
            at,
            &furnace::with_lit(&cold, false)
        ));
        assert_eq!(
            DrawnWorld::face_look(&world, at, IVec3::X).0.as_deref(),
            Some(furnace::FRONT_TEXTURE),
            "dark front again"
        );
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
        use crate::fluids::lava::{Lava, LavaRules};
        use crate::fluids::{tick, water::Water};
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
                tick(world, &mut lava, &mut water, LavaRules::SURFACE);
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

    // The made world is drawn chunk by chunk: every made chunk whose eight
    // neighbours are made too (issue #675).
    #[test]
    fn every_made_chunk_with_its_neighbours_made_is_drawn() {
        let world = world();
        let mut drawn = DrawnWorld::drawn_chunks(&world);
        let mut wanted: Vec<IVec2> = world
            .made_chunks()
            .filter(|chunk| {
                (-1..=1).all(|dz| (-1..=1).all(|dx| world.is_made(*chunk + IVec2::new(dx, dz))))
            })
            .collect();
        drawn.sort_by_key(|c| (c.x, c.y));
        wanted.sort_by_key(|c| (c.x, c.y));
        assert!(!wanted.is_empty(), "a new world shows land");
        assert_eq!(drawn, wanted);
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
        app.add_message::<crate::sound::play::PlayerSound>();
        app.insert_resource(Inventory::default());
        app.world_mut()
            .spawn(Body::at(feet.as_vec3() + Vec3::new(0.5, 0.0, 0.5), 0.0));
        assert!(
            app.world_mut()
                .run_system_once(tick_items::<MadeWorld>)
                .is_ok()
        );
        let lying = app.world().resource::<MadeWorld>().lying_items();
        let lying = lying.iter().map(|item| item.stack.clone()).collect();
        let picked = app.world().resource::<Inventory>().item_in_hand().cloned();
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
        use crate::fluids::lava::{Lava, LavaRules};
        use crate::fluids::tick;
        use crate::fluids::water::Water;
        use crate::inventory::drops::tick_items;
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
            tick(&mut world, &mut lava, &mut water, LavaRules::SURFACE);
        }
        BlockAccess::drop_item(
            &mut world,
            start + IVec3::X,
            ItemStack::new("wanderlands:item:sand", 4),
        );
        let from = world.items()[0].position;
        let mut app = App::new();
        app.insert_resource(world);
        app.add_message::<crate::sound::play::PlayerSound>();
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

    #[test]
    fn blocks_built_of_boxes_are_drawn_in_their_own_shape_and_look() {
        // game-mechanics/BLOCKS.md, Blocks: shapes; specification/BLOCKS.md,
        // Stairs and Fence: a stair looks like the planks of its tree type,
        // a fence like oak. The faces of a block lie on its shape, and the
        // ground around a fence's post shows.
        use crate::render::flat_world::drawn_corners;
        let oak = "wanderlands:block/oak_planks";
        let birch = "wanderlands:block/birch_planks";
        let mut world = world();
        let ground = world.start_feet().floor().as_ivec3() + IVec3::new(0, 4, 0);
        let at = ground + IVec3::Y;
        assert!(BlockAccess::put_block(&mut world, ground, STONE_ID));
        for (id, states, texture) in [
            (fence::FENCE_ID, BlockStates::new(), oak),
            (
                Stairs::WOODEN_ID,
                crate::blocks::state::tree_states("birch"),
                birch,
            ),
        ] {
            BlockAccess::remove_block(&mut world, at);
            assert!(BlockEditor::put_block_with_states(
                &mut world, at, id, &states
            ));
            let drawn = drawn_corners(&world, at);
            assert!(!drawn.is_empty(), "{id} is drawn");
            let boxes = boxes_at(&world, at);
            for (look, corner) in drawn {
                assert_eq!(look.as_deref(), Some(texture), "{id}");
                let inside = corner - at.as_vec3();
                assert!(
                    boxes.iter().any(|(low, high)| {
                        inside.cmpge(*low).all() && inside.cmple(*high).all()
                    }),
                    "{id}: a corner at {inside}, off its shape"
                );
            }
            let top = drawn_corners(&world, ground)
                .into_iter()
                .filter(|(_, corner)| corner.y == at.y as f32);
            assert!(top.count() > 8, "the top of the ground under {id} shows");
        }
    }
}

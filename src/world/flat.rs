//! A flat, predefined test world made of one block kind, built for the tests
//! only. It is no longer played: a new world is made by world generation
//! (`streaming.rs`, `played.rs`); the tests of the player, falling and fluids
//! still stand in it until they move to the played world.
//!
//! One block is a cube of 1 m (`specification/WORLD.md`, Scale); block
//! positions are integer levels, with level 0 at the bottom of the world
//! (`game-mechanics/WORLD.md`, World height).

use std::collections::BTreeSet;

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::blocks::access::BlockAccess;
use crate::blocks::breaking::{LAVA_ID, WATER_ID};
use crate::blocks::def::GRASS_BLOCK_ID;
use crate::blocks::kinds::plants::{Plant, placing_replaces};
use crate::blocks::shape::{Shape, shape_at};
use crate::falling::FallingWorld;
use crate::fluids::water::{STILL, eye_in_water};
use crate::fluids::{FluidWorld, is_fluid};
use crate::items::stack::ItemStack;
use crate::light::world::LitWorld;
use crate::player::ground::{BlockEditor, Collision, Ground};
use crate::player::pointing::Sight;
use crate::render::flat_world::DrawnWorld;

use super::block_kinds::collision_of;
use super::block_world::{CHUNK_WIDTH, HIGHEST_LEVEL, LOWEST_LEVEL};
use super::registry::{AIR, BlockKind, BlockRegistry};

/// The usual surface height, level 64 (`game-mechanics/WORLD.md`, World height).
const SURFACE_LEVEL: i32 = 64;

/// How many chunks wide the shown square of the test world is. Placeholder:
/// no spec sets it; the view distance in the spec is not used by this sample.
const SHOWN_CHUNKS: i32 = 4;

/// The block kinds of the shown test world: air and the grass block, id
/// `wanderlands:block:grass_block` (`game-mechanics/BLOCKS.md`).
pub fn shown_registry() -> BlockRegistry {
    let mut registry = BlockRegistry::new();
    // The grass block is a valid, new id, so adding it cannot fail; if it
    // ever did, the registry still holds air.
    let _ = registry.register(GRASS_BLOCK_ID);
    registry
}

/// A flat world: every position from level 0 up to and including `surface`
/// holds one block kind, every position above it is air.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlatWorld {
    /// The highest level that holds a block.
    pub surface: i32,
    /// The block kind the world is made of, as its registry names it.
    pub block: BlockKind,
}

impl FlatWorld {
    /// The block at a position. Below level 0 there is no world, so air.
    pub fn block_at(&self, pos: IVec3) -> BlockKind {
        if (0..=self.surface).contains(&pos.y) {
            self.block
        } else {
            AIR
        }
    }
}

/// The shown square of the flat world, with the blocks the player broke and
/// placed in it: the blocks that are drawn, and the only blocks that stop the
/// player. Beyond its edges there is nothing, and a player who walks off
/// falls.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct ShownWorld {
    pub world: FlatWorld,
    /// The square covers columns 0 to `width - 1` in both directions.
    pub width: i32,
    /// The kinds the square holds: those of `shown_registry` and every kind
    /// placed since.
    registry: BlockRegistry,
    /// The places the player changed, with the kind each holds now.
    changed: HashMap<IVec3, BlockKind>,
    /// The places changed since falling last looked, as (x, y, z), so that
    /// falling blocks start only where something changed.
    touched: BTreeSet<(i32, i32, i32)>,
    /// The fluid level of each place that holds a fluid with a level.
    levels: HashMap<IVec3, u8>,
    /// The places changed since the fluids last looked, as (x, y, z), so
    /// that fluids move only where something changed.
    fluid_touched: BTreeSet<(i32, i32, i32)>,
    /// The items lying in the square, each with its place and count: what
    /// water swept away and the blocks the player broke dropped. They are
    /// not drawn yet.
    items: Vec<(IVec3, String, u32)>,
    /// How many changes the square has had.
    revision: u64,
    /// The drawing stamp of each chunk a change touched: the revision of
    /// the last change that touched it (issue #492).
    stamps: HashMap<IVec2, u64>,
}

impl Default for ShownWorld {
    fn default() -> Self {
        let registry = shown_registry();
        Self {
            world: FlatWorld {
                surface: SURFACE_LEVEL,
                block: registry.kind(GRASS_BLOCK_ID).unwrap_or(AIR),
            },
            width: CHUNK_WIDTH * SHOWN_CHUNKS,
            registry,
            changed: HashMap::new(),
            touched: BTreeSet::new(),
            levels: HashMap::new(),
            fluid_touched: BTreeSet::new(),
            items: Vec::new(),
            revision: 0,
            stamps: HashMap::new(),
        }
    }
}

impl ShownWorld {
    /// Whether a place is inside the shown square and the world height.
    fn holds(&self, pos: IVec3) -> bool {
        (0..self.width).contains(&pos.x)
            && (0..self.width).contains(&pos.z)
            && (LOWEST_LEVEL..=HIGHEST_LEVEL).contains(&pos.y)
    }

    /// The kind at a place; air outside the square.
    fn kind_at(&self, pos: IVec3) -> BlockKind {
        if !self.holds(pos) {
            return AIR;
        }
        if self.changed.is_empty() {
            return self.world.block_at(pos);
        }
        self.changed
            .get(&pos)
            .copied()
            .unwrap_or_else(|| self.world.block_at(pos))
    }

    /// The full id of the block at a place; `None` for air.
    pub fn block_id(&self, pos: IVec3) -> Option<&str> {
        let kind = self.kind_at(pos);
        (kind != AIR).then(|| self.registry.id(kind)).flatten()
    }

    /// Whether the block at a position is drawn and stops the player.
    pub fn is_solid(&self, pos: IVec3) -> bool {
        self.kind_at(pos) != AIR
    }

    /// The highest level that holds a block.
    pub fn highest_level(&self) -> i32 {
        self.changed
            .iter()
            .filter(|(_, kind)| **kind != AIR)
            .map(|(pos, _)| pos.y)
            .fold(self.world.surface, i32::max)
    }

    /// Takes the block at a place away, leaving air. Returns whether there
    /// was a block.
    pub fn remove_block(&mut self, pos: IVec3) -> bool {
        if self.kind_at(pos) == AIR {
            return false;
        }
        self.set(pos, AIR, None);
        true
    }

    /// Whether the block at a place is water, still or flowing.
    fn is_water(&self, pos: IVec3) -> bool {
        self.block_id(pos) == Some(WATER_ID)
    }

    /// Puts the block `id` at a place inside the square that holds air,
    /// water or a replaceable plant; the block takes the place of the water
    /// (`specification/FLUIDS.md`, The player and water) or of the plant
    /// (`game-mechanics/BLOCKS.md`, Blocks: plants). Returns whether it was
    /// put there.
    pub fn put_block(&mut self, pos: IVec3, id: &str) -> bool {
        let free = self.kind_at(pos) == AIR
            || self.is_water(pos)
            || self.block_id(pos).is_some_and(placing_replaces);
        if !self.holds(pos) || !free {
            return false;
        }
        let Some(kind) = self.kind_of(id) else {
            return false;
        };
        self.set(pos, kind, None);
        true
    }

    /// Puts the block `id` (`None` for air) at a place inside the square,
    /// whatever was there, with the fluid level `level`. Returns whether it
    /// was put there.
    pub fn replace(&mut self, pos: IVec3, id: Option<&str>, level: Option<u8>) -> bool {
        if !self.holds(pos) {
            return false;
        }
        let kind = match id {
            Some(id) => match self.kind_of(id) {
                Some(kind) => kind,
                None => return false,
            },
            None => AIR,
        };
        self.set(pos, kind, level);
        true
    }

    /// The items lying in the square, each with its place and count.
    pub fn items(&self) -> &[(IVec3, String, u32)] {
        &self.items
    }

    /// The fluid level of the block at a place, if it holds a fluid.
    pub fn fluid_level(&self, pos: IVec3) -> Option<u8> {
        self.levels.get(&pos).copied()
    }

    /// The kind of `id`, added to the square's kinds if it is new; `None`
    /// for an id that cannot be added.
    fn kind_of(&mut self, id: &str) -> Option<BlockKind> {
        match self.registry.kind(id) {
            Some(kind) => Some(kind),
            None => self.registry.register(id).ok(),
        }
    }

    /// Sets a place inside the square to `kind` with the fluid level
    /// `level`, and marks it changed.
    fn set(&mut self, pos: IVec3, kind: BlockKind, level: Option<u8>) {
        self.changed.insert(pos, kind);
        match level {
            Some(level) => self.levels.insert(pos, level),
            None => self.levels.remove(&pos),
        };
        self.touched.insert(pos.into());
        self.fluid_touched.insert(pos.into());
        self.revision += 1;
        // The faces of a block depend on the blocks of its own column and of
        // the eight around it (shared faces, the corners of water), so a
        // change touches the chunks of those columns.
        for dx in -1..=1 {
            for dz in -1..=1 {
                let column = IVec2::new(pos.x + dx, pos.z + dz);
                self.stamps
                    .insert(column.div_euclid(IVec2::splat(CHUNK_WIDTH)), self.revision);
            }
        }
    }

    /// Where the player starts: the feet in the middle of the square, on the
    /// top face of its surface.
    pub fn start_feet(&self) -> Vec3 {
        let middle = self.width as f32 / 2.0;
        Vec3::new(middle, (self.world.surface + 1) as f32, middle)
    }
}

/// The player stands in the shown square.
impl Ground for ShownWorld {
    fn is_solid(&self, pos: IVec3) -> bool {
        ShownWorld::is_solid(self, pos)
    }

    fn collision(&self, pos: IVec3) -> Collision {
        ShownWorld::block_id(self, pos).map_or(Collision::Passable, collision_of)
    }

    fn sight(&self, pos: IVec3) -> Sight {
        if self.is_water(pos) {
            Sight::Water
        } else if self.is_solid(pos) {
            Sight::Block
        } else {
            Sight::Empty
        }
    }

    fn water_level(&self, pos: IVec3) -> Option<u8> {
        self.is_water(pos)
            .then(|| self.fluid_level(pos).unwrap_or(STILL))
    }

    fn lava_level(&self, pos: IVec3) -> Option<u8> {
        (ShownWorld::block_id(self, pos) == Some(LAVA_ID))
            .then(|| self.fluid_level(pos).unwrap_or(STILL))
    }

    fn is_still_fluid(&self, pos: IVec3) -> bool {
        ShownWorld::block_id(self, pos).is_some_and(is_fluid)
            && ShownWorld::fluid_level(self, pos).is_none_or(|level| level == STILL)
    }

    fn eye_in_water(&self, eye: Vec3) -> bool {
        eye_in_water(|at| self.water(at), eye)
    }

    fn start_feet(&self) -> Vec3 {
        ShownWorld::start_feet(self)
    }

    fn shape(&self, pos: IVec3) -> Shape {
        shape_at(self, pos)
    }
}

/// Every area that works in the shown square reads, takes away and puts its
/// blocks the same way.
impl BlockAccess for ShownWorld {
    fn block_id(&self, pos: IVec3) -> Option<&str> {
        ShownWorld::block_id(self, pos)
    }

    fn holds(&self, pos: IVec3) -> bool {
        ShownWorld::holds(self, pos)
    }

    fn remove_block(&mut self, pos: IVec3) -> bool {
        ShownWorld::remove_block(self, pos)
    }

    fn put_block(&mut self, pos: IVec3, id: &str) -> bool {
        ShownWorld::put_block(self, pos, id)
    }

    fn drop_item(&mut self, pos: IVec3, stack: ItemStack) {
        self.items.push((pos, stack.id, stack.count));
    }
}

/// The player breaks and places the blocks of the shown square.
impl BlockEditor for ShownWorld {}

/// Sand and gravel fall in the shown square.
impl FallingWorld for ShownWorld {
    fn has_changed(&self) -> bool {
        !self.touched.is_empty()
    }

    fn take_changed(&mut self) -> Vec<IVec3> {
        std::mem::take(&mut self.touched)
            .into_iter()
            .map(IVec3::from)
            .collect()
    }
}

/// Water and lava flow in the shown square.
impl FluidWorld for ShownWorld {
    fn fluid_level(&self, pos: IVec3) -> Option<u8> {
        ShownWorld::fluid_level(self, pos)
    }

    fn replace(&mut self, pos: IVec3, id: Option<&str>, level: Option<u8>) -> bool {
        ShownWorld::replace(self, pos, id, level)
    }

    fn lava_places(&self) -> Vec<IVec3> {
        let places = self.levels.keys().copied();
        places
            .filter(|&pos| ShownWorld::block_id(self, pos) == Some(LAVA_ID))
            .collect()
    }

    fn take_fluid_changes(&mut self) -> Vec<IVec3> {
        std::mem::take(&mut self.fluid_touched)
            .into_iter()
            .map(IVec3::from)
            .collect()
    }
}

impl LitWorld for ShownWorld {
    fn is_solid(&self, pos: IVec3) -> bool {
        ShownWorld::is_solid(self, pos)
    }

    fn highest_level(&self) -> i32 {
        ShownWorld::highest_level(self)
    }

    fn block_id(&self, pos: IVec3) -> Option<&str> {
        ShownWorld::block_id(self, pos)
    }

    fn fluid_level(&self, pos: IVec3) -> Option<u8> {
        ShownWorld::fluid_level(self, pos)
    }

    /// Water and plants (`game-mechanics/BLOCKS.md`, Blocks: plants).
    fn see_through(&self, pos: IVec3) -> bool {
        self.is_water(pos)
            || ShownWorld::block_id(self, pos).is_some_and(|id| Plant::from_id(id).is_some())
    }
}

/// The shown square is what is drawn.
impl DrawnWorld for ShownWorld {
    fn width(&self) -> i32 {
        self.width
    }

    /// A chunk is drawn again after a change that touched it.
    fn chunk_stamp(&self, chunk: IVec2) -> u64 {
        self.stamps.get(&chunk).copied().unwrap_or(0)
    }

    fn same_kind(&self, a: IVec3, b: IVec3) -> bool {
        self.kind_at(a) == self.kind_at(b)
    }
}

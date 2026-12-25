//! A world as its light reads it. What draws a world reads its blocks the same
//! way and asks for more.

use bevy::prelude::*;

use crate::blocks::breaking::WATER_ID;
use crate::blocks::state::NO_STATES;

/// The blocks of a world, as working out its light needs them. The light area
/// does not know which world that is: the world area implements this for the
/// world it shows.
pub trait LitWorld {
    /// Whether the block at `pos` is drawn.
    fn is_solid(&self, pos: IVec3) -> bool;
    /// The highest level that holds a block.
    fn highest_level(&self) -> i32;
    /// A level at or below the lowest block. By default the bottom of the
    /// world.
    fn lowest_level(&self) -> i32 {
        0
    }
    /// The full id of the block at `pos`; `None` for air.
    fn block_id(&self, pos: IVec3) -> Option<&str>;
    /// Whether the faces behind the block at `pos` stay visible, as behind
    /// water and leaves. By default no block can be seen through.
    fn see_through(&self, _pos: IVec3) -> bool {
        false
    }
    /// The fluid level of the block at `pos`, if it holds a fluid with a
    /// level: 0 for still water or lava, more for flowing. By default no
    /// block has one.
    fn fluid_level(&self, _pos: IVec3) -> Option<u8> {
        None
    }
    /// The light level the block at `pos` gives (`game-mechanics/LIGHT.md`,
    /// Light sources). By default the light of its kind
    /// ([`super::given`]) without states, so a furnace, whose light
    /// follows its state, gives none.
    fn light_given(&self, pos: IVec3) -> u8 {
        self.block_id(pos)
            .map_or(0, |id| super::given(id, &NO_STATES))
    }
    /// Whether light passes through the block at `pos`
    /// ([`super::lets_light_through`]). By default as its kind does without states,
    /// so snow, whose layers are a state, lets it pass.
    fn lets_light_through(&self, pos: IVec3) -> bool {
        self.block_id(pos)
            .is_none_or(|id| super::lets_light_through(id, &NO_STATES))
    }
    /// How high the top of the block at `pos` is, in blocks, for snow,
    /// which is as high as its layers. By default a full block high.
    fn top_height(&self, _pos: IVec3) -> f32 {
        1.0
    }
    /// A level at or above the highest block of `chunk`. By default the
    /// highest level of the whole world.
    fn chunk_highest(&self, _chunk: IVec2) -> i32 {
        self.highest_level()
    }
    /// What there is at `pos`, all at once. By default
    /// each part is asked of the methods above; a world can answer with one
    /// look-up, since drawing a chunk reads every block of it (issue #492).
    fn cell(&self, pos: IVec3) -> Cell<'_> {
        if !self.is_solid(pos) {
            return Cell::default();
        }
        Cell {
            solid: true,
            id: self.block_id(pos),
            see_through: self.see_through(pos),
            level: self.fluid_level(pos),
        }
    }
    /// Gives `each` every block of the box from `min`
    /// to `max`, both included, x fastest, then z, then y: for each block
    /// what [`LitWorld::cell`] tells of it. By default each block is asked
    /// of [`LitWorld::cell`]; a world can read the blocks a chunk at a
    /// time, since drawing a chunk reads every block of it and of a rim
    /// around it.
    fn each_cell<'s>(&'s self, min: IVec3, max: IVec3, mut each: impl FnMut(Cell<'s>)) {
        for y in min.y..=max.y {
            for z in min.z..=max.z {
                for x in min.x..=max.x {
                    each(self.cell(IVec3::new(x, y, z)));
                }
            }
        }
    }
    /// The water at `pos`, as its fluid level; `None` where there is none.
    fn water(&self, pos: IVec3) -> Option<Option<u8>> {
        let cell = self.cell(pos);
        (cell.id == Some(WATER_ID)).then_some(cell.level)
    }
}

/// One block as [`LitWorld::cell`] tells it: whether there is one, its id,
/// whether it can be seen through and its fluid level.
#[derive(Clone, Copy, Default)]
pub struct Cell<'a> {
    /// Whether the block is drawn; air is not.
    pub solid: bool,
    /// The block's full id; `None` for air.
    pub id: Option<&'a str>,
    /// Whether the faces behind the block stay visible.
    pub see_through: bool,
    /// The block's fluid level, if it holds a fluid with a level.
    pub level: Option<u8>,
}

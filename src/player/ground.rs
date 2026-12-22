//! What the player needs of the world it stands in. The player area does not
//! know which world that is: the world area implements this for the world it
//! shows and adds the player's systems for it (`GroundPlugin`,
//! `BlockEditingPlugin`). [`Collision`] is the shape of a block as the
//! player's body meets it.

use crate::blocks::access::BlockAccess;
use bevy::ecs::component::Mutable;
use bevy::prelude::*;

use crate::blocks::kinds::torch::Mount;
use crate::blocks::state::BlockStates;
use crate::player::pointing::Sight;

/// What the square of one block holds for the player's body to bump into
/// (`specification/BLOCKS.md`, Shape and collision): a block blocks the space
/// its collision fills, whatever its look.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Collision {
    /// Nothing stops the player, as in air or an open fence gate.
    Passable,
    /// A box over the whole square, from its bottom up to `height` blocks:
    /// 1 for a full block, more for a fence (`game-mechanics/BLOCKS.md`,
    /// Blocks: shapes). A height that is not above 0 is passable.
    Box { height: f32 },
    /// A stair, which the player walks up without jumping
    /// (`specification/CONTROLS.md`, Movement). The game spec does not give
    /// the step's size, so for the body it fills its square, one block high.
    Stairs,
    /// A box within the square, from its lowest corner `low` to its highest
    /// `high`, each counted from the square's lowest corner in blocks: the
    /// thin panel of a wooden door (`game-mechanics/BLOCKS.md`, Blocks:
    /// shapes). A box with no room inside it is passable.
    Part { low: Vec3, high: Vec3 },
}

impl Collision {
    /// A block that fills its whole square.
    pub const FULL: Collision = Collision::Box { height: 1.0 };

    /// A box `height` blocks high over the whole square; passable for a
    /// height of 0, as an open fence gate has.
    pub fn of_height(height: f32) -> Collision {
        if height > 0.0 {
            Collision::Box { height }
        } else {
            Collision::Passable
        }
    }
}

/// The world the player stands in, as the player sees it.
pub trait Ground: Resource {
    /// Whether the block at `pos` stops the player and the line of pointing.
    fn is_solid(&self, pos: IVec3) -> bool;
    /// What the block at `pos` holds for the player's body to bump into. A
    /// world that knows no shapes gives a full block for every solid block.
    fn collision(&self, pos: IVec3) -> Collision {
        if self.is_solid(pos) {
            Collision::FULL
        } else {
            Collision::Passable
        }
    }
    /// What the block at `pos` does to the line of pointing: a solid block
    /// stops it, air lets it pass. A world with water says where the line
    /// passes through water to the block behind.
    fn sight(&self, pos: IVec3) -> Sight {
        if self.is_solid(pos) {
            Sight::Block
        } else {
            Sight::Empty
        }
    }
    /// Whether the block at `pos` holds water, which the player swims in
    /// (`specification/FLUIDS.md`, The player and water). By default, where
    /// the line of pointing passes through water.
    fn is_water(&self, pos: IVec3) -> bool {
        self.sight(pos) == Sight::Water
    }
    /// The level of the water in the block at `pos`
    /// (`game-mechanics/FLUIDS.md`, Water), `None` where it holds no water.
    /// A world that keeps no levels has only still water.
    fn water_level(&self, pos: IVec3) -> Option<u8> {
        self.is_water(pos).then_some(crate::fluids::water::STILL)
    }
    /// Whether an eye at `eye` is under water (`specification/FLUIDS.md`,
    /// Air under water). A world with no water has none, which is the
    /// default.
    fn eye_in_water(&self, _eye: Vec3) -> bool {
        false
    }
    /// Where the player's feet are when the player enters the world.
    fn start_feet(&self) -> Vec3;
    /// Where the torch at `pos` is set, when the block there is a torch: the
    /// block highlight follows the torch's own shape
    /// (`specification/CONTROLS.md`). A world that knows no torches has
    /// none, which is the default.
    fn torch_mount(&self, _pos: IVec3) -> Option<Mount> {
        None
    }
    /// The box, in the world, of the panel of the door one of whose blocks
    /// is at `pos`, when that block is a wooden door: the block highlight
    /// follows the panel (`game-mechanics/BLOCKS.md`, Blocks: shapes). A
    /// world that knows no doors has none, which is the default.
    fn door_panel(&self, _pos: IVec3) -> Option<(Vec3, Vec3)> {
        None
    }
}

/// The world as the player changes it, by breaking and placing blocks. The
/// rules of breaking and placing are the player's; the world only holds the
/// blocks.
pub trait BlockEditor: Ground + BlockAccess + Resource<Mutability = Mutable> {
    /// Puts the block `id` in the states `states` at `pos`, as
    /// [`BlockAccess::put_block`] does: a placed block keeps the states of
    /// its item, such as planks their tree type. A world that keeps no
    /// states puts the block without them.
    fn put_block_with_states(&mut self, pos: IVec3, id: &str, _states: &BlockStates) -> bool {
        self.put_block(pos, id)
    }

    /// Gives the block at `pos` the states `states` and keeps its kind, as
    /// a furnace that starts or stops burning does. Returns whether there
    /// was a block to change. A world that keeps no states changes nothing.
    fn set_block_states(&mut self, _pos: IVec3, _states: &BlockStates) -> bool {
        false
    }
}

//! What the player needs of the world it stands in. The player area does not
//! know which world that is: the world area implements this for the world it
//! shows and adds the player's systems for it (`GroundPlugin`,
//! `BlockEditingPlugin`). [`Collision`] is the shape of a block as the
//! player's body meets it.

use bevy::ecs::component::Mutable;
use bevy::prelude::*;

use crate::blocks::state::BlockStates;
use crate::items::stack::ItemStack;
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
    /// Where the player's feet are when the player enters the world.
    fn start_feet(&self) -> Vec3;
}

/// The world as the player changes it, by breaking and placing blocks. The
/// rules of breaking and placing are the player's; the world only holds the
/// blocks.
pub trait BlockEditor: Ground + Resource<Mutability = Mutable> {
    /// The full id of the block at `pos`; `None` for air and for a place
    /// outside the world.
    fn block_id(&self, pos: IVec3) -> Option<String>;
    /// The states of the block at `pos`, such as a log's tree type; none
    /// for air, a place outside the world and a world that keeps no states.
    fn block_states(&self, _pos: IVec3) -> BlockStates {
        BlockStates::new()
    }
    /// Takes the block at `pos` away, leaving air. Returns whether a block
    /// was taken away.
    fn remove_block(&mut self, pos: IVec3) -> bool;
    /// Puts the block `id` at `pos` if the place is air (or water, in a
    /// world with water, or a replaceable plant, which the block replaces)
    /// and part of the world.
    /// Returns whether it was put there.
    fn put_block(&mut self, pos: IVec3, id: &str) -> bool;
    /// Puts the block `id` in the states `states` at `pos`, as
    /// [`BlockEditor::put_block`] does: a placed block keeps the states of
    /// its item, such as planks their tree type. A world that keeps no
    /// states puts the block without them.
    fn put_block_with_states(&mut self, pos: IVec3, id: &str, _states: &BlockStates) -> bool {
        self.put_block(pos, id)
    }
    /// Leaves `stack` lying in the world at `pos`: the drop of a block the
    /// player broke (`specification/ITEMS.md`).
    fn drop_item(&mut self, pos: IVec3, stack: ItemStack);
}

//! Plain block access: what every area that works in the world (breaking
//! and placing, falling, the fluids, leaf decay) needs of its blocks. Each
//! area's own world trait extends it with what only that area needs, so the
//! world implements these operations once.

use bevy::math::IVec3;

use crate::blocks::state::BlockStates;
use crate::items::stack::ItemStack;

/// Reading, taking away and putting the blocks of a world, and leaving items
/// in it.
pub trait BlockAccess {
    /// The full id of the block at `pos`; `None` for air and for a place
    /// outside the world.
    fn block_id(&self, pos: IVec3) -> Option<&str>;
    /// The states of the block at `pos`, such as a log's tree type; none
    /// for air, a place outside the world and a world that keeps no states.
    fn block_states(&self, _pos: IVec3) -> BlockStates {
        BlockStates::new()
    }
    /// Whether `pos` is part of the world.
    fn holds(&self, pos: IVec3) -> bool;
    /// Takes the block at `pos` away, leaving air. Returns whether a block
    /// was taken away.
    fn remove_block(&mut self, pos: IVec3) -> bool;
    /// Puts the block `id` at `pos` if the place is part of the world and
    /// free: air, or in a world with water and plants also water or a
    /// replaceable plant, which the block takes the place of. Returns
    /// whether it was put there.
    fn put_block(&mut self, pos: IVec3, id: &str) -> bool;
    /// Leaves `stack` lying in the world at `pos`: the drop of a block that
    /// was broken, swept away or did not land there.
    fn drop_item(&mut self, pos: IVec3, stack: ItemStack);
}

//! What the player needs of the world it stands in. The player area does not
//! know which world that is: the world area implements this for the world it
//! shows and adds the player's systems for it (`GroundPlugin`,
//! `BlockEditingPlugin`).

use bevy::ecs::component::Mutable;
use bevy::prelude::*;

/// The world the player stands in, as the player sees it.
pub trait Ground: Resource {
    /// Whether the block at `pos` stops the player and the line of pointing.
    fn is_solid(&self, pos: IVec3) -> bool;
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
    /// Takes the block at `pos` away, leaving air. Returns whether a block
    /// was taken away.
    fn remove_block(&mut self, pos: IVec3) -> bool;
    /// Puts the block `id` at `pos` if the place is air and part of the
    /// world. Returns whether it was put there.
    fn put_block(&mut self, pos: IVec3, id: &str) -> bool;
}

//! What creatures need of the world they live in. The world area implements
//! it for the world it shows.

use bevy::prelude::*;

use crate::player::ground::Ground;

/// The world creatures live in.
pub trait CreatureWorld: Ground {
    /// Whether the chunk that holds the column of `pos` is made now. Nothing
    /// is known of the blocks of any other.
    fn is_loaded(&self, pos: IVec3) -> bool;
}

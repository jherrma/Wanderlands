//! What the player needs of the world it stands in. The player area does not
//! know which world that is: the world area implements this for the world it
//! shows and adds the player's systems for it (`GroundPlugin`).

use bevy::prelude::*;

/// The world the player stands in, as the player sees it.
pub trait Ground: Resource {
    /// Whether the block at `pos` stops the player and the line of pointing.
    fn is_solid(&self, pos: IVec3) -> bool;
    /// Where the player's feet are when the player enters the world.
    fn start_feet(&self) -> Vec3;
}

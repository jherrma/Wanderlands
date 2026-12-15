//! Game modes.

use bevy::prelude::Resource;

/// Whether breaking takes time or happens at once (`specification/GAME-MODES.md`).
/// As a resource, it is the game mode of the world the player is in, chosen
/// on the new world screen when the world is made (`specification/WORLD.md`)
/// and kept in its save.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GameMode {
    #[default]
    Survival,
    Creative,
}

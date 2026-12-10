//! Game modes.

use bevy::prelude::Resource;

/// Whether breaking takes time or happens at once (`specification/GAME-MODES.md`).
/// As a resource, it is the game mode of the world the player is in. Until
/// the mode can be chosen when a world is created (`specification/WORLD.md`),
/// every world is in survival mode.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GameMode {
    #[default]
    Survival,
    Creative,
}

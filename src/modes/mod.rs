//! Game modes.

use bevy::prelude::{Res, Resource};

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

/// True in a world in creative mode.
pub fn creative(mode: Option<Res<GameMode>>) -> bool {
    mode.is_some_and(|mode| *mode == GameMode::Creative)
}

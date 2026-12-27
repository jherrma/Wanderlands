//! Game modes.

use bevy::prelude::{Component, Resource};

/// Whether breaking takes time or happens at once (`specification/GAME-MODES.md`).
/// It belongs to a player, and starts as the mode of the world they enter
/// ([`WorldMode`]).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GameMode {
    #[default]
    Survival,
    Creative,
}

impl GameMode {
    /// Whether it is creative mode.
    pub fn is_creative(self) -> bool {
        self == GameMode::Creative
    }
}

/// The game mode of the world that is played, chosen on the new world screen when
/// the world is made (`specification/WORLD.md`) and kept in its save. A player who
/// enters the world starts in it, and what belongs to no player, such as a furnace,
/// follows it.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorldMode(pub GameMode);

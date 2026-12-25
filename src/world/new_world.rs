//! What a new world is made with.

use bevy::prelude::Resource;

use crate::difficulty::Difficulty;
use crate::modes::GameMode;
use crate::worldgen::WorldSeed;

/// What the player chose on the new world screen for the world about to be
/// made (`specification/MENUS.md`, Starting and leaving play). Put in before
/// play starts, it is used for the next new world and then taken away.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct NewWorldSettings {
    /// The world's name; `None` for a world the player did not name.
    pub name: Option<String>,
    /// The world's seed; `None` for a random one.
    pub seed: Option<WorldSeed>,
    pub game_mode: GameMode,
    pub difficulty: Difficulty,
}

/// The starting choices of the new world screen: survival and easy
/// (`game-mechanics/MISC.md`, New world: starting choices).
impl Default for NewWorldSettings {
    fn default() -> Self {
        Self {
            name: None,
            seed: None,
            game_mode: GameMode::Survival,
            difficulty: Difficulty::default(),
        }
    }
}

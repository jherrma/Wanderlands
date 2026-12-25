//! Difficulty levels (`specification/DIFFICULTY.md`).

use bevy::prelude::Resource;

/// The four difficulty levels, from easiest to hardest. Each world has one.
///
/// As a resource, it is the difficulty of the world the player is in, chosen on
/// the new world screen, changed in the in-game menu and kept in the world's
/// save. The default is the starting choice of a new world
/// (`game-mechanics/MISC.md`, New world: starting choices).
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Difficulty {
    Peaceful,
    #[default]
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    /// Every level, from easiest to hardest.
    pub const ALL: [Difficulty; 4] = [
        Difficulty::Peaceful,
        Difficulty::Easy,
        Difficulty::Medium,
        Difficulty::Hard,
    ];

    /// The one of `values`, one for each level from easiest to hardest, for this level.
    pub fn of<T>(self, values: [T; 4]) -> T {
        let [peaceful, easy, medium, hard] = values;
        match self {
            Difficulty::Peaceful => peaceful,
            Difficulty::Easy => easy,
            Difficulty::Medium => medium,
            Difficulty::Hard => hard,
        }
    }
}

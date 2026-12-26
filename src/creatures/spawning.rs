//! The numbers by which birds appear (`game-mechanics/BIRDS.md`), as the scripts define them
//! (`data/scripts/core/creatures.lua`). Distances are in blocks. What they are used for is in
//! [`super::birds`]. How all other creatures appear is in `data/scripts/core/appearing.lua`.

use crate::scripting::content::active;

/// The numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spawning {
    /// Birds appear this far from a player: no nearer and no farther.
    pub birds_appear: (u32, u32),
    /// With so many day birds that near a player no more appear.
    pub day_birds: u32,
    /// The chance that an owl appears for a player at a dusk is one in this
    /// many.
    pub owl_one_in: u32,
}

/// The numbers the game runs with; `None` where no script gives any, as when
/// the base game's failed: then no bird appears.
pub fn spawning() -> Option<&'static Spawning> {
    active().spawning()
}

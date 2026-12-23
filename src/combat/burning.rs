//! Lava and burning, for the player and for creatures alike
//! (`specification/FLUIDS.md`, Lava; `game-mechanics/FLUIDS.md`, Lava).
//! Lava hurts whoever touches it and sets them burning; burning goes on
//! after they leave the lava, until it ends or water puts it out. Both hurt
//! through the damage rule, which keeps the player in creative mode safe and
//! lets lava hurt only once in each short protection. The difficulty changes
//! nothing about either (`specification/DIFFICULTY.md`).
//!
//! The player's tick is in [`crate::player::burning`], the creatures' in
//! [`crate::creatures`]. The player's burning is saved with the player
//! ([`crate::save::metadata`]), a creature's with the creature
//! ([`crate::save::creatures`]).
//!
//! Not here yet: fire hurting and setting alight (issue #227).

use bevy::prelude::*;

use super::damage::{Damage, Health, Source, Target};
use crate::tick::TICKS_PER_SECOND;

/// What lava takes at each hit, in health points
/// (`game-mechanics/FLUIDS.md`, Lava).
const LAVA_DAMAGE: f32 = 4.0;
/// Burning lasts 15 seconds after the lava (`game-mechanics/FLUIDS.md`,
/// Lava).
const LAVA_BURNING_TICKS: u32 = 15 * TICKS_PER_SECOND as u32;
/// Burning hurts every second (`game-mechanics/FLUIDS.md`, Lava).
const HURT_TICKS: u32 = TICKS_PER_SECOND as u32;
/// What burning takes each time, in health points (`game-mechanics/FLUIDS.md`,
/// Lava).
const BURNING_DAMAGE: f32 = 1.0;

/// The tick of lava and burning for the player. Starving and a landed block
/// come after it, so that in a tick in which both are due their steady 1
/// point does not hold off the lava's 4. Poisoning comes after it too, so that
/// a tick in which both are due always ends the same way. The hit of a block
/// as it lands, which can be larger, comes after it too, and the damage of a
/// fall comes before it, with the move of the tick.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlayerBurns;

/// How long a living thing goes on burning. By default it does not burn.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Burning {
    /// Ticks until the burning ends; 0 while there is none.
    pub left: u32,
}

/// What a living thing touches with any part of its body in a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Touching {
    pub lava: bool,
    pub water: bool,
}

impl Burning {
    /// The burning brought within what play can reach, for one read from
    /// outside the game, such as a damaged save (`AGENTS.md` rule 28).
    pub fn within_limits(self) -> Self {
        Self {
            left: self.left.min(LAVA_BURNING_TICKS),
        }
    }

    /// One tick of lava and burning for `target`, whose body is touching
    /// `touching`. Lava hurts in every tick, of which the short protection
    /// lets through one in 10, and starts the burning over, so burning itself
    /// takes nothing in lava. Water puts the burning out at once, also for
    /// one who touches lava as well, whom the lava still hurts.
    pub fn tick(&mut self, health: &mut Health, target: Target, touching: Touching) {
        if touching.lava {
            health.take(
                target,
                Damage {
                    source: Source::Lava,
                    amount: LAVA_DAMAGE,
                },
            );
        }
        if touching.water {
            self.left = 0;
        } else if touching.lava {
            self.left = LAVA_BURNING_TICKS;
        } else if self.left > 0 {
            self.left -= 1;
            if self.left.is_multiple_of(HURT_TICKS) {
                health.take(
                    target,
                    Damage {
                        source: Source::Burning,
                        amount: BURNING_DAMAGE,
                    },
                );
            }
        }
    }
}

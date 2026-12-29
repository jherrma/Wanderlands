//! Fire, lava and burning, for the player and for creatures alike
//! (`specification/FIRE.md`, Fire, the player and creatures;
//! `specification/FLUIDS.md`, Lava). Fire and lava hurt whoever touches them
//! and set them burning, fire only one who stays in it for a moment; burning
//! goes on after they leave, until it ends or water puts it out. All of it
//! hurts through the damage rule, which keeps the player in creative mode safe
//! and lets fire and lava hurt only once in each short protection. While
//! nothing hurts a player who just returned after death, nothing sets them
//! burning either (`specification/PLAYER.md`, Death and return). The
//! difficulty changes nothing about it (`specification/DIFFICULTY.md`).
//!
//! How much each hurts and how long one burns is said by a script
//! ([`BurningScript`]). The player's tick is in [`crate::player::burning`],
//! the creatures' in [`crate::creatures`]. The player's burning is saved with
//! the player ([`crate::save::metadata`]), a creature's with the creature
//! ([`crate::save::creatures`]).

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::damage::{Damage, Health, Source, Target};
use crate::messages::MessageLog;
use crate::scripting::burning::BurningScript;
use crate::scripting::stopped::stopped_message;
use crate::tick::TICKS_PER_SECOND;

/// The longest that anything burns on, in ticks: the 15 seconds after lava
/// (`game-mechanics/FLUIDS.md`, Lava).
pub const LONGEST: u32 = 15 * TICKS_PER_SECOND as u32;

/// The tick of fire, lava and burning for the player. Starving and a landed
/// block come after it, so that in a tick in which both are due their steady 1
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
    /// Ticks it has been in fire without a break, as far as the script counts
    /// them. Not saved: in a world that opens again, fire takes its moment
    /// anew to set alight.
    pub heated: u32,
}

/// What a living thing touches with any part of its body in a tick. By
/// default nothing of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Touching {
    pub fire: bool,
    pub lava: bool,
    pub water: bool,
}

impl Burning {
    /// A burning of `left` more ticks that was read from outside the game,
    /// such as from a damaged save, brought within what play can reach
    /// (`AGENTS.md` rule 28).
    pub fn saved(left: u32) -> Self {
        Self {
            left: left.min(LONGEST),
            heated: 0,
        }
    }
}

/// What a system needs to let fire, lava and burning hurt.
#[derive(SystemParam)]
pub struct Burns<'w> {
    script: NonSendMut<'w, BurningScript>,
    messages: Option<ResMut<'w, MessageLog>>,
}

impl Burns<'_> {
    /// One tick of fire, lava and burning for `target`, whose body is touching
    /// `touching`. One who dies of burning is still burning then, also when it
    /// was about to end. One whom nothing can hurt now ([`Health::is_safe`])
    /// does not start to burn, nor does their time in fire count.
    pub fn tick(
        &mut self,
        burning: &mut Burning,
        health: &mut Health,
        target: Target,
        touching: Touching,
    ) {
        let Touching { fire, lava, .. } = touching;
        if health.is_safe() || (!fire && !lava && *burning == Burning::default()) {
            return;
        }
        let (amount, after) = match self.script.tick(*burning, touching) {
            Ok(Some(answer)) => answer,
            Ok(None) => return,
            Err(error) => {
                error!("{error}");
                if let Some(messages) = &mut self.messages {
                    messages.post_for_everyone(stopped_message(&error));
                }
                return;
            }
        };
        let source = if lava {
            Source::Lava
        } else if fire {
            Source::Fire
        } else {
            Source::Burning
        };
        health.take(target, Damage { source, amount });
        if source == Source::Burning && health.is_gone() {
            return;
        }
        *burning = after;
    }
}

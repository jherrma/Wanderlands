//! The player's health (`specification/PLAYER.md`, Health). The player is
//! hurt by the damage rule ([`crate::combat::damage`]), like every creature.
//! Dying is in [`super::death`]; the health bar on screen is
//! [`crate::hud::vitals`]; healing is [`super::hunger::heal`], as it costs
//! food.

use bevy::prelude::*;

use crate::combat::damage::Health;
use crate::creatures::health::Dying;
use crate::player::movement::Body;
use crate::tick::TICKS_PER_SECOND;

/// The player's maximum health, in points (`game-mechanics/PLAYER.md`,
/// Player: health and healing).
pub const MAX_HEALTH: f32 = 20.0;

/// The longest that nothing hurts a player who returned after death, in
/// ticks: 5 seconds (`game-mechanics/PLAYER.md`, Player: death and return).
pub const LONGEST_SAFE: u32 = 5 * TICKS_PER_SECOND as u32;

/// Full health: a new player enters the world with it, as does a player
/// returning from the death screen, whom nothing hurts for a while besides.
pub fn full_health() -> Health {
    Health::of(MAX_HEALTH)
}

/// For how many ticks a player shows that they were hurt. No spec names it for
/// players; a creature does as long (`game-mechanics/CREATURES.md`, Hurt and death).
const HURT_TICKS: u32 = 10;

/// Whether others see that a player was hurt just now
/// (`specification/MULTIPLAYER.md`, Playing together).
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct ShowsHurt {
    /// The health before.
    before: f32,
    left: u32,
}

impl ShowsHurt {
    /// One who is hurt or not, as the game says whose world it is.
    pub fn told(hurt: bool) -> Self {
        Self {
            before: 0.0,
            left: hurt.into(),
        }
    }

    pub fn is_hurt(&self) -> bool {
        self.left > 0
    }
}

/// A player who died falls over and fades away, as a creature does, until they are back.
/// No spec names it.
pub(super) fn show_deaths(
    mut commands: Commands,
    players: Query<(Entity, &Health, Has<Dying>), With<Body>>,
) {
    for (player, health, falls) in &players {
        if health.is_gone() && !falls {
            commands.entity(player).insert(Dying::default());
        } else if falls && !health.is_gone() {
            commands.entity(player).remove::<Dying>();
        }
    }
}

/// One tick of every player who falls over.
pub(super) fn fall_over(mut players: Query<&mut Dying, With<Body>>) {
    for mut dying in &mut players {
        dying.tick();
    }
}

/// Notes in each tick who has lost health.
pub(super) fn show_hurts(mut players: Query<(&Health, &mut ShowsHurt)>) {
    for (health, mut shows) in &mut players {
        let left = if health.points < shows.before {
            HURT_TICKS
        } else {
            shows.left.saturating_sub(1)
        };
        shows.set_if_neq(ShowsHurt {
            before: health.points,
            left,
        });
    }
}

//! The player's health (`specification/PLAYER.md`, Health). The player is
//! hurt by the damage rule ([`crate::combat::damage`]), like every creature.
//! Dying is in [`super::death`]; the health bar on screen is
//! [`crate::hud::vitals`]; healing is [`super::hunger::heal`], as it costs
//! food.

use crate::combat::damage::Health;

/// The player's maximum health, in points (`game-mechanics/PLAYER.md`,
/// Player: health and healing).
pub const MAX_HEALTH: f32 = 20.0;

/// Full health: a new player enters the world with it, as does a player
/// returning from the death screen.
pub fn full_health() -> Health {
    Health { points: MAX_HEALTH }
}

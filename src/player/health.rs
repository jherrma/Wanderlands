//! The player's health (`specification/PLAYER.md`, Health): it goes down when
//! the player is hurt, and in creative mode the player cannot be hurt
//! (`specification/GAME-MODES.md`, Creative). Dying, healing and the health
//! bar are not here yet.

use bevy::prelude::*;

use crate::modes::GameMode;

/// The player's maximum health, in points (`game-mechanics/PLAYER.md`,
/// Player: health and healing).
pub const MAX_HEALTH: u32 = 20;

/// The player's health, in points. A player enters the world with full
/// health.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerHealth {
    pub points: u32,
}

impl Default for PlayerHealth {
    fn default() -> Self {
        Self { points: MAX_HEALTH }
    }
}

impl PlayerHealth {
    /// Takes `damage` points away in the game mode `mode`. In creative mode
    /// nothing is taken; health never goes below zero.
    pub fn hurt(&mut self, damage: u32, mode: GameMode) {
        if mode == GameMode::Creative {
            return;
        }
        self.points = self.points.saturating_sub(damage);
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;

    #[test]
    fn the_player_starts_with_full_health() {
        // game-mechanics/PLAYER.md: maximum health 20 points.
        assert_eq!(PlayerHealth::default().points, 20);
    }

    #[test]
    fn in_survival_a_hurt_takes_its_damage_from_the_health() {
        let mut health = PlayerHealth::default();
        health.hurt(3, GameMode::Survival);
        assert_eq!(health.points, MAX_HEALTH - 3);
    }

    #[test]
    fn health_does_not_go_below_zero() {
        let mut health = PlayerHealth { points: 2 };
        health.hurt(40, GameMode::Survival);
        assert_eq!(health.points, 0);
    }

    #[test]
    fn in_creative_the_player_cannot_be_hurt() {
        // specification/GAME-MODES.md, Creative: the player cannot lose health.
        let mut health = PlayerHealth::default();
        health.hurt(40, GameMode::Creative);
        assert_eq!(health.points, MAX_HEALTH);
    }
}

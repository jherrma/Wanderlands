//! The player's hunger bar, as far as running needs it: a player whose
//! hunger bar is low cannot run (`specification/FOOD-AND-HUNGER.md`, When
//! hunger is low or empty; `specification/PLAYER.md`, Movement). In creative
//! mode hunger has no effect (`specification/GAME-MODES.md`), so it never
//! stops running. How the bar falls and eating are not here yet (issue #52); the
//! bar on screen is [`crate::hud::vitals`].

use bevy::prelude::*;

use crate::modes::GameMode;

/// How many points a full hunger bar holds (`game-mechanics/FOOD.md`, Food).
pub const MAX_HUNGER: u32 = 20;
/// At this many points or fewer the player cannot run
/// (`game-mechanics/FOOD.md`, Food).
pub const RUN_LIMIT: u32 = 6;

/// The player's hunger bar, in points. A player enters the world with a full
/// bar.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerHunger {
    pub points: u32,
}

impl Default for PlayerHunger {
    fn default() -> Self {
        Self { points: MAX_HUNGER }
    }
}

impl PlayerHunger {
    /// Whether the bar is too low to run in the game mode `mode`.
    pub fn too_low_to_run(&self, mode: GameMode) -> bool {
        mode != GameMode::Creative && self.points <= RUN_LIMIT
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;

    #[test]
    fn a_full_hunger_bar_lets_the_player_run() {
        assert!(!PlayerHunger::default().too_low_to_run(GameMode::Survival));
    }

    #[test]
    fn in_survival_a_hunger_bar_at_6_or_below_stops_running() {
        // game-mechanics/FOOD.md: the player cannot run at 6 or below.
        for points in 0..=6 {
            assert!(
                PlayerHunger { points }.too_low_to_run(GameMode::Survival),
                "{points} points"
            );
        }
        assert!(
            !PlayerHunger { points: 7 }.too_low_to_run(GameMode::Survival),
            "7 points is above the limit"
        );
    }

    #[test]
    fn in_creative_hunger_never_stops_running() {
        // specification/GAME-MODES.md: in creative mode hunger has no effect.
        for points in 0..=MAX_HUNGER {
            assert!(
                !PlayerHunger { points }.too_low_to_run(GameMode::Creative),
                "{points} points"
            );
        }
    }
}

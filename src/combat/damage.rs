//! The damage rule (`specification/TOOLS-AND-WEAPONS.md`, The damage rule):
//! the player and every creature have health and are hurt in one way. A
//! damage has a source and an amount and lowers the health of its target;
//! health never goes below zero, and a living thing with none left is dead.
//! In creative mode no source lowers the player's health; creatures are hurt
//! in both modes.
//!
//! Not here yet: the short protection after damage and the push back of a
//! hit, whose lengths are open (`game-mechanics/TOOLS-AND-WEAPONS.md`, Other
//! damage rules: open), and how a hit looks and sounds (issue #238).
//! Difficulty changes only hostile and starving damage; the game has no
//! hostile source yet, and how starving follows the difficulty is in
//! [`crate::player::hunger`].

use bevy::prelude::*;

use crate::modes::GameMode;

/// The health of a living thing, the player or a creature, in points. A
/// point can be split: a hit may take half a point
/// (`game-mechanics/TOOLS-AND-WEAPONS.md`, Hitting creatures).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Health {
    pub points: f32,
}

/// Where a damage comes from (`specification/TOOLS-AND-WEAPONS.md`, Sources
/// of damage). Only the sources the game has so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// A hit: the player hitting a creature.
    Hit,
    /// A falling block that landed on the player, and staying inside it
    /// (`specification/FALLING-BLOCKS.md`, The player and falling blocks).
    LandedBlock,
    /// A fall from a height (`specification/TOOLS-AND-WEAPONS.md`, Sources
    /// of damage).
    Fall,
    /// Starving, for the player only: the hunger bar is empty
    /// (`specification/TOOLS-AND-WEAPONS.md`, Sources of damage;
    /// `specification/FOOD-AND-HUNGER.md`, When hunger is low or empty).
    Starving,
    /// Running out of air under water, for the player (`specification/
    /// TOOLS-AND-WEAPONS.md`, Sources of damage; `specification/FLUIDS.md`,
    /// Air under water).
    Drowning,
}

/// One damage: where it comes from and how many points it takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Damage {
    pub source: Source,
    pub amount: f32,
}

/// Who takes a damage: the player, in the game mode they play in, or a
/// creature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Player(GameMode),
    Creature,
}

impl Health {
    /// Lowers the health of `target` by `damage`, never below zero. In
    /// creative mode the player takes no damage from any source.
    pub fn take(&mut self, target: Target, damage: Damage) {
        if target == Target::Player(GameMode::Creative) {
            return;
        }
        self.points = (self.points - damage.amount).max(0.0);
    }

    /// Whether no health is left: the living thing is dead.
    pub fn is_gone(&self) -> bool {
        self.points <= 0.0
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;

    const SOURCES: [Source; 5] = [
        Source::Hit,
        Source::LandedBlock,
        Source::Fall,
        Source::Starving,
        Source::Drowning,
    ];

    fn damage(amount: f32) -> Damage {
        Damage {
            source: Source::Hit,
            amount,
        }
    }

    #[test]
    fn a_damage_takes_its_amount_from_a_creature() {
        let mut health = Health { points: 5.0 };
        health.take(Target::Creature, damage(2.0));
        assert_eq!(health.points, 3.0);
        assert!(!health.is_gone());
    }

    #[test]
    fn a_damage_can_take_half_a_point() {
        // game-mechanics/TOOLS-AND-WEAPONS.md, Hitting creatures: a wood
        // shovel deals 2.5 HP.
        let mut health = Health { points: 5.0 };
        health.take(Target::Creature, damage(2.5));
        assert_eq!(health.points, 2.5);
    }

    #[test]
    fn health_does_not_go_below_zero() {
        let mut health = Health { points: 1.0 };
        health.take(Target::Creature, damage(4.0));
        assert_eq!(health.points, 0.0);
    }

    #[test]
    fn with_no_health_left_a_living_thing_is_dead() {
        // specification/TOOLS-AND-WEAPONS.md, Death: when health reaches
        // zero, the living thing dies.
        assert!(Health { points: 0.0 }.is_gone());
    }

    #[test]
    fn in_survival_every_source_takes_its_amount_from_the_player() {
        for source in SOURCES {
            let mut health = Health { points: 20.0 };
            health.take(
                Target::Player(GameMode::Survival),
                Damage {
                    source,
                    amount: 3.0,
                },
            );
            assert_eq!(health.points, 17.0, "{source:?}");
        }
    }

    #[test]
    fn in_creative_no_source_lowers_the_players_health() {
        // specification/TOOLS-AND-WEAPONS.md, Creative mode: no source of
        // damage lowers the player's health there.
        for source in SOURCES {
            let mut health = Health { points: 20.0 };
            health.take(
                Target::Player(GameMode::Creative),
                Damage {
                    source,
                    amount: 40.0,
                },
            );
            assert_eq!(health.points, 20.0, "{source:?}");
        }
    }
}

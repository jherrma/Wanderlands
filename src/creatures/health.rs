//! A creature's health: hits take it away, and a creature with none left is
//! removed from the world (`specification/PLAYER.md`, Hitting creatures).

use bevy::prelude::*;

/// A creature's health, in points.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Health {
    pub points: u32,
}

impl Health {
    /// Takes `damage` points away; health does not go below zero.
    pub fn hurt(&mut self, damage: u32) {
        self.points = self.points.saturating_sub(damage);
    }

    /// Whether no health is left.
    pub fn is_gone(&self) -> bool {
        self.points == 0
    }
}

/// Removes every creature whose health is gone.
pub(super) fn remove_dead(mut commands: Commands, creatures: Query<(Entity, &Health)>) {
    for (creature, health) in &creatures {
        if health.is_gone() {
            commands.entity(creature).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn a_hit_takes_its_damage_from_the_health() {
        let mut health = Health { points: 5 };
        health.hurt(2);
        assert_eq!(health.points, 3);
        assert!(!health.is_gone());
    }

    #[test]
    fn health_does_not_go_below_zero() {
        let mut health = Health { points: 1 };
        health.hurt(4);
        assert_eq!(health.points, 0);
        assert!(health.is_gone());
    }

    #[test]
    fn a_creature_whose_health_is_gone_is_removed_and_others_stay() {
        let mut world = World::new();
        let gone = world.spawn(Health { points: 0 }).id();
        let alive = world.spawn(Health { points: 1 }).id();
        let _ = world.run_system_once(remove_dead);
        assert!(world.get_entity(gone).is_err(), "the creature is removed");
        assert!(
            world.get_entity(alive).is_ok(),
            "a creature with health stays"
        );
    }
}

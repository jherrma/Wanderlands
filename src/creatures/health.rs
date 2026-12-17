//! A creature with no health left is dead and is removed from the world
//! (`specification/TOOLS-AND-WEAPONS.md`, Death). Hits take its health away
//! by the damage rule ([`crate::combat::damage`]).

use bevy::prelude::*;

use super::Creature;
use crate::combat::damage::Health;

/// Removes every creature whose health is gone. The player has health too,
/// but is not a creature: the player dies and returns instead
/// (`specification/PLAYER.md`, Death and return).
pub(super) fn remove_dead(
    mut commands: Commands,
    creatures: Query<(Entity, &Health), With<Creature>>,
) {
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

    const CUBE: Creature = Creature {
        kind: crate::creatures::kinds::PLACEHOLDER_CUBE.id,
    };

    #[test]
    fn a_creature_whose_health_is_gone_is_removed_and_others_stay() {
        let mut world = World::new();
        let gone = world.spawn((CUBE, Health { points: 0.0 })).id();
        let alive = world.spawn((CUBE, Health { points: 1.0 })).id();
        let _ = world.run_system_once(remove_dead);
        assert!(world.get_entity(gone).is_err(), "the creature is removed");
        assert!(
            world.get_entity(alive).is_ok(),
            "a creature with health stays"
        );
    }

    #[test]
    fn health_that_is_gone_removes_nothing_that_is_no_creature() {
        // specification/PLAYER.md, Death and return: the player dies and
        // returns, so the player's health running out does not remove the
        // player.
        let mut world = World::new();
        let player = world.spawn(Health { points: 0.0 }).id();
        let _ = world.run_system_once(remove_dead);
        assert!(world.get_entity(player).is_ok());
    }
}

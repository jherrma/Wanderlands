//! Creatures: their kinds, their bodies and their health
//! (`specification/MOBS.md`). Other areas find a creature by its components:
//! the player points at its body and hits it, the highlight outlines its box
//! and drawing gives it a look. Where creatures appear is decided by the
//! world, which spawns them with [`creature`].

pub mod body;
pub mod health;
pub mod kinds;

use bevy::prelude::*;

use crate::app_state::playing;
use crate::combat::damage::Health;
use body::CreatureBody;
use health::remove_dead;
use kinds::CreatureKind;

/// A creature, of the kind with this full id.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Creature {
    pub kind: &'static str,
}

/// A creature of `kind` standing with its feet at `feet`, with the full
/// health of its kind.
pub fn creature(kind: &CreatureKind, feet: Vec3) -> (Creature, CreatureBody, Health) {
    (
        Creature { kind: kind.id },
        CreatureBody {
            feet,
            width: kind.width,
            height: kind.height,
        },
        Health {
            points: kind.health,
        },
    )
}

/// Removes creatures whose health is gone, during play: while the in-game
/// menu is open the world is paused.
pub struct CreaturesPlugin;

impl Plugin for CreaturesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, remove_dead.run_if(playing));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::{AppState, PauseState};
    use bevy::state::app::StatesPlugin;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// A test app in a world with the in-game menu open.
    fn app_with_the_menu_open() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_plugins(CreaturesPlugin);
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        set_pause(&mut app, PauseState::Paused);
        app
    }

    fn set_pause(app: &mut App, pause: PauseState) {
        app.world_mut()
            .resource_mut::<NextState<PauseState>>()
            .set(pause);
        app.update();
    }

    fn spawn_creature_with_no_health(app: &mut App) {
        let (kind, body, _) = creature(&kinds::PLACEHOLDER_CUBE, Vec3::ZERO);
        app.world_mut().spawn((kind, body, Health { points: 0.0 }));
    }

    fn creatures(app: &mut App) -> usize {
        let mut creatures = app.world_mut().query::<&Health>();
        creatures.iter(app.world()).count()
    }

    #[test]
    fn a_creature_with_no_health_stays_while_the_in_game_menu_is_open() {
        // The operator's decision for this step of issue #32: the world is
        // exactly as it was while the menu is open.
        let mut app = app_with_the_menu_open();
        spawn_creature_with_no_health(&mut app);
        app.update();
        app.update();
        assert_eq!(creatures(&mut app), 1, "nothing is removed behind the menu");
    }

    #[test]
    fn a_creature_with_no_health_is_removed_after_the_in_game_menu_closes() {
        let mut app = app_with_the_menu_open();
        spawn_creature_with_no_health(&mut app);
        app.update();
        set_pause(&mut app, PauseState::Playing);
        app.update();
        assert_eq!(creatures(&mut app), 0);
    }
}

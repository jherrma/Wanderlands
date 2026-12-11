//! Difficulty levels (`specification/DIFFICULTY.md`).
//!
//! As a resource, [`Difficulty`] is the difficulty of the world the player
//! is in. It is chosen when the world is created: whatever creates or loads
//! a world puts its difficulty in before the player enters it. What each
//! level changes is not written yet (issue #80).

use bevy::prelude::*;

use crate::app_state::AppState;

/// The four difficulty levels, from easiest to hardest. Each world has one.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Difficulty {
    Peaceful,
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    /// Every level, from easiest to hardest.
    pub const ALL: [Difficulty; 4] = [
        Difficulty::Peaceful,
        Difficulty::Easy,
        Difficulty::Medium,
        Difficulty::Hard,
    ];

    /// The level of a new world for which no level was chosen. Placeholder:
    /// the new world screen, where the player chooses it, does not exist yet
    /// (issue #72), and no spec gives a level to start from. The first level
    /// is kept until the screen exists.
    pub const NOT_CHOSEN: Difficulty = Difficulty::ALL[0];
}

/// Gives the world the player enters its difficulty, and takes it away when
/// the player leaves. A world entered with a difficulty, one a loader or the
/// new world screen put in, keeps it; any other world gets
/// [`Difficulty::NOT_CHOSEN`].
pub struct DifficultyPlugin;

impl Plugin for DifficultyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), give_difficulty)
            .add_systems(OnExit(AppState::InGame), take_difficulty);
    }
}

fn give_difficulty(mut commands: Commands, existing: Option<Res<Difficulty>>) {
    if existing.is_none() {
        commands.insert_resource(Difficulty::NOT_CHOSEN);
    }
}

fn take_difficulty(mut commands: Commands) {
    commands.remove_resource::<Difficulty>();
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;

    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    fn app(chosen: Option<Difficulty>) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_plugins(DifficultyPlugin);
        if let Some(chosen) = chosen {
            app.insert_resource(chosen);
        }
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    // specification/DIFFICULTY.md: the difficulty is chosen when the world is
    // created, so a chosen level is the world's level.
    #[test]
    fn a_world_keeps_the_level_chosen_for_it() {
        for level in Difficulty::ALL {
            let app = app(Some(level));
            assert_eq!(app.world().get_resource::<Difficulty>(), Some(&level));
        }
    }

    // specification/DIFFICULTY.md: each world has one difficulty.
    #[test]
    fn every_world_has_a_difficulty() {
        let app = app(None);
        assert!(app.world().get_resource::<Difficulty>().is_some());
    }

    #[test]
    fn the_difficulty_goes_with_the_world() {
        let mut app = app(Some(Difficulty::Hard));
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        assert_eq!(app.world().get_resource::<Difficulty>(), None);
    }
}

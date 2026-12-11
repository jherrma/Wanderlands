//! The top-level states of the client and the game's window title.

use bevy::prelude::*;

/// The window title on every platform, and the game's name on the main menu.
pub const WINDOW_TITLE: &str = "Wanderlands";

/// The top-level states of the client.
#[derive(States, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum AppState {
    #[default]
    MainMenu,
    InGame,
}

/// Whether the in-game menu (the pause menu) is open. It exists only while
/// the player is in a world, and every world starts with the menu closed.
#[derive(SubStates, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[source(AppState = AppState::InGame)]
pub enum PauseState {
    #[default]
    Playing,
    Paused,
}

/// True while the player is in a world and the in-game menu is closed: the
/// time in which the world moves on and the player's input moves, turns and
/// acts in it. While the menu is open the world is paused. An app that has
/// no [`PauseState`] never pauses.
pub fn playing(app: Option<Res<State<AppState>>>, pause: Option<Res<State<PauseState>>>) -> bool {
    app.is_some_and(|app| *app.get() == AppState::InGame) && !is_paused(pause.as_deref())
}

/// True while the in-game menu is open.
fn is_paused(pause: Option<&State<PauseState>>) -> bool {
    pause.is_some_and(|pause| *pause.get() == PauseState::Paused)
}

#[cfg(test)]
mod tests {
    use super::*;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn the_game_starts_on_the_main_menu() {
        assert_eq!(AppState::default(), AppState::MainMenu);
    }
}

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

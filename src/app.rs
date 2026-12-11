//! The window and the plugin list: the one file that names every area.

use bevy::prelude::*;

use crate::app_state::{AppState, WINDOW_TITLE};
use crate::{
    assets, creatures, day_night, difficulty, hud, menu, player, render, save, storage, text, world,
};

/// Starts the game: opens the window and adds one plugin per area.
pub fn run() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(primary_window()),
            // Closing the window asks first, as Quit does (`menu`).
            close_when_requested: false,
            ..default()
        }))
        .init_state::<AppState>()
        .add_plugins((
            storage::StoragePlugin,
            save::SavePlugin,
            assets::AssetLookupPlugin,
            text::InterfaceFontPlugin,
            day_night::DayNightPlugin,
            difficulty::DifficultyPlugin,
            menu::MenuPlugin,
            render::RenderPlugin,
            hud::HudPlugin,
            player::PlayerPlugins,
            creatures::CreaturesPlugin,
            world::WorldPlugin,
        ))
        .run();
}

/// The primary window. On the web it draws into the page's `#wanderlands`
/// canvas (`web/index.html`) and follows the size of its parent element;
/// native builds ignore both settings.
fn primary_window() -> Window {
    Window {
        title: WINDOW_TITLE.into(),
        canvas: Some("#wanderlands".into()),
        fit_canvas_to_parent: true,
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn the_window_is_titled_wanderlands() {
        assert_eq!(primary_window().title, "Wanderlands");
    }
}

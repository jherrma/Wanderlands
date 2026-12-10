//! Wanderlands client entry point.
//!
//! A working sample: the main menu (`menu`) offers **Load world**, which
//! opens a flat test world made of one block kind (`world`), seen from the
//! eyes of the player, who walks on it (`player`). The same program
//! builds for Linux, Windows, macOS and the web (`scripts/build/`).

mod assets;
mod bed;
mod bedrock;
mod block_highlight;
mod block_world;
mod blocks;
mod crosshair;
mod fence;
mod fonts;
mod furnace;
mod leaves;
mod menu;
mod plants;
mod player;
mod pointing;
mod recipes;
mod sapling;
mod stairs;
mod stone;
mod wood;
mod workbench;
mod world;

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

fn main() {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(primary_window()),
        ..default()
    }))
    .init_state::<AppState>()
    .add_plugins((
        assets::AssetLookupPlugin,
        fonts::InterfaceFontPlugin,
        menu::MainMenuPlugin,
        world::FlatWorldPlugin,
        crosshair::CrosshairPlugin,
        block_highlight::BlockHighlightPlugin,
        player::PlayerPlugin,
        pointing::PointingPlugin,
    ));
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    app.add_plugins(player::BrowserPointerPlugin);
    app.run();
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
    fn the_game_starts_on_the_main_menu() {
        assert_eq!(AppState::default(), AppState::MainMenu);
    }

    #[test]
    fn the_window_is_titled_wanderlands() {
        assert_eq!(primary_window().title, "Wanderlands");
    }
}

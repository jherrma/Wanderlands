//! Wanderlands client entry point.
//!
//! This is the project skeleton: it opens a window titled "Wanderlands" and
//! shows a hello-world message on the main menu. The same program builds for
//! Linux, Windows, macOS and the web (`scripts/build/`). No gameplay yet.

use bevy::prelude::*;

/// The window title on every platform.
pub const WINDOW_TITLE: &str = "Wanderlands";

/// The hello-world message shown on the main menu.
pub const GREETING: &str = "Hello, Wanderlands!";

/// The top-level states of the client.
#[derive(States, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum AppState {
    #[default]
    MainMenu,
    InGame,
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(primary_window()),
            ..default()
        }))
        .init_state::<AppState>()
        .add_systems(Startup, (setup_camera, spawn_greeting))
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

fn setup_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}

fn spawn_greeting(mut commands: Commands) {
    commands.spawn(Text2d::new(GREETING));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_starts_on_the_main_menu() {
        assert_eq!(AppState::default(), AppState::MainMenu);
    }

    #[test]
    fn the_window_is_titled_wanderlands() {
        assert_eq!(primary_window().title, "Wanderlands");
    }

    #[test]
    fn the_main_menu_shows_the_hello_world_message() {
        let mut app = App::new();
        app.add_systems(Startup, spawn_greeting);
        app.update();

        let mut texts = app.world_mut().query::<&Text2d>();
        let shown: Vec<&str> = texts
            .iter(app.world())
            .map(|text| text.0.as_str())
            .collect();
        assert_eq!(
            shown,
            vec!["Hello, Wanderlands!"],
            "the main menu shows exactly one hello-world message"
        );
    }
}

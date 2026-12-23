//! The display settings (`specification/MENUS.md`, Settings;
//! `game-mechanics/GRAPHICS.md`, Display settings): a window or borderless
//! full screen, in the settings or with a key, the render resolution, the
//! frame rate limit and vertical sync. This module holds their choices and
//! gives the window its mode and its vertical sync. The render resolution is
//! drawn by `crate::render::resolution`, and the frame rate is held by
//! `crate::frame_rate`.

use bevy::prelude::*;
use bevy::window::{MonitorSelection, PresentMode, PrimaryWindow, WindowMode};
use serde::{Deserialize, Serialize};

use super::{Settings, store_settings};
use crate::app_state::{AppState, InGameOverlay, PauseState, player_controls};
use crate::controls::{Action, Controls};
use crate::menu::bindings_page::{Presses, waits_for_press};
use crate::storage::DataFolder;

/// The key a new player switches between a window and full screen with
/// (`specification/CONTROLS.md`, Inventory and menu).
pub const FULL_SCREEN_KEY: KeyCode = KeyCode::F11;

/// How the game is shown on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenMode {
    Window,
    /// Borderless full screen.
    FullScreen,
}

impl ScreenMode {
    /// Both modes, in the order of the switch in the settings.
    pub const ALL: [ScreenMode; 2] = [ScreenMode::Window, ScreenMode::FullScreen];

    /// The mode a new player starts with in a debug build or a release build.
    pub const fn starting(debug_build: bool) -> Self {
        if debug_build {
            ScreenMode::Window
        } else {
            ScreenMode::FullScreen
        }
    }

    /// The mode's name as the settings page shows it, recorded in
    /// `FEATURE-NAMES.md`.
    pub fn name(self) -> &'static str {
        match self {
            ScreenMode::Window => "Window",
            ScreenMode::FullScreen => "Full screen",
        }
    }

    pub fn other(self) -> Self {
        match self {
            ScreenMode::Window => ScreenMode::FullScreen,
            ScreenMode::FullScreen => ScreenMode::Window,
        }
    }
}

impl Default for ScreenMode {
    fn default() -> Self {
        Self::starting(cfg!(debug_assertions))
    }
}

/// The window mode a settings file holds; a value that is no mode starts it as
/// for a new player, and keeps the file's other settings.
pub(super) fn screen_mode_from_file<'de, D: serde::Deserializer<'de>>(
    file: D,
) -> Result<ScreenMode, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Written {
        Mode(ScreenMode),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Written::deserialize(file)? {
        Written::Mode(mode) => mode,
        Written::Other(_) => ScreenMode::default(),
    })
}

/// The render resolutions the player can choose, in percent of the window's
/// width and height, lowest first.
pub const RENDER_RESOLUTIONS: [u32; 8] = [50, 60, 70, 80, 90, 100, 150, 200];

/// The render resolution of the window itself, which a new player starts with.
pub const FULL_RESOLUTION: u32 = 100;

/// The render resolution nearest to `percent` that the setting offers.
pub fn nearest_resolution(percent: u32) -> u32 {
    nearest_of(RENDER_RESOLUTIONS, percent)
}

/// The frame rate limits the player can choose, in frames per second, lowest
/// first; without one the frame rate is unlimited.
pub const FRAME_RATE_LIMITS: [Option<u32>; 7] = [
    Some(30),
    Some(60),
    Some(90),
    Some(120),
    Some(144),
    Some(240),
    None,
];

/// The frame rate limit nearest to `limit` that the setting offers.
pub fn nearest_frame_rate(limit: Option<u32>) -> Option<u32> {
    limit.map(|limit| nearest_of(FRAME_RATE_LIMITS.into_iter().flatten(), limit))
}

/// The choice nearest to `value`, the first when two are equally near. There
/// is always one; without any, `value` itself.
fn nearest_of(choices: impl IntoIterator<Item = u32>, value: u32) -> u32 {
    choices
        .into_iter()
        .min_by_key(|choice| choice.abs_diff(value))
        .unwrap_or(value)
}

/// How the window shows its pictures for the vertical sync setting. With
/// vertical sync off the game shows each picture at once where the system
/// allows it, and falls back to waiting where it does not.
pub fn present_mode(vsync: bool) -> PresentMode {
    if vsync {
        PresentMode::AutoVsync
    } else {
        PresentMode::AutoNoVsync
    }
}

/// Gives `window` the mode and the vertical sync of `settings`, with full
/// screen on `monitor`. It changes only what differs, so nothing else of the
/// window is touched.
pub(super) fn show_as(window: &mut Mut<Window>, settings: &Settings, monitor: MonitorSelection) {
    let presents = present_mode(settings.vsync);
    if window.present_mode != presents {
        window.present_mode = presents;
    }
    let full = settings.window_mode == ScreenMode::FullScreen;
    if full != matches!(window.mode, WindowMode::BorderlessFullscreen(_)) {
        window.mode = if full {
            WindowMode::BorderlessFullscreen(monitor)
        } else {
            WindowMode::Windowed
        };
    }
}

/// Keeps the window as the settings ask for. Full screen is on the monitor the
/// window is on.
pub(super) fn show_window(
    settings: Res<Settings>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    for mut window in &mut windows {
        show_as(&mut window, &settings, MonitorSelection::Current);
    }
}

/// The key switches between a window and full screen, during play and on every
/// screen, and the choice is kept as one made in the settings. A key that an
/// action is waiting for only becomes that action's key.
#[allow(
    clippy::too_many_arguments,
    reason = "a system: each argument is one thing it reads"
)]
pub(super) fn switch_with_key(
    controls: Controls,
    app: Option<Res<State<AppState>>>,
    pause: Option<Res<State<PauseState>>>,
    overlay: Option<Res<State<InGameOverlay>>>,
    presses: Option<Res<Presses>>,
    data_folder: Option<Res<DataFolder>>,
    mut settings: ResMut<Settings>,
) {
    let pressed = if player_controls(app, pause, overlay) {
        controls.just_pressed(Action::FullScreen)
    } else {
        controls.just_pressed_in_menus(Action::FullScreen)
    };
    if pressed && !waits_for_press(presses.as_deref()) {
        settings.window_mode = settings.window_mode.other();
        store_settings(data_folder.as_deref(), &settings);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{SettingsPlugin, load_settings, settings_file};
    use super::*;
    use crate::controls::bindings::{Bindings, Trigger};

    #[test]
    fn a_new_player_starts_as_the_game_spec_says() {
        // game-mechanics/GRAPHICS.md, Display settings.
        assert_eq!(ScreenMode::starting(true), ScreenMode::Window);
        assert_eq!(ScreenMode::starting(false), ScreenMode::FullScreen);
        let settings = Settings::default();
        assert_eq!(settings.render_resolution, 100);
        assert_eq!(settings.frame_rate_limit, None, "unlimited");
        assert!(!settings.vsync);
    }

    #[test]
    fn a_file_with_a_value_no_setting_offers_gives_the_nearest_choice() {
        // game-mechanics/GRAPHICS.md, Display settings: the choices.
        for (written, wanted) in [(0, 50), (84, 80), (110, 100), (160, 150), (u32::MAX, 200)] {
            assert_eq!(nearest_resolution(written), wanted, "{written}%");
        }
        for (written, wanted) in [(0, 30), (70, 60), (150, 144), (u32::MAX, 240)] {
            assert_eq!(nearest_frame_rate(Some(written)), Some(wanted), "{written}");
        }
        let file = r#"{"window_mode": "sideways", "render_resolution": 4000000000, "frame_rate_limit": 1, "volume": 35}"#;
        let read = serde_json::from_str(file).map(Settings::checked).ok();
        let wanted = Settings {
            render_resolution: 200,
            frame_rate_limit: Some(30),
            volume: 35,
            ..Settings::default().checked()
        };
        assert_eq!(read, Some(wanted));
    }

    /// An app with a primary window, `settings` and the keyboard.
    fn app_with(settings: Settings, folder: Option<DataFolder>) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(settings);
        if let Some(folder) = folder {
            app.insert_resource(folder);
        }
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.add_plugins(SettingsPlugin);
        app
    }

    fn window(app: &mut App) -> Window {
        let mut windows = app
            .world_mut()
            .query_filtered::<&Window, With<PrimaryWindow>>();
        let found = windows.iter(app.world()).next().cloned();
        assert!(found.is_some(), "there is a window");
        found.unwrap_or_default()
    }

    fn is_full(app: &mut App) -> bool {
        matches!(window(app).mode, WindowMode::BorderlessFullscreen(_))
    }

    fn press(app: &mut App, key: KeyCode) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.press(key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
        app.update();
    }

    #[test]
    fn the_window_opens_in_its_mode_and_a_change_applies_at_once() {
        let mut settings = Settings {
            window_mode: ScreenMode::FullScreen,
            vsync: true,
            ..default()
        };
        let mut app = app_with(settings, None);
        // Before the first frame, so that it does not open in the other mode.
        assert!(is_full(&mut app));
        assert_eq!(window(&mut app).present_mode, PresentMode::AutoVsync);
        settings.window_mode = ScreenMode::Window;
        settings.vsync = false;
        app.insert_resource(settings);
        app.update();
        assert!(!is_full(&mut app));
        assert_eq!(window(&mut app).present_mode, PresentMode::AutoNoVsync);
    }

    #[test]
    fn f11_switches_the_window_mode_and_the_choice_is_kept() {
        // specification/CONTROLS.md, Inventory and menu.
        let name = format!("wanderlands-settings-f11-{}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&root);
        let settings = Settings {
            window_mode: ScreenMode::Window,
            ..default()
        };
        let folder = DataFolder::open_folder(root.clone());
        let mut app = app_with(settings, Some(folder));
        for wanted in [ScreenMode::FullScreen, ScreenMode::Window] {
            press(&mut app, KeyCode::F11);
            assert_eq!(app.world().resource::<Settings>().window_mode, wanted);
            assert_eq!(is_full(&mut app), wanted == ScreenMode::FullScreen);
            let kept = load_settings(&settings_file(&root)).window_mode;
            assert_eq!(kept, wanted, "read back at the next start");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn on_a_screen_a_key_that_types_is_left_to_the_screen() {
        // specification/CONTROLS.md, Changing the keys: menus always work.
        // This app is in no world, as the main menu is.
        let mut app = app_with(Settings::default(), None);
        let before = app.world().resource::<Settings>().window_mode;
        let mut bindings = Bindings::default();
        for (key, switches) in [(KeyCode::KeyK, false), (KeyCode::F9, true)] {
            bindings.give_trigger(Action::FullScreen, Trigger::Key(key), None);
            app.insert_resource(bindings.clone());
            press(&mut app, key);
            let now = app.world().resource::<Settings>().window_mode;
            assert_eq!(now != before, switches, "{key:?}");
        }
    }
}

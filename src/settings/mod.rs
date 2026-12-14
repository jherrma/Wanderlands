//! The player's settings (`specification/MENUS.md`, Settings), kept in one
//! file at the top level of the data folder (`game-mechanics/SAVING.md`,
//! Save locations).
//!
//! So far the settings hold only vertical sync (issue #497). The file is
//! read once at start; a missing file is a new player and gives the
//! defaults, and a file that cannot be read or understood is reported in
//! the log and also gives the defaults, never a crash (rule 28). The
//! settings page writes the file whenever the player changes a setting.
//!
//! The web build has no data folder: there the settings start at their
//! defaults on every visit.

use std::io;
use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy::window::{PresentMode, PrimaryWindow};
use serde::{Deserialize, Serialize};

use crate::storage::{DataFolder, write_replacing};

/// The name of the settings file at the top level of the data folder.
pub const SETTINGS_FILE: &str = "settings.json";

/// The version of the settings file's layout. A file of another version is
/// still read: every setting it holds that this game knows is taken, and
/// every other setting starts at its default.
pub const SETTINGS_VERSION: u32 = 1;

/// The player's settings.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The layout version of the file the settings were written to.
    pub version: u32,
    /// Whether the game waits for the screen before showing each picture
    /// (vertical sync). No spec sets the starting value; it starts on, so a
    /// new player sees no tearing and the game draws no more pictures than
    /// the screen shows.
    pub vsync: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            vsync: true,
        }
    }
}

/// The settings file in the data folder `folder`.
pub fn settings_file(folder: &Path) -> PathBuf {
    folder.join(SETTINGS_FILE)
}

/// Why the settings file could not be used.
#[derive(Debug)]
pub enum SettingsError {
    /// The file exists but cannot be read.
    Read(io::Error),
    /// The file was read but does not hold settings.
    Format(serde_json::Error),
}

impl std::fmt::Display for SettingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read(error) => write!(f, "the settings file cannot be read: {error}"),
            Self::Format(error) => write!(f, "the settings file is damaged: {error}"),
        }
    }
}

impl std::error::Error for SettingsError {}

/// Reads the settings from `file`. A file that does not exist is a new
/// player: the defaults, and no error.
pub fn read_settings(file: &Path) -> Result<Settings, SettingsError> {
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Settings::default()),
        Err(error) => return Err(SettingsError::Read(error)),
    };
    serde_json::from_slice(&bytes).map_err(SettingsError::Format)
}

/// The settings in `file`, or the defaults when it cannot be used. What
/// went wrong is reported in the log.
pub fn load_settings(file: &Path) -> Settings {
    match read_settings(file) {
        Ok(settings) => settings,
        Err(error) => {
            warn!("{error}; the settings start at their defaults");
            Settings::default()
        }
    }
}

/// Writes `settings` to `file`, replacing the file only when every step
/// succeeds, so a failed write leaves the last good settings as they were.
pub fn write_settings(file: &Path, settings: &Settings) -> io::Result<()> {
    let written = Settings {
        version: SETTINGS_VERSION,
        ..*settings
    };
    let bytes = serde_json::to_vec_pretty(&written).map_err(io::Error::other)?;
    write_replacing(file, |out| out.write_all(&bytes))
}

/// Writes `settings` to the settings file of `folder`, if there is a data
/// folder that can be written. A failure is reported in the log; the
/// settings still apply for this run.
pub fn store_settings(folder: Option<&DataFolder>, settings: &Settings) {
    let Some(folder) = folder.and_then(DataFolder::folder) else {
        return;
    };
    let file = settings_file(folder);
    if let Err(error) = write_settings(&file, settings) {
        warn!("the settings are not saved to {}: {error}", file.display());
    }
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

/// Reads the settings at start and keeps them as the [`Settings`]
/// resource, and gives the window the present mode they ask for, at start
/// and whenever they change. Added after the storage plugin, whose data
/// folder it reads. A test app can insert its own [`Settings`] first; then
/// this plugin leaves them alone.
pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        if !app.world().contains_resource::<Settings>() {
            let settings = app
                .world()
                .get_resource::<DataFolder>()
                .and_then(DataFolder::folder)
                .map(|folder| load_settings(&settings_file(folder)))
                .unwrap_or_default();
            app.insert_resource(settings);
        }
        app.add_systems(Update, apply_present_mode);
    }
}

/// Gives the primary window the present mode the settings ask for. It
/// changes the window only when the mode differs, so nothing else of the
/// window is touched.
fn apply_present_mode(
    settings: Res<Settings>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    let wanted = present_mode(settings.vsync);
    for mut window in &mut windows {
        if window.present_mode != wanted {
            window.present_mode = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn vsync_on_waits_for_the_screen() {
        assert_eq!(present_mode(true), PresentMode::AutoVsync);
    }

    #[test]
    fn vsync_off_does_not_wait_for_the_screen() {
        assert_eq!(present_mode(false), PresentMode::AutoNoVsync);
    }

    #[test]
    fn the_settings_carry_the_current_version() {
        assert_eq!(Settings::default().version, SETTINGS_VERSION);
    }

    /// A test app with a primary window and `settings`.
    fn app_with(settings: Settings) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(settings)
            .add_plugins(SettingsPlugin);
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app
    }

    fn window_mode(app: &mut App) -> Option<PresentMode> {
        let mut windows = app
            .world_mut()
            .query_filtered::<&Window, With<PrimaryWindow>>();
        windows.iter(app.world()).next().map(|w| w.present_mode)
    }

    #[test]
    fn the_window_takes_the_present_mode_of_the_settings_at_start() {
        let mut app = app_with(Settings {
            vsync: false,
            ..default()
        });
        assert_eq!(window_mode(&mut app), Some(present_mode(false)));
    }

    #[test]
    fn changing_vsync_changes_the_window_without_a_restart() {
        let mut app = app_with(Settings::default());
        assert_eq!(window_mode(&mut app), Some(present_mode(true)));
        app.world_mut().resource_mut::<Settings>().vsync = false;
        app.update();
        assert_eq!(window_mode(&mut app), Some(present_mode(false)));
    }

    #[test]
    fn changing_vsync_changes_nothing_else_of_the_window() {
        let mut app = app_with(Settings::default());
        let before = {
            let mut windows = app.world_mut().query::<&Window>();
            windows.iter(app.world()).next().cloned()
        };
        app.world_mut().resource_mut::<Settings>().vsync = false;
        app.update();
        let mut windows = app.world_mut().query::<&Window>();
        let after = windows.iter(app.world()).next().cloned();
        let without_mode = |window: Option<Window>| {
            window.map(|mut window| {
                window.present_mode = PresentMode::Fifo;
                format!("{window:?}")
            })
        };
        assert!(before.is_some(), "the test app has a window");
        assert_eq!(without_mode(before), without_mode(after));
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod file_tests {
    use super::*;

    /// A fresh, empty folder for one test, under the system's temporary
    /// folder. The name keeps tests apart.
    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!(
            "wanderlands-settings-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        assert!(
            std::fs::create_dir_all(&folder).is_ok(),
            "scratch folder made"
        );
        folder
    }

    #[test]
    fn the_settings_file_is_at_the_top_level_of_the_data_folder() {
        let folder = Path::new("data");
        assert_eq!(settings_file(folder).parent(), Some(folder));
    }

    #[test]
    fn settings_read_back_as_they_were_written() {
        let root = scratch("round-trip");
        let file = settings_file(&root);
        for vsync in [false, true] {
            let settings = Settings { vsync, ..default() };
            assert!(write_settings(&file, &settings).is_ok());
            assert_eq!(read_settings(&file).ok(), Some(settings));
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_written_file_records_its_version() {
        let root = scratch("version");
        let file = settings_file(&root);
        assert!(write_settings(&file, &Settings::default()).is_ok());
        let json: Option<serde_json::Value> = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        assert_eq!(
            json.and_then(|json| json.get("version").and_then(|v| v.as_u64())),
            Some(u64::from(SETTINGS_VERSION))
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_missing_file_gives_the_defaults() {
        let root = scratch("missing");
        let file = settings_file(&root);
        assert_eq!(read_settings(&file).ok(), Some(Settings::default()));
        assert_eq!(load_settings(&file), Settings::default());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_damaged_file_gives_the_defaults_and_is_reported() {
        let root = scratch("damaged");
        let file = settings_file(&root);
        assert!(std::fs::write(&file, b"{ not settings").is_ok());
        assert!(read_settings(&file).is_err(), "the damage is reported");
        assert_eq!(load_settings(&file), Settings::default());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_file_that_cannot_be_read_gives_the_defaults() {
        let root = scratch("unreadable");
        // A folder where the file should be: it cannot be read as a file,
        // whoever runs the test.
        let file = settings_file(&root);
        assert!(std::fs::create_dir_all(&file).is_ok());
        assert!(read_settings(&file).is_err(), "the failure is reported");
        assert_eq!(load_settings(&file), Settings::default());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_setting_the_file_lacks_starts_at_its_default() {
        let root = scratch("partial");
        let file = settings_file(&root);
        assert!(std::fs::write(&file, b"{\"version\": 1}").is_ok());
        assert_eq!(load_settings(&file).vsync, Settings::default().vsync);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_plugin_reads_the_settings_of_the_data_folder_at_start() {
        let root = scratch("plugin");
        let off = Settings {
            vsync: false,
            ..default()
        };
        assert!(write_settings(&settings_file(&root), &off).is_ok());
        let mut app = App::new();
        app.insert_resource(DataFolder::Ready(root.clone()))
            .add_plugins(SettingsPlugin);
        assert_eq!(app.world().get_resource::<Settings>(), Some(&off));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_plugin_starts_at_the_defaults_without_a_data_folder() {
        let mut app = App::new();
        app.insert_resource(DataFolder::Unusable {
            folder: None,
            reason: "test".into(),
        })
        .add_plugins(SettingsPlugin);
        assert_eq!(
            app.world().get_resource::<Settings>(),
            Some(&Settings::default())
        );
    }

    #[test]
    fn storing_writes_the_settings_to_the_data_folder() {
        let root = scratch("store");
        let off = Settings {
            vsync: false,
            ..default()
        };
        store_settings(Some(&DataFolder::Ready(root.clone())), &off);
        assert_eq!(read_settings(&settings_file(&root)).ok(), Some(off));
        let _ = std::fs::remove_dir_all(root);
    }
}

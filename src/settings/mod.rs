//! The player's settings (`specification/MENUS.md`, Settings), kept in one
//! file at the top level of the data folder (`game-mechanics/SAVING.md`,
//! Save locations).
//!
//! The settings hold vertical sync (issue #497), the two distances, the
//! view distance and the simulation distance, corner shading (issue #566),
//! shadows (issue #569) and the volume of all sounds. The file is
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

/// The distances the player can choose, in chunks, both for the view
/// distance and for the simulation distance (`game-mechanics/WORLD.md`,
/// Simulation distance): the odd squares of 3 by 3 to 25 by 25 chunks around
/// the player.
pub const DISTANCE_CHOICES: [u32; 12] = [9, 25, 49, 81, 121, 169, 225, 289, 361, 441, 529, 625];

/// The distance a new player starts with, for both distances
/// (`game-mechanics/WORLD.md`, Simulation distance).
pub const STARTING_DISTANCE: u32 = 25;

/// The choice of [`DISTANCE_CHOICES`] nearest to `chunks`, the smaller one
/// when two are equally near. A settings file changed by hand, or written
/// by a game with other choices, so still gives a distance the game has.
pub fn nearest_distance(chunks: u32) -> u32 {
    DISTANCE_CHOICES
        .into_iter()
        .min_by_key(|choice| choice.abs_diff(chunks))
        .unwrap_or(STARTING_DISTANCE)
}

/// The step of the volume setting, in percent (`game-mechanics/SOUND.md`,
/// Volume setting).
pub const VOLUME_STEP: u32 = 5;

/// The loudest volume, full, in percent (`game-mechanics/SOUND.md`, Volume
/// setting). The quietest is 0, silent.
pub const MAX_VOLUME: u32 = 100;

/// The volume a new player starts with, in percent
/// (`game-mechanics/SOUND.md`, Volume setting).
pub const STARTING_VOLUME: u32 = 80;

/// The volume nearest to `percent` that the setting offers: a multiple of
/// [`VOLUME_STEP`], at most [`MAX_VOLUME`]. The lower one when two are
/// equally near. A settings file changed by hand, or written by a game with
/// other steps, so still gives a volume the game has.
pub fn nearest_volume(percent: u32) -> u32 {
    let percent = percent.min(MAX_VOLUME);
    let below = percent / VOLUME_STEP * VOLUME_STEP;
    if percent - below > VOLUME_STEP / 2 {
        below + VOLUME_STEP
    } else {
        below
    }
}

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
    /// The view distance: how far from the player the world is shown, in
    /// chunks, one of [`DISTANCE_CHOICES`] (`specification/MENUS.md`,
    /// Settings).
    pub view_distance: u32,
    /// The simulation distance: how far from the player the world keeps
    /// working, in chunks, one of [`DISTANCE_CHOICES`] and never more than
    /// the view distance. That limit is the operator's decision; no spec
    /// states it yet.
    pub simulation_distance: u32,
    /// Whether the corners of block faces are shaded darker where blocks
    /// crowd around them (`specification/MENUS.md`, Settings;
    /// `game-mechanics/LIGHT.md`, Face shading). On at the start.
    pub corner_shading: bool,
    /// Whether blocks cast shadows from the sun (`specification/MENUS.md`,
    /// Settings). Off at the start, and offered only where
    /// [`shadows_offered`] says; elsewhere the game draws no shadows,
    /// whatever the file says.
    pub shadows: bool,
    /// The loudness of all sounds, in percent: 0 (silent) to
    /// [`MAX_VOLUME`] (full), in steps of [`VOLUME_STEP`]
    /// (`specification/MENUS.md`, Settings; `game-mechanics/SOUND.md`,
    /// Volume setting).
    pub volume: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            vsync: true,
            view_distance: STARTING_DISTANCE,
            simulation_distance: STARTING_DISTANCE,
            corner_shading: true,
            shadows: false,
            volume: STARTING_VOLUME,
        }
    }
}

impl Settings {
    /// The settings with both distances and the volume made valid: each is
    /// the nearest choice, and the simulation distance is no more than the
    /// view distance.
    pub fn checked(self) -> Self {
        let view_distance = nearest_distance(self.view_distance);
        Self {
            view_distance,
            simulation_distance: nearest_distance(self.simulation_distance).min(view_distance),
            volume: nearest_volume(self.volume),
            ..self
        }
    }

    /// Whether the game draws shadows: the player asked for them, and the
    /// game offers them here.
    pub fn draws_shadows(&self) -> bool {
        self.shadows && shadows_offered()
    }

    /// Sets the view distance to the choice nearest to `chunks`. A
    /// simulation distance that would then be the larger one is lowered to
    /// it.
    pub fn set_view_distance(&mut self, chunks: u32) {
        self.view_distance = chunks;
        *self = self.checked();
    }

    /// Sets the simulation distance to the choice nearest to `chunks`, but
    /// to no more than the view distance.
    pub fn set_simulation_distance(&mut self, chunks: u32) {
        self.simulation_distance = chunks;
        *self = self.checked();
    }

    /// Sets the volume to the step nearest to `percent`, but to no more than
    /// [`MAX_VOLUME`].
    pub fn set_volume(&mut self, percent: u32) {
        self.volume = percent;
        *self = self.checked();
    }
}

/// Whether the game offers shadows: in the desktop versions only, not in
/// the web version (`specification/PLATFORMS.md`), where drawing them is too
/// slow for many browsers.
pub const fn shadows_offered() -> bool {
    !cfg!(target_arch = "wasm32")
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
    serde_json::from_slice::<Settings>(&bytes)
        .map(Settings::checked)
        .map_err(SettingsError::Format)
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
        ..settings.checked()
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
    fn a_new_player_starts_with_25_chunks_for_both_distances() {
        // game-mechanics/WORLD.md, Simulation distance.
        let settings = Settings::default();
        assert_eq!(settings.view_distance, 25);
        assert_eq!(settings.simulation_distance, 25);
    }

    #[test]
    fn the_distances_to_choose_from_are_the_odd_squares_from_3_by_3_to_25_by_25_chunks() {
        // game-mechanics/WORLD.md, Simulation distance.
        let odd_squares: Vec<u32> = (3..=25).step_by(2).map(|side| side * side).collect();
        assert_eq!(DISTANCE_CHOICES.to_vec(), odd_squares);
    }

    #[test]
    fn lowering_the_view_distance_lowers_a_larger_simulation_distance_to_it() {
        let mut settings = Settings::default();
        settings.set_view_distance(81);
        settings.set_simulation_distance(81);
        assert_eq!(settings.simulation_distance, 81);
        settings.set_view_distance(25);
        assert_eq!(
            (settings.view_distance, settings.simulation_distance),
            (25, 25)
        );
    }

    #[test]
    fn lowering_the_view_distance_leaves_a_smaller_simulation_distance_alone() {
        let mut settings = Settings::default();
        settings.set_view_distance(81);
        settings.set_simulation_distance(9);
        settings.set_view_distance(49);
        assert_eq!(
            (settings.view_distance, settings.simulation_distance),
            (49, 9)
        );
    }

    #[test]
    fn the_simulation_distance_cannot_be_set_above_the_view_distance() {
        let mut settings = Settings::default();
        settings.set_view_distance(25);
        settings.set_simulation_distance(81);
        assert_eq!(settings.simulation_distance, 25);
    }

    #[test]
    fn raising_the_view_distance_does_not_raise_the_simulation_distance() {
        let mut settings = Settings::default();
        settings.set_view_distance(9);
        settings.set_view_distance(81);
        assert_eq!(
            settings.simulation_distance, 9,
            "it stays where the clamp put it"
        );
    }

    #[test]
    fn the_simulation_distance_never_exceeds_the_view_distance_whatever_is_set() {
        // Every order of setting either distance to any number of chunks.
        let numbers = [0, 1, 9, 10, 24, 25, 37, 49, 64, 81, 82, 5_000, u32::MAX];
        for first in numbers {
            for second in numbers {
                for view_first in [true, false] {
                    let mut settings = Settings::default();
                    if view_first {
                        settings.set_view_distance(first);
                        settings.set_simulation_distance(second);
                    } else {
                        settings.set_simulation_distance(first);
                        settings.set_view_distance(second);
                    }
                    assert!(
                        settings.simulation_distance <= settings.view_distance,
                        "{settings:?}"
                    );
                    for distance in [settings.view_distance, settings.simulation_distance] {
                        assert!(DISTANCE_CHOICES.contains(&distance), "{settings:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_distance_that_is_no_choice_becomes_the_nearest_choice() {
        assert_eq!(nearest_distance(0), 9);
        assert_eq!(nearest_distance(30), 25);
        assert_eq!(nearest_distance(48), 49);
        assert_eq!(nearest_distance(u32::MAX), 625, "25 by 25, the largest");
        for choice in DISTANCE_CHOICES {
            assert_eq!(nearest_distance(choice), choice);
        }
    }

    #[test]
    fn the_volume_cannot_be_set_below_silent_or_above_full() {
        // game-mechanics/SOUND.md, Volume setting: 0% (silent) to 100% (full).
        let mut settings = Settings::default();
        settings.set_volume(0);
        assert_eq!(settings.volume, 0);
        settings.set_volume(100);
        assert_eq!(settings.volume, 100);
        settings.set_volume(105);
        assert_eq!(settings.volume, 100, "no louder than full");
        settings.set_volume(u32::MAX);
        assert_eq!(settings.volume, 100, "no louder than full");
    }

    #[test]
    fn a_volume_that_is_off_the_steps_becomes_the_nearest_step() {
        assert_eq!(nearest_volume(2), 0);
        assert_eq!(nearest_volume(3), 5);
        assert_eq!(nearest_volume(82), 80);
        assert_eq!(nearest_volume(83), 85);
        for step in 0..=20 {
            assert_eq!(nearest_volume(step * 5), step * 5);
        }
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
    fn corner_shading_is_on_for_a_new_player() {
        // specification/MENUS.md, Settings: corner shading starts on.
        assert!(Settings::default().corner_shading);
    }

    #[test]
    fn shadows_are_off_for_a_new_player() {
        // specification/MENUS.md, Settings: shadows start off.
        assert!(!Settings::default().shadows);
        assert!(!Settings::default().draws_shadows());
    }

    #[test]
    fn shadows_are_drawn_only_where_they_are_offered() {
        let asked = Settings {
            shadows: true,
            ..default()
        };
        assert_eq!(asked.draws_shadows(), shadows_offered());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_desktop_versions_offer_shadows() {
        assert!(shadows_offered());
    }

    #[test]
    fn shadows_read_back_as_they_were_written() {
        let root = scratch("round-trip-shadows");
        let file = settings_file(&root);
        for shadows in [false, true] {
            let settings = Settings {
                shadows,
                ..default()
            };
            assert!(write_settings(&file, &settings).is_ok());
            assert_eq!(read_settings(&file).ok(), Some(settings));
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn corner_shading_reads_back_as_it_was_written() {
        let root = scratch("round-trip-corner-shading");
        let file = settings_file(&root);
        for corner_shading in [false, true] {
            let settings = Settings {
                corner_shading,
                ..default()
            };
            assert!(write_settings(&file, &settings).is_ok());
            assert_eq!(read_settings(&file).ok(), Some(settings));
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_file_of_before_corner_shading_starts_it_on() {
        let root = scratch("before-corner-shading");
        let file = settings_file(&root);
        let old = b"{\"version\": 1, \"vsync\": false, \"view_distance\": 49, \"simulation_distance\": 25}";
        assert!(std::fs::write(&file, old).is_ok());
        let settings = load_settings(&file);
        assert!(settings.corner_shading);
        assert!(!settings.shadows, "shadows start off");
        assert!(!settings.vsync, "the settings the file holds are kept");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_distances_read_back_as_they_were_written() {
        let root = scratch("round-trip-distances");
        let file = settings_file(&root);
        for view_distance in DISTANCE_CHOICES {
            for simulation_distance in DISTANCE_CHOICES {
                if simulation_distance > view_distance {
                    continue;
                }
                let settings = Settings {
                    vsync: false,
                    view_distance,
                    simulation_distance,
                    ..default()
                };
                assert!(write_settings(&file, &settings).is_ok());
                assert_eq!(read_settings(&file).ok(), Some(settings));
            }
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_file_with_a_simulation_distance_above_the_view_distance_is_clamped() {
        let root = scratch("clamped");
        let file = settings_file(&root);
        let json = br#"{"version": 1, "view_distance": 25, "simulation_distance": 81}"#;
        assert!(std::fs::write(&file, json).is_ok());
        let read = load_settings(&file);
        assert_eq!((read.view_distance, read.simulation_distance), (25, 25));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_file_with_distances_the_game_does_not_offer_gives_the_nearest_choices() {
        let root = scratch("no-choice");
        let file = settings_file(&root);
        let json = br#"{"version": 1, "view_distance": 4000000000, "simulation_distance": 0}"#;
        assert!(std::fs::write(&file, json).is_ok());
        let read = load_settings(&file);
        assert_eq!((read.view_distance, read.simulation_distance), (625, 9));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_file_of_before_the_distances_starts_them_at_their_defaults() {
        let root = scratch("before-distances");
        let file = settings_file(&root);
        assert!(std::fs::write(&file, br#"{"version": 1, "vsync": false}"#).is_ok());
        let read = load_settings(&file);
        assert!(!read.vsync, "what the file holds is taken");
        assert_eq!(
            (read.view_distance, read.simulation_distance),
            (STARTING_DISTANCE, STARTING_DISTANCE)
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_new_player_starts_at_80_percent_volume() {
        // game-mechanics/SOUND.md, Volume setting: the starting value is 80%.
        assert_eq!(Settings::default().volume, 80);
    }

    #[test]
    fn the_volume_reads_back_as_it_was_written() {
        // game-mechanics/SOUND.md, Volume setting: 0% to 100% in steps of 5%.
        let root = scratch("round-trip-volume");
        let file = settings_file(&root);
        for volume in (0..=100).step_by(5) {
            let settings = Settings {
                volume,
                ..default()
            };
            assert!(write_settings(&file, &settings).is_ok());
            assert_eq!(read_settings(&file).ok(), Some(settings));
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_file_without_a_volume_starts_it_at_80_percent() {
        let root = scratch("before-volume");
        let file = settings_file(&root);
        assert!(std::fs::write(&file, br#"{"version": 1, "vsync": false}"#).is_ok());
        let read = load_settings(&file);
        assert_eq!(read.volume, 80, "game-mechanics/SOUND.md, Volume setting");
        assert!(!read.vsync, "what the file holds is taken");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_file_with_a_volume_the_game_does_not_offer_gives_a_valid_one() {
        // Steps of 5% up to 100%: off the steps the nearest step (the lower
        // one when two are equally near), above 100% full.
        let root = scratch("no-step-volume");
        let file = settings_file(&root);
        for (written, wanted) in [(42, 40), (43, 45), (1, 0), (101, 100), (4000000000u32, 100)] {
            let json = format!("{{\"version\": 1, \"volume\": {written}}}");
            assert!(std::fs::write(&file, json).is_ok());
            assert_eq!(load_settings(&file).volume, wanted, "{written}%");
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

//! The player's settings (`specification/MENUS.md`, Settings), kept in one
//! file at the top level of the data folder (`game-mechanics/SAVING.md`,
//! Save locations).
//!
//! The settings hold the window mode, the render resolution, the frame rate
//! limit (issue #1098; [`display`]), vertical sync (issue #497), the view distance, which
//! sets the simulation distance too (issue #644), corner shading (issue #566),
//! the shadows and the anti-aliasing, each switched on or off and with a
//! quality step (issues #569, #647 and #679), the volume of all sounds, the game's music (issue #1396) and
//! the mouse sensitivity (issue #646), the turn speed of a controller's right
//! stick (issue #273), the field of view (issue #828), the colour scheme of the interface (issue #875)
//! and the username (issue #1234). The file is read once at
//! start; a missing file is a new player and gives the defaults, and a file that cannot be read or understood is reported in
//! the log and also gives the defaults, never a crash (rule 28). The
//! settings page writes the file whenever the player changes a setting.

use std::io;
use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy::window::{MonitorSelection, PrimaryWindow};
use serde::{Deserialize, Serialize};

use crate::controls::bindings::Bindings;
use crate::player::username::Username;
use crate::player::view::STARTING_TURN_SPEED;
use crate::scripting::{MIB, STARTING_SCRIPT_MEMORY};
use crate::storage::{DataFolder, write_replacing};
use crate::world::simulation::{STARTING_DISTANCE, nearest_distance};
use display::{FULL_RESOLUTION, ScreenMode, nearest_frame_rate, nearest_resolution};

pub mod bindings;
pub mod display;
mod follow;

/// The name of the settings file at the top level of the data folder.
pub const SETTINGS_FILE: &str = "settings.json";

/// The version of the settings file's layout. A file of another version is
/// still read: every setting it holds that this game knows is taken, and
/// every other setting starts at its default.
pub const SETTINGS_VERSION: u32 = 1;

/// The value nearest to `value` on the ladder from `least` to `most` in steps
/// of `step`, the lower one when two are equally near. A settings file changed
/// by hand, or written by a game with other steps, so still gives a value the
/// game has.
fn nearest_step(value: u32, least: u32, most: u32, step: u32) -> u32 {
    let above = value.clamp(least, most) - least;
    let below = least + above / step * step;
    if above % step > step / 2 {
        (below + step).min(most)
    } else {
        below
    }
}

/// The step of the volume setting, in percent (`game-mechanics/SOUND.md`,
/// Loudness setting).
pub const VOLUME_STEP: u32 = 5;

/// The loudest volume, full, in percent (`game-mechanics/SOUND.md`, Loudness
/// setting). The quietest is 0, silent.
pub const MAX_VOLUME: u32 = 100;

/// The volume a new player starts with, in percent
/// (`game-mechanics/SOUND.md`, Loudness setting).
pub const STARTING_VOLUME: u32 = 80;

/// The loudness of music a new player starts with, in percent
/// (`game-mechanics/SOUND.md`, Music). Its range and steps are those of the
/// volume.
pub const STARTING_MUSIC_VOLUME: u32 = 50;

/// The volume nearest to `percent` that the setting offers: a multiple of
/// [`VOLUME_STEP`], at most [`MAX_VOLUME`].
pub fn nearest_volume(percent: u32) -> u32 {
    nearest_step(percent, 0, MAX_VOLUME, VOLUME_STEP)
}

/// The step of the mouse sensitivity, in percent of the turn per mouse
/// movement the game had before the setting existed. No spec sets the
/// sensitivity's numbers yet; the range, the step and the starting value
/// are our own pick (issue #646) until the game spec sets them (issue #653).
pub const SENSITIVITY_STEP: u32 = 10;

/// The lowest mouse sensitivity, in percent. Above zero, so the mouse always
/// turns the view.
pub const MIN_SENSITIVITY: u32 = 10;

/// The highest mouse sensitivity, in percent.
pub const MAX_SENSITIVITY: u32 = 300;

/// The mouse sensitivity a new player starts with, in percent: the turn per
/// mouse movement the game had before the setting existed.
pub const STARTING_SENSITIVITY: u32 = 100;

/// The mouse sensitivity nearest to `percent` that the setting offers: a
/// multiple of [`SENSITIVITY_STEP`] from [`MIN_SENSITIVITY`] to
/// [`MAX_SENSITIVITY`].
pub fn nearest_sensitivity(percent: u32) -> u32 {
    nearest_step(percent, MIN_SENSITIVITY, MAX_SENSITIVITY, SENSITIVITY_STEP)
}

/// The slowest turn speed of a controller's right stick the player can set, in
/// degrees per second at full push (`game-mechanics/CONTROLLER.md`).
pub const MIN_TURN_SPEED: u32 = 60;

/// The fastest turn speed the player can set, in degrees per second.
pub const MAX_TURN_SPEED: u32 = 360;

/// The step of the turn speed setting, in degrees per second. No spec sets
/// it; it is our own pick.
pub const TURN_SPEED_STEP: u32 = 10;

/// The turn speed nearest to `degrees` per second that the setting offers: a
/// multiple of [`TURN_SPEED_STEP`] from [`MIN_TURN_SPEED`] to
/// [`MAX_TURN_SPEED`].
pub fn nearest_turn_speed(degrees: u32) -> u32 {
    nearest_step(degrees, MIN_TURN_SPEED, MAX_TURN_SPEED, TURN_SPEED_STEP)
}

/// The narrowest field of view the player can set, in degrees from the
/// bottom to the top of the picture (`game-mechanics/PLAYER.md`, Field of
/// view).
pub const MIN_FIELD_OF_VIEW: u32 = 30;

/// The widest field of view the player can set, in degrees.
pub const MAX_FIELD_OF_VIEW: u32 = 110;

/// The step of the field of view setting, in degrees.
pub const FIELD_OF_VIEW_STEP: u32 = 1;

/// The field of view a new player starts with, in degrees.
pub const STARTING_FIELD_OF_VIEW: u32 = 70;

/// The field of view nearest to `degrees` that the setting offers: a step of
/// [`FIELD_OF_VIEW_STEP`] from [`MIN_FIELD_OF_VIEW`] to
/// [`MAX_FIELD_OF_VIEW`].
pub fn nearest_field_of_view(degrees: u32) -> u32 {
    nearest_step(
        degrees,
        MIN_FIELD_OF_VIEW,
        MAX_FIELD_OF_VIEW,
        FIELD_OF_VIEW_STEP,
    )
}

/// The script memory choices, in MiB, smallest first, before the largest
/// choice of the computer cuts them off (`game-mechanics/MISC.md`, Script
/// memory).
pub const SCRIPT_MEMORY_CHOICES: [u32; 9] = [16, 32, 64, 128, 256, 512, 1024, 2048, 4096];

/// The recommended minimum of the script memory, in MiB. Less may be chosen;
/// the settings then warn that scripts may be stopped.
pub const RECOMMENDED_SCRIPT_MEMORY: u32 = 64;

/// The largest script memory choice on a computer with `computer` bytes of
/// memory: the largest choice that is at most a quarter of it, or the
/// starting value when the memory is not known. A computer with less than
/// four times the smallest choice still has the smallest choice.
pub fn largest_script_memory_for(computer: Option<u64>) -> u32 {
    let Some(bytes) = computer else {
        return STARTING_SCRIPT_MEMORY;
    };
    let quarter = bytes / 4;
    SCRIPT_MEMORY_CHOICES
        .into_iter()
        .rev()
        .find(|choice| u64::from(*choice) * MIB <= quarter)
        .unwrap_or(SCRIPT_MEMORY_CHOICES[0])
}

/// How much memory this computer has, in bytes, if the game can learn it.
/// Asked once; the answer is kept for the run.
fn computer_memory() -> Option<u64> {
    static MEMORY: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *MEMORY.get_or_init(|| {
        let mut system = sysinfo::System::new();
        system.refresh_memory();
        Some(system.total_memory()).filter(|bytes| *bytes > 0)
    })
}

/// The largest script memory choice on this computer, in MiB.
pub fn largest_script_memory() -> u32 {
    largest_script_memory_for(computer_memory())
}

/// The script memory choices up to `largest`, smallest first.
pub fn script_memory_choices(largest: u32) -> Vec<u32> {
    let choices: Vec<u32> = SCRIPT_MEMORY_CHOICES
        .into_iter()
        .filter(|choice| *choice <= largest)
        .collect();
    if choices.is_empty() {
        vec![SCRIPT_MEMORY_CHOICES[0]]
    } else {
        choices
    }
}

/// The script memory a stored `mib` reads as with `largest` the largest
/// choice: the nearest choice that is not larger than it, never more than
/// `largest`; below the smallest choice, the smallest.
pub fn nearest_script_memory(mib: u32, largest: u32) -> u32 {
    let choices = script_memory_choices(largest);
    choices
        .iter()
        .rev()
        .copied()
        .find(|choice| *choice <= mib)
        .unwrap_or(choices[0])
}

/// A step of a graphics setting's quality ladder (issue #647), from off to
/// the best the setting draws; each step costs the graphics chip more than
/// the one before. What each step draws is the setting's own: see
/// `crate::render::graphics`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    #[default]
    Off,
    Low,
    Medium,
    High,
}

impl Quality {
    /// Every step, from the cheapest.
    pub const ALL: [Quality; 4] = [Quality::Off, Quality::Low, Quality::Medium, Quality::High];

    /// The steps a setting that is on chooses from: every step but off,
    /// which its switch gives (issue #679).
    pub const STEPS: [Quality; 3] = [Quality::Low, Quality::Medium, Quality::High];

    /// The step's name as the settings page shows it.
    pub fn name(self) -> &'static str {
        match self {
            Quality::Off => "Off",
            Quality::Low => "Low",
            Quality::Medium => "Medium",
            Quality::High => "High",
        }
    }
}

/// The step anti-aliasing starts at for a new player: a light one, cheap on
/// an integrated graphics chip (issue #647).
pub const STARTING_ANTI_ALIASING: Quality = Quality::Low;

/// The step shadows start at the first time a new player turns them on:
/// the cheapest (issue #679).
pub const STARTING_SHADOW_STEP: Quality = Quality::Low;

/// A graphics setting with a quality ladder and a switch of its own (issue
/// #679): whether it is on, and the step it draws while on. Turning it off
/// draws the lowest behaviour, nothing, and keeps the step, so turning it
/// on again draws the step last chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct QualitySetting {
    /// Whether the setting is on.
    pub on: bool,
    /// The step the setting draws while on: one of [`Quality::STEPS`],
    /// never off.
    pub step: Quality,
}

impl QualitySetting {
    /// The setting on at `step`, or off when `step` is off; off keeps
    /// `off_step` as the step for when it is turned on.
    pub fn at(step: Quality, off_step: Quality) -> Self {
        if step == Quality::Off {
            Self::off(off_step)
        } else {
            Self { on: true, step }
        }
    }

    /// The setting off, with `step` kept for when it is turned on.
    pub fn off(step: Quality) -> Self {
        Self {
            on: false,
            step: step.max(Quality::Low),
        }
    }

    /// What the setting draws: its step while on, off while off.
    pub fn drawn(self) -> Quality {
        if self.on { self.step } else { Quality::Off }
    }

    /// The setting with its step made valid: a step of off becomes `step`.
    fn checked(self, step: Quality) -> Self {
        if self.step == Quality::Off {
            Self { step, ..self }
        } else {
            self
        }
    }
}

/// A quality as a settings file holds it: on or off and a step (issue
/// #679), a step's name from before the switches (issue #647), or on or off
/// from before the ladders. Anything else is no quality.
#[derive(Deserialize)]
#[serde(untagged)]
enum WrittenQuality {
    OnOff(bool),
    Name(String),
    Switched { on: bool, step: String },
    Other(serde::de::IgnoredAny),
}

/// The step named `name`, any case, if it is one.
fn named_step(name: &str) -> Option<Quality> {
    Quality::ALL
        .into_iter()
        .find(|quality| quality.name().eq_ignore_ascii_case(name))
}

impl WrittenQuality {
    /// The setting written, if it is one: a lone on stands for `on`, and a
    /// setting that is off, or whose step is unknown, keeps `step`.
    fn setting(self, on: Quality, step: Quality) -> Option<QualitySetting> {
        match self {
            WrittenQuality::OnOff(true) => Some(QualitySetting { on: true, step: on }),
            WrittenQuality::OnOff(false) => Some(QualitySetting::off(step)),
            WrittenQuality::Name(name) => {
                named_step(&name).map(|written| QualitySetting::at(written, step))
            }
            WrittenQuality::Switched { on, step: written } => Some(QualitySetting {
                on,
                step: named_step(&written)
                    .filter(|written| *written != Quality::Off)
                    .unwrap_or(step),
            }),
            WrittenQuality::Other(_) => None,
        }
    }
}

/// The shadows of a new player: off, at [`STARTING_SHADOW_STEP`].
const STARTING_SHADOWS: QualitySetting = QualitySetting {
    on: false,
    step: STARTING_SHADOW_STEP,
};

/// The anti-aliasing of a new player: on, at [`STARTING_ANTI_ALIASING`].
const STARTING_ANTI_ALIASING_SETTING: QualitySetting = QualitySetting {
    on: true,
    step: STARTING_ANTI_ALIASING,
};

/// The shadows a settings file holds. Shadows on, from before the ladder,
/// are the shadows the game drew then, the highest step; a value that is no
/// quality starts them as for a new player, and keeps the file's other
/// settings.
fn shadows_from_file<'de, D: serde::Deserializer<'de>>(
    file: D,
) -> Result<QualitySetting, D::Error> {
    Ok(WrittenQuality::deserialize(file)?
        .setting(Quality::High, STARTING_SHADOW_STEP)
        .unwrap_or(STARTING_SHADOWS))
}

/// The anti-aliasing a settings file holds; a value that is no quality
/// starts it as for a new player.
fn anti_aliasing_from_file<'de, D: serde::Deserializer<'de>>(
    file: D,
) -> Result<QualitySetting, D::Error> {
    Ok(WrittenQuality::deserialize(file)?
        .setting(STARTING_ANTI_ALIASING, STARTING_ANTI_ALIASING)
        .unwrap_or(STARTING_ANTI_ALIASING_SETTING))
}

/// A colour scheme of the interface (`specification/INTERFACE.md`, Colour
/// schemes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColourScheme {
    /// Light glass and dark text. A new player starts with it
    /// (`game-mechanics/INTERFACE.md`, Interface: colour scheme setting).
    #[default]
    Light,
    /// Dark glass and light text.
    Dark,
}

impl ColourScheme {
    /// Both schemes, in the order of the switch in the settings.
    pub const ALL: [ColourScheme; 2] = [ColourScheme::Light, ColourScheme::Dark];

    /// The scheme's name as the settings page shows it, recorded in
    /// `FEATURE-NAMES.md`.
    pub fn name(self) -> &'static str {
        match self {
            ColourScheme::Light => "Light",
            ColourScheme::Dark => "Dark",
        }
    }
}

/// The colour scheme a settings file holds; a value that is no scheme starts
/// it as for a new player, and keeps the file's other settings.
fn colour_scheme_from_file<'de, D: serde::Deserializer<'de>>(
    file: D,
) -> Result<ColourScheme, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Written {
        Scheme(ColourScheme),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Written::deserialize(file)? {
        Written::Scheme(scheme) => scheme,
        Written::Other(_) => ColourScheme::default(),
    })
}

/// The username a settings file holds; a value that is none is none, and keeps
/// the file's other settings.
fn username_from_file<'de, D: serde::Deserializer<'de>>(
    file: D,
) -> Result<Option<Username>, D::Error> {
    let written = serde_json::Value::deserialize(file)?;
    Ok(written.as_str().and_then(Username::new))
}

/// The player's settings.
#[derive(Resource, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The layout version of the file the settings were written to.
    pub version: u32,
    /// The colour scheme of the interface (`specification/MENUS.md`,
    /// Settings). A file written before the setting existed starts it as for
    /// a new player.
    #[serde(deserialize_with = "colour_scheme_from_file")]
    pub colour_scheme: ColourScheme,
    /// The window mode: a window or borderless full screen
    /// (`specification/MENUS.md`, Settings). A file written before the setting
    /// existed starts it as for a new player.
    #[serde(deserialize_with = "display::screen_mode_from_file")]
    pub window_mode: ScreenMode,
    /// The render resolution: how finely the world is drawn, in percent of the
    /// window's width and height, one of [`display::RENDER_RESOLUTIONS`].
    pub render_resolution: u32,
    /// The most pictures a second the game draws, one of
    /// [`display::FRAME_RATE_LIMITS`]; unlimited without one.
    pub frame_rate_limit: Option<u32>,
    /// Whether the game waits for the screen before showing each picture
    /// (vertical sync). Off for a new player (`game-mechanics/GRAPHICS.md`,
    /// Display settings).
    pub vsync: bool,
    /// The view distance: how far from the player the world is shown, in
    /// chunks, one of [`DISTANCE_CHOICES`](crate::world::simulation::DISTANCE_CHOICES) (`specification/MENUS.md`,
    /// Settings). It is the simulation distance too: see
    /// [`Settings::simulation_distance`]. A file written while the
    /// simulation distance was a setting of its own still reads; its
    /// simulation distance is ignored.
    pub view_distance: u32,
    /// Whether the corners of block faces are shaded darker where blocks
    /// crowd around them (`specification/MENUS.md`, Settings;
    /// `game-mechanics/LIGHT.md`, Face shading). On at the start.
    pub corner_shading: bool,
    /// Whether, and how well, blocks cast shadows from the sun
    /// (`specification/MENUS.md`, Settings). Off at the start. A file
    /// written while shadows were
    /// on or off reads on as [`Quality::High`], the shadows the game drew
    /// then; a file written while the setting was a ladder without a switch
    /// reads off as off and any other step as on at that step.
    #[serde(deserialize_with = "shadows_from_file")]
    pub shadows: QualitySetting,
    /// Whether, and how, the edges of what is drawn are smoothed
    /// (`specification/MENUS.md`, Settings). On at
    /// [`STARTING_ANTI_ALIASING`] at the start, a light one for an
    /// integrated graphics chip.
    #[serde(deserialize_with = "anti_aliasing_from_file")]
    pub anti_aliasing: QualitySetting,
    /// The loudness of all sounds, in percent: 0 (silent) to
    /// [`MAX_VOLUME`] (full), in steps of [`VOLUME_STEP`]
    /// (`specification/MENUS.md`, Settings; `game-mechanics/SOUND.md`,
    /// Loudness setting).
    pub volume: u32,
    /// Whether the game's own music plays, the main menu theme included
    /// (`specification/SOUND.md`, Music). On for a new player.
    pub game_music: bool,
    /// The loudness of music, apart from that of the sounds, in percent, in
    /// the range and the steps of [`Settings::volume`]
    /// (`game-mechanics/SOUND.md`, Music). A file written before the setting
    /// existed starts it at [`STARTING_MUSIC_VOLUME`].
    pub music_volume: u32,
    /// How far the view turns for one movement of the mouse, in percent of
    /// the turn the game had before the setting existed: [`MIN_SENSITIVITY`]
    /// to [`MAX_SENSITIVITY`] in steps of [`SENSITIVITY_STEP`]
    /// (`specification/MENUS.md`, Settings). A file written before the
    /// setting existed starts it at [`STARTING_SENSITIVITY`].
    pub mouse_sensitivity: u32,
    /// How fast the right stick of a controller turns the view at full push,
    /// in degrees per second: [`MIN_TURN_SPEED`] to [`MAX_TURN_SPEED`] in
    /// steps of [`TURN_SPEED_STEP`] (`specification/MENUS.md`, Settings;
    /// `game-mechanics/CONTROLLER.md`). A file written before the setting
    /// existed starts it at [`STARTING_TURN_SPEED`].
    pub controller_turn_speed: u32,
    /// The field of view: the angle the view of play shows from the bottom
    /// to the top of the picture, in degrees, [`MIN_FIELD_OF_VIEW`] to
    /// [`MAX_FIELD_OF_VIEW`] in steps of [`FIELD_OF_VIEW_STEP`]
    /// (`specification/MENUS.md`, Settings; `game-mechanics/PLAYER.md`,
    /// Field of view). A file written before the setting existed starts it
    /// at [`STARTING_FIELD_OF_VIEW`].
    pub field_of_view: u32,
    /// The script memory: how much memory all scripts may use together, in
    /// MiB, one of the choices up to the largest this computer allows
    /// (`specification/MENUS.md`, Settings; `game-mechanics/MISC.md`, Script
    /// memory). A file written before the setting existed starts it at
    /// [`STARTING_SCRIPT_MEMORY`].
    pub script_memory: u32,
    /// The name the player joins the worlds of others under
    /// (`specification/MULTIPLAYER.md`, Username). A new player has none.
    #[serde(deserialize_with = "username_from_file")]
    pub username: Option<Username>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            colour_scheme: ColourScheme::default(),
            window_mode: ScreenMode::default(),
            render_resolution: FULL_RESOLUTION,
            frame_rate_limit: None,
            vsync: false,
            view_distance: STARTING_DISTANCE,
            corner_shading: true,
            shadows: STARTING_SHADOWS,
            anti_aliasing: STARTING_ANTI_ALIASING_SETTING,
            volume: STARTING_VOLUME,
            game_music: true,
            music_volume: STARTING_MUSIC_VOLUME,
            mouse_sensitivity: STARTING_SENSITIVITY,
            controller_turn_speed: STARTING_TURN_SPEED,
            field_of_view: STARTING_FIELD_OF_VIEW,
            script_memory: STARTING_SCRIPT_MEMORY,
            username: None,
        }
    }
}

impl Settings {
    /// The settings with the render resolution, the frame rate limit, the view
    /// distance, the volume, the loudness of music, the mouse sensitivity, the controller turn speed, the field of view and the script memory made valid, each
    /// the nearest choice, and with a quality step that is off replaced by
    /// the starting step.
    pub fn checked(&self) -> Self {
        Self {
            shadows: self.shadows.checked(STARTING_SHADOW_STEP),
            anti_aliasing: self.anti_aliasing.checked(STARTING_ANTI_ALIASING),
            render_resolution: nearest_resolution(self.render_resolution),
            frame_rate_limit: nearest_frame_rate(self.frame_rate_limit),
            view_distance: nearest_distance(self.view_distance),
            volume: nearest_volume(self.volume),
            music_volume: nearest_volume(self.music_volume),
            mouse_sensitivity: nearest_sensitivity(self.mouse_sensitivity),
            controller_turn_speed: nearest_turn_speed(self.controller_turn_speed),
            field_of_view: nearest_field_of_view(self.field_of_view),
            script_memory: nearest_script_memory(self.script_memory, largest_script_memory()),
            ..self.clone()
        }
    }

    /// Sets the script memory to the choice for `mib`: the nearest choice
    /// not larger than it, within the choices of this computer.
    pub fn set_script_memory(&mut self, mib: u32) {
        self.script_memory = mib;
        *self = self.checked();
    }

    /// The script memory as the scripts are held to it, in bytes.
    pub fn script_memory_bytes(&self) -> u64 {
        u64::from(nearest_script_memory(
            self.script_memory,
            largest_script_memory(),
        )) * MIB
    }

    /// The shadows the game draws: those the player asked for.
    pub fn drawn_shadows(&self) -> Quality {
        self.shadows.drawn()
    }

    /// Sets the view distance, and with it the simulation distance, to the
    /// choice nearest to `chunks`.
    pub fn set_view_distance(&mut self, chunks: u32) {
        self.view_distance = chunks;
        *self = self.checked();
    }

    /// The simulation distance: how far from the player the world keeps
    /// working, in chunks. It is not a choice of its own; it follows the
    /// view distance (`game-mechanics/WORLD.md`, Simulation distance).
    pub fn simulation_distance(&self) -> u32 {
        nearest_distance(self.view_distance)
    }

    /// Sets the volume to the step nearest to `percent`, but to no more than
    /// [`MAX_VOLUME`].
    pub fn set_volume(&mut self, percent: u32) {
        self.volume = percent;
        *self = self.checked();
    }

    /// Sets the loudness of music to the step nearest to `percent`, but to no
    /// more than [`MAX_VOLUME`].
    pub fn set_music_volume(&mut self, percent: u32) {
        self.music_volume = percent;
        *self = self.checked();
    }

    /// Sets the mouse sensitivity to the step nearest to `percent`, within
    /// its range.
    pub fn set_mouse_sensitivity(&mut self, percent: u32) {
        self.mouse_sensitivity = percent;
        *self = self.checked();
    }

    /// Sets the turn speed of a controller's right stick to the step nearest to
    /// `degrees` per second, within its range.
    pub fn set_controller_turn_speed(&mut self, degrees: u32) {
        self.controller_turn_speed = degrees;
        *self = self.checked();
    }

    /// How fast a controller's right stick turns the view at full push, in
    /// radians per second.
    pub fn stick_turn_radians(&self) -> f32 {
        (nearest_turn_speed(self.controller_turn_speed) as f32).to_radians()
    }

    /// Sets the field of view to the step nearest to `degrees`, within its
    /// range.
    pub fn set_field_of_view(&mut self, degrees: u32) {
        self.field_of_view = degrees;
        *self = self.checked();
    }

    /// The field of view of the camera of play, from the bottom to the top
    /// of the picture, in radians.
    pub fn field_of_view_radians(&self) -> f32 {
        (nearest_field_of_view(self.field_of_view) as f32).to_radians()
    }

    /// How many times as far one mouse movement turns the view as it did
    /// before the setting existed.
    pub fn mouse_turn_factor(&self) -> f32 {
        nearest_sensitivity(self.mouse_sensitivity) as f32 / 100.0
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
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(Settings::default().checked());
        }
        Err(error) => return Err(SettingsError::Read(error)),
    };
    serde_json::from_slice::<Settings>(&bytes)
        .map(|settings| settings.checked())
        .map_err(SettingsError::Format)
}

/// The settings in `file`, or the defaults when it cannot be used. What
/// went wrong is reported in the log.
pub fn load_settings(file: &Path) -> Settings {
    match read_settings(file) {
        Ok(settings) => settings,
        Err(error) => {
            warn!("{error}; the settings start at their defaults");
            Settings::default().checked()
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

/// Reads the settings and the key bindings at start and keeps them as the
/// [`Settings`] and [`Bindings`] resources, hands the rules of the game what
/// the settings say of them, and gives the window the mode and the vertical sync they ask for,
/// before it opens and whenever they change. Added after the window plugin and
/// the storage plugin, whose data folder it reads. A test app can insert its own first; then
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
                .unwrap_or_else(|| Settings::default().checked());
            app.insert_resource(settings);
        }
        if !app.world().contains_resource::<Bindings>() {
            let bindings = bindings::load_bindings(app.world().get_resource::<DataFolder>());
            app.insert_resource(bindings);
        }
        follow::build(app);
        let settings = app.world().resource::<Settings>().clone();
        let mut windows = app
            .world_mut()
            .query_filtered::<&mut Window, With<PrimaryWindow>>();
        for mut window in windows.iter_mut(app.world_mut()) {
            display::show_as(&mut window, &settings, MonitorSelection::Primary);
        }
        app.add_systems(
            Update,
            (display::switch_with_key, display::show_window).chain(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::simulation::DISTANCE_CHOICES;

    #[test]
    fn a_new_player_starts_with_25_chunks_for_both_distances() {
        // game-mechanics/WORLD.md, Simulation distance.
        let settings = Settings::default();
        assert_eq!(settings.view_distance, 25);
        assert_eq!(settings.simulation_distance(), 25);
    }

    #[test]
    fn setting_the_view_distance_sets_the_simulation_distance_too() {
        // game-mechanics/WORLD.md, Simulation distance: the view distance is
        // the player's only choice; the simulation distance follows it.
        let mut settings = Settings::default();
        for chunks in DISTANCE_CHOICES
            .into_iter()
            .chain(DISTANCE_CHOICES.into_iter().rev())
        {
            settings.set_view_distance(chunks);
            assert_eq!(
                (settings.view_distance, settings.simulation_distance()),
                (chunks, chunks)
            );
        }
    }

    #[test]
    fn the_volume_cannot_be_set_below_silent_or_above_full() {
        // game-mechanics/SOUND.md, Loudness setting: 0% (silent) to 100% (full).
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
    fn a_new_player_turns_the_view_as_far_as_before_the_setting_existed() {
        // Issue #646: the starting mouse sensitivity keeps the turn per mouse
        // movement the game had, and lies inside the range offered.
        let settings = Settings::default();
        assert_eq!(settings.mouse_turn_factor(), 1.0);
        assert!((MIN_SENSITIVITY..=MAX_SENSITIVITY).contains(&settings.mouse_sensitivity));
    }

    #[test]
    fn a_higher_mouse_sensitivity_turns_the_view_further() {
        let mut settings = Settings::default();
        let mut factors = Vec::new();
        for percent in (MIN_SENSITIVITY..=MAX_SENSITIVITY).step_by(SENSITIVITY_STEP as usize) {
            settings.set_mouse_sensitivity(percent);
            factors.push(settings.mouse_turn_factor());
        }
        assert!(factors.len() > 2, "more than two choices");
        assert!(factors[0] > 0.0, "the lowest sensitivity still turns");
        assert!(
            factors.windows(2).all(|pair| pair[0] < pair[1]),
            "{factors:?}"
        );
    }

    #[test]
    fn the_field_of_view_starts_at_70_and_runs_from_30_to_110_degrees_in_steps_of_1() {
        // game-mechanics/PLAYER.md, Field of view.
        let mut settings = Settings::default();
        assert_eq!(settings.field_of_view, 70, "the starting value");
        for degrees in 30..=110 {
            settings.set_field_of_view(degrees);
            assert_eq!(
                settings.field_of_view, degrees,
                "every whole degree is offered"
            );
        }
        settings.set_field_of_view(29);
        assert_eq!(settings.field_of_view, 30, "no narrower than 30 degrees");
        settings.set_field_of_view(0);
        assert_eq!(settings.field_of_view, 30, "no narrower than 30 degrees");
        settings.set_field_of_view(111);
        assert_eq!(settings.field_of_view, 110, "no wider than 110 degrees");
        settings.set_field_of_view(u32::MAX);
        assert_eq!(settings.field_of_view, 110, "no wider than 110 degrees");
    }
}

#[cfg(test)]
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
    fn settings_read_back_as_they_were_written() {
        // Every setting off its starting value, so that one that is not
        // written or not read shows; and the starting values themselves.
        let start = Settings::default();
        let changed = Settings {
            window_mode: start.window_mode.other(),
            render_resolution: 70,
            frame_rate_limit: Some(144),
            vsync: !start.vsync,
            view_distance: crate::world::simulation::DISTANCE_CHOICES[0],
            corner_shading: !start.corner_shading,
            shadows: QualitySetting {
                on: !start.shadows.on,
                step: Quality::High,
            },
            anti_aliasing: QualitySetting {
                on: !start.anti_aliasing.on,
                step: Quality::High,
            },
            volume: 35,
            game_music: !start.game_music,
            music_volume: 65,
            mouse_sensitivity: MAX_SENSITIVITY,
            controller_turn_speed: MAX_TURN_SPEED,
            field_of_view: MAX_FIELD_OF_VIEW,
            script_memory: SCRIPT_MEMORY_CHOICES[0],
            username: Username::new("Anna"),
            ..start.clone()
        };
        assert!(
            changed.window_mode != start.window_mode
                && changed.render_resolution != start.render_resolution
                && changed.frame_rate_limit != start.frame_rate_limit
                && changed.vsync != start.vsync
                && changed.view_distance != start.view_distance
                && changed.corner_shading != start.corner_shading
                && changed.shadows.step != start.shadows.step
                && changed.anti_aliasing.step != start.anti_aliasing.step
                && changed.volume != start.volume
                && changed.game_music != start.game_music
                && changed.music_volume != start.music_volume
                && changed.mouse_sensitivity != start.mouse_sensitivity
                && changed.controller_turn_speed != start.controller_turn_speed
                && changed.field_of_view != start.field_of_view
                && changed.script_memory != start.script_memory
                && changed.username != start.username,
            "every setting is off its starting value"
        );
        let root = scratch("round-trip");
        let file = settings_file(&root);
        for settings in [changed, start] {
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
        assert!(!Settings::default().shadows.on);
        assert_eq!(Settings::default().shadows.drawn(), Quality::Off);
        assert_eq!(Settings::default().drawn_shadows(), Quality::Off);
    }

    #[test]
    fn anti_aliasing_starts_low_for_an_integrated_graphics_chip() {
        // Issue #647: the defaults suit an integrated graphics chip: some
        // smoothing, but not the costliest.
        let starting = Settings::default().anti_aliasing.drawn();
        assert_eq!(starting, STARTING_ANTI_ALIASING);
        assert!(Quality::Off < starting && starting < Quality::High);
    }

    #[test]
    fn the_file_names_the_quality_steps_in_words() {
        let root = scratch("quality-words");
        let file = settings_file(&root);
        let settings = Settings {
            shadows: QualitySetting {
                on: false,
                step: Quality::Medium,
            },
            anti_aliasing: QualitySetting {
                on: true,
                step: Quality::High,
            },
            ..default()
        };
        assert!(write_settings(&file, &settings).is_ok());
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let json: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        assert_eq!(json["shadows"]["on"], false, "{text}");
        assert_eq!(json["shadows"]["step"], "medium", "{text}");
        assert_eq!(json["anti_aliasing"]["on"], true, "{text}");
        assert_eq!(json["anti_aliasing"]["step"], "high", "{text}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_file_of_before_the_ladders_keeps_its_shadows_and_starts_anti_aliasing_low() {
        // A file written while shadows were on or off (issue #569): on reads
        // as the shadows the game drew then, the highest step; off stays off.
        // Everything else the file holds is kept.
        let root = scratch("before-ladders");
        let file = settings_file(&root);
        for (on, wanted) in [(true, Quality::High), (false, Quality::Off)] {
            let old = format!(
                "{{\"version\": 1, \"vsync\": true, \"view_distance\": 49, \"corner_shading\": false, \"shadows\": {on}, \"volume\": 40, \"mouse_sensitivity\": 150}}"
            );
            assert!(std::fs::write(&file, old).is_ok());
            assert!(read_settings(&file).is_ok(), "the file is understood");
            let read = load_settings(&file);
            assert_eq!(read.shadows.drawn(), wanted, "shadows {on}");
            assert_eq!(read.anti_aliasing, Settings::default().anti_aliasing);
            assert_eq!(
                (
                    read.vsync,
                    read.view_distance,
                    read.corner_shading,
                    read.volume,
                    read.mouse_sensitivity
                ),
                (true, 49, false, 40, 150)
            );
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_quality_the_game_does_not_know_starts_at_its_default_and_keeps_the_rest() {
        let root = scratch("unknown-quality");
        let file = settings_file(&root);
        for written in ["\"ultra\"", "7", "null", "[1]"] {
            let json = format!(
                "{{\"version\": 1, \"vsync\": true, \"shadows\": {written}, \"anti_aliasing\": {written}}}"
            );
            assert!(std::fs::write(&file, json).is_ok());
            assert!(read_settings(&file).is_ok(), "{written} is not damage");
            let read = load_settings(&file);
            assert_eq!(read.shadows, Settings::default().shadows, "{written}");
            assert_eq!(
                read.anti_aliasing,
                Settings::default().anti_aliasing,
                "{written}"
            );
            assert!(read.vsync, "the other settings are kept");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_file_of_before_the_switches_keeps_each_step_and_reads_off_as_switched_off() {
        // Issue #679: a file written while the settings were ladders from
        // off to high still loads. A step above off is the setting on at that
        // step; off is the setting off, at the step a new player has.
        let root = scratch("before-switches");
        let file = settings_file(&root);
        for written in Quality::ALL {
            let json = format!(
                "{{\"version\": 1, \"vsync\": true, \"shadows\": \"{0}\", \"anti_aliasing\": \"{0}\"}}",
                written.name().to_lowercase()
            );
            assert!(std::fs::write(&file, json).is_ok());
            assert!(read_settings(&file).is_ok(), "{written:?} is understood");
            let read = load_settings(&file);
            assert_eq!(read.shadows.drawn(), written, "{written:?}");
            assert_eq!(read.anti_aliasing.drawn(), written, "{written:?}");
            if written == Quality::Off {
                assert_eq!(read.shadows, Settings::default().shadows);
                assert_eq!(read.anti_aliasing.step, STARTING_ANTI_ALIASING);
            }
            assert!(read.vsync, "the other settings are kept");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_switched_setting_whose_step_is_off_or_unknown_keeps_its_switch_and_the_starting_step() {
        let root = scratch("switched-bad-step");
        let file = settings_file(&root);
        for on in [false, true] {
            for step in ["off", "ultra"] {
                let json = format!(
                    "{{\"shadows\": {{\"on\": {on}, \"step\": \"{step}\"}}, \"anti_aliasing\": {{\"on\": {on}, \"step\": \"{step}\"}}}}"
                );
                assert!(std::fs::write(&file, json).is_ok());
                let read = load_settings(&file);
                assert_eq!(
                    read.shadows,
                    QualitySetting {
                        on,
                        step: STARTING_SHADOW_STEP
                    },
                    "{on} {step}"
                );
                assert_eq!(
                    read.anti_aliasing,
                    QualitySetting {
                        on,
                        step: STARTING_ANTI_ALIASING
                    },
                    "{on} {step}"
                );
            }
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_file_with_its_own_simulation_distance_is_still_read_and_it_follows_the_view() {
        // A file written while the simulation distance was a setting of
        // its own: every other setting is kept, and the simulation
        // distance follows the view distance, whatever the file says.
        let root = scratch("separate-simulation");
        let file = settings_file(&root);
        for json in [
            br#"{"version": 1, "vsync": true, "view_distance": 49, "simulation_distance": 9}"#
                .as_slice(),
            br#"{"version": 1, "vsync": true, "view_distance": 49, "simulation_distance": 81}"#
                .as_slice(),
        ] {
            assert!(std::fs::write(&file, json).is_ok());
            let read = read_settings(&file);
            assert!(read.is_ok(), "{read:?}");
            let read = load_settings(&file);
            assert!(read.vsync, "the other settings are kept");
            assert_eq!((read.view_distance, read.simulation_distance()), (49, 49));
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_file_with_a_view_distance_the_game_does_not_offer_gives_the_nearest_choice() {
        let root = scratch("no-choice");
        let file = settings_file(&root);
        let json = br#"{"version": 1, "view_distance": 4000000000}"#;
        assert!(std::fs::write(&file, json).is_ok());
        let read = load_settings(&file);
        assert_eq!((read.view_distance, read.simulation_distance()), (625, 625));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_new_player_starts_at_80_percent_volume() {
        // game-mechanics/SOUND.md, Loudness setting: the starting value is 80%.
        assert_eq!(Settings::default().volume, 80);
    }

    #[test]
    fn music_is_on_for_a_new_player_at_50_percent() {
        // specification/SOUND.md, Music, Settings; game-mechanics/SOUND.md, Music.
        let start = Settings::default();
        assert_eq!((start.game_music, start.music_volume), (true, 50));
    }

    #[test]
    fn a_file_with_a_volume_the_game_does_not_offer_gives_a_valid_one() {
        // Steps of 5% up to 100%: off the steps the nearest step (the lower
        // one when two are equally near), above 100% full.
        let root = scratch("no-step-volume");
        let file = settings_file(&root);
        for (written, wanted) in [(42, 40), (43, 45), (1, 0), (101, 100), (4000000000u32, 100)] {
            let json = format!("{{\"volume\": {written}, \"music_volume\": {written}}}");
            assert!(std::fs::write(&file, json).is_ok());
            let read = load_settings(&file);
            assert_eq!(read.volume, wanted, "{written}%");
            assert_eq!(read.music_volume, wanted, "{written}% of music");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_file_with_a_mouse_sensitivity_the_game_does_not_offer_gives_a_valid_one() {
        let root = scratch("no-step-sensitivity");
        let file = settings_file(&root);
        for written in [0, 1, MAX_SENSITIVITY + 1, u32::MAX] {
            let json = format!("{{\"version\": 1, \"mouse_sensitivity\": {written}}}");
            assert!(std::fs::write(&file, json).is_ok());
            let read = load_settings(&file).mouse_sensitivity;
            assert!(
                (MIN_SENSITIVITY..=MAX_SENSITIVITY).contains(&read)
                    && read.is_multiple_of(SENSITIVITY_STEP),
                "{written}% read as {read}%"
            );
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_file_with_a_controller_turn_speed_the_game_does_not_offer_gives_a_valid_one() {
        // game-mechanics/CONTROLLER.md: 60 to 360 degrees per second, 180 at
        // the start. A value that is no number is damage: reported, and the
        // settings start at their defaults.
        let root = scratch("no-step-turn-speed");
        let file = settings_file(&root);
        for (written, wanted) in [
            ("0", 60),
            ("59", 60),
            ("361", 360),
            ("4294967295", 360),
            ("-1", 180),
            ("\"fast\"", 180),
        ] {
            let json = format!("{{\"version\": 1, \"controller_turn_speed\": {written}}}");
            assert!(std::fs::write(&file, json).is_ok());
            assert_eq!(
                load_settings(&file).controller_turn_speed,
                wanted,
                "{written}"
            );
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_file_from_before_the_field_of_view_starts_it_at_70_degrees_and_keeps_the_rest() {
        // specification/MENUS.md, Settings, and game-mechanics/PLAYER.md,
        // Field of view: the starting value is 70 degrees.
        let root = scratch("before-field-of-view");
        let file = settings_file(&root);
        let old = br#"{"version": 1, "vsync": true, "view_distance": 49, "volume": 40, "mouse_sensitivity": 150}"#;
        assert!(std::fs::write(&file, old).is_ok());
        assert!(read_settings(&file).is_ok(), "the file is understood");
        let read = load_settings(&file);
        assert_eq!(read.field_of_view, 70);
        assert_eq!(
            (
                read.vsync,
                read.view_distance,
                read.volume,
                read.mouse_sensitivity
            ),
            (true, 49, 40, 150),
            "the other settings are kept"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_file_with_a_script_memory_that_is_no_choice_reads_as_the_nearest_smaller_choice() {
        // game-mechanics/MISC.md, Script memory: the nearest choice not larger than the value,
        // never more than the largest choice; below the smallest choice, the smallest.
        let root = scratch("no-choice-script-memory");
        let file = settings_file(&root);
        let largest = largest_script_memory();
        for (written, wanted) in [
            (100, 64.min(largest)),
            (64, 64.min(largest)),
            (1, 16),
            (0, 16),
            (u32::MAX, largest),
        ] {
            let json = format!("{{\"version\": 1, \"script_memory\": {written}}}");
            assert!(std::fs::write(&file, json).is_ok());
            assert_eq!(load_settings(&file).script_memory, wanted, "{written} MiB");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_largest_script_memory_is_at_most_a_quarter_of_the_computers_memory() {
        // game-mechanics/MISC.md, Script memory: the largest choice is at most a quarter of the
        // computer's memory; where that cannot be learned, it is the starting value, 256 MiB.
        const GIB: u64 = 1024 * MIB;
        assert_eq!(largest_script_memory_for(None), 256);
        for (computer, wanted) in [
            (64 * GIB, 4096),
            (16 * GIB, 4096),
            (15 * GIB, 2048),
            (4 * GIB, 1024),
            (1000 * MIB, 128),
        ] {
            let largest = largest_script_memory_for(Some(computer));
            assert_eq!(largest, wanted, "{} MiB", computer / MIB);
            assert!(u64::from(largest) * MIB * 4 <= computer);
        }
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
    fn the_plugin_reads_the_settings_of_the_data_folder_at_start() {
        let root = scratch("plugin");
        let on = Settings {
            vsync: true,
            ..default()
        };
        assert!(write_settings(&settings_file(&root), &on).is_ok());
        let mut app = App::new();
        app.insert_resource(DataFolder::Ready(root.clone()))
            .add_plugins(SettingsPlugin);
        assert_eq!(app.world().get_resource::<Settings>(), Some(&on));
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
    fn a_new_player_starts_with_the_light_scheme() {
        // game-mechanics/INTERFACE.md, Interface: colour scheme setting.
        assert_eq!(Settings::default().colour_scheme, ColourScheme::Light);
    }

    #[test]
    fn a_damaged_colour_scheme_starts_as_for_a_new_player_and_keeps_the_rest() {
        for written in ["\"purple\"", "7", "null", "{\"dark\": true}"] {
            let file = format!("{{\"colour_scheme\": {written}, \"vsync\": true}}");
            let read = serde_json::from_str::<Settings>(&file).ok();
            assert_eq!(
                read.map(|read| (read.colour_scheme, read.vsync)),
                Some((ColourScheme::Light, true)),
                "{written}"
            );
        }
    }

    // specification/MULTIPLAYER.md, Username: a new player has none.
    #[test]
    fn a_damaged_username_is_none_and_keeps_the_rest() {
        for (written, expected) in [
            ("\"Anna_B-7\"", Some("Anna_B-7")),
            ("\"../anna\"", None),
            ("7", None),
            ("null", None),
        ] {
            let file = format!("{{\"username\": {written}, \"vsync\": true}}");
            let read = serde_json::from_str::<Settings>(&file).unwrap_or_default();
            let username = read.username.as_ref().map(Username::as_str);
            assert_eq!((username, read.vsync), (expected, true), "{written}");
        }
    }
}

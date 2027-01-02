//! The settings page (`specification/MENUS.md`, Settings), a submenu that
//! **Settings** opens from the main menu's column and from the in-game
//! menu. Its settings are split into sections by topic (issue #646), in this
//! order:
//!
//! - Input: a slider for the mouse sensitivity, in percent, one for the turn
//!   speed of a controller's right stick, in degrees per second (issue #273),
//!   and the button that opens the keys and buttons (issue #75).
//! - Sound: a slider for the loudness of all sounds, in percent
//!   (`game-mechanics/SOUND.md`, Loudness setting), the game's music, on or
//!   off, and a slider for the loudness of music, in percent (issue #1396).
//! - Graphics: the colour scheme of the interface, a switch with the two
//!   sides Light and Dark (issue #875), the window mode, a switch with the
//!   sides Window and Full screen, sliders for the render resolution, in
//!   percent, and the frame rate limit, in frames per second (issue #1098),
//!   vertical sync, on or off (issue #497), a slider for the view
//!   distance, in chunks, which sets the simulation distance too (issue
//!   #644), a slider for the field of view, in degrees (issue #828),
//!   anti-aliasing and, in the desktop versions only, shadows, each with a
//!   switch, on or off, and a step from low through medium to high (issues
//!   #569, #647 and #679), and corner shading, on or off (issue #566).
//! - Mods: a slider for the script memory with a stop for each choice, in
//!   MiB, the recommended minimum under it, and a warning when less than that
//!   is chosen (`game-mechanics/MISC.md`, Script memory; issue #859).
//! - Player: a text field for the username (issue #1234).
//!
//! The other settings come with issue #33.
//!
//! A change applies at once, without a restart, and is written to the
//! settings file straight away, so the next start reads it again.
//!
//! The page is a panel (`specification/INTERFACE.md`, Settings) with the
//! page's name, a switch with the names of the sections, the rows of the open
//! section, one row a setting, and **Back** at its foot. It opens on the
//! first section. The panel always fits the window; a section with more rows
//! than the panel shows scrolls inside it: with the mouse wheel, with its
//! scrollbar, and to the selected row when the keys move the selection.

use bevy::{
    image::ImageSampler,
    input::mouse::MouseWheel,
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{
        Activate, Button, Slider, SliderDragState, SliderRange, SliderStep, SliderThumb,
        SliderValue, TrackClick, ValueChange,
    },
};

use super::buttons::foot_button;
use super::fit::{WINDOW_ROOM, fit_window, full_size};
use super::main_menu::MenuScreen;
use super::navigation::{
    FocusShown, MenuSelection, pointer_moved, press_selected_on_confirm, select_hovered,
    selection_step, show_button_state, show_focus, side_step, stepped,
};
use super::pause_menu::PauseScreen;
use super::scrollbar::{SCROLLBAR_ROOM, rows_offset, scrollbar};
use super::slider::{place_fill, place_thumb, slider_track};
use super::submenu::{BACK_LABEL, panel_head, sized_panel, submenu_screen};
use super::switch::{
    ROW_SWITCH_HEIGHT, SECTION_SWITCH_HEIGHT, SwitchSide, switch_side, switch_track,
};
use super::text_field::{TextField, Typing, add_typing, text_field, type_key};
use crate::assets::lookup::AssetLookup;
use crate::controls::{Action, Controls, wheel_scroll};
use crate::player::username::Username;
use crate::settings::display::{
    FRAME_RATE_LIMITS, RENDER_RESOLUTIONS, ScreenMode, nearest_frame_rate, nearest_resolution,
};
use crate::settings::{
    ColourScheme, FIELD_OF_VIEW_STEP, MAX_FIELD_OF_VIEW, MAX_SENSITIVITY, MAX_TURN_SPEED,
    MAX_VOLUME, MIN_FIELD_OF_VIEW, MIN_SENSITIVITY, MIN_TURN_SPEED, Quality, QualitySetting,
    RECOMMENDED_SCRIPT_MEMORY, SENSITIVITY_STEP, Settings, TURN_SPEED_STEP, VOLUME_STEP,
    largest_script_memory, nearest_field_of_view, nearest_script_memory, nearest_sensitivity,
    nearest_turn_speed, nearest_volume, script_memory_choices, store_settings,
};
use crate::storage::DataFolder;
use crate::text::font::{interface_text, painted_text, text_font};
use crate::theme::{
    CONTENT_WIDTH, Dimmed, Edge, Fill, Ink, Paint, ROW_HEIGHT, SLOT_CORNER, SPACE_TINY, TextStyle,
    display_if, focus_ring,
};
use crate::world::simulation::DISTANCE_CHOICES;

/// The name of the settings page, and the label of the buttons that open
/// it.
pub const SETTINGS_LABEL: &str = "Settings";
/// The label of the colour scheme's row, recorded in `FEATURE-NAMES.md`.
pub const COLOUR_SCHEME_LABEL: &str = "Colour scheme";
/// The label of the window mode's row, recorded in `FEATURE-NAMES.md`.
pub const WINDOW_MODE_LABEL: &str = "Window mode";
/// The labels of the sliders. The names are recorded in
/// `FEATURE-NAMES.md`.
pub const VIEW_DISTANCE_LABEL: &str = "View distance";
pub const RENDER_RESOLUTION_LABEL: &str = "Render resolution";
pub const FRAME_RATE_LIMIT_LABEL: &str = "Frame rate limit";
pub const LOUDNESS_LABEL: &str = "Loudness";
pub const MUSIC_LOUDNESS_LABEL: &str = "Music loudness";
pub const MOUSE_SENSITIVITY_LABEL: &str = "Mouse sensitivity";
pub const CONTROLLER_TURN_SPEED_LABEL: &str = "Controller turn speed";
pub const FIELD_OF_VIEW_LABEL: &str = "Field of view";
pub const SCRIPT_MEMORY_LABEL: &str = "Script memory";
/// The row that opens the screen for changing the keys and buttons, which is
/// that screen's title too, and its button.
pub const KEYS_LABEL: &str = "Keys and buttons";
const CHANGE_LABEL: &str = "Change";
const KEYS_HINT: &str = "What every key, mouse button and controller button does.";
/// The hint lines of the settings that need one.
const COLOUR_SCHEME_HINT: &str = "Light or dark interface.";
const RENDER_RESOLUTION_HINT: &str = "How finely the world is drawn. Lower is faster.";
const FRAME_RATE_LIMIT_HINT: &str = "Lower in menus and in the background.";
const LOUDNESS_HINT: &str = "All sounds, from silent to full.";
const MUSIC_LOUDNESS_HINT: &str = "All music, apart from the sounds.";
const MOUSE_SENSITIVITY_HINT: &str = "How far the view turns for one movement of the mouse.";
const CONTROLLER_TURN_SPEED_HINT: &str =
    "How fast the right stick turns the view when pushed all the way.";
const SCRIPT_MEMORY_HINT: &str = "How much memory all scripts may use together.";
/// The two lines of the warning of a script memory below the recommended
/// minimum.
const BELOW_MINIMUM_LABEL: &str = "Below the recommended minimum.";
const BELOW_MINIMUM_HINT: &str = "Scripts may be stopped when they need more memory than this.";
/// The username's row, and what its field shows while there is none.
pub const USERNAME_LABEL: &str = "Username";
const USERNAME_HINT: &str = "At least 2 letters, digits, _ or -. Other players see it.";
const NO_USERNAME: &str = "None set";
/// The names of the sections (plain words).
pub const INPUT_LABEL: &str = "Input";
pub const SOUND_LABEL: &str = "Sound";
pub const GRAPHICS_LABEL: &str = "Graphics";
pub const MODS_LABEL: &str = "Mods";
pub const PLAYER_LABEL: &str = "Player";

/// A section of the page: the settings of one topic (issue #646).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SettingsSection {
    Input,
    Sound,
    Graphics,
    Mods,
    Player,
}

impl SettingsSection {
    /// Every section, in the order of the page.
    pub const ALL: [SettingsSection; 5] = [
        SettingsSection::Input,
        SettingsSection::Sound,
        SettingsSection::Graphics,
        SettingsSection::Mods,
        SettingsSection::Player,
    ];

    fn label(self) -> &'static str {
        match self {
            SettingsSection::Input => INPUT_LABEL,
            SettingsSection::Sound => SOUND_LABEL,
            SettingsSection::Graphics => GRAPHICS_LABEL,
            SettingsSection::Mods => MODS_LABEL,
            SettingsSection::Player => PLAYER_LABEL,
        }
    }

    /// The rows of the section, in the order of the page.
    fn rows(self) -> Vec<SettingsAction> {
        match self {
            SettingsSection::Input => vec![
                SettingsAction::Slider(SliderKind::MouseSensitivity),
                SettingsAction::Slider(SliderKind::ControllerTurnSpeed),
                SettingsAction::KeysAndButtons,
            ],
            SettingsSection::Sound => vec![
                SettingsAction::Slider(SliderKind::Loudness),
                SettingsAction::Switch(Switch::GameMusic),
                SettingsAction::Slider(SliderKind::MusicLoudness),
            ],
            SettingsSection::Graphics => [
                SettingsAction::ColourScheme,
                SettingsAction::WindowMode,
                SettingsAction::Slider(SliderKind::RenderResolution),
                SettingsAction::Slider(SliderKind::FrameRateLimit),
                SettingsAction::Switch(Switch::Vsync),
                SettingsAction::Slider(SliderKind::ViewDistance),
                SettingsAction::Slider(SliderKind::FieldOfView),
            ]
            .into_iter()
            .chain(Ladder::offered().map(Ladder::action))
            .chain([SettingsAction::Switch(Switch::CornerShading)])
            .collect(),
            SettingsSection::Mods => vec![SettingsAction::Slider(SliderKind::ScriptMemory)],
            SettingsSection::Player => vec![SettingsAction::Username],
        }
    }
}

/// A setting that is on or off, shown with a switch: a row of its own, or
/// the switch of a ladder row (issue #679).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    /// Vertical sync (issue #497).
    Vsync,
    /// Corner shading (issue #566). The name is recorded in
    /// `FEATURE-NAMES.md`.
    CornerShading,
    /// The game's own music (issue #1396).
    GameMusic,
    /// Whether a setting with quality steps is on.
    Ladder(Ladder),
}

impl Switch {
    /// Whether the setting is on in `settings`.
    pub fn of(self, settings: &Settings) -> bool {
        match self {
            Switch::Vsync => settings.vsync,
            Switch::CornerShading => settings.corner_shading,
            Switch::GameMusic => settings.game_music,
            Switch::Ladder(ladder) => ladder.of(settings).on,
        }
    }

    /// Turns the setting over in `settings`, and nothing else; a ladder
    /// keeps its step.
    fn flip(self, settings: &mut Settings) {
        match self {
            Switch::Vsync => settings.vsync = !settings.vsync,
            Switch::CornerShading => settings.corner_shading = !settings.corner_shading,
            Switch::GameMusic => settings.game_music = !settings.game_music,
            Switch::Ladder(ladder) => {
                let setting = ladder.setting(settings);
                setting.on = !setting.on;
            }
        }
    }

    fn name(self) -> &'static str {
        match self {
            Switch::Vsync => "Vertical sync",
            Switch::CornerShading => "Corner shading",
            Switch::GameMusic => "Game music",
            Switch::Ladder(ladder) => ladder.name(),
        }
    }

    fn action(self) -> SettingsAction {
        match self {
            Switch::Ladder(ladder) => ladder.action(),
            switch => SettingsAction::Switch(switch),
        }
    }
}

/// A graphics setting with a switch and a ladder of quality steps, from low
/// to high (issues #647 and #679), shown as a row with its value, a switch of
/// the steps and a toggle. Off is the switch's, not a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ladder {
    /// How the edges of what is drawn are smoothed.
    AntiAliasing,
    /// The sun's shadows (issue #569).
    Shadows,
}

impl Ladder {
    /// The ladders, in the order of the page.
    pub fn offered() -> impl Iterator<Item = Ladder> {
        [Ladder::AntiAliasing, Ladder::Shadows].into_iter()
    }

    /// The setting in `settings`: whether it is on, and its step.
    pub fn of(self, settings: &Settings) -> QualitySetting {
        match self {
            Ladder::AntiAliasing => settings.anti_aliasing,
            Ladder::Shadows => settings.shadows,
        }
    }

    /// The setting in `settings`, to change.
    fn setting(self, settings: &mut Settings) -> &mut QualitySetting {
        match self {
            Ladder::AntiAliasing => &mut settings.anti_aliasing,
            Ladder::Shadows => &mut settings.shadows,
        }
    }

    /// Sets the step of the setting in `settings` to `step`, one of
    /// [`Quality::STEPS`]; whether it is on is kept.
    pub fn set_step(self, settings: &mut Settings, step: Quality) {
        if Quality::STEPS.contains(&step) {
            self.setting(settings).step = step;
        }
    }

    /// The step `step` steps up the ladder from that in `settings`, down
    /// when negative, held between low and high.
    fn stepped(self, settings: &Settings, step: isize) -> Quality {
        let steps = Quality::STEPS;
        let here = steps
            .iter()
            .position(|quality| *quality == self.of(settings).step)
            .unwrap_or(0) as isize;
        let at = (here + step).clamp(0, steps.len() as isize - 1) as usize;
        steps[at]
    }

    fn name(self) -> &'static str {
        match self {
            Ladder::AntiAliasing => "Anti-aliasing",
            Ladder::Shadows => "Shadows",
        }
    }

    pub fn action(self) -> SettingsAction {
        SettingsAction::Ladder(self)
    }
}

/// The hint line of a ladder's row: the setting's step while it is on, off
/// while it is off.
pub fn ladder_hint(setting: QualitySetting) -> &'static str {
    setting.drawn().name()
}

/// The text beside a distance slider.
pub fn distance_text(chunks: u32) -> String {
    format!("{chunks} chunks")
}

/// The text beside the render resolution slider, in percent.
pub fn resolution_text(percent: u32) -> String {
    format!("{percent}%")
}

/// The text beside the frame rate limit slider, in frames per second.
pub fn frame_rate_text(limit: Option<u32>) -> String {
    limit.map_or_else(|| "Unlimited".to_owned(), |limit| format!("{limit} FPS"))
}

/// The text beside a loudness slider, in percent.
pub fn loudness_text(percent: u32) -> String {
    format!("{percent}%")
}

/// The text beside the mouse sensitivity slider, in percent.
pub fn sensitivity_text(percent: u32) -> String {
    format!("{percent}%")
}

/// The text beside the controller turn speed slider, in degrees per second.
pub fn turn_speed_text(degrees: u32) -> String {
    format!("{degrees}°/s")
}

/// The text beside the field of view slider, in degrees.
pub fn field_of_view_text(degrees: u32) -> String {
    format!("{degrees}°")
}

/// The text beside the script memory slider, in MiB.
pub fn script_memory_text(mib: u32) -> String {
    format!("{mib} MiB")
}

/// The line under the script memory slider.
fn script_memory_note() -> String {
    format!("Choices in MiB. Recommended minimum: {RECOMMENDED_SCRIPT_MEMORY} MiB.")
}

/// What a slider of the page sets. Each kind has its own number of stops, one
/// for each value the setting offers, from the lowest at stop 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliderKind {
    /// The view distance, which sets the simulation distance too.
    ViewDistance,
    Loudness,
    /// The loudness of music (issue #1396).
    MusicLoudness,
    MouseSensitivity,
    /// How fast a controller's right stick turns the view (issue #273).
    ControllerTurnSpeed,
    /// The field of view of the camera of play (issue #828).
    FieldOfView,
    /// The memory all scripts may use together (issue #859).
    ScriptMemory,
    /// How finely the world is drawn (issue #1098).
    RenderResolution,
    /// The most pictures a second the game draws (issue #1098).
    FrameRateLimit,
}

/// The last stop of the view distance slider: one stop for each of
/// [`DISTANCE_CHOICES`].
const DISTANCE_LAST_STOP: usize = DISTANCE_CHOICES.len() - 1;

/// The last stop of the loudness sliders: one stop for each step from 0% to
/// [`MAX_VOLUME`].
const LOUDNESS_LAST_STOP: usize = (MAX_VOLUME / VOLUME_STEP) as usize;

/// The last stop of the mouse sensitivity slider: one stop for each step
/// from [`MIN_SENSITIVITY`] to [`MAX_SENSITIVITY`].
const SENSITIVITY_LAST_STOP: usize =
    ((MAX_SENSITIVITY - MIN_SENSITIVITY) / SENSITIVITY_STEP) as usize;

/// The last stop of the controller turn speed slider: one stop for each step
/// from [`MIN_TURN_SPEED`] to [`MAX_TURN_SPEED`].
const TURN_SPEED_LAST_STOP: usize = ((MAX_TURN_SPEED - MIN_TURN_SPEED) / TURN_SPEED_STEP) as usize;

/// The last stop of the field of view slider: one stop for each step from
/// [`MIN_FIELD_OF_VIEW`] to [`MAX_FIELD_OF_VIEW`].
const FIELD_OF_VIEW_LAST_STOP: usize =
    ((MAX_FIELD_OF_VIEW - MIN_FIELD_OF_VIEW) / FIELD_OF_VIEW_STEP) as usize;

/// The stop of the view distance slider that stands for `chunks`: its place in
/// [`DISTANCE_CHOICES`].
fn distance_stop(chunks: u32) -> usize {
    DISTANCE_CHOICES
        .iter()
        .position(|choice| *choice == chunks)
        .unwrap_or(0)
}

impl SliderKind {
    /// Every kind, in the order of their declaration.
    const ALL: [SliderKind; 9] = [
        SliderKind::ViewDistance,
        SliderKind::Loudness,
        SliderKind::MusicLoudness,
        SliderKind::MouseSensitivity,
        SliderKind::ControllerTurnSpeed,
        SliderKind::FieldOfView,
        SliderKind::ScriptMemory,
        SliderKind::RenderResolution,
        SliderKind::FrameRateLimit,
    ];

    /// The last stop of the slider.
    fn last_stop(self) -> usize {
        match self {
            SliderKind::ViewDistance => DISTANCE_LAST_STOP,
            SliderKind::Loudness | SliderKind::MusicLoudness => LOUDNESS_LAST_STOP,
            SliderKind::MouseSensitivity => SENSITIVITY_LAST_STOP,
            SliderKind::ControllerTurnSpeed => TURN_SPEED_LAST_STOP,
            SliderKind::FieldOfView => FIELD_OF_VIEW_LAST_STOP,
            SliderKind::ScriptMemory => script_memory_choices(largest_script_memory()).len() - 1,
            SliderKind::RenderResolution => RENDER_RESOLUTIONS.len() - 1,
            SliderKind::FrameRateLimit => FRAME_RATE_LIMITS.len() - 1,
        }
    }

    /// The stop of the slider that stands for the setting in `settings`.
    fn stop(self, settings: &Settings) -> usize {
        match self {
            SliderKind::ViewDistance => distance_stop(settings.view_distance),
            SliderKind::Loudness => (nearest_volume(settings.volume) / VOLUME_STEP) as usize,
            SliderKind::MusicLoudness => {
                (nearest_volume(settings.music_volume) / VOLUME_STEP) as usize
            }
            SliderKind::MouseSensitivity => {
                ((nearest_sensitivity(settings.mouse_sensitivity) - MIN_SENSITIVITY)
                    / SENSITIVITY_STEP) as usize
            }
            SliderKind::ControllerTurnSpeed => {
                ((nearest_turn_speed(settings.controller_turn_speed) - MIN_TURN_SPEED)
                    / TURN_SPEED_STEP) as usize
            }
            SliderKind::FieldOfView => {
                ((nearest_field_of_view(settings.field_of_view) - MIN_FIELD_OF_VIEW)
                    / FIELD_OF_VIEW_STEP) as usize
            }
            SliderKind::ScriptMemory => {
                let largest = largest_script_memory();
                let mib = nearest_script_memory(settings.script_memory, largest);
                script_memory_choices(largest)
                    .iter()
                    .position(|choice| *choice == mib)
                    .unwrap_or(0)
            }
            SliderKind::RenderResolution => {
                let percent = nearest_resolution(settings.render_resolution);
                (RENDER_RESOLUTIONS.iter())
                    .position(|choice| *choice == percent)
                    .unwrap_or(0)
            }
            SliderKind::FrameRateLimit => {
                let limit = nearest_frame_rate(settings.frame_rate_limit);
                (FRAME_RATE_LIMITS.iter())
                    .position(|choice| *choice == limit)
                    .unwrap_or(0)
            }
        }
    }

    /// Sets the setting in `settings` to the value of `stop`. The view
    /// distance sets the simulation distance too.
    fn set_stop(self, settings: &mut Settings, stop: usize) {
        let stop = stop.min(self.last_stop());
        match self {
            SliderKind::ViewDistance => {
                if let Some(chunks) = DISTANCE_CHOICES.get(stop) {
                    settings.set_view_distance(*chunks);
                }
            }
            SliderKind::Loudness => settings.set_volume(stop as u32 * VOLUME_STEP),
            SliderKind::MusicLoudness => settings.set_music_volume(stop as u32 * VOLUME_STEP),
            SliderKind::MouseSensitivity => {
                settings.set_mouse_sensitivity(MIN_SENSITIVITY + stop as u32 * SENSITIVITY_STEP)
            }
            SliderKind::ControllerTurnSpeed => {
                settings.set_controller_turn_speed(MIN_TURN_SPEED + stop as u32 * TURN_SPEED_STEP)
            }
            SliderKind::FieldOfView => {
                settings.set_field_of_view(MIN_FIELD_OF_VIEW + stop as u32 * FIELD_OF_VIEW_STEP)
            }
            SliderKind::ScriptMemory => {
                if let Some(mib) = script_memory_choices(largest_script_memory()).get(stop) {
                    settings.set_script_memory(*mib);
                }
            }
            SliderKind::RenderResolution => {
                if let Some(percent) = RENDER_RESOLUTIONS.get(stop) {
                    settings.render_resolution = *percent;
                }
            }
            SliderKind::FrameRateLimit => {
                if let Some(limit) = FRAME_RATE_LIMITS.get(stop) {
                    settings.frame_rate_limit = *limit;
                }
            }
        }
    }

    /// The value text beside the slider.
    fn text(self, settings: &Settings) -> String {
        match self {
            SliderKind::ViewDistance => distance_text(settings.view_distance),
            SliderKind::Loudness => loudness_text(settings.volume),
            SliderKind::MusicLoudness => loudness_text(settings.music_volume),
            SliderKind::MouseSensitivity => sensitivity_text(settings.mouse_sensitivity),
            SliderKind::ControllerTurnSpeed => turn_speed_text(settings.controller_turn_speed),
            SliderKind::FieldOfView => field_of_view_text(settings.field_of_view),
            SliderKind::ScriptMemory => script_memory_text(settings.script_memory),
            SliderKind::RenderResolution => resolution_text(settings.render_resolution),
            SliderKind::FrameRateLimit => frame_rate_text(settings.frame_rate_limit),
        }
    }

    /// The hint line of the slider's row; empty where the name says enough.
    fn hint(self) -> &'static str {
        match self {
            SliderKind::Loudness => LOUDNESS_HINT,
            SliderKind::MusicLoudness => MUSIC_LOUDNESS_HINT,
            SliderKind::MouseSensitivity => MOUSE_SENSITIVITY_HINT,
            SliderKind::ControllerTurnSpeed => CONTROLLER_TURN_SPEED_HINT,
            SliderKind::ScriptMemory => SCRIPT_MEMORY_HINT,
            SliderKind::RenderResolution => RENDER_RESOLUTION_HINT,
            SliderKind::FrameRateLimit => FRAME_RATE_LIMIT_HINT,
            SliderKind::ViewDistance | SliderKind::FieldOfView => "",
        }
    }

    /// The room for the value at the right of the slider.
    fn value_width(self) -> f32 {
        match self {
            SliderKind::Loudness | SliderKind::MusicLoudness | SliderKind::MouseSensitivity => 50.0,
            _ => 90.0,
        }
    }

    fn label(self) -> &'static str {
        match self {
            SliderKind::ViewDistance => VIEW_DISTANCE_LABEL,
            SliderKind::Loudness => LOUDNESS_LABEL,
            SliderKind::MusicLoudness => MUSIC_LOUDNESS_LABEL,
            SliderKind::MouseSensitivity => MOUSE_SENSITIVITY_LABEL,
            SliderKind::ControllerTurnSpeed => CONTROLLER_TURN_SPEED_LABEL,
            SliderKind::FieldOfView => FIELD_OF_VIEW_LABEL,
            SliderKind::ScriptMemory => SCRIPT_MEMORY_LABEL,
            SliderKind::RenderResolution => RENDER_RESOLUTION_LABEL,
            SliderKind::FrameRateLimit => FRAME_RATE_LIMIT_LABEL,
        }
    }

    fn action(self) -> SettingsAction {
        SettingsAction::Slider(self)
    }
}

/// What a row or a button of the settings page does when the player
/// activates it. A setting is added once, to its kind of row and to its
/// section's rows.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    /// The name of a section at the top of the page: opens the section. While
    /// the selection is on the names it is on that of the open section.
    Section(SettingsSection),
    /// The row of the colour scheme: activating it changes to the other
    /// scheme, and the left and right keys choose the left and the right side
    /// of its switch while it is selected.
    ColourScheme,
    /// The row of the window mode, which works as that of the colour scheme.
    WindowMode,
    /// The row of a slider. The left and right keys move the slider while
    /// it is selected.
    Slider(SliderKind),
    /// A row that turns its setting on or off. It is never the switch of a
    /// ladder, whose row is a [`SettingsAction::Ladder`].
    Switch(Switch),
    /// The row of a setting with quality steps: activating it turns the
    /// setting on or off, keeping its step. The left and right keys step it
    /// down and up while it is selected, and a side of the row's switch
    /// chooses its step.
    Ladder(Ladder),
    /// Opens the screen for changing the keys and buttons.
    KeysAndButtons,
    /// The row of the username: the keys type into its field while it is
    /// selected.
    Username,
    Back,
}

impl SettingsAction {
    /// The slider of the row, if it is a slider row.
    fn slider(self) -> Option<SliderKind> {
        match self {
            SettingsAction::Slider(kind) => Some(kind),
            _ => None,
        }
    }

    /// The switch the row turns over, if it is a switch row or a ladder row.
    fn switch(self) -> Option<Switch> {
        match self {
            SettingsAction::Switch(switch) => Some(switch),
            _ => self.ladder().map(Switch::Ladder),
        }
    }

    /// The ladder the row steps, if it is a ladder row.
    fn ladder(self) -> Option<Ladder> {
        match self {
            SettingsAction::Ladder(ladder) => Some(ladder),
            _ => None,
        }
    }
}

/// The rows and buttons the up and down keys move through while `section` is
/// open, in order: the open section's name, which stands for the switch of the
/// names, the rows of the section, and **Back**.
fn selection_order(section: SettingsSection) -> Vec<SettingsAction> {
    [SettingsAction::Section(section)]
        .into_iter()
        .chain(section.rows())
        .chain([SettingsAction::Back])
        .collect()
}

/// The section whose rows the page shows.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenSection(pub SettingsSection);

impl Default for OpenSection {
    fn default() -> Self {
        Self(SettingsSection::ALL[0])
    }
}

/// The selected button of the settings page: the one a confirm key presses.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsSelection(pub SettingsAction);

impl Default for SettingsSelection {
    fn default() -> Self {
        Self(SettingsAction::Section(OpenSection::default().0))
    }
}

impl SettingsSelection {
    /// The selection moved `step` buttons on while `section` is open,
    /// wrapping round.
    fn moved(self, step: isize, section: SettingsSection) -> Self {
        Self(stepped(&selection_order(section), self.0, step))
    }
}

impl MenuSelection for SettingsSelection {
    type Action = SettingsAction;

    fn selected(&self) -> SettingsAction {
        self.0
    }

    fn select(&mut self, action: SettingsAction) {
        self.0 = action;
    }

    /// Pointing at the name of a section does not select it: the selected name
    /// is always that of the open section, and a click opens one.
    fn is_open(&self, action: &SettingsAction) -> bool {
        !matches!(action, SettingsAction::Section(_))
    }

    /// The names of the sections are one switch.
    fn focuses(&self, action: &SettingsAction) -> bool {
        match (self.0, action) {
            (SettingsAction::Section(_), SettingsAction::Section(_)) => true,
            (selected, action) => selected == *action,
        }
    }
}

/// Whether the player comes back from the keys and buttons, so that the page
/// opens with **Change** selected.
#[derive(Resource, Debug, Default)]
pub(super) struct ReturnsFromBindings(pub bool);

/// The root of the settings page.
#[derive(Component)]
pub struct SettingsPage;

/// The panel of the page.
#[derive(Component)]
struct SettingsPanel;

/// The part of the panel that shows the rows of the open section and scrolls
/// them where they are higher than it.
#[derive(Component)]
struct RowsArea;

/// How far one notch of the mouse wheel scrolls the rows: one row.
const WHEEL_STEP: f32 = ROW_HEIGHT;

/// The place of a section's rows; shown only while the section is open.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionRows(pub SettingsSection);

/// A side of the switch of a setting with two values; choosing it chooses its
/// value.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueSide {
    Scheme(ColourScheme),
    Window(ScreenMode),
}

impl ValueSide {
    /// The left and the right side of the switch in `row`; `None` for a row
    /// without such a switch.
    fn of_row(row: SettingsAction) -> Option<[Self; 2]> {
        match row {
            SettingsAction::ColourScheme => Some(ColourScheme::ALL.map(Self::Scheme)),
            SettingsAction::WindowMode => Some(ScreenMode::ALL.map(Self::Window)),
            _ => None,
        }
    }

    /// The row whose switch it is on.
    fn row(self) -> SettingsAction {
        match self {
            Self::Scheme(_) => SettingsAction::ColourScheme,
            Self::Window(_) => SettingsAction::WindowMode,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Scheme(scheme) => scheme.name(),
            Self::Window(mode) => mode.name(),
        }
    }

    /// Whether the setting has its value.
    fn is_chosen(self, settings: &Settings) -> bool {
        match self {
            Self::Scheme(scheme) => settings.colour_scheme == scheme,
            Self::Window(mode) => settings.window_mode == mode,
        }
    }

    /// Sets its value, and writes the settings when that changed them.
    fn choose(self, settings: &mut ResMut<Settings>, data_folder: Option<&DataFolder>) {
        if self.is_chosen(settings) {
            return;
        }
        match self {
            Self::Scheme(scheme) => settings.colour_scheme = scheme,
            Self::Window(mode) => settings.window_mode = mode,
        }
        store_settings(data_folder, settings);
    }
}

/// The toggle of a setting, and its knob.
#[derive(Component)]
struct SwitchTrack(Switch);
#[derive(Component)]
struct SwitchKnob(Switch);

/// The hint line of a ladder row, which shows the value, its switch of the
/// steps, and a side of that switch; choosing a side chooses its step.
#[derive(Component)]
struct LadderHint(Ladder);
#[derive(Component)]
struct LadderSwitch(Ladder);
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct LadderStep(pub Ladder, pub Quality);

/// A slider of the page.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsSlider(pub SliderKind);

/// The text that shows a slider's value, the filled part of the slider and
/// the slider's thumb.
#[derive(Component)]
struct SliderText(SliderKind);
#[derive(Component)]
struct SliderFill(SliderKind);
#[derive(Component)]
struct SliderHandle(SliderKind);

/// The warning box under the script memory slider, shown only while less than
/// the recommended minimum is chosen.
#[derive(Component)]
struct MemoryWarning;

/// The mark in the warning box, with the scheme whose picture it shows.
#[derive(Component)]
struct WarningMark(Option<ColourScheme>);

/// The size of the panel (`game-mechanics/INTERFACE.md`, Interface: screens).
pub(super) const PANEL_SIZE: Vec2 = Vec2::new(800.0, 600.0);
/// The smallest window that holds the panel at full size.
pub(super) const PAGE_NEEDS: Vec2 = Vec2::new(
    PANEL_SIZE.x + 2.0 * WINDOW_ROOM,
    PANEL_SIZE.y + 2.0 * WINDOW_ROOM,
);
/// The sizes of a toggle and of a slider's knob (`game-mechanics/INTERFACE.md`,
/// Interface: shapes).
const TOGGLE_WIDTH: f32 = 48.0;
const TOGGLE_HEIGHT: f32 = 26.0;
const KNOB_SIZE: f32 = 20.0;
const THUMB_SIZE: f32 = 20.0;

// The game spec gives no more sizes of this page; the others are as the
// approved mockups draw them.
/// The widths of the switches: of the sections, a setting with two values and
/// the quality steps.
const SECTION_SWITCH_WIDTH: f32 = 550.0;
const VALUE_SWITCH_WIDTH: f32 = 220.0;
const LADDER_SWITCH_WIDTH: f32 = 240.0;
/// The space above and under the rows.
const ABOVE_ROWS: f32 = 20.0;
const UNDER_ROWS: f32 = 20.0;
/// The width of a row, which leaves the scrollbar its room at the right.
const ROW_WIDTH: f32 = CONTENT_WIDTH - SCROLLBAR_ROOM;
/// The hairline under a row, the edge of a toggle and that of the warning box.
pub(super) const HAIRLINE: f32 = 1.0;
/// Between a setting's name and its hint line.
const UNDER_SETTING: f32 = 6.0;
/// The width of a slider: the way its knob's middle goes, and half a knob at
/// each end.
const SLIDER_WIDTH: f32 = 240.0 + THUMB_SIZE;
/// Between the switch of a quality step and its toggle.
const BESIDE_TOGGLE: f32 = 14.0;
/// The row of the script memory: its height, how far the first and the last
/// stop of its slider lie from the row's ends, the height of the slider with
/// its stops, how far the marks of the stops lie below its top, a stop's mark
/// and the room for its label, and the space above the slider and between a
/// mark and its label.
const MEMORY_ROW_HEIGHT: f32 = 236.0;
const STOPS_INSET: f32 = 14.0;
const STOPS_HEIGHT: f32 = 52.0;
const STOPS_BELOW: f32 = 16.0;
const STOP_MARK: Vec2 = Vec2::new(2.0, 5.0);
const STOP_ROOM: f32 = 60.0;
const MEMORY_GAP: f32 = 5.0;
/// The warning box: its height, the space above it and beside its mark, the
/// size of the mark, and the space between its two lines.
const WARNING_HEIGHT: f32 = 52.0;
const WARNING_SPACE: f32 = 16.0;
const WARNING_MARK: f32 = 16.0;
const WARNING_BESIDE: f32 = 12.0;
const WARNING_LINES: f32 = 2.0;

pub struct SettingsPagePlugin;

impl Plugin for SettingsPagePlugin {
    fn build(&self, app: &mut App) {
        add_typing(app);
        app.init_resource::<Settings>()
            .init_resource::<SettingsSelection>()
            .init_resource::<OpenSection>()
            .init_resource::<ReturnsFromBindings>()
            .add_message::<MouseWheel>()
            .add_systems(
                OnEnter(MenuScreen::Settings),
                spawn_page(MenuScreen::Settings),
            )
            .add_systems(
                OnEnter(PauseScreen::Settings),
                spawn_page(PauseScreen::Settings),
            )
            .add_systems(OnExit(MenuScreen::Settings), full_size)
            .add_systems(OnExit(PauseScreen::Settings), full_size)
            .add_systems(
                Update,
                (
                    fit_window(PAGE_NEEDS),
                    select_hovered::<SettingsSelection>.run_if(pointer_moved),
                    navigate_with_keys,
                    type_username,
                    show_button_state::<SettingsSelection>,
                    show_focus::<SettingsSelection>,
                    show_sections,
                    show_values,
                    show_switches,
                    show_ladders,
                    show_sliders,
                    show_memory_warning,
                    scroll_rows,
                )
                    .chain()
                    .run_if(
                        in_state(MenuScreen::Settings).or_else(in_state(PauseScreen::Settings)),
                    ),
            )
            .add_observer(on_settings_action)
            .add_observer(on_step_chosen)
            .add_observer(on_value_chosen)
            .add_observer(on_slider_change);
    }
}

/// Spawns the page, removed again when `screen` is left.
fn spawn_page<S: States + Copy>(
    screen: S,
) -> impl Fn(
    Commands,
    ResMut<SettingsSelection>,
    ResMut<OpenSection>,
    ResMut<ReturnsFromBindings>,
    Res<Settings>,
) {
    move |mut commands, mut selection, mut open, mut returns, settings| {
        *selection = SettingsSelection::default();
        *open = OpenSection::default();
        if std::mem::take(&mut returns.0) {
            *selection = SettingsSelection(SettingsAction::KeysAndButtons);
            *open = OpenSection(SettingsSection::Input);
        }
        let mut page = commands.spawn((SettingsPage, DespawnOnExit(screen), submenu_screen()));
        // Above the menu it was opened from, which is a submenu too.
        page.insert(GlobalZIndex(20));
        page.with_children(|page| {
            page.spawn((SettingsPanel, sized_panel(PANEL_SIZE)))
                .with_children(|panel| {
                    panel.spawn(panel_head(SETTINGS_LABEL, Node::default()));
                    panel.spawn(section_names(open.0));
                    spawn_rows(panel, open.0, &settings);
                    panel.spawn(foot_button(SettingsAction::Back, BACK_LABEL));
                });
        });
    }
}

/// The rows of every section, of which those of the open one are shown, in the
/// area that scrolls, with its scrollbar.
fn spawn_rows(panel: &mut ChildSpawnerCommands, open: SettingsSection, settings: &Settings) {
    panel
        .spawn(Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_height: px(0),
            margin: UiRect {
                top: px(ABOVE_ROWS),
                bottom: px(UNDER_ROWS),
                ..default()
            },
            ..default()
        })
        .with_children(|place| {
            let area = place
                .spawn((
                    RowsArea,
                    ScrollPosition::default(),
                    Node {
                        width: percent(100),
                        flex_direction: FlexDirection::Column,
                        overflow: Overflow::scroll_y(),
                        ..default()
                    },
                ))
                .with_children(|area| {
                    for section in SettingsSection::ALL {
                        area.spawn(section_rows(section, open))
                            .with_children(|rows| {
                                for row in section.rows() {
                                    spawn_row(rows, row, settings);
                                }
                            });
                    }
                })
                .id();
            place.spawn(scrollbar(area, 0.0, 0.0));
        });
}

/// The row of the setting `row`.
fn spawn_row(rows: &mut ChildSpawnerCommands, row: SettingsAction, settings: &Settings) {
    if row == SliderKind::ScriptMemory.action() {
        spawn_memory_row(rows, settings);
    } else if let Some(kind) = row.slider() {
        rows.spawn(slider_row(kind, settings));
    } else if let Some(ladder) = row.ladder() {
        rows.spawn(ladder_row(ladder, settings));
    } else if let Some(switch) = row.switch() {
        rows.spawn(switch_row(switch, settings));
    } else if row == SettingsAction::ColourScheme {
        rows.spawn(value_row(
            COLOUR_SCHEME_LABEL,
            COLOUR_SCHEME_HINT,
            ColourScheme::ALL.map(ValueSide::Scheme),
            settings,
        ));
    } else if row == SettingsAction::WindowMode {
        rows.spawn(value_row(
            WINDOW_MODE_LABEL,
            "",
            ScreenMode::ALL.map(ValueSide::Window),
            settings,
        ));
    } else if row == SettingsAction::KeysAndButtons {
        rows.spawn(keys_row());
    } else if row == SettingsAction::Username {
        rows.spawn(username_row(settings));
    }
}

/// The place of the rows of `section`. It keeps its height where the panel is
/// lower, so that a row is cut off there and never squeezed.
fn section_rows(section: SettingsSection, open: SettingsSection) -> impl Bundle {
    (
        SectionRows(section),
        Node {
            display: display_if(section == open),
            width: px(ROW_WIDTH),
            flex_shrink: 0.0,
            // So that the rounding to whole pixels cuts nothing off the last
            // row when the rows are scrolled to their end.
            padding: UiRect::bottom(px(SPACE_TINY)),
            flex_direction: FlexDirection::Column,
            ..default()
        },
    )
}

/// The frame of a row that holds a setting's name at the left and its control
/// at the right, with a hairline under it, laid out as `node`. It is a button,
/// so that pointing at it selects it; the control inside it shows the focus.
fn setting_row(action: SettingsAction, node: Node) -> impl Bundle {
    (
        action,
        Button,
        Hovered::default(),
        Node {
            flex_shrink: 0.0,
            border: UiRect::bottom(px(HAIRLINE)),
            ..node
        },
        Edge(Paint::SlotEdge),
    )
}

/// How a row lays its two parts out, `height` high.
fn side_by_side(height: f32) -> Node {
    Node {
        height: px(height),
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        ..default()
    }
}

/// The name of a setting and under it its hint line, which has the component
/// `part` and is left out while it is empty.
fn setting_name(name: &str, hint: &str, part: impl Bundle) -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(UNDER_SETTING),
            ..default()
        },
        children![
            (Text::new(name), interface_text(TextStyle::Setting)),
            (
                part,
                Text::new(hint),
                painted_text(TextStyle::Hint, Paint::SecondaryText),
                Node {
                    display: display_if(!hint.is_empty()),
                    ..default()
                },
            ),
        ],
    )
}

/// The switch of the names of the sections, each of which opens its section;
/// the open one is the chosen side.
fn section_names(open: SettingsSection) -> impl Bundle {
    let [input, sound, graphics, mods, player] = SettingsSection::ALL.map(|section| {
        switch_side(
            SettingsAction::Section(section),
            section.label(),
            section == open,
        )
    });
    (
        switch_track(SECTION_SWITCH_WIDTH, SECTION_SWITCH_HEIGHT),
        FocusShown(SettingsAction::Section(open)),
        children![input, sound, graphics, mods, player],
    )
}

/// The row of a setting with two values: its name, and a switch with the two
/// `sides` (`specification/INTERFACE.md`, Controls and their states). The
/// current value is the side on the green thumb.
fn value_row(
    label: &'static str,
    hint: &'static str,
    sides: [ValueSide; 2],
    settings: &Settings,
) -> impl Bundle + use<> {
    let row = sides[0].row();
    let [left, right] = sides.map(|side| switch_side(side, side.name(), side.is_chosen(settings)));
    (
        setting_row(row, side_by_side(ROW_HEIGHT)),
        children![
            setting_name(label, hint, ()),
            (
                switch_track(VALUE_SWITCH_WIDTH, ROW_SWITCH_HEIGHT),
                FocusShown(row),
                children![left, right],
            ),
        ],
    )
}

/// The row of the keys and buttons: its name and the button that opens their
/// screen. The row itself does nothing.
fn keys_row() -> impl Bundle {
    (
        Node {
            flex_shrink: 0.0,
            border: UiRect::bottom(px(HAIRLINE)),
            // The focus ring of the button is not cut off.
            padding: UiRect::right(px(SPACE_TINY)),
            ..side_by_side(ROW_HEIGHT)
        },
        Edge(Paint::SlotEdge),
        children![
            setting_name(KEYS_LABEL, KEYS_HINT, ()),
            foot_button(SettingsAction::KeysAndButtons, CHANGE_LABEL),
        ],
    )
}

/// The row of the username: its name and a text field.
fn username_row(settings: &Settings) -> impl Bundle {
    let username = settings.username.as_ref().map_or("", Username::as_str);
    (
        setting_row(SettingsAction::Username, side_by_side(ROW_HEIGHT)),
        children![
            setting_name(USERNAME_LABEL, USERNAME_HINT, ()),
            (
                Node {
                    width: px(SLIDER_WIDTH),
                    flex_shrink: 0.0,
                    // The focus ring of the field is not cut off.
                    margin: UiRect::right(px(SPACE_TINY)),
                    ..default()
                },
                children![text_field(username, false, NO_USERNAME)],
            ),
        ],
    )
}

/// The row of a setting that is on or off: its name and a toggle.
fn switch_row(switch: Switch, settings: &Settings) -> impl Bundle {
    (
        setting_row(switch.action(), side_by_side(ROW_HEIGHT)),
        children![
            setting_name(switch.name(), "", ()),
            toggle(switch, switch.of(settings)),
        ],
    )
}

/// The toggle of `switch`: a track with a knob, at the right when on.
fn toggle(switch: Switch, on: bool) -> impl Bundle {
    (
        SwitchTrack(switch),
        Node {
            width: px(TOGGLE_WIDTH),
            height: px(TOGGLE_HEIGHT),
            flex_shrink: 0.0,
            border: UiRect::all(px(HAIRLINE)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        switch_fill(on),
        Edge(Paint::ButtonEdge),
        focus_ring(Paint::Clear),
        FocusShown(switch.action()),
        children![(
            SwitchKnob(switch),
            Node {
                position_type: PositionType::Absolute,
                top: px(KNOB_INSET),
                left: px(knob_left(on)),
                width: px(KNOB_SIZE),
                height: px(KNOB_SIZE),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            Fill(Paint::OnAccent),
        )],
    )
}

/// The row of a ladder: its name, its value as the hint line, a switch of the
/// steps and the setting's toggle.
fn ladder_row(ladder: Ladder, settings: &Settings) -> impl Bundle {
    let setting = ladder.of(settings);
    let [low, medium, high] = Quality::STEPS
        .map(|step| switch_side(LadderStep(ladder, step), step.name(), step == setting.step));
    (
        setting_row(ladder.action(), side_by_side(ROW_HEIGHT)),
        children![
            setting_name(ladder.name(), ladder_hint(setting), LadderHint(ladder)),
            (
                Node {
                    column_gap: px(BESIDE_TOGGLE),
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![
                    (
                        LadderSwitch(ladder),
                        switch_track(LADDER_SWITCH_WIDTH, ROW_SWITCH_HEIGHT),
                        FocusShown(ladder.action()),
                        children![low, medium, high],
                    ),
                    toggle(Switch::Ladder(ladder), setting.on),
                ],
            ),
        ],
    )
}

fn switch_fill(on: bool) -> Fill {
    Fill(if on { Paint::Accent } else { Paint::Track })
}

/// How far the knob of a toggle lies inside the toggle's edge.
const KNOB_INSET: f32 = (TOGGLE_HEIGHT - KNOB_SIZE) / 2.0 - HAIRLINE;

/// Where the knob of a toggle sits: at the right when on.
fn knob_left(on: bool) -> f32 {
    if on {
        TOGGLE_WIDTH - 2.0 * HAIRLINE - KNOB_SIZE - KNOB_INSET
    } else {
        KNOB_INSET
    }
}

/// How far along its travel the thumb of a `kind` slider sits whose value
/// is `value`, counted in stops, in percent. Between two stops while the
/// pointer drags the thumb.
fn thumb_percent(kind: SliderKind, value: f32) -> f32 {
    (100.0 * value / kind.last_stop().max(1) as f32).clamp(0.0, 100.0)
}

/// The slider of `kind`, with one stop for each value, as wide as its place.
fn setting_slider(kind: SliderKind, settings: &Settings) -> impl Bundle {
    let stop = kind.stop(settings) as f32;
    (
        SettingsSlider(kind),
        Slider {
            track_click: TrackClick::Snap,
            ..default()
        },
        SliderRange::new(0.0, kind.last_stop() as f32),
        SliderStep(1.0),
        // No rounding by the slider itself: while the pointer drags the
        // thumb, the value lies between two stops and the thumb follows the
        // pointer. The setting is the nearest stop.
        SliderValue(stop),
        slider_track(
            THUMB_SIZE,
            thumb_percent(kind, stop),
            SliderFill(kind),
            (SliderHandle(kind), SliderThumb, FocusShown(kind.action())),
        ),
    )
}

/// The value of a slider as text.
fn slider_value(kind: SliderKind, settings: &Settings, style: TextStyle) -> impl Bundle {
    (
        SliderText(kind),
        Text::new(kind.text(settings)),
        interface_text(style),
        TextLayout::no_wrap(),
    )
}

/// A slider row: the setting's name, its slider and the value beside it.
fn slider_row(kind: SliderKind, settings: &Settings) -> impl Bundle {
    (
        setting_row(kind.action(), side_by_side(ROW_HEIGHT)),
        children![
            setting_name(kind.label(), kind.hint(), ()),
            (
                Node {
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![
                    (
                        Node {
                            width: px(SLIDER_WIDTH),
                            flex_direction: FlexDirection::Column,
                            ..default()
                        },
                        children![setting_slider(kind, settings)],
                    ),
                    (
                        Node {
                            width: px(kind.value_width()),
                            justify_content: JustifyContent::FlexEnd,
                            ..default()
                        },
                        children![slider_value(kind, settings, TextStyle::Switch)],
                    ),
                ],
            ),
        ],
    )
}

/// The row of the script memory: its name and value, a slider as wide as the
/// row with a mark and a label at every stop, the recommended minimum, and the
/// warning.
fn spawn_memory_row(rows: &mut ChildSpawnerCommands, settings: &Settings) {
    let kind = SliderKind::ScriptMemory;
    let node = Node {
        height: px(MEMORY_ROW_HEIGHT),
        flex_direction: FlexDirection::Column,
        ..default()
    };
    rows.spawn(setting_row(kind.action(), node))
        .with_children(|row| {
            row.spawn((
                side_by_side(ROW_HEIGHT - HAIRLINE),
                children![
                    setting_name(kind.label(), kind.hint(), ()),
                    slider_value(kind, settings, TextStyle::Button),
                ],
            ));
            row.spawn(Node {
                height: px(STOPS_HEIGHT),
                margin: UiRect::top(px(MEMORY_GAP)),
                padding: UiRect::horizontal(px(STOPS_INSET - THUMB_SIZE / 2.0)),
                flex_direction: FlexDirection::Column,
                ..default()
            })
            .with_children(|place| {
                // Before the slider, whose knob covers the mark of its stop.
                place
                    .spawn(Node {
                        position_type: PositionType::Absolute,
                        left: px(STOPS_INSET),
                        right: px(STOPS_INSET),
                        top: px(STOPS_BELOW),
                        ..default()
                    })
                    .with_children(|stops| {
                        let choices = script_memory_choices(largest_script_memory());
                        for (stop, mib) in choices.into_iter().enumerate() {
                            stops.spawn(stop_mark(thumb_percent(kind, stop as f32), mib));
                        }
                    });
                place.spawn(setting_slider(kind, settings));
            });
            row.spawn((
                Text::new(script_memory_note()),
                painted_text(TextStyle::Hint, Paint::SecondaryText),
            ));
            row.spawn(memory_warning(settings));
        });
}

/// The mark and the label of the stop for `mib`, `along` percent of the way of
/// the knob; the recommended minimum is marked in the accent colour.
fn stop_mark(along: f32, mib: u32) -> impl Bundle {
    let (paint, weight) = if mib == RECOMMENDED_SCRIPT_MEMORY {
        (Paint::Focus, FontWeight::SEMIBOLD)
    } else {
        (Paint::SecondaryText, FontWeight::NORMAL)
    };
    (
        Node {
            position_type: PositionType::Absolute,
            left: percent(along),
            width: px(STOP_ROOM),
            margin: UiRect::left(px(-STOP_ROOM / 2.0)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(MEMORY_GAP),
            ..default()
        },
        children![
            (
                Node {
                    width: px(STOP_MARK.x),
                    height: px(STOP_MARK.y),
                    ..default()
                },
                Fill(paint),
            ),
            (
                Text::new(mib.to_string()),
                TextFont {
                    weight,
                    ..text_font(TextStyle::Hint)
                },
                Ink::new(paint),
            ),
        ],
    )
}

/// The warning box (`specification/INTERFACE.md`, Controls and their states)
/// of a script memory below the recommended minimum.
fn memory_warning(settings: &Settings) -> impl Bundle {
    (
        MemoryWarning,
        Node {
            display: warning_display(settings),
            height: px(WARNING_HEIGHT),
            margin: UiRect::top(px(WARNING_SPACE)),
            padding: UiRect::horizontal(px(WARNING_SPACE - HAIRLINE)),
            column_gap: px(WARNING_BESIDE),
            align_items: AlignItems::Center,
            border: UiRect::all(px(HAIRLINE)),
            border_radius: BorderRadius::all(px(SLOT_CORNER)),
            ..default()
        },
        Fill(Paint::WarningBox),
        Edge(Paint::Warning),
        children![
            (
                WarningMark(None),
                ImageNode::default(),
                Node {
                    width: px(WARNING_MARK),
                    height: px(WARNING_MARK),
                    ..default()
                },
            ),
            (
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(WARNING_LINES),
                    ..default()
                },
                children![
                    (
                        Text::new(BELOW_MINIMUM_LABEL),
                        interface_text(TextStyle::Switch)
                    ),
                    (
                        Text::new(BELOW_MINIMUM_HINT),
                        painted_text(TextStyle::Hint, Paint::SecondaryText),
                    ),
                ],
            ),
        ],
    )
}

/// The warning box is there only below the recommended minimum.
fn warning_display(settings: &Settings) -> Display {
    display_if(settings.script_memory < RECOMMENDED_SCRIPT_MEMORY)
}

/// The logical name of the warning mark in a scheme.
const fn warning_mark(scheme: ColourScheme) -> &'static str {
    match scheme {
        ColourScheme::Light => "wanderlands:ui/warning_light",
        ColourScheme::Dark => "wanderlands:ui/warning_dark",
    }
}

/// Shows the warning box while the script memory is below the recommended
/// minimum, with the mark of the current scheme.
fn show_memory_warning(
    settings: Res<Settings>,
    lookup: Option<Res<AssetLookup>>,
    images: Option<ResMut<Assets<Image>>>,
    mut boxes: Query<&mut Node, With<MemoryWarning>>,
    mut marks: Query<(&mut WarningMark, &mut ImageNode)>,
) {
    let wanted = warning_display(&settings);
    for mut node in &mut boxes {
        if node.display != wanted {
            node.display = wanted;
        }
    }
    let (Some(lookup), Some(mut images)) = (lookup, images) else {
        return;
    };
    let scheme = settings.colour_scheme;
    for (mut mark, mut image) in &mut marks {
        if mark.0 != Some(scheme) {
            mark.0 = Some(scheme);
            let mut picture = lookup.texture(warning_mark(scheme));
            // It has more pixels than it covers on most displays.
            picture.sampler = ImageSampler::linear();
            image.image = images.add(picture);
        }
    }
}

/// Goes back one step, to the menu the page was opened from.
fn go_back(
    menu: Option<ResMut<NextState<MenuScreen>>>,
    pause: Option<ResMut<NextState<PauseScreen>>>,
    open_in_menu: bool,
) {
    if open_in_menu {
        if let Some(mut menu) = menu {
            menu.set(MenuScreen::Column);
        }
    } else if let Some(mut pause) = pause {
        pause.set(PauseScreen::Menu);
    }
}

/// Whether the page is open from the main menu (rather than the in-game
/// menu).
fn opened_from_main_menu(menu: Option<&State<MenuScreen>>) -> bool {
    menu.is_some_and(|menu| *menu.get() == MenuScreen::Settings)
}

/// Sets the `kind` slider's setting one stop up or down from where it is,
/// and writes the settings when that changed them.
fn step_slider(
    kind: SliderKind,
    step: isize,
    settings: &mut ResMut<Settings>,
    data_folder: Option<&DataFolder>,
) {
    let stop = kind.stop(settings).saturating_add_signed(step);
    set_slider(kind, stop, settings, data_folder);
}

/// Sets the `kind` slider's setting to the value at `stop`, and writes the
/// settings when that changed them; only then do they count as changed.
fn set_slider(
    kind: SliderKind,
    stop: usize,
    settings: &mut ResMut<Settings>,
    data_folder: Option<&DataFolder>,
) {
    let mut changed = Settings::clone(settings);
    kind.set_stop(&mut changed, stop);
    if settings.set_if_neq(changed) {
        store_settings(data_folder, settings);
    }
}

/// Opens the section `step` places along the row of the names from the open
/// one, up to the last name at either end, and selects its name.
fn step_section(step: isize, open: &mut ResMut<OpenSection>, selection: &mut SettingsSelection) {
    let all = SettingsSection::ALL;
    let here = all.iter().position(|section| *section == open.0);
    let next = (here.unwrap_or(0) as isize + step).clamp(0, all.len() as isize - 1);
    let section = all[next as usize];
    open.set_if_neq(OpenSection(section));
    selection.0 = SettingsAction::Section(section);
}

/// The up and down keys and Tab move the selection through the names of the
/// sections, the rows and **Back**. The left and right keys belong to what is
/// selected: they open the section beside the open one, move a slider and
/// choose a side of a switch. Enter and Space press the selected button; the
/// back key goes back one step.
#[allow(clippy::too_many_arguments)]
fn navigate_with_keys(
    mut commands: Commands,
    controls: Controls,
    mut selection: ResMut<SettingsSelection>,
    mut settings: ResMut<Settings>,
    data_folder: Option<Res<DataFolder>>,
    mut open: ResMut<OpenSection>,
    buttons: Query<(Entity, &SettingsAction)>,
    menu_state: Option<Res<State<MenuScreen>>>,
    menu: Option<ResMut<NextState<MenuScreen>>>,
    pause: Option<ResMut<NextState<PauseScreen>>>,
) {
    if controls.just_pressed(Action::Cancel) {
        go_back(menu, pause, opened_from_main_menu(menu_state.as_deref()));
        return;
    }
    let step = side_step(&controls);
    if matches!(selection.0, SettingsAction::Section(_)) {
        if step != 0 {
            step_section(step, &mut open, &mut selection);
        }
    } else if let Some(kind) = selection.0.slider() {
        if step != 0 {
            step_slider(kind, step, &mut settings, data_folder.as_deref());
        }
    } else if let Some(ladder) = selection.0.ladder() {
        let quality = ladder.stepped(&settings, step);
        if step != 0 && quality != ladder.of(&settings).step {
            ladder.set_step(&mut settings, quality);
            store_settings(data_folder.as_deref(), &settings);
        }
    } else if let Some([left, right]) = ValueSide::of_row(selection.0)
        && step != 0
    {
        let side = if step < 0 { left } else { right };
        side.choose(&mut settings, data_folder.as_deref());
    }
    let moved = selection_step(&controls, false);
    if moved != 0 {
        *selection = selection.moved(moved, open.0);
    }
    press_selected_on_confirm(&mut commands, &controls, &buttons, &selection.0);
}

/// The keys type into the field of the username while its row is selected. What
/// it holds is the username at once, if it is one; if not, the player has none.
fn type_username(
    mut typing: Typing,
    selection: Res<SettingsSelection>,
    mut field: Single<&mut TextField>,
    mut settings: ResMut<Settings>,
    data_folder: Option<Res<DataFolder>>,
) {
    let mut now = field.clone();
    now.focused = selection.0 == SettingsAction::Username;
    for stroke in typing.read().iter().filter(|_| now.focused) {
        type_key(&mut now.typed, stroke, Username::can_start);
    }
    if now.typed != field.typed {
        settings.username = Username::new(&now.typed);
        store_settings(data_folder.as_deref(), &settings);
    }
    field.set_if_neq(now);
}

/// Scrolls the rows with the mouse wheel, keeps the selected row in view when
/// the keys move the selection, and starts a section at its top.
fn scroll_rows(
    mut wheel: MessageReader<MouseWheel>,
    controls: Controls,
    selection: Res<SettingsSelection>,
    open: Res<OpenSection>,
    mut areas: Query<(&mut ScrollPosition, &ComputedNode), With<RowsArea>>,
    sections: Query<(&SectionRows, &ComputedNode, &UiGlobalTransform)>,
    rows: Query<(&SettingsAction, &ComputedNode, &UiGlobalTransform)>,
) {
    let turned = wheel_scroll(&mut wheel, WHEEL_STEP);
    let Ok((mut scroll, area)) = areas.single_mut() else {
        return;
    };
    if open.is_changed() {
        // The rows of the opened section are laid out after this.
        *scroll = ScrollPosition::default();
        return;
    }
    let view = area.size().y * area.inverse_scale_factor();
    let shown = sections.iter().find(|(section, ..)| section.0 == open.0);
    // Before the first layout the area has no height to scroll in.
    let Some((_, content, content_at)) = shown.filter(|_| view > 0.0) else {
        return;
    };
    let scale = content.inverse_scale_factor();
    let content_top = content_at.translation.y - content.size().y / 2.0;
    let keyed = controls.just_pressed(Action::MenuUp)
        || controls.just_pressed(Action::MenuDown)
        || controls.tab_step() != 0;
    let row = rows
        .iter()
        .find(|(action, ..)| **action == selection.0)
        .filter(|_| keyed && open.0.rows().contains(&selection.0))
        .map(|(_, node, at)| {
            let top = at.translation.y - node.size().y / 2.0 - content_top;
            // With a little room around it, as the engine scrolls by whole
            // pixels only.
            (
                top * scale - SPACE_TINY,
                (top + node.size().y) * scale + SPACE_TINY,
            )
        });
    let wanted = rows_offset(scroll.y, turned, row, content.size().y * scale, view);
    if scroll.y != wanted {
        scroll.y = wanted;
    }
}

/// Only the rows of the open section are shown, and its name is the chosen
/// side of the switch.
fn show_sections(
    open: Res<OpenSection>,
    mut rows: Query<(&SectionRows, &mut Node)>,
    mut names: Query<(&SettingsAction, &mut SwitchSide)>,
) {
    for (section, mut node) in &mut rows {
        let wanted = display_if(section.0 == open.0);
        if node.display != wanted {
            node.display = wanted;
        }
    }
    for (name, mut side) in &mut names {
        side.set_if_neq(SwitchSide {
            chosen: *name == SettingsAction::Section(open.0),
        });
    }
}

/// The thumb of the switch of a setting with two values is on the side of the
/// current one.
fn show_values(settings: Res<Settings>, mut sides: Query<(&ValueSide, &mut SwitchSide)>) {
    for (value, mut side) in &mut sides {
        side.set_if_neq(SwitchSide {
            chosen: value.is_chosen(&settings),
        });
    }
}

/// Each toggle shows its setting's value.
fn show_switches(
    settings: Res<Settings>,
    mut switches: Query<(&SwitchTrack, &mut Fill)>,
    mut knobs: Query<(&SwitchKnob, &mut Node)>,
) {
    for (track, mut colour) in &mut switches {
        colour.set_if_neq(switch_fill(track.0.of(&settings)));
    }
    for (knob, mut node) in &mut knobs {
        let left = px(knob_left(knob.0.of(&settings)));
        if node.left != left {
            node.left = left;
        }
    }
}

/// Each ladder row shows its setting's value, in its hint line and in its
/// switch of the steps, which is dimmed while the setting is off; its toggle
/// is shown with the others.
fn show_ladders(
    mut commands: Commands,
    settings: Res<Settings>,
    mut hints: Query<(&LadderHint, &mut Text)>,
    switches: Query<(Entity, &LadderSwitch, Has<Dimmed>)>,
    mut steps: Query<(&LadderStep, &mut SwitchSide)>,
) {
    for (hint, mut text) in &mut hints {
        let wanted = ladder_hint(hint.0.of(&settings));
        if text.0 != wanted {
            text.0 = wanted.to_owned();
        }
    }
    for (entity, switch, dimmed) in &switches {
        let off = !switch.0.of(&settings).on;
        if off && !dimmed {
            commands.entity(entity).insert(Dimmed);
        } else if !off && dimmed {
            commands.entity(entity).remove::<Dimmed>();
        }
    }
    for (step, mut side) in &mut steps {
        side.set_if_neq(SwitchSide {
            chosen: step.1 == step.0.of(&settings).step,
        });
    }
}

/// The parts of a slider that are sized or placed by its value: the filled
/// part and the thumb.
type SliderPart = (
    Option<&'static SliderFill>,
    Option<&'static SliderHandle>,
    &'static mut Node,
);

/// Each slider shows its setting: in its value text, in where its thumb
/// sits and in how much of its track is filled. While the pointer drags a
/// thumb, the thumb and the filled part follow the pointer between the
/// stops; otherwise they sit at the stop of the setting.
fn show_sliders(
    mut commands: Commands,
    settings: Res<Settings>,
    sliders: Query<(Entity, &SettingsSlider, &SliderValue, &SliderDragState)>,
    mut values: Query<(&SliderText, &mut Text)>,
    mut parts: Query<SliderPart>,
) {
    let stop = |kind: SliderKind| kind.stop(&settings) as f32;
    let mut shown = SliderKind::ALL.map(stop);
    let place = |kind: SliderKind| kind as usize;
    for (entity, slider, value, drag) in &sliders {
        if drag.dragging {
            shown[place(slider.0)] = value.0;
        } else if value.0 != stop(slider.0) {
            commands.entity(entity).insert(SliderValue(stop(slider.0)));
        }
    }
    for (value, mut text) in &mut values {
        let wanted = value.0.text(&settings);
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
    for (fill, thumb, mut node) in &mut parts {
        if let Some(fill) = fill {
            place_fill(&mut node, thumb_percent(fill.0, shown[place(fill.0)]));
        }
        if let Some(thumb) = thumb {
            place_thumb(&mut node, thumb_percent(thumb.0, shown[place(thumb.0)]));
        }
    }
}

/// A slider that the pointer moved sets its setting to the nearest stop:
/// a click on the track, and every movement of a drag, so the setting and
/// its text change while the thumb is dragged. The thumb itself is put
/// where the pointer is, between the stops; it settles on the stop when the
/// drag ends.
fn on_slider_change(
    change: On<ValueChange<f32>>,
    mut commands: Commands,
    sliders: Query<&SettingsSlider>,
    mut selection: ResMut<SettingsSelection>,
    mut settings: ResMut<Settings>,
    data_folder: Option<Res<DataFolder>>,
) {
    let Ok(slider) = sliders.get(change.source) else {
        return;
    };
    if !change.value.is_finite() {
        return;
    }
    selection.0 = slider.0.action();
    let value = change.value.clamp(0.0, slider.0.last_stop() as f32);
    commands.entity(change.source).insert(SliderValue(value));
    let stop = value.round() as usize;
    set_slider(slider.0, stop, &mut settings, data_folder.as_deref());
}

/// A step of a ladder row that the player chose sets the setting's step and
/// selects the row; whether the setting is on is kept.
fn on_step_chosen(
    activate: On<Activate>,
    steps: Query<&LadderStep>,
    mut selection: ResMut<SettingsSelection>,
    mut settings: ResMut<Settings>,
    data_folder: Option<Res<DataFolder>>,
) {
    let Ok(LadderStep(ladder, step)) = steps.get(activate.entity) else {
        return;
    };
    selection.0 = ladder.action();
    if ladder.of(&settings).step != *step {
        ladder.set_step(&mut settings, *step);
        store_settings(data_folder.as_deref(), &settings);
    }
}

/// A side of the switch of a setting with two values that the player chose
/// sets the value and selects the row.
fn on_value_chosen(
    activate: On<Activate>,
    sides: Query<&ValueSide>,
    mut selection: ResMut<SettingsSelection>,
    mut settings: ResMut<Settings>,
    data_folder: Option<Res<DataFolder>>,
) {
    let Ok(side) = sides.get(activate.entity) else {
        return;
    };
    selection.0 = side.row();
    side.choose(&mut settings, data_folder.as_deref());
}

#[allow(clippy::too_many_arguments)]
fn on_settings_action(
    activate: On<Activate>,
    actions: Query<&SettingsAction>,
    mut selection: ResMut<SettingsSelection>,
    mut open: ResMut<OpenSection>,
    mut settings: ResMut<Settings>,
    data_folder: Option<Res<DataFolder>>,
    menu_state: Option<Res<State<MenuScreen>>>,
    menu: Option<ResMut<NextState<MenuScreen>>>,
    pause: Option<ResMut<NextState<PauseScreen>>>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    selection.0 = *action;
    if let Some(switch) = action.switch() {
        switch.flip(&mut settings);
        store_settings(data_folder.as_deref(), &settings);
        return;
    }
    if let Some(sides) = ValueSide::of_row(*action) {
        // The other side of the switch.
        if let Some(side) = sides.iter().find(|side| !side.is_chosen(&settings)) {
            side.choose(&mut settings, data_folder.as_deref());
        }
        return;
    }
    match action {
        SettingsAction::Section(section) => {
            open.set_if_neq(OpenSection(*section));
        }
        // Turned over above.
        SettingsAction::ColourScheme
        | SettingsAction::WindowMode
        | SettingsAction::Switch(_)
        | SettingsAction::Ladder(_) => {}
        // A slider row only takes the selection; its slider and the left
        // and right keys set the value. So does that of the username.
        SettingsAction::Slider(_) | SettingsAction::Username => {}
        SettingsAction::KeysAndButtons => {
            if let (true, Some(mut menu)) = (opened_from_main_menu(menu_state.as_deref()), menu) {
                menu.set(MenuScreen::KeysAndButtons);
            } else if let Some(mut pause) = pause {
                pause.set(PauseScreen::KeysAndButtons);
            }
        }
        SettingsAction::Back => {
            go_back(menu, pause, opened_from_main_menu(menu_state.as_deref()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{inside, place_of, tap_in_window};
    use bevy::input::mouse::MouseScrollUnit;
    use bevy::state::app::StatesPlugin;

    use crate::app_state::AppState;
    use crate::controls::bindings::BACK_KEY;
    use crate::menu::main_menu::{MainMenuPlugin, MenuAction};
    use crate::menu::submenu::Submenu;
    use crate::menu::text_field::Keystroke;
    use crate::settings::{load_settings, settings_file};

    /// A main menu app with the settings page opened by **Settings**, and
    /// `folder` as its data folder.
    fn app_with_the_page_open(folder: DataFolder) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_state::<AppState>()
            .insert_resource(folder)
            .add_plugins((MainMenuPlugin, SettingsPagePlugin));
        app.update();
        activate(&mut app, MenuAction::Settings);
        app.update();
        app
    }

    fn no_folder() -> DataFolder {
        DataFolder::Unusable {
            folder: None,
            reason: "test".into(),
        }
    }

    /// Activates the first entity that has `C` and matches `wanted`, as a
    /// click does.
    fn activate<C: Component + PartialEq>(app: &mut App, wanted: C) {
        let mut buttons = app.world_mut().query::<(Entity, &C)>();
        let entity = buttons
            .iter(app.world())
            .find(|(_, c)| **c == wanted)
            .map(|(entity, _)| entity);
        assert!(entity.is_some(), "the button is shown");
        if let Some(entity) = entity {
            app.world_mut().trigger(Activate { entity });
        }
        app.update();
    }

    /// Presses a key for one update, as a player tapping it.
    fn tap(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
        app.update();
    }

    fn screen(app: &App) -> Option<MenuScreen> {
        app.world()
            .get_resource::<State<MenuScreen>>()
            .map(|screen| *screen.get())
    }

    fn vsync(app: &App) -> bool {
        app.world().resource::<Settings>().vsync
    }

    fn texts(app: &mut App) -> Vec<String> {
        let mut texts = app.world_mut().query::<&Text>();
        texts.iter(app.world()).map(|text| text.0.clone()).collect()
    }

    fn pages(app: &mut App) -> usize {
        let mut pages = app
            .world_mut()
            .query_filtered::<(), (With<SettingsPage>, With<Submenu>)>();
        pages.iter(app.world()).count()
    }

    // specification/MULTIPLAYER.md, Username; game-mechanics/MULTIPLAYER.md: 2 to
    // 64 characters of A-Z a-z 0-9 _ -.
    #[test]
    fn a_player_types_a_username_that_is_kept() {
        let folder = std::env::temp_dir().join(format!("wanderlands-name-{}", std::process::id()));
        let mut app = app_with_the_page_open(DataFolder::open_folder(folder.clone()));
        let type_in = |app: &mut App, text: &str| {
            let stroke = Keystroke::Add(text.to_owned());
            app.world_mut().write_message(stroke);
            app.update();
            let kept = load_settings(&settings_file(&folder)).username;
            assert_eq!(app.world().resource::<Settings>().username, kept, "{text}");
            kept.map(|name| name.as_str().to_owned())
        };
        assert_eq!(type_in(&mut app, "nobody"), None, "it is not selected");
        activate(&mut app, SettingsAction::Section(SettingsSection::Player));
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(type_in(&mut app, "A"), None, "too short");
        assert_eq!(type_in(&mut app, "n"), Some("An".to_owned()));
        assert_eq!(type_in(&mut app, "/ä "), Some("An".to_owned()));
        let longest = format!("An{}", "-".repeat(62));
        assert_eq!(type_in(&mut app, &"-".repeat(70)), Some(longest));
        _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn the_page_is_a_submenu_with_its_name_the_vsync_option_and_a_way_back() {
        let mut app = app_with_the_page_open(no_folder());
        assert_eq!(pages(&mut app), 1, "one settings page, a submenu");
        let shown = texts(&mut app);
        for wanted in [
            SETTINGS_LABEL.to_string(),
            Switch::Vsync.name().to_string(),
            BACK_LABEL.to_string(),
        ] {
            assert!(shown.contains(&wanted), "{wanted} in {shown:?}");
        }
    }

    /// The page opened in a window of `width` by `height` logical pixels on
    /// a display scaled by `scale`, laid out by the engine's own layout.
    fn laid_out_page(scale: f32, width: f32, height: f32) -> App {
        let mut app = crate::menu::laid_out_menu(scale, Vec2::new(width, height), no_folder());
        activate(&mut app, MenuAction::Settings);
        for _ in 0..3 {
            app.update();
        }
        app
    }

    #[test]
    fn the_panel_fits_the_window_and_its_rows_scroll_inside_it() {
        use bevy::input::keyboard::Key;
        // specification/INTERFACE.md, The look: a panel is never cut off and
        // never scrolls, down to the smallest window; Settings: a section
        // taller than the panel scrolls in it, and no row is squeezed.
        // specification/MENUS.md, Settings: every setting can be reached. The
        // smallest window, the one the game starts with at the display
        // scalings the game supports, and one that is wide and low.
        let smallest = crate::app::SMALLEST_WINDOW;
        let windows = [(1.0, smallest.x, smallest.y), (1.0, 1700.0, smallest.y)]
            .into_iter()
            .chain([1.0, 1.25, 1.5, 1.75, 2.0, 2.5].map(|scale| (scale, 1280.0, 720.0)));
        for (scale, width, height) in windows {
            let at = format!("at {scale}x in {width} by {height}");
            let mut app = laid_out_page(scale, width, height);
            let section = SettingsSection::Graphics;
            activate(&mut app, SettingsAction::Section(section));
            for _ in 0..2 {
                app.update();
            }
            let window = Rect::from_corners(Vec2::ZERO, Vec2::new(width, height) * scale);
            let back = |action: &SettingsAction| *action == SettingsAction::Back;
            let panel = place_of::<SettingsPanel>(&mut app, |_| true);
            let area = place_of::<RowsArea>(&mut app, |_| true);
            let back_at = place_of(&mut app, back);
            assert!(
                panel.is_some() && area.is_some() && back_at.is_some(),
                "{at} the page is laid out"
            );
            let (Some((panel, _)), Some((area, _)), Some((back_at, _))) = (panel, area, back_at)
            else {
                continue;
            };
            assert!(inside(panel, window), "{at}: {panel:?} in {window:?}");
            assert!(inside(area, panel), "{at}: {area:?} in {panel:?}");
            assert!(inside(back_at, panel), "{at}: {back_at:?} in {panel:?}");

            // Down through every row and Back, and up again.
            let rows = selection_order(section);
            let ways = [
                (KeyCode::ArrowDown, Key::ArrowDown),
                (KeyCode::ArrowUp, Key::ArrowUp),
            ];
            for (key, logical) in ways {
                let mut visited = Vec::new();
                for _ in 1..rows.len() {
                    tap_in_window(&mut app, key, logical.clone());
                    let selected = app.world().resource::<SettingsSelection>().0;
                    visited.push(selected);
                    if !section.rows().contains(&selected) {
                        continue;
                    }
                    let row = place_of::<SettingsAction>(&mut app, |a| *a == selected);
                    assert!(row.is_some(), "{at} {selected:?} is laid out");
                    let Some((row, high)) = row else { continue };
                    assert!(inside(row, area), "{at} {selected:?}: {row:?} in {area:?}");
                    let pixels = row.height() / high;
                    assert!(
                        (high - ROW_HEIGHT).abs() * pixels <= 1.0,
                        "{at} {selected:?} is squeezed to {high}"
                    );
                }
                let mut wanted = rows.clone();
                if key == KeyCode::ArrowUp {
                    wanted.reverse();
                }
                assert_eq!(visited, wanted[1..], "{at}, {key:?}");
            }
            let still = place_of(&mut app, back).map(|(place, _)| place);
            assert_eq!(still, Some(back_at), "{at}: only the rows scroll");
        }
    }

    #[test]
    fn the_wheel_scrolls_the_rows_and_an_opened_section_starts_at_its_top() {
        // specification/INTERFACE.md, Settings: a section taller than the
        // panel scrolls.
        let first = |action: &SettingsAction| *action == SettingsAction::ColourScheme;
        let last =
            |action: &SettingsAction| *action == SettingsAction::Switch(Switch::CornerShading);
        let mut app = laid_out_page(1.0, 1280.0, 720.0);
        let turn = |app: &mut App, notches: f32| {
            app.world_mut().write_message(MouseWheel {
                unit: MouseScrollUnit::Line,
                x: 0.0,
                y: notches,
                window: Entity::PLACEHOLDER,
                phase: bevy::input::touch::TouchPhase::Moved,
            });
            for _ in 0..2 {
                app.update();
            }
            let area = place_of::<RowsArea>(app, |_| true).map(|at| at.0);
            let shown = |row: Option<(Rect, f32)>| {
                row.zip(area)
                    .is_some_and(|((row, _), area)| inside(row, area))
            };
            (shown(place_of(app, first)), shown(place_of(app, last)))
        };
        activate(&mut app, SettingsAction::Section(SettingsSection::Graphics));
        assert_eq!(turn(&mut app, 0.0), (true, false), "at the top");
        assert_eq!(turn(&mut app, -100.0), (false, true), "turned down");
        assert_eq!(turn(&mut app, 100.0), (true, false), "turned up");
        turn(&mut app, -100.0);
        activate(&mut app, SettingsAction::Section(SettingsSection::Sound));
        activate(&mut app, SettingsAction::Section(SettingsSection::Graphics));
        assert_eq!(turn(&mut app, 0.0), (true, false), "opened again");
    }

    #[test]
    fn leaving_the_settings_draws_the_game_at_full_size_again() {
        // specification/INTERFACE.md, The look: the interface is drawn smaller
        // only where a panel would be larger than the window.
        let scale = |app: &App| app.world().resource::<UiScale>().0;
        let window = crate::app::SMALLEST_WINDOW;
        let mut app = laid_out_page(1.0, window.x, window.y);
        assert!(scale(&app) < 1.0, "the settings are drawn smaller");
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        assert_eq!(scale(&app), 1.0);
    }

    /// Whether the toggle of `switch` is shown on: green, with its knob at the
    /// right (`specification/INTERFACE.md`, Controls and their states). None
    /// when its colour and its knob disagree.
    fn shown_on(app: &mut App, switch: Switch) -> Option<bool> {
        let mut tracks = app.world_mut().query::<(&SwitchTrack, &Fill)>();
        let green = tracks
            .iter(app.world())
            .find(|(track, _)| track.0 == switch)
            .map(|(_, fill)| fill.0 == Paint::Accent)?;
        let mut knobs = app.world_mut().query::<(&SwitchKnob, &Node)>();
        let right = knobs
            .iter(app.world())
            .find(|(knob, _)| knob.0 == switch)
            .map(|(_, node)| node.left == px(knob_left(true)))?;
        (green == right).then_some(green)
    }

    /// The hint line of the row of `ladder`.
    fn hint_of(app: &mut App, ladder: Ladder) -> Option<String> {
        let mut hints = app.world_mut().query::<(&LadderHint, &Text)>();
        hints
            .iter(app.world())
            .find(|(hint, _)| hint.0 == ladder)
            .map(|(_, text)| text.0.clone())
    }

    fn corner_shading(app: &App) -> bool {
        app.world().resource::<Settings>().corner_shading
    }

    #[test]
    fn the_corner_shading_button_turns_it_off_and_on_and_shows_it() {
        let mut app = app_with_the_page_open(no_folder());
        let before = corner_shading(&app);
        activate(&mut app, SettingsAction::Switch(Switch::CornerShading));
        assert_eq!(corner_shading(&app), !before);
        assert_eq!(shown_on(&mut app, Switch::CornerShading), Some(!before));
        assert_eq!(
            vsync(&app),
            Settings::default().vsync,
            "vsync is left alone"
        );
        activate(&mut app, SettingsAction::Switch(Switch::CornerShading));
        assert_eq!(corner_shading(&app), before);
        assert_eq!(shown_on(&mut app, Switch::CornerShading), Some(before));
    }

    fn setting(app: &App, ladder: Ladder) -> QualitySetting {
        ladder.of(app.world().resource::<Settings>())
    }

    #[test]
    fn a_ladder_row_switches_its_setting_off_and_on_again_at_the_step_last_chosen() {
        // Issue #679: off draws nothing; on again draws the step last chosen.
        for ladder in Ladder::offered() {
            for step in Quality::STEPS {
                let mut app = app_with_the_page_open(no_folder());
                activate(&mut app, LadderStep(ladder, step));
                let start = setting(&app, ladder);
                activate(&mut app, ladder.action());
                let once = setting(&app, ladder);
                assert_eq!(once.on, !start.on, "{ladder:?} {step:?} turned over");
                assert_eq!(once.step, step, "{ladder:?}: the step is kept");
                let wanted = if once.on { step.name() } else { "Off" };
                assert_eq!(hint_of(&mut app, ladder).as_deref(), Some(wanted));
                assert_eq!(
                    shown_on(&mut app, Switch::Ladder(ladder)),
                    Some(once.on),
                    "the toggle of {ladder:?}"
                );
                activate(&mut app, ladder.action());
                assert_eq!(setting(&app, ladder), start, "{ladder:?} {step:?} back");
            }
        }
    }

    #[test]
    fn a_bar_of_a_ladder_row_chooses_its_step_and_keeps_the_switch() {
        for ladder in Ladder::offered() {
            for on in [false, true] {
                let mut app = app_with_the_page_open(no_folder());
                if setting(&app, ladder).on != on {
                    activate(&mut app, ladder.action());
                }
                for step in Quality::STEPS.into_iter().rev() {
                    activate(&mut app, LadderStep(ladder, step));
                    assert_eq!(
                        setting(&app, ladder),
                        QualitySetting { on, step },
                        "{ladder:?}"
                    );
                    let mut wanted = Settings::default();
                    *ladder.setting(&mut wanted) = QualitySetting { on, step };
                    assert_eq!(*app.world().resource::<Settings>(), wanted, "nothing else");
                }
            }
        }
    }

    #[test]
    fn the_keys_step_a_selected_ladder_down_and_up_without_wrapping_or_switching() {
        for ladder in Ladder::offered() {
            for on in [false, true] {
                let mut app = app_with_the_page_open(no_folder());
                if setting(&app, ladder).on != on {
                    activate(&mut app, ladder.action());
                }
                open(&mut app, SettingsSection::Graphics);
                select(&mut app, ladder.action());
                for _ in Quality::ALL {
                    tap(&mut app, KeyCode::ArrowLeft);
                }
                assert_eq!(
                    setting(&app, ladder),
                    QualitySetting {
                        on,
                        step: Quality::Low
                    }
                );
                tap(&mut app, KeyCode::ArrowRight);
                assert_eq!(setting(&app, ladder).step, Quality::Medium, "{ladder:?}");
                for _ in Quality::ALL {
                    tap(&mut app, KeyCode::ArrowRight);
                }
                assert_eq!(
                    setting(&app, ladder),
                    QualitySetting {
                        on,
                        step: Quality::High
                    }
                );
                assert_eq!(
                    app.world().resource::<SettingsSelection>().0,
                    ladder.action(),
                    "the row stays selected"
                );
            }
        }
    }

    #[test]
    fn the_switches_and_steps_are_written_to_the_settings_file_for_the_next_start() {
        use crate::settings::{load_settings, settings_file};
        let root = std::env::temp_dir().join(format!(
            "wanderlands-settings-page-ladders-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let mut app = app_with_the_page_open(DataFolder::open_folder(root.clone()));
        for ladder in Ladder::offered() {
            activate(&mut app, LadderStep(ladder, Quality::Medium));
            activate(&mut app, ladder.action());
            let changed = setting(&app, ladder);
            assert_eq!(ladder.of(&load_settings(&settings_file(&root))), changed);
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_keyboard_alone_can_open_the_graphics_section_and_turn_vsync_over() {
        let mut app = app_with_the_page_open(no_folder());
        let before = vsync(&app);
        tap(&mut app, KeyCode::ArrowRight);
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(open_section(&app), SettingsSection::Graphics);
        select(&mut app, SettingsAction::Switch(Switch::Vsync));
        tap(&mut app, KeyCode::Enter);
        assert_eq!(vsync(&app), !before);
    }

    fn distances(app: &App) -> (u32, u32) {
        let settings = app.world().resource::<Settings>();
        (settings.view_distance, settings.simulation_distance())
    }

    /// Moves the slider of `distance` to `stop`, as the pointer does.
    fn slide(app: &mut App, distance: SliderKind, stop: f32) {
        let mut sliders = app.world_mut().query::<(Entity, &SettingsSlider)>();
        let slider = sliders
            .iter(app.world())
            .find(|(_, slider)| slider.0 == distance)
            .map(|(entity, _)| entity);
        assert!(slider.is_some(), "the page shows the {distance:?} slider");
        if let Some(source) = slider {
            app.world_mut().trigger(ValueChange {
                source,
                value: stop,
                is_final: true,
            });
        }
        app.update();
    }

    #[test]
    fn the_page_shows_one_distance_slider_the_view_distance_with_its_value_in_chunks() {
        // specification/MENUS.md, Settings: the view distance is the only
        // distance the player sets; the simulation distance follows it.
        let mut app = app_with_the_page_open(no_folder());
        let mut sliders = app.world_mut().query::<&SettingsSlider>();
        let shown: Vec<SliderKind> = sliders
            .iter(app.world())
            .map(|s| s.0)
            .filter(|kind| {
                !matches!(
                    kind,
                    SliderKind::Loudness
                        | SliderKind::MusicLoudness
                        | SliderKind::MouseSensitivity
                        | SliderKind::ControllerTurnSpeed
                        | SliderKind::FieldOfView
                        | SliderKind::ScriptMemory
                        | SliderKind::RenderResolution
                        | SliderKind::FrameRateLimit
                )
            })
            .collect();
        assert_eq!(shown, vec![SliderKind::ViewDistance]);
        let texts = texts(&mut app);
        assert!(
            texts.iter().any(|text| text == VIEW_DISTANCE_LABEL),
            "{texts:?}"
        );
        assert!(
            !texts
                .iter()
                .any(|text| text.to_lowercase().contains("simulation")),
            "no simulation distance slider: {texts:?}"
        );
        let (view, _) = distances(&app);
        let wanted = distance_text(view);
        assert_eq!(
            texts.iter().filter(|text| **text == wanted).count(),
            1,
            "{texts:?}"
        );
    }

    #[test]
    fn moving_the_view_slider_sets_the_simulation_distance_too() {
        let mut app = app_with_the_page_open(no_folder());
        for (stop, chunks) in DISTANCE_CHOICES
            .into_iter()
            .enumerate()
            .chain(DISTANCE_CHOICES.into_iter().enumerate().rev())
        {
            slide(&mut app, SliderKind::ViewDistance, stop as f32);
            assert_eq!(distances(&app), (chunks, chunks));
        }
    }

    /// The settings page with the engine's slider at work, so that pointer
    /// events on a slider go the way they go in the game: from the thumb
    /// up to the slider, through the slider's own handling, to the page.
    /// A test app lays nothing out, so the slider's track counts as one
    /// pixel long: a drag of one pixel divided by the number of gaps
    /// between the stops is one stop.
    fn app_with_sliders_at_work() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<UiScale>()
            .init_resource::<bevy::picking::hover::PointerCaptureMap>()
            .init_state::<AppState>()
            .insert_resource(no_folder())
            .add_plugins((
                bevy::ui_widgets::SliderPlugin,
                MainMenuPlugin,
                SettingsPagePlugin,
            ));
        // A pointer event goes from a layer up to its parents and then to
        // its window: the engine reads both of every layer on the way, so
        // it must know what a window is, though the test app has none.
        app.world_mut().register_component::<Window>();
        app.update();
        activate(&mut app, MenuAction::Settings);
        app.update();
        app
    }

    /// One stop of a slider as a drag distance in a test app.
    const STOP: f32 = 1.0 / DISTANCE_LAST_STOP as f32;

    fn thumb(app: &mut App, distance: SliderKind) -> Entity {
        let mut thumbs = app.world_mut().query::<(Entity, &SliderHandle)>();
        let found = thumbs
            .iter(app.world())
            .find(|(_, thumb)| thumb.0 == distance)
            .map(|(entity, _)| entity);
        assert!(found.is_some(), "the {distance:?} slider has a thumb");
        found.unwrap_or(Entity::PLACEHOLDER)
    }

    fn mouse() -> bevy::picking::events::Pointer {
        use bevy::picking::pointer::{Location, PointerId};
        bevy::picking::events::Pointer::new(
            PointerId::Mouse,
            Location {
                target: bevy::camera::NormalizedRenderTarget::None {
                    width: 1280,
                    height: 720,
                },
                position: Vec2::ZERO,
            },
        )
    }

    /// Presses the pointer on the thumb of `distance` and starts to drag.
    fn start_drag(app: &mut App, distance: SliderKind) -> Entity {
        use bevy::picking::{backend::HitData, events::PointerDragStart, pointer::PointerButton};
        let entity = thumb(app, distance);
        app.world_mut().trigger(PointerDragStart {
            entity,
            pointer: mouse(),
            button: PointerButton::Primary,
            hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        });
        app.update();
        entity
    }

    /// Moves the dragged thumb to `stops` stops right of where the drag
    /// started (left when negative).
    fn drag_to(app: &mut App, entity: Entity, stops: f32) {
        use bevy::picking::{events::PointerDrag, pointer::PointerButton};
        app.world_mut().trigger(PointerDrag {
            entity,
            pointer: mouse(),
            button: PointerButton::Primary,
            distance: Vec2::new(stops * STOP, 0.0),
            delta: Vec2::ZERO,
        });
        app.update();
    }

    /// Lets the dragged thumb go `stops` stops from where the drag started.
    fn end_drag(app: &mut App, entity: Entity, stops: f32) {
        use bevy::picking::{events::PointerDragEnd, pointer::PointerButton};
        app.world_mut().trigger(PointerDragEnd {
            entity,
            pointer: mouse(),
            button: PointerButton::Primary,
            distance: Vec2::new(stops * STOP, 0.0),
        });
        app.update();
    }

    #[test]
    fn dragging_the_view_thumb_with_the_pointer_changes_the_view_distance() {
        let mut app = app_with_sliders_at_work();
        let before = app.world().resource::<Settings>().view_distance;
        let dragged = start_drag(&mut app, SliderKind::ViewDistance);
        drag_to(&mut app, dragged, 1.0);
        let during = app.world().resource::<Settings>().view_distance;
        assert!(
            during > before,
            "it changes while dragged: {before} to {during}"
        );
        end_drag(&mut app, dragged, 2.0);
        assert_eq!(
            app.world().resource::<Settings>().view_distance,
            DISTANCE_CHOICES[distance_stop(before) + 2]
        );
        let texts = texts(&mut app);
        let wanted = distance_text(DISTANCE_CHOICES[distance_stop(before) + 2]);
        assert!(texts.contains(&wanted), "the page shows it: {texts:?}");
    }

    #[test]
    fn the_left_and_right_keys_move_the_selected_slider() {
        let mut app = app_with_the_page_open(no_folder());
        open(&mut app, SettingsSection::Graphics);
        select(&mut app, SettingsAction::Slider(SliderKind::ViewDistance));
        let before = app.world().resource::<Settings>().view_distance;
        tap(&mut app, KeyCode::ArrowRight);
        let raised = app.world().resource::<Settings>().view_distance;
        assert!(raised > before, "right raises it: {before} to {raised}");
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(app.world().resource::<Settings>().view_distance, before);
        assert_eq!(
            app.world().resource::<SettingsSelection>().0,
            SettingsAction::Slider(SliderKind::ViewDistance),
            "the slider stays selected"
        );
    }

    #[test]
    fn a_moved_slider_is_written_to_the_settings_file_for_the_next_start() {
        use crate::settings::{load_settings, settings_file};
        let root = std::env::temp_dir().join(format!(
            "wanderlands-settings-page-sliders-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let mut app = app_with_the_page_open(DataFolder::open_folder(root.clone()));
        slide(&mut app, SliderKind::ViewDistance, 3.0);
        let read = load_settings(&settings_file(&root));
        assert_eq!(
            (read.view_distance, read.simulation_distance()),
            (DISTANCE_CHOICES[3], DISTANCE_CHOICES[3])
        );
        let _ = std::fs::remove_dir_all(root);
    }

    fn loudness(app: &App) -> u32 {
        app.world().resource::<Settings>().volume
    }

    /// Opens the sound section and selects the loudness row with the keys.
    fn select_loudness(app: &mut App) {
        open(app, SettingsSection::Sound);
        select(app, SettingsAction::Slider(SliderKind::Loudness));
    }

    #[test]
    fn the_right_key_raises_the_selected_loudness_by_one_step_and_the_left_key_lowers_it() {
        // game-mechanics/SOUND.md, Loudness setting: steps of 5%.
        let mut app = app_with_the_page_open(no_folder());
        select_loudness(&mut app);
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(loudness(&app), 85);
        assert!(texts(&mut app).contains(&"Loudness".to_string()));
        assert!(texts(&mut app).contains(&"85%".to_string()));
        tap(&mut app, KeyCode::ArrowLeft);
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(loudness(&app), 75);
        assert_eq!(
            app.world().resource::<SettingsSelection>().0,
            SettingsAction::Slider(SliderKind::Loudness),
            "the slider stays selected"
        );
    }

    #[test]
    fn moving_the_loudness_slider_sets_the_loudness_to_the_percent_of_its_stop() {
        let mut app = app_with_the_page_open(no_folder());
        for stop in 0..=20 {
            slide(&mut app, SliderKind::Loudness, stop as f32);
            assert_eq!(loudness(&app), stop * 5);
        }
        slide(&mut app, SliderKind::Loudness, 2.4);
        assert_eq!(loudness(&app), 10, "between two stops, the nearer one");
        assert_eq!(
            distances(&app),
            (
                Settings::default().view_distance,
                Settings::default().simulation_distance()
            ),
            "the distances are left alone"
        );
    }

    #[test]
    fn the_sound_section_switches_the_games_music_and_sets_the_loudness_of_music_alone() {
        // specification/SOUND.md, Music, Settings; game-mechanics/SOUND.md,
        // Music: steps of 5%.
        let mut app = app_with_the_page_open(no_folder());
        activate(&mut app, SettingsAction::Switch(Switch::GameMusic));
        assert_eq!(shown_on(&mut app, Switch::GameMusic), Some(false));
        slide(&mut app, SliderKind::MusicLoudness, 3.0);
        assert!(texts(&mut app).contains(&"15%".to_string()));
        let wanted = Settings {
            game_music: false,
            music_volume: 15,
            ..Settings::default()
        };
        let settings = app.world().resource::<Settings>();
        assert_eq!(*settings, wanted, "and nothing else");
    }

    #[test]
    fn back_goes_back_to_the_main_menu_column() {
        let mut app = app_with_the_page_open(no_folder());
        activate(&mut app, SettingsAction::Back);
        app.update();
        assert_eq!(screen(&app), Some(MenuScreen::Column));
        assert_eq!(pages(&mut app), 0, "the page is gone");
    }

    #[test]
    fn the_back_key_goes_back_one_step_to_the_main_menu_column() {
        let mut app = app_with_the_page_open(no_folder());
        tap(&mut app, BACK_KEY);
        assert_eq!(screen(&app), Some(MenuScreen::Column));
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::MainMenu
        );
    }

    fn open_section(app: &App) -> SettingsSection {
        app.world().resource::<OpenSection>().0
    }

    /// Opens `section` by its name at the top of the page, as a click does.
    fn open(app: &mut App, section: SettingsSection) {
        activate(app, SettingsAction::Section(section));
        assert_eq!(open_section(app), section);
    }

    /// Moves the selection down with the keys until `wanted` is selected.
    fn select(app: &mut App, wanted: SettingsAction) {
        for _ in 0..SettingsSection::ALL.len() + 10 {
            if app.world().resource::<SettingsSelection>().0 == wanted {
                return;
            }
            tap(app, KeyCode::ArrowDown);
        }
        assert_eq!(app.world().resource::<SettingsSelection>().0, wanted);
    }

    /// The section each row of the page lies in, in the order of the page.
    fn rows_by_section(app: &mut App) -> Vec<(SettingsSection, SettingsAction)> {
        let mut sections = app.world_mut().query::<(&SectionRows, &Children)>();
        let mut found = Vec::new();
        for (section, rows) in sections.iter(app.world()) {
            for row in rows.iter() {
                if let Some(action) = app.world().get::<SettingsAction>(row) {
                    found.push((section.0, *action));
                }
            }
        }
        found.sort_by_key(|(section, _)| *section as usize);
        found
    }

    /// Whether the rows of `section` are shown.
    fn section_shown(app: &mut App, section: SettingsSection) -> bool {
        let mut sections = app.world_mut().query::<(&SectionRows, &Node)>();
        let found: Vec<bool> = sections
            .iter(app.world())
            .filter(|(rows, _)| rows.0 == section)
            .map(|(_, node)| node.display != Display::None)
            .collect();
        assert_eq!(found.len(), 1, "one place for the {section:?} rows");
        found.first().copied().unwrap_or(false)
    }

    #[test]
    fn each_section_holds_its_settings() {
        let mut app = app_with_the_page_open(no_folder());
        // specification/MENUS.md, Settings: Graphics holds the colour scheme,
        // the window mode, the render resolution, the frame rate limit,
        // vertical sync, the view distance, the field of view, anti-aliasing,
        // shadows and corner shading, in that order.
        let graphics = vec![
            SettingsAction::ColourScheme,
            SettingsAction::WindowMode,
            SettingsAction::Slider(SliderKind::RenderResolution),
            SettingsAction::Slider(SliderKind::FrameRateLimit),
            SettingsAction::Switch(Switch::Vsync),
            SettingsAction::Slider(SliderKind::ViewDistance),
            SettingsAction::Slider(SliderKind::FieldOfView),
            SettingsAction::Ladder(Ladder::AntiAliasing),
            SettingsAction::Ladder(Ladder::Shadows),
            SettingsAction::Switch(Switch::CornerShading),
        ];
        let wanted: Vec<(SettingsSection, SettingsAction)> = [
            (
                SettingsSection::Input,
                SettingsAction::Slider(SliderKind::MouseSensitivity),
            ),
            (
                SettingsSection::Input,
                SettingsAction::Slider(SliderKind::ControllerTurnSpeed),
            ),
            (
                SettingsSection::Sound,
                SettingsAction::Slider(SliderKind::Loudness),
            ),
            (
                SettingsSection::Sound,
                SettingsAction::Switch(Switch::GameMusic),
            ),
            (
                SettingsSection::Sound,
                SettingsAction::Slider(SliderKind::MusicLoudness),
            ),
        ]
        .into_iter()
        .chain(
            graphics
                .into_iter()
                .map(|row| (SettingsSection::Graphics, row)),
        )
        .chain([
            (
                SettingsSection::Mods,
                SettingsAction::Slider(SliderKind::ScriptMemory),
            ),
            (SettingsSection::Player, SettingsAction::Username),
        ])
        .collect();
        assert_eq!(rows_by_section(&mut app), wanted);
    }

    #[test]
    fn choosing_a_section_shows_its_settings_and_hides_the_others() {
        let mut app = app_with_the_page_open(no_folder());
        for section in [
            SettingsSection::Graphics,
            SettingsSection::Sound,
            SettingsSection::Input,
        ] {
            open(&mut app, section);
            for other in SettingsSection::ALL {
                assert_eq!(
                    section_shown(&mut app, other),
                    other == section,
                    "{other:?} with {section:?} open"
                );
            }
        }
    }

    #[test]
    fn a_reopened_page_starts_on_the_input_section_again() {
        let mut app = app_with_the_page_open(no_folder());
        open(&mut app, SettingsSection::Graphics);
        tap(&mut app, BACK_KEY);
        activate(&mut app, MenuAction::Settings);
        app.update();
        assert_eq!(open_section(&app), SettingsSection::Input);
        assert!(section_shown(&mut app, SettingsSection::Input));
    }

    fn selected(app: &App) -> SettingsAction {
        app.world().resource::<SettingsSelection>().0
    }

    #[test]
    fn left_and_right_open_the_section_they_move_to() {
        // specification/MENUS.md, Settings: with the keyboard, left and right
        // move along the names and open the section they move to, so the
        // selected name is always the open one. That they stop at the first
        // and the last name is our choice; no spec says it.
        let mut app = app_with_the_page_open(no_folder());
        use SettingsSection::{Graphics, Input, Mods, Player, Sound};
        let right = [Sound, Graphics, Mods, Player, Player].map(|to| (KeyCode::ArrowRight, to));
        let left = [Mods, Graphics, Sound, Input, Input].map(|to| (KeyCode::ArrowLeft, to));
        for (key, wanted) in right.into_iter().chain(left) {
            tap(&mut app, key);
            assert_eq!(open_section(&app), wanted, "after {key:?}");
            assert_eq!(selected(&app), SettingsAction::Section(wanted));
            assert!(section_shown(&mut app, wanted), "{wanted:?} is shown");
        }
    }

    #[test]
    fn down_goes_from_the_open_name_to_its_settings_and_back_and_up_returns() {
        // specification/MENUS.md, Settings: down goes from the names to the
        // open section's settings and on to Back; up from the first setting
        // goes back to the open section's name.
        for section in SettingsSection::ALL {
            let mut app = app_with_the_page_open(no_folder());
            open(&mut app, section);
            for row in section.rows().into_iter().chain([SettingsAction::Back]) {
                tap(&mut app, KeyCode::ArrowDown);
                assert_eq!(selected(&app), row, "down in {section:?}");
            }
            for _ in 0..section.rows().len() {
                tap(&mut app, KeyCode::ArrowUp);
            }
            assert_eq!(Some(&selected(&app)), section.rows().first());
            tap(&mut app, KeyCode::ArrowUp);
            assert_eq!(selected(&app), SettingsAction::Section(section));
            assert_eq!(open_section(&app), section);
        }
    }

    #[test]
    fn pointing_at_the_name_of_another_section_does_not_select_it() {
        // specification/MENUS.md, Settings: the selected name is always the
        // open one; choosing another section's name opens it.
        let mut app = app_with_the_page_open(no_folder());
        let mut names = app.world_mut().query::<(Entity, &SettingsAction)>();
        let sound = SettingsAction::Section(SettingsSection::Sound);
        let name = names
            .iter(app.world())
            .find(|(_, action)| **action == sound)
            .map(|(entity, _)| entity);
        assert!(name.is_some(), "the page shows the name");
        if let Some(name) = name {
            app.world_mut().entity_mut(name).insert(Hovered(true));
        }
        app.update();
        let input = SettingsSection::Input;
        assert_eq!(selected(&app), SettingsAction::Section(input));
        assert_eq!(open_section(&app), input);
    }

    #[test]
    fn a_row_that_scrolls_under_the_resting_pointer_is_not_selected() {
        // specification/MENUS.md, Settings: down goes from the names through
        // the settings to Back, wherever the pointer rests.
        use bevy::window::PrimaryWindow;
        let mut app = app_with_the_page_open(no_folder());
        let window = app.world_mut().spawn((Window::default(), PrimaryWindow));
        let window = window.id();
        let point = |app: &mut App, at: Vec2| {
            if let Some(mut window) = app.world_mut().get_mut::<Window>(window) {
                window.set_cursor_position(Some(at));
            }
        };
        point(&mut app, Vec2::splat(300.0));
        open(&mut app, SettingsSection::Graphics);
        let row = SettingsAction::Switch(Switch::Vsync);
        let mut rows = app.world_mut().query::<(Entity, &SettingsAction)>();
        let under = rows
            .iter(app.world())
            .find(|(_, action)| **action == row)
            .map(|(entity, _)| entity);
        assert!(under.is_some(), "the page shows the row");
        let Some(under) = under else { return };
        app.world_mut().entity_mut(under).insert(Hovered(true));
        app.update();
        let name = SettingsAction::Section(SettingsSection::Graphics);
        assert_eq!(selected(&app), name, "the pointer rests");
        point(&mut app, Vec2::splat(310.0));
        app.update();
        assert_eq!(selected(&app), row, "the pointer moved on the row");
    }

    #[test]
    fn the_script_memory_shows_its_recommended_minimum_and_warns_below_it() {
        // specification/MENUS.md, Settings; game-mechanics/MISC.md, Script memory: the
        // recommended minimum is 64 MiB and the starting value 256 MiB; less may be chosen,
        // with a warning that scripts may be stopped.
        let mut app = app_with_the_page_open(no_folder());
        open(&mut app, SettingsSection::Mods);
        let shown = texts(&mut app);
        assert!(
            shown.iter().any(|text| text.contains("minimum: 64 MiB")),
            "{shown:?}"
        );
        assert!(shown.contains(&"256 MiB".to_string()), "{shown:?}");
        assert!(!warned(&mut app));
        select(&mut app, SettingsAction::Slider(SliderKind::ScriptMemory));
        for (choice, below) in [(128, false), (64, false), (32, true), (16, true)] {
            tap(&mut app, KeyCode::ArrowLeft);
            assert_eq!(app.world().resource::<Settings>().script_memory, choice);
            assert_eq!(warned(&mut app), below, "at {choice} MiB");
        }
        let shown = texts(&mut app);
        assert!(
            shown.iter().any(|text| text.contains("may be stopped")),
            "{shown:?}"
        );
    }

    /// Whether the warning box shows.
    fn warned(app: &mut App) -> bool {
        let mut boxes = app
            .world_mut()
            .query_filtered::<&Node, With<MemoryWarning>>();
        boxes
            .iter(app.world())
            .any(|node| node.display != Display::None)
    }

    fn sensitivity(app: &App) -> u32 {
        app.world().resource::<Settings>().mouse_sensitivity
    }

    #[test]
    fn the_keys_change_the_mouse_sensitivity_one_step_at_a_time_within_its_range() {
        use crate::settings::{MAX_SENSITIVITY, MIN_SENSITIVITY, SENSITIVITY_STEP};
        let mut app = app_with_the_page_open(no_folder());
        select(
            &mut app,
            SettingsAction::Slider(SliderKind::MouseSensitivity),
        );
        let before = sensitivity(&app);
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(sensitivity(&app), before + SENSITIVITY_STEP);
        assert!(texts(&mut app).contains(&sensitivity_text(before + SENSITIVITY_STEP)));
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(sensitivity(&app), before);
        for _ in 0..2 * MAX_SENSITIVITY / SENSITIVITY_STEP {
            tap(&mut app, KeyCode::ArrowRight);
        }
        assert_eq!(sensitivity(&app), MAX_SENSITIVITY);
        for _ in 0..2 * MAX_SENSITIVITY / SENSITIVITY_STEP {
            tap(&mut app, KeyCode::ArrowLeft);
        }
        assert_eq!(sensitivity(&app), MIN_SENSITIVITY);
        assert_eq!(
            app.world().resource::<SettingsSelection>().0,
            SettingsAction::Slider(SliderKind::MouseSensitivity),
            "the slider stays selected"
        );
    }

    #[test]
    fn a_controller_alone_sets_its_turn_speed_from_60_to_360_and_it_is_kept() {
        // specification/MENUS.md, Settings; game-mechanics/CONTROLLER.md: 180
        // degrees per second at the start, 60 to 360. Kept for the next start.
        use crate::controls::simulated::{connect, tap as tap_button};
        use crate::settings::{load_settings, settings_file};
        let root = std::env::temp_dir().join(format!(
            "wanderlands-settings-page-turn-speed-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let mut app = app_with_the_page_open(DataFolder::open_folder(root.clone()));
        let pad = connect(&mut app);
        let speed = |app: &App| app.world().resource::<Settings>().controller_turn_speed;
        assert_eq!(speed(&app), 180);
        for _ in 0..2 {
            tap_button(&mut app, pad, GamepadButton::DPadDown);
        }
        assert_eq!(selected(&app), SliderKind::ControllerTurnSpeed.action());
        for (button, end) in [
            (GamepadButton::DPadRight, 360),
            (GamepadButton::DPadLeft, 60),
        ] {
            let before = speed(&app);
            tap_button(&mut app, pad, button);
            let one_step = speed(&app);
            assert!(one_step != before && one_step != end, "{button:?} steps");
            for _ in 0..40 {
                tap_button(&mut app, pad, button);
            }
            assert_eq!(speed(&app), end, "{button:?} stops at the end");
            assert!(texts(&mut app).contains(&turn_speed_text(end)));
            let kept = load_settings(&settings_file(&root)).controller_turn_speed;
            assert_eq!(kept, end, "read back at the next start");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    fn scheme(app: &App) -> ColourScheme {
        app.world().resource::<Settings>().colour_scheme
    }

    #[test]
    fn choosing_a_colour_scheme_applies_at_once_and_is_kept_for_the_next_start() {
        // specification/MENUS.md, Settings: a change applies at once and is
        // kept between sessions; specification/INTERFACE.md, Colour schemes:
        // the current scheme is the side on the green thumb.
        use crate::settings::{load_settings, settings_file};
        let root = std::env::temp_dir().join(format!(
            "wanderlands-settings-page-scheme-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let mut app = app_with_the_page_open(DataFolder::open_folder(root.clone()));
        app.add_plugins((crate::theme::ThemePlugin, crate::menu::ControlsPlugin));
        open(&mut app, SettingsSection::Graphics);
        for chosen in [ColourScheme::Dark, ColourScheme::Light, ColourScheme::Dark] {
            activate(&mut app, ValueSide::Scheme(chosen));
            assert_eq!(scheme(&app), chosen);
            let read = load_settings(&settings_file(&root));
            assert_eq!(read.colour_scheme, chosen, "in the file");
            let thumb = Paint::Accent.colour(chosen);
            let mut sides = app.world_mut().query::<(&ValueSide, &BackgroundColor)>();
            for (side, colour) in sides.iter(app.world()) {
                if let ValueSide::Scheme(own) = side {
                    assert_eq!(colour.0 == thumb, *own == chosen, "the {own:?} side");
                }
            }
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_keys_choose_the_side_of_the_colour_scheme() {
        // specification/INTERFACE.md, Colour schemes: the switch has the two
        // sides Light and Dark.
        let mut app = app_with_the_page_open(no_folder());
        open(&mut app, SettingsSection::Graphics);
        select(&mut app, SettingsAction::ColourScheme);
        for (key, wanted) in [
            (KeyCode::ArrowRight, ColourScheme::Dark),
            (KeyCode::ArrowRight, ColourScheme::Dark),
            (KeyCode::ArrowLeft, ColourScheme::Light),
            (KeyCode::Enter, ColourScheme::Dark),
        ] {
            tap(&mut app, key);
            assert_eq!(scheme(&app), wanted, "after {key:?}");
        }
    }

    #[test]
    fn the_display_settings_offer_their_choices_apply_at_once_and_are_kept() {
        // game-mechanics/GRAPHICS.md, Display settings: the choices.
        use crate::settings::{load_settings, settings_file};
        let name = format!("wanderlands-settings-page-display-{}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&root);
        let mut app = app_with_the_page_open(DataFolder::open_folder(root.clone()));
        open(&mut app, SettingsSection::Graphics);
        let resolutions = ["50%", "60%", "70%", "80%", "90%", "100%", "150%", "200%"];
        let limits = [
            "30 FPS",
            "60 FPS",
            "90 FPS",
            "120 FPS",
            "144 FPS",
            "240 FPS",
            "Unlimited",
        ];
        for (kind, choices) in [
            (SliderKind::RenderResolution, &resolutions[..]),
            (SliderKind::FrameRateLimit, &limits[..]),
        ] {
            select(&mut app, kind.action());
            for _ in choices {
                tap(&mut app, KeyCode::ArrowLeft);
            }
            for wanted in choices {
                let settings = app.world().resource::<Settings>().clone();
                assert_eq!(kind.text(&settings), *wanted);
                assert!(texts(&mut app).contains(&wanted.to_string()), "{wanted}");
                let kept = load_settings(&settings_file(&root));
                assert_eq!(kept, settings, "read back at the next start");
                tap(&mut app, KeyCode::ArrowRight);
            }
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_window_mode_shows_the_mode_the_key_chose_and_the_player_can_choose_it() {
        // specification/CONTROLS.md, Inventory and menu; MENUS.md, Settings.
        let mut app = app_with_the_page_open(no_folder());
        app.add_plugins(crate::settings::SettingsPlugin);
        open(&mut app, SettingsSection::Graphics);
        let shown = |app: &mut App| {
            let mut sides = app.world_mut().query::<(&ValueSide, &SwitchSide)>();
            let sides = sides.iter(app.world());
            let chosen: Vec<ScreenMode> = sides
                .filter(|(_, side)| side.chosen)
                .filter_map(|(value, _)| match value {
                    ValueSide::Window(mode) => Some(*mode),
                    ValueSide::Scheme(_) => None,
                })
                .collect();
            assert_eq!(chosen.len(), 1, "one mode is chosen");
            chosen.first().copied()
        };
        let mode = |app: &App| app.world().resource::<Settings>().window_mode;
        let [window, full] = ScreenMode::ALL;
        activate(&mut app, ValueSide::Window(window));
        assert_eq!((mode(&app), shown(&mut app)), (window, Some(window)));
        tap(&mut app, KeyCode::F11);
        assert_eq!((mode(&app), shown(&mut app)), (full, Some(full)));
        select(&mut app, SettingsAction::WindowMode);
        for (key, wanted) in [
            (KeyCode::ArrowLeft, window),
            (KeyCode::ArrowRight, full),
            (KeyCode::Enter, window),
        ] {
            tap(&mut app, key);
            assert_eq!(mode(&app), wanted, "after {key:?}");
        }
    }

    /// Adds what paints the controls, and paints them once.
    fn paint_controls(app: &mut App) {
        app.add_plugins((crate::theme::ThemePlugin, crate::menu::ControlsPlugin));
        app.update();
    }

    /// The choices with a component `C` that are filled with the accent.
    fn filled<C: Component + Copy>(app: &mut App) -> Vec<C> {
        let accent = Paint::Accent.colour(scheme(app));
        let mut sides = app
            .world_mut()
            .query_filtered::<(&C, &BackgroundColor), With<SwitchSide>>();
        sides
            .iter(app.world())
            .filter(|(_, colour)| colour.0 == accent)
            .map(|(choice, _)| *choice)
            .collect()
    }

    #[test]
    fn the_name_of_the_open_section_is_filled_with_the_accent_and_no_other() {
        // specification/INTERFACE.md, Controls and their states, Switch: the
        // chosen one of the settings sections sits on a thumb in the accent
        // colour.
        let mut app = app_with_the_page_open(no_folder());
        paint_controls(&mut app);
        for section in SettingsSection::ALL {
            open(&mut app, section);
            // Nor does moving the selection away.
            tap(&mut app, KeyCode::ArrowDown);
            assert_eq!(
                filled::<SettingsAction>(&mut app),
                vec![SettingsAction::Section(section)]
            );
        }
    }

    #[test]
    fn the_steps_of_a_setting_that_is_off_are_dimmed_and_keep_the_choice() {
        // specification/INTERFACE.md, Controls and their states, Switch: while
        // the setting it belongs to is switched off, the switch is dimmed and
        // keeps its choice.
        let mut app = app_with_the_page_open(no_folder());
        paint_controls(&mut app);
        for ladder in Ladder::offered() {
            activate(&mut app, LadderStep(ladder, Quality::Medium));
            for _ in 0..2 {
                activate(&mut app, ladder.action());
                let on = setting(&app, ladder).on;
                let lit =
                    filled::<LadderStep>(&mut app).contains(&LadderStep(ladder, Quality::Medium));
                assert_eq!(lit, on, "{ladder:?}: the chosen step is fully green");
                let mut sides = app
                    .world_mut()
                    .query::<(&LadderStep, &SwitchSide, &BackgroundColor)>();
                let (alpha, others): (Vec<f32>, Vec<f32>) = sides
                    .iter(app.world())
                    .filter(|(step, ..)| step.0 == ladder)
                    .map(|(_, side, colour)| (side.chosen, colour.0.alpha()))
                    .fold((vec![], vec![]), |(mut chosen, mut rest), (is, alpha)| {
                        if is {
                            chosen.push(alpha)
                        } else {
                            rest.push(alpha)
                        }
                        (chosen, rest)
                    });
                assert!(
                    alpha.len() == 1 && others.iter().all(|other| *other < alpha[0]),
                    "{ladder:?}: the choice still shows: {alpha:?} among {others:?}"
                );
            }
        }
    }

    #[test]
    fn the_control_of_the_selected_row_has_the_focus_ring_and_no_other() {
        // specification/INTERFACE.md, Controls and their states: focused, a
        // control shows the focus ring; a switch has it around the whole
        // track.
        let mut app = app_with_the_page_open(no_folder());
        paint_controls(&mut app);
        open(&mut app, SettingsSection::Graphics);
        for row in selection_order(SettingsSection::Graphics) {
            if row == SettingsAction::Back {
                continue;
            }
            select(&mut app, row);
            let ring = Paint::Focus.colour(scheme(&app));
            let section = |action| matches!(action, SettingsAction::Section(_));
            let mut controls = app
                .world_mut()
                .query::<(&FocusShown<SettingsAction>, &Outline)>();
            for (control, outline) in controls.iter(app.world()) {
                assert_eq!(
                    outline.color.to_srgba().to_u8_array()[..3]
                        == ring.to_srgba().to_u8_array()[..3]
                        && outline.color.alpha() > 0.0,
                    control.0 == row || (section(control.0) && section(row)),
                    "{:?} with {row:?} selected",
                    control.0
                );
            }
        }
    }

    #[test]
    fn a_scrollbar_shows_only_while_a_section_holds_more_than_fits() {
        // specification/INTERFACE.md, Controls and their states, Scrollbar.
        use bevy::ui_widgets::Scrollbar;
        let mut app = laid_out_page(1.0, 1280.0, 720.0);
        app.add_plugins(crate::menu::ControlsPlugin);
        for (section, wanted) in [
            (SettingsSection::Graphics, Visibility::Inherited),
            (SettingsSection::Input, Visibility::Hidden),
        ] {
            open(&mut app, section);
            for _ in 0..2 {
                app.update();
            }
            let mut bars = app
                .world_mut()
                .query_filtered::<&Visibility, With<Scrollbar>>();
            let shown: Vec<Visibility> = bars.iter(app.world()).copied().collect();
            assert_eq!(shown, vec![wanted], "in {section:?}");
        }
    }
}

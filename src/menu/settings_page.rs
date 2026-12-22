//! The settings page (`specification/MENUS.md`, Settings), a submenu that
//! **Settings** opens from the main menu's column and from the in-game
//! menu. Its settings are split into sections by topic (issue #646), in this
//! order:
//!
//! - Input: a slider for the mouse sensitivity, in percent.
//! - Sound: a slider for the volume of all sounds, in percent
//!   (`game-mechanics/SOUND.md`, Volume setting).
//! - Graphics: the colour scheme of the interface, a switch with the two
//!   sides Light and Dark (issue #875), vertical sync, on or off (issue
//!   #497), a slider for the view
//!   distance, in chunks, which sets the simulation distance too (issue
//!   #644), a slider for the field of view, in degrees (issue #828),
//!   anti-aliasing and, in the desktop versions only, shadows, each with a
//!   switch, on or off, and a step from low through medium to high (issues
//!   #569, #647 and #679), and corner shading, on or off (issue #566).
//! - Mods: a slider for the script memory, in MiB, with the recommended
//!   minimum and the starting value under it, and a warning when less than
//!   the recommended minimum is chosen (`game-mechanics/MISC.md`, Script
//!   memory; issue #859).
//!
//! The other settings come with issue #33.
//!
//! A change applies at once, without a restart, and is written to the
//! settings file straight away, so the next start reads it again.
//!
//! Under the page's
//! name a row with the names of the sections, then the rows of the open
//! section, one row a setting, and **Back** below. The page opens on the
//! first section; choosing a section's name shows its rows instead. A page
//! taller than the window scrolls (`specification/MENUS.md`, Settings): with
//! the mouse wheel, and to the selected row when the keys move the
//! selection.

use bevy::{
    input::mouse::{MouseScrollUnit, MouseWheel},
    prelude::*,
    ui::IgnoreScroll,
    ui_widgets::{
        Activate, Slider, SliderDragState, SliderRange, SliderStep, SliderThumb, SliderValue,
        TrackClick, ValueChange,
    },
};

use super::buttons::control_row;
use super::main_menu::{MenuScreen, menu_button};
use super::navigation::{
    FocusShown, MenuSelection, press_selected_on_confirm, select_hovered, selection_step,
    show_button_state, show_focus, stepped,
};
use super::pause_menu::PauseScreen;
use super::scrollbar::scrollbar;
use super::slider::{place_fill, place_thumb, slider_track};
use super::submenu::{
    BACK_KEY, BACK_LABEL, submenu_footer, submenu_header, submenu_panel, submenu_screen,
};
use super::switch::{
    ROW_SWITCH_HEIGHT, SECTION_SWITCH_HEIGHT, SwitchSide, switch_side, switch_track,
};
use crate::settings::{
    ColourScheme, DISTANCE_CHOICES, FIELD_OF_VIEW_STEP, MAX_FIELD_OF_VIEW, MAX_SENSITIVITY,
    MAX_VOLUME, MIN_FIELD_OF_VIEW, MIN_SENSITIVITY, Quality, QualitySetting,
    RECOMMENDED_SCRIPT_MEMORY, SENSITIVITY_STEP, STARTING_SCRIPT_MEMORY, Settings, VOLUME_STEP,
    largest_script_memory, nearest_field_of_view, nearest_script_memory, nearest_sensitivity,
    nearest_volume, script_memory_choices, store_settings,
};
use crate::storage::DataFolder;
use crate::text::font::{interface_text, painted_text};
use crate::theme::{
    CONTENT_WIDTH, Dimmed, Fill, Ink, Paint, ROW_HEIGHT, SPACE_BUTTONS, SPACE_INSIDE, SPACE_SMALL,
    SPACE_TINY, TextStyle, focus_ring,
};

/// The name of the settings page, and the label of the buttons that open
/// it.
pub const SETTINGS_LABEL: &str = "Settings";
/// The line under the page's name.
pub const SETTINGS_HINT: &str = "Changes apply at once and are saved.";
/// The label of the colour scheme's row, recorded in `FEATURE-NAMES.md`.
pub const COLOUR_SCHEME_LABEL: &str = "Colour scheme";
/// The labels of the sliders. The names are recorded in
/// `FEATURE-NAMES.md`.
pub const VIEW_DISTANCE_LABEL: &str = "View distance";
pub const VOLUME_LABEL: &str = "Volume";
pub const MOUSE_SENSITIVITY_LABEL: &str = "Mouse sensitivity";
pub const FIELD_OF_VIEW_LABEL: &str = "Field of view";
pub const SCRIPT_MEMORY_LABEL: &str = "Script memory";
/// The names of the sections (plain words).
pub const INPUT_LABEL: &str = "Input";
pub const SOUND_LABEL: &str = "Sound";
pub const GRAPHICS_LABEL: &str = "Graphics";
pub const MODS_LABEL: &str = "Mods";

/// A section of the page: the settings of one topic (issue #646).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SettingsSection {
    Input,
    Sound,
    Graphics,
    Mods,
}

impl SettingsSection {
    /// Every section, in the order of the page.
    pub const ALL: [SettingsSection; 4] = [
        SettingsSection::Input,
        SettingsSection::Sound,
        SettingsSection::Graphics,
        SettingsSection::Mods,
    ];

    fn label(self) -> &'static str {
        match self {
            SettingsSection::Input => INPUT_LABEL,
            SettingsSection::Sound => SOUND_LABEL,
            SettingsSection::Graphics => GRAPHICS_LABEL,
            SettingsSection::Mods => MODS_LABEL,
        }
    }

    /// The rows of the section, in the order of the page. The shadows row
    /// is left out where the game does not offer shadows.
    fn rows(self) -> Vec<SettingsAction> {
        match self {
            SettingsSection::Input => vec![SettingsAction::Slider(SliderKind::MouseSensitivity)],
            SettingsSection::Sound => vec![SettingsAction::Slider(SliderKind::Volume)],
            SettingsSection::Graphics => [
                SettingsAction::ColourScheme,
                SettingsAction::Switch(Switch::Vsync),
                SettingsAction::Slider(SliderKind::ViewDistance),
                SettingsAction::Slider(SliderKind::FieldOfView),
            ]
            .into_iter()
            .chain(Ladder::offered().map(Ladder::action))
            .chain([SettingsAction::Switch(Switch::CornerShading)])
            .collect(),
            SettingsSection::Mods => vec![SettingsAction::Slider(SliderKind::ScriptMemory)],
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
    /// Whether a setting with quality steps is on.
    Ladder(Ladder),
}

impl Switch {
    /// Whether the setting is on in `settings`.
    pub fn of(self, settings: &Settings) -> bool {
        match self {
            Switch::Vsync => settings.vsync,
            Switch::CornerShading => settings.corner_shading,
            Switch::Ladder(ladder) => ladder.of(settings).on,
        }
    }

    /// Turns the setting over in `settings`, and nothing else; a ladder
    /// keeps its step.
    fn flip(self, settings: &mut Settings) {
        match self {
            Switch::Vsync => settings.vsync = !settings.vsync,
            Switch::CornerShading => settings.corner_shading = !settings.corner_shading,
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
    /// The ladders the game offers here, in the order of the page.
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

/// The label of the row of `ladder` for the setting `setting`: its step
/// while on, off while off.
pub fn ladder_label(ladder: Ladder, setting: QualitySetting) -> String {
    format!("{}: {}", ladder.name(), setting.drawn().name())
}

/// The label of the row of `switch` for the setting's value.
pub fn switch_label(switch: Switch, on: bool) -> String {
    format!("{}: {}", switch.name(), if on { "On" } else { "Off" })
}

/// The label of the vertical sync button for the setting's value.
pub fn vsync_label(vsync: bool) -> String {
    switch_label(Switch::Vsync, vsync)
}

/// The text beside a distance slider: the chunks and the square they form
/// around the player.
pub fn distance_text(chunks: u32) -> String {
    let side = chunks.isqrt();
    format!("{chunks} chunks ({side} x {side})")
}

/// The text beside the volume slider: the loudness in percent.
pub fn volume_text(percent: u32) -> String {
    format!("{percent}%")
}

/// The text beside the mouse sensitivity slider, in percent.
pub fn sensitivity_text(percent: u32) -> String {
    format!("{percent}%")
}

/// The text beside the field of view slider, in degrees.
pub fn field_of_view_text(degrees: u32) -> String {
    format!("{degrees}°")
}

/// The text beside the script memory slider, in MiB.
pub fn script_memory_text(mib: u32) -> String {
    format!("{mib} MiB")
}

/// The line under the script memory slider for a script memory of `mib` with
/// `largest` the largest choice: the recommended minimum, the starting value
/// and the range of the choices, or, below the recommended minimum, the
/// warning that scripts may be stopped.
pub fn script_memory_note(mib: u32, largest: u32) -> String {
    if mib < RECOMMENDED_SCRIPT_MEMORY {
        format!(
            "Less than the recommended {RECOMMENDED_SCRIPT_MEMORY} MiB: scripts may be stopped."
        )
    } else {
        let smallest = script_memory_choices(largest)[0];
        format!(
            "Recommended: at least {RECOMMENDED_SCRIPT_MEMORY} MiB. Starts at {STARTING_SCRIPT_MEMORY} MiB. Choices: {smallest} to {largest} MiB."
        )
    }
}

/// What a slider of the page sets. Each kind has its own number of stops, one
/// for each value the setting offers, from the lowest at stop 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliderKind {
    /// The view distance, which sets the simulation distance too.
    ViewDistance,
    Volume,
    MouseSensitivity,
    /// The field of view of the camera of play (issue #828).
    FieldOfView,
    /// The memory all scripts may use together (issue #859).
    ScriptMemory,
}

/// The last stop of the view distance slider: one stop for each of
/// [`DISTANCE_CHOICES`].
const DISTANCE_LAST_STOP: usize = DISTANCE_CHOICES.len() - 1;

/// The last stop of the volume slider: one stop for each step from 0% to
/// [`MAX_VOLUME`].
const VOLUME_LAST_STOP: usize = (MAX_VOLUME / VOLUME_STEP) as usize;

/// The last stop of the mouse sensitivity slider: one stop for each step
/// from [`MIN_SENSITIVITY`] to [`MAX_SENSITIVITY`].
const SENSITIVITY_LAST_STOP: usize =
    ((MAX_SENSITIVITY - MIN_SENSITIVITY) / SENSITIVITY_STEP) as usize;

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
    const ALL: [SliderKind; 5] = [
        SliderKind::ViewDistance,
        SliderKind::Volume,
        SliderKind::MouseSensitivity,
        SliderKind::FieldOfView,
        SliderKind::ScriptMemory,
    ];

    /// The last stop of the slider.
    fn last_stop(self) -> usize {
        match self {
            SliderKind::ViewDistance => DISTANCE_LAST_STOP,
            SliderKind::Volume => VOLUME_LAST_STOP,
            SliderKind::MouseSensitivity => SENSITIVITY_LAST_STOP,
            SliderKind::FieldOfView => FIELD_OF_VIEW_LAST_STOP,
            SliderKind::ScriptMemory => script_memory_choices(largest_script_memory()).len() - 1,
        }
    }

    /// The stop of the slider that stands for the setting in `settings`.
    fn stop(self, settings: &Settings) -> usize {
        match self {
            SliderKind::ViewDistance => distance_stop(settings.view_distance),
            SliderKind::Volume => (nearest_volume(settings.volume) / VOLUME_STEP) as usize,
            SliderKind::MouseSensitivity => {
                ((nearest_sensitivity(settings.mouse_sensitivity) - MIN_SENSITIVITY)
                    / SENSITIVITY_STEP) as usize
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
            SliderKind::Volume => settings.set_volume(stop as u32 * VOLUME_STEP),
            SliderKind::MouseSensitivity => {
                settings.set_mouse_sensitivity(MIN_SENSITIVITY + stop as u32 * SENSITIVITY_STEP)
            }
            SliderKind::FieldOfView => {
                settings.set_field_of_view(MIN_FIELD_OF_VIEW + stop as u32 * FIELD_OF_VIEW_STEP)
            }
            SliderKind::ScriptMemory => {
                if let Some(mib) = script_memory_choices(largest_script_memory()).get(stop) {
                    settings.set_script_memory(*mib);
                }
            }
        }
    }

    /// The value text beside the slider.
    fn text(self, settings: &Settings) -> String {
        match self {
            SliderKind::ViewDistance => distance_text(settings.view_distance),
            SliderKind::Volume => volume_text(settings.volume),
            SliderKind::MouseSensitivity => sensitivity_text(settings.mouse_sensitivity),
            SliderKind::FieldOfView => field_of_view_text(settings.field_of_view),
            SliderKind::ScriptMemory => script_memory_text(settings.script_memory),
        }
    }

    /// The line under the slider, if it has one, and whether it warns.
    fn note(self, settings: &Settings) -> Option<(String, bool)> {
        match self {
            SliderKind::ScriptMemory => Some((
                script_memory_note(settings.script_memory, largest_script_memory()),
                settings.script_memory < RECOMMENDED_SCRIPT_MEMORY,
            )),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            SliderKind::ViewDistance => VIEW_DISTANCE_LABEL,
            SliderKind::Volume => VOLUME_LABEL,
            SliderKind::MouseSensitivity => MOUSE_SENSITIVITY_LABEL,
            SliderKind::FieldOfView => FIELD_OF_VIEW_LABEL,
            SliderKind::ScriptMemory => SCRIPT_MEMORY_LABEL,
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
    /// The name of a section at the top of the page: opens the section.
    Section(SettingsSection),
    /// The row of the colour scheme: activating it changes to the other
    /// scheme, and the left and right keys choose the left and the right side
    /// of its switch while it is selected.
    ColourScheme,
    /// The row of a slider. The left and right keys move the slider while
    /// it is selected.
    Slider(SliderKind),
    /// A row that turns its setting on or off. It is never the switch of a
    /// ladder, whose row is a [`SettingsAction::Ladder`].
    Switch(Switch),
    /// The row of a setting with quality steps: activating it turns the
    /// setting on or off, keeping its step. The left and right keys step it
    /// down and up while it is selected, and a side of the row's switch
    /// chooses its step. Shadows are a row only where the game offers them.
    Ladder(Ladder),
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

    /// The switch the row turns over, if it is a switch row or a ladder
    /// row offered here.
    fn switch(self) -> Option<Switch> {
        match self {
            SettingsAction::Switch(switch) => Some(switch),
            _ => self.ladder().map(Switch::Ladder),
        }
    }

    /// The ladder the row steps, if it is a ladder row offered here.
    fn ladder(self) -> Option<Ladder> {
        match self {
            SettingsAction::Ladder(ladder) => Ladder::offered().find(|offered| *offered == ladder),
            _ => None,
        }
    }
}

/// The rows and buttons the selection moves through while `section` is
/// open, in order: the names of the sections, the rows of the open section,
/// and **Back**.
fn selection_order(section: SettingsSection) -> Vec<SettingsAction> {
    SettingsSection::ALL
        .map(SettingsAction::Section)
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

    /// The names of the sections are one switch.
    fn focuses(&self, action: &SettingsAction) -> bool {
        match (self.0, action) {
            (SettingsAction::Section(_), SettingsAction::Section(_)) => true,
            (selected, action) => selected == *action,
        }
    }
}

/// The root of the settings page. It scrolls when the page is taller than
/// the window.
#[derive(Component)]
pub struct SettingsPage;

/// The column that holds everything on the page, from the page's name down
/// to **Back**: centred in the window when it fits, and scrolled when it
/// does not.
#[derive(Component)]
struct PageColumn;

/// How far one notch of the mouse wheel scrolls the page, in logical
/// pixels: one row and the space under it.
const WHEEL_STEP: f32 = ROW_HEIGHT + SPACE_SMALL;

/// The place of a section's rows; shown only while the section is open.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionRows(pub SettingsSection);

/// A side of the colour scheme's switch; choosing it chooses its scheme.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchemeSide(pub ColourScheme);

/// The text of a switch row, which shows the setting's value.
#[derive(Component)]
struct SwitchLabel(Switch);

/// The switch of a switch row, and its knob.
#[derive(Component)]
struct SwitchTrack(Switch);
#[derive(Component)]
struct SwitchKnob(Switch);

/// The text of a ladder row, which shows the value, its switch of the steps,
/// and a side of that switch; choosing a side chooses its step.
#[derive(Component)]
struct LadderLabel(Ladder);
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
/// The line under a slider that has one.
#[derive(Component)]
struct SliderNote(SliderKind);
#[derive(Component)]
struct SliderHandle(SliderKind);

/// The sizes of the switch and of the slider, in logical pixels.
const SWITCH_WIDTH: f32 = 48.0;
const SWITCH_HEIGHT: f32 = 26.0;
const KNOB_SIZE: f32 = 20.0;
const THUMB_SIZE: f32 = 20.0;
/// The widths of the switches: of the sections, the colour scheme and the
/// quality steps, as the approved mockups draw them.
const SECTION_SWITCH_WIDTH: f32 = 440.0;
const SCHEME_SWITCH_WIDTH: f32 = 220.0;
const LADDER_SWITCH_WIDTH: f32 = 240.0;
/// How far the page's scrollbar lies from the edges of the window.
/// Placeholder until the page has its own layout.
const SCROLLBAR_MARGIN: f32 = SPACE_SMALL;
/// The height of a slider row: its label, its slider and the space around.
const SLIDER_ROW_HEIGHT: f32 = ROW_HEIGHT;
/// How much higher a slider row with a line under its slider is.
const NOTE_HEIGHT: f32 = 24.0;
/// The room the rows of a section take: that of the graphics section, the
/// largest, so that **Back** stays in place when another section opens.
const SECTION_HEIGHT: f32 = 2.0 * SLIDER_ROW_HEIGHT + 5.0 * ROW_HEIGHT + 6.0 * SPACE_SMALL;

pub struct SettingsPagePlugin;

impl Plugin for SettingsPagePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Settings>()
            .init_resource::<SettingsSelection>()
            .init_resource::<OpenSection>()
            .add_message::<MouseWheel>()
            .add_systems(
                OnEnter(MenuScreen::Settings),
                spawn_page(MenuScreen::Settings),
            )
            .add_systems(
                OnEnter(PauseScreen::Settings),
                spawn_page(PauseScreen::Settings),
            )
            .add_systems(
                Update,
                (
                    select_hovered::<SettingsSelection>,
                    navigate_with_keys,
                    show_button_state::<SettingsSelection>,
                    show_focus::<SettingsSelection>,
                    show_sections,
                    show_scheme,
                    show_switches,
                    show_ladders,
                    show_sliders,
                    scroll_page,
                )
                    .chain()
                    .run_if(page_open),
            )
            .add_observer(on_settings_action)
            .add_observer(on_step_chosen)
            .add_observer(on_scheme_chosen)
            .add_observer(on_slider_change);
    }
}

/// True while the settings page is open, from either menu.
fn page_open(menu: Option<Res<State<MenuScreen>>>, pause: Option<Res<State<PauseScreen>>>) -> bool {
    menu.is_some_and(|menu| *menu.get() == MenuScreen::Settings)
        || pause.is_some_and(|pause| *pause.get() == PauseScreen::Settings)
}

/// Spawns the page, removed again when `screen` is left.
fn spawn_page<S: States + Copy>(
    screen: S,
) -> impl Fn(Commands, ResMut<SettingsSelection>, ResMut<OpenSection>, Res<Settings>) {
    move |mut commands, mut selection, mut open, settings| {
        *selection = SettingsSelection::default();
        *open = OpenSection::default();
        let mut page = commands.spawn((SettingsPage, DespawnOnExit(screen), submenu_screen()));
        // Above the menu it was opened from, which is a submenu too. The
        // page scrolls where it is taller than the window
        // (`specification/MENUS.md`, Settings): its column starts at the
        // top, and is centred by its margins where it fits.
        page.insert((
            GlobalZIndex(20),
            ScrollPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                overflow: Overflow::scroll_y(),
                ..default()
            },
        ));
        let area = page.id();
        let mut panel = Entity::PLACEHOLDER;
        page.with_children(|page| {
            page.spawn((
                PageColumn,
                Node {
                    flex_shrink: 0.0,
                    margin: UiRect::vertical(Val::Auto),
                    padding: UiRect::vertical(px(SPACE_BUTTONS)),
                    ..default()
                },
            ))
            .with_children(|column| {
                panel = column
                    .spawn((
                        submenu_panel(),
                        children![
                            submenu_header(SETTINGS_LABEL, SETTINGS_HINT),
                            section_names(open.0),
                        ],
                    ))
                    .id();
            });
            page.spawn((
                scrollbar(area, SCROLLBAR_MARGIN, SCROLLBAR_MARGIN),
                IgnoreScroll(BVec2::TRUE),
            ));
        });
        commands.entity(panel).with_children(|page| {
            for section in SettingsSection::ALL {
                page.spawn(section_rows(section, open.0))
                    .with_children(|rows| {
                        for row in section.rows() {
                            if let Some(kind) = row.slider() {
                                rows.spawn(slider_row(kind, &settings));
                            } else if let Some(ladder) = row.ladder() {
                                rows.spawn(ladder_row(ladder, &settings));
                            } else if let Some(switch) = row.switch() {
                                rows.spawn(switch_row(switch, &settings));
                            } else if row == SettingsAction::ColourScheme {
                                rows.spawn(scheme_row(settings.colour_scheme));
                            }
                        }
                    });
            }
            page.spawn(submenu_footer(menu_button(
                SettingsAction::Back,
                BACK_LABEL,
            )));
        });
    }
}

/// How the place of a section's rows is shown: in the column while the
/// section is open, not at all otherwise.
fn section_display(section: SettingsSection, open: SettingsSection) -> Display {
    if section == open {
        Display::Flex
    } else {
        Display::None
    }
}

/// The place of the rows of `section`, a column as wide as the content.
fn section_rows(section: SettingsSection, open: SettingsSection) -> impl Bundle {
    (
        SectionRows(section),
        Node {
            display: section_display(section, open),
            width: px(CONTENT_WIDTH),
            // As high as the largest section, but giving way, as the rows do,
            // where the interface is drawn larger than the window holds.
            height: px(SECTION_HEIGHT),
            min_height: px(0),
            flex_direction: FlexDirection::Column,
            row_gap: px(SPACE_SMALL),
            ..default()
        },
    )
}

/// The switch of the names of the sections, each of which opens its section;
/// the open one is the chosen side.
fn section_names(open: SettingsSection) -> impl Bundle {
    let [input, sound, graphics, mods] = SettingsSection::ALL.map(|section| {
        switch_side(
            SettingsAction::Section(section),
            section.label(),
            section == open,
        )
    });
    (
        Node {
            width: px(CONTENT_WIDTH),
            ..default()
        },
        children![(
            switch_track(SECTION_SWITCH_WIDTH, SECTION_SWITCH_HEIGHT),
            FocusShown(SettingsAction::Section(open)),
            children![input, sound, graphics, mods],
        )],
    )
}

/// The row of the colour scheme: its name, and a switch with the two sides
/// Light and Dark (`specification/INTERFACE.md`, Controls and their states).
/// The current scheme is the side on the green thumb.
fn scheme_row(scheme: ColourScheme) -> impl Bundle {
    let [light, dark] =
        ColourScheme::ALL.map(|own| switch_side(SchemeSide(own), own.name(), own == scheme));
    (
        control_row(
            SettingsAction::ColourScheme,
            Node {
                height: px(ROW_HEIGHT),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
        ),
        children![
            (
                Text::new(COLOUR_SCHEME_LABEL),
                interface_text(TextStyle::Setting)
            ),
            (
                switch_track(SCHEME_SWITCH_WIDTH, ROW_SWITCH_HEIGHT),
                FocusShown(SettingsAction::ColourScheme),
                children![light, dark],
            ),
        ],
    )
}

/// The row of a switch: its label, which shows the value, and a switch.
fn switch_row(switch: Switch, settings: &Settings) -> impl Bundle {
    let on = switch.of(settings);
    (
        control_row(
            switch.action(),
            Node {
                height: px(ROW_HEIGHT),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
        ),
        children![
            (
                SwitchLabel(switch),
                Text::new(switch_label(switch, on)),
                interface_text(TextStyle::Setting)
            ),
            switch_widget(switch, on),
        ],
    )
}

/// The switch of `switch`: a track with a knob, at the right when on.
fn switch_widget(switch: Switch, on: bool) -> impl Bundle {
    (
        SwitchTrack(switch),
        Node {
            width: px(SWITCH_WIDTH),
            height: px(SWITCH_HEIGHT),
            flex_shrink: 0.0,
            border_radius: BorderRadius::MAX,
            ..default()
        },
        switch_fill(on),
        focus_ring(Paint::Clear),
        FocusShown(switch.action()),
        children![(
            SwitchKnob(switch),
            Node {
                position_type: PositionType::Absolute,
                top: px((SWITCH_HEIGHT - KNOB_SIZE) / 2.0),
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

/// The row of a ladder: its label, which shows the value, a switch of the
/// steps and the setting's toggle.
fn ladder_row(ladder: Ladder, settings: &Settings) -> impl Bundle {
    let setting = ladder.of(settings);
    let [low, medium, high] = Quality::STEPS
        .map(|step| switch_side(LadderStep(ladder, step), step.name(), step == setting.step));
    (
        control_row(
            ladder.action(),
            Node {
                height: px(ROW_HEIGHT),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
        ),
        children![
            (
                LadderLabel(ladder),
                Text::new(ladder_label(ladder, setting)),
                interface_text(TextStyle::Setting)
            ),
            (
                Node {
                    column_gap: px(SPACE_INSIDE),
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
                    switch_widget(Switch::Ladder(ladder), setting.on),
                ],
            ),
        ],
    )
}

fn switch_fill(on: bool) -> Fill {
    Fill(if on { Paint::Accent } else { Paint::Track })
}

/// Where the knob of the switch sits: at the right when on.
fn knob_left(on: bool) -> f32 {
    let inset = (SWITCH_HEIGHT - KNOB_SIZE) / 2.0;
    if on {
        SWITCH_WIDTH - KNOB_SIZE - inset
    } else {
        inset
    }
}

/// How far along its travel the thumb of a `kind` slider sits whose value
/// is `value`, counted in stops, in percent. Between two stops while the
/// pointer drags the thumb.
fn thumb_percent(kind: SliderKind, value: f32) -> f32 {
    (100.0 * value / kind.last_stop().max(1) as f32).clamp(0.0, 100.0)
}

/// A slider row: the setting's name and value, and under them the slider
/// with one stop for each value.
fn slider_row(kind: SliderKind, settings: &Settings) -> impl Bundle {
    let stop = kind.stop(settings) as f32;
    let note = kind.note(settings);
    let height = if note.is_some() {
        SLIDER_ROW_HEIGHT + NOTE_HEIGHT
    } else {
        SLIDER_ROW_HEIGHT
    };
    let (note, warns) = note.unwrap_or_default();
    (
        control_row(
            kind.action(),
            Node {
                height: px(height),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                row_gap: px(SPACE_SMALL),
                ..default()
            },
        ),
        children![
            (
                Node {
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                },
                children![
                    (Text::new(kind.label()), interface_text(TextStyle::Setting)),
                    (
                        SliderText(kind),
                        Text::new(kind.text(settings)),
                        interface_text(TextStyle::Label)
                    ),
                ],
            ),
            (
                SettingsSlider(kind),
                Slider {
                    track_click: TrackClick::Snap,
                    ..default()
                },
                SliderRange::new(0.0, kind.last_stop() as f32),
                SliderStep(1.0),
                // No rounding by the slider itself: while the pointer drags
                // the thumb, the value lies between two stops and the thumb
                // follows the pointer. The setting is the nearest stop.
                SliderValue(stop),
                slider_track(
                    THUMB_SIZE,
                    thumb_percent(kind, stop),
                    SliderFill(kind),
                    (SliderHandle(kind), SliderThumb, FocusShown(kind.action()),),
                ),
            ),
            (
                SliderNote(kind),
                Text::new(note.clone()),
                painted_text(TextStyle::Hint, note_paint(warns)),
                Node {
                    display: if note.is_empty() {
                        Display::None
                    } else {
                        Display::Flex
                    },
                    ..default()
                },
            ),
        ],
    )
}

/// The colour of the line under a slider: a warning stands out.
fn note_paint(warns: bool) -> Paint {
    if warns {
        Paint::WarningText
    } else {
        Paint::SecondaryText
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
    settings: &mut Settings,
    data_folder: Option<&DataFolder>,
) {
    let stop = kind.stop(settings) as isize + step;
    let stop = stop.clamp(0, kind.last_stop() as isize) as usize;
    set_slider(kind, stop, settings, data_folder);
}

/// Sets the `kind` slider's setting to the value at `stop`, and writes the
/// settings when that changed them.
fn set_slider(
    kind: SliderKind,
    stop: usize,
    settings: &mut Settings,
    data_folder: Option<&DataFolder>,
) {
    let mut changed = *settings;
    kind.set_stop(&mut changed, stop);
    if changed != *settings {
        *settings = changed;
        store_settings(data_folder, settings);
    }
}

/// Sets the colour scheme, and writes the settings when that changed them.
fn choose_scheme(
    scheme: ColourScheme,
    settings: &mut ResMut<Settings>,
    data_folder: Option<&DataFolder>,
) {
    if settings.colour_scheme != scheme {
        settings.colour_scheme = scheme;
        store_settings(data_folder, settings);
    }
}

/// The up and down keys and Tab move the selection; on a slider row the
/// left and right keys move the slider, elsewhere they move the selection
/// too; Enter and Space press the selected button; the back key goes back
/// one step.
#[allow(clippy::too_many_arguments)]
fn navigate_with_keys(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut selection: ResMut<SettingsSelection>,
    mut settings: ResMut<Settings>,
    data_folder: Option<Res<DataFolder>>,
    open: Res<OpenSection>,
    buttons: Query<(Entity, &SettingsAction)>,
    menu_state: Option<Res<State<MenuScreen>>>,
    menu: Option<ResMut<NextState<MenuScreen>>>,
    pause: Option<ResMut<NextState<PauseScreen>>>,
) {
    if keys.just_pressed(BACK_KEY) {
        go_back(menu, pause, opened_from_main_menu(menu_state.as_deref()));
        return;
    }
    let step = isize::from(keys.just_pressed(KeyCode::ArrowRight))
        - isize::from(keys.just_pressed(KeyCode::ArrowLeft));
    let mut sides = true;
    if let Some(kind) = selection.0.slider() {
        if step != 0 {
            // Only a real change marks the settings as changed.
            let mut changed = *settings;
            step_slider(kind, step, &mut changed, data_folder.as_deref());
            if changed != *settings {
                *settings = changed;
            }
        }
        sides = false;
    } else if let Some(ladder) = selection.0.ladder() {
        let quality = ladder.stepped(&settings, step);
        if step != 0 && quality != ladder.of(&settings).step {
            ladder.set_step(&mut settings, quality);
            store_settings(data_folder.as_deref(), &settings);
        }
        sides = false;
    } else if selection.0 == SettingsAction::ColourScheme {
        let [left, right] = ColourScheme::ALL;
        if step != 0 {
            choose_scheme(
                if step < 0 { left } else { right },
                &mut settings,
                data_folder.as_deref(),
            );
        }
        sides = false;
    }
    let moved = selection_step(&keys, sides);
    if moved != 0 {
        *selection = selection.moved(moved, open.0);
    }
    press_selected_on_confirm(&mut commands, &keys, &buttons, &selection.0);
}

/// Where the page scrolls to, in logical pixels from its top: `scroll`
/// moved by the wheel turned by `turned` (up is positive), then just far
/// enough to show the selected row from `row_top` to `row_bottom`, counted
/// from the top of the column, if there is one to show, within a column
/// `content` high seen through a window `view` high.
fn page_offset(scroll: f32, turned: f32, row: Option<(f32, f32)>, content: f32, view: f32) -> f32 {
    let furthest = (content - view).max(0.0);
    let mut wanted = scroll - turned;
    if let Some((top, bottom)) = row {
        // Down far enough to show the row's foot, then up far enough to
        // show its head, which wins in a window lower than the row.
        wanted = wanted.max(bottom - view).min(top);
    }
    if wanted.is_finite() {
        wanted.clamp(0.0, furthest)
    } else {
        0.0
    }
}

/// Scrolls the page with the mouse wheel, and keeps the selected row in
/// view when the keys move the selection.
fn scroll_page(
    mut wheel: MessageReader<MouseWheel>,
    keys: Res<ButtonInput<KeyCode>>,
    selection: Res<SettingsSelection>,
    mut pages: Query<(&mut ScrollPosition, &ComputedNode), With<SettingsPage>>,
    columns: Query<(&ComputedNode, &UiGlobalTransform), With<PageColumn>>,
    rows: Query<(&SettingsAction, &ComputedNode, &UiGlobalTransform)>,
) {
    let turned: f32 = wheel
        .read()
        .map(|turn| match turn.unit {
            MouseScrollUnit::Line => turn.y * WHEEL_STEP,
            MouseScrollUnit::Pixel => turn.y,
        })
        .sum();
    let keyed = [
        KeyCode::ArrowUp,
        KeyCode::ArrowDown,
        KeyCode::ArrowLeft,
        KeyCode::ArrowRight,
        KeyCode::Tab,
    ]
    .into_iter()
    .any(|key| keys.just_pressed(key));
    let Ok((column, column_at)) = columns.single() else {
        return;
    };
    let scale = column.inverse_scale_factor();
    let column_top = column_at.translation.y - column.size().y / 2.0;
    let row = (selection.is_changed() && keyed)
        .then(|| {
            rows.iter()
                .find(|(action, node, _)| **action == selection.0 && node.size().y > 0.0)
        })
        .flatten()
        .map(|(_, node, at)| {
            let top = at.translation.y - node.size().y / 2.0 - column_top;
            // With a little room around it, so that its edge is seen whole.
            (
                top * scale - SPACE_TINY,
                (top + node.size().y) * scale + SPACE_TINY,
            )
        });
    for (mut scroll, page) in &mut pages {
        let view = page.size().y * page.inverse_scale_factor();
        // Before the first layout the page has no height to scroll in.
        if view <= 0.0 {
            continue;
        }
        let content = column.size().y * scale;
        let wanted = page_offset(scroll.y, turned, row, content, view);
        if scroll.y != wanted {
            scroll.y = wanted;
        }
    }
}

/// Only the rows of the open section are shown, and its name is the chosen
/// side of the switch.
fn show_sections(
    open: Res<OpenSection>,
    selection: Res<SettingsSelection>,
    mut rows: Query<(&SectionRows, &mut Node)>,
    mut names: Query<(&SettingsAction, &mut SwitchSide)>,
) {
    for (section, mut node) in &mut rows {
        let wanted = section_display(section.0, open.0);
        if node.display != wanted {
            node.display = wanted;
        }
    }
    for (name, mut side) in &mut names {
        side.set_if_neq(SwitchSide {
            chosen: *name == SettingsAction::Section(open.0),
            focused: *name == selection.0,
        });
    }
}

/// The thumb of the colour scheme's switch is on the side of the current
/// scheme.
fn show_scheme(settings: Res<Settings>, mut sides: Query<(&SchemeSide, &mut SwitchSide)>) {
    for (scheme, mut side) in &mut sides {
        side.set_if_neq(SwitchSide {
            chosen: scheme.0 == settings.colour_scheme,
            focused: false,
        });
    }
}

/// Each switch row shows its setting's value, in its label and in its
/// switch.
fn show_switches(
    settings: Res<Settings>,
    mut labels: Query<(&SwitchLabel, &mut Text)>,
    mut switches: Query<(&SwitchTrack, &mut Fill)>,
    mut knobs: Query<(&SwitchKnob, &mut Node)>,
) {
    for (label, mut text) in &mut labels {
        let wanted = switch_label(label.0, label.0.of(&settings));
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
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

/// Each ladder row shows its setting's value, in its label and in its switch
/// of the steps, which is dimmed while the setting is off; its toggle is shown
/// with the others.
fn show_ladders(
    mut commands: Commands,
    settings: Res<Settings>,
    mut labels: Query<(&LadderLabel, &mut Text)>,
    switches: Query<(Entity, &LadderSwitch, Has<Dimmed>)>,
    mut steps: Query<(&LadderStep, &mut SwitchSide)>,
) {
    for (label, mut text) in &mut labels {
        let wanted = ladder_label(label.0, label.0.of(&settings));
        if text.0 != wanted {
            text.0 = wanted;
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
            focused: false,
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
    mut values: Query<(&SliderText, &mut Text), Without<SliderNote>>,
    mut notes: Query<(&SliderNote, &mut Text, &mut Ink), Without<SliderText>>,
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
    for (note, mut text, mut colour) in &mut notes {
        if let Some((wanted, warns)) = note.0.note(&settings) {
            if text.0 != wanted {
                text.0 = wanted;
            }
            colour.set_if_neq(Ink::new(note_paint(warns)));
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
    // Only a real change marks the settings as changed.
    let mut changed = *settings;
    set_slider(slider.0, stop, &mut changed, data_folder.as_deref());
    if changed != *settings {
        *settings = changed;
    }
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

/// A side of the colour scheme's switch that the player chose sets the scheme
/// and selects the row.
fn on_scheme_chosen(
    activate: On<Activate>,
    sides: Query<&SchemeSide>,
    mut selection: ResMut<SettingsSelection>,
    mut settings: ResMut<Settings>,
    data_folder: Option<Res<DataFolder>>,
) {
    let Ok(SchemeSide(scheme)) = sides.get(activate.entity) else {
        return;
    };
    selection.0 = SettingsAction::ColourScheme;
    choose_scheme(*scheme, &mut settings, data_folder.as_deref());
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
    match action {
        SettingsAction::Section(section) => {
            open.set_if_neq(OpenSection(*section));
        }
        SettingsAction::ColourScheme => {
            let other = settings.colour_scheme.other();
            choose_scheme(other, &mut settings, data_folder.as_deref());
        }
        // A ladder that is not offered here does nothing.
        SettingsAction::Switch(_) | SettingsAction::Ladder(_) => {}
        // A slider row only takes the selection; its slider and the left
        // and right keys set the value.
        SettingsAction::Slider(_) => {}
        SettingsAction::Back => {
            go_back(menu, pause, opened_from_main_menu(menu_state.as_deref()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::state::app::StatesPlugin;

    use crate::app_state::AppState;
    use crate::menu::main_menu::{MainMenuPlugin, MenuAction};
    use crate::menu::submenu::Submenu;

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

    #[test]
    fn the_page_is_a_submenu_with_its_name_the_vsync_option_and_a_way_back() {
        let mut app = app_with_the_page_open(no_folder());
        assert_eq!(pages(&mut app), 1, "one settings page, a submenu");
        let shown = texts(&mut app);
        for wanted in [
            SETTINGS_LABEL.to_string(),
            vsync_label(Settings::default().vsync),
            BACK_LABEL.to_string(),
        ] {
            assert!(shown.contains(&wanted), "{wanted} in {shown:?}");
        }
    }

    /// The page opened in a window of `width` by `height` logical pixels on
    /// a display scaled by `scale`, laid out by the engine's own layout.
    fn laid_out_page(scale: f32, width: f32, height: f32) -> App {
        use crate::assets::lookup::AssetLookup;
        use crate::text::font::InterfaceFontPlugin;
        use bevy::{
            input::InputPlugin,
            picking::DefaultPickingPlugins,
            render::{camera::CameraPlugin, texture::ManualTextureViews},
            text::TextPlugin,
            ui::UiPlugin,
            window::{PrimaryWindow, WindowResolution},
        };
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            AssetPlugin::default(),
            WindowPlugin {
                primary_window: None,
                ..default()
            },
            ImagePlugin::default(),
            CameraPlugin,
            TransformPlugin,
            InputPlugin,
            DefaultPickingPlugins,
            TextPlugin,
            UiPlugin,
        ))
        .init_resource::<AssetLookup>()
        .init_asset::<bevy::image::TextureAtlasLayout>()
        .init_resource::<ManualTextureViews>()
        .init_state::<AppState>()
        .insert_resource(no_folder())
        .add_plugins((InterfaceFontPlugin, MainMenuPlugin, SettingsPagePlugin));
        app.world_mut().spawn((
            Window {
                resolution: WindowResolution::new((width * scale) as u32, (height * scale) as u32)
                    .with_scale_factor_override(scale),
                ..default()
            },
            PrimaryWindow,
        ));
        app.world_mut().spawn(Camera2d);
        app.update();
        activate(&mut app, MenuAction::Settings);
        for _ in 0..3 {
            app.update();
        }
        app
    }

    /// Where the node of the first entity with `C` matching `wanted` lies
    /// in the window, from its top to its bottom in physical pixels, and its
    /// height in logical pixels.
    fn span_of<C: Component + PartialEq>(app: &mut App, wanted: &C) -> Option<(f32, f32, f32)> {
        let mut nodes = app
            .world_mut()
            .query::<(&C, &ComputedNode, &UiGlobalTransform)>();
        nodes
            .iter(app.world())
            .find(|(c, node, _)| *c == wanted && node.size.y > 0.0)
            .map(|(_, node, at)| {
                let half = node.size.y / 2.0;
                (
                    at.translation.y - half,
                    at.translation.y + half,
                    node.size.y * node.inverse_scale_factor,
                )
            })
    }

    #[test]
    fn a_page_taller_than_the_window_scrolls_so_every_setting_can_be_reached() {
        use bevy::input::{
            ButtonState,
            keyboard::{Key, KeyboardInput},
        };
        // specification/MENUS.md, Settings: a settings page taller than the
        // window scrolls, so every setting can be reached. A window of 640
        // by 360 logical pixels, smaller than the smallest the game allows
        // (854 by 480, `game-mechanics/MISC.md`, Window), and the window the
        // game starts with, 1280 by 720,
        // at every display scaling the game supports. Moving the selection
        // with the keys through every row of the open section and Back
        // brings each fully into the window, and no row is squeezed below
        // its height to fit; the wheel scrolls back up to the page's name.
        let windows = [(1.0, 640.0, 360.0)]
            .into_iter()
            .chain([1.0, 1.25, 1.5, 1.75, 2.0, 2.5].map(|scale| (scale, 1280.0, 720.0)));
        for (scale, width, height) in windows {
            let mut app = laid_out_page(scale, width, height);
            let section = SettingsSection::Graphics;
            activate(&mut app, SettingsAction::Section(section));
            for _ in 0..2 {
                app.update();
            }
            let window_height = (height * scale).round();
            let order = selection_order(section);
            let mut visited = Vec::new();
            for _ in 0..order.len() {
                // The engine's own input plugin reads the keys here, so a key
                // comes as the window sends it.
                for state in [ButtonState::Pressed, ButtonState::Released] {
                    app.world_mut().write_message(KeyboardInput {
                        key_code: KeyCode::ArrowDown,
                        logical_key: Key::ArrowDown,
                        state,
                        text: None,
                        repeat: false,
                        window: Entity::PLACEHOLDER,
                    });
                    app.update();
                }
                app.update();
                let selected = app.world().resource::<SettingsSelection>().0;
                visited.push(selected);
                let span = match selected {
                    // The names are the sides of one switch.
                    SettingsAction::Section(_) => {
                        let names = SettingsAction::Section(OpenSection::default().0);
                        span_of(&mut app, &FocusShown(names))
                    }
                    row => span_of(&mut app, &row),
                };
                assert!(span.is_some(), "{selected:?} was laid out");
                let Some((top, bottom, drawn)) = span else {
                    continue;
                };
                let wanted = match selected {
                    SettingsAction::Back => crate::theme::BUTTON_HEIGHT,
                    SettingsAction::Section(_) => SECTION_SWITCH_HEIGHT,
                    _ if selected.slider().is_some() => SLIDER_ROW_HEIGHT,
                    _ => ROW_HEIGHT,
                };
                assert!(
                    (drawn - wanted).abs() < 0.5,
                    "at {scale}x in {width} by {height} the {selected:?} row is {drawn} pixels high, not {wanted}: the page is squeezed",
                );
                assert!(
                    top >= -0.5 && bottom <= window_height + 0.5,
                    "at {scale}x in {width} by {height} the selected {selected:?} spans {top} to {bottom}, outside a window {window_height} pixels high",
                );
            }
            visited.sort_by_key(|action| order.iter().position(|a| a == action));
            assert_eq!(visited, order, "the keys went through every row and Back");
            app.world_mut().write_message(MouseWheel {
                unit: MouseScrollUnit::Line,
                x: 0.0,
                y: 100.0,
                window: Entity::PLACEHOLDER,
                phase: bevy::input::touch::TouchPhase::Moved,
            });
            for _ in 0..2 {
                app.update();
            }
            let title_size = crate::text::font::text_font(TextStyle::PanelTitle).font_size;
            let mut texts = app
                .world_mut()
                .query::<(&Text, &TextFont, &ComputedNode, &UiGlobalTransform)>();
            let title = texts
                .iter(app.world())
                .find(|(text, font, ..)| text.0 == SETTINGS_LABEL && font.font_size == title_size)
                .map(|(.., node, at)| at.translation.y - node.size.y / 2.0);
            assert!(
                title.is_some_and(|top| top >= -0.5),
                "at {scale}x in {width} by {height} the wheel scrolls up to the page's name, whose top is at {title:?}"
            );
        }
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
        assert!(texts(&mut app).contains(&switch_label(Switch::CornerShading, !before)));
        assert_eq!(
            vsync(&app),
            Settings::default().vsync,
            "vsync is left alone"
        );
        activate(&mut app, SettingsAction::Switch(Switch::CornerShading));
        assert_eq!(corner_shading(&app), before);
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
                assert!(
                    texts(&mut app).contains(&ladder_label(ladder, once)),
                    "the row shows {once:?}"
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
        select(&mut app, SettingsAction::Section(SettingsSection::Graphics));
        tap(&mut app, KeyCode::Enter);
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
                    SliderKind::Volume
                        | SliderKind::MouseSensitivity
                        | SliderKind::FieldOfView
                        | SliderKind::ScriptMemory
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

    fn volume(app: &App) -> u32 {
        app.world().resource::<Settings>().volume
    }

    /// Opens the sound section and selects the volume row with the keys.
    fn select_volume(app: &mut App) {
        open(app, SettingsSection::Sound);
        select(app, SettingsAction::Slider(SliderKind::Volume));
    }

    #[test]
    fn the_right_key_raises_the_selected_volume_by_one_step_and_the_left_key_lowers_it() {
        // game-mechanics/SOUND.md, Volume setting: steps of 5%.
        let mut app = app_with_the_page_open(no_folder());
        select_volume(&mut app);
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(volume(&app), 85);
        assert!(texts(&mut app).contains(&"85%".to_string()));
        tap(&mut app, KeyCode::ArrowLeft);
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(volume(&app), 75);
        assert_eq!(
            app.world().resource::<SettingsSelection>().0,
            SettingsAction::Slider(SliderKind::Volume),
            "the slider stays selected"
        );
    }

    #[test]
    fn moving_the_volume_slider_sets_the_volume_to_the_percent_of_its_stop() {
        let mut app = app_with_the_page_open(no_folder());
        for stop in 0..=20 {
            slide(&mut app, SliderKind::Volume, stop as f32);
            assert_eq!(volume(&app), stop * 5);
        }
        slide(&mut app, SliderKind::Volume, 2.4);
        assert_eq!(volume(&app), 10, "between two stops, the nearer one");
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
        // vertical sync, the view distance, the field of view, anti-aliasing,
        // shadows and corner shading, in that order.
        let graphics = vec![
            SettingsAction::ColourScheme,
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
                SettingsSection::Sound,
                SettingsAction::Slider(SliderKind::Volume),
            ),
        ]
        .into_iter()
        .chain(
            graphics
                .into_iter()
                .map(|row| (SettingsSection::Graphics, row)),
        )
        .chain([(
            SettingsSection::Mods,
            SettingsAction::Slider(SliderKind::ScriptMemory),
        )])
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

    #[test]
    fn the_keys_move_through_the_sections_then_the_open_sections_rows_then_back() {
        let mut app = app_with_the_page_open(no_folder());
        open(&mut app, SettingsSection::Sound);
        let mut visited = vec![app.world().resource::<SettingsSelection>().0];
        for _ in 0..6 {
            tap(&mut app, KeyCode::ArrowDown);
            visited.push(app.world().resource::<SettingsSelection>().0);
        }
        // The Sound name was activated last, so it is selected; down goes on
        // to Graphics and Mods, the open section's only row, Back, and round
        // again.
        assert_eq!(
            visited,
            vec![
                SettingsAction::Section(SettingsSection::Sound),
                SettingsAction::Section(SettingsSection::Graphics),
                SettingsAction::Section(SettingsSection::Mods),
                SettingsAction::Slider(SliderKind::Volume),
                SettingsAction::Back,
                SettingsAction::Section(SettingsSection::Input),
                SettingsAction::Section(SettingsSection::Sound),
            ]
        );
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
            shown
                .iter()
                .any(|text| text.contains("64 MiB") && text.contains("256 MiB")),
            "{shown:?}"
        );
        assert!(!shown.iter().any(|text| text.contains("may be stopped")));
        select(&mut app, SettingsAction::Slider(SliderKind::ScriptMemory));
        for _ in crate::settings::SCRIPT_MEMORY_CHOICES {
            tap(&mut app, KeyCode::ArrowLeft);
        }
        assert_eq!(app.world().resource::<Settings>().script_memory, 16);
        let shown = texts(&mut app);
        assert!(
            shown.iter().any(|text| text.contains("may be stopped")),
            "{shown:?}"
        );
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
            activate(&mut app, SchemeSide(chosen));
            assert_eq!(scheme(&app), chosen);
            let read = load_settings(&settings_file(&root));
            assert_eq!(read.colour_scheme, chosen, "in the file");
            let thumb = Paint::Accent.colour(chosen);
            let mut sides = app.world_mut().query::<(&SchemeSide, &BackgroundColor)>();
            for (side, colour) in sides.iter(app.world()) {
                assert_eq!(colour.0 == thumb, side.0 == chosen, "the {:?} side", side.0);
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
            // The selection on another name does not make that one green.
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
    fn a_scrollbar_shows_only_while_the_page_is_taller_than_the_window() {
        // specification/INTERFACE.md, Controls and their states, Scrollbar.
        use bevy::ui_widgets::Scrollbar;
        for (height, wanted) in [(360.0, Visibility::Inherited), (1400.0, Visibility::Hidden)] {
            let mut app = laid_out_page(1.0, 1280.0, height);
            app.add_plugins(crate::menu::ControlsPlugin);
            app.update();
            let mut bars = app
                .world_mut()
                .query_filtered::<&Visibility, With<Scrollbar>>();
            let shown: Vec<Visibility> = bars.iter(app.world()).copied().collect();
            assert_eq!(shown, vec![wanted], "in a window {height} high");
        }
    }
}

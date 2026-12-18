//! The settings page (`specification/MENUS.md`, Settings), a submenu that
//! **Settings** opens from the main menu's column and from the in-game
//! menu. Its settings are split into sections by topic (issue #646), in this
//! order:
//!
//! - Input: a slider for the mouse sensitivity, in percent.
//! - Sound: a slider for the volume of all sounds, in percent
//!   (`game-mechanics/SOUND.md`, Volume setting).
//! - Graphics: vertical sync, on or off (issue #497), a slider for the view
//!   distance, in chunks, which sets the simulation distance too (issue
//!   #644), anti-aliasing and, in the desktop versions only, shadows, each
//!   with a switch, on or off, and a step from low through medium to high
//!   (issues #569, #647 and #679), and corner shading, on or off (issue
//!   #566).
//!
//! The other settings come with issue #33.
//!
//! A change applies at once, without a restart, and is written to the
//! settings file straight away, so the next start reads it again.
//!
//! The layout follows `assets-src/ui/interface.figcraft`: under the page's
//! name a row with the names of the sections, then the rows of the open
//! section, one row a setting, and **Back** below. The page opens on the
//! first section; choosing a section's name shows its rows instead.

use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{
        Activate, Button, Slider, SliderDragState, SliderRange, SliderStep, SliderThumb,
        SliderValue, TrackClick, ValueChange,
    },
};

use super::buttons::MenuButton;
use super::main_menu::{MenuScreen, menu_button};
use super::navigation::{
    MenuSelection, press_selected_on_confirm, select_hovered, selection_step, show_button_state,
    stepped,
};
use super::pause_menu::PauseScreen;
use super::submenu::{BACK_KEY, BACK_LABEL, submenu_footer, submenu_header, submenu_screen};
use crate::settings::{
    DISTANCE_CHOICES, MAX_SENSITIVITY, MAX_VOLUME, MIN_SENSITIVITY, Quality, QualitySetting,
    SENSITIVITY_STEP, Settings, VOLUME_STEP, nearest_sensitivity, nearest_volume, shadows_offered,
    store_settings,
};
use crate::storage::DataFolder;
use crate::text::font::interface_text;
use crate::theme::{
    ACCENT_EDGE, BACKGROUND, BUTTON_HEIGHT, CONTENT_WIDTH, EDGE, EDGE_WIDTH, ROW_HEIGHT,
    SPACE_BUTTONS, SPACE_INSIDE, SPACE_SMALL, SPACE_TINY, SURFACE, TEXT, TEXT_MUTED, corners,
    framed,
};

/// The name of the settings page, and the label of the buttons that open
/// it.
pub const SETTINGS_LABEL: &str = "Settings";
/// The line under the page's name.
pub const SETTINGS_HINT: &str = "Changes apply at once and are saved.";
/// The labels of the sliders. The names are recorded in
/// `FEATURE-NAMES.md`.
pub const VIEW_DISTANCE_LABEL: &str = "View distance";
pub const VOLUME_LABEL: &str = "Volume";
pub const MOUSE_SENSITIVITY_LABEL: &str = "Mouse sensitivity";
/// The names of the sections (plain words).
pub const INPUT_LABEL: &str = "Input";
pub const SOUND_LABEL: &str = "Sound";
pub const GRAPHICS_LABEL: &str = "Graphics";

/// A section of the page: the settings of one topic (issue #646).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SettingsSection {
    Input,
    Sound,
    Graphics,
}

impl SettingsSection {
    /// Every section, in the order of the page.
    pub const ALL: [SettingsSection; 3] = [
        SettingsSection::Input,
        SettingsSection::Sound,
        SettingsSection::Graphics,
    ];

    fn label(self) -> &'static str {
        match self {
            SettingsSection::Input => INPUT_LABEL,
            SettingsSection::Sound => SOUND_LABEL,
            SettingsSection::Graphics => GRAPHICS_LABEL,
        }
    }

    /// The rows of the section, in the order of the page. The shadows row
    /// is left out where the game does not offer shadows.
    fn rows(self) -> Vec<SettingsAction> {
        match self {
            SettingsSection::Input => vec![SettingsAction::MouseSensitivity],
            SettingsSection::Sound => vec![SettingsAction::Volume],
            SettingsSection::Graphics => [SettingsAction::Vsync, SettingsAction::ViewDistance]
                .into_iter()
                .chain(Ladder::offered().map(Ladder::action))
                .chain([SettingsAction::CornerShading])
                .collect(),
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
            Switch::Vsync => SettingsAction::Vsync,
            Switch::CornerShading => SettingsAction::CornerShading,
            Switch::Ladder(ladder) => ladder.action(),
        }
    }
}

/// A graphics setting with a switch and a ladder of quality steps, from low
/// to high (issues #647 and #679), shown as a row with its value, a bar for
/// each step and its switch. Off is the switch's, not a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ladder {
    /// How the edges of what is drawn are smoothed.
    AntiAliasing,
    /// The sun's shadows (issue #569), offered only where
    /// [`shadows_offered`] says.
    Shadows,
}

impl Ladder {
    /// The ladders the game offers here, in the order of the page.
    pub fn offered() -> impl Iterator<Item = Ladder> {
        [Ladder::AntiAliasing, Ladder::Shadows]
            .into_iter()
            .filter(|ladder| *ladder != Ladder::Shadows || shadows_offered())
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
        match self {
            Ladder::AntiAliasing => SettingsAction::AntiAliasing,
            Ladder::Shadows => SettingsAction::Shadows,
        }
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

/// What a slider of the page sets. Each kind has its own number of stops, one
/// for each value the setting offers, from the lowest at stop 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliderKind {
    /// The view distance, which sets the simulation distance too.
    ViewDistance,
    Volume,
    MouseSensitivity,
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
    const ALL: [SliderKind; 3] = [
        SliderKind::ViewDistance,
        SliderKind::Volume,
        SliderKind::MouseSensitivity,
    ];

    /// The last stop of the slider.
    fn last_stop(self) -> usize {
        match self {
            SliderKind::ViewDistance => DISTANCE_LAST_STOP,
            SliderKind::Volume => VOLUME_LAST_STOP,
            SliderKind::MouseSensitivity => SENSITIVITY_LAST_STOP,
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
        }
    }

    /// The value text beside the slider.
    fn text(self, settings: &Settings) -> String {
        match self {
            SliderKind::ViewDistance => distance_text(settings.view_distance),
            SliderKind::Volume => volume_text(settings.volume),
            SliderKind::MouseSensitivity => sensitivity_text(settings.mouse_sensitivity),
        }
    }

    fn label(self) -> &'static str {
        match self {
            SliderKind::ViewDistance => VIEW_DISTANCE_LABEL,
            SliderKind::Volume => VOLUME_LABEL,
            SliderKind::MouseSensitivity => MOUSE_SENSITIVITY_LABEL,
        }
    }

    fn action(self) -> SettingsAction {
        match self {
            SliderKind::ViewDistance => SettingsAction::ViewDistance,
            SliderKind::Volume => SettingsAction::Volume,
            SliderKind::MouseSensitivity => SettingsAction::MouseSensitivity,
        }
    }
}

/// What a row or a button of the settings page does when the player
/// activates it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    /// The name of a section at the top of the page: opens the section.
    Section(SettingsSection),
    /// The row of the mouse sensitivity slider.
    MouseSensitivity,
    /// Turns vertical sync on or off.
    Vsync,
    /// The row of the view distance slider. The left and right keys move
    /// the slider while it is selected.
    ViewDistance,
    /// The row of the volume slider.
    Volume,
    /// Turns corner shading on or off.
    CornerShading,
    /// Turns the anti-aliasing on or off, keeping its step. The left and
    /// right keys step it down and up while it is selected, and a bar of
    /// the row chooses its step.
    AntiAliasing,
    /// Turns the shadows on or off, as anti-aliasing; only where the game
    /// offers shadows.
    Shadows,
    Back,
}

impl SettingsAction {
    /// The slider of the row, if it is a slider row.
    fn slider(self) -> Option<SliderKind> {
        match self {
            SettingsAction::ViewDistance => Some(SliderKind::ViewDistance),
            SettingsAction::Volume => Some(SliderKind::Volume),
            SettingsAction::MouseSensitivity => Some(SliderKind::MouseSensitivity),
            SettingsAction::Section(_)
            | SettingsAction::Vsync
            | SettingsAction::CornerShading
            | SettingsAction::AntiAliasing
            | SettingsAction::Shadows
            | SettingsAction::Back => None,
        }
    }

    /// The switch the row turns over, if it is a switch row or a ladder
    /// row offered here.
    fn switch(self) -> Option<Switch> {
        match self {
            SettingsAction::Vsync => Some(Switch::Vsync),
            SettingsAction::CornerShading => Some(Switch::CornerShading),
            _ => self.ladder().map(Switch::Ladder),
        }
    }

    /// The ladder the row steps, if it is a ladder row offered here.
    fn ladder(self) -> Option<Ladder> {
        Ladder::offered().find(|ladder| ladder.action() == self)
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

    /// A slider row is not pressed: the press belongs to its slider.
    fn shows_press(&self, action: &SettingsAction) -> bool {
        action.slider().is_none()
    }
}

/// The root of the settings page.
#[derive(Component)]
pub struct SettingsPage;

/// The place of a section's rows; shown only while the section is open.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionRows(pub SettingsSection);

/// The name of a section at the top of the page, and the mark under the
/// name of the open section.
#[derive(Component)]
struct SectionName(SettingsSection);
#[derive(Component)]
struct SectionMark(SettingsSection);

/// The text of a switch row, which shows the setting's value.
#[derive(Component)]
struct SwitchLabel(Switch);

/// The switch of a switch row, and its knob.
#[derive(Component)]
struct SwitchTrack(Switch);
#[derive(Component)]
struct SwitchKnob(Switch);

/// The text of a ladder row, which shows the value, and the bar of a step,
/// filled up to the setting's step; choosing a bar chooses its step.
#[derive(Component)]
struct LadderLabel(Ladder);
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

/// The sizes of the switch and of the slider, in logical pixels.
const SWITCH_WIDTH: f32 = 64.0;
const SWITCH_HEIGHT: f32 = 28.0;
const KNOB_SIZE: f32 = 24.0;
const THUMB_SIZE: f32 = 24.0;
const TRACK_HEIGHT: f32 = 8.0;
/// The height of a slider row: its label, its slider and the space around.
const SLIDER_ROW_HEIGHT: f32 = 80.0;
/// The height of the name of a section at the top of the page.
const TAB_HEIGHT: f32 = BUTTON_HEIGHT;
/// The height of the mark under the name of the open section.
const MARK_HEIGHT: f32 = 4.0;
/// The width and height of each bar of a ladder row.
const STEP_WIDTH: f32 = 16.0;
const STEP_HEIGHT: f32 = 24.0;
/// The room the rows of a section take: that of the graphics section, the
/// largest, so that **Back** stays in place when another section opens.
const SECTION_HEIGHT: f32 = SLIDER_ROW_HEIGHT + 4.0 * ROW_HEIGHT + 4.0 * SPACE_BUTTONS;

pub struct SettingsPagePlugin;

impl Plugin for SettingsPagePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Settings>()
            .init_resource::<SettingsSelection>()
            .init_resource::<OpenSection>()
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
                    show_sections,
                    show_switches,
                    show_ladders,
                    show_sliders,
                )
                    .chain()
                    .run_if(page_open),
            )
            .add_observer(on_settings_action)
            .add_observer(on_step_chosen)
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
        let mut page = commands.spawn((
            SettingsPage,
            DespawnOnExit(screen),
            submenu_screen(),
            children![
                submenu_header(SETTINGS_LABEL, SETTINGS_HINT),
                section_names(open.0),
            ],
        ));
        // Above the menu it was opened from, which is a submenu too.
        page.insert(GlobalZIndex(20));
        page.with_children(|page| {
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
            row_gap: px(SPACE_BUTTONS),
            ..default()
        },
    )
}

/// The row of the names of the sections, each a button that opens its
/// section; a mark under the name of the open one.
fn section_names(open: SettingsSection) -> impl Bundle {
    let width = (CONTENT_WIDTH - 2.0 * SPACE_BUTTONS) / SettingsSection::ALL.len() as f32;
    let name = move |section: SettingsSection| {
        let opened = section == open;
        (
            SettingsAction::Section(section),
            MenuButton,
            Button,
            Hovered::default(),
            Node {
                width: px(width),
                height: px(TAB_HEIGHT),
                flex_shrink: 0.0,
                border: UiRect::all(px(EDGE_WIDTH)),
                border_radius: corners(),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            framed(),
            BackgroundColor(SURFACE),
            children![
                (
                    SectionName(section),
                    Text::new(section.label()),
                    interface_text(2.0),
                    TextColor(section_name_colour(opened)),
                ),
                (
                    SectionMark(section),
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(SPACE_INSIDE),
                        right: px(SPACE_INSIDE),
                        bottom: px(SPACE_SMALL / 2.0),
                        height: px(MARK_HEIGHT),
                        border_radius: corners(),
                        ..default()
                    },
                    BackgroundColor(ACCENT_EDGE),
                    section_mark_visibility(opened),
                ),
            ],
        )
    };
    let [input, sound, graphics] = SettingsSection::ALL.map(name);
    (
        Node {
            width: px(CONTENT_WIDTH),
            column_gap: px(SPACE_BUTTONS),
            ..default()
        },
        children![input, sound, graphics],
    )
}

/// The name of the open section is in the text colour, the others muted.
fn section_name_colour(open: bool) -> Color {
    if open { TEXT } else { TEXT_MUTED }
}

fn section_mark_visibility(open: bool) -> Visibility {
    if open {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

/// The frame of a row of the page: as wide as the content column, with the
/// shared edge, and a button, so that pointing at it selects it.
fn row_frame(action: SettingsAction, node: Node) -> impl Bundle {
    (
        action,
        MenuButton,
        Button,
        Hovered::default(),
        Node {
            width: px(CONTENT_WIDTH),
            border: UiRect::all(px(EDGE_WIDTH)),
            border_radius: corners(),
            padding: UiRect::axes(px(SPACE_INSIDE), px(0)),
            ..node
        },
        framed(),
        BackgroundColor(SURFACE),
    )
}

/// The row of a switch: its label, which shows the value, and a switch.
fn switch_row(switch: Switch, settings: &Settings) -> impl Bundle {
    let on = switch.of(settings);
    (
        row_frame(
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
                interface_text(2.0)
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
            border_radius: corners(),
            ..default()
        },
        BackgroundColor(switch_colour(on)),
        children![(
            SwitchKnob(switch),
            Node {
                position_type: PositionType::Absolute,
                top: px((SWITCH_HEIGHT - KNOB_SIZE) / 2.0),
                left: px(knob_left(on)),
                width: px(KNOB_SIZE),
                height: px(KNOB_SIZE),
                border_radius: corners(),
                ..default()
            },
            BackgroundColor(TEXT),
        )],
    )
}

/// The row of a ladder: its label, which shows the value, a bar for each
/// step, filled up to the setting's step, and the setting's switch. Each bar
/// is a button that chooses its step.
fn ladder_row(ladder: Ladder, settings: &Settings) -> impl Bundle {
    let setting = ladder.of(settings);
    let bar = move |step: Quality| {
        (
            LadderStep(ladder, step),
            Button,
            Node {
                width: px(STEP_WIDTH),
                height: px(STEP_HEIGHT),
                border_radius: corners(),
                ..default()
            },
            BackgroundColor(step_colour(step, setting)),
        )
    };
    (
        row_frame(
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
                interface_text(2.0)
            ),
            (
                Node {
                    column_gap: px(SPACE_INSIDE),
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![
                    (
                        Node {
                            column_gap: px(SPACE_TINY),
                            ..default()
                        },
                        children![bar(Quality::Low), bar(Quality::Medium), bar(Quality::High)],
                    ),
                    switch_widget(Switch::Ladder(ladder), setting.on),
                ],
            ),
        ],
    )
}

/// The colour of the bar of `step` for `setting`: filled up to its step,
/// in the accent colour while on and muted while off, so the step that
/// turning it on draws stays visible.
fn step_colour(step: Quality, setting: QualitySetting) -> Color {
    match (step <= setting.step, setting.on) {
        (false, _) => EDGE,
        (true, true) => ACCENT_EDGE,
        (true, false) => TEXT_MUTED,
    }
}

fn switch_colour(on: bool) -> Color {
    if on { ACCENT_EDGE } else { EDGE }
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
    (
        row_frame(
            kind.action(),
            Node {
                height: px(SLIDER_ROW_HEIGHT),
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
                    (Text::new(kind.label()), interface_text(2.0)),
                    (
                        SliderText(kind),
                        Text::new(kind.text(settings)),
                        interface_text(2.0)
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
                Node {
                    height: px(THUMB_SIZE),
                    align_items: AlignItems::Center,
                    ..default()
                },
                children![
                    (
                        Node {
                            width: percent(100),
                            height: px(TRACK_HEIGHT),
                            border: UiRect::all(px(1)),
                            border_radius: corners(),
                            ..default()
                        },
                        BorderColor::all(EDGE),
                        BackgroundColor(BACKGROUND),
                    ),
                    // The thumb travels the track less its own width, so it
                    // never hangs over either end.
                    (
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(0),
                            right: px(THUMB_SIZE),
                            height: percent(100),
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        children![
                            (
                                SliderFill(kind),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: px(0),
                                    width: percent(thumb_percent(kind, stop)),
                                    height: px(TRACK_HEIGHT),
                                    border_radius: corners(),
                                    ..default()
                                },
                                BackgroundColor(ACCENT_EDGE),
                            ),
                            (
                                SliderHandle(kind),
                                SliderThumb,
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: percent(thumb_percent(kind, stop)),
                                    width: px(THUMB_SIZE),
                                    height: px(THUMB_SIZE),
                                    border: UiRect::all(px(EDGE_WIDTH)),
                                    border_radius: corners(),
                                    ..default()
                                },
                                BorderColor::all(ACCENT_EDGE),
                                BackgroundColor(TEXT),
                            ),
                        ],
                    ),
                ],
            ),
        ],
    )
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
    }
    let moved = selection_step(&keys, sides);
    if moved != 0 {
        *selection = selection.moved(moved, open.0);
    }
    press_selected_on_confirm(&mut commands, &keys, &buttons, &selection.0);
}

/// Only the rows of the open section are shown, and its name is marked.
fn show_sections(
    open: Res<OpenSection>,
    mut rows: Query<(&SectionRows, &mut Node)>,
    mut names: Query<(&SectionName, &mut TextColor)>,
    mut marks: Query<(&SectionMark, &mut Visibility)>,
) {
    if !open.is_changed() {
        return;
    }
    for (section, mut node) in &mut rows {
        let wanted = section_display(section.0, open.0);
        if node.display != wanted {
            node.display = wanted;
        }
    }
    for (name, mut colour) in &mut names {
        colour.set_if_neq(TextColor(section_name_colour(name.0 == open.0)));
    }
    for (mark, mut visibility) in &mut marks {
        visibility.set_if_neq(section_mark_visibility(mark.0 == open.0));
    }
}

/// Each switch row shows its setting's value, in its label and in its
/// switch.
fn show_switches(
    settings: Res<Settings>,
    mut labels: Query<(&SwitchLabel, &mut Text)>,
    mut switches: Query<(&SwitchTrack, &mut BackgroundColor)>,
    mut knobs: Query<(&SwitchKnob, &mut Node)>,
) {
    for (label, mut text) in &mut labels {
        let wanted = switch_label(label.0, label.0.of(&settings));
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
    for (track, mut colour) in &mut switches {
        colour.set_if_neq(BackgroundColor(switch_colour(track.0.of(&settings))));
    }
    for (knob, mut node) in &mut knobs {
        let left = px(knob_left(knob.0.of(&settings)));
        if node.left != left {
            node.left = left;
        }
    }
}

/// Each ladder row shows its setting's value, in its label and in its
/// bars; its switch is shown with the other switches.
fn show_ladders(
    settings: Res<Settings>,
    mut labels: Query<(&LadderLabel, &mut Text)>,
    mut steps: Query<(&LadderStep, &mut BackgroundColor)>,
) {
    for (label, mut text) in &mut labels {
        let wanted = ladder_label(label.0, label.0.of(&settings));
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
    for (step, mut colour) in &mut steps {
        let wanted = step_colour(step.1, step.0.of(&settings));
        colour.set_if_neq(BackgroundColor(wanted));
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
            let wanted = percent(thumb_percent(fill.0, shown[place(fill.0)]));
            if node.width != wanted {
                node.width = wanted;
            }
        }
        if let Some(thumb) = thumb {
            let wanted = percent(thumb_percent(thumb.0, shown[place(thumb.0)]));
            if node.left != wanted {
                node.left = wanted;
            }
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

/// A bar of a ladder row that the player chose sets the setting's step and
/// selects the row; whether the setting is on is kept.
fn on_step_chosen(
    activate: On<Activate>,
    bars: Query<&LadderStep>,
    mut selection: ResMut<SettingsSelection>,
    mut settings: ResMut<Settings>,
    data_folder: Option<Res<DataFolder>>,
) {
    let Ok(LadderStep(ladder, step)) = bars.get(activate.entity) else {
        return;
    };
    selection.0 = ladder.action();
    if ladder.of(&settings).step != *step {
        ladder.set_step(&mut settings, *step);
        store_settings(data_folder.as_deref(), &settings);
    }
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
        SettingsAction::Vsync
        | SettingsAction::CornerShading
        | SettingsAction::AntiAliasing
        | SettingsAction::Shadows => {}
        // A slider row only takes the selection; its slider and the left
        // and right keys set the value.
        SettingsAction::ViewDistance
        | SettingsAction::Volume
        | SettingsAction::MouseSensitivity => {}
        SettingsAction::Back => {
            go_back(menu, pause, opened_from_main_menu(menu_state.as_deref()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use bevy::state::app::StatesPlugin;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use crate::app_state::AppState;
    use crate::menu::main_menu::{MainMenuPlugin, MenuAction, MenuSelection};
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

    /// The page opened in a window of 1280 by 720 logical pixels on a display
    /// scaled by `scale`, laid out by the engine's own layout, as in the
    /// window the game starts with.
    fn laid_out_page(scale: f32) -> App {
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
                resolution: WindowResolution::new((1280.0 * scale) as u32, (720.0 * scale) as u32)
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

    #[test]
    fn the_page_fits_the_window_the_game_starts_with() {
        // Bevy's default window is 1280 by 720 logical pixels: at every
        // display scaling the game supports, the title and the Back button
        // lie inside it, so the page can be left by the mouse. Where the
        // window holds 720 interface pixels or more, no row is squeezed.
        for (scale, section) in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5]
            .into_iter()
            .flat_map(|scale| SettingsSection::ALL.map(|section| (scale, section)))
        {
            let mut app = laid_out_page(scale);
            activate(&mut app, SettingsAction::Section(section));
            for _ in 0..2 {
                app.update();
            }
            let shown = selection_order(section);
            let window_height = (720.0 * scale).round();
            let mut nodes = app
                .world_mut()
                .query::<(&Text, &TextFont, &ComputedNode, &UiGlobalTransform)>();
            // The title is the large "Settings"; the main menu's button
            // under the page has the same text, smaller.
            let title_size = interface_text(3.0).font_size;
            let title = nodes
                .iter(app.world())
                .find(|(text, font, ..)| text.0 == SETTINGS_LABEL && font.font_size == title_size)
                .map(|(.., node, transform)| (node.size, transform.translation));
            let mut buttons = app
                .world_mut()
                .query::<(&SettingsAction, &ComputedNode, &UiGlobalTransform)>();
            let back = buttons
                .iter(app.world())
                .find(|(action, ..)| **action == SettingsAction::Back)
                .map(|(_, node, transform)| (node.size, transform.translation));
            // Where the window is as high as the page, the column does not
            // squeeze a row below its height. Where the interface is drawn
            // larger, the rows give way to just fit the window.
            let mut rows = app.world_mut().query::<(&SettingsAction, &ComputedNode)>();
            let rows_fit = window_height / scale.round() >= 720.0;
            for (action, node) in rows.iter(app.world()) {
                if !rows_fit {
                    break;
                }
                let height = match action {
                    SettingsAction::Back => continue,
                    // The rows of the other sections are hidden.
                    _ if !shown.contains(action) => continue,
                    SettingsAction::Section(_) => TAB_HEIGHT,
                    _ if action.slider().is_some() => SLIDER_ROW_HEIGHT,
                    _ => ROW_HEIGHT,
                };
                let drawn = node.size.y * node.inverse_scale_factor;
                assert!(
                    (drawn - height).abs() < 0.5,
                    "at {scale}x in the {section:?} section the {action:?} row is {drawn} pixels high, not {height}: the page is squeezed",
                );
            }
            for (name, shown) in [("title", title), ("Back button", back)] {
                assert!(shown.is_some(), "the page shows the {name}");
                let Some((size, centre)) = shown else {
                    continue;
                };
                assert!(size.y > 0.0, "the {name} was laid out");
                assert!(
                    centre.y - size.y / 2.0 >= -0.5
                        && centre.y + size.y / 2.0 <= window_height + 0.5,
                    "at {scale}x the {name} spans {} to {}, outside a window {window_height} pixels high",
                    centre.y - size.y / 2.0,
                    centre.y + size.y / 2.0
                );
            }
        }
    }

    #[test]
    fn the_vsync_button_turns_vsync_off_and_on() {
        let mut app = app_with_the_page_open(no_folder());
        let before = vsync(&app);
        activate(&mut app, SettingsAction::Vsync);
        assert_eq!(vsync(&app), !before);
        activate(&mut app, SettingsAction::Vsync);
        assert_eq!(vsync(&app), before);
    }

    #[test]
    fn the_vsync_button_shows_the_setting() {
        let mut app = app_with_the_page_open(no_folder());
        activate(&mut app, SettingsAction::Vsync);
        let now = vsync(&app);
        assert!(texts(&mut app).contains(&vsync_label(now)));
        assert!(!texts(&mut app).contains(&vsync_label(!now)));
    }

    fn corner_shading(app: &App) -> bool {
        app.world().resource::<Settings>().corner_shading
    }

    #[test]
    fn the_page_shows_corner_shading_on_for_a_new_player() {
        // Issue #566: corner shading is a setting, on at the start.
        let mut app = app_with_the_page_open(no_folder());
        assert!(texts(&mut app).contains(&switch_label(Switch::CornerShading, true)));
    }

    #[test]
    fn the_corner_shading_button_turns_it_off_and_on_and_shows_it() {
        let mut app = app_with_the_page_open(no_folder());
        let before = corner_shading(&app);
        activate(&mut app, SettingsAction::CornerShading);
        assert_eq!(corner_shading(&app), !before);
        assert!(texts(&mut app).contains(&switch_label(Switch::CornerShading, !before)));
        assert_eq!(
            vsync(&app),
            Settings::default().vsync,
            "vsync is left alone"
        );
        activate(&mut app, SettingsAction::CornerShading);
        assert_eq!(corner_shading(&app), before);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn corner_shading_is_written_to_the_settings_file_for_the_next_start() {
        use crate::settings::{load_settings, settings_file};
        let root = std::env::temp_dir().join(format!(
            "wanderlands-settings-page-corners-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let mut app = app_with_the_page_open(DataFolder::open_folder(root.clone()));
        activate(&mut app, SettingsAction::CornerShading);
        let read = load_settings(&settings_file(&root));
        assert!(!read.corner_shading);
        let _ = std::fs::remove_dir_all(root);
    }

    fn setting(app: &App, ladder: Ladder) -> QualitySetting {
        ladder.of(app.world().resource::<Settings>())
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_desktop_page_shows_shadows_off_and_anti_aliasing_low_for_a_new_player() {
        // Issue #569: shadows are a desktop setting, off at the start. Issue
        // #647: anti-aliasing starts low, for an integrated graphics chip.
        let mut app = app_with_the_page_open(no_folder());
        let shown = texts(&mut app);
        for wanted in ["Shadows: Off", "Anti-aliasing: Low"] {
            assert!(
                shown.iter().any(|text| text == wanted),
                "{wanted} in {shown:?}"
            );
        }
    }

    #[cfg(target_arch = "wasm32")]
    #[test]
    fn the_web_page_does_not_offer_shadows() {
        let mut app = app_with_the_page_open(no_folder());
        assert!(
            !texts(&mut app)
                .iter()
                .any(|text| text.starts_with("Shadows"))
        );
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
    fn a_ladder_row_shows_off_while_off_and_its_step_while_on() {
        for ladder in Ladder::offered() {
            for step in Quality::STEPS {
                let on = QualitySetting { on: true, step };
                let off = QualitySetting { on: false, step };
                assert!(ladder_label(ladder, on).ends_with(step.name()), "{on:?}");
                assert!(ladder_label(ladder, off).ends_with("Off"), "{off:?}");
            }
        }
    }

    #[test]
    fn switching_a_ladder_changes_no_other_setting() {
        for ladder in Ladder::offered() {
            let mut app = app_with_the_page_open(no_folder());
            activate(&mut app, ladder.action());
            let mut wanted = Settings::default();
            Switch::Ladder(ladder).flip(&mut wanted);
            assert_eq!(*app.world().resource::<Settings>(), wanted, "{ladder:?}");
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
    fn the_enter_key_switches_a_selected_ladder() {
        for ladder in Ladder::offered() {
            let mut app = app_with_the_page_open(no_folder());
            let before = setting(&app, ladder);
            open(&mut app, SettingsSection::Graphics);
            select(&mut app, ladder.action());
            tap(&mut app, KeyCode::Enter);
            assert_eq!(
                setting(&app, ladder),
                QualitySetting {
                    on: !before.on,
                    ..before
                },
                "{ladder:?}"
            );
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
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
    fn the_on_and_off_labels_differ() {
        assert_ne!(vsync_label(true), vsync_label(false));
    }

    #[test]
    fn the_keyboard_alone_can_open_the_graphics_section_and_turn_vsync_over() {
        let mut app = app_with_the_page_open(no_folder());
        let before = vsync(&app);
        select(&mut app, SettingsAction::Section(SettingsSection::Graphics));
        tap(&mut app, KeyCode::Enter);
        assert_eq!(open_section(&app), SettingsSection::Graphics);
        select(&mut app, SettingsAction::Vsync);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(vsync(&app), !before);
    }

    #[test]
    fn the_keyboard_alone_can_go_back() {
        // Back is the last of the page's rows and buttons: down from the
        // first section, past the open section's rows.
        let mut app = app_with_the_page_open(no_folder());
        for _ in 1..selection_order(SettingsSection::Input).len() {
            tap(&mut app, KeyCode::ArrowDown);
        }
        assert_eq!(
            app.world().resource::<SettingsSelection>().0,
            SettingsAction::Back
        );
        tap(&mut app, KeyCode::Enter);
        assert_eq!(screen(&app), Some(MenuScreen::Column));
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
            .filter(|kind| !matches!(kind, SliderKind::Volume | SliderKind::MouseSensitivity))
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
    fn the_distance_text_names_the_chunks() {
        for chunks in DISTANCE_CHOICES {
            let text = distance_text(chunks);
            assert!(text.starts_with(&format!("{chunks} chunks")), "{text}");
        }
    }

    #[test]
    fn the_last_stop_of_the_view_slider_is_25_by_25_chunks() {
        // game-mechanics/WORLD.md, Simulation distance: the largest choice
        // is the square of 25 by 25 chunks.
        let mut app = app_with_the_page_open(no_folder());
        slide(
            &mut app,
            SliderKind::ViewDistance,
            DISTANCE_LAST_STOP as f32,
        );
        assert_eq!(distances(&app), (625, 625));
        app.update();
        let texts = texts(&mut app);
        let wanted = distance_text(625);
        assert!(wanted.contains("25 x 25"), "{wanted}");
        assert_eq!(texts.iter().filter(|text| **text == wanted).count(), 1);
    }

    #[test]
    fn a_slider_has_one_stop_for_each_choice() {
        let mut app = app_with_the_page_open(no_folder());
        let mut sliders = app
            .world_mut()
            .query::<(&SettingsSlider, &SliderRange, &SliderStep)>();
        for (_, range, step) in sliders
            .iter(app.world())
            .filter(|(slider, _, _)| slider.0 == SliderKind::ViewDistance)
        {
            assert_eq!(range.start(), 0.0);
            assert_eq!(range.end(), (DISTANCE_CHOICES.len() - 1) as f32);
            assert_eq!(step.0, 1.0, "one stop at a time");
        }
    }

    #[test]
    fn moving_the_view_slider_sets_the_view_distance() {
        let mut app = app_with_the_page_open(no_folder());
        for (stop, chunks) in DISTANCE_CHOICES.into_iter().enumerate() {
            slide(&mut app, SliderKind::ViewDistance, stop as f32);
            assert_eq!(app.world().resource::<Settings>().view_distance, chunks);
        }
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

    #[test]
    fn a_slider_between_two_stops_takes_the_nearer_one() {
        let mut app = app_with_the_page_open(no_folder());
        slide(&mut app, SliderKind::ViewDistance, 2.4);
        assert_eq!(
            app.world().resource::<Settings>().view_distance,
            DISTANCE_CHOICES[2]
        );
        slide(&mut app, SliderKind::ViewDistance, f32::NAN);
        slide(&mut app, SliderKind::ViewDistance, 99.0);
        assert_eq!(
            app.world().resource::<Settings>().view_distance,
            DISTANCE_CHOICES[DISTANCE_LAST_STOP],
            "a value beyond the last stop is the last stop"
        );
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

    /// Where the thumb of `distance` sits, in percent of its travel.
    fn thumb_at(app: &mut App, distance: SliderKind) -> f32 {
        let entity = thumb(app, distance);
        match app.world().get::<Node>(entity).map(|node| node.left) {
            Some(Val::Percent(percent)) => percent,
            other => {
                assert!(other.is_none(), "the thumb is placed in percent: {other:?}");
                f32::NAN
            }
        }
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
    fn a_dragged_thumb_follows_the_pointer_between_the_stops() {
        // The player sees the thumb move at once, before the pointer is
        // near enough to the next stop for the setting to change.
        let mut app = app_with_sliders_at_work();
        let before = app.world().resource::<Settings>().view_distance;
        let rest = thumb_at(&mut app, SliderKind::ViewDistance);
        let dragged = start_drag(&mut app, SliderKind::ViewDistance);
        drag_to(&mut app, dragged, 0.25);
        let moved = thumb_at(&mut app, SliderKind::ViewDistance);
        assert!(moved > rest, "the thumb moved from {rest} to {moved}");
        assert_eq!(
            app.world().resource::<Settings>().view_distance,
            before,
            "a quarter of the way to the next stop is still this stop"
        );
        drag_to(&mut app, dragged, 0.75);
        assert!(
            app.world().resource::<Settings>().view_distance > before,
            "nearer to the next stop, the setting is the next stop"
        );
    }

    #[test]
    fn a_thumb_let_go_between_two_stops_settles_on_the_nearer_one() {
        let mut app = app_with_sliders_at_work();
        let rest = thumb_at(&mut app, SliderKind::ViewDistance);
        let dragged = start_drag(&mut app, SliderKind::ViewDistance);
        drag_to(&mut app, dragged, 0.25);
        end_drag(&mut app, dragged, 0.25);
        app.update();
        assert_eq!(
            thumb_at(&mut app, SliderKind::ViewDistance),
            rest,
            "back on its stop"
        );
        let dragged = start_drag(&mut app, SliderKind::ViewDistance);
        end_drag(&mut app, dragged, 0.75);
        app.update();
        let settled = thumb_at(&mut app, SliderKind::ViewDistance);
        assert_eq!(
            settled,
            thumb_percent(
                SliderKind::ViewDistance,
                distance_stop(Settings::default().view_distance) as f32 + 1.0
            )
        );
    }

    #[test]
    fn the_view_thumb_can_be_dragged_to_the_last_stop() {
        // No other setting holds the view slider back.
        let mut app = app_with_sliders_at_work();
        let dragged = start_drag(&mut app, SliderKind::ViewDistance);
        drag_to(&mut app, dragged, DISTANCE_LAST_STOP as f32);
        end_drag(&mut app, dragged, DISTANCE_LAST_STOP as f32);
        app.update();
        assert_eq!(
            thumb_at(&mut app, SliderKind::ViewDistance),
            thumb_percent(SliderKind::ViewDistance, DISTANCE_LAST_STOP as f32)
        );
        let last = DISTANCE_CHOICES[DISTANCE_LAST_STOP];
        assert_eq!(distances(&app), (last, last));
    }

    #[test]
    fn the_left_and_right_keys_move_the_selected_slider() {
        let mut app = app_with_the_page_open(no_folder());
        open(&mut app, SettingsSection::Graphics);
        select(&mut app, SettingsAction::ViewDistance);
        let before = app.world().resource::<Settings>().view_distance;
        tap(&mut app, KeyCode::ArrowRight);
        let raised = app.world().resource::<Settings>().view_distance;
        assert!(raised > before, "right raises it: {before} to {raised}");
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(app.world().resource::<Settings>().view_distance, before);
        assert_eq!(
            app.world().resource::<SettingsSelection>().0,
            SettingsAction::ViewDistance,
            "the slider stays selected"
        );
    }

    #[test]
    fn the_keys_cannot_move_a_slider_past_its_ends() {
        let mut app = app_with_the_page_open(no_folder());
        open(&mut app, SettingsSection::Graphics);
        select(&mut app, SettingsAction::ViewDistance);
        for _ in 0..2 * DISTANCE_CHOICES.len() {
            tap(&mut app, KeyCode::ArrowRight);
        }
        assert_eq!(
            app.world().resource::<Settings>().view_distance,
            DISTANCE_CHOICES[DISTANCE_CHOICES.len() - 1]
        );
        for _ in 0..2 * DISTANCE_CHOICES.len() {
            tap(&mut app, KeyCode::ArrowLeft);
        }
        assert_eq!(
            app.world().resource::<Settings>().view_distance,
            DISTANCE_CHOICES[0]
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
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
        select(app, SettingsAction::Volume);
    }

    #[test]
    fn the_page_shows_a_volume_slider_at_80_percent_for_a_new_player() {
        // game-mechanics/SOUND.md, Volume setting: the starting value is 80%.
        let mut app = app_with_the_page_open(no_folder());
        let shown = texts(&mut app);
        assert!(shown.iter().any(|text| text == VOLUME_LABEL), "{shown:?}");
        assert!(shown.contains(&"80%".to_string()), "{shown:?}");
        let mut sliders = app.world_mut().query::<&SettingsSlider>();
        assert!(
            sliders
                .iter(app.world())
                .any(|slider| slider.0 == SliderKind::Volume),
            "the page shows the volume slider"
        );
    }

    #[test]
    fn the_volume_slider_has_one_stop_for_each_step_from_0_to_100_percent() {
        // game-mechanics/SOUND.md, Volume setting: 0% to 100% in steps of 5%,
        // which is 21 stops.
        let mut app = app_with_the_page_open(no_folder());
        let mut sliders = app
            .world_mut()
            .query::<(&SettingsSlider, &SliderRange, &SliderStep)>();
        let found = sliders
            .iter(app.world())
            .find(|(slider, _, _)| slider.0 == SliderKind::Volume);
        assert!(found.is_some(), "the page shows the volume slider");
        if let Some((_, range, step)) = found {
            assert_eq!((range.start(), range.end()), (0.0, 20.0));
            assert_eq!(step.0, 1.0, "one stop at a time");
        }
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
            SettingsAction::Volume,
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
    fn the_volume_slider_cannot_go_below_silent_or_above_full() {
        // game-mechanics/SOUND.md, Volume setting: 0% (silent) to 100% (full).
        let mut app = app_with_the_page_open(no_folder());
        select_volume(&mut app);
        for _ in 0..30 {
            tap(&mut app, KeyCode::ArrowRight);
        }
        assert_eq!(volume(&app), 100);
        for _ in 0..30 {
            tap(&mut app, KeyCode::ArrowLeft);
        }
        assert_eq!(volume(&app), 0);
        slide(&mut app, SliderKind::Volume, 99.0);
        assert_eq!(volume(&app), 100, "a value beyond the last stop is full");
        slide(&mut app, SliderKind::Volume, -3.0);
        assert_eq!(volume(&app), 0, "a value below the first stop is silent");
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_changed_volume_is_written_to_the_settings_file_for_the_next_start() {
        use crate::settings::{load_settings, settings_file};
        let root = std::env::temp_dir().join(format!(
            "wanderlands-settings-page-volume-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let mut app = app_with_the_page_open(DataFolder::open_folder(root.clone()));
        select_volume(&mut app);
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(load_settings(&settings_file(&root)).volume, 85);
        slide(&mut app, SliderKind::Volume, 4.0);
        assert_eq!(load_settings(&settings_file(&root)).volume, 20);
        let _ = std::fs::remove_dir_all(root);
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

    #[test]
    fn going_back_returns_to_the_settings_button() {
        let mut app = app_with_the_page_open(no_folder());
        tap(&mut app, BACK_KEY);
        assert_eq!(
            app.world().resource::<MenuSelection>().action,
            MenuAction::Settings
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_change_is_written_to_the_settings_file_for_the_next_start() {
        use crate::settings::{load_settings, settings_file};
        let root =
            std::env::temp_dir().join(format!("wanderlands-settings-page-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut app = app_with_the_page_open(DataFolder::open_folder(root.clone()));
        activate(&mut app, SettingsAction::Vsync);
        let now = vsync(&app);
        assert_eq!(load_settings(&settings_file(&root)).vsync, now);
        let _ = std::fs::remove_dir_all(root);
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
    fn the_page_shows_the_sections_input_sound_and_graphics_in_that_order() {
        // Issue #646: the settings are split into sections by topic, in this
        // order.
        let mut app = app_with_the_page_open(no_folder());
        let mut tabs = app.world_mut().query::<(&SettingsAction, &ChildOf)>();
        let parents: Vec<Entity> = tabs
            .iter(app.world())
            .filter(|(action, _)| matches!(action, SettingsAction::Section(_)))
            .map(|(_, parent)| parent.parent())
            .collect();
        assert_eq!(parents.len(), 3, "one name for each section");
        assert!(
            parents.windows(2).all(|pair| pair[0] == pair[1]),
            "in one row"
        );
        let in_order: Vec<SettingsAction> = app
            .world()
            .get::<Children>(parents[0])
            .map(|children| {
                children
                    .iter()
                    .filter_map(|child| app.world().get::<SettingsAction>(child).copied())
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(
            in_order,
            vec![
                SettingsAction::Section(SettingsSection::Input),
                SettingsAction::Section(SettingsSection::Sound),
                SettingsAction::Section(SettingsSection::Graphics),
            ]
        );
        let shown = texts(&mut app);
        for name in [INPUT_LABEL, SOUND_LABEL, GRAPHICS_LABEL] {
            assert!(shown.iter().any(|text| text == name), "{name} in {shown:?}");
        }
    }

    #[test]
    fn each_section_holds_its_settings() {
        let mut app = app_with_the_page_open(no_folder());
        let mut graphics = vec![
            SettingsAction::Vsync,
            SettingsAction::ViewDistance,
            SettingsAction::AntiAliasing,
        ];
        if shadows_offered() {
            graphics.push(SettingsAction::Shadows);
        }
        graphics.push(SettingsAction::CornerShading);
        let wanted: Vec<(SettingsSection, SettingsAction)> = [
            (SettingsSection::Input, SettingsAction::MouseSensitivity),
            (SettingsSection::Sound, SettingsAction::Volume),
        ]
        .into_iter()
        .chain(
            graphics
                .into_iter()
                .map(|row| (SettingsSection::Graphics, row)),
        )
        .collect();
        assert_eq!(rows_by_section(&mut app), wanted);
    }

    #[test]
    fn the_page_opens_on_the_input_section_and_shows_only_its_settings() {
        let mut app = app_with_the_page_open(no_folder());
        assert_eq!(open_section(&app), SettingsSection::Input);
        assert!(section_shown(&mut app, SettingsSection::Input));
        assert!(!section_shown(&mut app, SettingsSection::Sound));
        assert!(!section_shown(&mut app, SettingsSection::Graphics));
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
        for _ in 0..5 {
            tap(&mut app, KeyCode::ArrowDown);
            visited.push(app.world().resource::<SettingsSelection>().0);
        }
        // The Sound name was activated last, so it is selected; down goes on
        // to Graphics, the open section's only row, Back, and round again.
        assert_eq!(
            visited,
            vec![
                SettingsAction::Section(SettingsSection::Sound),
                SettingsAction::Section(SettingsSection::Graphics),
                SettingsAction::Volume,
                SettingsAction::Back,
                SettingsAction::Section(SettingsSection::Input),
                SettingsAction::Section(SettingsSection::Sound),
            ]
        );
    }

    fn sensitivity(app: &App) -> u32 {
        app.world().resource::<Settings>().mouse_sensitivity
    }

    #[test]
    fn the_input_section_shows_a_mouse_sensitivity_slider_at_its_starting_value() {
        use crate::settings::STARTING_SENSITIVITY;
        let mut app = app_with_the_page_open(no_folder());
        let shown = texts(&mut app);
        assert!(
            shown.iter().any(|text| text == MOUSE_SENSITIVITY_LABEL),
            "{shown:?}"
        );
        assert!(
            shown.contains(&sensitivity_text(STARTING_SENSITIVITY)),
            "{shown:?}"
        );
    }

    #[test]
    fn the_keys_change_the_mouse_sensitivity_one_step_at_a_time_within_its_range() {
        use crate::settings::{MAX_SENSITIVITY, MIN_SENSITIVITY, SENSITIVITY_STEP};
        let mut app = app_with_the_page_open(no_folder());
        select(&mut app, SettingsAction::MouseSensitivity);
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
            SettingsAction::MouseSensitivity,
            "the slider stays selected"
        );
    }

    #[test]
    fn moving_the_mouse_sensitivity_slider_sets_it_and_nothing_else() {
        use crate::settings::{MIN_SENSITIVITY, SENSITIVITY_STEP};
        let mut app = app_with_the_page_open(no_folder());
        slide(&mut app, SliderKind::MouseSensitivity, 3.0);
        assert_eq!(sensitivity(&app), MIN_SENSITIVITY + 3 * SENSITIVITY_STEP);
        assert_eq!(
            Settings {
                mouse_sensitivity: Settings::default().mouse_sensitivity,
                ..*app.world().resource::<Settings>()
            },
            Settings::default(),
            "the other settings are left alone"
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_changed_mouse_sensitivity_is_written_to_the_settings_file_for_the_next_start() {
        use crate::settings::{load_settings, settings_file};
        let root = std::env::temp_dir().join(format!(
            "wanderlands-settings-page-sensitivity-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let mut app = app_with_the_page_open(DataFolder::open_folder(root.clone()));
        slide(&mut app, SliderKind::MouseSensitivity, 0.0);
        let changed = sensitivity(&app);
        assert_ne!(changed, Settings::default().mouse_sensitivity);
        assert_eq!(
            load_settings(&settings_file(&root)).mouse_sensitivity,
            changed
        );
        let _ = std::fs::remove_dir_all(root);
    }

    /// Taps `key` while Shift is held.
    fn tap_with_shift(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ShiftLeft);
        tap(app, key);
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(KeyCode::ShiftLeft);
        keys.clear();
    }

    fn page_selected(app: &App) -> SettingsAction {
        app.world().resource::<SettingsSelection>().0
    }

    // Documented keys of the page (`navigate_with_keys`): Tab and, off a
    // slider or quality row, the right arrow move the selection on;
    // Shift+Tab and the left arrow move it back.
    #[test]
    fn tab_and_the_side_arrows_move_the_selection_between_the_sections() {
        let mut app = app_with_the_page_open(no_folder());
        let [first, second, third] = SettingsSection::ALL.map(SettingsAction::Section);
        assert_eq!(page_selected(&app), first, "the first section is selected");
        tap(&mut app, KeyCode::Tab);
        assert_eq!(page_selected(&app), second, "Tab moves on");
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(page_selected(&app), third, "right moves on");
        tap_with_shift(&mut app, KeyCode::Tab);
        assert_eq!(page_selected(&app), second, "Shift+Tab moves back");
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(page_selected(&app), first, "left moves back");
    }

    // Documented keys of the page: Space and the keypad's Enter press the
    // selected button, here the tab of the second section, which opens it.
    #[test]
    fn space_and_the_keypad_enter_press_the_selected_button() {
        for key in [KeyCode::Space, KeyCode::NumpadEnter] {
            let mut app = app_with_the_page_open(no_folder());
            tap(&mut app, KeyCode::Tab);
            tap(&mut app, key);
            assert_eq!(
                app.world().resource::<OpenSection>().0,
                SettingsSection::ALL[1],
                "{key:?} opened the second section"
            );
        }
    }
}

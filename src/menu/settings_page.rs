//! The settings page (`specification/MENUS.md`, Settings), a submenu that
//! **Settings** opens from the main menu's column and from the in-game
//! menu. It offers vertical sync, on or off (issue #497), two sliders, the
//! view distance and the simulation distance, in chunks, corner shading,
//! on or off (issue #566), and, in the desktop versions only, shadows, on or
//! off (issue #569). The other settings come with issue #33.
//!
//! A change applies at once, without a restart, and is written to the
//! settings file straight away, so the next start reads it again.
//!
//! The layout is the one of `assets-src/ui/interface.figcraft`: a column of
//! rows under the page's name, each row a setting, and **Back** below.

use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui::Pressed,
    ui_widgets::{
        Activate, Button, Slider, SliderDragState, SliderRange, SliderStep, SliderThumb,
        SliderValue, TrackClick, ValueChange,
    },
};

use super::buttons::MenuButton;
use super::main_menu::{MenuScreen, button_colour, menu_button};
use super::pause_menu::PauseScreen;
use super::submenu::{BACK_KEY, BACK_LABEL, submenu_footer, submenu_header, submenu_screen};
use crate::settings::{DISTANCE_CHOICES, Settings, shadows_offered, store_settings};
use crate::storage::DataFolder;
use crate::text::font::interface_text;
use crate::theme::{
    ACCENT_EDGE, BACKGROUND, CONTENT_WIDTH, EDGE, EDGE_WIDTH, ROW_HEIGHT, SPACE_INSIDE, SURFACE,
    TEXT, corners, framed,
};

/// The name of the settings page, and the label of the buttons that open
/// it.
pub const SETTINGS_LABEL: &str = "Settings";
/// The line under the page's name.
pub const SETTINGS_HINT: &str = "Changes apply at once and are saved.";
/// The labels of the two sliders. Both names are recorded in
/// `FEATURE-NAMES.md`.
pub const VIEW_DISTANCE_LABEL: &str = "View distance";
pub const SIMULATION_DISTANCE_LABEL: &str = "Simulation distance";

/// A setting that is on or off, shown as a row with a switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    /// Vertical sync (issue #497).
    Vsync,
    /// Corner shading (issue #566). The name is recorded in
    /// `FEATURE-NAMES.md`.
    CornerShading,
    /// Shadows (issue #569), offered only where [`shadows_offered`] says.
    Shadows,
}

impl Switch {
    /// Whether the setting is on in `settings`.
    pub fn of(self, settings: &Settings) -> bool {
        match self {
            Switch::Vsync => settings.vsync,
            Switch::CornerShading => settings.corner_shading,
            Switch::Shadows => settings.shadows,
        }
    }

    /// Turns the setting over in `settings`.
    fn flip(self, settings: &mut Settings) {
        match self {
            Switch::Vsync => settings.vsync = !settings.vsync,
            Switch::CornerShading => settings.corner_shading = !settings.corner_shading,
            Switch::Shadows => settings.shadows = !settings.shadows,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Switch::Vsync => "Vertical sync",
            Switch::CornerShading => "Corner shading",
            Switch::Shadows => "Shadows",
        }
    }

    fn action(self) -> SettingsAction {
        match self {
            Switch::Vsync => SettingsAction::Vsync,
            Switch::CornerShading => SettingsAction::CornerShading,
            Switch::Shadows => SettingsAction::Shadows,
        }
    }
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

/// One of the two distances of the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Distance {
    View,
    Simulation,
}

impl Distance {
    /// The distance in `settings`, in chunks.
    pub fn of(self, settings: &Settings) -> u32 {
        match self {
            Distance::View => settings.view_distance,
            Distance::Simulation => settings.simulation_distance,
        }
    }

    /// Sets the distance in `settings`. The settings keep the simulation
    /// distance at or below the view distance.
    fn set(self, settings: &mut Settings, chunks: u32) {
        match self {
            Distance::View => settings.set_view_distance(chunks),
            Distance::Simulation => settings.set_simulation_distance(chunks),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Distance::View => VIEW_DISTANCE_LABEL,
            Distance::Simulation => SIMULATION_DISTANCE_LABEL,
        }
    }

    fn action(self) -> SettingsAction {
        match self {
            Distance::View => SettingsAction::ViewDistance,
            Distance::Simulation => SettingsAction::SimulationDistance,
        }
    }
}

/// The stop of a slider that stands for `chunks`: its place in
/// [`DISTANCE_CHOICES`].
fn stop_of(chunks: u32) -> usize {
    DISTANCE_CHOICES
        .iter()
        .position(|choice| *choice == chunks)
        .unwrap_or(0)
}

/// The last stop of a slider.
const LAST_STOP: usize = DISTANCE_CHOICES.len() - 1;

/// The last stop the slider of `distance` can be set to: the simulation
/// distance goes no further than the view distance.
fn limit_stop(distance: Distance, settings: &Settings) -> usize {
    match distance {
        Distance::View => LAST_STOP,
        Distance::Simulation => stop_of(settings.view_distance),
    }
}

/// What a row or a button of the settings page does when the player
/// activates it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    /// Turns vertical sync on or off.
    Vsync,
    /// The row of the view distance slider. The left and right keys move
    /// the slider while it is selected.
    ViewDistance,
    /// The row of the simulation distance slider.
    SimulationDistance,
    /// Turns corner shading on or off.
    CornerShading,
    /// Turns shadows on or off; only where the game offers them.
    Shadows,
    Back,
}

impl SettingsAction {
    /// The distance the row's slider sets, if it is a slider row.
    fn distance(self) -> Option<Distance> {
        match self {
            SettingsAction::ViewDistance => Some(Distance::View),
            SettingsAction::SimulationDistance => Some(Distance::Simulation),
            SettingsAction::Vsync
            | SettingsAction::CornerShading
            | SettingsAction::Shadows
            | SettingsAction::Back => None,
        }
    }

    /// The switch the row turns over, if it is a switch row.
    fn switch(self) -> Option<Switch> {
        match self {
            SettingsAction::Vsync => Some(Switch::Vsync),
            SettingsAction::CornerShading => Some(Switch::CornerShading),
            SettingsAction::Shadows => Some(Switch::Shadows),
            _ => None,
        }
    }
}

/// The rows and buttons, in the order the selection moves through them.
/// The shadows row is left out where the game does not offer shadows.
#[cfg(not(target_arch = "wasm32"))]
const SETTINGS_BUTTONS: [SettingsAction; 6] = [
    SettingsAction::Vsync,
    SettingsAction::ViewDistance,
    SettingsAction::SimulationDistance,
    SettingsAction::CornerShading,
    SettingsAction::Shadows,
    SettingsAction::Back,
];
#[cfg(target_arch = "wasm32")]
const SETTINGS_BUTTONS: [SettingsAction; 5] = [
    SettingsAction::Vsync,
    SettingsAction::ViewDistance,
    SettingsAction::SimulationDistance,
    SettingsAction::CornerShading,
    SettingsAction::Back,
];

/// The selected button of the settings page: the one a confirm key presses.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsSelection(pub SettingsAction);

impl Default for SettingsSelection {
    fn default() -> Self {
        Self(SettingsAction::Vsync)
    }
}

impl SettingsSelection {
    /// The selection moved `step` buttons on, wrapping round.
    fn moved(self, step: isize) -> Self {
        let count = SETTINGS_BUTTONS.len() as isize;
        let here = SETTINGS_BUTTONS
            .iter()
            .position(|action| *action == self.0)
            .unwrap_or(0) as isize;
        let next = (here + step).rem_euclid(count.max(1)) as usize;
        Self(SETTINGS_BUTTONS.get(next).copied().unwrap_or(self.0))
    }
}

/// The root of the settings page.
#[derive(Component)]
pub struct SettingsPage;

/// The text of a switch row, which shows the setting's value.
#[derive(Component)]
struct SwitchLabel(Switch);

/// The switch of a switch row, and its knob.
#[derive(Component)]
struct SwitchTrack(Switch);
#[derive(Component)]
struct SwitchKnob(Switch);

/// The slider of a distance.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct DistanceSlider(pub Distance);

/// The text that shows a distance's value, the filled part of its slider
/// and the slider's thumb.
#[derive(Component)]
struct DistanceValue(Distance);
#[derive(Component)]
struct DistanceFill(Distance);
#[derive(Component)]
struct DistanceThumb(Distance);
/// The part of a slider's track that lies beyond its last stop that can be
/// set: for the simulation distance, the stops above the view distance.
#[derive(Component)]
struct DistanceLimit(Distance);

/// The sizes of the switch and of the slider, in logical pixels.
const SWITCH_WIDTH: f32 = 64.0;
const SWITCH_HEIGHT: f32 = 28.0;
const KNOB_SIZE: f32 = 24.0;
const THUMB_SIZE: f32 = 24.0;
const TRACK_HEIGHT: f32 = 8.0;
/// The height of a slider row: its label, its slider and the space around.
const SLIDER_ROW_HEIGHT: f32 = 104.0;

pub struct SettingsPagePlugin;

impl Plugin for SettingsPagePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Settings>()
            .init_resource::<SettingsSelection>()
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
                    select_hovered,
                    navigate_with_keys,
                    show_button_state,
                    show_switches,
                    show_distances,
                )
                    .chain()
                    .run_if(page_open),
            )
            .add_observer(on_settings_action)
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
) -> impl Fn(Commands, ResMut<SettingsSelection>, Res<Settings>) {
    move |mut commands, mut selection, settings| {
        *selection = SettingsSelection::default();
        let mut page = commands.spawn((
            SettingsPage,
            DespawnOnExit(screen),
            submenu_screen(),
            children![
                submenu_header(SETTINGS_LABEL, SETTINGS_HINT),
                switch_row(Switch::Vsync, &settings),
                slider_row(Distance::View, &settings),
                slider_row(Distance::Simulation, &settings),
                switch_row(Switch::CornerShading, &settings),
            ],
        ));
        // Above the menu it was opened from, which is a submenu too.
        page.insert(GlobalZIndex(20));
        page.with_children(|rows| {
            // The web version offers no shadows, so it shows no row for them.
            if shadows_offered() {
                rows.spawn(switch_row(Switch::Shadows, &settings));
            }
            rows.spawn(submenu_footer(menu_button(
                SettingsAction::Back,
                BACK_LABEL,
            )));
        });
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
            (
                SwitchTrack(switch),
                Node {
                    width: px(SWITCH_WIDTH),
                    height: px(SWITCH_HEIGHT),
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
            ),
        ],
    )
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

/// How far along its travel the thumb of a slider sits whose value is
/// `value`, counted in stops, in percent. Between two stops while the
/// pointer drags the thumb.
fn thumb_percent(value: f32) -> f32 {
    (100.0 * value / LAST_STOP.max(1) as f32).clamp(0.0, 100.0)
}

/// How much of the track lies beyond `limit`, the last stop that can be
/// set, in percent of the thumb's travel.
fn beyond_percent(limit: usize) -> f32 {
    100.0 - thumb_percent(limit as f32)
}

/// A slider row: the distance's name and value, and under them the slider
/// with one stop for each choice.
fn slider_row(distance: Distance, settings: &Settings) -> impl Bundle {
    let chunks = distance.of(settings);
    let stop = stop_of(chunks) as f32;
    let limit = limit_stop(distance, settings);
    (
        row_frame(
            distance.action(),
            Node {
                height: px(SLIDER_ROW_HEIGHT),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                row_gap: px(SPACE_INSIDE),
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
                    (Text::new(distance.label()), interface_text(2.0)),
                    (
                        DistanceValue(distance),
                        Text::new(distance_text(chunks)),
                        interface_text(2.0)
                    ),
                ],
            ),
            (
                DistanceSlider(distance),
                Slider {
                    track_click: TrackClick::Snap,
                    ..default()
                },
                SliderRange::new(0.0, LAST_STOP as f32),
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
                                DistanceLimit(distance),
                                Node {
                                    position_type: PositionType::Absolute,
                                    right: px(-THUMB_SIZE),
                                    width: percent(beyond_percent(limit)),
                                    height: px(TRACK_HEIGHT),
                                    border_radius: corners(),
                                    ..default()
                                },
                                BackgroundColor(EDGE),
                            ),
                            (
                                DistanceFill(distance),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: px(0),
                                    width: percent(thumb_percent(stop)),
                                    height: px(TRACK_HEIGHT),
                                    border_radius: corners(),
                                    ..default()
                                },
                                BackgroundColor(ACCENT_EDGE),
                            ),
                            (
                                DistanceThumb(distance),
                                SliderThumb,
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: percent(thumb_percent(stop)),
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

/// Pointing at a button selects it, so the mouse and the keyboard always
/// agree on the selected button.
fn select_hovered(
    buttons: Query<(&SettingsAction, &Hovered), Changed<Hovered>>,
    mut selection: ResMut<SettingsSelection>,
) {
    for (action, hovered) in &buttons {
        if hovered.get() && selection.0 != *action {
            selection.0 = *action;
        }
    }
}

/// Sets `distance` one stop up or down from where it is, and writes the
/// settings when that changed them.
fn step_distance(
    distance: Distance,
    step: isize,
    settings: &mut Settings,
    data_folder: Option<&DataFolder>,
) {
    let stop = stop_of(distance.of(settings)) as isize + step;
    let stop = stop.clamp(0, LAST_STOP as isize) as usize;
    set_distance(distance, stop, settings, data_folder);
}

/// Sets `distance` to the choice at `stop`, and writes the settings when
/// that changed them.
fn set_distance(
    distance: Distance,
    stop: usize,
    settings: &mut Settings,
    data_folder: Option<&DataFolder>,
) {
    let Some(chunks) = DISTANCE_CHOICES.get(stop.min(LAST_STOP)) else {
        return;
    };
    let mut changed = *settings;
    distance.set(&mut changed, *chunks);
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
    buttons: Query<(Entity, &SettingsAction)>,
    menu_state: Option<Res<State<MenuScreen>>>,
    menu: Option<ResMut<NextState<MenuScreen>>>,
    pause: Option<ResMut<NextState<PauseScreen>>>,
) {
    if keys.just_pressed(BACK_KEY) {
        go_back(menu, pause, opened_from_main_menu(menu_state.as_deref()));
        return;
    }
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let (mut right, mut left) = (
        keys.just_pressed(KeyCode::ArrowRight),
        keys.just_pressed(KeyCode::ArrowLeft),
    );
    if let Some(distance) = selection.0.distance() {
        let step = isize::from(right) - isize::from(left);
        if step != 0 {
            // Only a real change marks the settings as changed.
            let mut changed = *settings;
            step_distance(distance, step, &mut changed, data_folder.as_deref());
            if changed != *settings {
                *settings = changed;
            }
        }
        (right, left) = (false, false);
    }
    if keys.just_pressed(KeyCode::ArrowDown) || right || (keys.just_pressed(KeyCode::Tab) && !shift)
    {
        *selection = selection.moved(1);
    }
    if keys.just_pressed(KeyCode::ArrowUp) || left || (keys.just_pressed(KeyCode::Tab) && shift) {
        *selection = selection.moved(-1);
    }
    if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]) {
        let selected = buttons
            .iter()
            .find(|(_, action)| **action == selection.0)
            .map(|(entity, _)| entity);
        if let Some(entity) = selected {
            commands.trigger(Activate { entity });
        }
    }
}

/// The selected button has the strongest colour; hovering and pressing a
/// button give visible feedback, as on the main menu.
fn show_button_state(
    selection: Res<SettingsSelection>,
    mut buttons: Query<(
        &SettingsAction,
        &Hovered,
        Has<Pressed>,
        &mut BackgroundColor,
    )>,
) {
    for (action, hovered, pressed, mut colour) in &mut buttons {
        // A slider row is not pressed: the press belongs to its slider.
        let pressed = pressed && action.distance().is_none();
        let wanted = button_colour(selection.0 == *action, hovered.get(), pressed);
        colour.set_if_neq(BackgroundColor(wanted));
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

/// The parts of a slider that are sized or placed by its value: the filled
/// part, the thumb and the part beyond its limit.
type SliderPart = (
    Option<&'static DistanceFill>,
    Option<&'static DistanceThumb>,
    Option<&'static DistanceLimit>,
    &'static mut Node,
);

/// Each slider shows its distance: in its value text, in where its thumb
/// sits and in how much of its track is filled. While the pointer drags a
/// thumb, the thumb and the filled part follow the pointer between the
/// stops; otherwise they sit at the stop of the setting.
fn show_distances(
    mut commands: Commands,
    settings: Res<Settings>,
    sliders: Query<(Entity, &DistanceSlider, &SliderValue, &SliderDragState)>,
    mut values: Query<(&DistanceValue, &mut Text)>,
    mut parts: Query<SliderPart>,
) {
    let stop = |distance: Distance| stop_of(distance.of(&settings)) as f32;
    let mut shown = [stop(Distance::View), stop(Distance::Simulation)];
    let place = |distance: Distance| usize::from(distance == Distance::Simulation);
    for (entity, slider, value, drag) in &sliders {
        if drag.dragging {
            shown[place(slider.0)] = value.0;
        } else if value.0 != stop(slider.0) {
            commands.entity(entity).insert(SliderValue(stop(slider.0)));
        }
    }
    for (value, mut text) in &mut values {
        let wanted = distance_text(value.0.of(&settings));
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
    for (fill, thumb, limit, mut node) in &mut parts {
        if let Some(fill) = fill {
            let wanted = percent(thumb_percent(shown[place(fill.0)]));
            if node.width != wanted {
                node.width = wanted;
            }
        }
        if let Some(thumb) = thumb {
            let wanted = percent(thumb_percent(shown[place(thumb.0)]));
            if node.left != wanted {
                node.left = wanted;
            }
        }
        if let Some(limit) = limit {
            let wanted = percent(beyond_percent(limit_stop(limit.0, &settings)));
            if node.width != wanted {
                node.width = wanted;
            }
        }
    }
}

/// A slider that the pointer moved sets its distance to the nearest stop:
/// a click on the track, and every movement of a drag, so the setting and
/// its text change while the thumb is dragged. The thumb itself is put
/// where the pointer is, between the stops, but no further than the last
/// stop that can be set; it settles on the stop when the drag ends.
fn on_slider_change(
    change: On<ValueChange<f32>>,
    mut commands: Commands,
    sliders: Query<&DistanceSlider>,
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
    let limit = limit_stop(slider.0, &settings) as f32;
    let value = change.value.clamp(0.0, limit);
    commands.entity(change.source).insert(SliderValue(value));
    let stop = value.round() as usize;
    // Only a real change marks the settings as changed.
    let mut changed = *settings;
    set_distance(slider.0, stop, &mut changed, data_folder.as_deref());
    if changed != *settings {
        *settings = changed;
    }
}

#[allow(clippy::too_many_arguments)]
fn on_settings_action(
    activate: On<Activate>,
    actions: Query<&SettingsAction>,
    mut selection: ResMut<SettingsSelection>,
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
    if let Some(switch) = action.switch()
        && (switch != Switch::Shadows || shadows_offered())
    {
        switch.flip(&mut settings);
        store_settings(data_folder.as_deref(), &settings);
        return;
    }
    match action {
        SettingsAction::Vsync | SettingsAction::CornerShading | SettingsAction::Shadows => {}
        // A slider row only takes the selection; its slider and the left
        // and right keys set the distance.
        SettingsAction::ViewDistance | SettingsAction::SimulationDistance => {}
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

    fn shadows(app: &App) -> bool {
        app.world().resource::<Settings>().shadows
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_desktop_page_shows_shadows_off_for_a_new_player() {
        // Issue #569: shadows are a desktop setting, off at the start.
        let mut app = app_with_the_page_open(no_folder());
        assert!(texts(&mut app).contains(&switch_label(Switch::Shadows, false)));
    }

    #[cfg(target_arch = "wasm32")]
    #[test]
    fn the_web_page_does_not_offer_shadows() {
        let mut app = app_with_the_page_open(no_folder());
        for on in [false, true] {
            assert!(!texts(&mut app).contains(&switch_label(Switch::Shadows, on)));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_shadows_button_turns_them_on_and_off_and_shows_it() {
        let mut app = app_with_the_page_open(no_folder());
        activate(&mut app, SettingsAction::Shadows);
        assert!(shadows(&app));
        assert!(texts(&mut app).contains(&switch_label(Switch::Shadows, true)));
        assert!(corner_shading(&app), "corner shading is left alone");
        activate(&mut app, SettingsAction::Shadows);
        assert!(!shadows(&app));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn shadows_are_written_to_the_settings_file_for_the_next_start() {
        use crate::settings::{load_settings, settings_file};
        let root = std::env::temp_dir().join(format!(
            "wanderlands-settings-page-shadows-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let mut app = app_with_the_page_open(DataFolder::open_folder(root.clone()));
        activate(&mut app, SettingsAction::Shadows);
        assert!(load_settings(&settings_file(&root)).shadows);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_on_and_off_labels_differ() {
        assert_ne!(vsync_label(true), vsync_label(false));
    }

    #[test]
    fn enter_on_the_opened_page_turns_vsync_over() {
        // The vertical sync button is selected when the page opens.
        let mut app = app_with_the_page_open(no_folder());
        let before = vsync(&app);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(vsync(&app), !before);
    }

    #[test]
    fn the_keyboard_alone_can_go_back() {
        // Back is the last of the page's rows and buttons: down from the
        // first row, past the two sliders.
        let mut app = app_with_the_page_open(no_folder());
        for _ in 1..SETTINGS_BUTTONS.len() {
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
        (settings.view_distance, settings.simulation_distance)
    }

    /// Moves the slider of `distance` to `stop`, as the pointer does.
    fn slide(app: &mut App, distance: Distance, stop: f32) {
        let mut sliders = app.world_mut().query::<(Entity, &DistanceSlider)>();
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
    fn the_page_shows_a_slider_for_each_distance_with_its_value_in_chunks() {
        let mut app = app_with_the_page_open(no_folder());
        let mut sliders = app.world_mut().query::<&DistanceSlider>();
        let mut shown: Vec<Distance> = sliders.iter(app.world()).map(|s| s.0).collect();
        shown.sort_by_key(|distance| *distance == Distance::Simulation);
        assert_eq!(shown, vec![Distance::View, Distance::Simulation]);
        let texts = texts(&mut app);
        for wanted in [VIEW_DISTANCE_LABEL, SIMULATION_DISTANCE_LABEL] {
            assert!(
                texts.iter().any(|text| text == wanted),
                "{wanted}: {texts:?}"
            );
        }
        let (view, simulation) = distances(&app);
        for chunks in [view, simulation] {
            assert!(
                texts
                    .iter()
                    .any(|text| text.contains(&format!("{chunks} chunks"))),
                "{chunks} chunks: {texts:?}"
            );
        }
    }

    #[test]
    fn the_distance_text_names_the_chunks() {
        for chunks in DISTANCE_CHOICES {
            let text = distance_text(chunks);
            assert!(text.starts_with(&format!("{chunks} chunks")), "{text}");
        }
    }

    #[test]
    fn the_last_stop_of_a_slider_is_25_by_25_chunks() {
        // game-mechanics/WORLD.md, Simulation distance: the largest choice
        // is the square of 25 by 25 chunks.
        let mut app = app_with_the_page_open(no_folder());
        slide(&mut app, Distance::View, LAST_STOP as f32);
        slide(&mut app, Distance::Simulation, LAST_STOP as f32);
        assert_eq!(distances(&app), (625, 625));
        app.update();
        let texts = texts(&mut app);
        let wanted = distance_text(625);
        assert!(wanted.contains("25 x 25"), "{wanted}");
        assert_eq!(texts.iter().filter(|text| **text == wanted).count(), 2);
    }

    #[test]
    fn a_slider_has_one_stop_for_each_choice() {
        let mut app = app_with_the_page_open(no_folder());
        let mut sliders = app
            .world_mut()
            .query_filtered::<(&SliderRange, &SliderStep), With<DistanceSlider>>();
        for (range, step) in sliders.iter(app.world()) {
            assert_eq!(range.start(), 0.0);
            assert_eq!(range.end(), (DISTANCE_CHOICES.len() - 1) as f32);
            assert_eq!(step.0, 1.0, "one stop at a time");
        }
    }

    #[test]
    fn moving_the_view_slider_sets_the_view_distance() {
        let mut app = app_with_the_page_open(no_folder());
        for (stop, chunks) in DISTANCE_CHOICES.into_iter().enumerate() {
            slide(&mut app, Distance::View, stop as f32);
            assert_eq!(app.world().resource::<Settings>().view_distance, chunks);
        }
    }

    #[test]
    fn moving_the_simulation_slider_sets_the_simulation_distance() {
        let mut app = app_with_the_page_open(no_folder());
        slide(&mut app, Distance::View, LAST_STOP as f32);
        for (stop, chunks) in DISTANCE_CHOICES.into_iter().enumerate() {
            slide(&mut app, Distance::Simulation, stop as f32);
            assert_eq!(
                app.world().resource::<Settings>().simulation_distance,
                chunks
            );
        }
    }

    #[test]
    fn the_simulation_slider_stops_at_the_view_distance() {
        let mut app = app_with_the_page_open(no_folder());
        slide(&mut app, Distance::View, 1.0);
        slide(&mut app, Distance::Simulation, 3.0);
        let (view, simulation) = distances(&app);
        assert_eq!(simulation, view, "no further than the view distance");
    }

    #[test]
    fn lowering_the_view_slider_takes_the_simulation_slider_down_with_it() {
        let mut app = app_with_the_page_open(no_folder());
        slide(&mut app, Distance::View, 3.0);
        slide(&mut app, Distance::Simulation, 3.0);
        slide(&mut app, Distance::View, 0.0);
        assert_eq!(distances(&app), (DISTANCE_CHOICES[0], DISTANCE_CHOICES[0]));
        // Both sliders and both texts show it.
        app.update();
        let mut sliders = app.world_mut().query::<(&DistanceSlider, &SliderValue)>();
        for (slider, value) in sliders.iter(app.world()) {
            assert_eq!(value.0, 0.0, "{:?} shows the lowest stop", slider.0);
        }
        let texts = texts(&mut app);
        let wanted = distance_text(DISTANCE_CHOICES[0]);
        assert_eq!(texts.iter().filter(|text| **text == wanted).count(), 2);
    }

    #[test]
    fn a_slider_between_two_stops_takes_the_nearer_one() {
        let mut app = app_with_the_page_open(no_folder());
        slide(&mut app, Distance::View, 2.4);
        assert_eq!(
            app.world().resource::<Settings>().view_distance,
            DISTANCE_CHOICES[2]
        );
        slide(&mut app, Distance::View, f32::NAN);
        slide(&mut app, Distance::View, 99.0);
        assert_eq!(
            app.world().resource::<Settings>().view_distance,
            DISTANCE_CHOICES[LAST_STOP],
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
    const STOP: f32 = 1.0 / LAST_STOP as f32;

    fn thumb(app: &mut App, distance: Distance) -> Entity {
        let mut thumbs = app.world_mut().query::<(Entity, &DistanceThumb)>();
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
    fn start_drag(app: &mut App, distance: Distance) -> Entity {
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
    fn thumb_at(app: &mut App, distance: Distance) -> f32 {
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
        let dragged = start_drag(&mut app, Distance::View);
        drag_to(&mut app, dragged, 1.0);
        let during = app.world().resource::<Settings>().view_distance;
        assert!(
            during > before,
            "it changes while dragged: {before} to {during}"
        );
        end_drag(&mut app, dragged, 2.0);
        assert_eq!(
            app.world().resource::<Settings>().view_distance,
            DISTANCE_CHOICES[stop_of(before) + 2]
        );
        let texts = texts(&mut app);
        let wanted = distance_text(DISTANCE_CHOICES[stop_of(before) + 2]);
        assert!(texts.contains(&wanted), "the page shows it: {texts:?}");
    }

    #[test]
    fn dragging_the_simulation_thumb_with_the_pointer_changes_the_simulation_distance() {
        // A new player's simulation distance is at the view distance, so
        // the pointer can only drag it down.
        let mut app = app_with_sliders_at_work();
        let before = app.world().resource::<Settings>().simulation_distance;
        let dragged = start_drag(&mut app, Distance::Simulation);
        drag_to(&mut app, dragged, -1.0);
        end_drag(&mut app, dragged, -1.0);
        let after = app.world().resource::<Settings>().simulation_distance;
        assert_eq!(after, DISTANCE_CHOICES[stop_of(before) - 1]);
        assert_eq!(
            app.world().resource::<Settings>().view_distance,
            Settings::default().view_distance,
            "the view distance stays"
        );
    }

    #[test]
    fn a_dragged_thumb_follows_the_pointer_between_the_stops() {
        // The player sees the thumb move at once, before the pointer is
        // near enough to the next stop for the setting to change.
        let mut app = app_with_sliders_at_work();
        let before = app.world().resource::<Settings>().view_distance;
        let rest = thumb_at(&mut app, Distance::View);
        let dragged = start_drag(&mut app, Distance::View);
        drag_to(&mut app, dragged, 0.25);
        let moved = thumb_at(&mut app, Distance::View);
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
        let rest = thumb_at(&mut app, Distance::View);
        let dragged = start_drag(&mut app, Distance::View);
        drag_to(&mut app, dragged, 0.25);
        end_drag(&mut app, dragged, 0.25);
        app.update();
        assert_eq!(thumb_at(&mut app, Distance::View), rest, "back on its stop");
        let dragged = start_drag(&mut app, Distance::View);
        end_drag(&mut app, dragged, 0.75);
        app.update();
        let settled = thumb_at(&mut app, Distance::View);
        assert_eq!(
            settled,
            thumb_percent(stop_of(Settings::default().view_distance) as f32 + 1.0)
        );
    }

    #[test]
    fn the_simulation_thumb_cannot_be_dragged_past_the_view_distance() {
        let mut app = app_with_sliders_at_work();
        let (view, _) = distances(&app);
        let dragged = start_drag(&mut app, Distance::Simulation);
        drag_to(&mut app, dragged, 1.5);
        assert_eq!(
            thumb_at(&mut app, Distance::Simulation),
            thumb_percent(stop_of(view) as f32),
            "the thumb stops where the view distance is"
        );
        end_drag(&mut app, dragged, 1.5);
        assert_eq!(distances(&app), (view, view));
    }

    #[test]
    fn the_track_beyond_the_view_distance_is_marked_on_the_simulation_slider() {
        // The player sees why the simulation slider goes no further.
        let mut app = app_with_the_page_open(no_folder());
        let beyond = |app: &mut App, distance: Distance| {
            let mut limits = app.world_mut().query::<(&DistanceLimit, &Node)>();
            limits
                .iter(app.world())
                .find(|(limit, _)| limit.0 == distance)
                .map(|(_, node)| node.width)
        };
        assert_eq!(beyond(&mut app, Distance::View), Some(percent(0)));
        let marked = beyond(&mut app, Distance::Simulation);
        assert!(
            matches!(marked, Some(Val::Percent(share)) if share > 0.0),
            "at the default view distance part of the track is beyond it: {marked:?}"
        );
        slide(&mut app, Distance::View, LAST_STOP as f32);
        app.update();
        assert_eq!(beyond(&mut app, Distance::Simulation), Some(percent(0)));
    }

    #[test]
    fn the_left_and_right_keys_move_the_selected_slider() {
        let mut app = app_with_the_page_open(no_folder());
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(
            app.world().resource::<SettingsSelection>().0,
            SettingsAction::ViewDistance
        );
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
        tap(&mut app, KeyCode::ArrowDown);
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
        slide(&mut app, Distance::View, 3.0);
        slide(&mut app, Distance::Simulation, 2.0);
        let read = load_settings(&settings_file(&root));
        assert_eq!(
            (read.view_distance, read.simulation_distance),
            (DISTANCE_CHOICES[3], DISTANCE_CHOICES[2])
        );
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
}

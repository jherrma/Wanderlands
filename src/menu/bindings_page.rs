//! The screen where the player changes the keys, mouse buttons and controller
//! buttons (`specification/CONTROLS.md`, Changing the keys;
//! `specification/INTERFACE.md`, Keys and buttons), which **Change** in the
//! Input section of the settings opens.
//!
//! One row is one action, with what triggers it on the keyboard and mouse and on
//! a controller. What can be changed is a button. Pressing it makes the binding
//! wait for a new key or button; Escape, five seconds without one, or a press on
//! the other device leaves it as it was. A change applies at once and is written
//! to the bindings file straight away.

use std::collections::HashMap;
use std::time::Duration;

use bevy::{
    image::ImageSampler,
    input::{keyboard::KeyboardInput, mouse::MouseWheel},
    picking::hover::Hovered,
    prelude::*,
    ui_widgets::{Activate, Button},
};

use super::buttons::{
    ButtonKind, ButtonLabel, ControlState, dialog_button, foot_button, primary_foot_button,
};
use super::fit::{fit_window, full_size};
use super::main_menu::MenuScreen;
use super::navigation::{
    MenuSelection, pointer_moved, press_selected_on_confirm, select_hovered, selection_step,
    show_button_state, side_step,
};
use super::pause_menu::PauseScreen;
use super::scrollbar::{SCROLLBAR_ROOM, rows_offset, scrollbar};
use super::settings_page::{HAIRLINE, KEYS_LABEL, PAGE_NEEDS, PANEL_SIZE, ReturnsFromBindings};
use super::submenu::{BACK_LABEL, panel_foot, panel_head, sized_panel, submenu_screen};
use super::world_list::dialog;
use crate::assets::lookup::AssetLookup;
use crate::controls::bindings::{Bindings, Trigger};
use crate::controls::names::{
    KEY_PICTURE, LEFT_MOUSE_NAME, LEFT_MOUSE_PICTURE, LOCK_PICTURE, MOUSE_PICTURE,
    RIGHT_MOUSE_NAME, RIGHT_MOUSE_PICTURE, STICK_PICTURE, button_name, printed_on, trigger_name,
};
use crate::controls::{Action, Controls, wheel_turn};
use crate::glass::GLASS_EDGE;
use crate::settings::bindings::store_bindings;
use crate::storage::DataFolder;
use crate::text::font::{interface_text, painted_text};
use crate::theme::{
    BUTTON_CORNER, CONTENT_WIDTH, Edge, Fill, Paint, SPACE_BUTTONS, SPACE_TINY, TextStyle, Tint,
    focus_ring,
};

// The words of the screen are recorded in `FEATURE-NAMES.md`.
const RESET_LABEL: &str = "Reset to defaults";
const RESET_QUESTION: &str = "Reset keys and buttons?";
const RESET_WARNING: &str =
    "Every key, mouse button and controller button goes back to the one it started with.";
const KEEP_LABEL: &str = "Keep mine";
const CONFIRM_RESET_LABEL: &str = "Reset";
const PRESS_KEY: &str = "Press a key";
const PRESS_BUTTON: &str = "Press a button";

/// How long a binding waits for a new key or button (`specification/CONTROLS.md`,
/// Changing the keys).
const WAIT: Duration = Duration::from_secs(5);

/// The sizes of the list (`game-mechanics/INTERFACE.md`, Interface: screens).
const LIST_HEIGHT: f32 = 428.0;
const GROUP_HEIGHT: f32 = 40.0;
const ROW_HEIGHT: f32 = 52.0;
const BINDING: Vec2 = Vec2::new(190.0, 36.0);
const PICTURE: f32 = 18.0;
// The game spec gives no more sizes of this screen; the others are as the
// approved mockups draw them.
/// The line with the names of the columns.
const HEAD_HEIGHT: f32 = 24.0;
/// How much lower than the middle of its line the name of a group stands, twice.
const ABOVE_GROUP: f32 = 6.0;
/// The width of a row, which leaves the scrollbar its room at the right.
const ROW_WIDTH: f32 = CONTENT_WIDTH - SCROLLBAR_ROOM;
/// Right of the last column, so that the focus ring is not cut off there.
const BESIDE_COLUMNS: f32 = 4.0;
/// Inside a binding: before its picture, between that and the name, and before
/// the words of a waiting one.
const BEFORE_PICTURE: f32 = 12.0;
const BESIDE_PICTURE: f32 = 10.0;
const BEFORE_WORDS: f32 = 14.0;
/// The lock of a fixed binding, and the space right of it.
const LOCK: f32 = 12.0;
const BESIDE_LOCK: f32 = 8.0;
/// The mark of an action without a binding.
const DASH: Vec2 = Vec2::new(10.0, 2.0);
/// The line that runs down while a binding waits, and the space under it.
const TIME_LINE: f32 = 2.0;
const UNDER_TIME_LINE: f32 = 5.0;
const DIALOG_SIZE: Vec2 = Vec2::new(420.0, 196.0);

/// A column of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    KeyboardAndMouse,
    Controller,
}

/// What a row shows in one of its columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cell {
    /// What triggers the action, which the player can change.
    Own(Action),
    /// The same pressed twice, which follows the action.
    Twice(Action),
    /// Control together with the key that drops.
    WithControl(Action),
    /// Something fixed: its name and its picture.
    Fixed(&'static str, &'static str),
    Nothing,
}

/// An action's row: its name and its two columns.
type Row = (&'static str, Cell, Cell);

const LEFT_STICK: Cell = Cell::Fixed("Left stick", STICK_PICTURE);
const ENTER: Cell = Cell::Fixed("Enter", KEY_PICTURE);
const ESCAPE: Cell = Cell::Fixed("Escape", KEY_PICTURE);

const fn slot_row(name: &'static str, slot: u8) -> Row {
    (name, Cell::Own(Action::Slot(slot)), Cell::Nothing)
}

const fn own(name: &'static str, action: Action) -> Row {
    (name, Cell::Own(action), Cell::Own(action))
}

/// The groups of the list and their rows.
const GROUPS: [(&str, &[Row]); 6] = [
    (
        "Moving",
        &[
            ("Move forwards", Cell::Own(Action::Forward), LEFT_STICK),
            ("Move left", Cell::Own(Action::Left), LEFT_STICK),
            ("Move backwards", Cell::Own(Action::Back), LEFT_STICK),
            ("Move right", Cell::Own(Action::Right), LEFT_STICK),
            (
                "Look around",
                Cell::Fixed("Mouse", MOUSE_PICTURE),
                Cell::Fixed("Right stick", STICK_PICTURE),
            ),
            own("Jump; while flying, rise", Action::Jump),
            own("Duck; while flying, sink", Action::Duck),
            ("Run", Cell::Twice(Action::Forward), Cell::Own(Action::Run)),
            own("Keep from walking off an edge", Action::KeepFooting),
            (
                "Start or stop flying",
                Cell::Twice(Action::Jump),
                Cell::Twice(Action::Jump),
            ),
        ],
    ),
    (
        "Blocks and items",
        &[
            own("Break a block; hit a creature", Action::Break),
            own("Place a block; use", Action::Use),
            own("Drop one item", Action::Drop),
            (
                "Drop the whole stack",
                Cell::WithControl(Action::Drop),
                Cell::Nothing,
            ),
        ],
    ),
    (
        "Hotbar",
        &[
            own("Previous slot", Action::PreviousSlot),
            own("Next slot", Action::NextSlot),
            slot_row("Slot 1", 0),
            slot_row("Slot 2", 1),
            slot_row("Slot 3", 2),
            slot_row("Slot 4", 3),
            slot_row("Slot 5", 4),
            slot_row("Slot 6", 5),
            slot_row("Slot 7", 6),
            slot_row("Slot 8", 7),
            slot_row("Slot 9", 8),
        ],
    ),
    (
        "Screens",
        &[
            own("Open or close the inventory", Action::Inventory),
            ("Open the pause menu", ESCAPE, Cell::Own(Action::PauseMenu)),
            own("Open the message area", Action::OpenMessages),
            (
                "Show or hide the debug overlay",
                Cell::Own(Action::DebugOverlay),
                Cell::Nothing,
            ),
            (
                "Switch between window and full screen",
                Cell::Own(Action::FullScreen),
                Cell::Nothing,
            ),
        ],
    ),
    (
        "In menus",
        &[
            ("Confirm", ENTER, Cell::Own(Action::Confirm)),
            ("Go back", ESCAPE, Cell::Own(Action::Cancel)),
            (
                "Show or hide the on-screen keyboard",
                Cell::Nothing,
                Cell::Own(Action::ToggleKeyboard),
            ),
        ],
    ),
    (
        "On screens with slots",
        &[
            (
                "Take or put a stack",
                Cell::Fixed(LEFT_MOUSE_NAME, LEFT_MOUSE_PICTURE),
                Cell::Own(Action::TakeStack),
            ),
            (
                "Take half a stack or put one item",
                Cell::Fixed(RIGHT_MOUSE_NAME, RIGHT_MOUSE_PICTURE),
                Cell::Own(Action::TakeHalf),
            ),
            (
                "Take or craft as many as possible",
                Cell::Fixed("Shift and click", KEY_PICTURE),
                Cell::Own(Action::TakeMost),
            ),
            (
                "Move between backpack and hotbar",
                Cell::Nothing,
                Cell::Own(Action::MoveStack),
            ),
            (
                "Drop the taken stack",
                Cell::Fixed("Click outside", RIGHT_MOUSE_PICTURE),
                Cell::Own(Action::DropTaken),
            ),
        ],
    ),
];

/// What a button of the screen does.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindingsAction {
    /// Wait for a new key or button for the action.
    Change(Action, Device),
    Back,
    /// Ask before everything goes back to the defaults.
    Reset,
    /// The two buttons of the dialog that asks.
    KeepMine,
    ConfirmReset,
}

/// The buttons the selection moves through, line by line, the columns side by
/// side; a line without a button is left out.
fn lines() -> Vec<[Option<BindingsAction>; 2]> {
    let change = |cell, device| match cell {
        Cell::Own(action) => Some(BindingsAction::Change(action, device)),
        _ => None,
    };
    (GROUPS.iter().flat_map(|(_, rows)| *rows))
        .map(|(_, keys, pad)| {
            [
                change(*keys, Device::KeyboardAndMouse),
                change(*pad, Device::Controller),
            ]
        })
        .filter(|line| line.iter().any(Option::is_some))
        .chain([[Some(BindingsAction::Back), Some(BindingsAction::Reset)]])
        .collect()
}

const IN_DIALOG: [BindingsAction; 2] = [BindingsAction::KeepMine, BindingsAction::ConfirmReset];

/// The selected button of the screen.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct BindingsSelection {
    pub selected: BindingsAction,
    /// The column the selection goes on in after a row that has none there.
    column: usize,
    /// Whether the dialog that asks before resetting is open.
    asks: bool,
    /// The selection was moved with the keys: the list scrolls to it.
    reveal: bool,
}

impl Default for BindingsSelection {
    fn default() -> Self {
        Self {
            selected: BindingsAction::Change(Action::Forward, Device::KeyboardAndMouse),
            column: 0,
            asks: false,
            reveal: false,
        }
    }
}

impl BindingsSelection {
    /// Moves the selection `down` lines and `along` columns.
    fn step(&mut self, down: isize, along: isize) {
        if self.asks {
            self.select_other_in_dialog();
            return;
        }
        let lines = lines();
        let here = (lines.iter())
            .position(|line| line.contains(&Some(self.selected)))
            .unwrap_or(0) as isize;
        let line = (here + down).rem_euclid(lines.len() as isize) as usize;
        let column = (self.column as isize + along).clamp(0, 1) as usize;
        let Some(line) = lines.get(line) else {
            return;
        };
        match line.get(column).copied().flatten() {
            Some(action) => {
                self.selected = action;
                self.column = column;
            }
            // To the side there is nothing: it stays. Down, the other column has
            // the row's only button.
            None if along != 0 => {}
            None => {
                self.selected = line
                    .iter()
                    .flatten()
                    .next()
                    .copied()
                    .unwrap_or(self.selected)
            }
        }
        self.reveal = true;
    }

    /// Moves the selection to the next button in reading order, or the one
    /// before.
    fn step_through(&mut self, step: isize) {
        if self.asks {
            self.select_other_in_dialog();
            return;
        }
        let all: Vec<BindingsAction> = lines().into_iter().flatten().flatten().collect();
        self.select(super::navigation::stepped(&all, self.selected, step));
        self.reveal = true;
    }

    fn select_other_in_dialog(&mut self) {
        self.selected = super::navigation::stepped(&IN_DIALOG, self.selected, 1);
    }
}

impl MenuSelection for BindingsSelection {
    type Action = BindingsAction;

    fn selected(&self) -> BindingsAction {
        self.selected
    }

    fn select(&mut self, action: BindingsAction) {
        self.selected = action;
        if let Some(column) =
            (lines().iter()).find_map(|line| line.iter().position(|own| *own == Some(action)))
        {
            self.column = column;
        }
    }

    fn is_open(&self, action: &BindingsAction) -> bool {
        IN_DIALOG.contains(action) == self.asks
    }
}

/// The binding that waits for a new key or button.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Waiting {
    action: Action,
    device: Device,
    left: Duration,
    /// Steps of the wheel turned meanwhile, up.
    wheel: f32,
    /// It began in this frame: a click in it was the one that began it.
    fresh: bool,
}

/// What the screen does with what the player presses.
#[derive(Resource, Debug, Default)]
pub(crate) struct Presses {
    waiting: Option<Waiting>,
    /// The press of this frame ended the waiting, so it does nothing else.
    taken: bool,
    /// The same of a mouse button until it is let go, which would click.
    click_taken: bool,
}

/// Whether what the player presses in this frame only becomes, or cancels, a
/// binding.
pub(crate) fn waits_for_press(presses: Option<&Presses>) -> bool {
    presses.is_some_and(|presses| presses.waiting.is_some() || presses.taken)
}

/// The dialog that asks before resetting.
#[derive(Component)]
struct ResetDialog;

/// The part of the panel that shows the list and scrolls it.
#[derive(Component)]
struct ListArea;

/// The picture and the name of a binding.
#[derive(Component)]
struct CellPicture(Cell, Device);
#[derive(Component)]
struct CellName(Cell, Device);

/// The parts of a binding that show while it waits: the seconds left, the line
/// that runs down and its track.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum TimeLeft {
    Seconds,
    Line,
    Track,
}

pub(super) struct BindingsPagePlugin;

impl Plugin for BindingsPagePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bindings>()
            .init_resource::<BindingsSelection>()
            .init_resource::<Presses>()
            .add_message::<MouseWheel>()
            .add_message::<KeyboardInput>()
            .add_systems(
                OnEnter(MenuScreen::KeysAndButtons),
                spawn_page(MenuScreen::KeysAndButtons),
            )
            .add_systems(
                OnEnter(PauseScreen::KeysAndButtons),
                spawn_page(PauseScreen::KeysAndButtons),
            )
            .add_systems(OnExit(MenuScreen::KeysAndButtons), full_size)
            .add_systems(OnExit(PauseScreen::KeysAndButtons), full_size)
            .add_systems(
                Update,
                (
                    fit_window(PAGE_NEEDS),
                    select_hovered::<BindingsSelection>
                        .run_if(pointer_moved)
                        .run_if(|presses: Res<Presses>| presses.waiting.is_none()),
                    wait_for_press,
                    navigate,
                    show_button_state::<BindingsSelection>,
                    show_bindings,
                    show_time_left,
                    scroll_list,
                )
                    .chain()
                    .run_if(
                        in_state(MenuScreen::KeysAndButtons)
                            .or_else(in_state(PauseScreen::KeysAndButtons)),
                    ),
            )
            .add_observer(on_bindings_action);
    }
}

/// Spawns the screen, removed again when `screen` is left.
fn spawn_page<S: States + Copy>(
    screen: S,
) -> impl Fn(Commands, ResMut<BindingsSelection>, ResMut<Presses>) {
    move |mut commands, mut selection, mut presses| {
        *selection = BindingsSelection::default();
        *presses = Presses::default();
        // Above the menu it was opened from, as the settings are.
        commands
            .spawn((BindingsPage, DespawnOnExit(screen), submenu_screen()))
            .insert(GlobalZIndex(20))
            .with_children(|page| {
                page.spawn(sized_panel(PANEL_SIZE)).with_children(|panel| {
                    panel.spawn(panel_head(KEYS_LABEL, Node::default()));
                    panel.spawn(column_names());
                    spawn_list(panel);
                    panel.spawn(panel_foot(
                        foot_button(BindingsAction::Back, BACK_LABEL),
                        primary_foot_button(BindingsAction::Reset, RESET_LABEL),
                    ));
                });
            });
    }
}

/// The root of the screen.
#[derive(Component)]
struct BindingsPage;

/// The line above the list with the names of its two columns.
fn column_names() -> impl Bundle {
    let name = |text: &str| {
        (
            Node {
                width: px(BINDING.x),
                ..default()
            },
            children![(
                Text::new(text),
                painted_text(TextStyle::Label, Paint::SecondaryText),
            )],
        )
    };
    (
        Node {
            width: px(ROW_WIDTH),
            height: px(HEAD_HEIGHT),
            flex_shrink: 0.0,
            justify_content: JustifyContent::FlexEnd,
            column_gap: px(SPACE_BUTTONS),
            padding: UiRect::right(px(BESIDE_COLUMNS)),
            border: UiRect::bottom(px(HAIRLINE)),
            ..default()
        },
        Edge(Paint::SlotEdge),
        children![name("Keyboard and mouse"), name("Controller")],
    )
}

/// The list in the area that scrolls, with its scrollbar.
fn spawn_list(panel: &mut ChildSpawnerCommands) {
    panel
        .spawn(Node {
            height: px(LIST_HEIGHT),
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|place| {
            let area = place
                .spawn((
                    ListArea,
                    ScrollPosition::default(),
                    Node {
                        width: percent(100),
                        flex_direction: FlexDirection::Column,
                        overflow: Overflow::scroll_y(),
                        ..default()
                    },
                ))
                .with_children(|area| {
                    for (name, rows) in GROUPS {
                        area.spawn((
                            line(GROUP_HEIGHT),
                            children![(
                                Text::new(name),
                                painted_text(TextStyle::Switch, Paint::Focus),
                                Node {
                                    margin: UiRect::top(px(ABOVE_GROUP)),
                                    ..default()
                                },
                            )],
                        ));
                        for row in rows {
                            spawn_row(area, *row);
                        }
                    }
                })
                .id();
            place.spawn(scrollbar(area, 0.0, 0.0));
        });
}

/// A line of the list, `height` high, with a hairline under it.
fn line(height: f32) -> impl Bundle {
    (
        Node {
            width: px(ROW_WIDTH),
            height: px(height),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            column_gap: px(SPACE_BUTTONS),
            padding: UiRect::right(px(BESIDE_COLUMNS)),
            border: UiRect::bottom(px(HAIRLINE)),
            ..default()
        },
        Edge(Paint::SlotEdge),
    )
}

fn spawn_row(area: &mut ChildSpawnerCommands, (name, keys, pad): Row) {
    area.spawn(line(ROW_HEIGHT)).with_children(|row| {
        row.spawn((
            Text::new(name),
            interface_text(TextStyle::Setting),
            Node {
                flex_grow: 1.0,
                ..default()
            },
        ));
        for (cell, device) in [(keys, Device::KeyboardAndMouse), (pad, Device::Controller)] {
            match cell {
                Cell::Own(action) => row.spawn(own_binding(cell, action, device)),
                Cell::Nothing => row.spawn(no_binding()),
                _ => row.spawn(fixed_binding(cell, device)),
            };
        }
    });
}

/// How a binding lays out its picture and its name.
fn binding_node(edge: f32) -> Node {
    Node {
        width: px(BINDING.x),
        height: px(BINDING.y),
        flex_shrink: 0.0,
        align_items: AlignItems::Center,
        border: UiRect::all(px(edge)),
        border_radius: BorderRadius::all(px(BUTTON_CORNER)),
        padding: UiRect::left(px(BEFORE_PICTURE - edge)),
        ..default()
    }
}

/// The picture of a binding, `size` across, filled in later.
fn picture(size: f32, paint: Paint) -> impl Bundle {
    (
        ImageNode::default(),
        Tint(paint),
        Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.0,
            ..default()
        },
    )
}

/// The name beside the picture.
fn beside_picture() -> Node {
    Node {
        margin: UiRect::left(px(BESIDE_PICTURE)),
        ..default()
    }
}

/// A binding the player can change: a button.
fn own_binding(cell: Cell, action: Action, device: Device) -> impl Bundle {
    let place = |node: Node| Node {
        position_type: PositionType::Absolute,
        display: Display::None,
        ..node
    };
    let time_line = |width: Val| {
        place(Node {
            left: px(BEFORE_WORDS - GLASS_EDGE),
            bottom: px(UNDER_TIME_LINE - GLASS_EDGE),
            width,
            height: px(TIME_LINE),
            border_radius: BorderRadius::MAX,
            ..default()
        })
    };
    (
        BindingsAction::Change(action, device),
        Button,
        Hovered::default(),
        binding_node(GLASS_EDGE),
        ButtonKind::Plain,
        ControlState::default(),
        focus_ring(Paint::Clear),
        children![
            (
                CellPicture(cell, device),
                ButtonLabel,
                picture(PICTURE, Paint::Text),
            ),
            (
                CellName(cell, device),
                ButtonLabel,
                Text::default(),
                painted_text(TextStyle::Switch, Paint::Text),
                TextLayout::no_wrap(),
                beside_picture(),
            ),
            (
                TimeLeft::Seconds,
                Text::default(),
                painted_text(TextStyle::Label, Paint::SecondaryText),
                TextLayout::no_wrap(),
                place(Node {
                    right: px(BEFORE_WORDS - GLASS_EDGE),
                    ..default()
                }),
            ),
            (
                TimeLeft::Track,
                Fill(Paint::Track),
                time_line(px(TIME_LINE_WIDTH)),
            ),
            (
                TimeLeft::Line,
                Fill(Paint::Focus),
                time_line(px(TIME_LINE_WIDTH)),
            ),
        ],
    )
}

const TIME_LINE_WIDTH: f32 = BINDING.x - 2.0 * BEFORE_WORDS;

/// A binding that cannot be changed: no button, and a small lock.
fn fixed_binding(cell: Cell, device: Device) -> impl Bundle {
    (
        binding_node(0.0),
        children![
            (
                CellPicture(cell, device),
                picture(PICTURE, Paint::SecondaryText),
            ),
            (
                CellName(cell, device),
                Text::default(),
                painted_text(TextStyle::Label, Paint::SecondaryText),
                TextLayout::no_wrap(),
                beside_picture(),
            ),
            (
                Node {
                    position_type: PositionType::Absolute,
                    right: px(BESIDE_LOCK),
                    ..default()
                },
                children![(
                    CellPicture(Cell::Fixed("", LOCK_PICTURE), device),
                    picture(LOCK, Paint::SecondaryText),
                )],
            ),
        ],
    )
}

/// The place of an action that has nothing on this side: a dash.
fn no_binding() -> impl Bundle {
    (
        binding_node(0.0),
        children![(
            Node {
                width: px(DASH.x),
                height: px(DASH.y),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            Fill(Paint::SecondaryText),
        )],
    )
}

/// The dialog that asks before everything is reset.
fn reset_dialog() -> impl Bundle {
    let contents = children![
        panel_head(RESET_QUESTION, Node::default()),
        (
            Text::new(RESET_WARNING),
            painted_text(TextStyle::Label, Paint::SecondaryText),
        ),
        panel_foot(
            dialog_button(BindingsAction::KeepMine, KEEP_LABEL, ButtonKind::Plain),
            dialog_button(
                BindingsAction::ConfirmReset,
                CONFIRM_RESET_LABEL,
                ButtonKind::Plain,
            ),
        ),
    ];
    dialog(ResetDialog, DIALOG_SIZE, contents)
}

/// The name of what `cell` shows on `device` and the logical name of its
/// picture.
fn shown(cell: Cell, device: Device, bindings: &Bindings) -> (String, &'static str) {
    let name = |action| match device {
        Device::KeyboardAndMouse => (bindings.trigger(action))
            .map_or((String::new(), KEY_PICTURE), |it| {
                trigger_name(it, bindings)
            }),
        Device::Controller => {
            bindings
                .button(action)
                .map_or((String::new(), KEY_PICTURE), |button| {
                    let (name, picture) = button_name(button);
                    (name.to_owned(), picture)
                })
        }
    };
    match cell {
        Cell::Own(action) => name(action),
        Cell::Twice(action) => {
            let (name, picture) = name(action);
            // As the approved mockups shorten it, so that it ends before the lock.
            let short = name.strip_suffix(" button").unwrap_or(&name);
            let short = match short.strip_prefix("Press left") {
                Some(rest) => format!("Left{rest}"),
                None => short.replacen("Press right", "Right", 1),
            };
            (format!("{short} twice"), picture)
        }
        Cell::WithControl(action) => {
            let (name, picture) = name(action);
            // While Control itself drops, it cannot be held as well.
            let both = bindings.keys(Action::WholeStack).next().is_some();
            let shown = if both {
                format!("Control and {name}")
            } else {
                "–".to_owned()
            };
            (shown, picture)
        }
        Cell::Fixed(name, picture) => (name.to_owned(), picture),
        Cell::Nothing => (String::new(), KEY_PICTURE),
    }
}

/// While a binding waits: takes the next key or button of its device, or gives
/// up. At other times it only sees to it that a press from before does not count
/// later.
#[allow(clippy::too_many_arguments)]
fn wait_for_press(
    time: Option<Res<Time<Real>>>,
    mut typed: MessageReader<KeyboardInput>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    mut wheel: MessageReader<MouseWheel>,
    controllers: Query<&Gamepad>,
    mut presses: ResMut<Presses>,
    mut bindings: ResMut<Bindings>,
    data_folder: Option<Res<DataFolder>>,
) {
    let mouse_held = (mouse.as_ref()).is_some_and(|mouse| mouse.get_pressed().next().is_some());
    presses.taken = false;
    presses.click_taken &= mouse_held;
    let Some(mut waiting) = presses.waiting else {
        typed.clear();
        wheel.clear();
        return;
    };
    let keys: Vec<&KeyboardInput> = (typed.read())
        .filter(|input| input.state.is_pressed() && !input.repeat)
        .collect();
    let clicked = (mouse.iter().flat_map(|mouse| mouse.get_just_pressed()))
        .copied()
        .find(|_| !waiting.fresh);
    let button = controllers
        .iter()
        .flat_map(Gamepad::get_just_pressed)
        .next();
    waiting.fresh = false;
    waiting.wheel += wheel_turn(&mut wheel);
    waiting.left = (waiting.left).saturating_sub(time.map_or(Duration::ZERO, |time| time.delta()));

    let action = waiting.action;
    let escaped = keys.iter().any(|input| input.key_code == KeyCode::Escape);
    // Whether something was chosen, or the waiting ends without.
    let (mut over, mut given) = (escaped || waiting.left.is_zero(), false);
    if !over {
        match waiting.device {
            Device::KeyboardAndMouse if button.is_some() => over = true,
            Device::KeyboardAndMouse => {
                let by_key = (keys.iter()).map(|it| (Trigger::key(it.key_code), printed_on(it)));
                let by_wheel = if waiting.wheel >= 1.0 {
                    Some(Trigger::WheelUp)
                } else {
                    (waiting.wheel <= -1.0).then_some(Trigger::WheelDown)
                };
                let others = clicked.map(Trigger::Mouse).into_iter().chain(by_wheel);
                let chosen = by_key
                    .chain(others.map(|trigger| (trigger, None)))
                    .find(|(trigger, _)| trigger.can_be_chosen());
                if let Some((trigger, printed)) = chosen {
                    bindings.give_trigger(action, trigger, printed);
                    (over, given) = (true, true);
                }
            }
            Device::Controller if clicked.is_some() || !keys.is_empty() => over = true,
            Device::Controller => {
                if let Some(button) = button {
                    given = bindings.give_button(action, *button);
                    over = given;
                }
            }
        }
        if given {
            store_bindings(data_folder.as_deref(), &bindings);
        }
    }
    presses.taken = over;
    presses.click_taken |= over && clicked.is_some();
    presses.waiting = (!over).then_some(waiting);
}

/// The arrows and Tab move the selection: up and down from row to row, left and
/// right between the columns. The confirm keys press the selected button; the
/// back key goes back one step, out of the dialog first.
fn navigate(
    mut commands: Commands,
    controls: Controls,
    presses: Res<Presses>,
    mut selection: ResMut<BindingsSelection>,
    buttons: Query<(Entity, &BindingsAction)>,
) {
    if presses.waiting.is_some() || presses.taken {
        return;
    }
    if controls.just_pressed(Action::Cancel) {
        let back = if selection.asks {
            BindingsAction::KeepMine
        } else {
            BindingsAction::Back
        };
        super::navigation::press_selected(&mut commands, &buttons, &back);
        return;
    }
    let tab = controls.tab_step();
    if tab != 0 {
        selection.step_through(tab);
    } else {
        let (down, along) = (selection_step(&controls, false), side_step(&controls));
        if down != 0 || along != 0 {
            selection.step(down, along);
        }
    }
    press_selected_on_confirm(&mut commands, &controls, &buttons, &selection.selected);
}

/// Every binding shows what it is now, or that it waits for a new one.
#[allow(clippy::too_many_arguments)]
fn show_bindings(
    bindings: Res<Bindings>,
    presses: Res<Presses>,
    mut waited: Local<Option<BindingsAction>>,
    added: Query<(), Added<BindingsPage>>,
    mut pictures: Query<(&CellPicture, &mut ImageNode, &mut Node), Without<CellName>>,
    mut names: Query<(&CellName, &mut Text, &mut Node), Without<CellPicture>>,
    mut buttons: Query<(&BindingsAction, &mut ButtonKind)>,
    lookup: Option<Res<AssetLookup>>,
    images: Option<ResMut<Assets<Image>>>,
    mut drawn: Local<HashMap<&'static str, Handle<Image>>>,
) {
    let waits =
        (presses.waiting).map(|waiting| BindingsAction::Change(waiting.action, waiting.device));
    if !bindings.is_changed() && *waited == waits && added.is_empty() {
        return;
    }
    *waited = waits;
    let is_waiting = |cell: Cell, device| match cell {
        Cell::Own(action) => waits == Some(BindingsAction::Change(action, device)),
        _ => false,
    };
    for (action, mut kind) in &mut buttons {
        if matches!(action, BindingsAction::Change(..)) {
            kind.set_if_neq(if waits == Some(*action) {
                ButtonKind::Waiting
            } else {
                ButtonKind::Plain
            });
        }
    }
    for (CellName(cell, device), mut text, mut node) in &mut names {
        let waiting = is_waiting(*cell, *device);
        text.0 = match device {
            Device::KeyboardAndMouse if waiting => PRESS_KEY.to_owned(),
            Device::Controller if waiting => PRESS_BUTTON.to_owned(),
            _ => shown(*cell, *device, &bindings).0,
        };
        node.margin.left = px(if waiting {
            BEFORE_WORDS - BEFORE_PICTURE
        } else {
            BESIDE_PICTURE
        });
    }
    let (Some(lookup), Some(mut images)) = (lookup, images) else {
        return;
    };
    for (CellPicture(cell, device), mut image, mut node) in &mut pictures {
        node.display = if is_waiting(*cell, *device) {
            Display::None
        } else {
            Display::Flex
        };
        let (_, name) = shown(*cell, *device, &bindings);
        let picture = drawn.entry(name).or_insert_with(|| {
            let mut picture = lookup.texture(name);
            // It has more pixels than it covers on most displays.
            picture.sampler = ImageSampler::linear();
            images.add(picture)
        });
        image.image = picture.clone();
    }
}

/// The waiting binding shows the seconds it still waits, in a number and in a
/// line that runs down.
fn show_time_left(
    presses: Res<Presses>,
    mut parts: Query<(&TimeLeft, &ChildOf, &mut Node, Option<&mut Text>)>,
    bindings: Query<&BindingsAction>,
) {
    for (part, parent, mut node, text) in &mut parts {
        let left = presses.waiting.and_then(|waiting| {
            let own = BindingsAction::Change(waiting.action, waiting.device);
            (bindings.get(parent.parent()) == Ok(&own)).then_some(waiting.left)
        });
        let display = left.map_or(Display::None, |_| Display::Flex);
        if node.display != display {
            node.display = display;
        }
        let Some(left) = left else {
            continue;
        };
        if *part == TimeLeft::Line {
            node.width = px(TIME_LINE_WIDTH * left.div_duration_f32(WAIT));
        }
        if let Some(mut text) = text {
            let wanted = format!("{} s", left.as_secs_f32().ceil());
            if text.0 != wanted {
                text.0 = wanted;
            }
        }
    }
}

/// Scrolls the list with the mouse wheel, and to the selected row when the keys
/// moved the selection.
fn scroll_list(
    mut wheel: MessageReader<MouseWheel>,
    presses: Res<Presses>,
    mut selection: ResMut<BindingsSelection>,
    mut areas: Query<(&mut ScrollPosition, &ComputedNode, &UiGlobalTransform), With<ListArea>>,
    buttons: Query<(&BindingsAction, &UiGlobalTransform), Without<ListArea>>,
) {
    let turned = wheel_turn(&mut wheel) * ROW_HEIGHT;
    let Ok((mut scroll, area, area_at)) = areas.single_mut() else {
        return;
    };
    let scale = area.inverse_scale_factor();
    let view = area.size().y * scale;
    // Before the first layout the area has no height to scroll in.
    if view <= 0.0 || presses.waiting.is_some() || presses.taken {
        return;
    }
    let revealed = std::mem::take(&mut selection.bypass_change_detection().reveal);
    let row = (buttons.iter())
        .find(|(action, _)| **action == selection.selected)
        .filter(|(action, _)| revealed && matches!(action, BindingsAction::Change(..)))
        .map(|(_, at)| {
            let area_top = area_at.translation.y - area.size().y / 2.0;
            let middle = (at.translation.y - area_top) * scale + scroll.y;
            let top = middle - ROW_HEIGHT / 2.0;
            // The first row of a group shows the group's name too.
            let group = if is_first(selection.selected) {
                GROUP_HEIGHT
            } else {
                0.0
            };
            (top - group - SPACE_TINY, top + ROW_HEIGHT + SPACE_TINY)
        });
    let content = area.content_size().y * scale;
    let wanted = rows_offset(scroll.y, turned, row, content, view);
    if scroll.y != wanted {
        scroll.y = wanted;
    }
}

/// Whether the button is in the first row of a group.
fn is_first(action: BindingsAction) -> bool {
    let BindingsAction::Change(action, _) = action else {
        return false;
    };
    GROUPS.iter().any(|(_, rows)| {
        (rows.first()).is_some_and(|(_, keys, pad)| [*keys, *pad].contains(&Cell::Own(action)))
    })
}

#[allow(clippy::too_many_arguments)]
fn on_bindings_action(
    activate: On<Activate>,
    mut commands: Commands,
    actions: Query<&BindingsAction>,
    mut presses: ResMut<Presses>,
    mut selection: ResMut<BindingsSelection>,
    mut bindings: ResMut<Bindings>,
    data_folder: Option<Res<DataFolder>>,
    pages: Query<Entity, With<BindingsPage>>,
    dialogs: Query<Entity, With<ResetDialog>>,
    mut returns: ResMut<ReturnsFromBindings>,
    menu_state: Option<Res<State<MenuScreen>>>,
    menu: Option<ResMut<NextState<MenuScreen>>>,
    pause: Option<ResMut<NextState<PauseScreen>>>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    // The click that chose a mouse button, or ended the waiting, does no more.
    if presses.waiting.is_some() || presses.click_taken || !selection.is_open(action) {
        return;
    }
    selection.select(*action);
    match *action {
        BindingsAction::Change(action, device) => {
            presses.waiting = Some(Waiting {
                action,
                device,
                left: WAIT,
                wheel: 0.0,
                fresh: true,
            });
        }
        BindingsAction::Reset => {
            selection.asks = true;
            selection.selected = BindingsAction::KeepMine;
            for page in &pages {
                commands.entity(page).with_child(reset_dialog());
            }
        }
        BindingsAction::KeepMine | BindingsAction::ConfirmReset => {
            if *action == BindingsAction::ConfirmReset {
                *bindings = Bindings::default();
                store_bindings(data_folder.as_deref(), &bindings);
            }
            selection.asks = false;
            selection.select(BindingsAction::Reset);
            for dialog in &dialogs {
                commands.entity(dialog).despawn();
            }
        }
        BindingsAction::Back => {
            returns.0 = true;
            let in_menu = menu_state.is_some_and(|menu| *menu.get() == MenuScreen::KeysAndButtons);
            if let (true, Some(mut menu)) = (in_menu, menu) {
                menu.set(MenuScreen::Settings);
            } else if let Some(mut pause) = pause {
                pause.set(PauseScreen::Settings);
            }
        }
    }
}

#[cfg(test)]
mod tests;

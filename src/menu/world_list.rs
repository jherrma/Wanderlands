//! The world list (`specification/MENUS.md`, The world list), a submenu of
//! the main menu that **Saved worlds** opens: one row per saved world in
//! the data folder and the way back.
//!
//! A row opens its world through the loader of `crate::save`. Its **Edit**
//! button renames the world: the row turns into a field for the new name,
//! which is stored in the metadata of the world's save and nowhere else;
//! the save's file keeps the name of the world's id. Its **Delete** button
//! deletes the save, after the row asked the player to confirm.
//!
//! A world the player named shows the name as its title and its id below
//! it; a world that was never named, whose name is its id, shows the id as
//! its title. Each row shows when its world was last saved, and the most
//! recently saved world comes first; a world whose last save is not known
//! says so and comes last. The seed, the version and **New
//! world** are not here yet.
//!
//! The layout is the one of `assets-src/ui/interface.figcraft`.

use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
        mouse::{MouseScrollUnit, MouseWheel},
    },
    picking::hover::Hovered,
    prelude::*,
    ui::Pressed,
    ui_widgets::{Activate, Button},
};

use std::time::SystemTime;

use crate::save::{
    MAX_WORLD_NAME_CHARS, checked_world_name, delete_saved_world, last_saved, open_saved_world,
    rename_saved_world,
};
use crate::storage::{DataFolder, WorldId};

use super::buttons::{ButtonKind, ControlState, row_button};
use super::main_menu::{MenuScreen, SAVED_WORLDS_LABEL, menu_button};
use super::navigation::{CONFIRM_KEYS, press_selected, shift_held};
use super::scrollbar::{SCROLLBAR_WIDTH, scrollbar};
use super::submenu::{
    BACK_KEY, BACK_LABEL, SubmenuHint, submenu_footer, submenu_header, submenu_panel,
    submenu_screen,
};
use super::text_field::{FieldHint, FieldText, show_typed, text_field};
use crate::text::font::painted_text;
use crate::theme::{
    CARD_CORNER, CONTENT_WIDTH, EDGE_WIDTH, Edge, Fill, Ink, PANEL_PADDING, Paint, ROW_HEIGHT,
    SPACE_BUTTONS, SPACE_INSIDE, SPACE_SMALL, SPACE_TINY, TextStyle,
};

/// The labels of the buttons of a row.
pub const EDIT_LABEL: &str = "Edit";
pub const DELETE_LABEL: &str = "Delete";
pub const SAVE_NAME_LABEL: &str = "Save";
pub const CANCEL_LABEL: &str = "Cancel";
/// The hint of the empty name field.
const NAME_HINT: &str = "Name";
/// The line under the question of a row that asks before deleting.
pub const DELETE_WARNING: &str = "The world cannot be brought back.";
/// What the list shows when there is no saved world.
pub const NO_WORLDS_TEXT: &str = "No saved worlds yet.";

/// The label of a row that tells when its world was last saved, from the
/// date and time on the player's clock (`specification/MENUS.md`, The
/// world list): the date as year-month-day and the time on a 24-hour clock
/// without seconds, the same in every language.
pub fn last_saved_text(saved: chrono::NaiveDateTime) -> String {
    format!("Last saved: {}", date_and_time(saved))
}

/// A date and a time as every menu shows them.
fn date_and_time(time: chrono::NaiveDateTime) -> String {
    time.format("%Y-%m-%d %H:%M").to_string()
}

/// The label of the last played world on the main menu, for a world last
/// played at `played` (`specification/INTERFACE.md`, Main menu), in the form
/// of the label of a row.
pub(super) fn last_played_label(played: Option<SystemTime>) -> String {
    let played = played.map_or_else(
        || "unknown".to_owned(),
        |played| date_and_time(chrono::DateTime::<chrono::Local>::from(played).naive_local()),
    );
    format!("Last played: {played}")
}

/// The label of a row whose world's last save is not known.
pub const LAST_SAVED_UNKNOWN: &str = "Last saved: unknown";

/// The label of a row for a world last saved at `saved`, in the player's
/// time zone, or the label for a time not known.
fn last_saved_label(saved: Option<SystemTime>) -> String {
    saved.map_or_else(
        || LAST_SAVED_UNKNOWN.to_owned(),
        |saved| last_saved_text(chrono::DateTime::<chrono::Local>::from(saved).naive_local()),
    )
}

/// The question of a row that asks before deleting the world titled
/// `title`.
pub fn delete_question(title: &str) -> String {
    format!("Delete {title}?")
}

/// The line under the list's name: how many worlds it shows.
pub fn world_count_text(count: usize) -> String {
    match count {
        0 => NO_WORLDS_TEXT.to_owned(),
        1 => "1 world".to_owned(),
        count => format!("{count} worlds"),
    }
}

/// What a button of the world list does when the player activates it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldListAction {
    Back,
    /// Open the saved world with this id.
    Open(WorldId),
    /// Start renaming the saved world with this id.
    Edit(WorldId),
    /// Ask whether to delete the saved world with this id.
    Delete(WorldId),
    /// Give the world being renamed the typed name.
    SaveName,
    /// Stop renaming; the world keeps its name.
    CancelEdit,
    /// Delete the world the row asks about.
    ConfirmDelete,
    /// Keep the world the row asks about.
    CancelDelete,
}

/// A saved world as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedWorld {
    pub id: WorldId,
    /// The name the save's metadata stores.
    pub name: String,
    /// When the world was last saved, if that is known.
    pub saved: Option<SystemTime>,
}

impl ListedWorld {
    /// The title of the world's row, and the smaller text below it: a world
    /// the player named shows its name and, below it, its id; a world whose
    /// name is empty or is its id shows the id alone.
    pub fn titles(&self) -> (String, Option<String>) {
        let name = self.name.trim();
        if name.is_empty() || name == self.id.as_str() {
            (self.id.to_string(), None)
        } else {
            (name.to_owned(), Some(self.id.to_string()))
        }
    }
}

/// What the row of one world is doing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum RowMode {
    /// Every row shows its world.
    #[default]
    Idle,
    /// The row of this world is a field for its new name.
    Renaming { id: WorldId, typed: String },
    /// The row of this world asks whether to delete it.
    Deleting { id: WorldId },
}

/// The world list while it is open: its worlds, what a row is doing, the
/// selected button and what went wrong last.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct WorldList {
    pub worlds: Vec<ListedWorld>,
    pub mode: RowMode,
    /// The selected button: the one a confirm key presses.
    pub selection: WorldListAction,
    /// Why the last rename or delete did not happen, shown under the
    /// list's name until the next action.
    pub problem: Option<String>,
    /// Counts the changes that need the rows to be laid out anew.
    layout: u64,
    /// The list scrolls the row of the selected button into view at the
    /// next chance: the keys moved the selection, or a rename or a delete
    /// put it on another row. Pointing at a row does not, so the mouse
    /// wheel and the pointer never pull the list two ways.
    reveal: bool,
}

impl Default for WorldList {
    fn default() -> Self {
        Self {
            worlds: Vec::new(),
            mode: RowMode::Idle,
            selection: WorldListAction::Back,
            problem: None,
            layout: 0,
            reveal: false,
        }
    }
}

impl WorldList {
    /// The list of the worlds saved in `folder`, with the first world
    /// selected, or **Back** when there is none.
    fn read(folder: Option<&DataFolder>) -> Self {
        let worlds = saved_worlds(folder);
        let selection = worlds.first().map_or(WorldListAction::Back, |world| {
            WorldListAction::Open(world.id)
        });
        Self {
            worlds,
            selection,
            ..Self::default()
        }
    }

    /// The buttons, row by row, in the order the selection moves through
    /// them. While a row renames or asks, only its own buttons can be
    /// selected.
    fn buttons(&self) -> Vec<Vec<WorldListAction>> {
        match self.mode {
            RowMode::Renaming { .. } => {
                vec![vec![WorldListAction::SaveName, WorldListAction::CancelEdit]]
            }
            RowMode::Deleting { .. } => vec![vec![
                WorldListAction::ConfirmDelete,
                WorldListAction::CancelDelete,
            ]],
            RowMode::Idle => self
                .worlds
                .iter()
                .map(|world| {
                    vec![
                        WorldListAction::Open(world.id),
                        WorldListAction::Edit(world.id),
                        WorldListAction::Delete(world.id),
                    ]
                })
                .chain([vec![WorldListAction::Back]])
                .collect(),
        }
    }

    /// Moves the selection `rows` rows down and `columns` buttons to the
    /// right, wrapping round. A move to another row keeps the column where
    /// that row has it.
    fn move_selection(&mut self, rows: isize, columns: isize) {
        let buttons = self.buttons();
        let here = buttons.iter().enumerate().find_map(|(row, actions)| {
            let column = actions.iter().position(|a| *a == self.selection)?;
            Some((row, column))
        });
        let Some((row, column)) = here else {
            if let Some(first) = buttons.first().and_then(|row| row.first()) {
                self.selection = *first;
            }
            return;
        };
        let row = (row as isize + rows).rem_euclid(buttons.len().max(1) as isize) as usize;
        let Some(actions) = buttons.get(row) else {
            return;
        };
        let column = if rows == 0 {
            (column as isize + columns).rem_euclid(actions.len().max(1) as isize) as usize
        } else {
            column.min(actions.len().saturating_sub(1))
        };
        if let Some(action) = actions.get(column) {
            self.selection = *action;
        }
    }

    /// The world with `id`, if the list shows it.
    fn world(&self, id: WorldId) -> Option<&ListedWorld> {
        self.worlds.iter().find(|world| world.id == id)
    }

    /// The row of the list that holds the selected button, counted from
    /// the top; `None` for **Back**, which is not in the list.
    fn selected_row(&self) -> Option<usize> {
        let id = match (&self.mode, self.selection) {
            (RowMode::Renaming { id, .. } | RowMode::Deleting { id }, _) => *id,
            (
                RowMode::Idle,
                WorldListAction::Open(id) | WorldListAction::Edit(id) | WorldListAction::Delete(id),
            ) => id,
            (RowMode::Idle, _) => return None,
        };
        self.worlds.iter().position(|world| world.id == id)
    }

    /// Starts renaming the world `id`: its row becomes a field that holds
    /// the name it has, and **Save** is selected.
    fn start_renaming(&mut self, id: WorldId) {
        let Some(world) = self.world(id) else {
            return;
        };
        let (title, _) = world.titles();
        self.mode = RowMode::Renaming { id, typed: title };
        self.selection = WorldListAction::SaveName;
        self.problem = None;
        self.layout += 1;
    }

    /// Asks whether to delete the world `id`, with **Cancel** selected, so
    /// that a key held down or a second click by mistake keeps the world.
    fn ask_to_delete(&mut self, id: WorldId) {
        if self.world(id).is_none() {
            return;
        }
        self.mode = RowMode::Deleting { id };
        self.selection = WorldListAction::CancelDelete;
        self.problem = None;
        self.layout += 1;
    }

    /// Leaves renaming or asking; every row shows its world again, and the
    /// button that started it is selected.
    fn cancel(&mut self) {
        self.selection = match self.mode {
            RowMode::Renaming { id, .. } => WorldListAction::Edit(id),
            RowMode::Deleting { id } => WorldListAction::Delete(id),
            RowMode::Idle => self.selection,
        };
        self.mode = RowMode::Idle;
        self.layout += 1;
    }

    /// Adds typed text to the name being typed, up to the longest name.
    /// Control characters are left out.
    fn type_text(&mut self, text: &str) {
        let RowMode::Renaming { typed, .. } = &mut self.mode else {
            return;
        };
        for character in text.chars().filter(|c| !c.is_control()) {
            if typed.chars().count() >= MAX_WORLD_NAME_CHARS {
                break;
            }
            typed.push(character);
        }
    }

    /// Takes the last character of the name being typed away.
    fn erase(&mut self) {
        if let RowMode::Renaming { typed, .. } = &mut self.mode {
            typed.pop();
        }
    }

    /// Gives the world being renamed the typed name, in its save, and
    /// reads the list again. A name that is refused, or a save that cannot
    /// be written, leaves the field open and says why.
    fn save_name(&mut self, folder: Option<&DataFolder>) {
        let RowMode::Renaming { id, typed } = &self.mode else {
            return;
        };
        let id = *id;
        let result = match (checked_world_name(typed), folder) {
            (Err(error), _) => Err(error.to_string()),
            (Ok(_), None) => Err("The world cannot be renamed without a data folder.".to_owned()),
            (Ok(name), Some(folder)) => rename_saved_world(folder, id, &name).map_err(|error| {
                warn!("the saved world {id} is not renamed: {error}");
                format!("The world could not be renamed: {error}.")
            }),
        };
        match result {
            Ok(_) => {
                let layout = self.layout;
                *self = Self::read(folder);
                self.layout = layout + 1;
                if self.world(id).is_some() {
                    self.selection = WorldListAction::Open(id);
                }
                // The new name may sort the world far up or down the list.
                self.reveal = true;
            }
            Err(problem) => self.problem = Some(problem),
        }
    }

    /// Deletes the world the row asks about and reads the list again. A
    /// save that cannot be removed stays listed, and the list says why.
    fn delete(&mut self, folder: Option<&DataFolder>) {
        let RowMode::Deleting { id } = self.mode else {
            return;
        };
        let row = self.selected_row().unwrap_or(0);
        let result = match folder {
            None => Err("The world cannot be deleted without a data folder.".to_owned()),
            Some(folder) => delete_saved_world(folder, id).map_err(|error| {
                warn!("the saved world {id} is not deleted: {error}");
                format!("The world could not be deleted: {error}.")
            }),
        };
        let layout = self.layout;
        *self = Self::read(folder);
        self.layout = layout + 1;
        // The world that took the deleted one's place is selected.
        let next = self.worlds.get(row).or(self.worlds.last());
        if let Some(next) = next {
            self.selection = WorldListAction::Open(next.id);
        }
        self.reveal = true;
        self.problem = result.err();
    }
}

/// The saved worlds in the data folder with the name each save stores,
/// the most recently saved first; worlds saved at the same time, or at a
/// time not known, follow by the title the list shows. A save that cannot be read is left
/// out and logged; no folder, or no worlds, gives an empty list.
fn saved_worlds(folder: Option<&DataFolder>) -> Vec<ListedWorld> {
    let Some(folder) = folder else {
        return Vec::new();
    };
    let ids = match folder.saved_world_ids() {
        Ok(ids) => ids,
        Err(error) => {
            warn!("the saved worlds cannot be listed: {error}");
            return Vec::new();
        }
    };
    let mut worlds: Vec<ListedWorld> = ids
        .into_iter()
        .filter_map(|id| match open_saved_world(folder, id) {
            Ok(opening) => Some(ListedWorld {
                id,
                name: opening.metadata().settings.name.clone(),
                saved: last_saved(folder, id),
            }),
            Err(error) => {
                warn!("the saved world {id} is not listed: {error}");
                None
            }
        })
        .collect();
    in_list_order(&mut worlds);
    worlds
}

/// Puts `worlds` in the order of the list: the most recently saved first,
/// a world saved at a time not known after all others, and worlds saved at
/// the same time, or at a time not known, by the title the list shows.
fn in_list_order(worlds: &mut [ListedWorld]) {
    worlds.sort_by(|a, b| {
        // `None` sorts before every time, so a known time comes first.
        (b.saved.cmp(&a.saved))
            .then_with(|| a.titles().0.cmp(&b.titles().0))
            .then_with(|| a.id.as_str().cmp(b.id.as_str()))
    });
}

/// The list of rows, which scrolls when the worlds do not fit, and the
/// layout count its rows were made at.
#[derive(Component, Debug)]
struct WorldRows {
    shown: Option<u64>,
}

/// The space between two rows, and how far one notch of the mouse wheel
/// scrolls the list, in logical pixels.
const ROW_GAP: f32 = SPACE_SMALL;
const WHEEL_STEP: f32 = ROW_HEIGHT + ROW_GAP;
/// How much of the screen's height the list takes at most, in percent. The
/// rest holds the list's name and **Back**.
const LIST_HEIGHT_PERCENT: f32 = 60.0;

pub struct WorldListPlugin;

impl Plugin for WorldListPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WorldList>()
            .add_message::<KeyboardInput>()
            .add_message::<MouseWheel>()
            .add_systems(OnEnter(MenuScreen::WorldList), spawn_world_list)
            .add_systems(
                Update,
                (
                    select_hovered,
                    navigate_with_keys,
                    show_rows,
                    show_button_state,
                    show_status,
                    show_typed_name,
                    scroll_list,
                )
                    .chain()
                    .run_if(in_state(MenuScreen::WorldList)),
            )
            .add_observer(on_world_list_action);
    }
}

fn spawn_world_list(
    mut commands: Commands,
    folder: Option<Res<DataFolder>>,
    mut list: ResMut<WorldList>,
) {
    *list = WorldList::read(folder.as_deref());
    let mut rows = Entity::PLACEHOLDER;
    commands
        .spawn((DespawnOnExit(MenuScreen::WorldList), submenu_screen()))
        .with_children(|screen| {
            screen.spawn(submenu_panel()).with_children(|panel| {
                panel.spawn(submenu_header(
                    SAVED_WORLDS_LABEL,
                    &world_count_text(list.worlds.len()),
                ));
                panel
                    .spawn(Node {
                        width: px(CONTENT_WIDTH),
                        flex_direction: FlexDirection::Column,
                        ..default()
                    })
                    .with_children(|area| {
                        rows = area
                            .spawn((
                                WorldRows { shown: None },
                                ScrollPosition::default(),
                                Node {
                                    width: px(CONTENT_WIDTH),
                                    max_height: vh(LIST_HEIGHT_PERCENT),
                                    flex_direction: FlexDirection::Column,
                                    row_gap: px(ROW_GAP),
                                    overflow: Overflow::scroll_y(),
                                    ..default()
                                },
                            ))
                            .id();
                        // In the middle of the panel's padding.
                        area.spawn(scrollbar(
                            rows,
                            -(PANEL_PADDING + SCROLLBAR_WIDTH) / 2.0,
                            0.0,
                        ));
                    });
                panel.spawn(submenu_footer(menu_button(
                    WorldListAction::Back,
                    BACK_LABEL,
                )));
            });
        });
    // The rows are there in the frame the list opens.
    spawn_rows(&mut commands, rows, &list);
    commands.entity(rows).insert(WorldRows {
        shown: Some(list.layout),
    });
}

/// Lays the rows out anew whenever a row starts or stops renaming or
/// asking, and whenever the worlds change.
fn show_rows(
    mut commands: Commands,
    list: Res<WorldList>,
    mut containers: Query<(Entity, &mut WorldRows, Option<&Children>)>,
) {
    for (container, mut rows, children) in &mut containers {
        if rows.shown == Some(list.layout) {
            continue;
        }
        rows.shown = Some(list.layout);
        for child in children.into_iter().flatten() {
            commands.entity(*child).despawn();
        }
        spawn_rows(&mut commands, container, &list);
    }
}

fn spawn_rows(commands: &mut Commands, container: Entity, list: &WorldList) {
    commands.entity(container).with_children(|rows| {
        for world in &list.worlds {
            match &list.mode {
                RowMode::Renaming { id, typed } if *id == world.id => {
                    rows.spawn(renaming_row(typed));
                }
                RowMode::Deleting { id } if *id == world.id => {
                    rows.spawn(deleting_row(&world.titles().0));
                }
                _ => {
                    rows.spawn(world_row(world));
                }
            }
        }
    });
}

/// The frame of a row: as wide as the list, with the shared edge.
fn row_node() -> Node {
    Node {
        width: px(CONTENT_WIDTH),
        height: px(ROW_HEIGHT),
        flex_shrink: 0.0,
        align_items: AlignItems::Center,
        column_gap: px(SPACE_SMALL),
        padding: UiRect::axes(px(SPACE_BUTTONS - EDGE_WIDTH), px(0)),
        border: UiRect::all(px(EDGE_WIDTH)),
        border_radius: BorderRadius::all(px(CARD_CORNER)),
        ..default()
    }
}

/// A title with a smaller line below it, or the title alone. They take the
/// room the row's buttons leave and are cut off at its end.
fn titles(title: String, subtitle: Option<String>) -> impl Bundle + use<> {
    let line = |text: String, style: TextStyle, paint: Paint, shown: bool| {
        (
            Text::new(text),
            painted_text(style, paint),
            TextLayout::no_wrap(),
            Node {
                display: if shown { Display::Flex } else { Display::None },
                ..default()
            },
        )
    };
    (
        Node {
            flex_direction: FlexDirection::Column,
            flex_grow: 1.0,
            flex_basis: px(0),
            min_width: px(0),
            row_gap: px(SPACE_TINY),
            padding: UiRect::left(px(SPACE_INSIDE - SPACE_BUTTONS)),
            overflow: Overflow::clip(),
            ..default()
        },
        children![
            line(title, TextStyle::WorldName, Paint::Text, true),
            (
                RowSubtitle,
                line(
                    subtitle.clone().unwrap_or_default(),
                    TextStyle::Hint,
                    Paint::SecondaryText,
                    subtitle.is_some()
                )
            ),
        ],
    )
}

/// The smaller line below the title of a row.
#[derive(Component)]
pub struct RowSubtitle;

/// The label of a row that tells when its world was last saved.
#[derive(Component)]
pub struct LastSavedLabel;

/// The row of a world: pressing it opens the world, and its two buttons
/// rename and delete it.
fn world_row(world: &ListedWorld) -> impl Bundle + use<> {
    let (title, subtitle) = world.titles();
    let saved = last_saved_label(world.saved);
    (
        WorldListAction::Open(world.id),
        Button,
        Hovered::default(),
        row_node(),
        ButtonKind::Row,
        ControlState::default(),
        children![
            titles(title, subtitle),
            (
                LastSavedLabel,
                Text::new(saved),
                painted_text(TextStyle::Hint, Paint::SecondaryText),
                TextLayout::no_wrap(),
                Node {
                    flex_shrink: 0.0,
                    ..default()
                },
            ),
            row_button(
                WorldListAction::Edit(world.id),
                EDIT_LABEL,
                ButtonKind::Plain
            ),
            row_button(
                WorldListAction::Delete(world.id),
                DELETE_LABEL,
                ButtonKind::DangerText
            ),
        ],
    )
}

/// The row of a world that is being renamed: a field with the typed name,
/// **Save** and **Cancel**.
fn renaming_row(typed: &str) -> impl Bundle + use<> {
    (
        row_node(),
        Edge(Paint::Focus),
        Fill(Paint::Card),
        children![
            text_field(typed, NAME_HINT),
            row_button(
                WorldListAction::SaveName,
                SAVE_NAME_LABEL,
                ButtonKind::Plain
            ),
            row_button(WorldListAction::CancelEdit, CANCEL_LABEL, ButtonKind::Plain),
        ],
    )
}

/// The row of a world that asks before it is deleted.
fn deleting_row(title: &str) -> impl Bundle + use<> {
    (
        row_node(),
        Edge(Paint::Danger),
        Fill(Paint::Card),
        children![
            titles(delete_question(title), Some(DELETE_WARNING.to_owned())),
            row_button(
                WorldListAction::ConfirmDelete,
                DELETE_LABEL,
                ButtonKind::Danger
            ),
            row_button(
                WorldListAction::CancelDelete,
                CANCEL_LABEL,
                ButtonKind::Plain
            ),
        ],
    )
}

/// Goes back one step: to the main menu's column, with **Saved worlds**,
/// the button the list came from, still selected.
fn go_back(next: &mut NextState<MenuScreen>) {
    next.set(MenuScreen::Column);
}

/// Pointing at a button selects it, so the mouse and the keyboard always
/// agree on the selected button. A row is a button that holds two more:
/// pointing at one of those selects it, not the row.
fn select_hovered(
    changed: Query<(), (With<WorldListAction>, Changed<Hovered>)>,
    buttons: Query<(&WorldListAction, &Hovered)>,
    mut list: ResMut<WorldList>,
) {
    if changed.is_empty() {
        return;
    }
    let selectable = list.buttons().concat();
    let hovered = buttons
        .iter()
        .filter(|(action, hovered)| hovered.get() && selectable.contains(action))
        .map(|(action, _)| *action)
        .min_by_key(|action| matches!(action, WorldListAction::Open(_)));
    if let Some(action) = hovered
        && list.selection != action
    {
        list.selection = action;
    }
}

/// The arrow keys and Tab move the selection: up and down from row to row,
/// left and right between the buttons of a row. Enter and Space press the
/// selected button. The back key goes back one step: out of renaming or
/// asking first, then to the main menu.
///
/// While a world is renamed, the keys type its name instead: Backspace
/// takes a character away, Enter presses the selected button, which is
/// **Save** unless Tab moved to **Cancel**, and only Tab moves the
/// selection.
fn navigate_with_keys(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut typed: MessageReader<KeyboardInput>,
    mut list: ResMut<WorldList>,
    buttons: Query<(Entity, &WorldListAction)>,
    mut next: ResMut<NextState<MenuScreen>>,
) {
    let before = list.selection;
    let renaming = matches!(list.mode, RowMode::Renaming { .. });
    if renaming {
        for input in typed.read() {
            if input.state != ButtonState::Pressed {
                continue;
            }
            match &input.logical_key {
                Key::Backspace => list.erase(),
                Key::Enter | Key::Escape | Key::Tab => {}
                _ => {
                    if let Some(text) = &input.text {
                        list.type_text(text);
                    }
                }
            }
        }
    } else {
        typed.clear();
    }
    if keys.just_pressed(BACK_KEY) {
        if list.mode == RowMode::Idle {
            go_back(&mut next);
        } else {
            list.cancel();
        }
        return;
    }
    let shift = shift_held(&keys);
    let tab = keys.just_pressed(KeyCode::Tab);
    if tab && list.mode != RowMode::Idle {
        list.move_selection(0, if shift { -1 } else { 1 });
    } else if tab {
        // Through every button in turn: along the row, then to the next.
        let all = list.buttons().concat();
        let here = all.iter().position(|a| *a == list.selection).unwrap_or(0);
        let step = if shift {
            all.len().saturating_sub(1)
        } else {
            1
        };
        if let Some(action) = all.get((here + step) % all.len().max(1)) {
            list.selection = *action;
        }
    }
    if !renaming {
        if keys.just_pressed(KeyCode::ArrowDown) {
            list.move_selection(1, 0);
        }
        if keys.just_pressed(KeyCode::ArrowUp) {
            list.move_selection(-1, 0);
        }
        if keys.just_pressed(KeyCode::ArrowRight) {
            list.move_selection(0, 1);
        }
        if keys.just_pressed(KeyCode::ArrowLeft) {
            list.move_selection(0, -1);
        }
    }
    if list.selection != before {
        list.reveal = true;
    }
    // Space types a space into a name being typed, so it presses nothing.
    let confirm = if renaming {
        keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter])
    } else {
        keys.any_just_pressed(CONFIRM_KEYS)
    };
    if confirm {
        press_selected(&mut commands, &buttons, &list.selection);
    }
}

/// The selected button is known to be so, and so is the selected row: the one
/// the selection is on or whose button is selected.
fn show_button_state(
    list: Res<WorldList>,
    mut buttons: Query<(&WorldListAction, &Hovered, Has<Pressed>, &mut ControlState)>,
) {
    let row = list
        .selected_row()
        .and_then(|row| list.worlds.get(row))
        .map(|world| WorldListAction::Open(world.id));
    for (action, hovered, pressed, mut state) in &mut buttons {
        state.set_if_neq(ControlState {
            focused: list.selection == *action,
            hovered: hovered.get(),
            pressed,
            current: row == Some(*action),
        });
    }
}

/// The line under the list's name: how many worlds there are, or in red
/// why the last rename or delete did not happen.
fn show_status(list: Res<WorldList>, mut hints: Query<(&mut Text, &mut Ink), With<SubmenuHint>>) {
    let (wanted, paint) = match &list.problem {
        Some(problem) => (problem.clone(), Paint::Danger),
        None => (world_count_text(list.worlds.len()), Paint::SecondaryText),
    };
    for (mut text, mut shown) in &mut hints {
        if text.0 != wanted {
            text.0.clone_from(&wanted);
        }
        shown.set_if_neq(Ink::new(paint));
    }
}

/// The name field shows what was typed so far.
fn show_typed_name(
    list: Res<WorldList>,
    mut texts: Query<&mut Text, With<FieldText>>,
    mut hints: Query<&mut Node, With<FieldHint>>,
) {
    if let RowMode::Renaming { typed, .. } = &list.mode {
        show_typed(typed, &mut texts, &mut hints);
    }
}

/// Where the list scrolls to, in logical pixels from its top: `scroll`
/// moved by `turned` pixels of the mouse wheel (positive turns up, towards
/// the first row), then, if `reveal` names a row, just far enough that the
/// whole row is in view, and kept between the first row at the top and the
/// last row at the bottom. A list of `rows` rows that fits its view of
/// `view` pixels does not scroll.
fn scroll_offset(scroll: f32, turned: f32, reveal: Option<usize>, rows: usize, view: f32) -> f32 {
    let content = (rows as f32 * WHEEL_STEP - ROW_GAP).max(0.0);
    let furthest = (content - view).max(0.0);
    let mut wanted = scroll - turned;
    if let Some(row) = reveal {
        let top = row as f32 * WHEEL_STEP;
        // Down far enough to show the row's foot, then up far enough to
        // show its head, which wins in a view lower than a row.
        wanted = wanted.max(top + ROW_HEIGHT - view).min(top);
    }
    if wanted.is_finite() {
        wanted.clamp(0.0, furthest)
    } else {
        0.0
    }
}

/// Scrolls the list with the mouse wheel, and keeps the row of the
/// selected button in view when the keys move the selection.
fn scroll_list(
    mut wheel: MessageReader<MouseWheel>,
    mut list: ResMut<WorldList>,
    mut containers: Query<(&mut ScrollPosition, &ComputedNode), With<WorldRows>>,
) {
    let turned: f32 = wheel
        .read()
        .map(|turn| match turn.unit {
            MouseScrollUnit::Line => turn.y * WHEEL_STEP,
            MouseScrollUnit::Pixel => turn.y,
        })
        .sum();
    let reveal = if list.reveal {
        list.selected_row()
    } else {
        None
    };
    let mut laid_out = false;
    for (mut scroll, node) in &mut containers {
        let view = node.size().y * node.inverse_scale_factor();
        // Before the first layout the list has no height to scroll in.
        if view <= 0.0 {
            continue;
        }
        laid_out = true;
        let wanted = scroll_offset(scroll.y, turned, reveal, list.worlds.len(), view);
        if scroll.y != wanted {
            scroll.y = wanted;
        }
    }
    // A row to reveal waits for the list to be laid out.
    if list.reveal && laid_out {
        list.reveal = false;
    }
}

fn on_world_list_action(
    activate: On<Activate>,
    mut commands: Commands,
    folder: Option<Res<DataFolder>>,
    actions: Query<&WorldListAction>,
    mut list: ResMut<WorldList>,
    screen: Option<Res<State<MenuScreen>>>,
    mut next: ResMut<NextState<MenuScreen>>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    if screen.is_none_or(|screen| *screen.get() != MenuScreen::WorldList) {
        return;
    }
    // While a row renames or asks, the buttons of the other rows and Back
    // cannot be pressed.
    if !list.buttons().concat().contains(action) {
        return;
    }
    list.selection = *action;
    match *action {
        WorldListAction::Back => go_back(&mut next),
        WorldListAction::Edit(id) => list.start_renaming(id),
        WorldListAction::Delete(id) => list.ask_to_delete(id),
        WorldListAction::SaveName => list.save_name(folder.as_deref()),
        WorldListAction::CancelEdit | WorldListAction::CancelDelete => list.cancel(),
        WorldListAction::ConfirmDelete => list.delete(folder.as_deref()),
        WorldListAction::Open(id) => {
            enter_saved_world(&mut commands, folder.as_deref(), id);
        }
    }
}

/// Opens the saved world `id` and starts play in it, where the player left
/// it. Tells whether it could be opened; why not is reported in the log.
pub(super) fn enter_saved_world(
    commands: &mut Commands,
    folder: Option<&DataFolder>,
    id: WorldId,
) -> bool {
    let Some(folder) = folder else {
        return false;
    };
    match open_saved_world(folder, id) {
        Ok(opening) => {
            if let Some(notice) = opening.notice() {
                // The question to the player has no screen yet, so
                // the world stays closed, as if answered no.
                warn!("the saved world {id} is not opened: {notice:?}");
                return false;
            }
            commands.queue(move |world: &mut World| opening.enter(world));
            true
        }
        Err(error) => {
            warn!("the saved world {id} cannot be opened: {error}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::message::Messages;
    use bevy::state::app::StatesPlugin;
    use bevy::ui_widgets::Activate;

    use crate::app_state::AppState;
    use crate::menu::main_menu::{MainMenuPlugin, MenuAction, MenuScreen, SAVED_WORLDS_LABEL};
    use crate::menu::submenu::{BACK_KEY, BACK_LABEL, Submenu};

    /// How often the main menu was entered and left: the scene behind it is
    /// there from the one to the other.
    #[derive(Resource, Default)]
    struct MainMenuVisits {
        entered: u32,
        left: u32,
    }

    fn count_enter(mut visits: ResMut<MainMenuVisits>) {
        visits.entered += 1;
    }

    fn count_exit(mut visits: ResMut<MainMenuVisits>) {
        visits.left += 1;
    }

    fn menu_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<MainMenuVisits>()
            .init_state::<AppState>()
            .add_plugins((MainMenuPlugin, WorldListPlugin))
            .add_systems(OnEnter(AppState::MainMenu), count_enter)
            .add_systems(OnExit(AppState::MainMenu), count_exit);
        app.update();
        app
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

    /// The menu with the world list opened by **Saved worlds**.
    fn app_with_the_world_list_open() -> App {
        let mut app = menu_app();
        activate(&mut app, MenuAction::SavedWorlds);
        app.update();
        assert_eq!(
            screen(&app),
            Some(MenuScreen::WorldList),
            "Saved worlds opens the world list"
        );
        app
    }

    fn screen(app: &App) -> Option<MenuScreen> {
        app.world()
            .get_resource::<State<MenuScreen>>()
            .map(|screen| *screen.get())
    }

    fn submenus(app: &mut App) -> usize {
        let mut submenus = app.world_mut().query_filtered::<(), With<Submenu>>();
        submenus.iter(app.world()).count()
    }

    fn texts_in_submenus(app: &mut App) -> Vec<String> {
        let mut texts = app.world_mut().query::<(Entity, &Text)>();
        let found: Vec<(Entity, String)> = texts
            .iter(app.world())
            .map(|(entity, text)| (entity, text.0.clone()))
            .collect();
        found
            .into_iter()
            .filter(|(entity, _)| {
                let mut here = Some(*entity);
                while let Some(entity) = here {
                    if app.world().get::<Submenu>(entity).is_some() {
                        return true;
                    }
                    here = app.world().get::<ChildOf>(entity).map(ChildOf::parent);
                }
                false
            })
            .map(|(_, text)| text)
            .collect()
    }

    fn back_button(app: &mut App) -> Option<Entity> {
        let mut buttons = app.world_mut().query::<(Entity, &Text)>();
        let label = buttons
            .iter(app.world())
            .find(|(_, text)| text.0 == BACK_LABEL)
            .map(|(entity, _)| entity);
        label.and_then(|label| app.world().get::<ChildOf>(label).map(ChildOf::parent))
    }

    fn state(app: &App) -> AppState {
        *app.world().resource::<State<AppState>>().get()
    }

    fn quits(app: &App) -> bool {
        !app.world().resource::<Messages<AppExit>>().is_empty()
    }

    /// One row's height and the gap below it.
    const STEP: f32 = ROW_HEIGHT + ROW_GAP;

    #[test]
    fn the_wheel_scrolls_and_stops_at_the_first_and_the_last_row() {
        let view = 3.0 * STEP;
        // 10 rows: the last row's foot is at 10 steps less one gap.
        let furthest = 10.0 * STEP - ROW_GAP - view;
        assert_eq!(scroll_offset(0.0, -STEP, None, 10, view), STEP);
        assert_eq!(scroll_offset(STEP, STEP, None, 10, view), 0.0);
        assert_eq!(scroll_offset(0.0, STEP, None, 10, view), 0.0, "top");
        assert_eq!(
            scroll_offset(0.0, -100.0 * STEP, None, 10, view),
            furthest,
            "bottom"
        );
    }

    #[test]
    fn a_row_below_the_view_scrolls_up_just_until_its_foot_shows() {
        let view = 3.0 * STEP;
        let row = 5;
        let wanted = row as f32 * STEP + ROW_HEIGHT - view;
        assert_eq!(scroll_offset(0.0, 0.0, Some(row), 10, view), wanted);
    }

    /// A list of `count` worlds, without a data folder.
    fn list_of(count: usize) -> WorldList {
        let worlds: Vec<ListedWorld> = ["aaaaaaaa", "bbbbbbbb", "cccccccc"]
            .into_iter()
            .take(count)
            .filter_map(WorldId::parse)
            .map(|id| ListedWorld {
                id,
                name: String::new(),
                saved: None,
            })
            .collect();
        let selection = worlds
            .first()
            .map_or(WorldListAction::Back, |w| WorldListAction::Open(w.id));
        WorldList {
            worlds,
            selection,
            ..WorldList::default()
        }
    }

    #[test]
    fn a_world_whose_last_save_is_not_known_says_so() {
        // specification/MENUS.md, The world list.
        assert_eq!(last_saved_label(None), "Last saved: unknown");
    }

    #[test]
    fn a_world_whose_last_save_is_not_known_is_listed_after_all_others() {
        // specification/MENUS.md, The world list. The unknown world's title
        // comes first by the alphabet, so only the time can put it last.
        let world = |id: &str, name: &str, seconds: Option<u64>| {
            WorldId::parse(id).map(|id| ListedWorld {
                id,
                name: name.to_owned(),
                saved: seconds.map(|s| SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(s)),
            })
        };
        let mut worlds: Vec<ListedWorld> = [
            world("aaaaaaaa", "Alpha", None),
            world("bbbbbbbb", "Beta", Some(1_000)),
            world("cccccccc", "Gamma", Some(2_000)),
        ]
        .into_iter()
        .flatten()
        .collect();
        in_list_order(&mut worlds);
        let names: Vec<&str> = worlds.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, ["Gamma", "Beta", "Alpha"]);
    }

    #[test]
    fn an_empty_list_keeps_back_selected() {
        let mut list = list_of(0);
        list.move_selection(1, 0);
        list.move_selection(0, 1);
        assert_eq!(list.selection, WorldListAction::Back);
    }

    #[test]
    fn the_world_list_shows_its_name_and_a_way_back() {
        let mut app = app_with_the_world_list_open();
        let shown = texts_in_submenus(&mut app);
        assert!(
            shown.iter().any(|text| text == SAVED_WORLDS_LABEL),
            "{shown:?}"
        );
        assert!(shown.iter().any(|text| text == BACK_LABEL), "{shown:?}");
    }

    #[test]
    fn back_goes_back_to_the_main_menu() {
        let mut app = app_with_the_world_list_open();
        let back = back_button(&mut app);
        assert!(back.is_some(), "the world list shows Back");
        if let Some(entity) = back {
            app.world_mut().trigger(Activate { entity });
        }
        app.update();
        app.update();
        assert_eq!(screen(&app), Some(MenuScreen::Column));
        assert_eq!(submenus(&mut app), 0, "the world list is gone");
    }

    #[test]
    fn the_back_key_goes_back_one_step_to_the_main_menu() {
        let mut app = app_with_the_world_list_open();
        tap(&mut app, BACK_KEY);
        assert_eq!(screen(&app), Some(MenuScreen::Column));
        assert_eq!(submenus(&mut app), 0, "the world list is gone");
        assert_eq!(state(&app), AppState::MainMenu, "one step only");
        assert!(!quits(&app), "the game stays open");
    }

    #[test]
    fn a_submenu_does_not_leave_the_main_menu() {
        // `specification/MENUS.md`, Submenus: the main menu's scene stays
        // behind its submenus.
        let mut app = app_with_the_world_list_open();
        tap(&mut app, BACK_KEY);
        let visits = app.world().resource::<MainMenuVisits>();
        assert_eq!(
            (visits.entered, visits.left),
            (1, 0),
            "the main menu was entered once and never left"
        );
    }

    mod saved {
        use std::path::PathBuf;
        use std::sync::atomic::{AtomicUsize, Ordering};

        use super::*;
        use crate::difficulty::Difficulty;
        use crate::modes::GameMode;
        use crate::save::file::write_world;
        use crate::save::metadata::WorldSettings;
        use crate::storage::{DataFolder, WorldId};
        use crate::worldgen::WorldSeed;

        /// A data folder of the test's own, removed when the test ends.
        struct Scratch(PathBuf);

        impl Drop for Scratch {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        fn scratch() -> (DataFolder, Scratch) {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let folder = std::env::temp_dir().join(format!(
                "wanderlands-worldlist-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&folder);
            (DataFolder::open_folder(folder.clone()), Scratch(folder))
        }

        /// Writes a save named `name` to the file of the world `id`.
        fn save_world(folder: &DataFolder, id: &str, name: &str) -> Option<WorldId> {
            let id = WorldId::parse(id)?;
            let settings = WorldSettings {
                name: name.to_string(),
                seed: WorldSeed::chosen(7),
                time_of_day: 0,
                difficulty: Difficulty::ALL[0],
                game_mode: GameMode::default(),
                player_chunk: IVec2::ZERO,
                player: None,
                inventory: None,
                vitals: None,
            };
            let mut bytes = Vec::new();
            write_world(&mut bytes, &settings, &[]).ok()?;
            std::fs::write(folder.world_file(&id)?, bytes).ok()?;
            // Every world of a test is saved at the same fixed time, so the
            // list orders them by title, whatever the clock says.
            set_saved(folder, id, 1_000_000_000)?;
            Some(id)
        }

        /// Gives the save of `id` the time it was last saved: `seconds`
        /// after the start of 1970.
        fn set_saved(folder: &DataFolder, id: WorldId, seconds: u64) -> Option<()> {
            let time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
            std::fs::File::options()
                .write(true)
                .open(folder.world_file(&id)?)
                .and_then(|file| file.set_modified(time))
                .ok()
        }

        /// The labels of the rows that tell when their world was last
        /// saved, from the top; an empty text for a row that shows none.
        fn saved_labels(app: &mut App) -> Vec<String> {
            let mut containers = app
                .world_mut()
                .query_filtered::<&Children, With<WorldRows>>();
            let row_entities: Vec<Entity> = containers
                .iter(app.world())
                .flat_map(|children| children.iter())
                .collect();
            let world = app.world();
            row_entities
                .into_iter()
                .map(|row| {
                    world
                        .get::<Children>(row)
                        .into_iter()
                        .flatten()
                        .filter(|child| world.get::<LastSavedLabel>(**child).is_some())
                        .find_map(|child| {
                            let shown = world
                                .get::<Node>(*child)
                                .is_some_and(|node| node.display != Display::None);
                            let text = world.get::<Text>(*child)?;
                            Some(if shown { text.0.clone() } else { String::new() })
                        })
                        .unwrap_or_default()
                })
                .collect()
        }

        fn titles_of_rows(app: &mut App) -> Vec<String> {
            rows(app).into_iter().map(|(title, _)| title).collect()
        }

        #[test]
        fn the_most_recently_saved_world_is_listed_first() {
            let (folder, _guard) = scratch();
            // Saved in the opposite order of their titles.
            let times = [("aaaaaaaa", "Alpha", 100), ("bbbbbbbb", "Beta", 300)];
            for (id, name, seconds) in times {
                let saved = save_world(&folder, id, name)
                    .and_then(|id| set_saved(&folder, id, 1_000_000_000 + seconds));
                assert!(saved.is_some(), "{name} is saved");
            }
            let middle = save_world(&folder, "cccccccc", "Gamma")
                .and_then(|id| set_saved(&folder, id, 1_000_000_200));
            assert!(middle.is_some(), "Gamma is saved");
            let mut app = app_with_folder(&folder);
            assert_eq!(titles_of_rows(&mut app), ["Beta", "Gamma", "Alpha"]);
        }

        #[test]
        fn a_world_saved_again_moves_to_the_top_of_the_list() {
            let (folder, _guard) = scratch();
            let older = save_world(&folder, "aaaaaaaa", "Older");
            let newer = save_world(&folder, "bbbbbbbb", "Newer")
                .and_then(|id| set_saved(&folder, id, 1_000_000_100).map(|()| id));
            assert!(older.is_some() && newer.is_some(), "saves written");
            assert_eq!(
                titles_of_rows(&mut app_with_folder(&folder)),
                ["Newer", "Older"]
            );
            // The older world is saved again, the way the game writes a
            // save; the file system stamps it with the time of that save,
            // long after the fixed times above.
            let file = older.and_then(|id| folder.world_file(&id));
            let bytes = file.as_ref().and_then(|file| std::fs::read(file).ok());
            let written = file.zip(bytes).map(|(file, bytes)| {
                crate::storage::write_replacing(&file, |out| out.write_all(&bytes))
            });
            assert!(matches!(written, Some(Ok(()))), "saved again");
            assert_eq!(
                titles_of_rows(&mut app_with_folder(&folder)),
                ["Older", "Newer"]
            );
        }

        #[test]
        fn each_row_shows_the_date_and_time_of_its_last_save() {
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aaaaaaaa", "Green Hills");
            assert!(id.is_some(), "saved");
            let mut app = app_with_folder(&folder);
            let labels = saved_labels(&mut app);
            assert_eq!(labels.len(), 1, "one row: {labels:?}");
            let local = chrono::DateTime::<chrono::Local>::from(
                SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000),
            );
            // specification/MENUS.md, The world list: "Last saved", the
            // date as year-month-day and the 24-hour time without seconds,
            // in the player's time zone.
            let date = local.format("%Y-%m-%d").to_string();
            let time = local.format("%H:%M").to_string();
            assert_eq!(labels, [format!("Last saved: {date} {time}")]);
        }

        fn app_with_folder(folder: &DataFolder) -> App {
            let mut app = App::new();
            app.insert_resource(folder.clone());
            app.add_plugins((MinimalPlugins, StatesPlugin))
                .init_resource::<ButtonInput<KeyCode>>()
                .init_state::<AppState>()
                .add_plugins((MainMenuPlugin, WorldListPlugin));
            app.update();
            activate(&mut app, MenuAction::SavedWorlds);
            app.update();
            app
        }

        fn open_buttons(app: &mut App) -> Vec<WorldId> {
            let mut q = app.world_mut().query::<&WorldListAction>();
            q.iter(app.world())
                .filter_map(|action| match action {
                    WorldListAction::Open(id) => Some(*id),
                    _ => None,
                })
                .collect()
        }

        #[test]
        fn saved_worlds_become_buttons_named_as_the_save_names_them() {
            let (folder, _guard) = scratch();
            let first = save_world(&folder, "aaaaaaaa", "Green Hills");
            let second = save_world(&folder, "bbbbbbbb", "Sandbox");
            assert!(first.is_some() && second.is_some(), "saves written");
            let mut app = app_with_folder(&folder);
            let mut shown = open_buttons(&mut app);
            shown.sort_by_key(|id| id.to_string());
            assert_eq!(
                shown,
                [first, second].into_iter().flatten().collect::<Vec<_>>()
            );
            let texts = texts_in_submenus(&mut app);
            assert!(texts.iter().any(|t| t == "Green Hills"), "{texts:?}");
            assert!(texts.iter().any(|t| t == "Sandbox"), "{texts:?}");
            // A named world shows its id too, below its name.
            assert!(texts.iter().any(|t| t == "aaaaaaaa"), "{texts:?}");
            assert!(back_button(&mut app).is_some(), "Back is still there");
        }

        /// The title and the subtitle each row shows, from the top. A row
        /// without a subtitle has `None`.
        fn rows(app: &mut App) -> Vec<(String, Option<String>)> {
            let mut containers = app
                .world_mut()
                .query_filtered::<&Children, With<WorldRows>>();
            let row_entities: Vec<Entity> = containers
                .iter(app.world())
                .flat_map(|children| children.iter())
                .collect();
            row_entities
                .into_iter()
                .map(|row| {
                    let mut title = None;
                    let mut subtitle = None;
                    let mut stack = vec![row];
                    let mut seen_button = false;
                    while let Some(entity) = stack.pop() {
                        let world = app.world();
                        if entity != row && world.get::<WorldListAction>(entity).is_some() {
                            seen_button = true;
                            continue;
                        }
                        if let Some(text) = world.get::<Text>(entity) {
                            let shown = world
                                .get::<Node>(entity)
                                .is_none_or(|node| node.display != Display::None);
                            if world.get::<RowSubtitle>(entity).is_some() {
                                subtitle = shown.then(|| text.0.clone());
                            } else if title.is_none() {
                                title = Some(text.0.clone());
                            }
                        }
                        if let Some(children) = world.get::<Children>(entity) {
                            stack.extend(children.iter().rev());
                        }
                    }
                    assert!(seen_button, "every row has buttons");
                    (title.unwrap_or_default(), subtitle)
                })
                .collect()
        }

        fn files(folder: &DataFolder) -> Vec<String> {
            let mut names: Vec<String> = folder
                .worlds_folder()
                .and_then(|worlds| std::fs::read_dir(worlds).ok())
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }

        /// Types `text`, one key press for each character.
        fn type_text(app: &mut App, text: &str) {
            for character in text.chars() {
                press_key(
                    app,
                    Key::Character(character.to_string().into()),
                    Some(character.to_string()),
                );
            }
        }

        fn press_key(app: &mut App, logical_key: Key, text: Option<String>) {
            app.world_mut().write_message(KeyboardInput {
                key_code: KeyCode::F35,
                logical_key,
                state: ButtonState::Pressed,
                text: text.map(Into::into),
                repeat: false,
                window: Entity::PLACEHOLDER,
            });
            app.update();
        }

        /// Empties the name field, one Backspace for each character.
        fn clear_field(app: &mut App) {
            for _ in 0..=MAX_WORLD_NAME_CHARS {
                press_key(app, Key::Backspace, None);
            }
        }

        fn typed(app: &App) -> Option<String> {
            match &app.world().resource::<WorldList>().mode {
                RowMode::Renaming { typed, .. } => Some(typed.clone()),
                _ => None,
            }
        }

        fn selection(app: &App) -> WorldListAction {
            app.world().resource::<WorldList>().selection
        }

        #[test]
        fn edit_opens_a_field_that_holds_the_name_the_world_has() {
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aaaaaaaa", "Green Hills");
            let mut app = app_with_folder(&folder);
            let Some(id) = id else { return };
            activate(&mut app, WorldListAction::Edit(id));
            assert_eq!(typed(&app).as_deref(), Some("Green Hills"));
            let texts = texts_in_submenus(&mut app);
            for wanted in [SAVE_NAME_LABEL, CANCEL_LABEL] {
                assert!(texts.iter().any(|t| t == wanted), "{wanted}: {texts:?}");
            }
            assert!(
                texts.iter().any(|t| t.starts_with("Green Hills")),
                "the field shows the name: {texts:?}"
            );
        }

        #[test]
        fn renaming_in_the_list_changes_the_title_and_keeps_the_id_below_it() {
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aB3dE9xK", "aB3dE9xK");
            let mut app = app_with_folder(&folder);
            let Some(id) = id else { return };
            assert_eq!(rows(&mut app), vec![("aB3dE9xK".to_owned(), None)]);
            activate(&mut app, WorldListAction::Edit(id));
            clear_field(&mut app);
            type_text(&mut app, "Zoë's world: #2");
            activate(&mut app, WorldListAction::SaveName);
            app.update();
            assert_eq!(
                rows(&mut app),
                vec![("Zoë's world: #2".to_owned(), Some("aB3dE9xK".to_owned()))]
            );
            assert_eq!(files(&folder), vec!["aB3dE9xK.wlworld".to_owned()]);
        }

        #[test]
        fn a_renamed_world_is_shown_with_its_new_name_after_the_list_is_opened_again() {
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aB3dE9xK", "Old name");
            let Some(id) = id else { return };
            {
                let mut app = app_with_folder(&folder);
                activate(&mut app, WorldListAction::Edit(id));
                clear_field(&mut app);
                type_text(&mut app, "New name");
                // Enter presses Save, which is selected.
                tap(&mut app, KeyCode::Enter);
            }
            // A new start of the game reads the name from the save.
            let mut app = app_with_folder(&folder);
            assert_eq!(
                rows(&mut app),
                vec![("New name".to_owned(), Some("aB3dE9xK".to_owned()))]
            );
            assert_eq!(files(&folder), vec!["aB3dE9xK.wlworld".to_owned()]);
        }

        #[test]
        fn an_empty_name_is_refused_and_the_field_stays_open() {
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aaaaaaaa", "Kept");
            let mut app = app_with_folder(&folder);
            let Some(id) = id else { return };
            activate(&mut app, WorldListAction::Edit(id));
            clear_field(&mut app);
            type_text(&mut app, "   ");
            activate(&mut app, WorldListAction::SaveName);
            app.update();
            assert!(typed(&app).is_some(), "still renaming");
            assert!(
                app.world().resource::<WorldList>().problem.is_some(),
                "the list says why"
            );
            let stored = open_saved_world(&folder, id)
                .ok()
                .map(|world| world.metadata().settings.name.clone());
            assert_eq!(stored.as_deref(), Some("Kept"));
        }

        #[test]
        fn the_name_field_shows_its_hint_only_while_it_is_empty() {
            // specification/INTERFACE.md, Controls and their states, Text
            // field: empty, it shows a hint.
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aaaaaaaa", "Kept");
            let mut app = app_with_folder(&folder);
            let Some(id) = id else { return };
            activate(&mut app, WorldListAction::Edit(id));
            let hints = |app: &mut App| -> Vec<bool> {
                app.update();
                let mut hints = app.world_mut().query_filtered::<&Node, With<FieldHint>>();
                hints
                    .iter(app.world())
                    .map(|node| node.display != Display::None)
                    .collect()
            };
            assert_eq!(hints(&mut app), vec![false], "the field holds a name");
            clear_field(&mut app);
            assert_eq!(hints(&mut app), vec![true], "the field is empty");
            type_text(&mut app, "N");
            assert_eq!(hints(&mut app), vec![false], "typed again");
        }

        #[test]
        fn a_name_cannot_be_typed_longer_than_the_limit() {
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aaaaaaaa", "Kept");
            let mut app = app_with_folder(&folder);
            let Some(id) = id else { return };
            activate(&mut app, WorldListAction::Edit(id));
            clear_field(&mut app);
            type_text(&mut app, &"é".repeat(MAX_WORLD_NAME_CHARS + 5));
            assert_eq!(
                typed(&app).map(|typed| typed.chars().count()),
                Some(MAX_WORLD_NAME_CHARS)
            );
        }

        #[test]
        fn cancel_and_the_back_key_stop_renaming_and_keep_the_name() {
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aaaaaaaa", "Kept");
            let mut app = app_with_folder(&folder);
            let Some(id) = id else { return };
            for leave in [0, 1] {
                activate(&mut app, WorldListAction::Edit(id));
                clear_field(&mut app);
                type_text(&mut app, "Thrown away");
                if leave == 0 {
                    activate(&mut app, WorldListAction::CancelEdit);
                } else {
                    tap(&mut app, BACK_KEY);
                }
                app.update();
                assert_eq!(typed(&app), None);
                assert_eq!(
                    screen(&app),
                    Some(MenuScreen::WorldList),
                    "the back key leaves the field first, not the list"
                );
                assert_eq!(
                    rows(&mut app),
                    vec![("Kept".to_owned(), Some("aaaaaaaa".to_owned()))]
                );
            }
        }

        #[test]
        fn while_renaming_the_keys_type_and_do_not_move_the_selection() {
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aaaaaaaa", "A");
            let mut app = app_with_folder(&folder);
            let Some(id) = id else { return };
            activate(&mut app, WorldListAction::Edit(id));
            assert_eq!(selection(&app), WorldListAction::SaveName);
            tap(&mut app, KeyCode::ArrowDown);
            tap(&mut app, KeyCode::Space);
            assert_eq!(selection(&app), WorldListAction::SaveName);
            assert!(typed(&app).is_some(), "Space does not press Save");
        }

        #[test]
        fn delete_asks_first_and_the_file_is_still_there() {
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aaaaaaaa", "Green Hills");
            let mut app = app_with_folder(&folder);
            let Some(id) = id else { return };
            activate(&mut app, WorldListAction::Delete(id));
            app.update();
            assert_eq!(files(&folder), vec!["aaaaaaaa.wlworld".to_owned()]);
            let texts = texts_in_submenus(&mut app);
            assert!(
                texts.contains(&delete_question("Green Hills")),
                "the row asks: {texts:?}"
            );
            assert_eq!(
                selection(&app),
                WorldListAction::CancelDelete,
                "a key held down keeps the world"
            );
        }

        #[test]
        fn confirming_deletes_the_file_and_takes_the_row_away() {
            let (folder, _guard) = scratch();
            let gone = save_world(&folder, "aaaaaaaa", "Gone");
            let kept = save_world(&folder, "bbbbbbbb", "Kept");
            let mut app = app_with_folder(&folder);
            let (Some(gone), Some(kept)) = (gone, kept) else {
                return;
            };
            activate(&mut app, WorldListAction::Delete(gone));
            activate(&mut app, WorldListAction::ConfirmDelete);
            app.update();
            assert_eq!(files(&folder), vec!["bbbbbbbb.wlworld".to_owned()]);
            assert_eq!(open_buttons(&mut app), vec![kept]);
            assert_eq!(
                rows(&mut app),
                vec![("Kept".to_owned(), Some("bbbbbbbb".to_owned()))]
            );
        }

        #[test]
        fn cancel_enter_and_the_back_key_keep_the_world() {
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aaaaaaaa", "Kept");
            let mut app = app_with_folder(&folder);
            let Some(id) = id else { return };
            for leave in 0..3 {
                activate(&mut app, WorldListAction::Delete(id));
                match leave {
                    0 => activate(&mut app, WorldListAction::CancelDelete),
                    // Cancel is selected when the row asks.
                    1 => tap(&mut app, KeyCode::Enter),
                    _ => tap(&mut app, BACK_KEY),
                }
                app.update();
                assert_eq!(files(&folder), vec!["aaaaaaaa.wlworld".to_owned()]);
                assert_eq!(open_buttons(&mut app), vec![id]);
                assert_eq!(screen(&app), Some(MenuScreen::WorldList));
            }
        }

        #[test]
        fn while_a_row_asks_no_other_button_can_be_pressed() {
            let (folder, _guard) = scratch();
            let asked = save_world(&folder, "aaaaaaaa", "Asked");
            let other = save_world(&folder, "bbbbbbbb", "Other");
            let mut app = app_with_folder(&folder);
            let (Some(asked), Some(other)) = (asked, other) else {
                return;
            };
            activate(&mut app, WorldListAction::Delete(asked));
            activate(&mut app, WorldListAction::Open(other));
            activate(&mut app, WorldListAction::Back);
            app.update();
            assert_eq!(state(&app), AppState::MainMenu, "no world was opened");
            assert_eq!(screen(&app), Some(MenuScreen::WorldList));
            assert_eq!(
                app.world().resource::<WorldList>().mode,
                RowMode::Deleting { id: asked }
            );
        }

        #[test]
        fn the_keys_move_from_row_to_row_and_along_a_row() {
            let (folder, _guard) = scratch();
            let first = save_world(&folder, "aaaaaaaa", "First");
            let second = save_world(&folder, "bbbbbbbb", "Second");
            let mut app = app_with_folder(&folder);
            let (Some(first), Some(second)) = (first, second) else {
                return;
            };
            assert_eq!(selection(&app), WorldListAction::Open(first));
            tap(&mut app, KeyCode::ArrowRight);
            assert_eq!(selection(&app), WorldListAction::Edit(first));
            tap(&mut app, KeyCode::ArrowDown);
            assert_eq!(selection(&app), WorldListAction::Edit(second));
            tap(&mut app, KeyCode::ArrowRight);
            assert_eq!(selection(&app), WorldListAction::Delete(second));
            tap(&mut app, KeyCode::ArrowDown);
            assert_eq!(selection(&app), WorldListAction::Back);
            tap(&mut app, KeyCode::ArrowDown);
            assert_eq!(selection(&app), WorldListAction::Open(first), "round");
        }

        #[test]
        fn a_missing_worlds_folder_or_data_folder_gives_no_world_buttons() {
            let (folder, guard) = scratch();
            let _ = std::fs::remove_dir_all(guard.0.join("worlds"));
            let mut app = app_with_folder(&folder);
            assert!(open_buttons(&mut app).is_empty());
            let mut app = menu_app();
            activate(&mut app, MenuAction::SavedWorlds);
            app.update();
            assert!(open_buttons(&mut app).is_empty());
        }

        #[test]
        fn a_damaged_save_is_left_out_without_a_panic() {
            let (folder, _guard) = scratch();
            let good = save_world(&folder, "aaaaaaaa", "Good");
            let bad = WorldId::parse("bbbbbbbb").and_then(|id| folder.world_file(&id));
            assert!(bad.is_some_and(|f| std::fs::write(f, b"not a save").is_ok()));
            let mut app = app_with_folder(&folder);
            assert_eq!(open_buttons(&mut app), good.into_iter().collect::<Vec<_>>());
        }

        #[test]
        fn pressing_a_world_opens_it_with_the_name_the_save_stores() {
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aaaaaaaa", "Green Hills");
            let mut app = app_with_folder(&folder);
            let wanted = id.map(WorldListAction::Open);
            assert!(wanted.is_some());
            if let Some(wanted) = wanted {
                activate(&mut app, wanted);
            }
            app.update();
            assert_eq!(state(&app), AppState::InGame);
            let open = app.world().get_resource::<crate::save::OpenWorld>();
            assert_eq!(
                open.map(|o| (o.id, o.name.as_str())),
                Some((id, "Green Hills"))
            );
        }

        #[test]
        fn enter_opens_the_world_the_keys_moved_to() {
            let (folder, _guard) = scratch();
            let first = save_world(&folder, "aaaaaaaa", "First");
            let second = save_world(&folder, "bbbbbbbb", "Second");
            let mut app = app_with_folder(&folder);
            assert!(first.is_some());
            tap(&mut app, KeyCode::ArrowDown);
            assert_eq!(second.map(WorldListAction::Open), Some(selection(&app)));
            tap(&mut app, KeyCode::Enter);
            app.update();
            assert_eq!(state(&app), AppState::InGame);
            let open = app.world().get_resource::<crate::save::OpenWorld>();
            assert_eq!(open.map(|o| o.id), Some(second));
        }
    }
}

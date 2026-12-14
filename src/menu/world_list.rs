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
//! its title. The seed, the version and **New world** are not here yet.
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

use crate::save::{
    MAX_WORLD_NAME_CHARS, checked_world_name, delete_saved_world, open_saved_world,
    rename_saved_world,
};
use crate::storage::{DataFolder, WorldId};

use super::buttons::{MenuButton, row_button};
use super::main_menu::{MenuScreen, SAVED_WORLDS_LABEL, button_colour, menu_button};
use super::submenu::{
    BACK_KEY, BACK_LABEL, SubmenuHint, submenu_footer, submenu_header, submenu_screen,
};
use crate::text::font::interface_text;
use crate::theme::{
    ACCENT_EDGE, BACKGROUND, CONTENT_WIDTH, DANGER, DANGER_FILL, EDGE_WIDTH, ROW_HEIGHT,
    SPACE_BUTTONS, SPACE_INSIDE, SPACE_SMALL, SPACE_TINY, SURFACE, TEXT_MUTED, TEXT_QUIET, corners,
    framed,
};

/// The labels of the buttons of a row.
pub const EDIT_LABEL: &str = "Edit";
pub const DELETE_LABEL: &str = "Delete";
pub const SAVE_NAME_LABEL: &str = "Save";
pub const CANCEL_LABEL: &str = "Cancel";
/// The line under the question of a row that asks before deleting.
pub const DELETE_WARNING: &str = "The world cannot be brought back.";
/// What the list shows when there is no saved world.
pub const NO_WORLDS_TEXT: &str = "No saved worlds yet.";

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
/// sorted by the title the list shows. A save that cannot be read is left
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
            }),
            Err(error) => {
                warn!("the saved world {id} is not listed: {error}");
                None
            }
        })
        .collect();
    worlds.sort_by(|a, b| {
        (a.titles().0)
            .cmp(&b.titles().0)
            .then_with(|| a.id.as_str().cmp(b.id.as_str()))
    });
    worlds
}

/// The list of rows, which scrolls when the worlds do not fit, and the
/// layout count its rows were made at.
#[derive(Component, Debug)]
struct WorldRows {
    shown: Option<u64>,
}

/// The text of the field that holds the name being typed.
#[derive(Component)]
struct NameFieldText;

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
        .spawn((
            DespawnOnExit(MenuScreen::WorldList),
            submenu_screen(),
            children![submenu_header(
                SAVED_WORLDS_LABEL,
                &world_count_text(list.worlds.len())
            )],
        ))
        .with_children(|screen| {
            rows = screen
                .spawn((
                    WorldRows { shown: None },
                    ScrollPosition::default(),
                    Node {
                        width: px(CONTENT_WIDTH),
                        max_height: percent(LIST_HEIGHT_PERCENT),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(ROW_GAP),
                        overflow: Overflow::scroll_y(),
                        ..default()
                    },
                ))
                .id();
            screen.spawn(submenu_footer(menu_button(
                WorldListAction::Back,
                BACK_LABEL,
            )));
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
        border_radius: corners(),
        ..default()
    }
}

/// A title with a smaller line below it, or the title alone. They take the
/// room the row's buttons leave and are cut off at its end.
fn titles(title: String, subtitle: Option<String>, subtitle_colour: Color) -> impl Bundle + use<> {
    let line = |text: String, size: f32, colour: Color, shown: bool| {
        (
            Text::new(text),
            interface_text(size),
            TextColor(colour),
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
            line(title, 2.0, crate::theme::TEXT, true),
            (
                RowSubtitle,
                line(
                    subtitle.clone().unwrap_or_default(),
                    1.0,
                    subtitle_colour,
                    subtitle.is_some()
                )
            ),
        ],
    )
}

/// The smaller line below the title of a row.
#[derive(Component)]
pub struct RowSubtitle;

/// The row of a world: pressing it opens the world, and its two buttons
/// rename and delete it.
fn world_row(world: &ListedWorld) -> impl Bundle + use<> {
    let (title, subtitle) = world.titles();
    (
        WorldListAction::Open(world.id),
        MenuButton,
        Button,
        Hovered::default(),
        row_node(),
        framed(),
        BackgroundColor(SURFACE),
        children![
            titles(title, subtitle, TEXT_QUIET),
            row_button(WorldListAction::Edit(world.id), EDIT_LABEL),
            row_button(WorldListAction::Delete(world.id), DELETE_LABEL),
        ],
    )
}

/// The text the name field shows for what was typed: the name and a mark
/// where the next character goes.
fn field_text(typed: &str) -> String {
    format!("{typed}_")
}

/// The row of a world that is being renamed: a field with the typed name,
/// **Save** and **Cancel**.
fn renaming_row(typed: &str) -> impl Bundle + use<> {
    (
        row_node(),
        BorderColor::all(ACCENT_EDGE),
        BackgroundColor(SURFACE),
        children![
            (
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_width: px(0),
                    height: px(crate::theme::BUTTON_HEIGHT),
                    align_items: AlignItems::Center,
                    padding: UiRect::left(px(SPACE_BUTTONS)),
                    border: UiRect::all(px(EDGE_WIDTH)),
                    border_radius: corners(),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BorderColor::all(ACCENT_EDGE),
                BackgroundColor(BACKGROUND),
                children![(
                    NameFieldText,
                    Text::new(field_text(typed)),
                    interface_text(2.0),
                    TextLayout::no_wrap(),
                )],
            ),
            row_button(WorldListAction::SaveName, SAVE_NAME_LABEL),
            row_button(WorldListAction::CancelEdit, CANCEL_LABEL),
        ],
    )
}

/// The row of a world that asks before it is deleted.
fn deleting_row(title: &str) -> impl Bundle + use<> {
    (
        row_node(),
        BorderColor::all(DANGER),
        BackgroundColor(SURFACE),
        children![
            titles(
                delete_question(title),
                Some(DELETE_WARNING.to_owned()),
                TEXT_QUIET
            ),
            row_button(WorldListAction::ConfirmDelete, DELETE_LABEL),
            row_button(WorldListAction::CancelDelete, CANCEL_LABEL),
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
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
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
    let confirm = if renaming {
        keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter])
    } else {
        keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space])
    };
    if confirm {
        let selected = buttons
            .iter()
            .find(|(_, action)| **action == list.selection)
            .map(|(entity, _)| entity);
        if let Some(entity) = selected {
            commands.trigger(Activate { entity });
        }
    }
}

/// The selected button has the strongest colour; hovering and pressing a
/// button give visible feedback, as on the main menu.
fn show_button_state(
    list: Res<WorldList>,
    mut buttons: Query<(
        &WorldListAction,
        &Hovered,
        Has<Pressed>,
        &mut BackgroundColor,
    )>,
) {
    for (action, hovered, pressed, mut colour) in &mut buttons {
        let selected = list.selection == *action;
        let wanted = button_colour(selected, hovered.get(), pressed);
        // The button that deletes is red while it waits, so it cannot be
        // taken for the one that keeps the world.
        let waits = !selected && !hovered.get() && !pressed;
        let wanted = if waits && *action == WorldListAction::ConfirmDelete {
            DANGER_FILL
        } else {
            wanted
        };
        colour.set_if_neq(BackgroundColor(wanted));
    }
}

/// The line under the list's name: how many worlds there are, or in red
/// why the last rename or delete did not happen.
fn show_status(
    list: Res<WorldList>,
    mut hints: Query<(&mut Text, &mut TextColor), With<SubmenuHint>>,
) {
    let (wanted, colour) = match &list.problem {
        Some(problem) => (problem.clone(), DANGER),
        None => (world_count_text(list.worlds.len()), TEXT_MUTED),
    };
    for (mut text, mut shown) in &mut hints {
        if text.0 != wanted {
            text.0.clone_from(&wanted);
        }
        if shown.0 != colour {
            shown.0 = colour;
        }
    }
}

/// The name field shows what was typed so far.
fn show_typed_name(list: Res<WorldList>, mut fields: Query<&mut Text, With<NameFieldText>>) {
    let RowMode::Renaming { typed, .. } = &list.mode else {
        return;
    };
    let wanted = field_text(typed);
    for mut text in &mut fields {
        if text.0 != wanted {
            text.0.clone_from(&wanted);
        }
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
            let Some(folder) = folder else {
                return;
            };
            match open_saved_world(&folder, id) {
                Ok(opening) => {
                    if let Some(notice) = opening.notice() {
                        // The question to the player has no screen yet, so
                        // the world stays closed, as if answered no.
                        warn!("the saved world {id} is not opened: {notice:?}");
                    } else {
                        commands.queue(move |world: &mut World| opening.enter(world));
                    }
                }
                Err(error) => warn!("the saved world {id} cannot be opened: {error}"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use bevy::ecs::message::Messages;
    use bevy::state::app::StatesPlugin;
    use bevy::ui_widgets::Activate;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use crate::app_state::AppState;
    use crate::menu::main_menu::{
        MainMenuPlugin, MenuAction, MenuColumn, MenuScreen, MenuSelection, SAVED_WORLDS_LABEL,
    };
    use crate::menu::submenu::{BACK_KEY, BACK_LABEL, Submenu};

    /// How often the main menu was entered and left: the example world is
    /// made when it is entered and taken away when it is left.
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
    fn a_list_that_fits_its_view_does_not_scroll() {
        assert_eq!(scroll_offset(0.0, -3.0 * STEP, None, 2, 10.0 * STEP), 0.0);
        assert_eq!(scroll_offset(0.0, 0.0, Some(1), 2, 10.0 * STEP), 0.0);
        assert_eq!(scroll_offset(0.0, -STEP, None, 0, 10.0 * STEP), 0.0);
    }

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

    #[test]
    fn a_row_above_the_view_scrolls_down_until_its_head_shows() {
        let view = 3.0 * STEP;
        assert_eq!(
            scroll_offset(6.0 * STEP, 0.0, Some(2), 10, view),
            2.0 * STEP
        );
        assert_eq!(scroll_offset(6.0 * STEP, 0.0, Some(0), 10, view), 0.0);
    }

    #[test]
    fn a_row_already_in_view_does_not_move_the_list() {
        let view = 3.0 * STEP;
        assert_eq!(scroll_offset(STEP, 0.0, Some(2), 10, view), STEP);
        assert_eq!(scroll_offset(STEP, 0.0, Some(1), 10, view), STEP);
    }

    #[test]
    fn the_last_row_scrolls_into_view_without_going_past_the_end() {
        let view = 3.0 * STEP;
        let furthest = 10.0 * STEP - ROW_GAP - view;
        assert_eq!(scroll_offset(0.0, 0.0, Some(9), 10, view), furthest);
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
    fn the_selection_wraps_round_at_both_ends_of_the_list() {
        let mut list = list_of(3);
        let ids: Vec<WorldId> = list.worlds.iter().map(|w| w.id).collect();
        assert_eq!(ids.len(), 3);
        list.move_selection(-1, 0);
        assert_eq!(list.selection, WorldListAction::Back, "up from the top");
        list.move_selection(1, 0);
        assert_eq!(
            list.selection,
            WorldListAction::Open(ids[0]),
            "down from Back"
        );
        list.move_selection(0, -1);
        assert_eq!(
            list.selection,
            WorldListAction::Delete(ids[0]),
            "left wraps"
        );
        list.move_selection(0, 1);
        assert_eq!(list.selection, WorldListAction::Open(ids[0]), "right wraps");
    }

    #[test]
    fn moving_down_keeps_the_column_and_back_takes_the_first() {
        let mut list = list_of(2);
        let ids: Vec<WorldId> = list.worlds.iter().map(|w| w.id).collect();
        assert_eq!(ids.len(), 2);
        list.move_selection(0, 2);
        list.move_selection(1, 0);
        assert_eq!(list.selection, WorldListAction::Delete(ids[1]));
        assert_eq!(list.selected_row(), Some(1));
        list.move_selection(1, 0);
        assert_eq!(list.selection, WorldListAction::Back);
        assert_eq!(list.selected_row(), None, "Back is not in the list");
    }

    #[test]
    fn an_empty_list_keeps_back_selected() {
        let mut list = list_of(0);
        list.move_selection(1, 0);
        list.move_selection(0, 1);
        assert_eq!(list.selection, WorldListAction::Back);
    }

    #[test]
    fn saved_worlds_opens_the_world_list() {
        let mut app = app_with_the_world_list_open();
        assert_eq!(submenus(&mut app), 1, "one submenu is shown");
    }

    #[test]
    fn the_world_list_covers_the_whole_screen_with_a_solid_background() {
        // `specification/MENUS.md`, Submenus: nothing of the example world
        // shows through it.
        let mut app = app_with_the_world_list_open();
        let mut roots = app
            .world_mut()
            .query_filtered::<(&Node, &BackgroundColor, &GlobalZIndex), With<Submenu>>();
        let found: Vec<(Node, BackgroundColor, GlobalZIndex)> = roots
            .iter(app.world())
            .map(|(node, colour, z)| (node.clone(), *colour, *z))
            .collect();
        assert_eq!(found.len(), 1, "one submenu with a background");
        let (node, colour, z) = &found[0];
        assert_eq!(node.position_type, PositionType::Absolute);
        assert_eq!(
            (node.width, node.height),
            (percent(100), percent(100)),
            "it covers the whole screen"
        );
        assert_eq!(colour.0.alpha(), 1.0, "nothing shows through it");
        assert!(z.0 > 0, "it is drawn over the main menu's column");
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
    fn enter_in_the_world_list_presses_back() {
        // With no saved world, Back is the list's only button, so it is
        // selected.
        let mut app = app_with_the_world_list_open();
        tap(&mut app, KeyCode::Enter);
        assert_eq!(screen(&app), Some(MenuScreen::Column));
    }

    #[test]
    fn going_back_returns_to_the_button_the_submenu_came_from() {
        let mut app = app_with_the_world_list_open();
        tap(&mut app, BACK_KEY);
        assert_eq!(
            app.world().resource::<MenuSelection>().action,
            MenuAction::SavedWorlds
        );
    }

    #[test]
    fn the_column_waits_behind_the_world_list() {
        let mut app = app_with_the_world_list_open();
        let mut columns = app.world_mut().query_filtered::<Entity, With<MenuColumn>>();
        let before: Vec<Entity> = columns.iter(app.world()).collect();
        tap(&mut app, BACK_KEY);
        let after: Vec<Entity> = columns.iter(app.world()).collect();
        assert_eq!(before.len(), 1, "the column stays while the list is open");
        assert_eq!(before, after, "the same column, not a new one");
    }

    #[test]
    fn a_submenu_does_not_restart_the_example_world() {
        // `specification/MENUS.md`, Submenus: the example world keeps
        // running behind the menu until play starts. It is made when the
        // main menu is entered and taken away when it is left.
        let mut app = app_with_the_world_list_open();
        tap(&mut app, BACK_KEY);
        let visits = app.world().resource::<MainMenuVisits>();
        assert_eq!(
            (visits.entered, visits.left),
            (1, 0),
            "the main menu was entered once and never left"
        );
    }

    #[test]
    fn a_submenu_does_not_stop_the_example_world() {
        // The example world moves with time (`specification/MENUS.md`).
        let app = app_with_the_world_list_open();
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
    }

    #[cfg(not(target_arch = "wasm32"))]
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
        use bevy::ecs::query::QueryState;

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
            };
            let mut bytes = Vec::new();
            write_world(&mut bytes, &settings, &[]).ok()?;
            std::fs::write(folder.world_file(&id)?, bytes).ok()?;
            Some(id)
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
        fn a_named_world_shows_its_name_as_the_title_and_its_id_below_it() {
            let (folder, _guard) = scratch();
            assert!(save_world(&folder, "aB3dE9xK", "Green Hills").is_some());
            let mut app = app_with_folder(&folder);
            assert_eq!(
                rows(&mut app),
                vec![("Green Hills".to_owned(), Some("aB3dE9xK".to_owned()))]
            );
        }

        #[test]
        fn the_id_below_the_name_is_in_a_smaller_font_than_the_name() {
            let (folder, _guard) = scratch();
            assert!(save_world(&folder, "aB3dE9xK", "Green Hills").is_some());
            let mut app = app_with_folder(&folder);
            let mut texts = app.world_mut().query::<(&Text, &TextFont)>();
            let size = |app: &App, texts: &mut QueryState<(&Text, &TextFont)>, wanted: &str| {
                texts
                    .iter(app.world())
                    .find(|(text, _)| text.0 == wanted)
                    .and_then(|(_, font)| match font.font_size {
                        FontSize::Px(size) => Some(size),
                        _ => None,
                    })
            };
            let name = size(&app, &mut texts, "Green Hills");
            let id = size(&app, &mut texts, "aB3dE9xK");
            assert!(name.is_some() && id.is_some(), "both are shown");
            assert!(id < name, "id {id:?}, name {name:?}");
        }

        #[test]
        fn a_world_that_was_never_named_shows_its_id_as_the_title_and_nothing_below() {
            // A new world's name is its id until the player names it. A
            // save with no name at all is shown the same way.
            let (folder, _guard) = scratch();
            assert!(save_world(&folder, "aB3dE9xK", "aB3dE9xK").is_some());
            assert!(save_world(&folder, "bbbbbbbb", "  ").is_some());
            let mut app = app_with_folder(&folder);
            assert_eq!(
                rows(&mut app),
                vec![("aB3dE9xK".to_owned(), None), ("bbbbbbbb".to_owned(), None)]
            );
        }

        #[test]
        fn every_world_row_has_an_edit_and_a_delete_button() {
            let (folder, _guard) = scratch();
            let first = save_world(&folder, "aaaaaaaa", "First");
            let second = save_world(&folder, "bbbbbbbb", "Second");
            let mut app = app_with_folder(&folder);
            let mut actions = app.world_mut().query::<&WorldListAction>();
            let shown: Vec<WorldListAction> = actions.iter(app.world()).copied().collect();
            for id in [first, second].into_iter().flatten() {
                assert!(shown.contains(&WorldListAction::Edit(id)), "{shown:?}");
                assert!(shown.contains(&WorldListAction::Delete(id)), "{shown:?}");
            }
            let texts = texts_in_submenus(&mut app);
            assert_eq!(texts.iter().filter(|t| *t == EDIT_LABEL).count(), 2);
            assert_eq!(texts.iter().filter(|t| *t == DELETE_LABEL).count(), 2);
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
        fn a_renamed_world_opens_with_its_new_name() {
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aaaaaaaa", "Old name");
            let mut app = app_with_folder(&folder);
            let Some(id) = id else { return };
            activate(&mut app, WorldListAction::Edit(id));
            clear_field(&mut app);
            type_text(&mut app, "New name");
            activate(&mut app, WorldListAction::SaveName);
            app.update();
            activate(&mut app, WorldListAction::Open(id));
            app.update();
            let open = app.world().get_resource::<crate::save::OpenWorld>();
            assert_eq!(
                open.map(|o| (o.id, o.name.as_str())),
                Some((Some(id), "New name"))
            );
        }

        #[test]
        fn the_spaces_around_a_typed_name_are_not_stored() {
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aaaaaaaa", "Old");
            let mut app = app_with_folder(&folder);
            let Some(id) = id else { return };
            activate(&mut app, WorldListAction::Edit(id));
            clear_field(&mut app);
            type_text(&mut app, "  Spaced out  ");
            activate(&mut app, WorldListAction::SaveName);
            app.update();
            assert_eq!(
                rows(&mut app),
                vec![("Spaced out".to_owned(), Some("aaaaaaaa".to_owned()))]
            );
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
        fn the_button_that_deletes_looks_different_from_the_one_that_keeps() {
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aaaaaaaa", "Green Hills");
            let mut app = app_with_folder(&folder);
            let Some(id) = id else { return };
            activate(&mut app, WorldListAction::Delete(id));
            app.update();
            let mut buttons = app
                .world_mut()
                .query::<(&WorldListAction, &BackgroundColor)>();
            let colour = |app: &App,
                          buttons: &mut QueryState<(&WorldListAction, &BackgroundColor)>,
                          wanted: WorldListAction| {
                buttons
                    .iter(app.world())
                    .find(|(action, _)| **action == wanted)
                    .map(|(_, colour)| colour.0)
            };
            let delete = colour(&app, &mut buttons, WorldListAction::ConfirmDelete);
            let cancel = colour(&app, &mut buttons, WorldListAction::CancelDelete);
            assert!(delete.is_some() && cancel.is_some(), "both are shown");
            assert_ne!(delete, cancel);
            assert_ne!(
                delete,
                Some(button_colour(false, false, false)),
                "not the colour of a plain button either"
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
        fn the_keyboard_alone_can_delete_a_world() {
            let (folder, _guard) = scratch();
            assert!(save_world(&folder, "aaaaaaaa", "Gone").is_some());
            let mut app = app_with_folder(&folder);
            tap(&mut app, KeyCode::ArrowRight);
            tap(&mut app, KeyCode::ArrowRight);
            tap(&mut app, KeyCode::Enter);
            assert_eq!(selection(&app), WorldListAction::CancelDelete);
            tap(&mut app, KeyCode::ArrowLeft);
            assert_eq!(selection(&app), WorldListAction::ConfirmDelete);
            tap(&mut app, KeyCode::Enter);
            app.update();
            assert!(files(&folder).is_empty());
            assert!(open_buttons(&mut app).is_empty());
        }

        #[test]
        fn an_empty_worlds_folder_gives_no_world_buttons() {
            let (folder, _guard) = scratch();
            let mut app = app_with_folder(&folder);
            assert!(open_buttons(&mut app).is_empty());
            assert!(back_button(&mut app).is_some(), "Back is still there");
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

        #[test]
        fn tab_reaches_edit_and_delete_of_every_row_and_then_back() {
            let (folder, _guard) = scratch();
            let first = save_world(&folder, "aaaaaaaa", "First");
            let second = save_world(&folder, "bbbbbbbb", "Second");
            let mut app = app_with_folder(&folder);
            let (Some(first), Some(second)) = (first, second) else {
                return;
            };
            let mut visited = vec![selection(&app)];
            for _ in 0..6 {
                tap(&mut app, KeyCode::Tab);
                visited.push(selection(&app));
            }
            assert_eq!(
                visited,
                vec![
                    WorldListAction::Open(first),
                    WorldListAction::Edit(first),
                    WorldListAction::Delete(first),
                    WorldListAction::Open(second),
                    WorldListAction::Edit(second),
                    WorldListAction::Delete(second),
                    WorldListAction::Back,
                ]
            );
        }

        #[test]
        fn moving_with_the_keys_asks_the_list_to_show_the_selected_row() {
            let (folder, _guard) = scratch();
            assert!(save_world(&folder, "aaaaaaaa", "First").is_some());
            assert!(save_world(&folder, "bbbbbbbb", "Second").is_some());
            let mut app = app_with_folder(&folder);
            assert!(!app.world().resource::<WorldList>().reveal);
            tap(&mut app, KeyCode::ArrowDown);
            // No layout runs in the test, so the request waits for one.
            assert!(app.world().resource::<WorldList>().reveal);
        }

        #[test]
        fn the_list_scrolls_inside_its_panel_and_never_grows_past_it() {
            let (folder, _guard) = scratch();
            let mut app = app_with_folder(&folder);
            let mut lists = app
                .world_mut()
                .query_filtered::<(&Node, Has<ScrollPosition>), With<WorldRows>>();
            let found: Vec<(Overflow, Val, bool)> = lists
                .iter(app.world())
                .map(|(node, scrolls)| (node.overflow, node.max_height, scrolls))
                .collect();
            assert_eq!(
                found,
                vec![(Overflow::scroll_y(), percent(LIST_HEIGHT_PERCENT), true)]
            );
        }
    }
}

//! The world list (`specification/MENUS.md`, The world list;
//! `specification/INTERFACE.md`, World list, Rename dialog and Delete
//! confirmation), a submenu of the main menu that **Saved worlds** opens: one row per saved
//! world in the data folder, **New world** and the way back.
//!
//! A row opens its world through the loader of `crate::save`, and so does the
//! **Play** button of the selected row. **Rename** asks for the new name in a
//! dialog over the list. The name is stored in the metadata of the world's
//! save and nowhere else; the save's file keeps the name of the world's id.
//! **Delete** asks in a dialog too, and deletes the save when the player
//! confirms. A world whose mods the player lacks opens only once the player has
//! agreed in a dialog that names them (`specification/PACKS.md`, Worlds).
//!
//! A row shows its world's name, its seed and its version, when it was last
//! saved and its mods. The most recently saved world comes first; a world whose last
//! save is not known says so and comes last.

use bevy::{
    ecs::system::SystemParam,
    input::mouse::MouseWheel,
    picking::hover::Hovered,
    prelude::*,
    ui::Pressed,
    ui_widgets::{Activate, Button},
};

use std::time::SystemTime;

use crate::mods::{Here, MAX_MOD_FILES, lacking};
use crate::save::{
    UsedPack, Version, WorldPacks, checked_world_name, delete_saved_world, fits_world_name,
    last_saved, open_saved_world, rename_saved_world,
};
use crate::storage::{DataFolder, WorldId};

use super::buttons::{
    ButtonKind, ControlState, dialog_button, foot_button, primary_foot_button, round_button,
};
use super::fit::{WINDOW_ROOM, fit_window, full_size};
use super::main_menu::{MenuScreen, NEW_WORLD_LABEL, SAVED_WORLDS_LABEL};
use super::navigation::{pointer_moved, press_selected, press_selected_on_confirm};
use super::new_world::{NAME_LABEL, label_line};
use super::on_screen_keyboard::KeyboardAtOnce;
use super::scrollbar::{SCROLLBAR_ROOM, rows_offset, scrollbar};
use super::submenu::{
    BACK_LABEL, FIRST_ROW, NAME_HEIGHT, ProblemText, panel_foot, panel_head, panel_over,
    problem_text, show_problem, sized_panel, submenu_screen,
};
use super::text_field::{TextField, Typing, add_typing, text_field, type_key};
use crate::assets::lookup::AssetLookup;
use crate::controls::{Action, Controls, wheel_scroll};
use crate::hud::status_bar::status_picture;
use crate::text::font::{interface_text, painted_text};
use crate::theme::{
    CARD_CORNER, CONTENT_WIDTH, EDGE_WIDTH, Fill, PANEL_PADDING, Paint, SPACE_SMALL, TextStyle,
    display_if, visible_if,
};
use crate::worldgen::WorldSeed;

/// The labels of the buttons of the two dialogs and the title of the rename
/// dialog, recorded in `FEATURE-NAMES.md`. The buttons of a row show a picture
/// and no label.
pub const DELETE_LABEL: &str = "Delete";
pub const SAVE_NAME_LABEL: &str = "Save";
pub const CANCEL_LABEL: &str = "Cancel";
pub const KEEP_LABEL: &str = "Keep it";
pub const RENAME_TITLE: &str = "Rename world";
pub const OPEN_ANYWAY_LABEL: &str = "Open anyway";
/// The line under the question of the delete dialog.
pub const DELETE_WARNING: &str = "The world and everything built in it will be gone for good.";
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

/// The question of the dialog before the world titled `title` is deleted.
pub fn delete_question(title: &str) -> String {
    format!("Delete {title}?")
}

/// The line of a row with the seed of its world, to share it, and the game
/// version that last saved it.
pub fn details_text(seed: WorldSeed, version: &Version) -> String {
    format!("Seed {}   \u{b7}   Version {version}", seed.value())
}

/// The part of a row that names the mods of its world.
fn mods_text(packs: &WorldPacks) -> String {
    // More than a row has room for.
    let named = packs.0.iter().take(30);
    let names: Vec<_> = named.map(|pack| shown(&pack.id, 32)).collect();
    if names.is_empty() {
        return String::new();
    }
    format!("\u{b7}   Mods: {}", names.join(", "))
}

/// The first `most` characters of `text` from a save or a server, fit to be shown.
pub(super) fn shown(text: &str, most: usize) -> String {
    let text = text.chars().take(most);
    text.map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// What the dialog says of the mods the player lacks before a world opens.
fn lacking_text(mods: &[(UsedPack, Here)]) -> String {
    let mut text = "Your mods are not those the world was last saved with.".to_owned();
    if mods.iter().any(|(_, here)| *here == Here::Missing) {
        text += " What a missing mod added cannot be used until the mod is back.";
    }
    // A damaged save can list more mods than a world can have.
    let named = &mods[..mods.len().min(MAX_MOD_FILES)];
    for (here, what) in [(Here::Missing, "Missing"), (Here::Differs, "Changed")] {
        let of_these = named.iter().filter(|(_, own)| *own == here);
        // No file has a longer name. The version of a mod that is one file is long
        // (`crate::mods`); its start will do.
        let of_these = of_these
            .map(|(pack, _)| format!("{} ({})", shown(&pack.id, 255), shown(&pack.version, 8)));
        let of_these: Vec<_> = of_these.collect();
        if !of_these.is_empty() {
            text += &format!("\n{what}: {}.", of_these.join(", "));
        }
    }
    if mods.len() > named.len() {
        text += &format!("\nAnd {} more.", mods.len() - named.len());
    }
    text
}

/// What a button of the world list does when the player activates it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldListAction {
    Back,
    /// Open the new world screen.
    NewWorld,
    /// Open the saved world with this id.
    Open(WorldId),
    /// Start renaming the saved world with this id.
    Rename(WorldId),
    /// Ask whether to delete the saved world with this id.
    Delete(WorldId),
    /// Type into the name field of the rename dialog.
    NameField,
    /// Give the world being renamed the typed name.
    SaveName,
    /// Stop renaming; the world keeps its name.
    CancelRename,
    /// Delete the world the dialog asks about.
    ConfirmDelete,
    /// Keep the world the dialog asks about.
    CancelDelete,
    /// Open the world the dialog asks about without the mods the player lacks.
    OpenAnyway,
    /// Leave that world closed.
    CancelOpen,
}

/// A saved world as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedWorld {
    pub id: WorldId,
    /// The name the save's metadata stores.
    pub name: String,
    pub seed: WorldSeed,
    /// The game version that last saved the world.
    pub version: Version,
    /// The world's mods; none for a save that does not list them.
    pub packs: WorldPacks,
    /// When the world was last saved, if that is known.
    pub saved: Option<SystemTime>,
}

impl ListedWorld {
    /// The title of the world's row: its name, or its id for a save that
    /// holds no name.
    pub fn title(&self) -> String {
        let name = self.name.trim();
        if name.is_empty() {
            self.id.to_string()
        } else {
            name.to_owned()
        }
    }
}

/// What the list asks the player about one world.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum RowMode {
    /// Nothing: no dialog is open.
    #[default]
    Idle,
    /// The dialog asks for the new name of this world.
    Renaming { id: WorldId, typed: String },
    /// The dialog asks whether to delete this world.
    Deleting { id: WorldId },
    /// The dialog asks whether to open this world although the player lacks
    /// `mods`.
    Lacking {
        id: WorldId,
        mods: Vec<(UsedPack, Here)>,
    },
}

/// The world list while it is open: its worlds, what it asks, the
/// selected button and what went wrong last.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct WorldList {
    pub worlds: Vec<ListedWorld>,
    pub mode: RowMode,
    /// The selected button: the one a confirm key presses.
    pub selection: WorldListAction,
    /// Why the last rename or delete did not happen, shown until the next
    /// action: in the rename dialog, or beside the list's name.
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
    /// selected, or **New world** when there is none.
    fn read(folder: Option<&DataFolder>) -> Self {
        let worlds = saved_worlds(folder);
        let selection = worlds.first().map_or(WorldListAction::NewWorld, |world| {
            WorldListAction::Open(world.id)
        });
        Self {
            worlds,
            selection,
            ..Self::default()
        }
    }

    /// The buttons, row by row, in the order the selection moves through
    /// them. While a dialog is open, only its own controls can be selected.
    fn buttons(&self) -> Vec<Vec<WorldListAction>> {
        match self.mode {
            RowMode::Renaming { .. } => vec![
                vec![WorldListAction::NameField],
                vec![WorldListAction::CancelRename, WorldListAction::SaveName],
            ],
            RowMode::Deleting { .. } => vec![vec![
                WorldListAction::CancelDelete,
                WorldListAction::ConfirmDelete,
            ]],
            RowMode::Lacking { .. } => {
                vec![vec![
                    WorldListAction::CancelOpen,
                    WorldListAction::OpenAnyway,
                ]]
            }
            RowMode::Idle => self
                .worlds
                .iter()
                .map(|world| {
                    vec![
                        WorldListAction::Open(world.id),
                        WorldListAction::Rename(world.id),
                        WorldListAction::Delete(world.id),
                    ]
                })
                .chain([vec![WorldListAction::Back, WorldListAction::NewWorld]])
                .collect(),
        }
    }

    /// Moves the selection `rows` rows down and `columns` buttons to the
    /// right, wrapping round. A move to another row keeps the column where
    /// that row has it; a move from the foot of the panel goes to the row
    /// itself.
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
        let from_foot = self.mode == RowMode::Idle && row + 1 == buttons.len();
        let row = (row as isize + rows).rem_euclid(buttons.len().max(1) as isize) as usize;
        let Some(actions) = buttons.get(row) else {
            return;
        };
        let column = if rows == 0 {
            (column as isize + columns).rem_euclid(actions.len().max(1) as isize) as usize
        } else if from_foot {
            0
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
    /// the top; `None` for the buttons under the list.
    fn selected_row(&self) -> Option<usize> {
        let id = match (&self.mode, self.selection) {
            (
                RowMode::Renaming { id, .. }
                | RowMode::Deleting { id }
                | RowMode::Lacking { id, .. },
                _,
            ) => *id,
            (
                RowMode::Idle,
                WorldListAction::Open(id)
                | WorldListAction::Rename(id)
                | WorldListAction::Delete(id),
            ) => id,
            (RowMode::Idle, _) => return None,
        };
        self.worlds.iter().position(|world| world.id == id)
    }

    /// Whether a dialog is open over the list.
    fn asks(&self) -> bool {
        self.mode != RowMode::Idle
    }

    /// The button of a row that opened the dialog, while one is open.
    fn dialog_opener(&self) -> Option<WorldListAction> {
        match self.mode {
            RowMode::Renaming { id, .. } => Some(WorldListAction::Rename(id)),
            RowMode::Deleting { id } => Some(WorldListAction::Delete(id)),
            RowMode::Lacking { id, .. } => Some(WorldListAction::Open(id)),
            RowMode::Idle => None,
        }
    }

    /// Asks for the new name of the world `id`, in a field that holds the
    /// name it has and takes what the player types at once.
    fn start_renaming(&mut self, id: WorldId) {
        let Some(world) = self.world(id) else {
            return;
        };
        let title = world.title();
        self.mode = RowMode::Renaming { id, typed: title };
        self.selection = WorldListAction::NameField;
        self.problem = None;
    }

    /// Asks whether to delete the world `id`, with **Keep it** selected, so
    /// that a key held down or a second click by mistake keeps the world.
    fn ask_to_delete(&mut self, id: WorldId) {
        if self.world(id).is_none() {
            return;
        }
        self.mode = RowMode::Deleting { id };
        self.selection = WorldListAction::CancelDelete;
        self.problem = None;
    }

    /// Asks whether to open the world `id` although the player lacks `mods`, with
    /// **Cancel** selected.
    fn ask_to_open(&mut self, id: WorldId, mods: Vec<(UsedPack, Here)>) {
        self.mode = RowMode::Lacking { id, mods };
        self.selection = WorldListAction::CancelOpen;
        self.problem = None;
    }

    /// Closes the dialog and changes nothing; the button that opened it is
    /// selected.
    fn cancel(&mut self) {
        if let Some(opener) = self.dialog_opener() {
            self.selection = opener;
        }
        self.mode = RowMode::Idle;
        self.problem = None;
    }

    /// Gives the world being renamed the typed name, in its save, and
    /// reads the list again. A name that is refused, or a save that cannot
    /// be written, leaves the dialog open with the typed name, and says why.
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
            Err(problem) => {
                self.problem = Some(problem);
                self.selection = WorldListAction::NameField;
            }
        }
    }

    /// Deletes the world the dialog asks about and reads the list again. A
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
                seed: opening.metadata().settings.seed,
                version: opening.metadata().last_saved_with,
                packs: opening
                    .metadata()
                    .settings
                    .packs
                    .clone()
                    .unwrap_or_default(),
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
            .then_with(|| a.title().cmp(&b.title()))
            .then_with(|| a.id.as_str().cmp(b.id.as_str()))
    });
}

/// The list of rows, which scrolls when the worlds do not fit, and the
/// layout count its rows were made at.
#[derive(Component, Debug)]
struct WorldRows {
    shown: Option<u64>,
}

/// The height of a row, the space between two rows, and how far one notch of
/// the mouse wheel scrolls the list, in logical pixels, and how high the list
/// is: five rows (`game-mechanics/INTERFACE.md`, Interface: screens).
const ROW_HEIGHT: f32 = 84.0;
const ROW_GAP: f32 = SPACE_SMALL;
const WHEEL_STEP: f32 = ROW_HEIGHT + ROW_GAP;
const LIST_HEIGHT: f32 = 5.0 * WHEEL_STEP - ROW_GAP + UNDER_ROWS;
/// The room under the last row in view, so that the rounding to whole pixels
/// cuts nothing off its edge.
const UNDER_ROWS: f32 = 2.0;
/// The sizes of the panel and the dialogs (`game-mechanics/INTERFACE.md`,
/// Interface: screens), and the smallest window that holds the panel at full
/// size.
const PANEL_SIZE: Vec2 = Vec2::new(800.0, 600.0);
const DELETE_SIZE: Vec2 = Vec2::new(420.0, 196.0);
const RENAME_SIZE: Vec2 = Vec2::new(420.0, 218.0);
const LIST_NEEDS: Vec2 = Vec2::new(
    PANEL_SIZE.x + 2.0 * WINDOW_ROOM,
    PANEL_SIZE.y + 2.0 * WINDOW_ROOM,
);
// The game spec gives no more sizes of these; the others are as the
// approved mockups draw them.
/// The width of a row, which leaves the scrollbar its room at the right.
const ROW_WIDTH: f32 = CONTENT_WIDTH - SCROLLBAR_ROOM;
/// The room in a row at its ends, beside its lines and beside its buttons,
/// and between its lines.
const BESIDE_LINES: f32 = 18.0;
const BESIDE_BUTTONS: f32 = 16.0;
const UNDER_LINE: f32 = 6.0;
/// Between a question of the delete dialog that takes two lines and the line under it.
const UNDER_QUESTION: f32 = 10.0;

/// The most height of the text about the mods the player lacks; a longer one scrolls. With it the
/// dialog fits the smallest window.
const LACKING_HEIGHT: f32 = 240.0;
/// How far one step of the mouse wheel scrolls that text.
const LACKING_STEP: f32 = 24.0;

/// Between the line that says why a world was not renamed and the buttons.
const UNDER_PROBLEM: f32 = 16.0;

pub struct WorldListPlugin;

impl Plugin for WorldListPlugin {
    fn build(&self, app: &mut App) {
        add_typing(app);
        app.init_resource::<WorldList>()
            .add_message::<MouseWheel>()
            .add_systems(OnEnter(MenuScreen::WorldList), spawn_world_list)
            .add_systems(OnExit(MenuScreen::WorldList), full_size)
            .add_systems(
                Update,
                (
                    fit_window(LIST_NEEDS),
                    select_hovered.run_if(pointer_moved),
                    navigate_with_keys,
                    show_rows,
                    show_dialog,
                    show_button_state,
                    show_play_button,
                    show_texts,
                    scroll_list,
                    scroll_lacking,
                )
                    .chain()
                    .run_if(in_state(MenuScreen::WorldList)),
            )
            .add_observer(on_world_list_action);
    }
}

/// The root of the world list, over which a dialog lies.
#[derive(Component)]
struct WorldListScreen;

fn spawn_world_list(
    mut commands: Commands,
    folder: Option<Res<DataFolder>>,
    mut list: ResMut<WorldList>,
    mut transitions: MessageReader<StateTransitionEvent<MenuScreen>>,
    mut pictures: PictureLoader,
) {
    let asked = std::mem::take(&mut list.mode);
    *list = WorldList::read(folder.as_deref());
    // **Continue** opens the list to ask about its world.
    if let RowMode::Lacking { id, mods } = asked {
        list.ask_to_open(id, mods);
    }
    // Going back returns to the button the new world screen came from.
    let left = transitions.read().last().and_then(|change| change.exited);
    if left == Some(MenuScreen::NewWorld) {
        list.selection = WorldListAction::NewWorld;
    }
    let mut rows = Entity::PLACEHOLDER;
    commands
        .spawn((
            WorldListScreen,
            DespawnOnExit(MenuScreen::WorldList),
            submenu_screen(),
        ))
        .with_children(|screen| {
            screen
                .spawn(sized_panel(PANEL_SIZE))
                .with_children(|panel| {
                    panel.spawn(panel_head(SAVED_WORLDS_LABEL, problem_text()));
                    panel
                        .spawn(Node {
                            height: px(LIST_HEIGHT),
                            flex_shrink: 0.0,
                            ..default()
                        })
                        .with_children(|area| {
                            rows = area
                                .spawn((
                                    WorldRows { shown: None },
                                    ScrollPosition::default(),
                                    Node {
                                        width: px(ROW_WIDTH),
                                        flex_direction: FlexDirection::Column,
                                        row_gap: px(ROW_GAP),
                                        padding: UiRect::bottom(px(UNDER_ROWS)),
                                        overflow: Overflow::scroll_y(),
                                        ..default()
                                    },
                                ))
                                .id();
                            area.spawn(scrollbar(rows, 0.0, 0.0));
                        });
                    panel.spawn(panel_foot(
                        foot_button(WorldListAction::Back, BACK_LABEL),
                        primary_foot_button(WorldListAction::NewWorld, NEW_WORLD_LABEL),
                    ));
                });
        });
    // The rows are there in the frame the list opens.
    spawn_rows(&mut commands, rows, &list, &pictures.load());
    commands.entity(rows).insert(WorldRows {
        shown: Some(list.layout),
    });
}

/// Lays the rows out anew whenever the worlds change.
fn show_rows(
    mut commands: Commands,
    list: Res<WorldList>,
    mut containers: Query<(Entity, &mut WorldRows, Option<&Children>)>,
    mut pictures: PictureLoader,
) {
    for (container, mut rows, children) in &mut containers {
        if rows.shown == Some(list.layout) {
            continue;
        }
        rows.shown = Some(list.layout);
        for child in children.into_iter().flatten() {
            commands.entity(*child).despawn();
        }
        spawn_rows(&mut commands, container, &list, &pictures.load());
    }
}

/// The pictures of the buttons of a row.
pub(super) struct RowPictures {
    play: Handle<Image>,
    pencil: Handle<Image>,
    pub trash_can: Handle<Image>,
}

/// Loads the pictures of the buttons of a row.
#[derive(SystemParam)]
pub(super) struct PictureLoader<'w> {
    images: Option<ResMut<'w, Assets<Image>>>,
    lookup: Option<Res<'w, AssetLookup>>,
}

impl PictureLoader<'_> {
    pub fn load(&mut self) -> RowPictures {
        let mut picture =
            |name| status_picture(name, self.images.as_deref_mut(), self.lookup.as_deref());
        RowPictures {
            play: picture("wanderlands:ui/play"),
            pencil: picture("wanderlands:ui/pencil"),
            trash_can: picture("wanderlands:ui/trash_can"),
        }
    }
}

fn spawn_rows(
    commands: &mut Commands,
    container: Entity,
    list: &WorldList,
    pictures: &RowPictures,
) {
    commands.entity(container).with_children(|rows| {
        if list.worlds.is_empty() {
            rows.spawn((
                Text::new(NO_WORLDS_TEXT),
                painted_text(TextStyle::Label, Paint::SecondaryText),
            ));
        }
        for world in &list.worlds {
            rows.spawn(world_row(world, pictures));
        }
    });
}

/// The frame of a row: as wide as the list, with the shared edge.
pub(super) fn row_node() -> Node {
    Node {
        width: px(ROW_WIDTH),
        height: px(ROW_HEIGHT),
        flex_shrink: 0.0,
        align_items: AlignItems::Center,
        column_gap: px(SPACE_SMALL),
        padding: UiRect {
            left: px(BESIDE_LINES - EDGE_WIDTH),
            right: px(BESIDE_BUTTONS - EDGE_WIDTH),
            ..default()
        },
        border: UiRect::all(px(EDGE_WIDTH)),
        border_radius: BorderRadius::all(px(CARD_CORNER)),
        ..default()
    }
}

/// The title of a row, its world's name.
#[derive(Component)]
pub struct RowTitle;

/// The line of a row with its world's seed and version.
#[derive(Component)]
pub struct RowDetails;

/// The label of a row that tells when its world was last saved.
#[derive(Component)]
pub struct LastSavedLabel;

/// The part of a row that names its world's mods.
#[derive(Component)]
struct RowMods;

/// The **Play** button of a world, which shows in the selected row only.
#[derive(Component)]
struct PlayButton(WorldId);

/// The row of a world: pressing it opens the world, as its **Play** button
/// does, and its two other buttons rename and delete it. Its lines take the
/// room the buttons leave and are cut off at its end.
fn world_row(world: &ListedWorld, pictures: &RowPictures) -> impl Bundle + use<> {
    let line = |text: String| {
        (
            Text::new(text),
            painted_text(TextStyle::Hint, Paint::SecondaryText),
            TextLayout::no_wrap(),
        )
    };
    (
        WorldListAction::Open(world.id),
        Button,
        Hovered::default(),
        row_node(),
        ButtonKind::Row,
        ControlState::default(),
        children![
            (
                Node {
                    flex_direction: FlexDirection::Column,
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_width: px(0),
                    row_gap: px(UNDER_LINE),
                    overflow: Overflow::clip(),
                    ..default()
                },
                children![
                    (
                        RowTitle,
                        Text::new(world.title()),
                        interface_text(TextStyle::WorldName),
                        TextLayout::no_wrap(),
                    ),
                    (RowDetails, line(details_text(world.seed, &world.version))),
                    (
                        Node {
                            column_gap: px(SPACE_SMALL),
                            ..default()
                        },
                        children![
                            (LastSavedLabel, line(last_saved_label(world.saved))),
                            (RowMods, line(mods_text(&world.packs))),
                        ],
                    ),
                ],
            ),
            (
                PlayButton(world.id),
                Visibility::Hidden,
                round_button(
                    WorldListAction::Open(world.id),
                    pictures.play.clone(),
                    ButtonKind::Plain,
                ),
            ),
            round_button(
                WorldListAction::Rename(world.id),
                pictures.pencil.clone(),
                ButtonKind::Plain,
            ),
            round_button(
                WorldListAction::Delete(world.id),
                pictures.trash_can.clone(),
                ButtonKind::DangerText,
            ),
        ],
    )
}

/// The dialog over the list, with the dimmed screen around it, and the button
/// of a row that opened it.
#[derive(Component)]
struct ListDialog(WorldListAction);

/// The dialog of what the list asks is there while it asks.
fn show_dialog(
    mut commands: Commands,
    list: Res<WorldList>,
    screens: Query<Entity, With<WorldListScreen>>,
    dialogs: Query<(Entity, &ListDialog)>,
) {
    let opener = list.dialog_opener();
    let mut open = false;
    for (entity, dialog) in &dialogs {
        if Some(dialog.0) == opener {
            open = true;
        } else {
            commands.entity(entity).despawn();
        }
    }
    let (Some(opener), false) = (opener, open) else {
        return;
    };
    for screen in &screens {
        let mut screen = commands.entity(screen);
        match &list.mode {
            RowMode::Renaming { typed, .. } => {
                screen.with_child(dialog(
                    ListDialog(opener),
                    RENAME_SIZE,
                    rename_question(typed),
                ));
            }
            RowMode::Deleting { id } => {
                if let Some(world) = list.world(*id) {
                    let question = question_and_buttons(
                        delete_question(&world.title()),
                        question_text(DELETE_WARNING.to_owned()),
                        dialog_button(WorldListAction::CancelDelete, KEEP_LABEL, ButtonKind::Plain),
                        dialog_button(
                            WorldListAction::ConfirmDelete,
                            DELETE_LABEL,
                            ButtonKind::Danger,
                        ),
                    );
                    screen.with_child(dialog(ListDialog(opener), DELETE_SIZE, question));
                }
            }
            RowMode::Lacking { id, mods } => {
                if let Some(world) = list.world(*id) {
                    let plain = ButtonKind::Plain;
                    let question = question_and_buttons(
                        format!("Open {}?", world.title()),
                        scrolling_text(lacking_text(mods)),
                        dialog_button(WorldListAction::CancelOpen, CANCEL_LABEL, plain),
                        dialog_button(WorldListAction::OpenAnyway, OPEN_ANYWAY_LABEL, plain),
                    );
                    screen.with_child(dialog(ListDialog(opener), DELETE_SIZE, question));
                }
            }
            RowMode::Idle => {}
        }
    }
}

/// A dialog of `size`, known by `marker`, that holds `contents`, over the whole screen, so that
/// nothing behind it can be pressed. It grows when its contents need more
/// height, such as a line that says what went wrong.
pub(super) fn dialog(marker: impl Bundle, size: Vec2, contents: impl Bundle) -> impl Bundle {
    (
        marker,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Fill(Paint::BehindDialog),
        children![(
            panel_over(Paint::BehindDialog, size.x, auto()),
            children![(
                Node {
                    min_height: px(size.y - (FIRST_ROW - NAME_HEIGHT) - PANEL_PADDING),
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
                contents,
            )],
        )],
    )
}

/// What a dialog that asks `question` holds, with `about` under it.
fn question_and_buttons<T: Bundle, A: Bundle, B: Bundle>(
    question: String,
    about: T,
    no: A,
    yes: B,
) -> impl Bundle + use<T, A, B> {
    children![
        (
            Text::new(question),
            interface_text(TextStyle::PanelTitle),
            // A long name without spaces is broken too.
            TextLayout::linebreak(LineBreak::WordOrCharacter),
            Node {
                min_height: px(NAME_HEIGHT),
                padding: UiRect::bottom(px(UNDER_QUESTION)),
                flex_shrink: 0.0,
                ..default()
            },
        ),
        about,
        panel_foot(no, yes),
    ]
}

/// The text under the question of a dialog.
fn question_text(text: String) -> impl Bundle {
    (
        Text::new(text),
        painted_text(TextStyle::Label, Paint::SecondaryText),
        TextLayout::linebreak(LineBreak::WordOrCharacter),
    )
}

/// The area in which the text about the mods the player lacks scrolls.
#[derive(Component)]
struct LackingArea;

/// As [`question_text`], scrolling when it is longer than the dialog has room for.
fn scrolling_text(text: String) -> impl Bundle {
    (
        Node {
            margin: UiRect::bottom(px(UNDER_PROBLEM)),
            flex_shrink: 0.0,
            ..default()
        },
        Children::spawn(SpawnWith(move |place: &mut ChildSpawner| {
            let area = place
                .spawn((
                    LackingArea,
                    ScrollPosition::default(),
                    Node {
                        width: percent(100),
                        max_height: px(LACKING_HEIGHT),
                        flex_direction: FlexDirection::Column,
                        overflow: Overflow::scroll_y(),
                        ..default()
                    },
                    children![(
                        Node {
                            flex_shrink: 0.0,
                            ..default()
                        },
                        question_text(text),
                    )],
                ))
                .id();
            place.spawn(scrollbar(area, -SCROLLBAR_ROOM, 0.0));
        })),
    )
}

/// The line of the rename dialog that says why the world was not renamed.
#[derive(Component)]
struct RenameProblem;

/// What the dialog that asks for a world's new name holds, with `typed` in its
/// field.
fn rename_question(typed: &str) -> impl Bundle + use<> {
    children![
        panel_head(RENAME_TITLE, Node::default()),
        label_line(NAME_LABEL, Node::default()),
        (
            WorldListAction::NameField,
            Button,
            KeyboardAtOnce,
            text_field(typed, true, NAME_LABEL),
        ),
        (
            RenameProblem,
            Text::default(),
            painted_text(TextStyle::Hint, Paint::Danger),
            TextLayout::linebreak(LineBreak::WordOrCharacter),
            Node {
                display: Display::None,
                margin: UiRect::new(px(0), px(0), px(SPACE_SMALL), px(UNDER_PROBLEM)),
                ..default()
            },
        ),
        panel_foot(
            dialog_button(
                WorldListAction::CancelRename,
                CANCEL_LABEL,
                ButtonKind::Plain
            ),
            dialog_button(
                WorldListAction::SaveName,
                SAVE_NAME_LABEL,
                ButtonKind::Plain
            ),
        ),
    ]
}

/// Goes back one step: to the main menu's column, with **Saved worlds**,
/// the button the list came from, still selected.
fn go_back(next: &mut NextState<MenuScreen>) {
    next.set(MenuScreen::Column);
}

/// Pointing at a button selects it, so the mouse and the keyboard always
/// agree on the selected button. A row is a button that holds two more:
/// pointing at one of those selects it, not the row. In the rename dialog
/// pointing selects nothing, so a pointer that crosses a button does not take
/// the keys from the name field.
fn select_hovered(
    changed: Query<(), (With<WorldListAction>, Changed<Hovered>)>,
    buttons: Query<(&WorldListAction, &Hovered)>,
    mut list: ResMut<WorldList>,
) {
    if changed.is_empty() || matches!(list.mode, RowMode::Renaming { .. }) {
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
/// selected button. The back key goes back one step: out of a dialog first,
/// then to the main menu.
///
/// While the name field of the rename dialog is selected, the keys type into
/// it instead: Backspace takes a character away, Enter presses **Save**, and
/// of the keys only Tab moves the selection. A controller has no Tab: it moves
/// the selection there too, and its confirm button does not press **Save**,
/// which is not the selected button.
fn navigate_with_keys(
    mut commands: Commands,
    controls: Controls,
    mut typed: Typing,
    mut list: ResMut<WorldList>,
    buttons: Query<(Entity, &WorldListAction)>,
    mut next: ResMut<NextState<MenuScreen>>,
) {
    let before = list.selection;
    let typing = list.selection == WorldListAction::NameField;
    if typing {
        for stroke in typed.read() {
            if let RowMode::Renaming { typed, .. } = &mut list.mode {
                type_key(typed, &stroke, fits_world_name);
            }
        }
    } else {
        typed.clear();
    }
    if controls.just_pressed(Action::Cancel) {
        if list.asks() {
            list.cancel();
        } else {
            go_back(&mut next);
        }
        return;
    }
    let tab = controls.tab_step();
    if tab != 0 {
        // Through every button in turn: along the row, then to the next.
        let all = list.buttons().concat();
        let here = all.iter().position(|a| *a == list.selection).unwrap_or(0);
        let step = if tab < 0 {
            all.len().saturating_sub(1)
        } else {
            1
        };
        if let Some(action) = all.get((here + step) % all.len().max(1)) {
            list.selection = *action;
        }
    }
    let moves = |action| {
        if typing {
            controls.just_pressed_on_controller(action)
        } else {
            controls.just_pressed(action)
        }
    };
    for (action, rows, columns) in [
        (Action::MenuDown, 1, 0),
        (Action::MenuUp, -1, 0),
        (Action::MenuRight, 0, 1),
        (Action::MenuLeft, 0, -1),
    ] {
        if moves(action) {
            list.move_selection(rows, columns);
        }
    }
    if list.selection != before {
        list.reveal = true;
    }
    if !typing {
        press_selected_on_confirm(&mut commands, &controls, &buttons, &list.selection);
    } else if controls.just_pressed_on_keyboard_or_mouse(Action::ConfirmWithoutSpace) {
        // Space types a space into the name, so it presses nothing.
        press_selected(&mut commands, &buttons, &WorldListAction::SaveName);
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
    let selectable = list.buttons().concat();
    for (action, hovered, pressed, mut state) in &mut buttons {
        let open = selectable.contains(action);
        state.set_if_neq(ControlState {
            focused: open && list.selection == *action,
            hovered: open && hovered.get(),
            pressed: open && pressed,
            current: row == Some(*action),
        });
    }
}

/// The selected row has a **Play** button.
fn show_play_button(list: Res<WorldList>, mut buttons: Query<(&PlayButton, &mut Visibility)>) {
    let row = list.selected_row().and_then(|row| list.worlds.get(row));
    for (button, mut visibility) in &mut buttons {
        visibility.set_if_neq(visible_if(row.is_some_and(|world| world.id == button.0)));
    }
}

/// The line of the rename dialog, and never the one of the list.
type OnlyRenameProblem = (With<RenameProblem>, Without<ProblemText>);

/// The name field shows what was typed so far, and the rename dialog or the
/// list says why the last rename or delete did not happen.
fn show_texts(
    list: Res<WorldList>,
    mut fields: Query<&mut TextField>,
    mut problems: Query<&mut Text, With<ProblemText>>,
    mut rename_problems: Query<(&mut Text, &mut Node), OnlyRenameProblem>,
) {
    let problem = list.problem.as_deref();
    let RowMode::Renaming { typed, .. } = &list.mode else {
        show_problem(problem, &mut problems);
        return;
    };
    for mut field in &mut fields {
        field.set_if_neq(TextField {
            typed: typed.clone(),
            focused: list.selection == WorldListAction::NameField,
            digits_only: false,
        });
    }
    // The line behind the dialog stays empty.
    show_problem(None, &mut problems);
    for (mut text, mut node) in &mut rename_problems {
        text.set_if_neq(Text::new(problem.unwrap_or_default()));
        let display = display_if(problem.is_some());
        if node.display != display {
            node.display = display;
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
    let row = reveal.map(|row| {
        let top = row as f32 * WHEEL_STEP;
        (top, top + ROW_HEIGHT)
    });
    rows_offset(scroll, turned, row, content, view)
}

/// Scrolls the list with the mouse wheel, and keeps the row of the
/// selected button in view when the keys move the selection.
fn scroll_list(
    mut wheel: MessageReader<MouseWheel>,
    mut list: ResMut<WorldList>,
    mut containers: Query<(&mut ScrollPosition, &ComputedNode), With<WorldRows>>,
) {
    let turned = wheel_scroll(&mut wheel, WHEEL_STEP);
    // The list does not move behind a dialog.
    let turned = if list.asks() { 0.0 } else { turned };
    let reveal = list.selected_row().filter(|_| list.reveal);
    let mut laid_out = false;
    for (mut scroll, node) in &mut containers {
        let view = node.size().y * node.inverse_scale_factor() - UNDER_ROWS;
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

/// Scrolls the text about the mods the player lacks with the mouse wheel, and by a viewful with the
/// keys and the controller's directions that move up and down: the dialog has one row of buttons,
/// so they move nothing else there.
fn scroll_lacking(
    mut wheel: MessageReader<MouseWheel>,
    controls: Controls,
    mut areas: Query<(&mut ScrollPosition, &ComputedNode), With<LackingArea>>,
) {
    let turned = wheel_scroll(&mut wheel, LACKING_STEP);
    let up = f32::from(controls.just_pressed(Action::MenuUp))
        - f32::from(controls.just_pressed(Action::MenuDown));
    for (mut scroll, node) in &mut areas {
        let view = node.size().y * node.inverse_scale_factor();
        let content = node.content_size().y * node.inverse_scale_factor();
        // A line stays in view, to read on from.
        let viewful = (view - LACKING_STEP).max(LACKING_STEP);
        let wanted = rows_offset(scroll.y, turned + up * viewful, None, content, view);
        if scroll.y != wanted {
            scroll.y = wanted;
        }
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
    // While a dialog is open, no other button can be pressed.
    if !list.buttons().concat().contains(action) {
        return;
    }
    list.selection = *action;
    match *action {
        WorldListAction::Back => go_back(&mut next),
        WorldListAction::NewWorld => next.set(MenuScreen::NewWorld),
        WorldListAction::Rename(id) => list.start_renaming(id),
        WorldListAction::Delete(id) => list.ask_to_delete(id),
        // Selecting the field, above, is all a click on it does.
        WorldListAction::NameField => {}
        WorldListAction::SaveName => list.save_name(folder.as_deref()),
        WorldListAction::CancelRename
        | WorldListAction::CancelDelete
        | WorldListAction::CancelOpen => list.cancel(),
        WorldListAction::ConfirmDelete => list.delete(folder.as_deref()),
        WorldListAction::Open(id) => {
            let entry = enter_saved_world(&mut commands, folder.as_deref(), id, false);
            if let Entry::Lacks(mods) = entry {
                list.ask_to_open(id, mods);
            }
        }
        WorldListAction::OpenAnyway => {
            if let RowMode::Lacking { id, .. } = list.mode {
                list.cancel();
                enter_saved_world(&mut commands, folder.as_deref(), id, true);
            }
        }
    }
}

/// Continues the saved world `id`. Tells whether it opens; if not, the world
/// list, which is to be shown then, asks about the mods the player lacks.
pub(super) fn continue_world(
    commands: &mut Commands,
    folder: Option<&DataFolder>,
    id: WorldId,
) -> bool {
    let entry = enter_saved_world(commands, folder, id, false);
    let opens = matches!(entry, Entry::Opens);
    if let Entry::Lacks(mods) = entry {
        commands.queue(move |world: &mut World| {
            if let Some(mut list) = world.get_resource_mut::<WorldList>() {
                list.ask_to_open(id, mods);
            }
        });
    }
    opens
}

/// What comes of opening a saved world.
enum Entry {
    Opens,
    /// The player lacks these mods and has to be asked first.
    Lacks(Vec<(UsedPack, Here)>),
    Fails,
}

/// Opens the saved world `id` and starts play in it, where the player left
/// it, if they have its mods or `without_mods` is fine with them. Why it cannot
/// be opened is reported in the log.
fn enter_saved_world(
    commands: &mut Commands,
    folder: Option<&DataFolder>,
    id: WorldId,
    without_mods: bool,
) -> Entry {
    let Some(folder) = folder else {
        return Entry::Fails;
    };
    match open_saved_world(folder, id) {
        Ok(opening) => {
            if let Some(notice) = opening.notice() {
                // The question to the player has no screen yet, so
                // the world stays closed, as if answered no.
                warn!("the saved world {id} is not opened: {notice:?}");
                return Entry::Fails;
            }
            let packs = opening.metadata().settings.packs.as_ref();
            let lacks = packs.map_or_else(Vec::new, |packs| lacking(folder, packs));
            if !without_mods && !lacks.is_empty() {
                return Entry::Lacks(lacks);
            }
            commands.queue(move |world: &mut World| opening.enter(world));
            Entry::Opens
        }
        Err(error) => {
            warn!("the saved world {id} cannot be opened: {error}");
            Entry::Fails
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::message::Messages;
    use bevy::input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    };
    use bevy::state::app::StatesPlugin;
    use bevy::ui_widgets::Activate;

    use crate::app_state::AppState;
    use crate::controls::bindings::BACK_KEY;
    use crate::menu::main_menu::{MainMenuPlugin, MenuAction, MenuScreen, SAVED_WORLDS_LABEL};
    use crate::menu::submenu::{BACK_LABEL, Submenu};
    use crate::save::{MAX_WORLD_NAME_CHARS, game_version};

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

    #[test]
    fn a_controller_leaves_renaming_and_the_delete_question_without_a_keyboard() {
        // specification/MENUS.md, The main menu: the d-pad moves between the
        // buttons, also where the arrow keys do not, and the right face button
        // goes back one step at a time.
        use crate::controls::simulated::{connect, tap as press};
        use GamepadButton as Pad;
        let mut app = app_with_the_world_list_open();
        app.insert_resource(WorldList {
            // The rows are laid out anew.
            layout: 1,
            ..list_of(2)
        });
        app.update();
        let pad = connect(&mut app);
        let mode = |app: &App| app.world().resource::<WorldList>().mode.clone();
        let renaming = |app: &App| matches!(mode(app), RowMode::Renaming { .. });
        press(&mut app, pad, Pad::DPadRight);
        press(&mut app, pad, Pad::South);
        assert!(renaming(&app));
        press(&mut app, pad, Pad::East);
        assert_eq!(mode(&app), RowMode::Idle, "back from renaming");
        press(&mut app, pad, Pad::South);
        press(&mut app, pad, Pad::South);
        assert!(renaming(&app), "the name field is selected, not Save");
        press(&mut app, pad, Pad::DPadDown);
        press(&mut app, pad, Pad::South);
        assert_eq!(mode(&app), RowMode::Idle, "Cancel pressed");
        press(&mut app, pad, Pad::DPadRight);
        press(&mut app, pad, Pad::South);
        assert!(matches!(mode(&app), RowMode::Deleting { .. }));
        press(&mut app, pad, Pad::East);
        assert_eq!(mode(&app), RowMode::Idle, "the world is kept");
        press(&mut app, pad, Pad::East);
        assert_eq!(screen(&app), Some(MenuScreen::Column));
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
                seed: WorldSeed::chosen(7),
                version: game_version(),
                packs: default(),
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
                seed: WorldSeed::chosen(7),
                version: game_version(),
                packs: default(),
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
    fn an_empty_list_moves_between_back_and_new_world() {
        let mut list = list_of(0);
        list.move_selection(1, 0);
        assert_eq!(list.selection, WorldListAction::Back);
        list.move_selection(0, 1);
        assert_eq!(list.selection, WorldListAction::NewWorld);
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
        use crate::menu::ControlsPlugin;
        use crate::menu::new_world::{NewWorldAction, NewWorldPlugin};
        use crate::menu::text_field::FieldHint;
        use crate::menu::{inside, laid_out_menu, place_of, tap_in_window};
        use crate::modes::GameMode;
        use crate::save::file::write_land;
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
            save_world_with(folder, id, name, &[])
        }

        /// As [`save_world`]; the world was saved with the mods `mods`.
        fn save_world_with(
            folder: &DataFolder,
            id: &str,
            name: &str,
            mods: &[String],
        ) -> Option<WorldId> {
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
                packs: Some(WorldPacks(mods.iter().map(|id| used(id)).collect())),
            };
            let mut bytes = Vec::new();
            write_land(&mut bytes, &settings, &[]).ok()?;
            std::fs::write(folder.world_file(&id)?, bytes).ok()?;
            // Every world of a test is saved at the same fixed time, so the
            // list orders them by title, whatever the clock says.
            set_saved(folder, id, 1_000_000_000)?;
            Some(id)
        }

        fn used(id: &str) -> UsedPack {
            UsedPack {
                id: id.to_owned(),
                version: "0123456789".to_owned(),
            }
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

        /// What the part `C` of each row reads, from the top.
        fn lines_of_rows<C: Component>(app: &mut App) -> Vec<String> {
            let mut containers = app
                .world_mut()
                .query_filtered::<&Children, With<WorldRows>>();
            let rows: Vec<Entity> = containers
                .iter(app.world())
                .flat_map(|children| children.iter())
                .collect();
            let mut parts = app.world_mut().query_filtered::<&Text, With<C>>();
            let mut children = app.world_mut().query::<&Children>();
            let (parts, children) = (parts.query(app.world()), children.query(app.world()));
            rows.into_iter()
                .filter_map(|row| {
                    let mut below = children.iter_descendants(row);
                    below.find_map(|node| parts.get(node).ok())
                })
                .map(|text| text.0.clone())
                .collect()
        }

        fn titles_of_rows(app: &mut App) -> Vec<String> {
            lines_of_rows::<RowTitle>(app)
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
            let labels = lines_of_rows::<LastSavedLabel>(&mut app);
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
                .add_plugins((
                    MainMenuPlugin,
                    WorldListPlugin,
                    NewWorldPlugin,
                    ControlsPlugin,
                ));
            app.update();
            activate(&mut app, MenuAction::SavedWorlds);
            app.update();
            app
        }

        fn open_buttons(app: &mut App) -> Vec<WorldId> {
            // Of the rows: the Play button in a row opens its world too.
            let mut q = app.world_mut().query::<(&WorldListAction, &ButtonKind)>();
            q.iter(app.world())
                .filter(|(_, kind)| **kind == ButtonKind::Row)
                .filter_map(|(action, _)| match action {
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
            assert!(back_button(&mut app).is_some(), "Back is still there");
        }

        // specification/PACKS.md, Worlds: only what a missing pack added stays as placeholders.
        #[test]
        fn the_dialog_says_what_a_missing_mod_means_only_when_one_is_missing() {
            let text = |here| lacking_text(&[(used("lamps"), here)]);
            let means = "What a missing mod added";
            assert!(text(Here::Missing).contains(means));
            let changed = text(Here::Differs);
            assert!(changed.contains("Changed: lamps"), "{changed}");
            assert!(!changed.contains(means), "{changed}");
        }

        // specification/PACKS.md, Worlds: the game says that a pack is missing before it
        // opens the world, and lets the player cancel.
        #[test]
        fn a_world_whose_mods_are_missing_opens_only_once_the_player_agrees() {
            let (folder, _guard) = scratch();
            let lamps = ["lamps".to_owned()];
            let Some(id) = save_world_with(&folder, "aaaaaaaa", "Green Hills", &lamps) else {
                unreachable!("the world is saved");
            };
            let mut app = app_with_folder(&folder);
            let rows = lines_of_rows::<RowMods>(&mut app);
            assert!(rows[0].ends_with("Mods: lamps"), "{rows:?}");

            let asks = |app: &mut App| {
                let texts = texts_in_submenus(app);
                texts
                    .iter()
                    .any(|it| it.contains("Missing: lamps (01234567)"))
            };
            let is_open = |app: &App| app.world().contains_resource::<crate::save::OpenWorld>();
            assert!(!asks(&mut app));
            activate(&mut app, WorldListAction::Open(id));
            assert!(asks(&mut app));
            activate(&mut app, WorldListAction::CancelOpen);
            app.update();
            assert!(!asks(&mut app) && !is_open(&app));

            // The main menu's way to the world asks too.
            activate(&mut app, WorldListAction::Back);
            app.update();
            activate(&mut app, MenuAction::Continue(id));
            app.update();
            assert!(asks(&mut app) && !is_open(&app));
            activate(&mut app, WorldListAction::OpenAnyway);
            assert!(is_open(&app));
        }

        // specification/INTERFACE.md, Controls and their states: a scrollbar shows whenever an area
        // holds more than fits. The operator wants every mod to be readable.
        #[test]
        fn the_dialog_scrolls_to_the_last_missing_mod_with_the_keys_and_the_wheel() {
            use bevy::input::keyboard::Key;
            let (folder, _guard) = scratch();
            // As many mods as a world can have, with the longest names of a file.
            let mods: Vec<_> = (0..64)
                .map(|at| format!("{at:02}{}", "W".repeat(253)))
                .collect();
            let Some(id) = save_world_with(&folder, "aaaaaaaa", "World", &mods) else {
                unreachable!("the world is saved");
            };
            let size = crate::app::SMALLEST_WINDOW;
            let mut app = laid_out_menu(1.0, size, folder.clone());
            app.add_plugins(crate::menu::ControlsPlugin);
            activate(&mut app, MenuAction::SavedWorlds);
            app.update();
            activate(&mut app, WorldListAction::Open(id));
            for _ in 0..3 {
                app.update();
            }
            let texts = texts_in_submenus(&mut app);
            for name in &mods {
                assert!(texts.iter().any(|text| text.contains(name)), "{name}");
            }
            // How far the text is scrolled, and how far it can be.
            let scrolled = |app: &mut App| {
                let mut areas = app
                    .world_mut()
                    .query_filtered::<(&ScrollPosition, &ComputedNode), With<LackingArea>>();
                let (scroll, node) = areas.single(app.world()).ok()?;
                let hidden = node.content_size().y - node.size().y;
                Some((scroll.y, hidden * node.inverse_scale_factor()))
            };
            let Some((start, end)) = scrolled(&mut app) else {
                unreachable!("the dialog has an area that scrolls");
            };
            assert!(start == 0.0 && end > 0.0, "{start} of {end}");
            let mut bars = app
                .world_mut()
                .query::<(&bevy::ui_widgets::Scrollbar, &Visibility)>();
            let shown = bars.iter(app.world()).any(|(bar, visibility)| {
                app.world().get::<LackingArea>(bar.target).is_some()
                    && *visibility != Visibility::Hidden
            });
            assert!(shown, "the scrollbar shows");

            let is_at = |app: &mut App, wanted: f32| {
                scrolled(app).is_some_and(|(at, _)| (at - wanted).abs() < 1.0)
            };
            for _ in 0..200 {
                tap_in_window(&mut app, KeyCode::ArrowDown, Key::ArrowDown);
            }
            assert!(is_at(&mut app, end), "the keys reach the end");
            assert_eq!(selection(&app), WorldListAction::CancelOpen);
            for (turn, wanted) in [(1000.0, 0.0), (-1000.0, end)] {
                app.world_mut().write_message(MouseWheel {
                    unit: bevy::input::mouse::MouseScrollUnit::Line,
                    x: 0.0,
                    y: turn,
                    window: Entity::PLACEHOLDER,
                    phase: bevy::input::touch::TouchPhase::Moved,
                });
                app.update();
                assert!(is_at(&mut app, wanted), "the wheel reaches {wanted}");
            }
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
        fn rename_opens_a_dialog_that_holds_the_name_the_world_has() {
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aaaaaaaa", "Green Hills");
            let mut app = app_with_folder(&folder);
            let Some(id) = id else { return };
            activate(&mut app, WorldListAction::Rename(id));
            assert_eq!(typed(&app).as_deref(), Some("Green Hills"));
            let texts = texts_in_submenus(&mut app);
            for wanted in [RENAME_TITLE, SAVE_NAME_LABEL, CANCEL_LABEL] {
                assert!(texts.iter().any(|t| t == wanted), "{wanted}: {texts:?}");
            }
            assert!(
                texts.iter().any(|t| t.starts_with("Green Hills")),
                "the field shows the name: {texts:?}"
            );
            assert_eq!(
                titles_of_rows(&mut app),
                ["Green Hills"],
                "the row stays as it is behind the dialog"
            );
        }

        #[test]
        fn renaming_in_the_list_changes_the_title_and_keeps_the_file() {
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aB3dE9xK", "aB3dE9xK");
            let mut app = app_with_folder(&folder);
            let Some(id) = id else { return };
            assert_eq!(titles_of_rows(&mut app), ["aB3dE9xK"]);
            activate(&mut app, WorldListAction::Rename(id));
            clear_field(&mut app);
            type_text(&mut app, "Zoë's world: #2");
            activate(&mut app, WorldListAction::SaveName);
            app.update();
            assert_eq!(titles_of_rows(&mut app), ["Zoë's world: #2"]);
            assert_eq!(files(&folder), vec!["aB3dE9xK.wlworld".to_owned()]);
        }

        #[test]
        fn a_renamed_world_is_shown_with_its_new_name_after_the_list_is_opened_again() {
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aB3dE9xK", "Old name");
            let Some(id) = id else { return };
            {
                let mut app = app_with_folder(&folder);
                activate(&mut app, WorldListAction::Rename(id));
                clear_field(&mut app);
                type_text(&mut app, "New name");
                // Enter in the field presses Save.
                tap(&mut app, KeyCode::Enter);
            }
            // A new start of the game reads the name from the save.
            let mut app = app_with_folder(&folder);
            assert_eq!(titles_of_rows(&mut app), ["New name"]);
            assert_eq!(files(&folder), vec!["aB3dE9xK.wlworld".to_owned()]);
        }

        #[test]
        fn an_empty_name_is_refused_and_the_field_stays_open() {
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aaaaaaaa", "Kept");
            let mut app = app_with_folder(&folder);
            let Some(id) = id else { return };
            activate(&mut app, WorldListAction::Rename(id));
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
            activate(&mut app, WorldListAction::Rename(id));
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
            activate(&mut app, WorldListAction::Rename(id));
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
                activate(&mut app, WorldListAction::Rename(id));
                clear_field(&mut app);
                type_text(&mut app, "Thrown away");
                if leave == 0 {
                    activate(&mut app, WorldListAction::CancelRename);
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
                assert_eq!(titles_of_rows(&mut app), ["Kept"]);
            }
        }

        #[test]
        fn while_renaming_the_keys_type_and_do_not_move_the_selection() {
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aaaaaaaa", "A");
            let mut app = app_with_folder(&folder);
            let Some(id) = id else { return };
            activate(&mut app, WorldListAction::Rename(id));
            assert_eq!(selection(&app), WorldListAction::NameField);
            tap(&mut app, KeyCode::ArrowDown);
            tap(&mut app, KeyCode::Space);
            assert_eq!(selection(&app), WorldListAction::NameField);
            assert!(typed(&app).is_some(), "Space does not press Save");
        }

        /// The texts of the open dialog.
        fn texts_in_the_dialog(app: &mut App) -> Vec<String> {
            let mut dialogs = app.world_mut().query_filtered::<Entity, With<ListDialog>>();
            let dialogs: Vec<Entity> = dialogs.iter(app.world()).collect();
            let mut texts = app.world_mut().query::<&Text>();
            let mut children = app.world_mut().query::<&Children>();
            let (texts, children) = (texts.query(app.world()), children.query(app.world()));
            dialogs
                .into_iter()
                .flat_map(|dialog| children.iter_descendants(dialog))
                .filter_map(|node| texts.get(node).ok())
                .map(|text| text.0.clone())
                .collect()
        }

        #[test]
        fn a_failed_rename_leaves_the_dialog_open_and_says_why_in_it() {
            // Issue #978; no spec says what a failed rename shows.
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aaaaaaaa", "Kept");
            let mut app = app_with_folder(&folder);
            let file = id.and_then(|id| folder.world_file(&id));
            let (Some(id), Some(file)) = (id, file) else {
                return;
            };
            activate(&mut app, WorldListAction::Rename(id));
            type_text(&mut app, " no more");
            assert!(std::fs::write(&file, b"damaged").is_ok());
            tap(&mut app, KeyCode::Enter);
            assert_eq!(typed(&app).as_deref(), Some("Kept no more"));
            let problem = app.world().resource::<WorldList>().problem.clone();
            assert!(problem.is_some(), "the rename failed");
            let texts = texts_in_the_dialog(&mut app);
            assert!(
                texts.iter().any(|t| Some(t) == problem.as_ref()),
                "{texts:?}"
            );
            type_text(&mut app, "!");
            assert_eq!(
                typed(&app).as_deref(),
                Some("Kept no more!"),
                "the player can go on typing"
            );
            tap(&mut app, BACK_KEY);
            assert_eq!(titles_of_rows(&mut app), ["Kept"]);
            assert_eq!(app.world().resource::<WorldList>().problem, None);
            assert_eq!(std::fs::read(&file).ok().as_deref(), Some(&b"damaged"[..]));
        }

        #[test]
        fn tab_moves_through_the_rename_dialog_and_enter_on_cancel_keeps_the_name() {
            // specification/INTERFACE.md, Controls and their states: the
            // keyboard acts on the focused control only.
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aaaaaaaa", "Kept");
            let mut app = app_with_folder(&folder);
            let Some(id) = id else { return };
            activate(&mut app, WorldListAction::Rename(id));
            type_text(&mut app, "!");
            for wanted in [
                WorldListAction::CancelRename,
                WorldListAction::SaveName,
                WorldListAction::NameField,
                WorldListAction::CancelRename,
            ] {
                tap(&mut app, KeyCode::Tab);
                assert_eq!(selection(&app), wanted);
            }
            type_text(&mut app, "x");
            assert_eq!(typed(&app).as_deref(), Some("Kept!"), "not in the field");
            tap(&mut app, KeyCode::Enter);
            assert_eq!(typed(&app), None, "the dialog is closed");
            assert_eq!(texts_in_the_dialog(&mut app), Vec::<String>::new());
            assert_eq!(titles_of_rows(&mut app), ["Kept"]);
            assert_eq!(selection(&app), WorldListAction::Rename(id));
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
                "the dialog asks: {texts:?}"
            );
            assert!(
                texts.iter().any(|text| text == DELETE_WARNING),
                "it says what is lost: {texts:?}"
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
            assert_eq!(titles_of_rows(&mut app), ["Kept"]);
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
                    // Keep it is selected when the dialog asks.
                    1 => tap(&mut app, KeyCode::Enter),
                    _ => tap(&mut app, BACK_KEY),
                }
                app.update();
                assert_eq!(files(&folder), vec!["aaaaaaaa.wlworld".to_owned()]);
                assert_eq!(open_buttons(&mut app), vec![id]);
                let texts = texts_in_submenus(&mut app);
                assert!(!texts.contains(&delete_question("Kept")), "{texts:?}");
                assert_eq!(screen(&app), Some(MenuScreen::WorldList));
            }
        }

        #[test]
        fn while_the_dialog_asks_no_other_button_can_be_pressed() {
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
            assert_eq!(selection(&app), WorldListAction::Rename(first));
            tap(&mut app, KeyCode::ArrowDown);
            assert_eq!(selection(&app), WorldListAction::Rename(second));
            tap(&mut app, KeyCode::ArrowRight);
            assert_eq!(selection(&app), WorldListAction::Delete(second));
            tap(&mut app, KeyCode::ArrowDown);
            assert_eq!(selection(&app), WorldListAction::NewWorld);
            tap(&mut app, KeyCode::ArrowLeft);
            assert_eq!(selection(&app), WorldListAction::Back);
            tap(&mut app, KeyCode::ArrowDown);
            assert_eq!(selection(&app), WorldListAction::Open(first), "round");
            tap(&mut app, KeyCode::ArrowUp);
            tap(&mut app, KeyCode::ArrowRight);
            assert_eq!(selection(&app), WorldListAction::NewWorld);
            tap(&mut app, KeyCode::ArrowUp);
            assert_eq!(
                selection(&app),
                WorldListAction::Open(second),
                "from the foot to the row itself"
            );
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
        fn a_row_shows_the_seed_and_the_version_of_its_world() {
            // specification/MENUS.md, The world list: the seed, so the player
            // can share it, and the version. The save is written with seed 7
            // by this version of the game.
            let (folder, _guard) = scratch();
            let id = save_world(&folder, "aaaaaaaa", "Green Hills");
            assert!(id.is_some(), "saved");
            let mut app = app_with_folder(&folder);
            let details = lines_of_rows::<RowDetails>(&mut app).concat();
            let version = format!("Version {}", game_version());
            assert!(details.starts_with("Seed 7 "), "{details}");
            assert!(details.ends_with(&version), "{details}");
        }

        #[test]
        fn only_the_selected_row_has_a_play_button() {
            // specification/INTERFACE.md, World list. The row stays the
            // selected one while one of its other buttons is selected.
            let (folder, _guard) = scratch();
            let first = save_world(&folder, "aaaaaaaa", "First");
            let second = save_world(&folder, "bbbbbbbb", "Second");
            let mut app = app_with_folder(&folder);
            let mut shown = |key| {
                tap(&mut app, key);
                let mut buttons = app.world_mut().query::<(&PlayButton, &Visibility)>();
                let shown: Vec<WorldId> = buttons
                    .iter(app.world())
                    .filter(|(_, visibility)| **visibility != Visibility::Hidden)
                    .map(|(button, _)| button.0)
                    .collect();
                shown
            };
            assert_eq!(shown(KeyCode::ArrowRight), Vec::from_iter(first));
            assert_eq!(shown(KeyCode::ArrowDown), Vec::from_iter(second));
            assert_eq!(shown(KeyCode::ArrowDown), [], "no row is selected");
        }

        #[test]
        fn the_buttons_of_a_row_are_round_with_a_picture_each_and_no_word() {
            // specification/INTERFACE.md, World list; the sizes are from
            // game-mechanics/INTERFACE.md, Interface: shapes.
            let (folder, _guard) = scratch();
            let saved = save_world(&folder, "aaaaaaaa", "Home");
            assert!(saved.is_some(), "the world is saved");
            let Some(id) = saved else { return };
            let mut app = laid_out_menu(1.0, Vec2::new(1280.0, 720.0), folder);
            activate(&mut app, MenuAction::SavedWorlds);
            (0..3).for_each(|_| app.update());
            let mut buttons = app.world_mut().query::<(
                &WorldListAction,
                &ButtonKind,
                &ComputedNode,
                &UiGlobalTransform,
                &Children,
            )>();
            let mut seen: Vec<_> = buttons
                .iter(app.world())
                .filter(|(action, kind, ..)| {
                    let of_the_row = [
                        WorldListAction::Open(id),
                        WorldListAction::Rename(id),
                        WorldListAction::Delete(id),
                    ];
                    of_the_row.contains(action) && **kind != ButtonKind::Row
                })
                .map(|(action, _, node, at, held)| (at.translation.x, *action, node, held))
                .collect();
            seen.sort_by(|a, b| a.0.total_cmp(&b.0));
            let order: Vec<_> = seen.iter().map(|(_, action, ..)| *action).collect();
            assert_eq!(
                order,
                [
                    WorldListAction::Open(id),
                    WorldListAction::Rename(id),
                    WorldListAction::Delete(id)
                ],
                "from left to right"
            );
            let mut pictures = Vec::new();
            for (_, action, node, held) in &seen {
                assert_eq!(node.size, Vec2::splat(36.0), "{action:?}");
                let corner = node.border_radius.top_left;
                assert!(corner.x.min(corner.y) >= 18.0, "{action:?} is round");
                for part in held.iter() {
                    let part = app.world().entity(part);
                    assert!(!part.contains::<Text>(), "{action:?} shows no word");
                    let size = part.get::<ComputedNode>().map(|node| node.size);
                    assert_eq!(size, Some(Vec2::splat(16.0)), "{action:?}: its picture");
                    pictures.extend(part.get::<ImageNode>().map(|p| p.image.clone()));
                }
            }
            for pair in seen.windows(2) {
                assert_eq!(pair[1].0 - pair[0].0, 36.0 + 8.0, "8 apart");
            }
            assert_eq!(pictures.len(), 3, "a picture each");
            pictures.dedup();
            assert_eq!(pictures.len(), 3, "three different pictures");
        }

        #[test]
        fn a_row_that_scrolls_under_the_resting_pointer_is_not_selected() {
            // specification/INTERFACE.md, Controls and their states: the
            // keyboard acts on the focused control. Rows that the keys scroll
            // under a resting pointer do not take that away.
            use bevy::window::PrimaryWindow;
            let (folder, _guard) = scratch();
            let first = save_world(&folder, "aaaaaaaa", "First");
            let second = save_world(&folder, "bbbbbbbb", "Second");
            let mut app = app_with_folder(&folder);
            let (Some(first), Some(second)) = (first, second) else {
                return;
            };
            let window = app.world_mut().spawn((Window::default(), PrimaryWindow));
            let window = window.id();
            let point = |app: &mut App, at: Vec2| {
                if let Some(mut window) = app.world_mut().get_mut::<Window>(window) {
                    window.set_cursor_position(Some(at));
                }
            };
            point(&mut app, Vec2::splat(300.0));
            app.update();
            let mut rows = app.world_mut().query::<(Entity, &WorldListAction)>();
            let under: Vec<Entity> = rows
                .iter(app.world())
                .filter(|(_, action)| **action == WorldListAction::Open(second))
                .map(|(row, _)| row)
                .collect();
            for row in under {
                app.world_mut().entity_mut(row).insert(Hovered(true));
            }
            app.update();
            let selected = WorldListAction::Open(first);
            assert_eq!(selection(&app), selected, "the pointer rests");
            point(&mut app, Vec2::splat(310.0));
            app.update();
            let selected = WorldListAction::Open(second);
            assert_eq!(selection(&app), selected, "the pointer moved on the row");
        }

        #[test]
        fn new_world_opens_its_screen_and_back_returns_to_the_list() {
            // specification/MENUS.md, The world list and Submenus: the way
            // back leads to the menu a submenu came from.
            let (folder, _guard) = scratch();
            assert!(save_world(&folder, "aaaaaaaa", "Kept").is_some());
            let mut app = app_with_folder(&folder);
            for leave in [0, 1] {
                activate(&mut app, WorldListAction::NewWorld);
                app.update();
                assert_eq!(screen(&app), Some(MenuScreen::NewWorld));
                if leave == 0 {
                    activate(&mut app, NewWorldAction::Back);
                } else {
                    tap(&mut app, BACK_KEY);
                }
                app.update();
                assert_eq!(screen(&app), Some(MenuScreen::WorldList));
                assert_eq!(selection(&app), WorldListAction::NewWorld);
            }
        }

        #[test]
        fn the_list_and_the_dialogs_fit_the_window_and_every_row_can_be_reached() {
            // specification/INTERFACE.md, The look: a panel is never cut off,
            // down to the smallest window. game-mechanics/INTERFACE.md,
            // Interface: screens: five rows are visible, so the sixth of
            // eight worlds is the first the list has to scroll for.
            let (folder, _guard) = scratch();
            // As many mods as a world can have, all missing, with names of wide letters.
            let mods: Vec<_> = (0..64)
                .map(|at| format!("{at:02}{}", "W".repeat(253)))
                .collect();
            for at in 0..8 {
                let id = format!("aaaaaaa{at}");
                assert!(save_world_with(&folder, &id, &"W".repeat(32), &mods).is_some());
            }
            for size in [crate::app::SMALLEST_WINDOW, Vec2::new(1280.0, 720.0)] {
                let mut app = laid_out_menu(1.0, size, folder.clone());
                activate(&mut app, MenuAction::SavedWorlds);
                for _ in 0..3 {
                    app.update();
                }
                let window = Rect::from_corners(Vec2::ZERO, size);
                let place = |app: &mut App, wanted| {
                    place_of::<WorldListAction>(app, |action| *action == wanted)
                        .map(|(place, _)| place)
                        .unwrap_or(Rect::EMPTY)
                };
                for button in [WorldListAction::Back, WorldListAction::NewWorld] {
                    let button = place(&mut app, button);
                    assert!(inside(button, window), "{button:?} in {window:?}");
                }
                let area = place_of::<WorldRows>(&mut app, |_| true);
                assert!(area.is_some(), "the list is laid out");
                let Some((area, _)) = area else { return };
                assert!(inside(area, window), "{area:?} in {window:?}");
                let worlds = app.world().resource::<WorldList>().worlds.clone();
                for (at, world) in worlds.iter().enumerate() {
                    let row = place(&mut app, WorldListAction::Open(world.id));
                    let seen = inside(row, area);
                    assert_eq!(
                        seen,
                        at < 5,
                        "row {at} before the list scrolls: {row:?} in {area:?}"
                    );
                }
                for world in &worlds {
                    app.world_mut().resource_mut::<WorldList>().selection =
                        WorldListAction::Open(world.id);
                    app.world_mut().resource_mut::<WorldList>().reveal = true;
                    for _ in 0..2 {
                        app.update();
                    }
                    let row = place(&mut app, WorldListAction::Open(world.id));
                    assert!(inside(row, area), "{row:?} in {area:?} at {size}");
                }
                let Some(world) = worlds.first() else { return };
                for (open, cancel, confirm) in [
                    (
                        WorldListAction::Delete(world.id),
                        WorldListAction::CancelDelete,
                        WorldListAction::ConfirmDelete,
                    ),
                    (
                        WorldListAction::Rename(world.id),
                        WorldListAction::CancelRename,
                        WorldListAction::SaveName,
                    ),
                    (
                        WorldListAction::Open(world.id),
                        WorldListAction::CancelOpen,
                        WorldListAction::OpenAnyway,
                    ),
                ] {
                    activate(&mut app, open);
                    for _ in 0..2 {
                        app.update();
                    }
                    for button in [cancel, confirm] {
                        let button = place(&mut app, button);
                        assert!(inside(button, window), "{button:?} in {window:?}");
                    }
                    activate(&mut app, cancel);
                }
            }
        }
    }
}

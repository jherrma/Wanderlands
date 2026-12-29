//! The main menu (`specification/MENUS.md`, The main menu): a glass
//! column on the left, on top of the drawn scene (`super::scene`), with the
//! game's name, the **Continue** button with the last played world under it, or
//! **New world** when there is none, the **Saved worlds**, **Multiplayer**, **Settings**
//! and **Quit** buttons, and the version number in a corner. Quit, and closing the
//! window, ask for a short confirmation first.

use bevy::{prelude::*, ui_widgets::Activate, window::WindowCloseRequested};

use super::buttons::column_button;
pub(super) use super::buttons::menu_button;
use super::fit::{fit_window, full_size};
use super::navigation::{
    self, press_selected_on_confirm, select_hovered, selection_step, show_button_state, stepped,
};
use super::pause_menu::{AfterSave, SaveInProgress, finish_save};
use super::settings_page::SETTINGS_LABEL;
use super::world_list::{continue_world, last_played_label};
use crate::app_state::{AppState, WINDOW_TITLE};
use crate::controls::{Action, Controls};
use crate::glass::{GLASS_EDGE, Glass, GlassKind, glass_panel};
use crate::save::{LastPlayed, last_played};
use crate::storage::{DataFolder, WorldId};
use crate::text::font::{interface_text, painted_text};
use crate::theme::{
    BUTTON_WIDTH, Fill, PANEL_CORNER, Paint, SPACE_BUTTONS, SPACE_GROUPS, SPACE_SMALL, TextStyle,
};

/// The label of the button that opens the last played world.
pub const CONTINUE_LABEL: &str = "Continue";
/// The label of the button that starts a new world.
pub const NEW_WORLD_LABEL: &str = "New world";
/// The label of the button that opens the world list.
pub const SAVED_WORLDS_LABEL: &str = "Saved worlds";
/// The label of the button that opens the Multiplayer screen, and the name of that.
pub const MULTIPLAYER_LABEL: &str = "Multiplayer";
/// The label of the button of debug builds that makes a world for tuning
/// world generation (`specification/MENUS.md`, Debug world generation),
/// recorded in `FEATURE-NAMES.md`.
#[cfg(debug_assertions)]
pub const DEBUG_WORLDGEN_LABEL: &str = "Debug Worldgeneration";
/// The label of the button that closes the game.
pub const QUIT_LABEL: &str = "Quit";
/// The question of the quit confirmation and its two answers.
pub const QUIT_QUESTION: &str = "Quit the game?";
pub const CONFIRM_QUIT_LABEL: &str = "Quit";
pub const KEEP_PLAYING_LABEL: &str = "Back";

/// The version number, as the game's package states it.
pub fn version_text() -> String {
    format!("Version {}", env!("CARGO_PKG_VERSION"))
}

/// The width of the column and its distance from the edges of the screen
/// (`game-mechanics/INTERFACE.md`, Interface: screens).
const PANEL_WIDTH: f32 = 380.0;
const PANEL_AWAY: f32 = 56.0;
/// The room beside the buttons, which are narrower than the column.
const COLUMN_PADDING: f32 = (PANEL_WIDTH - BUTTON_WIDTH) / 2.0;
/// The room above and under the game's name and under the lines of the last
/// played world, beyond the space between two buttons, and the distance of the
/// version number from the corner, as the approved mockups draw them.
const ABOVE_NAME: f32 = 4.0;
const UNDER_NAME: f32 = 62.0;
const UNDER_WORLD: f32 = 21.0;
const VERSION_AWAY: Vec2 = Vec2::new(24.0, 20.0);
/// The smallest window that holds the column at full size, with the room
/// around it.
const COLUMN_NEEDS: Vec2 = Vec2::new(PANEL_WIDTH + 2.0 * PANEL_AWAY, 720.0);

/// What a main menu button does when the player activates it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    /// Open the last played world, which has this id.
    Continue(WorldId),
    NewWorld,
    SavedWorlds,
    Multiplayer,
    Settings,
    Quit,
    /// Debug builds only: makes a world for tuning world generation.
    #[cfg(debug_assertions)]
    DebugWorldGen,
    ConfirmQuit,
    KeepPlaying,
}

impl MenuAction {
    /// The group of buttons the action belongs to.
    fn layer(self) -> MenuLayer {
        match self {
            MenuAction::Continue(_)
            | MenuAction::NewWorld
            | MenuAction::SavedWorlds
            | MenuAction::Multiplayer
            | MenuAction::Settings
            | MenuAction::Quit => MenuLayer::Main,
            #[cfg(debug_assertions)]
            MenuAction::DebugWorldGen => MenuLayer::Main,
            MenuAction::ConfirmQuit | MenuAction::KeepPlaying => MenuLayer::QuitDialog,
        }
    }
}

/// The buttons of each group, in the order the selection moves through them.
/// **Continue** takes the place of **New world** when there is a last played
/// world.
#[cfg(not(debug_assertions))]
const MAIN_BUTTONS: [MenuAction; 5] = [
    MenuAction::NewWorld,
    MenuAction::SavedWorlds,
    MenuAction::Multiplayer,
    MenuAction::Settings,
    MenuAction::Quit,
];
/// In a debug build the column ends with the debug world generation
/// button, under Quit.
#[cfg(debug_assertions)]
const MAIN_BUTTONS: [MenuAction; 6] = [
    MenuAction::NewWorld,
    MenuAction::SavedWorlds,
    MenuAction::Multiplayer,
    MenuAction::Settings,
    MenuAction::Quit,
    MenuAction::DebugWorldGen,
];
const DIALOG_BUTTONS: [MenuAction; 2] = [MenuAction::ConfirmQuit, MenuAction::KeepPlaying];

/// The group of buttons the player is choosing from: the menu column, or the
/// quit confirmation on top of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MenuLayer {
    #[default]
    Main,
    QuitDialog,
}

impl MenuLayer {
    fn buttons(self) -> &'static [MenuAction] {
        match self {
            MenuLayer::Main => &MAIN_BUTTONS,
            MenuLayer::QuitDialog => &DIALOG_BUTTONS,
        }
    }
}

/// The selected button: the one a confirm key presses.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuSelection {
    pub layer: MenuLayer,
    pub action: MenuAction,
    /// The first button of the column: **Continue** or **New world**.
    primary: MenuAction,
}

impl Default for MenuSelection {
    fn default() -> Self {
        Self {
            layer: MenuLayer::Main,
            action: MenuAction::NewWorld,
            primary: MenuAction::NewWorld,
        }
    }
}

impl MenuSelection {
    /// The selection moved `step` buttons on within its group, wrapping round.
    fn moved(self, step: isize) -> Self {
        let buttons: Vec<MenuAction> = self
            .layer
            .buttons()
            .iter()
            .map(|button| match button {
                MenuAction::NewWorld => self.primary,
                button => *button,
            })
            .collect();
        Self {
            action: stepped(&buttons, self.action, step),
            ..self
        }
    }
}

impl navigation::MenuSelection for MenuSelection {
    type Action = MenuAction;

    fn selected(&self) -> MenuAction {
        self.action
    }

    fn select(&mut self, action: MenuAction) {
        self.action = action;
    }

    /// Only the buttons of the group the player is choosing from: the
    /// column, or the quit confirmation on top of it.
    fn is_open(&self, action: &MenuAction) -> bool {
        action.layer() == self.layer
    }
}

/// Which screen of the main menu is open: the column itself, or a submenu
/// on top of it. The scene stays behind every one of them until play
/// starts (`specification/MENUS.md`, Submenus).
#[derive(SubStates, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[source(AppState = AppState::MainMenu)]
pub enum MenuScreen {
    #[default]
    Column,
    WorldList,
    Settings,
    /// The keys and buttons, which the settings open (`super::bindings_page`).
    KeysAndButtons,
    /// The new world screen (`super::new_world`).
    NewWorld,
    /// The servers to join (`super::servers`).
    Multiplayer,
}

/// The root of the quit confirmation.
#[derive(Component)]
struct QuitDialog;

/// The root of the column and the version number.
#[derive(Component)]
struct ColumnScreen;

/// The column of the main menu, a glass panel.
#[derive(Component)]
pub struct MenuColumn;

/// The version number in the corner.
#[derive(Component)]
pub struct VersionNumber;

pub struct MainMenuPlugin;

impl Plugin for MainMenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_sub_state::<MenuScreen>()
            .init_resource::<MenuSelection>()
            .add_message::<WindowCloseRequested>()
            .add_systems(OnEnter(AppState::MainMenu), select_primary)
            .add_systems(OnEnter(MenuScreen::Column), spawn_column)
            .add_systems(OnExit(MenuScreen::Column), full_size)
            .add_systems(
                Update,
                (
                    select_hovered::<MenuSelection>,
                    navigate_with_keys,
                    show_button_state::<MenuSelection>,
                    fit_window(COLUMN_NEEDS),
                )
                    .chain()
                    .run_if(in_state(MenuScreen::Column)),
            )
            // A save that ends in this frame must know that the window was
            // closed.
            .add_systems(Update, ask_before_closing.before(finish_save))
            .add_observer(on_menu_action);
    }
}

/// Entering the main menu starts with its primary button selected.
fn select_primary(mut selection: ResMut<MenuSelection>) {
    *selection = MenuSelection::default();
}

/// Lays the column out, anew when the player comes back from a submenu, which
/// may have renamed or deleted the last played world.
fn spawn_column(
    mut commands: Commands,
    folder: Option<Res<DataFolder>>,
    mut selection: ResMut<MenuSelection>,
    old: Query<Entity, With<ColumnScreen>>,
) {
    for old in &old {
        commands.entity(old).despawn();
    }
    let world = folder.and_then(|folder| last_played(&folder));
    let primary = world
        .as_ref()
        .map_or(MenuAction::NewWorld, |world| MenuAction::Continue(world.id));
    if selection.action == selection.primary {
        selection.action = primary;
    }
    selection.primary = primary;
    commands
        .spawn((
            ColumnScreen,
            DespawnOnExit(AppState::MainMenu),
            Node {
                width: percent(100),
                height: percent(100),
                // The column is only as tall as what it holds.
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|screen| {
            screen
                .spawn((
                    MenuColumn,
                    Glass::new(GlassKind::Panel),
                    Node {
                        width: px(PANEL_WIDTH),
                        margin: UiRect::all(px(PANEL_AWAY)),
                        padding: UiRect::all(px(COLUMN_PADDING - GLASS_EDGE)),
                        border: UiRect::all(px(GLASS_EDGE)),
                        border_radius: BorderRadius::all(px(PANEL_CORNER)),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(SPACE_BUTTONS),
                        flex_shrink: 0.0,
                        ..default()
                    },
                ))
                .with_children(|column| fill_column(column, world.as_ref()));
            screen.spawn((
                VersionNumber,
                Text::new(version_text()),
                painted_text(TextStyle::Hint, Paint::OnWorld),
                Node {
                    position_type: PositionType::Absolute,
                    right: px(VERSION_AWAY.x),
                    bottom: px(VERSION_AWAY.y),
                    ..default()
                },
            ));
        });
}

/// What the column holds, from top to bottom.
fn fill_column(column: &mut ChildSpawnerCommands, world: Option<&LastPlayed>) {
    column.spawn((
        Text::new(WINDOW_TITLE),
        interface_text(TextStyle::GameName),
        Node {
            margin: UiRect {
                top: px(ABOVE_NAME),
                bottom: px(UNDER_NAME),
                ..default()
            },
            ..default()
        },
    ));
    match world {
        Some(world) => {
            column.spawn(column_button(
                MenuAction::Continue(world.id),
                CONTINUE_LABEL,
            ));
            column.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(2),
                    margin: UiRect::bottom(px(UNDER_WORLD)),
                    overflow: Overflow::clip(),
                    flex_shrink: 0.0,
                    ..default()
                },
                children![
                    (
                        Text::new(&world.name),
                        interface_text(TextStyle::Switch),
                        TextLayout::no_wrap(),
                    ),
                    (
                        Text::new(last_played_label(world.played)),
                        painted_text(TextStyle::Hint, Paint::SecondaryText),
                        TextLayout::no_wrap(),
                    ),
                ],
            ));
        }
        None => {
            column.spawn(column_button(MenuAction::NewWorld, NEW_WORLD_LABEL));
        }
    }
    column.spawn(column_button(MenuAction::SavedWorlds, SAVED_WORLDS_LABEL));
    column.spawn(column_button(MenuAction::Multiplayer, MULTIPLAYER_LABEL));
    column.spawn(column_button(MenuAction::Settings, SETTINGS_LABEL));
    column.spawn(column_button(MenuAction::Quit, QUIT_LABEL));
    #[cfg(debug_assertions)]
    column.spawn(column_button(
        MenuAction::DebugWorldGen,
        DEBUG_WORLDGEN_LABEL,
    ));
}

/// Shows the quit confirmation, with **Back** selected, so that a key held
/// down or a second click by mistake does not close the game.
fn open_quit_dialog(commands: &mut Commands, selection: &mut MenuSelection) {
    if selection.layer == MenuLayer::QuitDialog {
        return;
    }
    *selection = MenuSelection {
        layer: MenuLayer::QuitDialog,
        action: MenuAction::KeepPlaying,
        ..*selection
    };
    commands.spawn((
        QuitDialog,
        DespawnOnExit(AppState::MainMenu),
        GlobalZIndex(10),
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
            glass_panel(
                Glass::new(GlassKind::Panel).over(Paint::BehindDialog),
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(SPACE_GROUPS),
                    ..default()
                },
            ),
            children![
                (
                    Text::new(QUIT_QUESTION),
                    interface_text(TextStyle::PanelTitle)
                ),
                (
                    Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: px(SPACE_SMALL),
                        ..default()
                    },
                    children![
                        menu_button(MenuAction::ConfirmQuit, CONFIRM_QUIT_LABEL),
                        menu_button(MenuAction::KeepPlaying, KEEP_PLAYING_LABEL),
                    ],
                ),
            ],
        )],
    ));
}

fn close_quit_dialog(
    commands: &mut Commands,
    selection: &mut MenuSelection,
    dialogs: &Query<Entity, With<QuitDialog>>,
) {
    for dialog in dialogs {
        commands.entity(dialog).despawn();
    }
    *selection = MenuSelection {
        layer: MenuLayer::Main,
        action: MenuAction::Quit,
        ..*selection
    };
}

/// The arrow keys and Tab move the selection; Enter and Space press the
/// selected button; the back key closes the quit confirmation.
fn navigate_with_keys(
    mut commands: Commands,
    controls: Controls,
    mut selection: ResMut<MenuSelection>,
    buttons: Query<(Entity, &MenuAction)>,
    dialogs: Query<Entity, With<QuitDialog>>,
) {
    let step = selection_step(&controls, true);
    if step != 0 {
        *selection = selection.moved(step);
    }
    if controls.just_pressed(Action::Cancel) && selection.layer == MenuLayer::QuitDialog {
        close_quit_dialog(&mut commands, &mut selection, &dialogs);
        return;
    }
    press_selected_on_confirm(&mut commands, &controls, &buttons, &selection.action);
}

/// Closing the window on the main menu asks first, as **Quit** does. During
/// play the game closes at once, without saving, but a save under way is
/// written first (`specification/MENUS.md`, Starting and leaving play).
fn ask_before_closing(
    mut commands: Commands,
    mut requests: MessageReader<WindowCloseRequested>,
    state: Res<State<AppState>>,
    next_screen: Option<ResMut<NextState<MenuScreen>>>,
    mut selection: ResMut<MenuSelection>,
    saving: Option<ResMut<SaveInProgress>>,
    mut exit: MessageWriter<AppExit>,
) {
    if requests.read().count() == 0 {
        return;
    }
    match state.get() {
        // From a submenu, back to the column first, so the confirmation
        // is not hidden under the submenu.
        AppState::MainMenu => {
            if let Some(mut next_screen) = next_screen {
                next_screen.set(MenuScreen::Column);
            }
            open_quit_dialog(&mut commands, &mut selection);
        }
        AppState::InGame => match saving {
            Some(mut saving) => saving.1 = AfterSave::CloseGame,
            None => {
                exit.write(AppExit::Success);
            }
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn on_menu_action(
    activate: On<Activate>,
    mut commands: Commands,
    folder: Option<Res<DataFolder>>,
    actions: Query<&MenuAction>,
    dialogs: Query<Entity, With<QuitDialog>>,
    mut selection: ResMut<MenuSelection>,
    screen: Option<Res<State<MenuScreen>>>,
    mut next_screen: ResMut<NextState<MenuScreen>>,
    mut exit: MessageWriter<AppExit>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    // A button under the quit confirmation cannot be pressed.
    if action.layer() != selection.layer {
        return;
    }
    // Nor can a button of the column under a submenu.
    if action.layer() == MenuLayer::Main
        && screen.is_some_and(|screen| *screen.get() != MenuScreen::Column)
    {
        return;
    }
    selection.action = *action;
    match action {
        // A world that cannot be opened, or not without asking, stays closed; the
        // player sees the list.
        MenuAction::Continue(id) => {
            if !continue_world(&mut commands, folder.as_deref(), *id) {
                next_screen.set(MenuScreen::WorldList);
            }
        }
        // The new world screen, where the player chooses the game mode and
        // the difficulty (issue #524) and starts the world.
        MenuAction::NewWorld => next_screen.set(MenuScreen::NewWorld),
        MenuAction::SavedWorlds => next_screen.set(MenuScreen::WorldList),
        MenuAction::Multiplayer => next_screen.set(MenuScreen::Multiplayer),
        MenuAction::Settings => next_screen.set(MenuScreen::Settings),
        MenuAction::Quit => open_quit_dialog(&mut commands, &mut selection),
        // A world in creative mode that is never saved, made at once
        // without the new world screen; the debug world generation tool
        // takes it over (`crate::debug_worldgen`).
        #[cfg(debug_assertions)]
        MenuAction::DebugWorldGen => {
            commands.insert_resource(crate::world::new_world::NewWorldSettings {
                game_mode: crate::modes::GameMode::Creative,
                ..default()
            });
            commands.insert_resource(crate::save::open_world::UnsavedWorld);
            commands.insert_resource(crate::debug_worldgen::DebugWorldGen);
            commands.set_state(AppState::InGame);
        }
        MenuAction::ConfirmQuit => {
            exit.write(AppExit::Success);
        }
        MenuAction::KeepPlaying => close_quit_dialog(&mut commands, &mut selection, &dialogs),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::message::Messages;
    use bevy::picking::hover::Hovered;
    use bevy::state::app::StatesPlugin;

    use crate::save::last_played::{
        note_played,
        scratch::{Scratch, at},
    };

    fn menu_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_state::<AppState>()
            .add_plugins(MainMenuPlugin);
        app.update();
        app
    }

    fn button(app: &mut App, wanted: MenuAction) -> Option<Entity> {
        let mut buttons = app.world_mut().query::<(Entity, &MenuAction)>();
        buttons
            .iter(app.world())
            .find(|(_, action)| **action == wanted)
            .map(|(entity, _)| entity)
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

    /// Activates a button, as a click does.
    fn activate(app: &mut App, action: MenuAction) {
        let entity = button(app, action);
        assert!(entity.is_some(), "the menu shows {action:?}");
        if let Some(entity) = entity {
            app.world_mut().trigger(Activate { entity });
        }
        app.update();
    }

    fn selected(app: &App) -> MenuAction {
        app.world().resource::<MenuSelection>().action
    }

    fn state(app: &App) -> AppState {
        *app.world().resource::<State<AppState>>().get()
    }

    fn quits(app: &App) -> bool {
        !app.world().resource::<Messages<AppExit>>().is_empty()
    }

    fn dialog_open(app: &mut App) -> bool {
        let mut dialogs = app.world_mut().query_filtered::<(), With<QuitDialog>>();
        dialogs.iter(app.world()).count() > 0
    }

    /// The texts of the column and the corner, from top to bottom.
    fn texts_from_the_top(app: &mut App) -> Vec<String> {
        fn below(world: &World, node: Entity, found: &mut Vec<String>) {
            found.extend(world.get::<Text>(node).map(|text| text.0.clone()));
            for child in world.get::<Children>(node).into_iter().flatten() {
                below(world, *child, found);
            }
        }
        let mut screens = app
            .world_mut()
            .query_filtered::<Entity, With<ColumnScreen>>();
        let screens: Vec<Entity> = screens.iter(app.world()).collect();
        let mut found = Vec::new();
        for screen in screens {
            below(app.world(), screen, &mut found);
        }
        found
    }

    /// The texts on the screen, in the order they were spawned.
    fn texts(app: &mut App) -> Vec<String> {
        let mut texts = app.world_mut().query::<&Text>();
        texts.iter(app.world()).map(|text| text.0.clone()).collect()
    }

    #[test]
    fn the_menu_shows_the_name_the_buttons_and_the_version_and_no_other_line() {
        // specification/INTERFACE.md, Main menu: the name, the buttons and
        // the version; no line describes the game, and none names a key.
        let mut app = menu_app();
        let mut wanted = vec![
            WINDOW_TITLE.to_owned(),
            NEW_WORLD_LABEL.to_owned(),
            SAVED_WORLDS_LABEL.to_owned(),
            MULTIPLAYER_LABEL.to_owned(),
            SETTINGS_LABEL.to_owned(),
            QUIT_LABEL.to_owned(),
            version_text(),
        ];
        #[cfg(debug_assertions)]
        wanted.insert(6, DEBUG_WORLDGEN_LABEL.to_owned());
        assert_eq!(texts_from_the_top(&mut app), wanted);
    }

    #[test]
    fn a_controller_reaches_quit_takes_it_back_and_quits() {
        // specification/MENUS.md, The main menu: the d-pad and the left stick
        // move the selection, the bottom face button presses it and the right
        // one goes back one step.
        use crate::controls::simulated::{connect, push_stick, tap as press};
        let mut app = menu_app();
        // Too short a time for a held direction to go on.
        let frame = std::time::Duration::from_millis(10);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(frame));
        let pad = connect(&mut app);
        press(&mut app, pad, GamepadButton::DPadDown);
        assert_eq!(selected(&app), MenuAction::SavedWorlds);
        for wanted in [
            MenuAction::Multiplayer,
            MenuAction::Settings,
            MenuAction::Quit,
        ] {
            push_stick(&mut app, pad, true, Vec2::NEG_Y);
            (0..5).for_each(|_| app.update());
            assert_eq!(selected(&app), wanted, "one button for each push");
            push_stick(&mut app, pad, true, Vec2::ZERO);
            app.update();
        }
        press(&mut app, pad, GamepadButton::South);
        assert!(dialog_open(&mut app));
        press(&mut app, pad, GamepadButton::East);
        assert!(!dialog_open(&mut app) && !quits(&app), "back one step");
        press(&mut app, pad, GamepadButton::South);
        assert_eq!(selected(&app), MenuAction::KeepPlaying);
        press(&mut app, pad, GamepadButton::DPadUp);
        press(&mut app, pad, GamepadButton::South);
        assert!(quits(&app));
    }

    /// The menu of a player whose data is in `folder`.
    fn menu_app_with(folder: &DataFolder) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(folder.clone())
            .init_state::<AppState>()
            .add_plugins((MainMenuPlugin, crate::menu::world_list::WorldListPlugin));
        app.update();
        app
    }

    #[test]
    fn continue_shows_the_last_played_world_and_opens_it() {
        // specification/MENUS.md, The main menu, and Starting and leaving
        // play.
        let folder = Scratch::new("menu-continue");
        let time = at(1_000_000_000);
        let other = folder.save("bbbbbbbb", "Other", 200);
        let id = folder.save("aaaaaaaa", "Green Valley", 100);
        assert!(other.is_some() && id.is_some(), "the worlds are saved");
        let Some(id) = id else { return };
        note_played(folder.folder(), id, time);
        let mut app = menu_app_with(folder.folder());
        let shown = texts_from_the_top(&mut app);
        assert_eq!(
            shown[..5],
            [
                WINDOW_TITLE.to_owned(),
                CONTINUE_LABEL.to_owned(),
                "Green Valley".to_owned(),
                last_played_label(Some(time)),
                SAVED_WORLDS_LABEL.to_owned(),
            ],
            "{shown:?}"
        );
        assert!(!shown.contains(&NEW_WORLD_LABEL.to_owned()), "{shown:?}");
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::ArrowUp);
        assert_eq!(selected(&app), MenuAction::Continue(id));
        tap(&mut app, KeyCode::Enter);
        assert_eq!(state(&app), AppState::InGame);
        let open = app.world().get_resource::<crate::save::OpenWorld>();
        assert_eq!(open.and_then(|open| open.id), Some(id));
    }

    #[test]
    fn new_world_takes_the_place_of_continue_once_the_last_played_world_is_deleted() {
        // specification/MENUS.md, The main menu.
        let folder = Scratch::new("menu-deleted");
        let other = folder.save("bbbbbbbb", "Other", 200);
        let id = folder.save("aaaaaaaa", "Green Valley", 100);
        assert!(other.is_some() && id.is_some(), "the worlds are saved");
        let Some(id) = id else { return };
        note_played(folder.folder(), id, at(300));
        let mut app = menu_app_with(folder.folder());
        assert_eq!(selected(&app), MenuAction::Continue(id));
        open_screen(&mut app, MenuScreen::WorldList);
        assert!(crate::save::delete_saved_world(folder.folder(), id).is_ok());
        open_screen(&mut app, MenuScreen::Column);
        let shown = texts_from_the_top(&mut app);
        assert_eq!(shown[1..3], [NEW_WORLD_LABEL, SAVED_WORLDS_LABEL]);
        assert_eq!(selected(&app), MenuAction::NewWorld);
    }

    #[test]
    fn the_column_fits_the_smallest_window() {
        // specification/INTERFACE.md, The look: every panel fits fully
        // inside the window, down to the smallest window, and is never cut
        // off.
        let folder = Scratch::new("menu-fits");
        assert!(folder.save("aaaaaaaa", "Green Valley", 100).is_some());
        let window = crate::app::SMALLEST_WINDOW;
        let mut app = crate::menu::laid_out_menu(1.0, window, folder.folder().clone());
        app.update();
        app.update();
        let mut nodes = app.world_mut().query::<(
            &ComputedNode,
            &UiGlobalTransform,
            Has<MenuColumn>,
            Has<MenuAction>,
        )>();
        let boxes: Vec<(Rect, bool, bool)> = nodes
            .iter(app.world())
            .map(|(node, at, column, button)| {
                let place = Rect::from_center_size(at.translation, node.size);
                (place, column, button)
            })
            .collect();
        let column = boxes.iter().find(|(_, column, _)| *column);
        assert!(column.is_some(), "the column is laid out");
        let Some((column, ..)) = column else { return };
        let inside =
            |inner: &Rect, outer: &Rect| outer.contains(inner.min) && outer.contains(inner.max);
        let screen = Rect::from_corners(Vec2::ZERO, window);
        assert!(inside(column, &screen), "{column:?} in {screen:?}");
        let buttons: Vec<&Rect> = boxes.iter().filter(|b| b.2).map(|b| &b.0).collect();
        assert_eq!(buttons.len(), MAIN_BUTTONS.len());
        for button in buttons {
            assert!(inside(button, column), "{button:?} in {column:?}");
        }
    }

    #[test]
    fn the_column_ends_a_margin_below_its_last_button_and_stands_centred() {
        // specification/INTERFACE.md, Main menu: only as tall as what it
        // holds needs, at the left, centred from top to bottom.
        let empty = Scratch::new("menu-height-empty");
        let played = Scratch::new("menu-height-played");
        assert!(played.save("aaaaaaaa", "Green Valley", 100).is_some());
        let size = Vec2::new(1280.0, 900.0);
        for (what, folder) in [("New world", &empty), ("Continue", &played)] {
            let mut app = crate::menu::laid_out_menu(1.0, size, folder.folder().clone());
            app.update();
            app.update();
            let column = crate::menu::place_of::<MenuColumn>(&mut app, |_| true);
            let last = MAIN_BUTTONS[MAIN_BUTTONS.len() - 1];
            let last = crate::menu::place_of::<MenuAction>(&mut app, |action| *action == last);
            assert!(column.is_some() && last.is_some(), "{what}: laid out");
            let (Some((column, _)), Some((last, _))) = (column, last) else {
                return;
            };
            let (below, beside) = (column.max.y - last.max.y, last.min.x - column.min.x);
            assert!(
                (below - beside).abs() <= 1.0,
                "{what}: {below} below the last button, {beside} beside it"
            );
            let (above, under) = (column.min.y, size.y - column.max.y);
            assert!(
                (above - under).abs() <= 1.0,
                "{what}: {above} above the column, {under} under it"
            );
            assert!(column.center().x < size.x / 2.0, "{what}: at the left");
        }
    }

    #[test]
    fn the_selected_button_and_no_other_is_filled_with_the_accent() {
        // specification/INTERFACE.md, Controls and their states: the focused
        // button is filled entirely with the accent colour, with a white
        // label; every button that is not selected is glass, the primary one
        // too.
        use crate::settings::{ColourScheme, Settings};
        for scheme in ColourScheme::ALL {
            let mut app = menu_app();
            app.add_plugins((crate::theme::ThemePlugin, crate::menu::ControlsPlugin));
            app.world_mut().resource_mut::<Settings>().colour_scheme = scheme;
            app.update();
            for _ in MAIN_BUTTONS {
                let mut buttons = app
                    .world_mut()
                    .query::<(&MenuAction, &BackgroundColor, &Children)>();
                for (action, fill, label) in buttons.iter(app.world()) {
                    let label = app.world().get::<TextColor>(label[0]).map(|ink| ink.0);
                    let green = fill.0 == Paint::Accent.colour(scheme);
                    let white = label == Some(Paint::OnAccent.colour(scheme));
                    let wanted = *action == selected(&app);
                    assert_eq!((green, white), (wanted, wanted), "{action:?} in {scheme:?}");
                }
                tap(&mut app, KeyCode::ArrowDown);
            }
        }
    }

    #[test]
    fn the_arrow_keys_move_the_selection_through_the_buttons() {
        let mut app = menu_app();
        assert_eq!(
            selected(&app),
            MenuAction::NewWorld,
            "the first is selected"
        );
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(selected(&app), MenuAction::SavedWorlds);
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(selected(&app), MenuAction::Multiplayer);
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(selected(&app), MenuAction::Settings);
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(selected(&app), MenuAction::Quit);
        tap(&mut app, KeyCode::ArrowUp);
        assert_eq!(selected(&app), MenuAction::Settings);
    }

    #[test]
    fn pointing_at_a_button_selects_it() {
        let mut app = menu_app();
        let saved = button(&mut app, MenuAction::SavedWorlds);
        assert!(saved.is_some(), "the menu shows Saved worlds");
        if let Some(saved) = saved {
            app.world_mut().entity_mut(saved).insert(Hovered(true));
        }
        app.update();
        assert_eq!(selected(&app), MenuAction::SavedWorlds);
    }

    #[test]
    fn settings_opens_the_settings_page() {
        // `specification/MENUS.md`, Settings: a submenu of the main menu
        // (issue #497).
        let mut app = menu_app();
        activate(&mut app, MenuAction::Settings);
        assert_eq!(screen(&app), Some(MenuScreen::Settings));
    }

    #[test]
    fn activating_new_world_opens_the_new_world_screen() {
        // `specification/MENUS.md`, Starting and leaving play: the world
        // starts from the new world screen, not at once.
        let mut app = menu_app();
        activate(&mut app, MenuAction::NewWorld);
        assert_eq!(screen(&app), Some(MenuScreen::NewWorld));
        assert_eq!(state(&app), AppState::MainMenu);
    }

    #[test]
    fn leaving_the_main_menu_removes_its_buttons() {
        let mut app = menu_app();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        assert!(button(&mut app, MenuAction::NewWorld).is_none());
    }

    #[test]
    fn quit_asks_for_confirmation_first() {
        let mut app = menu_app();
        activate(&mut app, MenuAction::Quit);
        assert!(!quits(&app), "the game does not close at once");
        assert!(dialog_open(&mut app), "a confirmation is shown");
        assert!(texts(&mut app).iter().any(|text| text == QUIT_QUESTION));
    }

    #[test]
    fn confirming_quit_closes_the_game() {
        let mut app = menu_app();
        activate(&mut app, MenuAction::Quit);
        activate(&mut app, MenuAction::ConfirmQuit);
        assert!(quits(&app));
    }

    #[test]
    fn backing_out_of_quit_keeps_the_game_open() {
        let mut app = menu_app();
        activate(&mut app, MenuAction::Quit);
        activate(&mut app, MenuAction::KeepPlaying);
        assert!(!quits(&app));
        assert!(!dialog_open(&mut app), "the confirmation is gone");
        assert_eq!(state(&app), AppState::MainMenu);
    }

    #[test]
    fn escape_closes_the_quit_confirmation() {
        let mut app = menu_app();
        activate(&mut app, MenuAction::Quit);
        tap(&mut app, KeyCode::Escape);
        assert!(!quits(&app));
        assert!(!dialog_open(&mut app));
    }

    #[test]
    fn the_keyboard_alone_can_quit_after_confirming() {
        let mut app = menu_app();
        tap(&mut app, KeyCode::ArrowUp);
        // In a debug build the debug world generation button is the last
        // of the column, under Quit (`specification/MENUS.md`, Debug world
        // generation).
        #[cfg(debug_assertions)]
        {
            assert_eq!(
                selected(&app),
                MenuAction::DebugWorldGen,
                "the selection wraps round"
            );
            tap(&mut app, KeyCode::ArrowUp);
        }
        assert_eq!(
            selected(&app),
            MenuAction::Quit,
            "the selection wraps round"
        );
        tap(&mut app, KeyCode::Enter);
        assert!(!quits(&app), "not without confirming");
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(selected(&app), MenuAction::ConfirmQuit);
        tap(&mut app, KeyCode::Enter);
        assert!(quits(&app));
    }

    #[test]
    fn the_buttons_under_the_confirmation_cannot_be_pressed() {
        let mut app = menu_app();
        activate(&mut app, MenuAction::Quit);
        activate(&mut app, MenuAction::NewWorld);
        assert_eq!(screen(&app), Some(MenuScreen::Column));
    }

    #[test]
    fn closing_the_window_asks_for_confirmation_first() {
        let mut app = menu_app();
        let window = app.world_mut().spawn_empty().id();
        app.world_mut()
            .write_message(WindowCloseRequested { window });
        app.update();
        assert!(!quits(&app), "the game does not close at once");
        assert!(dialog_open(&mut app), "a confirmation is shown");
    }

    /// Opens a screen of the main menu, as its button does.
    fn open_screen(app: &mut App, screen: MenuScreen) {
        app.world_mut()
            .resource_mut::<NextState<MenuScreen>>()
            .set(screen);
        app.update();
    }

    fn screen(app: &App) -> Option<MenuScreen> {
        app.world()
            .get_resource::<State<MenuScreen>>()
            .map(|screen| *screen.get())
    }

    #[test]
    fn the_column_buttons_cannot_be_pressed_while_a_submenu_is_open() {
        let mut app = menu_app();
        open_screen(&mut app, MenuScreen::WorldList);
        activate(&mut app, MenuAction::NewWorld);
        assert_eq!(screen(&app), Some(MenuScreen::WorldList));
    }

    #[test]
    fn closing_the_window_in_a_submenu_goes_back_and_asks_for_confirmation() {
        let mut app = menu_app();
        open_screen(&mut app, MenuScreen::WorldList);
        let window = app.world_mut().spawn_empty().id();
        app.world_mut()
            .write_message(WindowCloseRequested { window });
        app.update();
        app.update();
        assert!(!quits(&app), "the game does not close at once");
        assert!(dialog_open(&mut app), "a confirmation is shown");
        assert_eq!(
            screen(&app),
            Some(MenuScreen::Column),
            "the confirmation is not hidden under the submenu"
        );
    }

    // Documented keys of the menu: Space and the keypad's Enter press the
    // selected button, as Enter does.
    #[test]
    fn space_and_the_keypad_enter_press_the_selected_button() {
        for key in [KeyCode::Space, KeyCode::NumpadEnter] {
            let mut app = menu_app();
            tap(&mut app, key);
            assert_eq!(screen(&app), Some(MenuScreen::NewWorld), "{key:?}");
        }
    }
}

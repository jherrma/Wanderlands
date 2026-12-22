//! The main menu (`specification/MENUS.md`, The main menu): a glass
//! panel on the left, on top of the example world, with the game's
//! name, one line describing the game, the **New world**, **Saved worlds**,
//! **Settings** and **Quit** buttons, and the version number in a corner. Quit, and
//! closing the window, ask for a short confirmation first.
//!
//! The example world behind it is shown by the world area while the main
//! menu is open; this file holds only the interface on top of it.

use bevy::{prelude::*, ui_widgets::Activate, window::WindowCloseRequested};

pub(super) use super::buttons::menu_button;
use super::navigation::{
    self, press_selected_on_confirm, select_hovered, selection_step, show_button_state, stepped,
};
use super::settings_page::SETTINGS_LABEL;
use super::submenu::BACK_KEY;
use crate::app_state::{AppState, WINDOW_TITLE};
use crate::glass::{Glass, GlassKind, glass_panel};
use crate::text::font::{interface_text, painted_text};
use crate::theme::{
    BUTTON_WIDTH, Fill, Paint, SPACE_BUTTONS, SPACE_GROUPS, SPACE_SMALL, TextStyle,
};

/// The line under the game's name that describes the game, restated from
/// `specification/PRODUCT.md` (What Wanderlands is).
pub const DESCRIPTION: &str = "Explore, gather, build and craft in a world made of blocks.";
/// The label of the button that starts a new world.
pub const NEW_WORLD_LABEL: &str = "New world";
/// The label of the button that opens the world list.
pub const SAVED_WORLDS_LABEL: &str = "Saved worlds";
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

/// The width of the panel and its distance from the left edge of the window
/// (`game-mechanics/INTERFACE.md`, Interface: main menu).
const PANEL_WIDTH: f32 = 380.0;
const PANEL_LEFT: f32 = 56.0;

/// What a main menu button does when the player activates it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    NewWorld,
    SavedWorlds,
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
            MenuAction::NewWorld
            | MenuAction::SavedWorlds
            | MenuAction::Settings
            | MenuAction::Quit => MenuLayer::Main,
            #[cfg(debug_assertions)]
            MenuAction::DebugWorldGen => MenuLayer::Main,
            MenuAction::ConfirmQuit | MenuAction::KeepPlaying => MenuLayer::QuitDialog,
        }
    }
}

/// The buttons of each group, in the order the selection moves through them.
#[cfg(not(debug_assertions))]
const MAIN_BUTTONS: [MenuAction; 4] = [
    MenuAction::NewWorld,
    MenuAction::SavedWorlds,
    MenuAction::Settings,
    MenuAction::Quit,
];
/// In a debug build the column ends with the debug world generation
/// button, under Quit.
#[cfg(debug_assertions)]
const MAIN_BUTTONS: [MenuAction; 5] = [
    MenuAction::NewWorld,
    MenuAction::SavedWorlds,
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
}

impl Default for MenuSelection {
    fn default() -> Self {
        Self {
            layer: MenuLayer::Main,
            action: MenuAction::NewWorld,
        }
    }
}

impl MenuSelection {
    /// The selection moved `step` buttons on within its group, wrapping round.
    fn moved(self, step: isize) -> Self {
        Self {
            action: stepped(self.layer.buttons(), self.action, step),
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
/// on top of it. The example world runs on behind every one of them until
/// play starts (`specification/MENUS.md`, Submenus).
#[derive(SubStates, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[source(AppState = AppState::MainMenu)]
pub enum MenuScreen {
    #[default]
    Column,
    WorldList,
    Settings,
    /// The new world screen (`super::new_world`).
    NewWorld,
}

/// The root of the quit confirmation.
#[derive(Component)]
struct QuitDialog;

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
            .add_systems(OnEnter(AppState::MainMenu), spawn_main_menu)
            .add_systems(
                Update,
                (
                    select_hovered::<MenuSelection>,
                    navigate_with_keys,
                    show_button_state::<MenuSelection>,
                )
                    .chain()
                    .run_if(in_state(MenuScreen::Column)),
            )
            .add_systems(Update, ask_before_closing)
            .add_observer(on_menu_action);
    }
}

fn spawn_main_menu(mut commands: Commands, mut selection: ResMut<MenuSelection>) {
    *selection = MenuSelection::default();
    let root = commands.spawn((
        DespawnOnExit(AppState::MainMenu),
        Node {
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            ..default()
        },
        children![
            (
                MenuColumn,
                glass_panel(
                    Glass::new(GlassKind::Panel),
                    Node {
                        width: px(PANEL_WIDTH),
                        margin: UiRect::left(px(PANEL_LEFT)),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(SPACE_BUTTONS),
                        flex_shrink: 0.0,
                        ..default()
                    },
                ),
                children![
                    (
                        Text::new(WINDOW_TITLE),
                        interface_text(TextStyle::GameName),
                        Node {
                            width: px(BUTTON_WIDTH),
                            ..default()
                        },
                    ),
                    (
                        Text::new(DESCRIPTION),
                        painted_text(TextStyle::Label, Paint::SecondaryText),
                        Node {
                            width: px(BUTTON_WIDTH),
                            margin: UiRect::bottom(px(SPACE_GROUPS)),
                            ..default()
                        },
                    ),
                    menu_button(MenuAction::NewWorld, NEW_WORLD_LABEL),
                    menu_button(MenuAction::SavedWorlds, SAVED_WORLDS_LABEL),
                    menu_button(MenuAction::Settings, SETTINGS_LABEL),
                    menu_button(MenuAction::Quit, QUIT_LABEL),
                ],
            ),
            (
                VersionNumber,
                Text::new(version_text()),
                painted_text(TextStyle::Hint, Paint::OnWorld),
                Node {
                    position_type: PositionType::Absolute,
                    right: px(12),
                    bottom: px(12),
                    ..default()
                },
            ),
        ],
    ));
    #[cfg(debug_assertions)]
    {
        // The debug button goes last into the column, under Quit.
        let root = root.id();
        commands.queue(move |world: &mut World| {
            let column = world
                .entity(root)
                .get::<Children>()
                .and_then(|children| children.first().copied());
            if let Some(column) = column {
                world
                    .entity_mut(column)
                    .with_child(menu_button(MenuAction::DebugWorldGen, DEBUG_WORLDGEN_LABEL));
            }
        });
    }
    #[cfg(not(debug_assertions))]
    let _ = root;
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
    };
}

/// The arrow keys and Tab move the selection; Enter and Space press the
/// selected button; the back key closes the quit confirmation.
fn navigate_with_keys(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut selection: ResMut<MenuSelection>,
    buttons: Query<(Entity, &MenuAction)>,
    dialogs: Query<Entity, With<QuitDialog>>,
) {
    let step = selection_step(&keys, true);
    if step != 0 {
        *selection = selection.moved(step);
    }
    if keys.just_pressed(BACK_KEY) && selection.layer == MenuLayer::QuitDialog {
        close_quit_dialog(&mut commands, &mut selection, &dialogs);
        return;
    }
    press_selected_on_confirm(&mut commands, &keys, &buttons, &selection.action);
}

/// Closing the window on the main menu asks first, as **Quit** does. During
/// play, where there is no quit confirmation yet, the game closes.
fn ask_before_closing(
    mut commands: Commands,
    mut requests: MessageReader<WindowCloseRequested>,
    state: Res<State<AppState>>,
    next_screen: Option<ResMut<NextState<MenuScreen>>>,
    mut selection: ResMut<MenuSelection>,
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
        AppState::InGame => {
            exit.write(AppExit::Success);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn on_menu_action(
    activate: On<Activate>,
    mut commands: Commands,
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
        // Until saved worlds exist there is never a last played world, so
        // the column offers New world (issue #81). It opens the new world
        // screen, where the player chooses the game mode and the difficulty
        // (issue #524) and starts the world.
        MenuAction::NewWorld => next_screen.set(MenuScreen::NewWorld),
        MenuAction::SavedWorlds => next_screen.set(MenuScreen::WorldList),
        MenuAction::Settings => next_screen.set(MenuScreen::Settings),
        MenuAction::Quit => open_quit_dialog(&mut commands, &mut selection),
        // A world in creative mode that is never saved, made at once
        // without the new world screen; the debug world generation tool
        // takes it over (`crate::debug_worldgen`).
        #[cfg(debug_assertions)]
        MenuAction::DebugWorldGen => {
            commands.insert_resource(crate::save::open_world::NewWorldSettings {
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

    /// The texts on the screen, in the order they were spawned.
    fn texts(app: &mut App) -> Vec<String> {
        let mut texts = app.world_mut().query::<&Text>();
        texts.iter(app.world()).map(|text| text.0.clone()).collect()
    }

    #[test]
    fn the_column_shows_name_description_and_buttons_from_top_to_bottom() {
        let mut app = menu_app();
        let shown = texts(&mut app);
        let order = [
            WINDOW_TITLE,
            DESCRIPTION,
            NEW_WORLD_LABEL,
            SAVED_WORLDS_LABEL,
            SETTINGS_LABEL,
            QUIT_LABEL,
        ];
        let places: Vec<Option<usize>> = order
            .iter()
            .map(|wanted| shown.iter().position(|text| text == wanted))
            .collect();
        assert!(places.iter().all(Option::is_some), "{shown:?}");
        assert!(places.is_sorted(), "top to bottom: {shown:?}");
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

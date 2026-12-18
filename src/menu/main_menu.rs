//! The main menu (`specification/MENUS.md`, The main menu): a column on the
//! left over a soft dark fade, on top of the example world, with the game's
//! name, one line describing the game, the **New world**, **Saved worlds**,
//! **Settings** and **Quit** buttons, and the version number in a corner. Quit, and
//! closing the window, ask for a short confirmation first.
//!
//! The example world behind it is shown by the world area while the main
//! menu is open; this file holds only the interface on top of it.

use bevy::{prelude::*, ui_widgets::Activate, window::WindowCloseRequested};

pub(super) use super::buttons::{button_colour, menu_button};
use super::navigation::{
    self, press_selected_on_confirm, select_hovered, selection_step, show_button_state, stepped,
};
use super::settings_page::SETTINGS_LABEL;
use super::submenu::BACK_KEY;
use crate::app_state::{AppState, WINDOW_TITLE};

use crate::text::font::interface_text;
use crate::theme::{
    BACKGROUND, EDGE_WIDTH, SPACE_BUTTONS, SPACE_GROUPS, SPACE_SMALL, TEXT_QUIET, corners, framed,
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

/// The colour of the selected button, the strongest of the menu
/// (`specification/MENUS.md`). The colours are those of `crate::theme`.
#[cfg(test)]
const BUTTON_SELECTED: Color = crate::theme::ACCENT;
/// The soft dark fade behind the column: dark at the left edge, gone at the
/// column's right edge.
const FADE_DARK: Color = Color::srgba(0.0, 0.0, 0.0, 0.72);
const FADE_CLEAR: Color = Color::srgba(0.0, 0.0, 0.0, 0.0);
/// The quiet colour of the description and of the version number.
const QUIET_TEXT: Color = TEXT_QUIET;
/// The panel of the quit confirmation, and the dimming around it.
const DIALOG_PANEL: Color = BACKGROUND;
const DIALOG_DIM: Color = Color::srgba(0.0, 0.0, 0.0, 0.5);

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

/// The column of the main menu, with the fade behind it.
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
            ..default()
        },
        children![
            (
                MenuColumn,
                Node {
                    width: px(560),
                    height: percent(100),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    padding: UiRect::left(px(64)),
                    row_gap: px(SPACE_BUTTONS),
                    ..default()
                },
                BackgroundGradient::from(LinearGradient::to_right(vec![
                    ColorStop::percent(FADE_DARK, 0),
                    ColorStop::percent(FADE_DARK, 50),
                    ColorStop::percent(FADE_CLEAR, 100),
                ])),
                children![
                    (Text::new(WINDOW_TITLE), interface_text(4.0)),
                    (
                        Text::new(DESCRIPTION),
                        interface_text(1.0),
                        TextColor(QUIET_TEXT),
                        Node {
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
                interface_text(1.0),
                TextColor(QUIET_TEXT),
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
        BackgroundColor(DIALOG_DIM),
        children![(
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::all(px(SPACE_GROUPS)),
                row_gap: px(SPACE_GROUPS),
                border: UiRect::all(px(EDGE_WIDTH)),
                border_radius: corners(),
                ..default()
            },
            framed(),
            BackgroundColor(DIALOG_PANEL),
            children![
                (Text::new(QUIT_QUESTION), interface_text(2.0)),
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
        // is not hidden under the submenu's solid background.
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
    use bevy::{picking::hover::Hovered, ui::Pressed};
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use bevy::ecs::message::Messages;
    use bevy::state::app::StatesPlugin;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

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

    fn colour(app: &mut App, action: MenuAction) -> Color {
        let mut buttons = app.world_mut().query::<(&MenuAction, &BackgroundColor)>();
        buttons
            .iter(app.world())
            .find(|(a, _)| **a == action)
            .map(|(_, colour)| colour.0)
            .unwrap_or(Color::NONE)
    }

    /// How strong a colour is: its saturation times its alpha, in HSL.
    fn strength(colour: Color) -> f32 {
        let hsla = Hsla::from(colour);
        hsla.saturation * hsla.alpha
    }

    /// The font settings of every text on the main menu.
    fn menu_text_fonts(app: &mut App) -> Vec<TextFont> {
        let mut texts = app.world_mut().query_filtered::<&TextFont, With<Text>>();
        texts.iter(app.world()).cloned().collect()
    }

    #[test]
    fn every_main_menu_text_uses_the_interface_font() {
        // The interface font replaces the engine's built-in font (`fonts`),
        // so a text shows in it exactly when it names no font of its own.
        let mut app = menu_app();
        activate(&mut app, MenuAction::Quit);
        let fonts = menu_text_fonts(&mut app);
        assert!(!fonts.is_empty(), "the main menu has text");
        for font in fonts {
            assert_eq!(font.font, FontSource::default(), "{font:?}");
        }
    }

    #[test]
    fn every_main_menu_text_size_is_a_whole_multiple_of_the_pixel_grid() {
        // TOOLS.md, Fonts: the Ark Pixel Font is sharp at whole multiples of
        // its 12 pixel grid. The scale the interface is drawn at keeps those
        // sizes whole in physical pixels (`fonts`), and the pixel font is not
        // smoothed.
        let mut app = menu_app();
        activate(&mut app, MenuAction::Quit);
        let fonts = menu_text_fonts(&mut app);
        assert!(!fonts.is_empty(), "the main menu has text");
        for font in fonts {
            assert!(
                matches!(font.font_size, FontSize::Px(size) if size > 0.0 && size % 12.0 == 0.0),
                "{:?} is not a whole multiple of 12 px",
                font.font_size
            );
            assert_eq!(font.font_smoothing, FontSmoothing::None, "{font:?}");
        }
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
    fn the_column_sits_on_the_left_over_a_dark_fade() {
        let mut app = menu_app();
        let mut columns = app
            .world_mut()
            .query_filtered::<(&Node, &BackgroundGradient), With<MenuColumn>>();
        let found: Vec<(Node, BackgroundGradient)> = columns
            .iter(app.world())
            .map(|(node, fade)| (node.clone(), fade.clone()))
            .collect();
        assert_eq!(found.len(), 1, "one menu column with a fade");
        let (node, fade) = &found[0];
        assert!(
            node.left == Val::Auto && node.position_type == PositionType::Relative,
            "the column starts at the left edge"
        );
        let linear = fade.0.first().and_then(|gradient| match gradient {
            Gradient::Linear(linear) => Some(linear.clone()),
            _ => None,
        });
        assert!(linear.is_some(), "the fade is a gradient across the column");
        if let Some(fade) = linear {
            assert_eq!(
                fade.angle,
                LinearGradient::TO_RIGHT,
                "it fades to the right"
            );
            let alphas: Vec<f32> = fade.stops.iter().map(|stop| stop.color.alpha()).collect();
            assert!(
                alphas.first() > Some(&0.0) && alphas.last() == Some(&0.0),
                "dark at the left, gone at the right: {alphas:?}"
            );
        }
    }

    #[test]
    fn the_version_number_sits_small_in_a_corner() {
        let mut app = menu_app();
        let mut versions = app
            .world_mut()
            .query_filtered::<(&Text, &TextFont, &Node), With<VersionNumber>>();
        let found: Vec<(String, TextFont, Node)> = versions
            .iter(app.world())
            .map(|(text, font, node)| (text.0.clone(), font.clone(), node.clone()))
            .collect();
        assert_eq!(found.len(), 1, "one version number");
        let (text, font, node) = &found[0];
        assert!(text.contains(env!("CARGO_PKG_VERSION")), "{text}");
        assert_eq!(node.position_type, PositionType::Absolute);
        assert!(
            node.right != Val::Auto && node.bottom != Val::Auto,
            "it is pinned to a corner"
        );
        let smallest = menu_text_fonts(&mut app)
            .iter()
            .filter_map(|font| match font.font_size {
                FontSize::Px(size) => Some(size),
                _ => None,
            })
            .fold(f32::MAX, f32::min);
        assert_eq!(font.font_size, FontSize::Px(smallest), "it is small");
    }

    #[test]
    fn the_selected_button_has_the_strongest_colour() {
        let mut app = menu_app();
        app.update();
        let selected = selected(&app);
        let strongest = strength(colour(&mut app, selected));
        for action in MAIN_BUTTONS.into_iter().filter(|a| *a != selected) {
            assert!(
                strongest > strength(colour(&mut app, action)),
                "{selected:?} is stronger than {action:?}"
            );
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
    fn the_selected_colour_follows_the_keyboard() {
        let mut app = menu_app();
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(colour(&mut app, MenuAction::SavedWorlds), BUTTON_SELECTED);
        assert_ne!(colour(&mut app, MenuAction::NewWorld), BUTTON_SELECTED);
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
    fn hovering_a_button_gives_visible_feedback() {
        // A hovered button is selected (pointing_at_a_button_selects_it), so
        // it takes the selected colour.
        let mut app = menu_app();
        app.update();
        let before = colour(&mut app, MenuAction::Quit);
        if let Some(entity) = button(&mut app, MenuAction::Quit) {
            app.world_mut().entity_mut(entity).insert(Hovered(true));
        }
        app.update();
        assert_ne!(colour(&mut app, MenuAction::Quit), before);
    }

    #[test]
    fn pressing_a_button_gives_visible_feedback() {
        let mut app = menu_app();
        app.update();
        let before = colour(&mut app, MenuAction::NewWorld);
        if let Some(entity) = button(&mut app, MenuAction::NewWorld) {
            app.world_mut().entity_mut(entity).insert(Pressed);
        }
        app.update();
        assert_ne!(colour(&mut app, MenuAction::NewWorld), before);
    }

    #[test]
    fn enter_presses_the_selected_button() {
        let mut app = menu_app();
        tap(&mut app, KeyCode::Enter);
        assert_eq!(
            screen(&app),
            Some(MenuScreen::NewWorld),
            "New world was pressed"
        );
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
    fn the_main_menu_opens_on_its_column() {
        let app = menu_app();
        assert_eq!(screen(&app), Some(MenuScreen::Column));
    }

    #[test]
    fn the_keys_do_not_move_the_column_selection_while_a_submenu_is_open() {
        // The submenu covers the column (`specification/MENUS.md`,
        // Submenus); the keys belong to the submenu.
        let mut app = menu_app();
        open_screen(&mut app, MenuScreen::WorldList);
        let before = selected(&app);
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(selected(&app), before);
    }

    #[test]
    fn enter_does_not_press_a_column_button_while_a_submenu_is_open() {
        let mut app = menu_app();
        open_screen(&mut app, MenuScreen::WorldList);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(
            screen(&app),
            Some(MenuScreen::WorldList),
            "New world was not pressed"
        );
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

    // Documented keys of the menu (`navigate_with_keys`): Tab and the right
    // arrow move the selection on, Shift+Tab and the left arrow move it back.
    #[test]
    fn tab_and_the_side_arrows_move_the_selection_too() {
        let mut app = menu_app();
        tap(&mut app, KeyCode::Tab);
        assert_eq!(selected(&app), MenuAction::SavedWorlds, "Tab moves on");
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(selected(&app), MenuAction::Settings, "right moves on");
        tap_with_shift(&mut app, KeyCode::Tab);
        assert_eq!(
            selected(&app),
            MenuAction::SavedWorlds,
            "Shift+Tab moves back"
        );
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(selected(&app), MenuAction::NewWorld, "left moves back");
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

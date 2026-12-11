//! The in-game menu, also called the pause menu (`specification/MENUS.md`,
//! The in-game menu): Escape opens it during play, on a solid background.
//!
//! A first step towards it (issue #32): it offers only **Resume**, which
//! closes it and returns to play, and **Exit**, which leaves the world and
//! returns to the main menu. Exit does not save the world: saving is not
//! written yet. Escape also closes the menu, as it closes every submenu.
//!
//! While the menu is open the world is paused: it stays exactly as it was
//! when the menu opened and goes on from there when the menu closes.

use bevy::{picking::hover::Hovered, prelude::*, ui::Pressed, ui_widgets::Activate};

use super::main_menu::{DIALOG_PANEL, button_colour, menu_button};
use crate::app_state::{AppState, PauseState, playing};
use crate::storage::DataFolder;
use crate::text::font::interface_text;

/// The label of the button that closes the menu and returns to play.
pub const RESUME_LABEL: &str = "Resume";
/// The label of the button that leaves the world for the main menu.
pub const EXIT_LABEL: &str = "Exit";

/// The red error text at the bottom of the menu when the data folder cannot
/// be written (`specification/MENUS.md`, The in-game menu).
pub const CANNOT_SAVE_TEXT: &str = "The world cannot be saved: the data folder cannot be written.";
/// The colour of an error text.
pub const ERROR_RED: Color = Color::srgb(0.9, 0.15, 0.15);

/// The error text at the bottom of the menu.
#[derive(Component)]
pub struct CannotSaveText;

/// What a button of the in-game menu does when the player activates it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseAction {
    Resume,
    Exit,
}

/// The buttons, in the order the selection moves through them.
const PAUSE_BUTTONS: [PauseAction; 2] = [PauseAction::Resume, PauseAction::Exit];

/// The selected button of the in-game menu: the one a confirm key presses.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PauseSelection(pub PauseAction);

impl Default for PauseSelection {
    fn default() -> Self {
        Self(PauseAction::Resume)
    }
}

impl PauseSelection {
    /// The selection moved `step` buttons on, wrapping round.
    fn moved(self, step: isize) -> Self {
        let count = PAUSE_BUTTONS.len() as isize;
        let here = PAUSE_BUTTONS
            .iter()
            .position(|action| *action == self.0)
            .unwrap_or(0) as isize;
        let next = (here + step).rem_euclid(count.max(1)) as usize;
        Self(PAUSE_BUTTONS.get(next).copied().unwrap_or(self.0))
    }
}

/// The root of the in-game menu: the solid background and its buttons.
#[derive(Component)]
pub struct PauseMenu;

pub struct PauseMenuPlugin;

impl Plugin for PauseMenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_sub_state::<PauseState>()
            .init_resource::<PauseSelection>()
            .add_systems(Update, open_on_escape.run_if(playing))
            .add_systems(
                OnEnter(PauseState::Paused),
                (spawn_pause_menu, stop_game_time),
            )
            // Also when the player leaves the world from the menu.
            .add_systems(OnExit(PauseState::Paused), run_game_time)
            .add_systems(
                Update,
                (select_hovered, navigate_with_keys, show_button_state)
                    .chain()
                    .run_if(in_state(PauseState::Paused)),
            )
            .add_observer(on_pause_action);
    }
}

/// Escape during play opens the in-game menu (`specification/CONTROLS.md`).
fn open_on_escape(keys: Res<ButtonInput<KeyCode>>, mut next: ResMut<NextState<PauseState>>) {
    if keys.just_pressed(KeyCode::Escape) {
        next.set(PauseState::Paused);
    }
}

/// While the menu is open the world is paused: game time stands still, so
/// the game tick does not run and nothing that moves with game time moves.
/// Real time, which the menu itself uses, runs on.
fn stop_game_time(time: Option<ResMut<Time<Virtual>>>) {
    if let Some(mut time) = time {
        time.pause();
    }
}

/// Game time runs on from where it stood when the menu opened.
fn run_game_time(time: Option<ResMut<Time<Virtual>>>) {
    if let Some(mut time) = time {
        time.unpause();
    }
}

fn spawn_pause_menu(
    mut commands: Commands,
    mut selection: ResMut<PauseSelection>,
    data_folder: Option<Res<DataFolder>>,
) {
    *selection = PauseSelection::default();
    let menu = commands.spawn((
        PauseMenu,
        DespawnOnExit(PauseState::Paused),
        GlobalZIndex(10),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(16),
            ..default()
        },
        // A submenu has a solid background: nothing of the game shows
        // through it (`specification/MENUS.md`, Submenus).
        BackgroundColor(DIALOG_PANEL),
        children![
            menu_button(PauseAction::Resume, RESUME_LABEL),
            menu_button(PauseAction::Exit, EXIT_LABEL),
        ],
    ));
    let menu = menu.id();
    if data_folder.is_some_and(|folder| !folder.can_save()) {
        commands.entity(menu).with_child(cannot_save_text());
    }
}

/// The red error text, at the bottom of the menu and outside the column of
/// buttons.
fn cannot_save_text() -> impl Bundle {
    (
        CannotSaveText,
        Node {
            position_type: PositionType::Absolute,
            bottom: px(24),
            ..default()
        },
        Text::new(CANNOT_SAVE_TEXT),
        interface_text(1.0),
        TextColor(ERROR_RED),
    )
}

/// Pointing at a button selects it, so the mouse and the keyboard always
/// agree on the selected button.
fn select_hovered(
    buttons: Query<(&PauseAction, &Hovered), Changed<Hovered>>,
    mut selection: ResMut<PauseSelection>,
) {
    for (action, hovered) in &buttons {
        if hovered.get() && selection.0 != *action {
            selection.0 = *action;
        }
    }
}

/// The arrow keys and Tab move the selection; Enter and Space press the
/// selected button; Escape closes the menu, as Resume does.
fn navigate_with_keys(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut selection: ResMut<PauseSelection>,
    buttons: Query<(Entity, &PauseAction)>,
    mut next: ResMut<NextState<PauseState>>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        next.set(PauseState::Playing);
        return;
    }
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if keys.any_just_pressed([KeyCode::ArrowDown, KeyCode::ArrowRight])
        || (keys.just_pressed(KeyCode::Tab) && !shift)
    {
        *selection = selection.moved(1);
    }
    if keys.any_just_pressed([KeyCode::ArrowUp, KeyCode::ArrowLeft])
        || (keys.just_pressed(KeyCode::Tab) && shift)
    {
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
    selection: Res<PauseSelection>,
    mut buttons: Query<(&PauseAction, &Hovered, Has<Pressed>, &mut BackgroundColor)>,
) {
    for (action, hovered, pressed, mut colour) in &mut buttons {
        let wanted = button_colour(selection.0 == *action, hovered.get(), pressed);
        colour.set_if_neq(BackgroundColor(wanted));
    }
}

fn on_pause_action(
    activate: On<Activate>,
    actions: Query<&PauseAction>,
    mut selection: ResMut<PauseSelection>,
    mut next_pause: ResMut<NextState<PauseState>>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    selection.0 = *action;
    match action {
        PauseAction::Resume => next_pause.set(PauseState::Playing),
        // Leaves the world without saving it: saving is not written yet
        // (issues #34 and #73).
        PauseAction::Exit => next_state.set(AppState::MainMenu),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use crate::tick::TICK;

    /// How many game ticks have run: a stand-in for every part of the world
    /// that moves on with the tick.
    #[derive(Resource, Default)]
    struct Ticks(u32);

    fn count_tick(mut ticks: ResMut<Ticks>) {
        ticks.0 += 1;
    }

    /// A test app in a world, with the in-game menu closed. Each update
    /// lasts one game tick.
    fn app_in_the_world() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Ticks>()
            .init_state::<AppState>()
            .add_plugins(PauseMenuPlugin)
            .add_systems(FixedUpdate, count_tick);
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    /// A test app in a world, with the in-game menu opened by Escape.
    fn app_with_the_menu_open() -> App {
        let mut app = app_in_the_world();
        tap(&mut app, KeyCode::Escape);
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

    fn button(app: &mut App, wanted: PauseAction) -> Option<Entity> {
        let mut buttons = app.world_mut().query::<(Entity, &PauseAction)>();
        buttons
            .iter(app.world())
            .find(|(_, action)| **action == wanted)
            .map(|(entity, _)| entity)
    }

    /// Activates a button, as a click does.
    fn activate(app: &mut App, action: PauseAction) {
        let entity = button(app, action);
        assert!(entity.is_some(), "the menu shows {action:?}");
        if let Some(entity) = entity {
            app.world_mut().trigger(Activate { entity });
        }
        app.update();
    }

    fn state(app: &App) -> AppState {
        *app.world().resource::<State<AppState>>().get()
    }

    /// Whether the in-game menu is open: the pause state says so and the
    /// menu is on screen.
    fn menu_open(app: &mut App) -> bool {
        let paused = app
            .world()
            .get_resource::<State<PauseState>>()
            .is_some_and(|pause| *pause.get() == PauseState::Paused);
        let mut menus = app.world_mut().query_filtered::<(), With<PauseMenu>>();
        let shown = menus.iter(app.world()).count() > 0;
        assert_eq!(paused, shown, "the menu is shown exactly while paused");
        paused
    }

    /// The game ticks that run during `updates` frames.
    fn ticks_during(app: &mut App, updates: u32) -> u32 {
        let before = app.world().resource::<Ticks>().0;
        for _ in 0..updates {
            app.update();
        }
        app.world().resource::<Ticks>().0 - before
    }

    fn texts(app: &mut App) -> Vec<String> {
        let mut texts = app.world_mut().query::<&Text>();
        texts.iter(app.world()).map(|text| text.0.clone()).collect()
    }

    #[test]
    fn a_world_starts_with_the_menu_closed() {
        let mut app = app_in_the_world();
        assert!(!menu_open(&mut app));
    }

    #[test]
    fn escape_during_play_opens_the_menu() {
        let mut app = app_with_the_menu_open();
        assert!(menu_open(&mut app));
        assert_eq!(state(&app), AppState::InGame, "the world stays open");
    }

    #[test]
    fn the_menu_offers_resume_and_exit_in_that_order() {
        // The operator's scope for this first step of issue #32: Resume
        // (the spec's name, `specification/MENUS.md`) and Exit only.
        let mut app = app_with_the_menu_open();
        assert_eq!(texts(&mut app), vec!["Resume", "Exit"]);
    }

    #[test]
    fn the_menu_covers_the_game_with_a_solid_background() {
        let mut app = app_with_the_menu_open();
        let mut menus = app
            .world_mut()
            .query_filtered::<(&Node, &BackgroundColor), With<PauseMenu>>();
        let found: Vec<(Node, BackgroundColor)> = menus
            .iter(app.world())
            .map(|(node, colour)| (node.clone(), *colour))
            .collect();
        assert_eq!(found.len(), 1, "one in-game menu");
        let (node, colour) = &found[0];
        assert_eq!(
            (node.width, node.height),
            (percent(100), percent(100)),
            "it covers the whole screen"
        );
        assert_eq!(colour.0.alpha(), 1.0, "nothing shows through it");
    }

    #[test]
    fn resume_closes_the_menu_and_returns_to_play() {
        let mut app = app_with_the_menu_open();
        activate(&mut app, PauseAction::Resume);
        assert!(!menu_open(&mut app));
        assert_eq!(state(&app), AppState::InGame);
    }

    #[test]
    fn escape_closes_the_menu_and_returns_to_play() {
        let mut app = app_with_the_menu_open();
        tap(&mut app, KeyCode::Escape);
        assert!(!menu_open(&mut app));
        assert_eq!(state(&app), AppState::InGame);
    }

    #[test]
    fn escape_opens_the_menu_again_after_resume() {
        let mut app = app_with_the_menu_open();
        activate(&mut app, PauseAction::Resume);
        tap(&mut app, KeyCode::Escape);
        assert!(menu_open(&mut app));
    }

    #[test]
    fn exit_leaves_the_world_for_the_main_menu() {
        let mut app = app_with_the_menu_open();
        activate(&mut app, PauseAction::Exit);
        assert_eq!(state(&app), AppState::MainMenu);
        assert!(!menu_open(&mut app), "the in-game menu is gone");
    }

    #[test]
    fn the_game_tick_runs_during_play() {
        // The counterpart of the next test: without the menu the tick runs.
        let mut app = app_in_the_world();
        assert!(ticks_during(&mut app, 10) > 0);
    }

    #[test]
    fn the_game_tick_stops_while_the_menu_is_open() {
        // The operator's decision for this step of issue #32: the world is
        // paused while the menu is open (`specification/FOOD-AND-HUNGER.md`
        // also lets nothing of game time pass while the game is paused).
        let mut app = app_with_the_menu_open();
        assert_eq!(ticks_during(&mut app, 10), 0, "no tick behind the menu");
    }

    #[test]
    fn the_game_tick_runs_again_after_resume() {
        let mut app = app_with_the_menu_open();
        ticks_during(&mut app, 10);
        activate(&mut app, PauseAction::Resume);
        assert!(ticks_during(&mut app, 10) > 0, "the world goes on");
    }

    #[test]
    fn game_time_runs_again_after_exit() {
        // The main menu's example world moves with game time
        // (`specification/MENUS.md`, The main menu).
        let mut app = app_with_the_menu_open();
        activate(&mut app, PauseAction::Exit);
        assert_eq!(state(&app), AppState::MainMenu);
        assert!(
            !app.world().resource::<Time<Virtual>>().is_paused(),
            "game time is not left paused"
        );
        assert!(ticks_during(&mut app, 10) > 0);
    }

    #[test]
    fn the_keyboard_alone_can_exit() {
        let mut app = app_with_the_menu_open();
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(
            app.world().resource::<PauseSelection>().0,
            PauseAction::Exit
        );
        tap(&mut app, KeyCode::Enter);
        assert_eq!(state(&app), AppState::MainMenu);
    }

    #[test]
    fn enter_on_the_opened_menu_resumes() {
        // No spec states which button is selected when the menu opens. This
        // first step selects Resume, so a confirm key goes back to play
        // rather than leaving the world.
        let mut app = app_with_the_menu_open();
        tap(&mut app, KeyCode::Enter);
        assert!(!menu_open(&mut app));
        assert_eq!(state(&app), AppState::InGame);
    }

    /// A test app in a world whose data folder is `folder`, with the
    /// in-game menu opened by Escape.
    fn app_with_the_menu_open_and(folder: DataFolder) -> App {
        let mut app = app_in_the_world();
        app.insert_resource(folder);
        tap(&mut app, KeyCode::Escape);
        app
    }

    fn unusable() -> DataFolder {
        DataFolder::Unusable {
            folder: None,
            reason: "the test's folder cannot be written".into(),
        }
    }

    /// The error texts of the open menu: their text, colour and node.
    fn error_texts(app: &mut App) -> Vec<(String, Color, Node)> {
        let mut texts = app
            .world_mut()
            .query_filtered::<(&Text, &TextColor, &Node), With<CannotSaveText>>();
        texts
            .iter(app.world())
            .map(|(text, colour, node)| (text.0.clone(), colour.0, node.clone()))
            .collect()
    }

    #[test]
    fn a_data_folder_that_cannot_be_written_shows_a_red_error_text() {
        let mut app = app_with_the_menu_open_and(unusable());
        let found = error_texts(&mut app);
        assert_eq!(found.len(), 1, "one error text");
        let (text, colour, _) = &found[0];
        assert_eq!(text, CANNOT_SAVE_TEXT);
        let red = colour.to_srgba();
        assert!(
            red.red > 0.5 && red.red > 2.0 * red.green && red.red > 2.0 * red.blue,
            "the text is red: {red:?}"
        );
    }

    #[test]
    fn the_error_text_is_at_the_bottom_of_the_menu() {
        let mut app = app_with_the_menu_open_and(unusable());
        let found = error_texts(&mut app);
        assert_eq!(found.len(), 1, "one error text");
        let (_, _, node) = &found[0];
        assert_eq!(node.position_type, PositionType::Absolute);
        assert_ne!(node.bottom, Val::Auto, "placed from the bottom edge");
        assert_eq!(node.top, Val::Auto, "not placed from the top edge");
        let mut parents = app
            .world_mut()
            .query_filtered::<&ChildOf, With<CannotSaveText>>();
        let parent = parents.iter(app.world()).next().map(ChildOf::parent);
        let in_menu = parent.is_some_and(|parent| app.world().get::<PauseMenu>(parent).is_some());
        assert!(in_menu, "the text is part of the menu");
    }

    #[test]
    fn a_data_folder_that_can_be_written_shows_no_error_text() {
        let mut app = app_with_the_menu_open_and(DataFolder::Ready(std::env::temp_dir()));
        assert!(error_texts(&mut app).is_empty());
        let mut app = app_with_the_menu_open_and(DataFolder::BrowserStorage);
        assert!(error_texts(&mut app).is_empty());
    }

    #[test]
    fn the_player_can_resume_when_the_world_cannot_be_saved() {
        let mut app = app_with_the_menu_open_and(unusable());
        activate(&mut app, PauseAction::Resume);
        assert!(!menu_open(&mut app));
        assert_eq!(state(&app), AppState::InGame);
    }

    #[test]
    fn the_selected_button_has_the_selected_colour() {
        let mut app = app_with_the_menu_open();
        tap(&mut app, KeyCode::ArrowDown);
        let mut buttons = app.world_mut().query::<(&PauseAction, &BackgroundColor)>();
        let colours: Vec<(PauseAction, Color)> = buttons
            .iter(app.world())
            .map(|(action, colour)| (*action, colour.0))
            .collect();
        let selected = button_colour(true, false, false);
        assert!(
            colours.contains(&(PauseAction::Exit, selected)),
            "{colours:?}"
        );
        assert!(
            !colours.contains(&(PauseAction::Resume, selected)),
            "{colours:?}"
        );
    }
}

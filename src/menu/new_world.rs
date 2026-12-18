//! The new world screen (`specification/MENUS.md`, Starting and leaving
//! play), a submenu that **New world** opens from the main menu's column.
//! The player chooses the world's game mode (`specification/GAME-MODES.md`)
//! and its difficulty (`specification/DIFFICULTY.md`), then makes the world
//! with **Create world** or goes back. The screen opens on the starting
//! choices of `game-mechanics/MISC.md` (New world: starting choices).
//!
//! The name and the seed of the new world are not chosen here yet (issue
//! #72): the world gets a default name and a random seed.
//!
//! Each choice is a row that shows its value. Activating a row, by a click
//! or a confirm key, moves its value on to the next choice; while a row is
//! selected the left and right keys move its value back and on.

use bevy::{picking::hover::Hovered, prelude::*, ui_widgets::Activate};

use super::buttons::MenuButton;
use super::main_menu::{MenuScreen, NEW_WORLD_LABEL, menu_button};
use super::navigation::{
    MenuSelection, press_selected_on_confirm, select_hovered, selection_step, show_button_state,
    stepped,
};
use super::submenu::{BACK_KEY, BACK_LABEL, submenu_header, submenu_screen};
use crate::app_state::AppState;
use crate::difficulty::Difficulty;
use crate::modes::GameMode;
use crate::save::open_world::NewWorldSettings;
use crate::text::font::interface_text;
use crate::theme::{
    CONTENT_WIDTH, EDGE_WIDTH, ROW_HEIGHT, SPACE_BUTTONS, SPACE_INSIDE, SPACE_SMALL, SURFACE,
    corners, framed,
};

/// The line under the screen's name.
pub const NEW_WORLD_HINT: &str = "Choose how the world is played.";
/// The labels of the two choices. The words are recorded in
/// `FEATURE-NAMES.md` (Game modes and difficulty).
pub const GAME_MODE_LABEL: &str = "Game mode";
pub const DIFFICULTY_LABEL: &str = "Difficulty";
/// The label of the button that makes the world and starts play in it,
/// recorded in `FEATURE-NAMES.md`.
pub const CREATE_WORLD_LABEL: &str = "Create world";

/// The name of a game mode as the screen shows it.
pub fn game_mode_name(mode: GameMode) -> &'static str {
    match mode {
        GameMode::Survival => "Survival",
        GameMode::Creative => "Creative",
    }
}

/// The name of a difficulty level as the screen shows it.
pub fn difficulty_name(difficulty: Difficulty) -> &'static str {
    match difficulty {
        Difficulty::Peaceful => "Peaceful",
        Difficulty::Easy => "Easy",
        Difficulty::Medium => "Medium",
        Difficulty::Hard => "Hard",
    }
}

/// The two game modes, in the order the mode row moves through them.
const GAME_MODES: [GameMode; 2] = [GameMode::Survival, GameMode::Creative];

/// What a row or a button of the new world screen does when the player
/// activates it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewWorldAction {
    /// The game mode row: moves the mode on to the next one.
    GameMode,
    /// The difficulty row: moves the difficulty on to the next level.
    Difficulty,
    /// Makes the world with the shown choices and starts play in it.
    Create,
    Back,
}

impl NewWorldAction {
    /// Whether the action is a row of choices, whose value the left and
    /// right keys move.
    fn is_choice(self) -> bool {
        matches!(self, NewWorldAction::GameMode | NewWorldAction::Difficulty)
    }
}

/// The rows and buttons, in the order the selection moves through them.
const NEW_WORLD_BUTTONS: [NewWorldAction; 4] = [
    NewWorldAction::GameMode,
    NewWorldAction::Difficulty,
    NewWorldAction::Create,
    NewWorldAction::Back,
];

/// The choices the screen shows, for the world about to be made.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NewWorldChoices(pub NewWorldSettings);

impl NewWorldChoices {
    /// Moves the value of the row of `action` `step` choices on.
    fn step(&mut self, action: NewWorldAction, step: isize) {
        match action {
            NewWorldAction::GameMode => {
                self.0.game_mode = stepped(&GAME_MODES, self.0.game_mode, step);
            }
            NewWorldAction::Difficulty => {
                self.0.difficulty = stepped(&Difficulty::ALL, self.0.difficulty, step);
            }
            NewWorldAction::Create | NewWorldAction::Back => {}
        }
    }
}

/// The selected row or button: the one a confirm key presses.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewWorldSelection(pub NewWorldAction);

impl Default for NewWorldSelection {
    fn default() -> Self {
        Self(NewWorldAction::GameMode)
    }
}

impl MenuSelection for NewWorldSelection {
    type Action = NewWorldAction;

    fn selected(&self) -> NewWorldAction {
        self.0
    }

    fn select(&mut self, action: NewWorldAction) {
        self.0 = action;
    }
}

/// The root of the new world screen.
#[derive(Component)]
pub struct NewWorldScreen;

/// The text that shows the value of a row.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct ChoiceValue(NewWorldAction);

/// The text a row shows for its value.
fn value_text(action: NewWorldAction, choices: &NewWorldChoices) -> &'static str {
    match action {
        NewWorldAction::GameMode => game_mode_name(choices.0.game_mode),
        NewWorldAction::Difficulty => difficulty_name(choices.0.difficulty),
        NewWorldAction::Create | NewWorldAction::Back => "",
    }
}

pub struct NewWorldPlugin;

impl Plugin for NewWorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<NewWorldChoices>()
            .init_resource::<NewWorldSelection>()
            .add_systems(OnEnter(MenuScreen::NewWorld), spawn_screen)
            .add_systems(
                Update,
                (
                    select_hovered::<NewWorldSelection>,
                    navigate_with_keys,
                    show_button_state::<NewWorldSelection>,
                    show_choices,
                )
                    .chain()
                    .run_if(in_state(MenuScreen::NewWorld)),
            )
            .add_observer(on_new_world_action);
    }
}

/// Opens the screen on the starting choices, with the first row selected.
fn spawn_screen(
    mut commands: Commands,
    mut choices: ResMut<NewWorldChoices>,
    mut selection: ResMut<NewWorldSelection>,
) {
    *choices = NewWorldChoices::default();
    *selection = NewWorldSelection::default();
    commands.spawn((
        NewWorldScreen,
        DespawnOnExit(MenuScreen::NewWorld),
        submenu_screen(),
        children![
            submenu_header(NEW_WORLD_LABEL, NEW_WORLD_HINT),
            choice_row(NewWorldAction::GameMode, GAME_MODE_LABEL, &choices),
            choice_row(NewWorldAction::Difficulty, DIFFICULTY_LABEL, &choices),
            (
                Node {
                    width: px(CONTENT_WIDTH),
                    margin: UiRect::top(px(SPACE_BUTTONS)),
                    column_gap: px(SPACE_SMALL),
                    ..default()
                },
                children![
                    menu_button(NewWorldAction::Create, CREATE_WORLD_LABEL),
                    menu_button(NewWorldAction::Back, BACK_LABEL),
                ],
            ),
        ],
    ));
}

/// A row of choices: its name at the left and its value at the right, in
/// a frame as wide as the content column. It is a button, so pointing at
/// it selects it and a click moves its value on.
fn choice_row(action: NewWorldAction, label: &str, choices: &NewWorldChoices) -> impl Bundle {
    (
        action,
        MenuButton,
        bevy::ui_widgets::Button,
        Hovered::default(),
        Node {
            width: px(CONTENT_WIDTH),
            height: px(ROW_HEIGHT),
            border: UiRect::all(px(EDGE_WIDTH)),
            border_radius: corners(),
            padding: UiRect::axes(px(SPACE_INSIDE), px(0)),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        },
        framed(),
        BackgroundColor(SURFACE),
        children![
            (Text::new(label), interface_text(2.0)),
            (
                ChoiceValue(action),
                Text::new(value_text(action, choices)),
                interface_text(2.0)
            ),
        ],
    )
}

/// The up and down keys and Tab move the selection; on a row of choices
/// the left and right keys move its value, elsewhere they move the
/// selection too; Enter and Space press the selected row or button; the
/// back key goes back to the main menu's column.
fn navigate_with_keys(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut selection: ResMut<NewWorldSelection>,
    mut choices: ResMut<NewWorldChoices>,
    buttons: Query<(Entity, &NewWorldAction)>,
    mut next_screen: ResMut<NextState<MenuScreen>>,
) {
    if keys.just_pressed(BACK_KEY) {
        next_screen.set(MenuScreen::Column);
        return;
    }
    let on_choice = selection.0.is_choice();
    if on_choice {
        let step = isize::from(keys.just_pressed(KeyCode::ArrowRight))
            - isize::from(keys.just_pressed(KeyCode::ArrowLeft));
        if step != 0 {
            choices.step(selection.0, step);
        }
    }
    let step = selection_step(&keys, !on_choice);
    if step != 0 {
        selection.0 = stepped(&NEW_WORLD_BUTTONS, selection.0, step);
    }
    press_selected_on_confirm(&mut commands, &keys, &buttons, &selection.0);
}

/// Each row shows the value chosen for it.
fn show_choices(choices: Res<NewWorldChoices>, mut values: Query<(&ChoiceValue, &mut Text)>) {
    for (value, mut text) in &mut values {
        let wanted = value_text(value.0, &choices);
        if text.0 != wanted {
            text.0 = wanted.to_owned();
        }
    }
}

fn on_new_world_action(
    activate: On<Activate>,
    mut commands: Commands,
    actions: Query<&NewWorldAction>,
    mut selection: ResMut<NewWorldSelection>,
    mut choices: ResMut<NewWorldChoices>,
    mut next_screen: ResMut<NextState<MenuScreen>>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    selection.0 = *action;
    match action {
        NewWorldAction::GameMode | NewWorldAction::Difficulty => choices.step(*action, 1),
        // The world is made when play starts, from the choices put in
        // here (`crate::save::open_world`). Its name is a default one and
        // its seed is random, until the screen offers them (issue #72).
        NewWorldAction::Create => {
            commands.insert_resource(choices.0);
            next_state.set(AppState::InGame);
        }
        NewWorldAction::Back => next_screen.set(MenuScreen::Column),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use bevy::state::app::StatesPlugin;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use crate::menu::main_menu::{MainMenuPlugin, MenuAction, MenuSelection};
    use crate::menu::submenu::Submenu;
    use crate::save::{OpenWorld, SavePlugin};

    /// A main menu app with the new world screen opened by **New world**.
    /// It has the save area but no data folder, so a world made from it
    /// gets no id and nothing is written.
    fn app_with_the_screen_open() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_state::<AppState>()
            .init_resource::<GameMode>()
            .add_plugins((MainMenuPlugin, NewWorldPlugin, SavePlugin));
        app.update();
        activate(&mut app, MenuAction::NewWorld);
        app.update();
        app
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

    fn state(app: &App) -> AppState {
        *app.world().resource::<State<AppState>>().get()
    }

    fn screen(app: &App) -> Option<MenuScreen> {
        app.world()
            .get_resource::<State<MenuScreen>>()
            .map(|screen| *screen.get())
    }

    fn texts(app: &mut App) -> Vec<String> {
        let mut texts = app.world_mut().query::<&Text>();
        texts.iter(app.world()).map(|text| text.0.clone()).collect()
    }

    /// The value text a row shows.
    fn shown(app: &mut App, action: NewWorldAction) -> Option<String> {
        let mut values = app.world_mut().query::<(&ChoiceValue, &Text)>();
        values
            .iter(app.world())
            .find(|(value, _)| value.0 == action)
            .map(|(_, text)| text.0.clone())
    }

    fn selected(app: &App) -> NewWorldAction {
        app.world().resource::<NewWorldSelection>().0
    }

    /// The game mode and difficulty of the world the player is in.
    fn world_made(app: &App) -> (Option<GameMode>, Option<Difficulty>) {
        (
            app.world().get_resource::<GameMode>().copied(),
            app.world()
                .get_resource::<OpenWorld>()
                .map(|open| open.difficulty),
        )
    }

    #[test]
    fn new_world_opens_the_new_world_screen_and_no_world_yet() {
        let app = app_with_the_screen_open();
        assert_eq!(screen(&app), Some(MenuScreen::NewWorld));
        assert_eq!(state(&app), AppState::MainMenu, "no world is made yet");
    }

    #[test]
    fn the_screen_is_a_submenu_with_its_name_both_choices_and_its_buttons() {
        let mut app = app_with_the_screen_open();
        let mut screens = app
            .world_mut()
            .query_filtered::<(), (With<NewWorldScreen>, With<Submenu>)>();
        assert_eq!(
            screens.iter(app.world()).count(),
            1,
            "one screen, a submenu"
        );
        let shown = texts(&mut app);
        for wanted in [
            NEW_WORLD_LABEL,
            GAME_MODE_LABEL,
            DIFFICULTY_LABEL,
            CREATE_WORLD_LABEL,
            BACK_LABEL,
        ] {
            assert!(
                shown.iter().any(|text| text == wanted),
                "{wanted} in {shown:?}"
            );
        }
    }

    // `game-mechanics/MISC.md`, New world: starting choices.
    #[test]
    fn the_screen_opens_on_survival_and_easy() {
        let mut app = app_with_the_screen_open();
        assert_eq!(
            shown(&mut app, NewWorldAction::GameMode).as_deref(),
            Some(game_mode_name(GameMode::Survival))
        );
        assert_eq!(
            shown(&mut app, NewWorldAction::Difficulty).as_deref(),
            Some(difficulty_name(Difficulty::Easy))
        );
    }

    #[test]
    fn every_mode_and_level_has_its_own_name() {
        let modes: Vec<_> = GAME_MODES.iter().map(|m| game_mode_name(*m)).collect();
        assert_ne!(modes[0], modes[1]);
        let levels: std::collections::HashSet<_> = Difficulty::ALL
            .iter()
            .map(|d| difficulty_name(*d))
            .collect();
        assert_eq!(levels.len(), Difficulty::ALL.len());
    }

    // `specification/GAME-MODES.md`: two modes.
    #[test]
    fn the_mode_row_switches_between_survival_and_creative() {
        let mut app = app_with_the_screen_open();
        activate(&mut app, NewWorldAction::GameMode);
        assert_eq!(
            shown(&mut app, NewWorldAction::GameMode).as_deref(),
            Some(game_mode_name(GameMode::Creative))
        );
        activate(&mut app, NewWorldAction::GameMode);
        assert_eq!(
            shown(&mut app, NewWorldAction::GameMode).as_deref(),
            Some(game_mode_name(GameMode::Survival))
        );
    }

    // `specification/DIFFICULTY.md`: four levels, easiest to hardest.
    #[test]
    fn the_difficulty_row_goes_through_every_level_in_order_and_round() {
        let mut app = app_with_the_screen_open();
        let mut seen = vec![shown(&mut app, NewWorldAction::Difficulty)];
        for _ in 0..Difficulty::ALL.len() {
            activate(&mut app, NewWorldAction::Difficulty);
            seen.push(shown(&mut app, NewWorldAction::Difficulty));
        }
        // From easy: medium, hard, peaceful, and back to easy.
        let wanted: Vec<_> = [
            Difficulty::Easy,
            Difficulty::Medium,
            Difficulty::Hard,
            Difficulty::Peaceful,
            Difficulty::Easy,
        ]
        .iter()
        .map(|d| Some(difficulty_name(*d).to_owned()))
        .collect();
        assert_eq!(seen, wanted);
    }

    #[test]
    fn the_left_and_right_keys_move_the_value_of_the_selected_row() {
        let mut app = app_with_the_screen_open();
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(selected(&app), NewWorldAction::Difficulty);
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(
            shown(&mut app, NewWorldAction::Difficulty).as_deref(),
            Some(difficulty_name(Difficulty::Medium))
        );
        tap(&mut app, KeyCode::ArrowLeft);
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(
            shown(&mut app, NewWorldAction::Difficulty).as_deref(),
            Some(difficulty_name(Difficulty::Peaceful))
        );
        assert_eq!(
            selected(&app),
            NewWorldAction::Difficulty,
            "the keys moved the value, not the selection"
        );
    }

    // `specification/MENUS.md`, Starting and leaving play.
    #[test]
    fn create_world_makes_the_world_in_the_chosen_mode_and_difficulty() {
        let mut app = app_with_the_screen_open();
        activate(&mut app, NewWorldAction::GameMode);
        activate(&mut app, NewWorldAction::Difficulty);
        activate(&mut app, NewWorldAction::Difficulty);
        activate(&mut app, NewWorldAction::Create);
        app.update();
        assert_eq!(state(&app), AppState::InGame);
        assert_eq!(
            world_made(&app),
            (Some(GameMode::Creative), Some(Difficulty::Hard))
        );
    }

    #[test]
    fn create_world_without_changes_makes_a_survival_world_on_easy() {
        let mut app = app_with_the_screen_open();
        // A creative world played before does not pass its mode on.
        app.insert_resource(GameMode::Creative);
        activate(&mut app, NewWorldAction::Create);
        app.update();
        assert_eq!(
            world_made(&app),
            (Some(GameMode::Survival), Some(Difficulty::Easy))
        );
    }

    #[test]
    fn the_keyboard_alone_can_choose_and_create_a_world() {
        let mut app = app_with_the_screen_open();
        tap(&mut app, KeyCode::ArrowRight);
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::ArrowLeft);
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(selected(&app), NewWorldAction::Create);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(state(&app), AppState::InGame);
        assert_eq!(
            world_made(&app),
            (Some(GameMode::Creative), Some(Difficulty::Peaceful))
        );
    }

    #[test]
    fn back_and_the_back_key_return_to_the_column_without_a_world() {
        let mut app = app_with_the_screen_open();
        activate(&mut app, NewWorldAction::Back);
        assert_eq!(screen(&app), Some(MenuScreen::Column));
        assert_eq!(state(&app), AppState::MainMenu);
        activate(&mut app, MenuAction::NewWorld);
        tap(&mut app, BACK_KEY);
        assert_eq!(screen(&app), Some(MenuScreen::Column));
        assert_eq!(state(&app), AppState::MainMenu);
        assert_eq!(
            app.world().resource::<MenuSelection>().action,
            MenuAction::NewWorld,
            "going back returns to the button the screen came from"
        );
    }

    #[test]
    fn the_screen_opens_again_on_the_starting_choices() {
        let mut app = app_with_the_screen_open();
        activate(&mut app, NewWorldAction::GameMode);
        activate(&mut app, NewWorldAction::Back);
        activate(&mut app, MenuAction::NewWorld);
        assert_eq!(
            shown(&mut app, NewWorldAction::GameMode).as_deref(),
            Some(game_mode_name(GameMode::Survival))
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

    // Documented keys of the screen (`navigate_with_keys`): Tab moves the
    // selection on and Shift+Tab back; off the rows of choices the side
    // arrows move it too.
    #[test]
    fn tab_moves_the_selection_and_the_side_arrows_do_off_the_rows() {
        let mut app = app_with_the_screen_open();
        tap(&mut app, KeyCode::Tab);
        assert_eq!(selected(&app), NewWorldAction::Difficulty, "Tab moves on");
        tap(&mut app, KeyCode::Tab);
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(
            selected(&app),
            NewWorldAction::Back,
            "right moves on off the rows"
        );
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(selected(&app), NewWorldAction::GameMode, "and wraps round");
        tap_with_shift(&mut app, KeyCode::Tab);
        assert_eq!(selected(&app), NewWorldAction::Back, "Shift+Tab moves back");
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(selected(&app), NewWorldAction::Create, "left moves back");
    }

    // Documented keys of the screen: Space and the keypad's Enter press the
    // selected button, here Create world.
    #[test]
    fn space_and_the_keypad_enter_press_the_selected_button() {
        for key in [KeyCode::Space, KeyCode::NumpadEnter] {
            let mut app = app_with_the_screen_open();
            tap(&mut app, KeyCode::ArrowDown);
            tap(&mut app, KeyCode::ArrowDown);
            tap(&mut app, key);
            assert_eq!(
                state(&app),
                AppState::InGame,
                "{key:?} pressed Create world"
            );
        }
    }
}

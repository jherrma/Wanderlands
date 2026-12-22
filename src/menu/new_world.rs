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
//! Each choice is a row with a switch of its values; choosing a side of the
//! switch chooses its value. Activating a row, by a click beside its switch or
//! a confirm key, moves its value on to the next choice; while a row is
//! selected the left and right keys move its value back and on.

use bevy::{prelude::*, ui_widgets::Activate};

use super::buttons::control_row;
use super::main_menu::{MenuScreen, NEW_WORLD_LABEL, menu_button};
use super::navigation::{
    FocusShown, MenuSelection, press_selected_on_confirm, select_hovered, selection_step,
    show_button_state, show_focus, stepped,
};
use super::submenu::{BACK_KEY, BACK_LABEL, submenu_header, submenu_panel, submenu_screen};
use super::switch::{NEW_WORLD_SWITCH_HEIGHT, SwitchSide, switch_side, switch_track};
use crate::app_state::AppState;
use crate::difficulty::Difficulty;
use crate::modes::GameMode;
use crate::save::open_world::NewWorldSettings;
use crate::text::font::interface_text;
use crate::theme::{CONTENT_WIDTH, ROW_HEIGHT, SPACE_BUTTONS, SPACE_SMALL, TextStyle};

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

/// A side of a row's switch: the value it stands for.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum WorldChoice {
    Mode(GameMode),
    Level(Difficulty),
}

impl WorldChoice {
    /// Whether the value is the chosen one.
    fn is_chosen(self, choices: &NewWorldChoices) -> bool {
        match self {
            WorldChoice::Mode(mode) => choices.0.game_mode == mode,
            WorldChoice::Level(level) => choices.0.difficulty == level,
        }
    }

    fn name(self) -> &'static str {
        match self {
            WorldChoice::Mode(mode) => game_mode_name(mode),
            WorldChoice::Level(level) => difficulty_name(level),
        }
    }

    /// The row whose value it is.
    fn row(self) -> NewWorldAction {
        match self {
            WorldChoice::Mode(_) => NewWorldAction::GameMode,
            WorldChoice::Level(_) => NewWorldAction::Difficulty,
        }
    }
}

/// The width of one side of a switch. Placeholder until the screen has its
/// own layout.
const SIDE_WIDTH: f32 = 100.0;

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
                    show_focus::<NewWorldSelection>,
                    show_choices,
                )
                    .chain()
                    .run_if(in_state(MenuScreen::NewWorld)),
            )
            .add_observer(on_new_world_action)
            .add_observer(on_choice);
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
        children![(
            submenu_panel(),
            children![
                submenu_header(NEW_WORLD_LABEL, NEW_WORLD_HINT),
                choice_row(
                    NewWorldAction::GameMode,
                    GAME_MODE_LABEL,
                    GAME_MODES.map(WorldChoice::Mode),
                    &choices
                ),
                choice_row(
                    NewWorldAction::Difficulty,
                    DIFFICULTY_LABEL,
                    Difficulty::ALL.map(WorldChoice::Level),
                    &choices
                ),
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
            ]
        )],
    ));
}

/// A row of choices: its name at the left and the switch of its values at
/// the right.
fn choice_row<const SIDES: usize>(
    action: NewWorldAction,
    label: &str,
    values: [WorldChoice; SIDES],
    choices: &NewWorldChoices,
) -> impl Bundle {
    let sides = values.map(|value| switch_side(value, value.name(), value.is_chosen(choices)));
    (
        control_row(
            action,
            Node {
                height: px(ROW_HEIGHT),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
        ),
        children![
            (Text::new(label), interface_text(TextStyle::Setting)),
            (
                switch_track(SIDES as f32 * SIDE_WIDTH, NEW_WORLD_SWITCH_HEIGHT),
                FocusShown(action),
                Children::spawn(SpawnIter(sides.into_iter())),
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

/// Each switch shows the value chosen for it.
fn show_choices(choices: Res<NewWorldChoices>, mut sides: Query<(&WorldChoice, &mut SwitchSide)>) {
    for (value, mut side) in &mut sides {
        side.set_if_neq(SwitchSide {
            chosen: value.is_chosen(&choices),
            focused: false,
        });
    }
}

/// A side of a switch that the player chose sets its value and selects the
/// row.
fn on_choice(
    activate: On<Activate>,
    sides: Query<&WorldChoice>,
    mut selection: ResMut<NewWorldSelection>,
    mut choices: ResMut<NewWorldChoices>,
) {
    let Ok(value) = sides.get(activate.entity) else {
        return;
    };
    selection.0 = value.row();
    match *value {
        WorldChoice::Mode(mode) => choices.0.game_mode = mode,
        WorldChoice::Level(level) => choices.0.difficulty = level,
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
    use bevy::state::app::StatesPlugin;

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

    /// The value a row's switch shows as chosen.
    fn shown(app: &mut App, action: NewWorldAction) -> Option<String> {
        let mut sides = app.world_mut().query::<(&WorldChoice, &SwitchSide)>();
        sides
            .iter(app.world())
            .find(|(value, side)| value.row() == action && side.chosen)
            .map(|(value, _)| value.name().to_owned())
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

    #[test]
    fn choosing_a_side_of_a_switch_chooses_its_value() {
        // specification/INTERFACE.md, Controls and their states, Switch: the
        // choices of the game mode and the difficulty lie side by side.
        let mut app = app_with_the_screen_open();
        for level in Difficulty::ALL {
            activate(&mut app, WorldChoice::Level(level));
            assert_eq!(
                shown(&mut app, NewWorldAction::Difficulty).as_deref(),
                Some(difficulty_name(level))
            );
        }
        activate(&mut app, WorldChoice::Mode(GameMode::Creative));
        activate(&mut app, NewWorldAction::Create);
        app.update();
        assert_eq!(
            world_made(&app),
            (Some(GameMode::Creative), Some(Difficulty::Hard))
        );
    }
}

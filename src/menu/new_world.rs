//! The new world screen (`specification/MENUS.md`, Starting and leaving
//! play; `specification/INTERFACE.md`, New world screen), a submenu that
//! **New world** opens from the main menu's column or from the world list.
//! The player gives the world's name and its seed, chooses its game mode
//! (`specification/GAME-MODES.md`) and its difficulty
//! (`specification/DIFFICULTY.md`), then makes the world with **Start** or
//! goes back. The screen opens on a random default name, an empty seed and
//! the starting choices of `game-mechanics/MISC.md` (World names; New world:
//! starting choices).
//!
//! While a field is selected the keys type into it. The seed field takes a
//! number, which is what a seed is (`specification/WORLD.md`, Seeds and
//! generation), as large as a seed can be; empty, it stands for a random seed.
//!
//! Each choice is a switch of its values; choosing a side of the switch
//! chooses its value. While a switch is selected the left and right keys move
//! its value back and on, and a confirm key moves it on. Pointing at a control
//! does not select it, so that a nudge of the mouse never takes the keys away
//! from the field the player types into; a click does.

use bevy::{
    ecs::message::Messages, input::keyboard::KeyboardInput, picking::hover::Hovered, prelude::*,
    ui_widgets::Activate, ui_widgets::Button,
};

use super::buttons::{foot_button, primary_foot_button};
use super::fit::{WINDOW_ROOM, fit_window, full_size};
use super::main_menu::{MenuScreen, NEW_WORLD_LABEL};
use super::navigation::{
    FocusShown, MenuSelection, press_selected_on_confirm, selection_step, show_button_state,
    show_focus, side_step, stepped,
};
use super::submenu::{
    BACK_LABEL, ProblemText, panel_foot, panel_head, problem_text, show_problem, sized_panel,
    submenu_screen,
};
use super::switch::{NEW_WORLD_SWITCH_HEIGHT, SwitchSide, switch_side, switch_track};
use super::text_field::{Keystroke, TextField, Typing, add_typing, text_field, type_key};
use crate::app_state::AppState;
use crate::controls::{Action, Controls};
use crate::difficulty::Difficulty;
use crate::modes::GameMode;
use crate::save::open_world::default_name;
use crate::save::{WorldNameError, checked_world_name, fits_world_name};
use crate::text::font::painted_text;
use crate::theme::{PANEL_PADDING, Paint, TextStyle};
use crate::world::new_world::NewWorldSettings;
use crate::worldgen::WorldSeed;

/// The labels of the fields and the choices. The words are recorded in
/// `FEATURE-NAMES.md` (Interface).
pub const NAME_LABEL: &str = "Name";
pub const SEED_LABEL: &str = "Seed";
pub const GAME_MODE_LABEL: &str = "Game mode";
pub const DIFFICULTY_LABEL: &str = "Difficulty";
/// The hint of the empty seed field.
pub const SEED_HINT: &str = "Empty for a random seed";
/// The label of the button that makes the world and starts play in it,
/// recorded in `FEATURE-NAMES.md`.
pub const START_LABEL: &str = "Start";

/// The size of the panel (`game-mechanics/INTERFACE.md`, Interface: screens),
/// and the smallest window that holds it at full size.
const PANEL_SIZE: Vec2 = Vec2::new(564.0, 472.0);
const SCREEN_NEEDS: Vec2 = Vec2::new(
    PANEL_SIZE.x + 2.0 * WINDOW_ROOM,
    PANEL_SIZE.y + 2.0 * WINDOW_ROOM,
);
/// The height of a label up to its control, and the space under a control, as the approved mockups draw them.
const LABEL_HEIGHT: f32 = 22.0;
const UNDER_CONTROL: f32 = 18.0;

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

/// The two game modes, in the order the mode switch moves through them.
const GAME_MODES: [GameMode; 2] = [GameMode::Survival, GameMode::Creative];

/// What a control of the new world screen is for, and what a button does when
/// the player activates it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewWorldAction {
    /// The fields of the world's name and seed: the keys type into the
    /// selected one.
    Name,
    Seed,
    /// The game mode: moves the mode on to the next one.
    GameMode,
    /// The difficulty: moves the difficulty on to the next level.
    Difficulty,
    /// Makes the world as the screen shows it and starts play in it.
    Start,
    Back,
}

/// The controls, in the order the selection moves through them: from the
/// choices to **Start** first.
const NEW_WORLD_CONTROLS: [NewWorldAction; 6] = [
    NewWorldAction::Name,
    NewWorldAction::Seed,
    NewWorldAction::GameMode,
    NewWorldAction::Difficulty,
    NewWorldAction::Start,
    NewWorldAction::Back,
];

/// What the screen shows, for the world about to be made.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct NewWorldForm {
    pub name: String,
    /// The typed seed: a number that is a seed, or nothing.
    pub seed: String,
    pub game_mode: GameMode,
    pub difficulty: Difficulty,
    /// Why the world was not made, until the name changes.
    problem: Option<String>,
    /// The screen this one was opened from.
    opened_from: MenuScreen,
}

impl Default for NewWorldForm {
    fn default() -> Self {
        let start = NewWorldSettings::default();
        Self {
            name: String::new(),
            seed: String::new(),
            game_mode: start.game_mode,
            difficulty: start.difficulty,
            problem: None,
            opened_from: MenuScreen::default(),
        }
    }
}

impl NewWorldForm {
    /// Moves the value of the choice of `action` `step` choices on.
    fn step(&mut self, action: NewWorldAction, step: isize) {
        match action {
            NewWorldAction::GameMode => {
                self.game_mode = stepped(&GAME_MODES, self.game_mode, step);
            }
            NewWorldAction::Difficulty => {
                self.difficulty = stepped(&Difficulty::ALL, self.difficulty, step);
            }
            _ => {}
        }
    }

    /// Does `stroke` to the field of `action`.
    fn type_key(&mut self, action: NewWorldAction, stroke: &Keystroke) {
        match action {
            NewWorldAction::Name => {
                let before = self.name.clone();
                type_key(&mut self.name, stroke, fits_world_name);
                if self.name != before {
                    self.problem = None;
                }
            }
            NewWorldAction::Seed => type_key(&mut self.seed, stroke, |seed| {
                seed_of(seed).is_some() && seed.len() <= MAX_SEED_DIGITS
            }),
            _ => {}
        }
    }

    /// The world the screen shows, or why it cannot be made.
    fn settings(&self) -> Result<NewWorldSettings, WorldNameError> {
        Ok(NewWorldSettings {
            name: Some(checked_world_name(&self.name)?),
            seed: seed_of(&self.seed),
            game_mode: self.game_mode,
            difficulty: self.difficulty,
        })
    }
}

/// The most digits a seed can have, so that zeros in front cannot make the
/// text endless.
const MAX_SEED_DIGITS: usize = 20;

/// The seed that `typed` is: a number, as the world list shows it. Nothing
/// typed is no seed.
fn seed_of(typed: &str) -> Option<WorldSeed> {
    typed.parse().ok().map(WorldSeed::chosen)
}

/// The selected control.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewWorldSelection(pub NewWorldAction);

impl Default for NewWorldSelection {
    fn default() -> Self {
        Self(NewWorldAction::Name)
    }
}

impl NewWorldSelection {
    /// Whether the keys type into a field.
    fn types(self) -> bool {
        matches!(self.0, NewWorldAction::Name | NewWorldAction::Seed)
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

/// A side of a switch: the value it stands for.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum WorldChoice {
    Mode(GameMode),
    Level(Difficulty),
}

impl WorldChoice {
    /// Whether the value is the chosen one.
    fn is_chosen(self, form: &NewWorldForm) -> bool {
        match self {
            WorldChoice::Mode(mode) => form.game_mode == mode,
            WorldChoice::Level(level) => form.difficulty == level,
        }
    }

    fn name(self) -> &'static str {
        match self {
            WorldChoice::Mode(mode) => game_mode_name(mode),
            WorldChoice::Level(level) => difficulty_name(level),
        }
    }

    /// The choice whose value it is.
    fn choice(self) -> NewWorldAction {
        match self {
            WorldChoice::Mode(_) => NewWorldAction::GameMode,
            WorldChoice::Level(_) => NewWorldAction::Difficulty,
        }
    }
}

pub struct NewWorldPlugin;

impl Plugin for NewWorldPlugin {
    fn build(&self, app: &mut App) {
        add_typing(app);
        app.init_resource::<NewWorldForm>()
            .init_resource::<NewWorldSelection>()
            .add_systems(OnEnter(MenuScreen::NewWorld), spawn_screen)
            .add_systems(OnExit(MenuScreen::NewWorld), full_size)
            .add_systems(
                Update,
                (
                    fit_window(SCREEN_NEEDS),
                    navigate_with_keys,
                    show_button_state::<NewWorldSelection>,
                    show_focus::<NewWorldSelection>,
                    show_form,
                )
                    .chain()
                    .run_if(in_state(MenuScreen::NewWorld)),
            )
            .add_observer(on_new_world_action)
            .add_observer(on_choice);
    }
}

/// Opens the screen on a default name and the starting choices, with the name
/// field selected.
fn spawn_screen(
    mut commands: Commands,
    mut form: ResMut<NewWorldForm>,
    mut selection: ResMut<NewWorldSelection>,
    mut typed: ResMut<Messages<KeyboardInput>>,
    mut transitions: MessageReader<StateTransitionEvent<MenuScreen>>,
) {
    // The key that opened the screen types nothing into its field.
    typed.clear();
    let opened_from = transitions.read().last().and_then(|change| change.exited);
    *form = NewWorldForm {
        name: default_name(),
        opened_from: opened_from.unwrap_or_default(),
        ..default()
    };
    *selection = NewWorldSelection::default();
    commands
        .spawn((
            NewWorldScreen,
            DespawnOnExit(MenuScreen::NewWorld),
            submenu_screen(),
        ))
        .with_children(|screen| {
            screen
                .spawn(sized_panel(PANEL_SIZE))
                .with_children(|panel| {
                    panel.spawn(panel_head(NEW_WORLD_LABEL, Node::default()));
                    panel.spawn(field(
                        NewWorldAction::Name,
                        NAME_LABEL,
                        &form.name,
                        NAME_LABEL,
                        problem_text(),
                    ));
                    panel.spawn(field(
                        NewWorldAction::Seed,
                        SEED_LABEL,
                        &form.seed,
                        SEED_HINT,
                        Node::default(),
                    ));
                    panel.spawn(choice(
                        NewWorldAction::GameMode,
                        GAME_MODE_LABEL,
                        GAME_MODES.map(WorldChoice::Mode),
                        &form,
                    ));
                    panel.spawn(choice(
                        NewWorldAction::Difficulty,
                        DIFFICULTY_LABEL,
                        Difficulty::ALL.map(WorldChoice::Level),
                        &form,
                    ));
                    panel.spawn(panel_foot(
                        foot_button(NewWorldAction::Back, BACK_LABEL),
                        primary_foot_button(NewWorldAction::Start, START_LABEL),
                    ));
                });
        });
}

/// How a label stands above its control.
fn labelled() -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        margin: UiRect::bottom(px(UNDER_CONTROL)),
        flex_shrink: 0.0,
        ..default()
    }
}

/// The line of a label above its control, with `beside` in the room at its
/// right.
pub(super) fn label_line(label: &str, beside: impl Bundle) -> impl Bundle {
    (
        Node {
            height: px(LABEL_HEIGHT),
            flex_shrink: 0.0,
            ..default()
        },
        children![
            (
                Text::new(label),
                painted_text(TextStyle::Label, Paint::SecondaryText),
                TextLayout::no_wrap(),
            ),
            beside,
        ],
    )
}

/// A text field under its label, with `beside` at the right of the label.
fn field(
    action: NewWorldAction,
    label: &str,
    typed: &str,
    hint: &str,
    beside: impl Bundle,
) -> impl Bundle {
    let focused = action == NewWorldSelection::default().0;
    (
        labelled(),
        children![
            label_line(label, beside),
            (action, Button, text_field(typed, focused, hint)),
        ],
    )
}

/// A choice: the switch of its values under its label. It is a button that
/// moves the value on; the switch in it shows the focus.
fn choice<const SIDES: usize>(
    action: NewWorldAction,
    label: &str,
    values: [WorldChoice; SIDES],
    form: &NewWorldForm,
) -> impl Bundle {
    let sides = values.map(|value| switch_side(value, value.name(), value.is_chosen(form)));
    (
        action,
        Button,
        Hovered::default(),
        labelled(),
        children![
            label_line(label, Node::default()),
            (
                switch_track(PANEL_SIZE.x - 2.0 * PANEL_PADDING, NEW_WORLD_SWITCH_HEIGHT),
                FocusShown(action),
                Children::spawn(SpawnIter(sides.into_iter())),
            ),
        ],
    )
}

/// The up and down keys and Tab move the selection. The left and right keys
/// move the value of a selected choice, and go to the button on their side
/// from the two at the foot. Enter and Space press the selected button; while
/// a field is selected the keys type into it instead, and Enter does nothing.
/// The back key goes back to the screen this one was opened from.
fn navigate_with_keys(
    mut commands: Commands,
    controls: Controls,
    mut typed: Typing,
    mut selection: ResMut<NewWorldSelection>,
    mut form: ResMut<NewWorldForm>,
    buttons: Query<(Entity, &NewWorldAction)>,
    mut next_screen: ResMut<NextState<MenuScreen>>,
) {
    for stroke in typed.read() {
        if selection.types() {
            form.type_key(selection.0, &stroke);
        }
    }
    if controls.just_pressed(Action::Cancel) {
        next_screen.set(form.opened_from);
        return;
    }
    let side = side_step(&controls);
    match selection.0 {
        NewWorldAction::GameMode | NewWorldAction::Difficulty if side != 0 => {
            form.step(selection.0, side);
        }
        NewWorldAction::Back if side > 0 => selection.0 = NewWorldAction::Start,
        NewWorldAction::Start if side < 0 => selection.0 = NewWorldAction::Back,
        _ => {}
    }
    let step = selection_step(&controls, false);
    if step != 0 {
        selection.0 = stepped(&NEW_WORLD_CONTROLS, selection.0, step);
    }
    if !selection.types() {
        press_selected_on_confirm(&mut commands, &controls, &buttons, &selection.0);
    }
}

/// The fields and the switches show what the player gave the world so far,
/// and the screen says why it was not made.
fn show_form(
    form: Res<NewWorldForm>,
    selection: Res<NewWorldSelection>,
    mut fields: Query<(&NewWorldAction, &mut TextField)>,
    mut sides: Query<(&WorldChoice, &mut SwitchSide)>,
    mut problems: Query<&mut Text, With<ProblemText>>,
) {
    for (action, mut field) in &mut fields {
        let typed = match action {
            NewWorldAction::Seed => &form.seed,
            _ => &form.name,
        };
        field.set_if_neq(TextField {
            typed: typed.clone(),
            focused: selection.0 == *action,
            digits_only: *action == NewWorldAction::Seed,
        });
    }
    for (value, mut side) in &mut sides {
        side.set_if_neq(SwitchSide {
            chosen: value.is_chosen(&form),
        });
    }
    show_problem(form.problem.as_deref(), &mut problems);
}

/// A side of a switch that the player chose sets its value and selects the
/// switch.
fn on_choice(
    activate: On<Activate>,
    sides: Query<&WorldChoice>,
    mut selection: ResMut<NewWorldSelection>,
    mut form: ResMut<NewWorldForm>,
) {
    let Ok(value) = sides.get(activate.entity) else {
        return;
    };
    selection.0 = value.choice();
    match *value {
        WorldChoice::Mode(mode) => form.game_mode = mode,
        WorldChoice::Level(level) => form.difficulty = level,
    }
}

fn on_new_world_action(
    activate: On<Activate>,
    mut commands: Commands,
    actions: Query<&NewWorldAction>,
    mut selection: ResMut<NewWorldSelection>,
    mut form: ResMut<NewWorldForm>,
    mut next_screen: ResMut<NextState<MenuScreen>>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    selection.0 = *action;
    match action {
        NewWorldAction::Name | NewWorldAction::Seed => {}
        NewWorldAction::GameMode | NewWorldAction::Difficulty => form.step(*action, 1),
        // The world is made when play starts, from the settings put in here
        // (`crate::save::open_world`). A name that is refused keeps the
        // screen open, on the name.
        NewWorldAction::Start => match form.settings() {
            Ok(settings) => {
                commands.insert_resource(settings);
                next_state.set(AppState::InGame);
            }
            Err(error) => {
                form.problem = Some(error.to_string());
                selection.0 = NewWorldAction::Name;
            }
        },
        NewWorldAction::Back => next_screen.set(form.opened_from),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::state::app::StatesPlugin;

    use crate::controls::bindings::BACK_KEY;
    use crate::menu::main_menu::{MainMenuPlugin, MenuAction, MenuSelection};
    use crate::menu::submenu::Submenu;
    use crate::menu::{inside, laid_out_menu, place_of};
    use crate::save::{ChunkStore, MAX_WORLD_NAME_CHARS, OpenWorld, SavePlugin};
    use crate::world::streaming::{ChunkStreamingPlugin, MadeWorld};
    use bevy::input::{ButtonState, keyboard::Key};

    /// A main menu app with the new world screen opened by **New world**.
    /// It has the save area but no data folder, so a world made from it
    /// gets no id and nothing is written.
    fn app_with_the_screen_open() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_state::<AppState>()
            .init_resource::<crate::modes::WorldMode>()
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
            .find(|(value, side)| value.choice() == action && side.chosen)
            .map(|(value, _)| value.name().to_owned())
    }

    fn selected(app: &App) -> NewWorldAction {
        app.world().resource::<NewWorldSelection>().0
    }

    /// The game mode and difficulty of the world the player is in.
    fn world_made(app: &App) -> (Option<GameMode>, Option<Difficulty>) {
        (
            app.world()
                .get_resource::<crate::modes::WorldMode>()
                .map(|mode| mode.0),
            app.world().get_resource::<Difficulty>().copied(),
        )
    }

    #[test]
    fn the_screen_is_a_submenu_with_its_name_its_fields_and_its_buttons() {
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
            NAME_LABEL,
            SEED_LABEL,
            SEED_HINT,
            GAME_MODE_LABEL,
            DIFFICULTY_LABEL,
            START_LABEL,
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
    fn start_makes_the_world_in_the_chosen_mode_and_difficulty() {
        let mut app = app_with_the_screen_open();
        activate(&mut app, NewWorldAction::GameMode);
        activate(&mut app, NewWorldAction::Difficulty);
        activate(&mut app, NewWorldAction::Difficulty);
        activate(&mut app, NewWorldAction::Start);
        app.update();
        assert_eq!(state(&app), AppState::InGame);
        assert_eq!(
            world_made(&app),
            (Some(GameMode::Creative), Some(Difficulty::Hard))
        );
    }

    #[test]
    fn start_without_changes_makes_a_survival_world_on_easy() {
        let mut app = app_with_the_screen_open();
        // A creative world played before does not pass its mode on.
        app.insert_resource(crate::modes::WorldMode(GameMode::Creative));
        activate(&mut app, NewWorldAction::Start);
        app.update();
        assert_eq!(
            world_made(&app),
            (Some(GameMode::Survival), Some(Difficulty::Easy))
        );
    }

    #[test]
    fn the_keyboard_alone_can_choose_and_start_a_world() {
        let mut app = app_with_the_screen_open();
        // Past the name and the seed.
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::ArrowRight);
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::ArrowLeft);
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(selected(&app), NewWorldAction::Start);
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
        activate(&mut app, NewWorldAction::Start);
        app.update();
        assert_eq!(
            world_made(&app),
            (Some(GameMode::Creative), Some(Difficulty::Hard))
        );
    }

    /// Presses the keys that type `text`, one for each character.
    fn type_text(app: &mut App, text: &str) {
        for character in text.chars() {
            press(app, Key::Character(character.to_string().into()));
        }
    }

    /// Presses the key `logical_key`, which types what it is named.
    fn press(app: &mut App, logical_key: Key) {
        let text = match &logical_key {
            Key::Character(text) => Some(text.clone()),
            _ => None,
        };
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::F35,
            logical_key,
            state: ButtonState::Pressed,
            text,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.update();
    }

    fn form(app: &App) -> NewWorldForm {
        app.world().resource::<NewWorldForm>().clone()
    }

    fn clear_name(app: &mut App) {
        for _ in 0..=MAX_WORLD_NAME_CHARS {
            press(app, Key::Backspace);
        }
    }

    #[test]
    fn the_name_starts_as_a_random_default_name_with_the_focus() {
        // game-mechanics/MISC.md, World names: 8 characters, each a to z, A to
        // Z or 0 to 9; specification/INTERFACE.md, New world screen: the name
        // field is focused at first.
        let mut app = app_with_the_screen_open();
        let first = form(&app).name;
        assert_eq!(first.len(), 8, "{first}");
        assert!(first.bytes().all(|c| c.is_ascii_alphanumeric()), "{first}");
        let mut fields = app.world_mut().query::<(&NewWorldAction, &TextField)>();
        let focused: Vec<NewWorldAction> = fields
            .iter(app.world())
            .filter(|(_, field)| field.focused)
            .map(|(action, _)| *action)
            .collect();
        assert_eq!(focused, [NewWorldAction::Name]);
        activate(&mut app, NewWorldAction::Back);
        activate(&mut app, MenuAction::NewWorld);
        assert_ne!(form(&app).name, first, "each new world gets its own name");
    }

    #[test]
    fn the_world_gets_the_typed_name_and_seed() {
        // specification/MENUS.md, Starting and leaving play, and
        // specification/WORLD.md, Seeds and generation: a new world starts
        // from the chosen seed.
        let mut app = app_with_the_screen_open();
        app.add_plugins(ChunkStreamingPlugin::<ChunkStore>::default());
        clear_name(&mut app);
        type_text(&mut app, "Zoë's hill");
        tap(&mut app, KeyCode::ArrowDown);
        type_text(&mut app, "8841207356");
        activate(&mut app, NewWorldAction::Start);
        app.update();
        assert_eq!(state(&app), AppState::InGame);
        let open = app.world().get_resource::<OpenWorld>();
        assert_eq!(open.map(|open| open.name.as_str()), Some("Zoë's hill"));
        let made = app.world().get_resource::<MadeWorld>();
        assert_eq!(made.map(|made| made.seed().value()), Some(8_841_207_356));
    }

    #[test]
    fn the_seed_field_takes_only_a_number_that_is_a_seed() {
        // specification/WORLD.md, Seeds and generation: a seed is a number.
        // The largest is what the save keeps; the world list shows it, and
        // the player can share it.
        let mut app = app_with_the_screen_open();
        assert_eq!(form(&app).settings().map(|world| world.seed), Ok(None));
        tap(&mut app, KeyCode::ArrowDown);
        type_text(&mut app, "+-4x 2.");
        assert_eq!(form(&app).seed, "42");
        for _ in 0..2 {
            press(&mut app, Key::Backspace);
        }
        let largest = u64::MAX.to_string();
        type_text(&mut app, &largest);
        type_text(&mut app, "9");
        let wanted = Some(WorldSeed::chosen(u64::MAX));
        assert_eq!(form(&app).settings().map(|world| world.seed), Ok(wanted));
    }

    #[test]
    fn an_empty_name_is_refused_and_the_screen_says_so_until_one_is_typed() {
        let mut app = app_with_the_screen_open();
        clear_name(&mut app);
        activate(&mut app, NewWorldAction::Start);
        app.update();
        assert_eq!(state(&app), AppState::MainMenu, "no world is made");
        assert_eq!(selected(&app), NewWorldAction::Name);
        // The key that pressed Start is let go only now.
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Enter,
            logical_key: Key::Enter,
            state: ButtonState::Released,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.update();
        let refusal = WorldNameError::Empty.to_string();
        assert!(texts(&mut app).contains(&refusal), "{:?}", texts(&mut app));
        type_text(&mut app, "N");
        assert!(!texts(&mut app).contains(&refusal), "a name is typed");
        activate(&mut app, NewWorldAction::Start);
        app.update();
        assert_eq!(state(&app), AppState::InGame);
    }

    #[test]
    fn the_key_that_opens_the_screen_types_nothing_into_the_name() {
        let mut app = app_with_the_screen_open();
        activate(&mut app, NewWorldAction::Back);
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Space,
            logical_key: Key::Space,
            state: ButtonState::Pressed,
            text: Some(" ".into()),
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        tap(&mut app, KeyCode::Space);
        assert_eq!(screen(&app), Some(MenuScreen::NewWorld));
        assert_eq!(form(&app).name.trim().len(), form(&app).name.len());
    }

    #[test]
    fn a_nudged_pointer_does_not_take_the_keys_from_the_name() {
        // specification/INTERFACE.md, Controls and their states: hovered and
        // focused are two states, and the keyboard acts on the focused
        // control. Space is a letter of the name, not a press of the button
        // the pointer came to lie on.
        let mut app = app_with_the_screen_open();
        let mut buttons = app.world_mut().query::<(Entity, &NewWorldAction)>();
        let start = buttons
            .iter(app.world())
            .find(|(_, action)| **action == NewWorldAction::Start)
            .map(|(entity, _)| entity);
        assert!(start.is_some(), "Start is shown");
        let Some(start) = start else { return };
        app.world_mut().entity_mut(start).insert(Hovered(true));
        app.update();
        tap(&mut app, KeyCode::Space);
        assert_eq!(selected(&app), NewWorldAction::Name);
        assert_eq!(state(&app), AppState::MainMenu, "no world is made");
    }

    #[test]
    fn left_and_right_go_to_the_button_on_their_side() {
        // specification/INTERFACE.md, World list and New world screen: Back at
        // the left and the primary button at the right.
        let mut app = app_with_the_screen_open();
        app.insert_resource(NewWorldSelection(NewWorldAction::Start));
        for (key, wanted) in [
            (KeyCode::ArrowRight, NewWorldAction::Start),
            (KeyCode::ArrowLeft, NewWorldAction::Back),
            (KeyCode::ArrowLeft, NewWorldAction::Back),
            (KeyCode::ArrowRight, NewWorldAction::Start),
        ] {
            tap(&mut app, key);
            assert_eq!(selected(&app), wanted, "{key:?}");
        }
    }

    #[test]
    fn the_screen_fits_the_window() {
        // specification/INTERFACE.md, The look: a panel is never cut off,
        // down to the smallest window.
        use crate::storage::DataFolder;
        for size in [crate::app::SMALLEST_WINDOW, Vec2::new(1280.0, 720.0)] {
            let folder = std::env::temp_dir().join("wanderlands-no-such-folder");
            let mut app = laid_out_menu(1.0, size, DataFolder::open_folder(folder));
            activate(&mut app, MenuAction::NewWorld);
            for _ in 0..3 {
                app.update();
            }
            let window = Rect::from_corners(Vec2::ZERO, size);
            let mut last = window.min.y;
            for wanted in NEW_WORLD_CONTROLS {
                let place = place_of::<NewWorldAction>(&mut app, |action| *action == wanted);
                assert!(place.is_some(), "{wanted:?} is laid out");
                let Some((place, _)) = place else { continue };
                assert!(inside(place, window), "{wanted:?}: {place:?} at {size}");
                if wanted != NewWorldAction::Back {
                    assert!(place.min.y >= last, "{wanted:?} covers the one above");
                    last = place.max.y;
                }
            }
        }
    }

    #[test]
    fn a_controller_makes_a_world_as_the_screen_shows_it() {
        // specification/MENUS.md, The main menu: every menu works with a
        // controller alone, its text fields included.
        use crate::controls::simulated::{connect, tap as press};
        use GamepadButton as Pad;
        let mut app = app_with_the_screen_open();
        let pad = connect(&mut app);
        press(&mut app, pad, Pad::East);
        assert_eq!(screen(&app), Some(MenuScreen::Column), "back one step");
        press(&mut app, pad, Pad::South);
        assert_eq!(screen(&app), Some(MenuScreen::NewWorld));
        assert_eq!(selected(&app), NewWorldAction::Name);
        let before = shown(&mut app, NewWorldAction::GameMode);
        for button in [Pad::DPadDown, Pad::DPadDown, Pad::DPadRight] {
            press(&mut app, pad, button);
        }
        let after = shown(&mut app, NewWorldAction::GameMode);
        assert_ne!(before, after, "the d-pad chooses the other mode");
        for button in [Pad::DPadDown, Pad::DPadDown, Pad::South] {
            press(&mut app, pad, button);
        }
        assert_eq!(state(&app), AppState::InGame);
        assert_eq!(world_made(&app).0.map(game_mode_name), after.as_deref());
    }
}

//! The difficulty screen of the in-game menu (`specification/MENUS.md`, The
//! in-game menu; `specification/DIFFICULTY.md`, Levels): **Difficulty** in
//! the in-game menu opens it over the menu. It shows the four levels, from
//! easiest to hardest, with a mark under the world's current level.
//! Choosing another level changes the world's difficulty at once, without
//! leaving the world, and the mark moves to it; the world's save keeps the
//! level the world has when it is saved. **Back** and the back key return
//! to the in-game menu. The world stays paused behind the screen.

use bevy::{prelude::*, ui_widgets::Activate};

use super::buttons::{ControlState, choice_row_button};
use super::main_menu::menu_button;
use super::navigation::{
    MenuSelection, press_selected_on_confirm, select_hovered, selection_step, show_button_state,
    stepped,
};
use super::new_world::{DIFFICULTY_LABEL, difficulty_name};
use super::pause_menu::PauseScreen;
use super::submenu::{
    BACK_KEY, BACK_LABEL, submenu_footer, submenu_header, submenu_panel, submenu_screen,
};
use crate::difficulty::Difficulty;
use crate::player::hunger::PlayerHunger;
use crate::save::OpenWorld;
use crate::theme::{Fill, Paint, SPACE_INSIDE, SPACE_SMALL};

/// The line under the screen's name.
pub const DIFFICULTY_HINT: &str = "A new level applies at once and is saved with the world.";

/// What a button of the difficulty screen does when the player activates it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum DifficultyAction {
    /// Sets the world to this level.
    Level(Difficulty),
    /// Returns to the in-game menu.
    Back,
}

/// The buttons, in the order the selection moves through them: the levels
/// from easiest to hardest, then **Back**.
const DIFFICULTY_BUTTONS: [DifficultyAction; 5] = [
    DifficultyAction::Level(Difficulty::ALL[0]),
    DifficultyAction::Level(Difficulty::ALL[1]),
    DifficultyAction::Level(Difficulty::ALL[2]),
    DifficultyAction::Level(Difficulty::ALL[3]),
    DifficultyAction::Back,
];

/// The selected button of the difficulty screen: the one a confirm key
/// presses.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct DifficultySelection(pub DifficultyAction);

impl Default for DifficultySelection {
    fn default() -> Self {
        Self(DifficultyAction::Back)
    }
}

impl MenuSelection for DifficultySelection {
    type Action = DifficultyAction;

    fn selected(&self) -> DifficultyAction {
        self.0
    }

    fn select(&mut self, action: DifficultyAction) {
        self.0 = action;
    }
}

/// The root of the difficulty screen.
#[derive(Component)]
pub struct DifficultyScreen;

/// The mark under the name of a level; it shows under the world's current
/// level only.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurrentLevelMark(pub Difficulty);

/// The height of the mark under the current level.
const MARK_HEIGHT: f32 = 4.0;

pub struct PauseDifficultyPlugin;

impl Plugin for PauseDifficultyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DifficultySelection>()
            .add_systems(OnEnter(PauseScreen::Difficulty), spawn_screen)
            .add_systems(
                Update,
                (
                    select_hovered::<DifficultySelection>,
                    navigate_with_keys,
                    show_button_state::<DifficultySelection>,
                    show_current_level,
                )
                    .chain()
                    .run_if(in_state(PauseScreen::Difficulty)),
            )
            .add_observer(on_difficulty_action);
    }
}

/// Sets the difficulty of the world the player is in. It takes effect at
/// once: every rule that follows the difficulty reads the world's level
/// (`specification/DIFFICULTY.md`, Levels), and the next save of the world
/// keeps it. Setting it to peaceful fills the hunger bar and saturation of
/// every player at once (`specification/DIFFICULTY.md`, Hunger). Without a
/// world open nothing changes.
pub fn set_world_difficulty<'a>(
    world: Option<&mut OpenWorld>,
    level: Difficulty,
    players: impl IntoIterator<Item = Mut<'a, PlayerHunger>>,
) {
    let Some(world) = world else {
        return;
    };
    world.difficulty = level;
    if level == Difficulty::Peaceful {
        for mut hunger in players {
            hunger.fill();
        }
    }
}

/// The world's current level; a world that is not open has the starting
/// level of a new world.
fn current_level(world: Option<&OpenWorld>) -> Difficulty {
    world.map_or_else(
        || crate::save::open_world::NewWorldSettings::default().difficulty,
        |world| world.difficulty,
    )
}

fn spawn_screen(
    mut commands: Commands,
    mut selection: ResMut<DifficultySelection>,
    world: Option<Res<OpenWorld>>,
) {
    let current = current_level(world.as_deref());
    // The selection starts on the current level.
    *selection = DifficultySelection(DifficultyAction::Level(current));
    let mut screen = commands.spawn((
        DifficultyScreen,
        DespawnOnExit(PauseScreen::Difficulty),
        submenu_screen(),
    ));
    // Above the in-game menu it was opened from, which is a submenu too.
    screen.insert(GlobalZIndex(20));
    screen.with_children(|screen| {
        screen.spawn(submenu_panel()).with_children(|panel| {
            panel.spawn(submenu_header(DIFFICULTY_LABEL, DIFFICULTY_HINT));
            for level in Difficulty::ALL {
                panel
                    .spawn(choice_row_button(
                        DifficultyAction::Level(level),
                        difficulty_name(level),
                    ))
                    .with_child(level_mark(level, level == current));
            }
            panel.spawn(submenu_footer(menu_button(
                DifficultyAction::Back,
                BACK_LABEL,
            )));
        });
    });
}

/// The mark under the name of `level`, shown while `current`.
fn level_mark(level: Difficulty, current: bool) -> impl Bundle {
    (
        CurrentLevelMark(level),
        Node {
            position_type: PositionType::Absolute,
            left: px(SPACE_INSIDE),
            right: px(SPACE_INSIDE),
            bottom: px(SPACE_SMALL / 2.0),
            height: px(MARK_HEIGHT),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        Fill(Paint::Focus),
        mark_visibility(current),
    )
}

fn mark_visibility(current: bool) -> Visibility {
    if current {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

/// The mark is under the world's current level, and only there, and its row
/// has the ring.
fn show_current_level(
    world: Option<Res<OpenWorld>>,
    mut marks: Query<(&CurrentLevelMark, &mut Visibility)>,
    mut rows: Query<(&DifficultyAction, &mut ControlState)>,
) {
    let current = current_level(world.as_deref());
    for (mark, mut visibility) in &mut marks {
        visibility.set_if_neq(mark_visibility(mark.0 == current));
    }
    for (action, mut state) in &mut rows {
        let wanted = ControlState {
            current: *action == DifficultyAction::Level(current),
            ..*state
        };
        state.set_if_neq(wanted);
    }
}

/// The arrow keys and Tab move the selection; Enter and Space press the
/// selected button; the back key returns to the in-game menu.
fn navigate_with_keys(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut selection: ResMut<DifficultySelection>,
    buttons: Query<(Entity, &DifficultyAction)>,
    mut next: ResMut<NextState<PauseScreen>>,
) {
    if keys.just_pressed(BACK_KEY) {
        next.set(PauseScreen::Menu);
        return;
    }
    let step = selection_step(&keys, true);
    if step != 0 {
        selection.0 = stepped(&DIFFICULTY_BUTTONS, selection.0, step);
    }
    press_selected_on_confirm(&mut commands, &keys, &buttons, &selection.0);
}

fn on_difficulty_action(
    activate: On<Activate>,
    actions: Query<&DifficultyAction>,
    screen: Option<Res<State<PauseScreen>>>,
    mut selection: ResMut<DifficultySelection>,
    mut next: ResMut<NextState<PauseScreen>>,
    world: Option<ResMut<OpenWorld>>,
    mut players: Query<&mut PlayerHunger>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    if screen.is_none_or(|screen| *screen.get() != PauseScreen::Difficulty) {
        return;
    }
    selection.0 = *action;
    match action {
        DifficultyAction::Level(level) => {
            set_world_difficulty(world.map(|w| w.into_inner()), *level, &mut players)
        }
        DifficultyAction::Back => next.set(PauseScreen::Menu),
    }
}

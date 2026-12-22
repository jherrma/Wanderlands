//! The difficulty screen of the in-game menu (`specification/MENUS.md`, The
//! in-game menu; `specification/INTERFACE.md`, Difficulty screen;
//! `specification/DIFFICULTY.md`, Levels): **Difficulty** in the in-game menu
//! opens it in the menu's place. It shows the four levels, from easiest to
//! hardest, each with a round mark, and says which is the world's current
//! one: its mark is filled, and its row has the ring and the word "Current".
//! Choosing another level changes the world's difficulty at once, without
//! leaving the world, and the mark moves to it; the world's save keeps the
//! level the world has when it is saved. **Back** and the back key return
//! to the in-game menu. The world stays paused behind the screen.

use bevy::{picking::hover::Hovered, prelude::*, ui_widgets::Activate, ui_widgets::Button};

use super::buttons::{ButtonKind, ButtonLabel, ControlState, foot_button};
use super::navigation::{
    MenuSelection, press_selected_on_confirm, select_hovered, selection_step, show_button_state,
    stepped,
};
use super::new_world::{DIFFICULTY_LABEL, difficulty_name};
use super::pause_menu::PauseScreen;
use super::submenu::{BACK_KEY, BACK_LABEL, panel_head, panel_over, world_screen};
use crate::difficulty::Difficulty;
use crate::player::hunger::PlayerHunger;
use crate::save::OpenWorld;
use crate::text::font::{interface_text, painted_text};
use crate::theme::{BUTTON_CORNER, EDGE_WIDTH, Edge, Fill, Paint, SPACE_SMALL, TextStyle};

/// The line under the screen's name.
pub const DIFFICULTY_HINT: &str = "Applies at once and is saved with this world.";
/// The word at the right of the world's current level, recorded in
/// `FEATURE-NAMES.md`.
pub const CURRENT_LABEL: &str = "Current";

/// The width of the panel and the height of a level's row
/// (`game-mechanics/INTERFACE.md`, Interface: screens).
const PANEL_WIDTH: f32 = 420.0;
const ROW_HEIGHT: f32 = 52.0;
/// The height of the line of the screen's name and that of the hint line with
/// the room under it, the space under the rows, the room at the ends of a row
/// and between a mark and its name, and the sizes of the mark, of its edge and
/// of its dot, as the approved mockups draw them (`assets-src/ui-mockups/`).
const NAME_HEIGHT: f32 = 32.0;
const HINT_HEIGHT: f32 = 50.0;
const UNDER_ROWS: f32 = 20.0;
const ROW_PADDING: f32 = 16.0;
const BESIDE_MARK: f32 = 12.0;
const MARK_SIZE: f32 = 20.0;
const MARK_EDGE: f32 = 1.5;
const DOT_SIZE: f32 = 8.0;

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

/// The round mark at the left of a level's row: an empty circle, filled in
/// the accent colour for the world's current level.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct LevelMark(Difficulty);

/// What shows in the row of a level only while it is the world's current one:
/// the dot in its mark and the word at its right end.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurrentLevelMark(pub Difficulty);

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
pub(super) fn current_level(world: Option<&OpenWorld>) -> Difficulty {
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
    commands
        .spawn((
            DifficultyScreen,
            DespawnOnExit(PauseScreen::Difficulty),
            world_screen(Paint::BehindSlots),
        ))
        .with_children(|screen| {
            screen
                .spawn(panel_over(Paint::BehindSlots, PANEL_WIDTH, auto()))
                .with_children(|panel| {
                    panel.spawn(panel_head(DIFFICULTY_LABEL, NAME_HEIGHT, Node::default()));
                    panel.spawn((
                        Text::new(DIFFICULTY_HINT),
                        painted_text(TextStyle::Hint, Paint::SecondaryText),
                        Node {
                            height: px(HINT_HEIGHT),
                            flex_shrink: 0.0,
                            ..default()
                        },
                    ));
                    panel
                        .spawn(Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: px(SPACE_SMALL),
                            margin: UiRect::bottom(px(UNDER_ROWS)),
                            ..default()
                        })
                        .with_children(|rows| {
                            for level in Difficulty::ALL {
                                rows.spawn(level_row(level, level == current));
                            }
                        });
                    panel.spawn(foot_button(DifficultyAction::Back, BACK_LABEL));
                });
        });
}

/// The row of `level`.
fn level_row(level: Difficulty, current: bool) -> impl Bundle {
    let (fill, edge) = mark_paint(current);
    (
        DifficultyAction::Level(level),
        Button,
        Hovered::default(),
        Node {
            height: px(ROW_HEIGHT),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            column_gap: px(BESIDE_MARK),
            padding: UiRect::horizontal(px(ROW_PADDING - EDGE_WIDTH)),
            border: UiRect::all(px(EDGE_WIDTH)),
            border_radius: BorderRadius::all(px(BUTTON_CORNER)),
            ..default()
        },
        ButtonKind::Row,
        ControlState {
            current,
            ..default()
        },
        children![
            (
                LevelMark(level),
                Node {
                    width: px(MARK_SIZE),
                    height: px(MARK_SIZE),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(MARK_EDGE)),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                fill,
                edge,
                children![(
                    CurrentLevelMark(level),
                    shown_if(current),
                    Node {
                        width: px(DOT_SIZE),
                        height: px(DOT_SIZE),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    Fill(Paint::OnAccent),
                )],
            ),
            (
                ButtonLabel,
                Text::new(difficulty_name(level)),
                interface_text(TextStyle::Button),
            ),
            (
                CurrentLevelMark(level),
                shown_if(current),
                Text::new(CURRENT_LABEL),
                painted_text(TextStyle::Switch, Paint::Focus),
                Node {
                    margin: UiRect::left(auto()),
                    ..default()
                },
            ),
        ],
    )
}

/// The colours of a level's mark.
fn mark_paint(current: bool) -> (Fill, Edge) {
    if current {
        (Fill(Paint::Accent), Edge(Paint::Accent))
    } else {
        (Fill(Paint::Clear), Edge(Paint::SecondaryText))
    }
}

fn shown_if(current: bool) -> Visibility {
    if current {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

/// The row of the world's current level, and only that one, is marked.
fn show_current_level(
    world: Option<Res<OpenWorld>>,
    mut marks: Query<(&LevelMark, &mut Fill, &mut Edge), Without<ControlState>>,
    mut parts: Query<(&CurrentLevelMark, &mut Visibility)>,
    mut rows: Query<(&DifficultyAction, &mut ControlState)>,
) {
    let current = current_level(world.as_deref());
    for (mark, mut fill, mut edge) in &mut marks {
        let wanted = mark_paint(mark.0 == current);
        fill.set_if_neq(wanted.0);
        edge.set_if_neq(wanted.1);
    }
    for (part, mut visibility) in &mut parts {
        visibility.set_if_neq(shown_if(part.0 == current));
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

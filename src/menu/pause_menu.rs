//! The in-game menu, also called the pause menu (`specification/MENUS.md`,
//! The in-game menu; `specification/INTERFACE.md`, Pause menu): Escape opens
//! it during play, over the slightly dimmed world.
//!
//! It offers, in this order, **Resume**, which closes it and returns to
//! play, **Save**, which saves the world and keeps the menu open (issue
//! #32), **Difficulty**, which opens the difficulty screen, where the player
//! changes the world's difficulty (issue #854, [`super::pause_difficulty`])
//! and whose button names the current level, **Open to network** or, once the world is
//! open, **Players** ([`super::pause_network`]), **Settings**, which opens the
//! settings page (issue #497), and **Save and quit**, which saves the world,
//! leaves it and returns to the main menu. A guest is offered neither what only the
//! host may do nor a save: they **Leave**. When a save fails, the world stays
//! open, the red error text shows at the bottom of the menu, and the player
//! can resume or try again. Escape also closes the menu, as it closes every
//! submenu.
//!
//! Escape opens the menu also while an in-game overlay such as the inventory
//! is open: the overlay closes and the menu opens in its place. An overlay
//! itself does not pause the world ([`InGameOverlay`]).
//!
//! While the menu is open the world is paused: it stays exactly as it was
//! when the menu opened and goes on from there when the menu closes.
//!
//! Save and Save and Quit copy the world at once and then pack and write the
//! save on another thread (issue #501): the game keeps drawing and
//! answering, the menu shows that the world is being saved and takes no
//! other choice. Save and Quit opens the main menu only once the file is
//! completely written; Save leaves the menu open. A save that fails shows
//! the red error text.

use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};
use bevy::{prelude::*, ui_widgets::Activate};

use super::buttons::pause_button;
use super::navigation::{
    MenuSelection, press_selected_on_confirm, select_hovered, selection_step, show_button_state,
    stepped,
};
use super::new_world::{DIFFICULTY_LABEL, difficulty_name};
use super::pause_difficulty::{PauseDifficultyPlugin, current_level};
use super::pause_network::{OPEN_TO_NETWORK_LABEL, PLAYERS_LABEL, PauseNetworkPlugin};
use super::settings_page::SETTINGS_LABEL;
use super::submenu::{NAME_HEIGHT, panel_over, world_screen};
use crate::app_state::{
    AppState, InGameOverlay, OpensOverlay, Others, PauseState, SharedWorld, menu_closed,
    stands_still,
};
use crate::controls::bindings::{MENU, MESSAGES, SLOTS};
use crate::controls::{Action, Controls};
use crate::difficulty::Difficulty;
use crate::save::open_world::UnsavedWorld;
use crate::save::{SaveWorldError, Saved, WorldSaver};
use crate::storage::DataFolder;
use crate::text::font::{interface_text, painted_text};
use crate::theme::{Paint, TextStyle};

/// The name of the menu, recorded in `FEATURE-NAMES.md` as every label here.
pub const PAUSED_TITLE: &str = "Paused";
/// The label of the button that closes the menu and returns to play.
pub const RESUME_LABEL: &str = "Resume";
/// The label of the button that saves the world and keeps the menu open.
pub const SAVE_LABEL: &str = "Save";
/// The label of the button that saves the world and leaves it for the main
/// menu.
pub const SAVE_AND_QUIT_LABEL: &str = "Save and quit";
/// The same button in the world of another player, whose game saves it.
pub const LEAVE_LABEL: &str = "Leave";

/// The red error text at the bottom of the menu when the data folder cannot
/// be written or a save failed (`specification/MENUS.md`, The in-game menu;
/// `game-mechanics/SAVING.md`, When the data folder cannot be used).
pub const CANNOT_SAVE_TEXT: &str =
    "The data folder cannot be written.\nThis world cannot be saved.";

/// The text at the bottom of the menu while the world is being saved.
pub const SAVING_TEXT: &str = "Saving the world...";

/// The width of the panel and the space between its buttons
/// (`game-mechanics/INTERFACE.md`, Interface: screens).
const PANEL_WIDTH: f32 = 420.0;
const BUTTON_GAP: f32 = 10.0;
/// The space above the text under the buttons, beyond the gap between the
/// buttons, as the approved mockups draw it.
const ABOVE_NOTE: f32 = 6.0;

/// The label of the Difficulty button of a world at `level`.
fn difficulty_label(level: Difficulty) -> String {
    format!("{DIFFICULTY_LABEL}: {}", difficulty_name(level))
}

/// The error text at the bottom of the menu.
#[derive(Component)]
pub struct CannotSaveText;

/// The text that shows the world is being saved.
#[derive(Component)]
pub struct SavingText;

/// A save of the world being packed and written while the game runs on.
/// When it is done, the world is left for the main menu if the player chose
/// Save and Quit, and the menu stays open if the player chose Save; if the
/// player closed the window meanwhile, the game closes. The error text shows if
/// the save failed.
#[derive(Resource)]
pub struct SaveInProgress(pub Task<Result<Saved, SaveWorldError>>, pub AfterSave);

/// What happens once a save of the in-game menu is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterSave {
    /// Save: the menu stays open and the player stays in the world.
    Stay,
    /// Save and Quit: the world is left for the main menu.
    Quit,
    /// The player closed the window while the save was being written: the
    /// game closes (`specification/MENUS.md`, Starting and leaving play).
    CloseGame,
}

/// What a button of the in-game menu does when the player activates it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseAction {
    Resume,
    Save,
    Difficulty,
    /// Opens the world to the network, or shows who is there.
    Network,
    Settings,
    SaveAndQuit,
}

/// The buttons, in the order the selection moves through them: the order
/// `specification/MENUS.md` (The in-game menu) lists them in.
const PAUSE_BUTTONS: [PauseAction; 6] = [
    PauseAction::Resume,
    PauseAction::Save,
    PauseAction::Difficulty,
    PauseAction::Network,
    PauseAction::Settings,
    PauseAction::SaveAndQuit,
];
/// Those of a guest.
const GUEST_BUTTONS: [PauseAction; 3] = [
    PauseAction::Resume,
    PauseAction::Settings,
    PauseAction::SaveAndQuit,
];

fn buttons(shared: Option<&SharedWorld>) -> &'static [PauseAction] {
    match shared {
        Some(SharedWorld::Visited) => &GUEST_BUTTONS,
        _ => &PAUSE_BUTTONS,
    }
}

impl PauseAction {
    fn label(self, difficulty: Difficulty, shared: Option<&SharedWorld>) -> String {
        let label = match self {
            Self::Resume => RESUME_LABEL,
            Self::Save => SAVE_LABEL,
            Self::Difficulty => return difficulty_label(difficulty),
            Self::Network if shared.is_some() => PLAYERS_LABEL,
            Self::Network => OPEN_TO_NETWORK_LABEL,
            Self::Settings => SETTINGS_LABEL,
            Self::SaveAndQuit if shared == Some(&SharedWorld::Visited) => LEAVE_LABEL,
            Self::SaveAndQuit => SAVE_AND_QUIT_LABEL,
        };
        label.to_owned()
    }
}

/// Which screen of the in-game menu is open: the menu itself, or the
/// settings page, the difficulty screen or the one of the network on top of it. The
/// world stays paused behind them.
#[derive(SubStates, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[source(PauseState = PauseState::Paused)]
pub enum PauseScreen {
    #[default]
    Menu,
    Settings,
    /// The keys and buttons, which the settings open (`super::bindings_page`).
    KeysAndButtons,
    Difficulty,
    Network,
}

/// The selected button of the in-game menu: the one a confirm key presses.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PauseSelection(pub PauseAction);

impl Default for PauseSelection {
    fn default() -> Self {
        Self(PauseAction::Resume)
    }
}

impl PauseSelection {
    /// The selection moved `step` of the `buttons` on, wrapping round.
    fn moved(self, buttons: &[PauseAction], step: isize) -> Self {
        Self(stepped(buttons, self.0, step))
    }
}

impl MenuSelection for PauseSelection {
    type Action = PauseAction;

    fn selected(&self) -> PauseAction {
        self.0
    }

    fn select(&mut self, action: PauseAction) {
        self.0 = action;
    }
}

/// The root of the in-game menu: the dimmed world and its panel.
#[derive(Component)]
pub struct PauseMenu;

/// The panel of the in-game menu, with its buttons and what it says.
#[derive(Component)]
pub(super) struct PausePanel;

pub struct PauseMenuPlugin;

impl Plugin for PauseMenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_sub_state::<PauseState>()
            .add_sub_state::<PauseScreen>()
            .add_sub_state::<InGameOverlay>()
            .init_resource::<PauseSelection>()
            .add_plugins((PauseDifficultyPlugin, PauseNetworkPlugin))
            .add_systems(
                Update,
                open_on_escape.after(OpensOverlay).run_if(menu_closed),
            )
            .add_systems(OnEnter(PauseState::Paused), |mut commands: Commands| {
                commands.insert_resource(PauseSelection::default());
            })
            // Also when the player leaves the world from the menu.
            .add_systems(
                RunFixedMainLoop,
                stop_and_run_game_time.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
            )
            // The world stays sharp behind the difficulty screen, so the menu
            // must not be seen there.
            .add_systems(OnExit(PauseScreen::Menu), hide_menu)
            .add_systems(OnEnter(PauseScreen::Menu), spawn_pause_menu)
            .add_systems(
                Update,
                (
                    select_hovered::<PauseSelection>,
                    // While the world is being saved the menu takes no
                    // other choice, the back key included.
                    navigate_with_keys.run_if(not(resource_exists::<SaveInProgress>)),
                    show_button_state::<PauseSelection>,
                )
                    .chain()
                    .run_if(in_state(PauseScreen::Menu)),
            )
            .add_systems(
                Update,
                (
                    finish_save.run_if(resource_exists::<SaveInProgress>),
                    show_saving,
                )
                    .chain()
                    .run_if(in_state(PauseState::Paused)),
            )
            .add_systems(OnExit(AppState::InGame), forget_save)
            .add_observer(on_pause_action);
    }
}

/// Escape, or the menu button of a controller, during play opens the in-game
/// menu (`specification/CONTROLS.md`),
/// whatever in-game overlay is open: the overlay closes and the menu opens
/// in its place. This is the one Escape handler during play; an overlay
/// such as the inventory leaves Escape to it. There are three exceptions. Sleep
/// goes on under the menu. The
/// open message area only closes, and the menu stays closed; the view button and
/// the right face button of a controller close it too. The death
/// screen closes only when the player returns to the world, so Escape does
/// nothing while it is open.
fn open_on_escape(
    controls: Controls,
    shown: Option<Res<State<InGameOverlay>>>,
    mut next: ResMut<NextState<PauseState>>,
    mut overlay: ResMut<NextState<InGameOverlay>>,
) {
    let shown = shown.as_deref().map(State::get);
    // On a screen the buttons of the screen itself come first.
    let of_screen = match shown {
        None | Some(InGameOverlay::None) => 0,
        Some(InGameOverlay::Messages) => MESSAGES,
        Some(screen) if InGameOverlay::WITH_SLOTS.contains(screen) => SLOTS,
        Some(_) => MENU,
    };
    let escape = controls.just_pressed_on_keyboard_or_mouse(Action::PauseMenu)
        || controls.just_pressed_beside(Action::PauseMenu, of_screen);
    match shown {
        Some(InGameOverlay::Messages) => {
            let closed = controls.just_pressed_on_controller(Action::Cancel)
                || controls.just_pressed_beside(Action::OpenMessages, MESSAGES);
            if escape || closed {
                overlay.set(InGameOverlay::None);
            }
        }
        Some(InGameOverlay::Death) => {}
        _ if !escape => {}
        Some(InGameOverlay::Sleep) => next.set(PauseState::Paused),
        _ => {
            overlay.set(InGameOverlay::None);
            next.set(PauseState::Paused);
        }
    }
}

/// While the menu is open and nobody else is in the world, the world is paused:
/// game time stands still, so the game tick does not run and nothing that moves
/// with game time moves. Real time, which the menu itself uses, runs on. Then game
/// time goes on from where it stood.
fn stop_and_run_game_time(
    pause: Option<Res<State<PauseState>>>,
    others: Others,
    shared: Option<Res<SharedWorld>>,
    time: Option<ResMut<Time<Virtual>>>,
) {
    let still = stands_still(pause, others, shared);
    if let Some(mut time) = time.filter(|time| time.is_paused() != still) {
        if still {
            time.pause();
        } else {
            time.unpause();
        }
    }
}

/// Lays the menu out, anew when the player comes back from a screen on top of it, which
/// may have changed what its buttons say.
fn spawn_pause_menu(
    mut commands: Commands,
    data_folder: Option<Res<DataFolder>>,
    world: Option<Res<Difficulty>>,
    shared: Option<Res<SharedWorld>>,
    old: Query<Entity, With<PauseMenu>>,
) {
    for old in &old {
        commands.entity(old).despawn();
    }
    let (difficulty, shared) = (current_level(world), shared.as_deref());
    let visits = shared == Some(&SharedWorld::Visited);
    commands
        .spawn((
            PauseMenu,
            DespawnOnExit(PauseState::Paused),
            world_screen(Paint::BehindSlots),
        ))
        .with_children(|screen| {
            screen
                .spawn((
                    PausePanel,
                    panel_over(Paint::BehindSlots, PANEL_WIDTH, auto()),
                ))
                .with_children(|panel| {
                    panel.spawn(title());
                    panel
                        .spawn(Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: px(BUTTON_GAP),
                            ..default()
                        })
                        .with_children(|column| {
                            for action in buttons(shared) {
                                let label = action.label(difficulty, shared);
                                column.spawn(pause_button(*action, &label));
                            }
                        });
                    if !visits && data_folder.is_some_and(|folder| !folder.can_save()) {
                        panel.spawn(cannot_save_text());
                    }
                });
        });
}

/// The menu's name, centred over the buttons.
fn title() -> impl Bundle {
    (
        Node {
            height: px(NAME_HEIGHT),
            justify_content: JustifyContent::Center,
            flex_shrink: 0.0,
            ..default()
        },
        children![(
            Text::new(PAUSED_TITLE),
            interface_text(TextStyle::PanelTitle)
        )],
    )
}

fn hide_menu(mut menus: Query<&mut Visibility, With<PauseMenu>>) {
    for mut visibility in &mut menus {
        *visibility = Visibility::Hidden;
    }
}

/// How a text stands under the buttons, centred.
fn note() -> impl Bundle {
    (
        TextLayout::justify(Justify::Center),
        Node {
            align_self: AlignSelf::Center,
            margin: UiRect::top(px(BUTTON_GAP + ABOVE_NOTE)),
            ..default()
        },
    )
}

/// The red error text, at the bottom of the menu's panel, under the buttons.
fn cannot_save_text() -> impl Bundle {
    (
        CannotSaveText,
        note(),
        Text::new(CANNOT_SAVE_TEXT),
        painted_text(TextStyle::Switch, Paint::Danger),
    )
}

/// The text that shows the world is being saved, at the bottom of the menu
/// where the error text goes.
fn saving_text() -> impl Bundle {
    (
        SavingText,
        note(),
        Text::new(SAVING_TEXT),
        interface_text(TextStyle::Hint),
    )
}

/// Shows the saving text exactly while a save is being written.
fn show_saving(
    mut commands: Commands,
    saving: Option<Res<SaveInProgress>>,
    menus: Query<Entity, With<PausePanel>>,
    shown: Query<Entity, With<SavingText>>,
    errors: Query<Entity, With<CannotSaveText>>,
) {
    match (saving.is_some(), shown.is_empty()) {
        (true, true) => {
            // A new try is under way: the error of the last one goes, and
            // the saving text takes its place.
            for error in &errors {
                commands.entity(error).despawn();
            }
            for menu in &menus {
                commands.entity(menu).with_child(saving_text());
            }
        }
        (false, false) => {
            for text in &shown {
                commands.entity(text).despawn();
            }
        }
        _ => {}
    }
}

/// Once the save is written, leaves the world for the main menu after Save
/// and Quit, keeps the menu open after Save, or closes the game if the window
/// was closed meanwhile; a save that failed keeps the world open and shows the
/// error text.
pub(super) fn finish_save(
    mut commands: Commands,
    mut saving: ResMut<SaveInProgress>,
    mut next_state: ResMut<NextState<AppState>>,
    mut exit: MessageWriter<AppExit>,
    menus: Query<Entity, With<PausePanel>>,
    shown_errors: Query<(), With<CannotSaveText>>,
) {
    let Some(saved) = check_ready(&mut saving.0) else {
        return;
    };
    let after = saving.1;
    commands.remove_resource::<SaveInProgress>();
    match saved {
        Ok(saved) => saved_then(saved, after, &mut next_state, &mut exit),
        Err(error) => show_save_error(&mut commands, &error, &menus, &shown_errors),
    }
}

/// A save is never carried over into another world.
fn forget_save(mut commands: Commands) {
    commands.remove_resource::<SaveInProgress>();
}

/// Reports where the save went and does what comes after it.
fn saved_then(
    saved: Saved,
    after: AfterSave,
    next_state: &mut NextState<AppState>,
    exit: &mut MessageWriter<AppExit>,
) {
    match saved {
        Saved::File(file) => info!("the world is saved to {}", file.display()),
    }
    match after {
        AfterSave::Stay => {}
        AfterSave::Quit => next_state.set(AppState::MainMenu),
        AfterSave::CloseGame => {
            exit.write(AppExit::Success);
        }
    }
}

/// The world stays open and the last good save as it was; the player is
/// told and can resume or try again.
fn show_save_error(
    commands: &mut Commands,
    error: &SaveWorldError,
    menus: &Query<Entity, With<PausePanel>>,
    shown_errors: &Query<(), With<CannotSaveText>>,
) {
    error!("the world is not saved: {error}");
    if shown_errors.is_empty() {
        for menu in menus {
            commands.entity(menu).with_child(cannot_save_text());
        }
    }
}

/// The arrow keys and Tab move the selection; Enter and Space press the
/// selected button; the back key, and the menu button that opened the menu,
/// close it, as Resume does.
fn navigate_with_keys(
    mut commands: Commands,
    controls: Controls,
    mut selection: ResMut<PauseSelection>,
    shown: Query<(Entity, &PauseAction)>,
    shared: Option<Res<SharedWorld>>,
    mut next: ResMut<NextState<PauseState>>,
) {
    if controls.just_pressed(Action::Cancel)
        || controls.just_pressed_beside(Action::PauseMenu, MENU)
    {
        next.set(PauseState::Playing);
        return;
    }
    let step = selection_step(&controls, true);
    if step != 0 {
        *selection = selection.moved(buttons(shared.as_deref()), step);
    }
    press_selected_on_confirm(&mut commands, &controls, &shown, &selection.0);
}

#[allow(clippy::too_many_arguments)]
fn on_pause_action(
    activate: On<Activate>,
    mut commands: Commands,
    actions: Query<&PauseAction>,
    mut selection: ResMut<PauseSelection>,
    mut next_pause: ResMut<NextState<PauseState>>,
    screen: Option<Res<State<PauseScreen>>>,
    mut next_screen: ResMut<NextState<PauseScreen>>,
    mut next_state: ResMut<NextState<AppState>>,
    mut exit: MessageWriter<AppExit>,
    mut saver: WorldSaver,
    saving: Option<Res<SaveInProgress>>,
    menus: Query<Entity, With<PausePanel>>,
    shown_errors: Query<(), With<CannotSaveText>>,
    unsaved: Option<Res<UnsavedWorld>>,
) {
    let Ok(action) = actions.get(activate.entity) else {
        return;
    };
    // A button of the menu under the settings page or the difficulty
    // screen cannot be pressed, and
    // while the world is being saved the menu takes no other choice.
    if saving.is_some() || screen.is_none_or(|screen| *screen.get() != PauseScreen::Menu) {
        return;
    }
    selection.0 = *action;
    match action {
        PauseAction::Resume => next_pause.set(PauseState::Playing),
        PauseAction::Settings => next_screen.set(PauseScreen::Settings),
        PauseAction::Difficulty => next_screen.set(PauseScreen::Difficulty),
        PauseAction::Network => next_screen.set(PauseScreen::Network),
        // The world is copied now, quickly; it is packed and written on
        // another thread, and the main menu opens once that is done.
        // A world that is never saved is left without saving it
        // (`specification/MENUS.md`, Debug world generation).
        PauseAction::SaveAndQuit if unsaved.is_some() => next_state.set(AppState::MainMenu),
        // Save keeps a world that is never saved as it is, and the menu open.
        PauseAction::Save if unsaved.is_some() => {}
        PauseAction::Save | PauseAction::SaveAndQuit => {
            let after = if *action == PauseAction::Save {
                AfterSave::Stay
            } else {
                AfterSave::Quit
            };
            match saver.snapshot() {
                Ok(job) => match AsyncComputeTaskPool::try_get() {
                    Some(pool) => commands.insert_resource(SaveInProgress(
                        pool.spawn(async move { job.write() }),
                        after,
                    )),
                    // Without a pool to write on, the save is written here.
                    None => match job.write() {
                        Ok(saved) => saved_then(saved, after, &mut next_state, &mut exit),
                        Err(error) => show_save_error(&mut commands, &error, &menus, &shown_errors),
                    },
                },
                Err(error) => show_save_error(&mut commands, &error, &menus, &shown_errors),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::testing::OwnPlayer;
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;

    use crate::controls::bindings::BACK_KEY;
    use crate::controls::simulated;
    use crate::menu::settings_page::{SettingsPage, SettingsPagePlugin};
    use crate::save::OpenWorld;
    use crate::save::SavePlugin;
    use crate::tick::TICK;
    use crate::world::streaming::MadeWorld;
    use crate::worldgen::WorldSeed;

    /// How many game ticks have run: a stand-in for every part of the world
    /// that moves on with the tick.
    #[derive(Resource, Default)]
    struct Ticks(u32);

    fn count_tick(mut ticks: ResMut<Ticks>) {
        ticks.0 += 1;
    }

    /// A folder of the test's own under the system's temporary folder,
    /// removed when the test app that holds it is dropped.
    #[derive(Resource)]
    struct Scratch(std::path::PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A fresh data folder that can be written, one per test app.
    fn writable_folder() -> (DataFolder, Option<Scratch>) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let folder = std::env::temp_dir().join(format!(
            "wanderlands-pause-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&folder);
        (
            DataFolder::open_folder(folder.clone()),
            Some(Scratch(folder)),
        )
    }

    /// A test app in a world, with the in-game menu closed. Each update
    /// lasts one game tick. Its data folder can be written.
    fn app_in_the_world() -> App {
        let (folder, scratch) = writable_folder();
        let mut app = app_in_the_world_with(folder);
        if let Some(scratch) = scratch {
            app.insert_resource(scratch);
        }
        app
    }

    /// A test app in a world whose data folder is `folder`, with the
    /// in-game menu closed.
    fn app_in_the_world_with(folder: DataFolder) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Ticks>()
            .init_state::<AppState>()
            .insert_resource(folder)
            .insert_resource(MadeWorld::new(WorldSeed::chosen(1)))
            .add_plugins((
                PauseMenuPlugin,
                SettingsPagePlugin,
                SavePlugin,
                crate::theme::ThemePlugin,
            ))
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

    #[test]
    fn a_right_click_on_a_workbench_with_escape_leaves_no_screen_open_after_resume() {
        // specification/CONTROLS.md: Escape opens the in-game menu during
        // play and closes whatever screen is open. Issue #583: a right click
        // on a workbench in the same frame left its screen open behind the
        // menu.
        use crate::modes::GameMode;
        use crate::player::tests::{AHEAD, WORKBENCH, app_in_the_yard_with, look_east, yard_with};
        let mut app = app_in_the_yard_with(
            GameMode::Survival,
            yard_with(AHEAD, WORKBENCH),
            PauseMenuPlugin,
        );
        look_east(&mut app);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Right);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::Escape);
        app.update();
        assert_eq!(
            *app.world().resource::<State<PauseState>>().get(),
            PauseState::Paused,
            "Escape opened the menu"
        );
        assert_eq!(
            *app.world().resource::<State<InGameOverlay>>().get(),
            InGameOverlay::None,
            "no screen open behind the menu"
        );
        app.world_mut()
            .resource_mut::<NextState<PauseState>>()
            .set(PauseState::Playing);
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<InGameOverlay>>().get(),
            InGameOverlay::None,
            "no screen open after Resume"
        );
    }

    #[test]
    fn the_menu_button_opens_the_in_game_menu_and_closes_it() {
        // specification/CONTROLS.md, Default layout; issue #272: it closes the
        // same way, and the cancel button closes it as Escape does.
        let mut app = app_in_the_world();
        let pad = simulated::connect(&mut app);
        let pause = |app: &App| *app.world().resource::<State<PauseState>>().get();
        for close in [GamepadButton::Start, GamepadButton::East] {
            simulated::tap(&mut app, pad, GamepadButton::Start);
            assert_eq!(pause(&app), PauseState::Paused);
            simulated::tap(&mut app, pad, close);
            assert_eq!(pause(&app), PauseState::Playing, "{close:?}");
        }
    }

    #[test]
    fn on_a_screen_its_own_buttons_come_before_the_one_that_opens_the_menu() {
        // specification/CONTROLS.md, Changing the keys: menus always work. The
        // d-pad moves the selection, so there it opens and closes nothing.
        use crate::controls::bindings::Bindings;
        let mut app = app_in_the_world();
        let pad = simulated::connect(&mut app);
        let mut bindings = app.world_mut().resource_mut::<Bindings>();
        bindings.give_button(Action::PauseMenu, GamepadButton::DPadUp);
        let pause = |app: &App| *app.world().resource::<State<PauseState>>().get();
        open_overlay(&mut app, InGameOverlay::Inventory);
        simulated::tap(&mut app, pad, GamepadButton::DPadUp);
        assert_eq!(pause(&app), PauseState::Playing, "on a screen with slots");
        open_overlay(&mut app, InGameOverlay::None);
        simulated::tap(&mut app, pad, GamepadButton::DPadUp);
        assert_eq!(pause(&app), PauseState::Paused, "in play");
        simulated::tap(&mut app, pad, GamepadButton::DPadUp);
        assert_eq!(pause(&app), PauseState::Paused, "it moves the selection");
    }

    #[test]
    fn a_controller_opens_the_settings_and_the_difficulty_and_goes_back_one_step() {
        // specification/MENUS.md, The main menu, and The in-game menu.
        use GamepadButton as Pad;
        let mut app = app_in_the_world();
        let pad = simulated::connect(&mut app);
        simulated::tap(&mut app, pad, Pad::Start);
        let screen = |app: &App| *app.world().resource::<State<PauseScreen>>().get();
        // Up from Resume wraps round to Save and quit, the last button; the
        // settings are above it, and the difficulty two above those.
        simulated::tap(&mut app, pad, Pad::DPadUp);
        for (wanted, up) in [(PauseScreen::Settings, 1), (PauseScreen::Difficulty, 2)] {
            (0..up).for_each(|_| simulated::tap(&mut app, pad, Pad::DPadUp));
            simulated::tap(&mut app, pad, Pad::South);
            assert_eq!(screen(&app), wanted);
            // The settings start on Input, whose first setting is a slider; the
            // difficulty screen on the world's level.
            let settings = app.world().resource::<crate::settings::Settings>().clone();
            let level = *app.world().resource::<Difficulty>();
            for button in [Pad::DPadDown, Pad::DPadRight, Pad::South] {
                simulated::tap(&mut app, pad, button);
            }
            let changed = if wanted == PauseScreen::Settings {
                *app.world().resource::<crate::settings::Settings>() != settings
            } else {
                *app.world().resource::<Difficulty>() != level
            };
            assert!(changed, "{wanted:?} is used, not only seen");
            simulated::tap(&mut app, pad, Pad::East);
            assert_eq!(screen(&app), PauseScreen::Menu);
        }
    }

    #[test]
    fn the_view_button_and_the_right_face_button_close_the_message_area() {
        // specification/CONTROLS.md, Default layout: they close the area only,
        // as Escape does.
        let mut app = app_in_the_world();
        let pad = simulated::connect(&mut app);
        for button in [GamepadButton::Select, GamepadButton::East] {
            app.world_mut()
                .resource_mut::<NextState<InGameOverlay>>()
                .set(InGameOverlay::Messages);
            app.update();
            simulated::tap(&mut app, pad, button);
            let world = app.world();
            assert_eq!(
                (
                    *world.resource::<State<InGameOverlay>>().get(),
                    *world.resource::<State<PauseState>>().get()
                ),
                (InGameOverlay::None, PauseState::Playing),
                "{button:?}"
            );
        }
    }

    fn button(app: &mut App, wanted: PauseAction) -> Option<Entity> {
        let mut buttons = app.world_mut().query::<(Entity, &PauseAction)>();
        buttons
            .iter(app.world())
            .find(|(_, action)| **action == wanted)
            .map(|(entity, _)| entity)
    }

    /// Activates a button, as a click does, without waiting for a save it
    /// starts.
    fn press(app: &mut App, action: PauseAction) {
        let entity = button(app, action);
        assert!(entity.is_some(), "the menu shows {action:?}");
        if let Some(entity) = entity {
            app.world_mut().trigger(Activate { entity });
        }
        app.update();
    }

    /// Whether a save is being written.
    fn saving(app: &App) -> bool {
        app.world().contains_resource::<SaveInProgress>()
    }

    /// A test that waits for a save; its body runs to the end at once.
    macro_rules! save_test {
        ($(#[$attr:meta])* fn $name:ident() $body:block) => {
            $(#[$attr])*
            #[test]
            fn $name() {
                bevy::tasks::block_on(async $body)
            }
        };
    }

    /// Gives the save being written, which runs on another thread, its turn
    /// before the next frame.
    async fn wait_for_the_save() {
        std::thread::yield_now();
    }

    /// Runs frames until the save being written is done, and one more for
    /// the state it leaves the world in to take effect (the save may also
    /// have finished in the frame that started it).
    async fn finish_saving(app: &mut App) {
        // A bound only so that a broken save fails the test instead of
        // hanging it; a save of a test world is done long before.
        for _ in 0..1_000_000 {
            if !saving(app) {
                break;
            }
            wait_for_the_save().await;
            app.update();
        }
        assert!(!saving(app), "the save is done");
        app.update();
    }

    /// Activates a button that starts no save, as a click does.
    fn activate(app: &mut App, action: PauseAction) {
        press(app, action);
        assert!(!saving(app), "{action:?} starts no save");
        app.update();
    }

    /// Activates Save and Quit, as a click does, and lets the save it starts
    /// finish.
    async fn save_and_quit(app: &mut App) {
        press(app, PauseAction::SaveAndQuit);
        finish_saving(app).await;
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
    fn escape_during_play_opens_the_menu() {
        let mut app = app_with_the_menu_open();
        assert!(menu_open(&mut app));
        assert_eq!(state(&app), AppState::InGame, "the world stays open");
    }

    #[test]
    fn resume_closes_the_menu_and_returns_to_play() {
        let mut app = app_with_the_menu_open();
        activate(&mut app, PauseAction::Resume);
        assert!(!menu_open(&mut app));
        assert_eq!(state(&app), AppState::InGame);
    }

    fn overlay(app: &App) -> Option<InGameOverlay> {
        app.world()
            .get_resource::<State<InGameOverlay>>()
            .map(|overlay| *overlay.get())
    }

    fn open_overlay(app: &mut App, overlay: InGameOverlay) {
        app.world_mut()
            .resource_mut::<NextState<InGameOverlay>>()
            .set(overlay);
        app.update();
    }

    /// A test app in a world with the inventory open.
    fn app_with_the_inventory_open() -> App {
        let mut app = app_in_the_world();
        app.world_mut()
            .resource_mut::<NextState<InGameOverlay>>()
            .set(InGameOverlay::Inventory);
        app.update();
        app
    }

    #[test]
    fn the_world_keeps_running_while_the_inventory_is_open() {
        // The user's decision: only the pause menu pauses the world.
        let mut app = app_with_the_inventory_open();
        assert_eq!(overlay(&app), Some(InGameOverlay::Inventory));
        assert!(!menu_open(&mut app));
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
        assert!(ticks_during(&mut app, 10) > 0, "the tick runs");
    }

    #[test]
    fn escape_with_the_inventory_open_closes_it_and_opens_the_menu() {
        // The user's decision: Escape opens the pause menu whatever in-game
        // menu is open, and closes that menu.
        let mut app = app_with_the_inventory_open();
        tap(&mut app, KeyCode::Escape);
        assert!(menu_open(&mut app));
        assert_eq!(overlay(&app), Some(InGameOverlay::None));
        assert_eq!(ticks_during(&mut app, 10), 0, "the world is paused");
    }

    #[test]
    fn escape_closes_the_message_area_and_opens_no_menu() {
        // specification/CONTROLS.md: "Escape closes the opened message area,
        // and then does not open the in-game menu."
        let mut app = app_in_the_world();
        app.world_mut()
            .resource_mut::<NextState<InGameOverlay>>()
            .set(InGameOverlay::Messages);
        app.update();
        tap(&mut app, KeyCode::Escape);
        assert_eq!(overlay(&app), Some(InGameOverlay::None), "the area closes");
        assert!(!menu_open(&mut app), "the menu stays closed");
    }

    #[test]
    fn escape_leaves_the_death_screen_open_and_opens_no_menu() {
        // specification/PLAYER.md, Death and return: the dead player returns
        // to the world. No spec states what Escape does on the death
        // screen; it does nothing, so the player cannot play on while dead.
        let mut app = app_in_the_world();
        app.world_mut()
            .resource_mut::<NextState<InGameOverlay>>()
            .set(InGameOverlay::Death);
        app.update();
        tap(&mut app, KeyCode::Escape);
        assert!(!menu_open(&mut app), "no spec states this");
        assert_eq!(overlay(&app), Some(InGameOverlay::Death));
    }

    #[test]
    fn escape_opens_the_menu_over_sleep_and_wakes_nobody() {
        // specification/PLAYER.md, Sleeping: the player can open the in-game menu, and
        // sleep cannot be interrupted.
        let mut app = app_in_the_world();
        app.world_mut()
            .resource_mut::<NextState<InGameOverlay>>()
            .set(InGameOverlay::Sleep);
        app.update();
        tap(&mut app, KeyCode::Escape);
        assert!(menu_open(&mut app));
        assert_eq!(overlay(&app), Some(InGameOverlay::Sleep));
        tap(&mut app, KeyCode::Escape);
        assert_eq!(overlay(&app), Some(InGameOverlay::Sleep));
    }

    #[test]
    fn escape_closes_the_menu_and_returns_to_play() {
        let mut app = app_with_the_menu_open();
        tap(&mut app, KeyCode::Escape);
        assert!(!menu_open(&mut app));
        assert_eq!(state(&app), AppState::InGame);
    }

    // specification/MENUS.md, Debug world generation: Save and Quit leaves
    // a world that is never saved for the main menu, and writes nothing.
    save_test! {
        fn save_and_quit_leaves_an_unsaved_world_without_saving_it() {
            let (folder, scratch) = writable_folder();
            let worlds = folder.worlds_folder();
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, StatesPlugin))
                .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
                .init_resource::<ButtonInput<KeyCode>>()
                .init_resource::<Ticks>()
                .init_state::<AppState>()
                .insert_resource(folder)
                .insert_resource(UnsavedWorld)
                .insert_resource(MadeWorld::new(WorldSeed::chosen(1)))
                .add_plugins((
                PauseMenuPlugin,
                SettingsPagePlugin,
                SavePlugin,
                crate::theme::ThemePlugin,
            ));
            if let Some(scratch) = scratch {
                app.insert_resource(scratch);
            }
            app.update();
            app.world_mut()
                .resource_mut::<NextState<AppState>>()
                .set(AppState::InGame);
            app.update();
            tap(&mut app, KeyCode::Escape);
            save_and_quit(&mut app).await;
            assert_eq!(state(&app), AppState::MainMenu);
            let written = worlds
                .and_then(|worlds| std::fs::read_dir(worlds).ok())
                .map_or(0, |files| files.count());
            assert_eq!(written, 0, "no world file is written");
        }
    }

    save_test! {
        fn a_successful_save_and_quit_leaves_the_world_for_the_main_menu() {
            let mut app = app_with_the_menu_open();
            save_and_quit(&mut app).await;
            assert_eq!(state(&app), AppState::MainMenu);
            assert!(!menu_open(&mut app), "the in-game menu is gone");
        }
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

    save_test! {
        fn game_time_runs_again_after_save_and_quit() {
            // The next world the player enters runs again.
            let mut app = app_with_the_menu_open();
            save_and_quit(&mut app).await;
            assert_eq!(state(&app), AppState::MainMenu);
            assert!(
                !app.world().resource::<Time<Virtual>>().is_paused(),
                "game time is not left paused"
            );
            assert!(ticks_during(&mut app, 10) > 0);
        }
    }

    // specification/MENUS.md, Starting and leaving play and The in-game
    // menu: New world opens the new world screen, where the player starts
    // the world; during play Escape opens the in-game menu; Save and Quit
    // saves the world, leaves it and returns to the main menu.
    save_test! {
        fn a_new_world_is_started_from_the_main_menu_and_left_for_it_again() {
            use crate::menu::main_menu::{MainMenuPlugin, MenuAction, MenuScreen};
            use crate::menu::new_world::{NewWorldAction, NewWorldPlugin};

            fn click<A: Component + PartialEq>(app: &mut App, wanted: A) {
                let mut buttons = app.world_mut().query::<(Entity, &A)>();
                let entity = buttons
                    .iter(app.world())
                    .find(|(_, action)| **action == wanted)
                    .map(|(entity, _)| entity);
                assert!(entity.is_some(), "the button is shown");
                if let Some(entity) = entity {
                    app.world_mut().trigger(Activate { entity });
                }
                app.update();
                app.update();
            }
            fn menu_screen(app: &App) -> Option<MenuScreen> {
                app.world()
                    .get_resource::<State<MenuScreen>>()
                    .map(|screen| *screen.get())
            }

            let (folder, scratch) = writable_folder();
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, StatesPlugin))
                .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
                .init_resource::<ButtonInput<KeyCode>>()
                .init_resource::<Ticks>()
                .init_resource::<crate::modes::WorldMode>()
                .init_state::<AppState>()
                .insert_resource(folder)
                .insert_resource(MadeWorld::new(WorldSeed::chosen(1)))
                .add_plugins((
                    MainMenuPlugin,
                    NewWorldPlugin,
                    PauseMenuPlugin,
                    SettingsPagePlugin,
                    SavePlugin,
                ));
            if let Some(scratch) = scratch {
                app.insert_resource(scratch);
            }
            app.update();
            assert_eq!(state(&app), AppState::MainMenu, "the game starts on the main menu");

            click(&mut app, MenuAction::NewWorld);
            assert_eq!(menu_screen(&app), Some(MenuScreen::NewWorld));
            click(&mut app, NewWorldAction::Start);
            assert_eq!(state(&app), AppState::InGame, "Start starts play");
            assert!(!menu_open(&mut app), "play starts without the in-game menu");

            tap(&mut app, KeyCode::Escape);
            assert!(menu_open(&mut app), "Escape opens the in-game menu");
            save_and_quit(&mut app).await;
            assert_eq!(state(&app), AppState::MainMenu, "Save and Quit leaves the world");
            assert_eq!(
                menu_screen(&app),
                Some(MenuScreen::Column),
                "the main menu shows its column again"
            );
            assert!(
                button(&mut app, PauseAction::Resume).is_none(),
                "the in-game menu is gone"
            );
            let mut column = app.world_mut().query::<&MenuAction>();
            assert!(
                column
                    .iter(app.world())
                    .any(|action| *action == MenuAction::SavedWorlds),
                "the main menu's buttons are shown"
            );
        }
    }

    /// The game's day of 24,000 ticks (`game-mechanics/LIGHT.md`, Sky light
    /// and time of day).
    const DAY: u32 = 24_000;

    /// A test app in a new world, with the main menu, the time of day, the
    /// inventory and the hotbar on screen.
    fn app_in_a_new_world_with_time_and_hotbar() -> App {
        let mut app = app_in_the_world();
        set_state(&mut app, AppState::MainMenu);
        app.add_plugins((
            crate::menu::main_menu::MainMenuPlugin,
            crate::day_night::DayNightPlugin,
            crate::player::local::OwnInputPlugin,
            crate::inventory::InventoryPlugin,
            crate::hud::hotbar::HotbarPlugin,
        ))
        .add_systems(
            OnEnter(AppState::InGame),
            crate::player::spawn_player::<MadeWorld>,
        )
        .init_resource::<crate::modes::WorldMode>()
        .insert_resource(MadeWorld::new(WorldSeed::chosen(1)));
        set_state(&mut app, AppState::InGame);
        app
    }

    fn set_state(app: &mut App, state: AppState) {
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(state);
        app.update();
    }

    /// Opens the last played world with the main menu's Continue button.
    fn continue_playing(app: &mut App) {
        use crate::menu::main_menu::MenuAction;
        let mut buttons = app.world_mut().query::<(Entity, &MenuAction)>();
        let entity = buttons
            .iter(app.world())
            .find(|(_, action)| matches!(action, MenuAction::Continue(_)))
            .map(|(entity, _)| entity);
        assert!(entity.is_some(), "the main menu shows Continue");
        if let Some(entity) = entity {
            app.world_mut().trigger(Activate { entity });
        }
        app.update();
        app.update();
        assert_eq!(state(app), AppState::InGame, "the world opens");
    }

    /// The settings in the file of the open world.
    fn saved_settings(app: &App) -> Option<crate::save::WorldSettings> {
        let id = app.world().get_resource::<OpenWorld>()?.id?;
        let folder = app.world().get_resource::<DataFolder>()?;
        let opening = crate::save::open_saved_world(folder, id).ok()?;
        Some(opening.metadata().settings.clone())
    }

    // specification/WORLD.md, Saves; issue #1020: the time of day loads back
    // as it was saved, by Save and by Save and Quit, and goes on from there.
    save_test! {
        fn a_saved_world_opens_at_the_time_of_day_it_was_saved_at() {
            use crate::day_night::PlayTime;
            let now = |app: &App| app.world().resource::<PlayTime>().time_of_day();
            let play_on = |app: &mut App, ticks: u64| {
                app.world_mut().resource_mut::<PlayTime>().ticks += ticks;
            };
            let mut app = app_in_a_new_world_with_time_and_hotbar();
            // Into the night, further into it, and past the end of the day.
            for ticks in [14_000, 3_000, 9_000] {
                // Save, then play on in the same session.
                play_on(&mut app, ticks);
                tap(&mut app, KeyCode::Escape);
                let at_save = now(&app);
                press(&mut app, PauseAction::Save);
                finish_saving(&mut app).await;
                let in_file = saved_settings(&app).map(|settings| settings.time_of_day);
                assert_eq!(in_file, Some(at_save), "after Save");
                activate(&mut app, PauseAction::Resume);

                play_on(&mut app, 500);
                tap(&mut app, KeyCode::Escape);
                let at_quit = now(&app);
                save_and_quit(&mut app).await;
                continue_playing(&mut app);
                // A few ticks run while the world opens.
                let since = (now(&app) + DAY - at_quit) % DAY;
                assert!(since < 10, "saved at {at_quit}, opened at {}", now(&app));
            }
        }
    }

    // specification/WORLD.md, Saves; issue #1020: the hotbar slot in hand
    // loads back as it was saved, and is the one marked on screen.
    save_test! {
        fn a_saved_world_opens_with_the_same_hotbar_slot_in_hand() {
            use crate::hud::slots::SlotView;
            use crate::inventory::{Inventory, Slot};
            let mut app = app_in_a_new_world_with_time_and_hotbar();
            for (at_save, at_quit) in [
                ((KeyCode::Digit7, 6), (KeyCode::Digit3, 2)),
                ((KeyCode::Digit1, 0), (KeyCode::Digit9, 8)),
            ] {
                tap(&mut app, at_save.0);
                tap(&mut app, KeyCode::Escape);
                press(&mut app, PauseAction::Save);
                finish_saving(&mut app).await;
                let in_file = saved_settings(&app)
                    .and_then(|settings| settings.inventory)
                    .map(|inventory| inventory.selected());
                assert_eq!(in_file, Some(at_save.1), "after Save");
                activate(&mut app, PauseAction::Resume);

                tap(&mut app, at_quit.0);
                tap(&mut app, KeyCode::Escape);
                save_and_quit(&mut app).await;
                continue_playing(&mut app);
                assert_eq!(app.own::<Inventory>().selected(), at_quit.1);
                // The slot in hand is the one with a ring.
                let mut views = app.world_mut().query::<(&SlotView, &Outline)>();
                let marked: Vec<Slot> = views
                    .iter(app.world())
                    .filter(|(_, outline)| outline.color.alpha() > 0.0)
                    .map(|(view, _)| view.0)
                    .collect();
                assert_eq!(marked, [Slot::Hotbar(at_quit.1)], "marked on screen");
            }
        }
    }

    save_test! {
        fn the_keyboard_alone_can_save_and_quit() {
            let mut app = app_with_the_menu_open();
            // The arrow keys reach every button; the order of the buttons is
            // not what this test checks.
            for _ in 0..PAUSE_BUTTONS.len() {
                if app.world().resource::<PauseSelection>().0 == PauseAction::SaveAndQuit {
                    break;
                }
                tap(&mut app, KeyCode::ArrowDown);
            }
            assert_eq!(
                app.world().resource::<PauseSelection>().0,
                PauseAction::SaveAndQuit
            );
            tap(&mut app, KeyCode::Enter);
            finish_saving(&mut app).await;
            assert_eq!(state(&app), AppState::MainMenu);
        }
    }

    /// A test app in a world whose data folder is `folder`, with the
    /// in-game menu opened by Escape.
    fn app_with_the_menu_open_and(folder: DataFolder) -> App {
        let mut app = app_in_the_world_with(folder);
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
    fn a_data_folder_that_can_be_written_shows_no_error_text() {
        let mut app = app_with_the_menu_open();
        assert!(error_texts(&mut app).is_empty());
    }

    #[test]
    fn the_player_can_resume_when_the_world_cannot_be_saved() {
        let mut app = app_with_the_menu_open_and(unusable());
        activate(&mut app, PauseAction::Resume);
        assert!(!menu_open(&mut app));
        assert_eq!(state(&app), AppState::InGame);
    }

    save_test! {
        fn save_and_quit_with_an_unwritable_folder_does_not_exit() {
            let mut app = app_with_the_menu_open_and(unusable());
            save_and_quit(&mut app).await;
            assert_eq!(state(&app), AppState::InGame, "the world stays open");
            assert!(menu_open(&mut app), "the menu stays open");
            assert_eq!(error_texts(&mut app).len(), 1, "the error text, once");
        }
    }

    fn pause_screen(app: &App) -> Option<PauseScreen> {
        app.world()
            .get_resource::<State<PauseScreen>>()
            .map(|screen| *screen.get())
    }

    fn settings_pages(app: &mut App) -> usize {
        let mut pages = app.world_mut().query_filtered::<(), With<SettingsPage>>();
        pages.iter(app.world()).count()
    }

    /// A test app in a world, with the settings page opened from the
    /// in-game menu.
    fn app_with_the_settings_open() -> App {
        let mut app = app_with_the_menu_open();
        activate(&mut app, PauseAction::Settings);
        app
    }

    #[test]
    fn settings_opens_the_settings_page_over_the_menu() {
        let mut app = app_with_the_settings_open();
        assert_eq!(pause_screen(&app), Some(PauseScreen::Settings));
        assert_eq!(settings_pages(&mut app), 1, "the page is shown");
        assert!(menu_open(&mut app), "the world stays paused behind it");
    }

    #[test]
    fn the_back_key_on_the_settings_page_goes_back_to_the_menu() {
        // One step only (`specification/MENUS.md`, Submenus).
        let mut app = app_with_the_settings_open();
        tap(&mut app, BACK_KEY);
        assert_eq!(pause_screen(&app), Some(PauseScreen::Menu));
        assert_eq!(settings_pages(&mut app), 0, "the page is gone");
        assert!(menu_open(&mut app), "the in-game menu is still open");
    }

    #[test]
    fn the_menu_buttons_cannot_be_pressed_under_the_settings_page() {
        let mut app = app_with_the_settings_open();
        activate(&mut app, PauseAction::Resume);
        assert!(menu_open(&mut app), "Resume was not pressed");
    }

    /// The world's difficulty.
    fn difficulty(app: &App) -> Option<crate::difficulty::Difficulty> {
        app.world()
            .get_resource::<crate::difficulty::Difficulty>()
            .copied()
    }

    /// The levels the difficulty screen shows, and the level of each dot that
    /// is shown.
    fn levels_and_marked(
        app: &mut App,
    ) -> (
        Vec<crate::difficulty::Difficulty>,
        Vec<crate::difficulty::Difficulty>,
    ) {
        use crate::menu::pause_difficulty::{CurrentLevelMark, DifficultyAction};
        let mut buttons = app.world_mut().query::<&DifficultyAction>();
        let mut levels: Vec<_> = buttons
            .iter(app.world())
            .filter_map(|action| match action {
                DifficultyAction::Level(level) => Some(*level),
                DifficultyAction::Back => None,
            })
            .collect();
        levels.sort_by_key(|level| *level as u8);
        let mut marks = app.world_mut().query::<(&CurrentLevelMark, &Visibility)>();
        let marked = marks
            .iter(app.world())
            .filter(|(_, visibility)| **visibility != Visibility::Hidden)
            .map(|(mark, _)| mark.0)
            .collect();
        (levels, marked)
    }

    /// Activates a level of the difficulty screen, as a click does.
    fn choose_level(app: &mut App, wanted: crate::difficulty::Difficulty) {
        use crate::menu::pause_difficulty::DifficultyAction;
        let mut buttons = app.world_mut().query::<(Entity, &DifficultyAction)>();
        let entity = buttons
            .iter(app.world())
            .find(|(_, action)| **action == DifficultyAction::Level(wanted))
            .map(|(entity, _)| entity);
        assert!(entity.is_some(), "the screen shows {wanted:?}");
        if let Some(entity) = entity {
            app.world_mut().trigger(Activate { entity });
        }
        app.update();
        app.update();
    }

    /// A level other than the world's current one.
    fn another_level(app: &App) -> crate::difficulty::Difficulty {
        let current = difficulty(app);
        crate::difficulty::Difficulty::ALL
            .into_iter()
            .find(|level| Some(*level) != current)
            .unwrap_or(crate::difficulty::Difficulty::Hard)
    }

    // specification/MENUS.md, The in-game menu: Difficulty shows the four
    // levels (specification/DIFFICULTY.md, Levels) and marks the world's
    // current level.
    #[test]
    fn difficulty_shows_the_four_levels_with_the_current_one_marked() {
        let mut app = app_with_the_menu_open();
        activate(&mut app, PauseAction::Difficulty);
        assert_eq!(pause_screen(&app), Some(PauseScreen::Difficulty));
        let (levels, marked) = levels_and_marked(&mut app);
        assert_eq!(levels, crate::difficulty::Difficulty::ALL.to_vec());
        assert_eq!(
            Some(marked),
            difficulty(&app).map(|current| vec![current]),
            "only the world's current level is marked, with a dot"
        );
    }

    // specification/MENUS.md, The in-game menu: the change takes effect at
    // once, without leaving the world, and the menu marks the new level.
    #[test]
    fn choosing_a_level_changes_the_difficulty_at_once_without_leaving_the_world() {
        let mut app = app_with_the_menu_open();
        activate(&mut app, PauseAction::Difficulty);
        let wanted = another_level(&app);
        choose_level(&mut app, wanted);
        assert_eq!(difficulty(&app), Some(wanted), "the world's level changed");
        assert_eq!(state(&app), AppState::InGame, "the world stays open");
        assert_eq!(levels_and_marked(&mut app).1, vec![wanted], "the dot moved");
    }

    // specification/MULTIPLAYER.md, Playing together: only the host or an admin can
    // change the difficulty.
    #[test]
    fn a_guest_does_not_change_the_difficulty() {
        let mut app = app_with_the_menu_open();
        app.insert_resource(SharedWorld::Visited);
        activate(&mut app, PauseAction::Difficulty);
        let before = difficulty(&app);
        let wanted = another_level(&app);
        choose_level(&mut app, wanted);
        assert_eq!(difficulty(&app), before);
    }

    // specification/MENUS.md, The in-game menu with other players.
    #[test]
    fn a_guest_is_offered_only_what_they_may_do_and_leaves() {
        let mut app = app_in_the_world();
        app.insert_resource(SharedWorld::Visited)
            .insert_resource(UnsavedWorld);
        tap(&mut app, KeyCode::Escape);
        let shown = texts(&mut app);
        for label in [RESUME_LABEL, SETTINGS_LABEL, LEAVE_LABEL] {
            assert!(shown.iter().any(|text| text == label), "{shown:?}");
        }
        assert_eq!(shown.len(), 4, "with the title: {shown:?}");
        tap(&mut app, KeyCode::ArrowUp);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(state(&app), AppState::MainMenu);
    }

    #[test]
    fn the_difficulty_button_names_the_worlds_level_also_after_a_change() {
        // specification/INTERFACE.md, Pause menu: the label of Difficulty
        // also names the world's current level, as in "Difficulty: Medium".
        let mut app = app_with_the_menu_open();
        let named = |app: &mut App| {
            let level = difficulty(app).map(difficulty_name).unwrap_or_default();
            texts(app).contains(&format!("Difficulty: {level}"))
        };
        assert!(named(&mut app), "when the menu opens");
        activate(&mut app, PauseAction::Difficulty);
        let wanted = another_level(&app);
        choose_level(&mut app, wanted);
        tap(&mut app, BACK_KEY);
        assert!(named(&mut app), "back from the difficulty screen");
    }

    #[test]
    fn the_world_stays_sharp_behind_the_menu_and_the_difficulty_screen() {
        // specification/INTERFACE.md, Backdrops: the world stays sharp behind
        // these two and is softened behind the settings. So the menu itself
        // must be out of sight behind the difficulty screen.
        use crate::glass::{Glass, GlassKind};
        let softened = |app: &mut App| {
            let mut glasses = app.world_mut().query::<&Glass>();
            glasses
                .iter(app.world())
                .any(|glass| glass.kind == GlassKind::Backdrop)
        };
        let menu_seen = |app: &mut App| {
            let mut menus = app
                .world_mut()
                .query_filtered::<&Visibility, With<PauseMenu>>();
            menus
                .iter(app.world())
                .any(|visibility| *visibility != Visibility::Hidden)
        };
        let mut app = app_with_the_menu_open();
        assert!(!softened(&mut app), "behind the menu");
        assert!(menu_seen(&mut app));
        activate(&mut app, PauseAction::Difficulty);
        assert!(!softened(&mut app), "behind the difficulty screen");
        assert!(!menu_seen(&mut app), "the menu is out of sight");
        tap(&mut app, BACK_KEY);
        assert!(menu_seen(&mut app), "the menu is back");
        activate(&mut app, PauseAction::Settings);
        assert!(softened(&mut app), "behind the settings");
    }

    #[test]
    fn the_menu_with_its_error_and_the_difficulty_screen_fit_the_smallest_window() {
        // specification/INTERFACE.md, The look: a panel is never cut off, down
        // to the smallest window; Pause menu: the error is under the buttons.
        use crate::glass::{Glass, GlassKind};
        use crate::menu::pause_difficulty::DifficultyAction;
        use crate::menu::{inside, laid_out_menu, place_of};
        let size = crate::app::SMALLEST_WINDOW;
        let mut app = laid_out_menu(1.0, size, unusable());
        app.add_plugins((PauseMenuPlugin, SavePlugin))
            .insert_resource(MadeWorld::new(WorldSeed::chosen(1)));
        app.insert_resource(NextState::Pending(AppState::InGame));
        app.update();
        app.insert_resource(NextState::Pending(PauseState::Paused));
        let settle = |app: &mut App| (0..3).for_each(|_| app.update());
        settle(&mut app);
        let window = Rect::from_corners(Vec2::ZERO, size);
        let panel_fits = |app: &mut App| {
            place_of::<Glass>(app, |glass| glass.kind == GlassKind::Panel)
                .is_some_and(|(panel, _)| inside(panel, window))
        };
        assert!(panel_fits(&mut app), "the menu's panel");
        // Each lies in the window and under the one before it.
        let check = |places: Vec<(String, Option<(Rect, f32)>)>| {
            let mut last = window.min.y;
            for (name, place) in places {
                assert!(place.is_some(), "{name} is laid out");
                let Some((place, _)) = place else { continue };
                assert!(inside(place, window), "{name}: {place:?}");
                assert!(place.min.y >= last, "{name} covers the one above");
                last = place.max.y;
            }
        };
        let mut places: Vec<_> = PAUSE_BUTTONS
            .iter()
            .map(|action| {
                let place = place_of::<PauseAction>(&mut app, |found| found == action);
                (format!("{action:?}"), place)
            })
            .collect();
        let error = place_of::<CannotSaveText>(&mut app, |_| true);
        places.push(("the error".to_owned(), error));
        check(places);

        activate(&mut app, PauseAction::Difficulty);
        settle(&mut app);
        // The menu behind is still laid out, out of sight.
        app.world_mut()
            .query_filtered::<Entity, With<PauseMenu>>()
            .iter(app.world())
            .collect::<Vec<_>>()
            .into_iter()
            .for_each(|menu| assert!(app.world_mut().despawn(menu)));
        assert!(panel_fits(&mut app), "the difficulty screen's panel");
        let places = crate::difficulty::Difficulty::ALL
            .map(DifficultyAction::Level)
            .into_iter()
            .chain([DifficultyAction::Back])
            .map(|action| {
                let place = place_of::<DifficultyAction>(&mut app, |found| *found == action);
                (format!("{action:?}"), place)
            })
            .collect();
        check(places);
    }

    // specification/MENUS.md, The in-game menu: the new level is saved with
    // the world.
    save_test! {
        fn a_level_chosen_in_the_menu_is_saved_with_the_world() {
            let mut app = app_with_the_menu_open();
            let (id, folder) = id_and_folder(&app);
            let file = id.and_then(|id| folder.world_file(&id));
            activate(&mut app, PauseAction::Difficulty);
            let wanted = another_level(&app);
            choose_level(&mut app, wanted);
            tap(&mut app, BACK_KEY);
            assert_eq!(pause_screen(&app), Some(PauseScreen::Menu), "back in the menu");
            save_and_quit(&mut app).await;
            let saved = file
                .and_then(|file| std::fs::read(file).ok())
                .and_then(|bytes| crate::save::open_world(std::io::Cursor::new(bytes)).ok())
                .map(|opened| opened.metadata().settings.difficulty);
            assert_eq!(saved, Some(wanted));
        }
    }

    // specification/DIFFICULTY.md, Hunger: when a world is set to peaceful,
    // the hunger bar and saturation fill up at once, here while the menu
    // still pauses the world.
    #[test]
    fn setting_peaceful_fills_hunger_and_saturation_at_once() {
        use crate::difficulty::Difficulty;
        use crate::player::hunger::{MAX_HUNGER, MAX_SATURATION, PlayerHunger};
        let mut app = app_with_the_menu_open();
        activate(&mut app, PauseAction::Difficulty);
        choose_level(&mut app, Difficulty::Hard);
        let player = app
            .world_mut()
            .spawn(PlayerHunger {
                points: 3,
                saturation: 1,
                ..PlayerHunger::default()
            })
            .id();
        choose_level(&mut app, Difficulty::Peaceful);
        let hunger = app.world().get::<PlayerHunger>(player).copied();
        assert_eq!(
            hunger.map(|hunger| (hunger.points, hunger.saturation)),
            Some((MAX_HUNGER, MAX_SATURATION))
        );
        assert!(menu_open(&mut app), "filled while the world is paused");
    }

    /// The world's id and the data folder of a test app in a world.
    fn id_and_folder(app: &App) -> (Option<crate::storage::WorldId>, DataFolder) {
        let id = app
            .world()
            .get_resource::<OpenWorld>()
            .and_then(|open| open.id);
        (id, app.world().resource::<DataFolder>().clone())
    }

    fn file_names(folder: &std::path::Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .map(|dir| {
                dir.flatten()
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    save_test! {
        fn save_and_quit_writes_the_world_file_and_leaves_no_partial_file() {
            let mut app = app_with_the_menu_open();
            let (id, folder) = id_and_folder(&app);
            assert!(id.is_some(), "the made world has an id");
            let name = app.world().resource::<OpenWorld>().name.clone();
            let file = id.and_then(|id| folder.world_file(&id));
            save_and_quit(&mut app).await;
            let opened = file
                .as_ref()
                .and_then(|file| std::fs::read(file).ok())
                .and_then(|bytes| crate::save::open_world(std::io::Cursor::new(bytes)).ok());
            assert_eq!(
                opened.map(|opened| opened.metadata().settings.name.clone()),
                Some(name),
                "the world's file, named after its id, opens as this world"
            );
            let file_name = file
                .as_ref()
                .and_then(|file| file.file_name())
                .map(|name| name.to_string_lossy().into_owned());
            assert_eq!(
                folder.worlds_folder().map(|worlds| file_names(&worlds)),
                file_name.map(|name| vec![name]),
                "only the world's file, no partial file"
            );
        }
    }

    save_test! {
        fn a_failed_write_shows_the_red_error_text_and_the_world_stays_open() {
            let mut app = app_with_the_menu_open();
            let (id, folder) = id_and_folder(&app);
            let worlds = folder.worlds_folder().unwrap_or_default();
            // A file where the folder of worlds should be: nothing can be
            // written into it, whoever runs the test.
            let _ = std::fs::remove_dir_all(&worlds);
            assert!(std::fs::write(&worlds, b"").is_ok());
            save_and_quit(&mut app).await;
            assert_eq!(state(&app), AppState::InGame, "the world stays open");
            assert!(menu_open(&mut app), "the menu stays open");
            let found = error_texts(&mut app);
            assert_eq!(found.len(), 1, "one error text");
            assert_eq!(found[0].0, CANNOT_SAVE_TEXT);

            // The player tries again once the folder can be written: the same
            // world is saved under the same id.
            assert!(std::fs::remove_file(&worlds).is_ok());
            save_and_quit(&mut app).await;
            assert_eq!(state(&app), AppState::MainMenu);
            let file = id.and_then(|id| folder.world_file(&id));
            assert!(
                file.is_some_and(|file| file.is_file()),
                "saved under its id"
            );
        }
    }

    // specification/MENUS.md, The in-game menu: Save saves the world; unlike
    // Save and Quit it does not leave it, so the player stays in the world
    // with the menu open.
    save_test! {
        fn save_writes_the_world_and_keeps_the_player_in_it() {
            let mut app = app_with_the_menu_open();
            let (id, folder) = id_and_folder(&app);
            let name = app.world().resource::<OpenWorld>().name.clone();
            press(&mut app, PauseAction::Save);
            finish_saving(&mut app).await;
            assert_eq!(state(&app), AppState::InGame, "the world stays open");
            assert!(menu_open(&mut app), "the menu stays open");
            let opened = id
                .and_then(|id| folder.world_file(&id))
                .and_then(|file| std::fs::read(file).ok())
                .and_then(|bytes| crate::save::open_world(std::io::Cursor::new(bytes)).ok());
            assert_eq!(
                opened.map(|opened| opened.metadata().settings.name.clone()),
                Some(name),
                "the world's file opens as this world"
            );
        }
    }

    save_test! {
        fn a_failed_save_leaves_the_last_good_save_untouched() {
            let mut app = app_with_the_menu_open();
            let (id, folder) = id_and_folder(&app);
            let file = id.and_then(|id| folder.world_file(&id)).unwrap_or_default();
            assert!(std::fs::write(&file, b"last good save").is_ok());
            // A folder with a file in it where the save puts its new contents
            // first: the new contents cannot be written.
            let mut partial = file.clone().into_os_string();
            partial.push(".partial");
            let partial = std::path::PathBuf::from(partial);
            assert!(std::fs::create_dir_all(partial.join("in-the-way")).is_ok());
            save_and_quit(&mut app).await;
            assert_eq!(state(&app), AppState::InGame, "the world stays open");
            assert_eq!(
                std::fs::read(&file).ok(),
                Some(b"last good save".to_vec()),
                "the last good save is as it was"
            );
        }
    }

    // specification/MENUS.md, Starting and leaving play: closing the window
    // closes the game at once, without saving.
    #[test]
    fn closing_the_window_in_a_world_closes_the_game_at_once_without_saving() {
        for paused in [false, true] {
            let mut app = app_in_a_new_world_with_time_and_hotbar();
            if paused {
                tap(&mut app, KeyCode::Escape);
            }
            let (id, folder) = id_and_folder(&app);
            close_the_window(&mut app);
            assert!(closes(&app), "the game closes, menu open: {paused}");
            assert!(!saving(&app), "no save starts, menu open: {paused}");
            let file = id.and_then(|id| folder.world_file(&id));
            assert!(
                file.is_some_and(|file| !file.exists()),
                "nothing is saved, menu open: {paused}"
            );
        }
    }

    // specification/WORLD.md, Saves: the rest of the save is read while the
    // player carries on, and a world loads back as it was saved. So a save
    // made before the rest is read still holds all of it.
    save_test! {
        fn saving_right_after_opening_a_world_keeps_all_of_its_save() {
            use crate::save::chunk::tests::sample_chunk;
            // The player's chunk, one beside it and one far away.
            let places = [IVec2::ZERO, IVec2::new(1, 0), IVec2::new(40, -40)];
            for action in [PauseAction::Save, PauseAction::SaveAndQuit] {
                let mut app = app_in_the_world();
                let (id, folder) = id_and_folder(&app);
                tap(&mut app, KeyCode::Escape);
                save_and_quit(&mut app).await;
                let file = id.and_then(|id| folder.world_file(&id)).unwrap_or_default();
                let settings = id
                    .and_then(|id| crate::save::open_saved_world(&folder, id).ok())
                    .map(|opening| opening.metadata().settings.clone());
                let mut bytes = Vec::new();
                assert!(settings.is_some_and(|settings| {
                    let chunks = places.map(sample_chunk);
                    crate::save::file::write_land(&mut bytes, &settings, &chunks).is_ok()
                }));
                assert!(std::fs::write(&file, bytes).is_ok());

                let opening = id.and_then(|id| crate::save::open_saved_world(&folder, id).ok());
                assert!(opening.is_some(), "the world opens");
                if let Some(opening) = opening {
                    opening.enter(app.world_mut());
                }
                app.update();
                tap(&mut app, KeyCode::Escape);
                press(&mut app, action);
                finish_saving(&mut app).await;

                let saved = std::fs::read(&file)
                    .ok()
                    .and_then(|bytes| crate::save::open_world(std::io::Cursor::new(bytes)).ok());
                assert!(saved.is_some(), "the save opens, {action:?}");
                if let Some(mut saved) = saved {
                    assert_eq!(saved.chunks().len(), places.len(), "{action:?}");
                    for place in places {
                        let chunk = saved.load_chunk(place).map(|loaded| loaded.chunk);
                        assert!(chunk == Some(sample_chunk(place)), "{place}, {action:?}");
                    }
                }
            }
        }
    }

    /// A save that is not done until `release` is set: it stands for a
    /// world that takes long to write.
    fn held_save(release: &std::sync::Arc<std::sync::atomic::AtomicBool>) -> SaveInProgress {
        held_save_ending(release, AfterSave::Quit, |file| Ok(Saved::File(file)))
    }

    /// [`held_save`], with what comes after it and how it ends.
    fn held_save_ending(
        release: &std::sync::Arc<std::sync::atomic::AtomicBool>,
        after: AfterSave,
        end: fn(std::path::PathBuf) -> Result<Saved, SaveWorldError>,
    ) -> SaveInProgress {
        let release = release.clone();
        SaveInProgress(
            AsyncComputeTaskPool::get().spawn(async move {
                while !release.load(std::sync::atomic::Ordering::SeqCst) {
                    bevy::tasks::futures_lite::future::yield_now().await;
                }
                end(std::path::PathBuf::new())
            }),
            after,
        )
    }

    // Issue #501: while the world is written the game keeps running its
    // frames, the menu shows that it is saving and stays open, and the
    // world is left only once the save is done.
    save_test! {
        fn the_game_keeps_running_while_the_world_is_written() {
            use std::sync::Arc;
            use std::sync::atomic::{AtomicBool, Ordering};

            let mut app = app_with_the_menu_open();
            let release = Arc::new(AtomicBool::new(false));
            app.insert_resource(held_save(&release));
            for _ in 0..5 {
                app.update();
            }
            assert!(
                texts(&mut app).contains(&SAVING_TEXT.to_owned()),
                "the menu says it is saving"
            );
            assert_eq!(
                state(&app),
                AppState::InGame,
                "the world stays open while it is written"
            );
            assert!(
                menu_open(&mut app),
                "the menu stays open while the world is written"
            );

            release.store(true, Ordering::SeqCst);
            finish_saving(&mut app).await;
            assert_eq!(
                state(&app),
                AppState::MainMenu,
                "the world is left once it is saved"
            );
        }
    }

    /// Closes the window, as the player does.
    fn close_the_window(app: &mut App) {
        let window = app.world_mut().spawn_empty().id();
        app.world_mut()
            .write_message(bevy::window::WindowCloseRequested { window });
        app.update();
    }

    /// Whether the game was told to close.
    fn closes(app: &App) -> bool {
        let exits = app
            .world()
            .resource::<bevy::ecs::message::Messages<AppExit>>();
        !exits.is_empty()
    }

    // specification/MENUS.md, Starting and leaving play: a save the player has
    // already started finishes first, and then the game closes.
    save_test! {
        fn closing_the_window_during_a_save_closes_the_game_once_it_is_written() {
            use std::sync::Arc;
            use std::sync::atomic::{AtomicBool, Ordering};

            for after in [AfterSave::Stay, AfterSave::Quit] {
                let mut app = app_in_a_new_world_with_time_and_hotbar();
                tap(&mut app, KeyCode::Escape);
                let release = Arc::new(AtomicBool::new(false));
                let save = held_save_ending(&release, after, |file| Ok(Saved::File(file)));
                app.insert_resource(save);
                close_the_window(&mut app);
                for _ in 0..5 {
                    assert!(!closes(&app), "the save is not written yet, {after:?}");
                    app.update();
                }
                release.store(true, Ordering::SeqCst);
                finish_saving(&mut app).await;
                assert!(closes(&app), "the world is saved, {after:?}");
                assert_eq!(state(&app), AppState::InGame, "no main menu, {after:?}");
            }
        }
    }

    // specification/MENUS.md: the game closes once the world is saved, so not
    // after a save that failed. The next close is one without a save.
    save_test! {
        fn a_save_that_fails_keeps_the_game_open_after_the_window_was_closed() {
            use std::sync::Arc;
            use std::sync::atomic::AtomicBool;

            let mut app = app_in_a_new_world_with_time_and_hotbar();
            tap(&mut app, KeyCode::Escape);
            let release = Arc::new(AtomicBool::new(false));
            let save = held_save_ending(&release, AfterSave::Stay, |_| {
                Err(SaveWorldError::NoFolder)
            });
            app.insert_resource(save);
            close_the_window(&mut app);
            release.store(true, std::sync::atomic::Ordering::SeqCst);
            finish_saving(&mut app).await;
            assert!(!closes(&app), "the world is not saved");
            assert!(texts(&mut app).contains(&CANNOT_SAVE_TEXT.to_owned()));
            close_the_window(&mut app);
            assert!(closes(&app), "no save is under way any more");
        }
    }

    // Issue #501: while the world is written the menu takes no other
    // choice: neither Resume nor the back key returns to play.
    save_test! {
        fn the_menu_takes_no_other_choice_while_the_world_is_written() {
            use std::sync::Arc;
            use std::sync::atomic::{AtomicBool, Ordering};

            let mut app = app_with_the_menu_open();
            let release = Arc::new(AtomicBool::new(false));
            app.insert_resource(held_save(&release));
            app.update();
            press(&mut app, PauseAction::Resume);
            tap(&mut app, BACK_KEY);
            assert!(menu_open(&mut app), "the menu stays open");
            release.store(true, Ordering::SeqCst);
            finish_saving(&mut app).await;
        }
    }

    // Issue #501: Save and Quit opens the main menu only once the world's
    // file is completely written: at the first frame of the main menu the
    // file opens as this world.
    #[test]
    fn the_main_menu_opens_only_once_the_file_is_written() {
        let mut app = app_with_the_menu_open();
        let (id, folder) = id_and_folder(&app);
        let file = id.and_then(|id| folder.world_file(&id)).unwrap_or_default();
        let name = app.world().resource::<OpenWorld>().name.clone();
        press(&mut app, PauseAction::SaveAndQuit);
        for _ in 0..1_000_000 {
            if state(&app) == AppState::MainMenu {
                break;
            }
            std::thread::yield_now();
            app.update();
        }
        assert_eq!(state(&app), AppState::MainMenu, "the world is left");
        let opened = std::fs::read(&file)
            .ok()
            .and_then(|bytes| crate::save::open_world(std::io::Cursor::new(bytes)).ok());
        assert_eq!(
            opened.map(|opened| opened.metadata().settings.name.clone()),
            Some(name),
            "the whole file is there when the main menu opens"
        );
    }
}

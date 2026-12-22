//! Closing the window while a world is open (`specification/MENUS.md`,
//! Starting and leaving play): the world is saved and then the game closes,
//! without asking.
//!
//! The in-game menu opens first, as Escape opens it. That closes the screen
//! that is open, so the stack on the pointer and the items of a crafting grid
//! go where they go when the player closes that screen, and are saved from
//! there. It pauses the world, and it says that the world is being saved. The
//! death screen stays open, because a dead player has no in-game menu; it says
//! the same.
//!
//! A save that is already being written is finished, and then the game closes.
//! Closing the window again while the world is being saved changes nothing. If
//! the save fails, the game stays open and shows the error text, and closing
//! the window again while the text shows closes the game without saving. Once
//! the player went back to play, or saved again, closing the window tries to
//! save again. A world that is never saved is closed at once.

use bevy::{prelude::*, window::WindowCloseRequested};

use super::pause_menu::{
    AfterSave, FinishesSave, PauseMenuKeys, PauseScreen, SaveInProgress, Saves,
};
use crate::app_state::{AppState, InGameOverlay, OpensOverlay, PauseState};
use crate::player::death::ReturnsToWorld;
use crate::save::WorldSaver;
use crate::save::open_world::UnsavedWorld;

/// How far closing the window has come, before and after the save itself.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Closing {
    /// The window was closed; the world is saved once the screens made way.
    Asked,
    /// The save failed: closing the window again closes the game without it.
    Refused,
}

pub(super) struct CloseWindowPlugin;

impl Plugin for CloseWindowPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<WindowCloseRequested>()
            .add_systems(
                Update,
                (
                    ask_to_close,
                    save_and_close.run_if(resource_exists_and_equals(Closing::Asked)),
                )
                    .chain()
                    // What the player did in the same frame is known by then.
                    .after(OpensOverlay)
                    .after(PauseMenuKeys)
                    .after(ReturnsToWorld)
                    .before(FinishesSave),
            )
            .add_systems(OnExit(PauseState::Paused), forget_refusal)
            .add_systems(OnExit(InGameOverlay::Death), forget_refusal)
            .add_systems(OnExit(AppState::InGame), forget_closing);
    }
}

/// The window was closed while a world is open. The main menu answers it
/// itself (`super::main_menu`).
fn ask_to_close(
    mut commands: Commands,
    mut requests: MessageReader<WindowCloseRequested>,
    state: Res<State<AppState>>,
    closing: Option<Res<Closing>>,
    unsaved: Option<Res<UnsavedWorld>>,
    mut exit: MessageWriter<AppExit>,
) {
    if requests.read().count() == 0 || *state.get() != AppState::InGame {
        return;
    }
    if unsaved.is_some() || closing.is_some_and(|closing| *closing == Closing::Refused) {
        exit.write(AppExit::Success);
    } else {
        commands.insert_resource(Closing::Asked);
    }
}

/// Saves the world as soon as the in-game menu or the death screen is open
/// and nothing else, and opens the menu if neither is.
#[allow(clippy::too_many_arguments)]
fn save_and_close(
    mut commands: Commands,
    pause: Res<State<PauseState>>,
    screen: Option<Res<State<PauseScreen>>>,
    overlay: Res<State<InGameOverlay>>,
    mut next_pause: ResMut<NextState<PauseState>>,
    mut next_screen: ResMut<NextState<PauseScreen>>,
    mut next_overlay: ResMut<NextState<InGameOverlay>>,
    saving: Option<ResMut<SaveInProgress>>,
    mut saver: WorldSaver,
    mut saves: Saves,
) {
    // The world stands still while it is saved, so the save under way holds
    // all of it.
    if let Some(mut saving) = saving {
        saving.1 = AfterSave::Close;
        commands.remove_resource::<Closing>();
        return;
    }
    // A screen is just opening or closing: wait until it has.
    if !matches!(*next_pause, NextState::Unchanged)
        || !matches!(*next_screen, NextState::Unchanged)
        || !matches!(*next_overlay, NextState::Unchanged)
    {
        return;
    }
    let menu = screen.is_some_and(|screen| *screen.get() == PauseScreen::Menu);
    let paused = *pause.get() == PauseState::Paused;
    match overlay.get() {
        InGameOverlay::Death => saves.start(&mut saver, AfterSave::Close),
        InGameOverlay::None if menu => saves.start(&mut saver, AfterSave::Close),
        InGameOverlay::None if paused => next_screen.set(PauseScreen::Menu),
        _ => {
            next_overlay.set_if_different(InGameOverlay::None);
            next_pause.set_if_different(PauseState::Paused);
        }
    }
}

/// The error text is gone, so the next time the window is closed the world is
/// saved first again.
fn forget_refusal(mut commands: Commands, closing: Option<Res<Closing>>) {
    if closing.is_some_and(|closing| *closing == Closing::Refused) {
        commands.remove_resource::<Closing>();
    }
}

/// Closing is never carried over into another world.
fn forget_closing(mut commands: Commands) {
    commands.remove_resource::<Closing>();
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use bevy::ecs::message::Messages;
    use bevy::input::mouse::AccumulatedMouseMotion;
    use bevy::state::app::StatesPlugin;
    use bevy::tasks::AsyncComputeTaskPool;
    use bevy::time::TimeUpdateStrategy;
    use bevy::ui_widgets::Activate;
    use bevy::window::PrimaryWindow;

    use super::super::death_screen::{DeathScreenPlugin, ReturnButton};
    use super::super::main_menu::MainMenuPlugin;
    use super::super::pause_menu::{CANNOT_SAVE_TEXT, PauseAction, PauseMenuPlugin, SAVING_TEXT};
    use super::super::settings_page::SettingsPagePlugin;
    use super::*;
    use crate::combat::damage::Health;
    use crate::inventory::drops::{DroppedItemsPlugin, ItemWorld};
    use crate::inventory::pointer::HeldStack;
    use crate::inventory::{Inventory, InventoryPlugin, Slot};
    use crate::items::stack::ItemStack;
    use crate::modes::GameMode;
    use crate::player::movement::Body;
    use crate::player::{GroundPlugin, PlayerPlugin};
    use crate::save::last_played::scratch::Scratch;
    use crate::save::{OpenWorld, SavePlugin, open_saved_world};
    use crate::storage::{DataFolder, WorldId};
    use crate::world::simulation::{ChunkDistance, DistanceSettings};
    use crate::world::streaming::{ChunkStreamingPlugin, MadeWorld};
    use crate::worldgen::WorldSeed;

    const DIRT: &str = "wanderlands:item:dirt";
    const SAND: &str = "wanderlands:item:sand";

    /// A test app on the main menu with the menus, the player, their items
    /// and the smallest land. No game time passes in it.
    fn app(folder: &DataFolder) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_state::<AppState>()
            .insert_resource(folder.clone())
            .insert_resource(DistanceSettings {
                simulation: ChunkDistance::of_chunks(9),
                view: ChunkDistance::of_chunks(9),
            })
            .add_plugins((
                MainMenuPlugin,
                PauseMenuPlugin,
                SettingsPagePlugin,
                DeathScreenPlugin,
                crate::theme::ThemePlugin,
                SavePlugin,
                InventoryPlugin,
                DroppedItemsPlugin::<MadeWorld>::default(),
                PlayerPlugin,
                GroundPlugin::<MadeWorld>::default(),
                ChunkStreamingPlugin,
            ));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app
    }

    /// A test app in a new world.
    fn app_in_a_world(folder: &DataFolder) -> App {
        let mut app = app(folder);
        app.insert_resource(MadeWorld::new(WorldSeed::chosen(7)));
        set(&mut app, AppState::InGame);
        app
    }

    fn set<S: bevy::state::state::FreelyMutableState>(app: &mut App, state: S) {
        app.world_mut().resource_mut::<NextState<S>>().set(state);
        app.update();
    }

    /// Asks the window to close, as its close button does, and runs a frame.
    fn close_window(app: &mut App) {
        let mut windows = app
            .world_mut()
            .query_filtered::<Entity, With<PrimaryWindow>>();
        let window = windows.single(app.world());
        assert!(window.is_ok(), "one window");
        if let Ok(window) = window {
            app.world_mut()
                .write_message(WindowCloseRequested { window });
        }
        app.update();
    }

    /// Whether the game closes.
    fn closes(app: &App) -> bool {
        !app.world().resource::<Messages<AppExit>>().is_empty()
    }

    fn says(app: &mut App, wanted: &str) -> bool {
        let mut texts = app.world_mut().query::<&Text>();
        texts.iter(app.world()).any(|text| text.0 == wanted)
    }

    /// Runs frames until `done`; a bound only so that a broken save fails the
    /// test instead of hanging it.
    fn run_until(app: &mut App, done: impl Fn(&mut App) -> bool) -> bool {
        for _ in 0..50_000 {
            if done(app) {
                return true;
            }
            std::thread::yield_now();
            app.update();
        }
        false
    }

    fn world_id(app: &App) -> Option<WorldId> {
        app.world().get_resource::<OpenWorld>().and_then(|o| o.id)
    }

    /// The world with `id` opened from its file in a game started anew.
    fn reopened(folder: &DataFolder, id: Option<WorldId>) -> App {
        let mut app = app(folder);
        let opening = id.and_then(|id| open_saved_world(folder, id).ok());
        assert!(opening.is_some(), "the world is saved and opens");
        if let Some(opening) = opening {
            opening.enter(app.world_mut());
        }
        app.update();
        app.update();
        app
    }

    /// How many items of the kind `id` the player has or that lie in the
    /// world.
    fn count(app: &App, id: &str) -> u32 {
        let inventory = app.world().resource::<Inventory>();
        let world = app.world().resource::<MadeWorld>();
        let carried = inventory.hotbar().iter().chain(inventory.grid()).flatten();
        carried
            .chain(world.lying_items().iter().map(|item| &item.stack))
            .filter(|stack| stack.id == id)
            .map(|stack| stack.count)
            .sum()
    }

    /// Puts something in the way of the save, so that it fails.
    fn block_the_save(folder: &DataFolder, id: Option<WorldId>) -> PathBuf {
        let file = id.and_then(|id| folder.world_file(&id)).unwrap_or_default();
        let mut partial = file.into_os_string();
        partial.push(".partial");
        let partial = PathBuf::from(partial);
        assert!(std::fs::create_dir_all(partial.join("in-the-way")).is_ok());
        partial
    }

    fn player<C: Component + Clone>(app: &mut App) -> Option<C> {
        let mut players = app.world_mut().query_filtered::<&C, With<Body>>();
        players.iter(app.world()).next().cloned()
    }

    // specification/MENUS.md, Starting and leaving play; specification/ITEMS.md:
    // what is on the pointer or in a crafting grid when a screen closes is
    // not lost.
    #[test]
    fn closing_the_window_saves_the_world_with_any_screen_open_and_then_closes_the_game() {
        use InGameOverlay as Overlay;
        let open: [fn(&mut App); 9] = [
            |_| {},
            |app| set(app, Overlay::Inventory),
            |app| set(app, Overlay::Workbench),
            |app| set(app, Overlay::Furnace),
            |app| set(app, Overlay::Chest),
            |app| set(app, Overlay::Messages),
            |app| set(app, PauseState::Paused),
            |app| {
                set(app, PauseState::Paused);
                set(app, PauseScreen::Settings);
            },
            |app| {
                set(app, PauseState::Paused);
                set(app, PauseScreen::Difficulty);
            },
        ];
        for (case, open) in open.into_iter().enumerate() {
            let scratch = Scratch::new(&format!("close-{case}"));
            let mut app = app_in_a_world(scratch.folder());
            let id = world_id(&app);
            open(&mut app);
            {
                let world = app.world_mut();
                world.resource_mut::<Inventory>().select(4);
                let shown = *world.resource::<State<Overlay>>().get();
                let mut dirt = Some(ItemStack::new(DIRT, 3));
                let slot = match shown {
                    Overlay::Inventory | Overlay::Workbench => Slot::Craft(0),
                    _ => Slot::Grid(0),
                };
                let mut inventory = world.resource_mut::<Inventory>();
                inventory.click(slot, &mut dirt, MouseButton::Left, GameMode::Survival);
                if Overlay::WITH_SLOTS.contains(&shown) {
                    world.resource_mut::<HeldStack>().0 = Some(ItemStack::new(SAND, 5));
                } else {
                    inventory.add(&ItemStack::new(SAND, 5));
                }
            }
            close_window(&mut app);
            assert!(run_until(&mut app, |app| closes(app)), "screen {case}");
            let app = reopened(scratch.folder(), id);
            assert_eq!(
                (count(&app, DIRT), count(&app, SAND)),
                (3, 5),
                "screen {case}"
            );
            assert_eq!(app.world().resource::<Inventory>().selected(), 4);
        }
    }

    #[test]
    fn a_dead_players_world_is_saved_and_opens_with_the_player_still_dead() {
        let scratch = Scratch::new("close-dead");
        let mut app = app_in_a_world(scratch.folder());
        let id = world_id(&app);
        app.world_mut()
            .resource_mut::<Inventory>()
            .add(&ItemStack::new(DIRT, 3));
        let mut healths = app.world_mut().query_filtered::<&mut Health, With<Body>>();
        for mut health in healths.iter_mut(app.world_mut()) {
            *health = Health::of(0.0);
        }
        let dead = |app: &App| {
            *app.world().resource::<State<InGameOverlay>>().get() == InGameOverlay::Death
        };
        app.update();
        app.update();
        assert!(dead(&app), "the death screen is open");
        close_window(&mut app);
        assert!(run_until(&mut app, |app| closes(app)));
        assert!(dead(&app), "no other screen took its place");

        let app = reopened(scratch.folder(), id);
        assert!(dead(&app), "the player still has to return to the world");
        assert_eq!(count(&app, DIRT), 3, "the dropped items lie there");
    }

    #[test]
    fn a_world_that_cannot_be_saved_stays_open_and_closes_unsaved_the_next_time() {
        for dead in [false, true] {
            let scratch = Scratch::new(&format!("close-refused-{dead}"));
            let mut app = app_in_a_world(scratch.folder());
            let id = world_id(&app);
            block_the_save(scratch.folder(), id);
            if dead {
                set(&mut app, InGameOverlay::Death);
            }
            close_window(&mut app);
            assert!(
                run_until(&mut app, |app| closes(app) || says(app, CANNOT_SAVE_TEXT)),
                "dead: {dead}"
            );
            assert!(!closes(&app), "the game stays open, dead: {dead}");
            assert!(player::<Body>(&mut app).is_some(), "in the world");
            app.update();
            assert!(!closes(&app), "it waits for the player, dead: {dead}");

            close_window(&mut app);
            assert!(closes(&app), "closed without saving, dead: {dead}");
            let file = id.and_then(|id| scratch.folder().world_file(&id));
            assert!(file.is_some_and(|file| !file.exists()), "nothing is saved");
        }
    }

    // No spec says it: a refusal the player has seen and left behind does not
    // give up what they play after it.
    #[test]
    fn after_playing_on_from_a_failed_save_closing_saves_again() {
        let scratch = Scratch::new("close-later");
        let mut app = app_in_a_world(scratch.folder());
        let id = world_id(&app);
        let in_the_way = block_the_save(scratch.folder(), id);
        close_window(&mut app);
        assert!(run_until(&mut app, |app| says(app, CANNOT_SAVE_TEXT)));
        set(&mut app, PauseState::Playing);
        assert!(std::fs::remove_dir_all(in_the_way).is_ok());
        close_window(&mut app);
        assert!(run_until(&mut app, |app| closes(app)));
        let _ = reopened(scratch.folder(), id);
    }

    /// A save that is not done until `release` is set, and then succeeds: it
    /// stands for a world that takes long to write.
    fn held_save(release: &Arc<AtomicBool>, after: AfterSave) -> SaveInProgress {
        let release = release.clone();
        SaveInProgress(
            AsyncComputeTaskPool::get().spawn(async move {
                while !release.load(Ordering::SeqCst) {
                    bevy::tasks::futures_lite::future::yield_now().await;
                }
                Ok(crate::save::Saved::File(PathBuf::new()))
            }),
            after,
        )
    }

    #[test]
    fn closing_the_window_while_the_world_is_being_saved_waits_for_the_save() {
        for after in [AfterSave::Stay, AfterSave::Quit, AfterSave::Close] {
            let scratch = Scratch::new(&format!("close-saving-{after:?}"));
            let mut app = app_in_a_world(scratch.folder());
            set(&mut app, PauseState::Paused);
            let release = Arc::new(AtomicBool::new(false));
            app.insert_resource(held_save(&release, after));
            for _ in 0..5 {
                close_window(&mut app);
                assert!(!closes(&app), "the save is not cut off, {after:?}");
            }
            assert!(says(&mut app, SAVING_TEXT));
            release.store(true, Ordering::SeqCst);
            assert!(run_until(&mut app, |app| closes(app)), "{after:?}");
        }
    }

    #[test]
    fn a_dead_player_stays_dead_while_the_closing_game_saves() {
        let scratch = Scratch::new("close-return");
        let mut app = app_in_a_world(scratch.folder());
        set(&mut app, InGameOverlay::Death);
        let release = Arc::new(AtomicBool::new(false));
        app.insert_resource(held_save(&release, AfterSave::Close));
        app.update();
        assert!(says(&mut app, SAVING_TEXT));
        let mut buttons = app
            .world_mut()
            .query_filtered::<Entity, With<ReturnButton>>();
        let button = buttons.iter(app.world()).next();
        assert!(button.is_some());
        if let Some(entity) = button {
            app.world_mut().trigger(Activate { entity });
        }
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<InGameOverlay>>().get(),
            InGameOverlay::Death
        );
        release.store(true, Ordering::SeqCst);
        assert!(run_until(&mut app, |app| closes(app)));
    }

    // specification/MENUS.md, Debug world generation: the world is never
    // saved.
    #[test]
    fn a_world_that_is_never_saved_is_closed_without_saving_it() {
        let scratch = Scratch::new("close-unsaved");
        let mut app = app(scratch.folder());
        app.insert_resource(UnsavedWorld);
        app.insert_resource(MadeWorld::new(WorldSeed::chosen(7)));
        set(&mut app, AppState::InGame);
        close_window(&mut app);
        assert!(closes(&app));
        let files = scratch
            .folder()
            .worlds_folder()
            .and_then(|worlds| std::fs::read_dir(worlds).ok())
            .map_or(0, |files| files.count());
        assert_eq!(files, 0, "no world file is written");
    }

    // specification/WORLD.md, Saves: the rest of the save is read while the
    // player carries on, so most of it is not in the world yet.
    #[test]
    fn closing_right_after_opening_a_world_keeps_all_of_its_save() {
        let scratch = Scratch::new("close-loading");
        let mut app = app_in_a_world(scratch.folder());
        let id = world_id(&app);
        assert!(run_until(&mut app, |app| {
            app.world().resource::<MadeWorld>().made_chunks().count() == 9
        }));
        close_window(&mut app);
        assert!(run_until(&mut app, |app| closes(app)));
        let place = player::<Body>(&mut app).map(|body| body.feet);
        let chunks = || {
            let opening = id.and_then(|id| scratch.folder().world_file(&id));
            opening
                .and_then(|file| std::fs::read(file).ok())
                .and_then(|bytes| crate::save::open_world(std::io::Cursor::new(bytes)).ok())
                .map(|opened| opened.chunks())
        };
        let saved = chunks();
        assert!(saved.as_ref().is_some_and(|saved| saved.len() == 9));

        // The first frame in the world is the one the window is closed in.
        let mut app = self::app(scratch.folder());
        let opening = id.and_then(|id| open_saved_world(scratch.folder(), id).ok());
        assert!(opening.is_some());
        if let Some(opening) = opening {
            opening.enter(app.world_mut());
        }
        close_window(&mut app);
        assert!(run_until(&mut app, |app| closes(app)));
        assert_eq!(chunks(), saved);
        let mut app = reopened(scratch.folder(), id);
        assert_eq!(player::<Body>(&mut app).map(|body| body.feet), place);
    }

    /// The buttons of the in-game menu still answer after a failed save.
    #[test]
    fn the_player_can_resume_after_the_window_could_not_be_closed() {
        let scratch = Scratch::new("close-resume");
        let mut app = app_in_a_world(scratch.folder());
        block_the_save(scratch.folder(), world_id(&app));
        close_window(&mut app);
        assert!(run_until(&mut app, |app| says(app, CANNOT_SAVE_TEXT)));
        let mut buttons = app.world_mut().query::<(Entity, &PauseAction)>();
        let resume = buttons
            .iter(app.world())
            .find(|(_, action)| **action == PauseAction::Resume)
            .map(|(entity, _)| entity);
        assert!(resume.is_some());
        if let Some(entity) = resume {
            app.world_mut().trigger(Activate { entity });
        }
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<PauseState>>().get(),
            PauseState::Playing
        );
    }
}

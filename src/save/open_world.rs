//! Saving the world the player is in to its file in the data folder
//! (`specification/WORLD.md`, Saves; `game-mechanics/SAVING.md`, Save
//! locations and When the data folder cannot be used).
//!
//! When a world is made it gets its id ([`OpenWorld`]), and every save of it
//! goes to the file named after that id. The save is put together in memory
//! first and then written with [`write_replacing`], so a save that fails at
//! any step leaves the last good save of the world as it was.

use std::fmt;
use std::io;
use std::path::PathBuf;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::app_state::AppState;
use crate::day_night::DayClock;
use crate::difficulty::Difficulty;
use crate::modes::GameMode;
use crate::player::movement::Body;
use crate::storage::{DataFolder, StorageError, WorldId, write_replacing};
use crate::world::streaming::{MadeWorld, chunk_of_feet};

use super::file::{SaveError, write_world};
use super::made_world::capture_chunk;
use super::metadata::WorldSettings;

/// Who the world the player is in is: its id and its name. Its time of day
/// ([`DayClock`]), difficulty ([`Difficulty`]) and game mode ([`GameMode`])
/// are resources of their own areas, which the save reads.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct OpenWorld {
    /// The world's id, given when the world was made. `None` when no id
    /// could be given, because the data folder cannot be written; such a
    /// world cannot be saved.
    pub id: Option<WorldId>,
    /// The world's name, display text only.
    pub name: String,
}

impl OpenWorld {
    /// A world being made now, with an id no saved world in `folder` has.
    pub fn new(folder: &DataFolder) -> Result<Self, StorageError> {
        let new = folder.new_world()?;
        Ok(Self {
            id: Some(new.id),
            ..Self::without_id()
        })
    }

    /// A world that has no id, because none could be given.
    fn without_id() -> Self {
        Self {
            id: None,
            name: default_name(),
        }
    }
}

/// A new world's default name: 8 random characters from `a` to `z`, `A` to
/// `Z` and `0` to `9` (`game-mechanics/MISC.md`, World names). That is the
/// form of a world id, so the id maker makes it; it is not the world's id.
fn default_name() -> String {
    WorldId::new_unused(crate::storage::world_id::system_random, |_| false)
        .map(|name| name.to_string())
        .unwrap_or_default()
}

/// Why the world was not saved.
#[derive(Debug)]
pub enum SaveWorldError {
    /// There is no data folder that can be written.
    NoFolder,
    /// No world is open, it has no id, or it has no time of day or
    /// difficulty.
    NoWorld,
    /// The world could not be put into the save format.
    Format(SaveError),
    /// The file could not be written.
    Write(io::Error),
}

impl fmt::Display for SaveWorldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoFolder => write!(f, "the data folder cannot be written"),
            Self::NoWorld => write!(f, "no world with an id is open"),
            Self::Format(error) => error.fmt(f),
            Self::Write(error) => write!(f, "the world's file could not be written: {error}"),
        }
    }
}

impl std::error::Error for SaveWorldError {}

/// Where a save went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saved {
    /// The world's file was written.
    File(PathBuf),
    /// The web build keeps worlds in the browser's storage, which nothing
    /// writes yet: nothing was saved.
    NotInBrowserStorageYet,
}

/// Saves the made chunks of `world` with `settings` to `file`. The save is
/// put together in memory first, so a world that cannot be saved never
/// touches the file, and the file is replaced only when all of it is
/// written.
pub fn save_world_to(
    file: &std::path::Path,
    settings: &WorldSettings,
    world: &MadeWorld,
) -> Result<(), SaveWorldError> {
    let mut places: Vec<IVec2> = world.made_chunks().iter().copied().collect();
    places.sort_by_key(|chunk| (chunk.y, chunk.x));
    let chunks: Vec<_> = places
        .into_iter()
        .filter_map(|chunk| capture_chunk(world, chunk))
        .collect();
    let mut bytes = Vec::new();
    write_world(&mut bytes, settings, &chunks).map_err(SaveWorldError::Format)?;
    write_replacing(file, |out| out.write_all(&bytes)).map_err(SaveWorldError::Write)
}

/// Everything a save of the open world reads.
#[derive(SystemParam)]
pub struct WorldSaver<'w, 's> {
    folder: Option<Res<'w, DataFolder>>,
    open: Option<Res<'w, OpenWorld>>,
    world: Option<Res<'w, MadeWorld>>,
    mode: Option<Res<'w, GameMode>>,
    clock: Option<Res<'w, DayClock>>,
    difficulty: Option<Res<'w, Difficulty>>,
    players: Query<'w, 's, &'static Body>,
}

impl WorldSaver<'_, '_> {
    /// Saves the open world to its file in the data folder.
    pub fn save(&self) -> Result<Saved, SaveWorldError> {
        let folder = self.folder.as_deref().ok_or(SaveWorldError::NoFolder)?;
        if *folder == DataFolder::BrowserStorage {
            return Ok(Saved::NotInBrowserStorageYet);
        }
        if !folder.can_save() {
            return Err(SaveWorldError::NoFolder);
        }
        let (Some(open), Some(world), Some(clock), Some(difficulty)) = (
            self.open.as_deref(),
            self.world.as_deref(),
            self.clock.as_deref(),
            self.difficulty.as_deref(),
        ) else {
            return Err(SaveWorldError::NoWorld);
        };
        let id = open.id.as_ref().ok_or(SaveWorldError::NoWorld)?;
        let file = folder.world_file(id).ok_or(SaveWorldError::NoFolder)?;
        let settings = WorldSettings {
            name: open.name.clone(),
            seed: world.seed(),
            time_of_day: clock.tick(),
            difficulty: *difficulty,
            game_mode: self.mode.as_deref().copied().unwrap_or_default(),
            // A world with no player in it keeps the chunk at the origin as
            // the player's chunk.
            player_chunk: self
                .players
                .iter()
                .next()
                .map(|body| chunk_of_feet(body.feet))
                .unwrap_or_default(),
        };
        save_world_to(&file, &settings, world)?;
        Ok(Saved::File(file))
    }
}

/// Gives each world its id when it is made, and forgets it when the player
/// leaves the world.
pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), open_new_world)
            .add_systems(OnExit(AppState::InGame), forget_open_world);
    }
}

/// A world entered without a saved one is a new world: it gets an id that
/// no saved world has. A world a test or a loader put in first keeps its id.
fn open_new_world(
    mut commands: Commands,
    existing: Option<Res<OpenWorld>>,
    folder: Option<Res<DataFolder>>,
) {
    if existing.is_some() {
        return;
    }
    let world = match folder.as_deref().map(OpenWorld::new) {
        Some(Ok(world)) => world,
        Some(Err(error)) => {
            warn!("the new world has no id and cannot be saved: {error}");
            OpenWorld::without_id()
        }
        None => OpenWorld::without_id(),
    };
    commands.insert_resource(world);
}

fn forget_open_world(mut commands: Commands) {
    commands.remove_resource::<OpenWorld>();
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use std::fs;
    use std::io::Cursor;

    use bevy::ecs::system::RunSystemOnce;
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::app_state::playing;
    use crate::day_night::DayClockPlugin;
    use crate::difficulty::DifficultyPlugin;
    use crate::save::file::open_world;
    use crate::save::metadata::Metadata;
    use crate::tick::TICK;
    use crate::worldgen::WorldSeed;

    fn scratch(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("wanderlands-save-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        assert!(fs::create_dir_all(&folder).is_ok(), "scratch folder made");
        folder
    }

    fn settings(chunk: IVec2) -> WorldSettings {
        WorldSettings {
            name: "Test".to_owned(),
            seed: WorldSeed::chosen(9),
            time_of_day: 0,
            difficulty: Difficulty::Easy,
            game_mode: GameMode::Survival,
            player_chunk: chunk,
        }
    }

    #[test]
    fn the_saved_file_holds_every_made_chunk() {
        let root = scratch("made-chunks");
        let file = root.join("worlds").join("abcdefgh.wlworld");
        let chunk = IVec2::new(2, -1);
        let mut world = MadeWorld::new(WorldSeed::chosen(9));
        world.make_chunk(chunk);
        assert!(save_world_to(&file, &settings(chunk), &world).is_ok());
        let opened = fs::read(&file)
            .ok()
            .and_then(|bytes| open_world(Cursor::new(bytes)).ok());
        assert_eq!(opened.map(|opened| opened.chunks()), Some(vec![chunk]));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_world_that_cannot_be_put_into_the_save_format_leaves_the_last_good_save_untouched() {
        let root = scratch("bad-settings");
        let file = root.join("abcdefgh.wlworld");
        assert!(fs::write(&file, b"last good save").is_ok());
        let world = MadeWorld::new(WorldSeed::chosen(9));
        let mut bad = settings(IVec2::ZERO);
        // Not a tick of the day (`game-mechanics/LIGHT.md`): the metadata
        // refuses it.
        bad.time_of_day = u32::MAX;
        assert!(save_world_to(&file, &bad, &world).is_err());
        assert_eq!(fs::read(&file).ok(), Some(b"last good save".to_vec()));
        let _ = fs::remove_dir_all(root);
    }

    /// Game ticks that ran while the world moved on.
    #[derive(Resource, Default)]
    struct Ticks(u32);

    fn count_tick(mut ticks: ResMut<Ticks>) {
        ticks.0 += 1;
    }

    /// A test app that enters a world whose time of day is `clock` and whose
    /// difficulty is `difficulty`, as a loader or the new world screen would
    /// give them, with its data folder in `root`. Each update lasts one game
    /// tick.
    fn app_in_a_world(root: &std::path::Path, clock: DayClock, difficulty: Difficulty) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
            .init_state::<AppState>()
            .init_resource::<Ticks>()
            .insert_resource(DataFolder::open_folder(root.to_path_buf()))
            .insert_resource(MadeWorld::new(WorldSeed::chosen(9)))
            .insert_resource(clock)
            .insert_resource(difficulty)
            .add_plugins((SavePlugin, DayClockPlugin, DifficultyPlugin))
            .add_systems(FixedUpdate, count_tick.run_if(playing));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    fn clock_of(app: &App) -> Option<u32> {
        app.world()
            .get_resource::<DayClock>()
            .map(|clock| clock.tick())
    }

    /// Saves the world of `app` and reads back the metadata of its file.
    fn save_and_read(app: &mut App) -> Option<Metadata> {
        let saved = app
            .world_mut()
            .run_system_once(|saver: WorldSaver| saver.save().ok())
            .ok()
            .flatten();
        let Some(Saved::File(file)) = saved else {
            return None;
        };
        let bytes = fs::read(file).ok()?;
        open_world(Cursor::new(bytes))
            .ok()
            .map(|opened| opened.metadata().clone())
    }

    // specification/WORLD.md, Saves: the save keeps the world's time of day
    // as it is when the save is made, not a fixed tick.
    #[test]
    fn the_save_keeps_the_time_of_day_the_world_is_at() {
        let root = scratch("time-of-day");
        let start = DayClock::at(12_345).unwrap_or(DayClock::NEW_WORLD);
        let mut app = app_in_a_world(&root, start, Difficulty::Medium);
        for _ in 0..30 {
            app.update();
        }
        let now = clock_of(&app);
        assert!(now.is_some_and(|now| now != 12_345), "the clock moved on");
        let saved = save_and_read(&mut app).map(|m| m.settings.time_of_day);
        assert_eq!(saved, now);
        let _ = fs::remove_dir_all(root);
    }

    // specification/DIFFICULTY.md and WORLD.md, Saves: a world saved with
    // each level loads with that level.
    #[test]
    fn the_save_keeps_the_worlds_difficulty() {
        for level in Difficulty::ALL {
            let root = scratch(&format!("difficulty-{level:?}"));
            let mut app = app_in_a_world(&root, DayClock::NEW_WORLD, level);
            let saved = save_and_read(&mut app).map(|m| m.settings.difficulty);
            assert_eq!(saved, Some(level));
            let _ = fs::remove_dir_all(root);
        }
    }

    // Issue #187: after save and load the clock goes on from the time it
    // was saved at.
    #[test]
    fn a_loaded_world_goes_on_from_its_saved_time() {
        let root = scratch("goes-on");
        let start = DayClock::at(23_990).unwrap_or(DayClock::NEW_WORLD);
        let mut first = app_in_a_world(&root, start, Difficulty::Hard);
        for _ in 0..5 {
            first.update();
        }
        let saved = save_and_read(&mut first);
        let saved_at = saved.as_ref().map(|m| m.settings.time_of_day);
        assert_eq!(saved_at, clock_of(&first), "saved exactly");
        let loaded_clock = saved_at
            .and_then(DayClock::at)
            .unwrap_or(DayClock::NEW_WORLD);
        let loaded_level = saved
            .map(|m| m.settings.difficulty)
            .unwrap_or(Difficulty::NOT_CHOSEN);
        let mut second = app_in_a_world(&root, loaded_clock, loaded_level);
        for _ in 0..30 {
            second.update();
        }
        let ticks = second.world().resource::<Ticks>().0;
        assert!(ticks > 0, "the loaded world moved on");
        assert_eq!(
            clock_of(&second),
            saved_at.map(|at| (at + ticks) % 24_000),
            "one tick of the day per game tick from the saved time, past midnight"
        );
        assert_eq!(
            second.world().get_resource::<Difficulty>(),
            Some(&Difficulty::Hard)
        );
        let _ = fs::remove_dir_all(root);
    }
}

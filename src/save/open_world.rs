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
use std::time::SystemTime;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::app_state::{AppState, playing};
use crate::blocks::contents::BlockContents;
use crate::creatures::saved::CreaturesToSave;
use crate::day_night::PlayTime;
use crate::difficulty::Difficulty;
use crate::fluids::{FluidsFlow, SpreadingFluids};
use crate::modes::WorldMode;
use crate::player::local::LocalPlayer;
use crate::player::{EnterAt, EnterCarrying, EnterWith};
use crate::storage::{DataFolder, StorageError, WorldId, write_replacing};
use crate::world::new_world::NewWorldSettings;
use crate::world::streaming::{KeepsChunks, MadeWorld, chunk_of_feet};

use super::chunk::ChunkSave;
use super::file::{SaveError, write_world};
use super::last_played::note_played;
use super::load::{ChunkStore, go_on_spreading};
use super::made_world::capture_chunk;
use super::metadata::{PlayerPlace, WorldSettings};
use super::packs::WorldPacks;
use super::players::{
    Guests, Kept, SavedPlayers, drop_rest, keep_leaving, place_and_vitals, saved_guest,
};
use crate::creatures::saved::SavedCreatures;

/// What the save keeps of the world the player is in, beside its blocks and
/// the player: who the world is.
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
            // The name of a world the player did not name is its id, which
            // has the form of a default name (`game-mechanics/MISC.md`,
            // World names).
            name: new.id.to_string(),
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

/// Marks the world about to be made, and then the world the player is in,
/// as one that is never saved: it gets no id, so it never reaches the world
/// list, and leaving it does not save it. The debug world generation tool
/// makes such worlds (`specification/MENUS.md`, Debug world generation).
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UnsavedWorld;

/// A new world's default name: 8 random characters from `a` to `z`, `A` to
/// `Z` and `0` to `9` (`game-mechanics/MISC.md`, World names). That is the
/// form of a world id, so the id maker makes it.
pub fn default_name() -> String {
    WorldId::new_unused(crate::storage::world_id::system_random, |_| false)
        .map(|name| name.to_string())
        .unwrap_or_default()
}

/// Why the world was not saved.
#[derive(Debug)]
pub enum SaveWorldError {
    /// There is no data folder that can be written.
    NoFolder,
    /// No world is open, or it has no id.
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
}

/// Saves the made chunks of `world`, without creatures and guests, with
/// `settings` to `file`. The save is put together in memory first, so a world
/// that cannot be saved never touches the file, and the file is replaced only
/// when all of it is written.
pub fn save_world_to(
    file: &std::path::Path,
    settings: &WorldSettings,
    world: &MadeWorld,
) -> Result<(), SaveWorldError> {
    save_chunks_to(
        file,
        settings,
        &made_chunks(world),
        &SavedCreatures::default(),
        &SavedPlayers::default(),
    )
}

/// Every made chunk of `world`, copied for a save.
fn made_chunks(world: &MadeWorld) -> Vec<ChunkSave> {
    let mut places: Vec<IVec2> = world.made_chunks().collect();
    places.sort_by_key(|chunk| (chunk.y, chunk.x));
    places
        .into_iter()
        .filter_map(|chunk| capture_chunk(world, chunk))
        .collect()
}

/// Saves `chunks`, `creatures` and `players` with `settings` to `file`,
/// replacing the file only when all of the save is put together and written.
pub fn save_chunks_to(
    file: &std::path::Path,
    settings: &WorldSettings,
    chunks: &[ChunkSave],
    creatures: &SavedCreatures,
    players: &SavedPlayers,
) -> Result<(), SaveWorldError> {
    let mut bytes = Vec::new();
    write_world(&mut bytes, settings, chunks, creatures, players)
        .map_err(SaveWorldError::Format)?;
    write_replacing(file, |out| out.write_all(&bytes)).map_err(SaveWorldError::Write)
}

/// The player whose world it is, while they are not in it: a server opens the world
/// without them, and its saves keep them for when they play it at their computer again.
#[derive(SystemParam)]
struct AbsentOwner<'w> {
    place: Option<Res<'w, EnterAt>>,
    vitals: Option<Res<'w, EnterWith>>,
    carrying: Option<Res<'w, EnterCarrying>>,
}

/// Everything a save of the open world reads.
#[derive(SystemParam)]
pub struct WorldSaver<'w, 's> {
    folder: Option<Res<'w, DataFolder>>,
    open: Option<Res<'w, OpenWorld>>,
    world: Option<Res<'w, MadeWorld>>,
    store: Option<ResMut<'w, ChunkStore>>,
    contents: Option<Res<'w, BlockContents>>,
    fluids: SpreadingFluids<'w>,
    time: Option<Res<'w, PlayTime>>,
    mode: Option<Res<'w, WorldMode>>,
    difficulty: Option<Res<'w, Difficulty>>,
    player: Query<'w, 's, Kept, With<LocalPlayer>>,
    absent: AbsentOwner<'w>,
    guests: Guests<'w, 's>,
    players: Option<Res<'w, SavedPlayers>>,
    packs: Option<Res<'w, WorldPacks>>,
    creatures: CreaturesToSave<'w, 's>,
}

/// A save of the open world, copied out of the world and ready to be packed
/// and written ([`WorldSaver::snapshot`]). It owns everything it writes, so
/// it can be written while the game goes on: what the world does meanwhile
/// does not change it.
#[derive(Debug)]
pub struct SaveJob {
    /// Where the save goes and what it holds.
    target: (
        PathBuf,
        WorldSettings,
        Vec<ChunkSave>,
        SavedCreatures,
        SavedPlayers,
    ),
}

impl SaveJob {
    /// Packs the save and writes it to the world's file, replacing the file
    /// only when all of it is written.
    pub fn write(self) -> Result<Saved, SaveWorldError> {
        let (file, settings, chunks, creatures, players) = self.target;
        save_chunks_to(&file, &settings, &chunks, &creatures, &players)?;
        Ok(Saved::File(file))
    }
}

impl WorldSaver<'_, '_> {
    /// Saves the open world to its file in the data folder: every chunk of
    /// it, also those the chunk store keeps or has not read from the save
    /// yet.
    pub fn save(&mut self) -> Result<Saved, SaveWorldError> {
        self.snapshot()?.write()
    }

    /// Copies everything a save of the open world holds out of the world,
    /// to be written by [`SaveJob::write`], also on another thread. The
    /// copy is quick (issue #501); packing and writing is the slow part.
    pub fn snapshot(&mut self) -> Result<SaveJob, SaveWorldError> {
        let folder = self.folder.as_deref().ok_or(SaveWorldError::NoFolder)?;
        if !folder.can_save() {
            return Err(SaveWorldError::NoFolder);
        }
        let (Some(open), Some(world)) = (self.open.as_deref(), self.world.as_deref()) else {
            return Err(SaveWorldError::NoWorld);
        };
        let id = open.id.as_ref().ok_or(SaveWorldError::NoWorld)?;
        let file = folder.world_file(id).ok_or(SaveWorldError::NoFolder)?;
        let own = self.player.single().ok();
        let (player, vitals) = match own {
            Some(own) => {
                let (place, vitals) = place_and_vitals(own);
                (Some(place), vitals)
            }
            None => {
                let place = self.absent.place.as_deref();
                let vitals = self.absent.vitals.as_deref();
                let place = place.map(|EnterAt(body)| PlayerPlace::of(body));
                (place, vitals.map(|EnterWith(vitals)| *vitals))
            }
        };
        let carrying = self.absent.carrying.as_deref();
        let inventory = own.map_or_else(
            || carrying.map(|EnterCarrying(inventory)| inventory.clone()),
            |(_, inventory, ..)| Some(inventory.clone()),
        );
        let settings = WorldSettings {
            name: open.name.clone(),
            seed: world.seed(),
            // The time of day now, not the one play started at. Placeholder:
            // no spec gives a new world's time of day; it starts at the first
            // tick of the day until the world's clock exists.
            time_of_day: self.time.as_deref().map_or(0, PlayTime::awake),
            difficulty: self.difficulty.as_deref().copied().unwrap_or_default(),
            game_mode: self.mode.as_deref().copied().unwrap_or_default().0,
            // A world with no player in it keeps the chunk at the origin as
            // the player's chunk.
            player_chunk: player
                .map(|place| chunk_of_feet(place.feet))
                .unwrap_or_default(),
            player,
            inventory,
            vitals,
            packs: self.packs.as_deref().cloned(),
        };
        let chunks = match self.store.as_deref_mut() {
            Some(store) => {
                store.hold_spreading(world, &mut self.fluids, |_| true);
                let nothing = BlockContents::default();
                store.chunks_for_save(world, self.contents.as_deref().unwrap_or(&nothing))
            }
            None => made_chunks(world),
        };
        let mut players = self.players.as_deref().cloned().unwrap_or_default();
        players.0.extend(self.guests.iter().filter_map(saved_guest));
        Ok(SaveJob {
            target: (file, settings, chunks, self.creatures.snapshot(), players),
        })
    }
}

/// Gives each world its id when it is made, and forgets it when the player
/// leaves the world.
pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            OnEnter(AppState::InGame),
            (
                open_new_world,
                start_stores,
                note_play.after(open_new_world),
            ),
        )
        .add_systems(
            FixedUpdate,
            go_on_spreading.before(FluidsFlow).run_if(playing),
        )
        .add_systems(Update, drop_rest.run_if(in_state(AppState::InGame)))
        .add_systems(OnExit(AppState::InGame), forget_open_world)
        .add_observer(keep_leaving);
    }
}

/// A world entered without a saved one is a new world: it gets an id that
/// no saved world has. A world a test or a loader put in first keeps its id.
///
/// A world made from the new world screen takes the name, the game mode and the
/// difficulty chosen there; the choice is then used up. Its seed is taken
/// where its land is made (`crate::world::streaming`).
fn open_new_world(
    mut commands: Commands,
    existing: Option<Res<OpenWorld>>,
    folder: Option<Res<DataFolder>>,
    chosen: Option<Res<NewWorldSettings>>,
    unsaved: Option<Res<UnsavedWorld>>,
) {
    if existing.is_some() {
        return;
    }
    let folder = folder.filter(|_| unsaved.is_none());
    let mut world = match folder.as_deref().map(OpenWorld::new) {
        Some(Ok(world)) => world,
        Some(Err(error)) => {
            warn!("the new world has no id and cannot be saved: {error}");
            OpenWorld::without_id()
        }
        None => OpenWorld::without_id(),
    };
    // A world entered without the new world screen has the starting difficulty.
    commands.insert_resource(
        (chosen.as_deref()).map_or_else(Difficulty::default, |chosen| chosen.difficulty),
    );
    if let Some(chosen) = chosen {
        if let Some(name) = &chosen.name {
            world.name.clone_from(name);
        }
        commands.insert_resource(WorldMode(chosen.game_mode));
        commands.remove_resource::<NewWorldSettings>();
    }
    commands.insert_resource(world);
}

/// A new world starts with an empty chunk store and nobody who has been in it;
/// a world opened from its save keeps what the save filled.
fn start_stores(world: &mut World) {
    world.init_resource::<ChunkStore>();
    world.init_resource::<SavedPlayers>();
}

/// Play in a world starts, so it is the last played one.
fn note_play(folder: Option<Res<DataFolder>>, open: Option<Res<OpenWorld>>) {
    if let (Some(folder), Some(id)) = (folder, open.and_then(|open| open.id)) {
        note_played(&folder, id, SystemTime::now());
    }
}

fn forget_open_world(mut commands: Commands) {
    commands.remove_resource::<OpenWorld>();
    commands.remove_resource::<Difficulty>();
    commands.remove_resource::<UnsavedWorld>();
    commands.remove_resource::<ChunkStore>();
    commands.remove_resource::<SavedCreatures>();
    commands.remove_resource::<SavedPlayers>();
    commands.remove_resource::<WorldPacks>();
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Cursor;

    use super::*;
    use crate::modes::GameMode;
    use crate::save::file::open_world;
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
            player: None,
            inventory: None,
            vitals: None,
            packs: None,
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

    /// An app that enters a new world, with the save area and no data
    /// folder, so the world gets no id and nothing is written.
    fn app_entering_a_world(chosen: Option<NewWorldSettings>, mode_before: GameMode) -> App {
        use bevy::state::app::StatesPlugin;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .insert_resource(WorldMode(mode_before))
            .add_plugins(SavePlugin);
        if let Some(chosen) = chosen {
            app.insert_resource(chosen);
        }
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    // `specification/MENUS.md`, Starting and leaving play: the world is
    // made in the mode and at the difficulty the player chose.
    #[test]
    fn a_new_world_is_made_in_the_mode_and_at_the_difficulty_chosen_for_it() {
        for game_mode in [GameMode::Survival, GameMode::Creative] {
            for difficulty in Difficulty::ALL {
                let chosen = NewWorldSettings {
                    game_mode,
                    difficulty,
                    ..default()
                };
                // The mode of the world played before does not carry over.
                let before = match game_mode {
                    GameMode::Survival => GameMode::Creative,
                    GameMode::Creative => GameMode::Survival,
                };
                let app = app_entering_a_world(Some(chosen), before);
                assert_eq!(app.world().get_resource::<Difficulty>(), Some(&difficulty));
                assert_eq!(
                    app.world().get_resource::<crate::modes::WorldMode>(),
                    Some(&WorldMode(game_mode))
                );
            }
        }
    }

    #[test]
    fn a_choice_is_used_for_one_world_only() {
        let chosen = NewWorldSettings {
            game_mode: GameMode::Creative,
            difficulty: Difficulty::Hard,
            ..default()
        };
        let app = app_entering_a_world(Some(chosen), GameMode::Survival);
        assert!(app.world().get_resource::<NewWorldSettings>().is_none());
    }

    // `game-mechanics/MISC.md`, New world: starting choices.
    #[test]
    fn the_new_world_screen_starts_on_survival_and_easy() {
        let start = NewWorldSettings::default();
        assert_eq!(
            (start.game_mode, start.difficulty),
            (GameMode::Survival, Difficulty::Easy)
        );
    }

    // specification/MENUS.md, Debug world generation: the debug world is
    // never saved, so it gets no id even where the data folder can be
    // written, and the mark does not outlast it.
    #[test]
    fn an_unsaved_world_gets_no_id_and_its_mark_ends_with_it() {
        use bevy::state::app::StatesPlugin;
        let root = scratch("unsaved");
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .insert_resource(DataFolder::open_folder(root.clone()))
            .insert_resource(UnsavedWorld)
            .add_plugins(SavePlugin);
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        let id = app.world().get_resource::<OpenWorld>().map(|o| o.id);
        assert_eq!(id, Some(None), "an open world with no id");
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        assert!(app.world().get_resource::<UnsavedWorld>().is_none());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_world_saved_while_its_players_sleep_keeps_the_time_without_the_night() {
        // specification/PLAYER.md, Sleeping: a player who quits then has not slept yet.
        use bevy::ecs::system::RunSystemOnce;
        let root = scratch("asleep");
        let folder = DataFolder::open_folder(root.clone());
        let open = OpenWorld::new(&folder);
        assert!(open.is_ok(), "the world has an id");
        let mut world = World::new();
        world.insert_resource(folder);
        world.insert_resource(open.unwrap_or_else(|_| OpenWorld::without_id()));
        world.insert_resource(MadeWorld::new(WorldSeed::chosen(9)));
        let mut time = PlayTime {
            start: 15_000,
            ..default()
        };
        let mut saved = |time: PlayTime| {
            world.insert_resource(time);
            let job = world.run_system_once(|mut saver: WorldSaver| saver.snapshot());
            let job = job.ok().and_then(Result::ok);
            job.map(|job| job.target.1.time_of_day)
        };
        time.sleep_to(0, 100);
        assert_ne!(time.time_of_day(), 15_000);
        assert_eq!(saved(time), Some(15_000));
        time.wake();
        assert_eq!(saved(time), Some(23_900));
        let _ = fs::remove_dir_all(root);
    }

    // specification/MENUS.md, The main menu and Debug world generation: the
    // last played world is the one the player entered last; a world that is
    // never saved does not take its place.
    #[test]
    fn entering_a_saved_world_makes_it_the_last_played_one() {
        use crate::save::last_played::{last_played, scratch::Scratch};
        use bevy::state::app::StatesPlugin;
        let folder = Scratch::new("entered");
        let entered = folder.save("aaaaaaaa", "Entered", 100);
        let newer = folder.save("bbbbbbbb", "Saved later", 200);
        assert!(entered.is_some() && newer.is_some(), "the worlds are saved");
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .insert_resource(folder.folder().clone())
            .add_plugins(SavePlugin);
        app.update();
        let set = |app: &mut App, state: AppState| {
            app.world_mut()
                .resource_mut::<NextState<AppState>>()
                .set(state);
            app.update();
        };
        app.insert_resource(OpenWorld {
            id: entered,
            ..OpenWorld::without_id()
        });
        set(&mut app, AppState::InGame);
        let last = || last_played(folder.folder()).map(|world| world.id);
        assert_eq!(last(), entered);
        set(&mut app, AppState::MainMenu);
        app.insert_resource(UnsavedWorld);
        set(&mut app, AppState::InGame);
        assert_eq!(last(), entered, "after a world that is never saved");
    }

    #[test]
    fn a_world_entered_without_a_choice_has_the_starting_difficulty() {
        let app = app_entering_a_world(None, GameMode::Survival);
        assert_eq!(
            app.world().get_resource::<Difficulty>(),
            Some(&NewWorldSettings::default().difficulty)
        );
    }
}

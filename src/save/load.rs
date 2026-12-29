//! Opening a saved world in the running game, and keeping its chunks while
//! the player is in it (`specification/WORLD.md`, Saves;
//! `specification/FLUIDS.md`, Water and the world).
//!
//! A save is opened in two steps. [`open_saved_world`] reads the world's
//! file and checks its container, index and metadata; the result,
//! [`OpeningWorld`], gives the notice when the save's format is newer than
//! the game's, and what was found damaged. [`OpeningWorld::enter`] then puts
//! the world into the game: the player where the save says, and first the
//! chunk the player was in and the one they enter in. Each other chunk of the
//! save is read and checked when it is made, or when the world is saved again,
//! whichever comes first.
//!
//! [`ChunkStore`] keeps what the made world does not hold: the chunks of the
//! save not read yet, the changed chunks that were unloaded with all they
//! held, and the fluids still spreading in every chunk. So a save of a loaded world holds all of
//! the world, not only the chunks around the player.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::io::{self, Cursor};

use bevy::prelude::*;

use crate::app_state::AppState;
use crate::blocks::contents::{BlockContents, ChunkContents};
use crate::day_night::StartsAt;
use crate::fluids::SpreadingFluids;
use crate::modes::WorldMode;
use crate::player::{EnterAt, EnterCarrying, EnterWith};
use crate::storage::{DataFolder, WorldId};
use crate::world::block_world::BlockWorld;
#[cfg(test)]
use crate::world::block_world::{CHUNK_WIDTH, HIGHEST_LEVEL, LOWEST_LEVEL};
use crate::world::streaming::{KeepsChunks, MadeWorld, WorldOpens, chunk_of_feet};
use crate::worldgen::WorldSeed;

use super::chunk::{ChunkSave, LocalPlace, PlacedChest, PlacedFurnace, SpreadingFluid};
use super::file::{Damage, LoadedChunk, OpenError, OpenedWorld, open_world};
use super::made_world::{capture_chunk, restore_chunk};
use super::metadata::Metadata;
use super::open_world::OpenWorld;
use super::packs::WorldPacks;
use super::players::SavedPlayers;
use super::version::FormatNotice;
use crate::creatures::saved::SavedCreatures;

/// Every place of a chunk, as places inside it.
#[cfg(test)]
fn places() -> impl Iterator<Item = LocalPlace> {
    let width = CHUNK_WIDTH as u8;
    (LOWEST_LEVEL as u16..=HIGHEST_LEVEL as u16).flat_map(move |y| {
        (0..width).flat_map(move |z| (0..width).map(move |x| LocalPlace::new(x, y, z)))
    })
}

/// What a chunk holds beside its blocks: what its furnaces and chests hold and
/// its fluids still spreading. Its fluid levels and the items lying in it are kept by the
/// made world with its blocks.
#[derive(Debug, Clone, Default)]
struct ChunkExtras {
    contents: ChunkContents,
    spreading: Vec<SpreadingFluid>,
}

impl ChunkExtras {
    /// What `saved` holds beside its blocks. `extras_whole` is false when
    /// the save's items, furnaces, chests and spreading fluids were damaged: they
    /// are lost, and the chunk has none.
    fn of(saved: &ChunkSave, extras_whole: bool) -> Self {
        let corner = BlockWorld::chunk_corner(saved.chunk());
        let Some(corner) = corner.filter(|_| extras_whole) else {
            return Self::default();
        };
        let furnaces = saved.furnaces.iter();
        let chests = saved.chests.iter();
        Self {
            contents: ChunkContents {
                furnaces: furnaces
                    .map(|placed| (placed.place.in_world(corner), placed.furnace.clone()))
                    .collect(),
                chests: chests
                    .map(|placed| (placed.place.in_world(corner), placed.chest.clone()))
                    .collect(),
            },
            spreading: saved.spreading.clone(),
        }
    }

    fn is_empty(&self) -> bool {
        self.contents.is_empty() && self.spreading.is_empty()
    }

    /// Adds these extras to `save`, the blocks of the chunk as the made
    /// world holds them now.
    fn add_to(&self, save: &mut ChunkSave) {
        let furnaces = self.contents.furnaces.iter();
        save.furnaces = furnaces
            .filter_map(|(place, furnace)| {
                let (_, place) = local_place(*place)?;
                let furnace = furnace.clone();
                Some(PlacedFurnace { place, furnace })
            })
            .collect();
        let chests = self.contents.chests.iter();
        save.chests = chests
            .filter_map(|(place, chest)| {
                let (_, place) = local_place(*place)?;
                let chest = chest.clone();
                Some(PlacedChest { place, chest })
            })
            .collect();
        save.spreading = self.spreading.clone();
    }
}

/// The chunk that holds `place`, and the place inside it; `None` for a
/// place outside the world's height.
fn local_place(place: IVec3) -> Option<(IVec2, LocalPlace)> {
    let chunk = BlockWorld::chunk_of(place);
    let corner = BlockWorld::chunk_corner(chunk)?;
    let local = LocalPlace::new(
        u8::try_from(place.x - corner.x).ok()?,
        u16::try_from(place.y).ok()?,
        u8::try_from(place.z - corner.y).ok()?,
    );
    local.is_inside().then_some((chunk, local))
}

/// The chunks of the world the player is in that the made world does not
/// hold, and the fluids still spreading in every chunk.
#[derive(Resource, Debug, Default)]
pub struct ChunkStore {
    /// The world's seed, for chunks that are put together for a save
    /// without being made in the world. `None` until a save is opened.
    seed: Option<WorldSeed>,
    /// The save the world was opened from.
    save: Option<OpenedWorld<Cursor<Vec<u8>>>>,
    /// The chunks of the save that were not read yet.
    pending: HashSet<IVec2>,
    /// Chunks that are not made now and differ from what the seed makes.
    kept: HashMap<IVec2, ChunkSave>,
    /// The fluids still spreading in each chunk made now, until they go on.
    spreading: HashMap<IVec2, Vec<SpreadingFluid>>,
    /// Every part of the save found damaged so far, when the world opened
    /// and as its chunks were read.
    damage: Vec<Damage>,
}

impl ChunkStore {
    /// Every part of the save found damaged so far: what was found when the
    /// world opened, and what was found as its chunks were read.
    pub fn damage(&self) -> &[Damage] {
        &self.damage
    }

    /// Whether the store keeps fluids still spreading in a made chunk.
    fn holds_spreading(&self) -> bool {
        self.spreading.values().any(|fluids| !fluids.is_empty())
    }

    /// Takes the fluids still spreading in the made chunks out of the store,
    /// each place with the ticks left until its fluid spreads.
    fn take_spreading(&mut self) -> Vec<(IVec3, u32)> {
        let mut taken = Vec::new();
        for (chunk, spreading) in self.spreading.drain() {
            if let Some(corner) = BlockWorld::chunk_corner(chunk) {
                taken.extend(
                    (spreading.into_iter())
                        .map(|fluid| (fluid.place.in_world(corner), fluid.ticks_left)),
                );
            }
        }
        taken
    }

    /// Puts a chunk the store holds back into the made world: a kept chunk,
    /// or the chunk as the save holds it, read and checked now. A chunk the
    /// store does not hold, or one that cannot be put back, is left to be
    /// made from the seed.
    fn restore(&mut self, world: &mut MadeWorld, contents: &mut BlockContents, chunk: IVec2) {
        let (saved, extras_whole) = if let Some(kept) = self.kept.remove(&chunk) {
            (kept, true)
        } else if let Some(loaded) = self.read_from_save(chunk) {
            let extras_whole = !loaded.damage.contains(&Damage::ChunkExtras(chunk));
            (loaded.chunk, extras_whole)
        } else {
            return;
        };
        if let Err(error) = restore_chunk(world, &saved) {
            warn!("chunk {chunk} of the save is not put back: {error}");
            return;
        }
        let extras = ChunkExtras::of(&saved, extras_whole);
        if !extras.contents.is_empty() {
            contents.put_chunk(chunk, extras.contents);
        }
        if !extras.spreading.is_empty() {
            self.spreading.insert(chunk, extras.spreading);
        }
    }

    /// Takes what a made chunk holds beside its blocks, as it is unloaded.
    fn take_extras(&mut self, contents: &mut BlockContents, chunk: IVec2) -> ChunkExtras {
        ChunkExtras {
            contents: contents.take_chunk(chunk),
            spreading: self.spreading.remove(&chunk).unwrap_or_default(),
        }
    }

    /// Reads and checks a chunk of the save that was not read yet; the
    /// damage found is added to the store's list.
    fn read_from_save(&mut self, chunk: IVec2) -> Option<LoadedChunk> {
        if !self.pending.remove(&chunk) {
            return None;
        }
        let loaded = self.save.as_mut()?.load_chunk(chunk)?;
        for damage in &loaded.damage {
            if !self.damage.contains(damage) {
                self.damage.push(damage.clone());
            }
        }
        Some(loaded)
    }

    /// Every chunk of the world for a save: the made chunks as they are now,
    /// the kept chunks, and the chunks of the save that were not read yet.
    /// A chunk of the save that was damaged is saved as it is put into the
    /// world: its damaged bands as placeholder blocks.
    pub fn chunks_for_save(
        &mut self,
        world: &MadeWorld,
        contents: &BlockContents,
    ) -> Vec<ChunkSave> {
        let mut pending: Vec<IVec2> = self.pending.iter().copied().collect();
        pending.sort_by_key(|chunk| (chunk.y, chunk.x));
        for chunk in pending {
            let Some(loaded) = self.read_from_save(chunk) else {
                continue;
            };
            let settled = if loaded.damage.is_empty() {
                Some(loaded.chunk)
            } else {
                self.settle(&loaded)
            };
            if let Some(settled) = settled {
                self.kept.insert(chunk, settled);
            }
        }
        let mut chunks: Vec<ChunkSave> = world
            .made_chunks()
            .filter_map(|chunk| {
                let mut save = capture_chunk(world, chunk)?;
                let extras = ChunkExtras {
                    contents: contents.chunk(chunk).cloned().unwrap_or_default(),
                    spreading: self.spreading.get(&chunk).cloned().unwrap_or_default(),
                };
                extras.add_to(&mut save);
                Some(save)
            })
            .collect();
        chunks.extend(
            self.kept
                .iter()
                .filter(|(chunk, _)| !world.is_made(**chunk))
                .map(|(_, save)| save.clone()),
        );
        chunks
    }

    /// A damaged chunk of the save as it would be put into the world: its
    /// damaged bands filled with placeholder blocks.
    fn settle(&self, loaded: &LoadedChunk) -> Option<ChunkSave> {
        let chunk = loaded.chunk.chunk();
        let mut scratch = MadeWorld::new(self.seed?);
        restore_chunk(&mut scratch, &loaded.chunk).ok()?;
        let mut save = capture_chunk(&scratch, chunk)?;
        let extras_whole = !loaded.damage.contains(&Damage::ChunkExtras(chunk));
        ChunkExtras::of(&loaded.chunk, extras_whole).add_to(&mut save);
        Some(save)
    }
}

impl KeepsChunks for ChunkStore {
    /// Takes the fluids still spreading in the made chunks `wanted` accepts
    /// out of `fluids` and keeps them with their chunks, for a save or
    /// because the chunk is about to be unloaded. In a chunk that stays, they
    /// go on at the next tick as if nothing had happened
    /// ([`ChunkStore::take_spreading`]).
    fn hold_spreading(
        &mut self,
        world: &MadeWorld,
        fluids: &mut SpreadingFluids,
        wanted: impl Fn(IVec2) -> bool,
    ) {
        let taken = fluids.take(world, &world.fluid_touched(), |pos| {
            let chunk = BlockWorld::chunk_of(pos);
            world.is_made(chunk) && wanted(chunk)
        });
        for (pos, ticks_left) in taken {
            if let Some((chunk, place)) = local_place(pos) {
                let spreading = self.spreading.entry(chunk).or_default();
                spreading.push(SpreadingFluid { place, ticks_left });
            }
        }
    }

    /// Makes every chunk of `wanted` that is not made yet and unloads every
    /// made chunk that is not in `wanted`, as [`MadeWorld::follow`] does. A
    /// changed chunk is kept when it is unloaded, and a chunk the store
    /// holds is put back as it was when it is made again.
    fn follow(
        &mut self,
        world: &mut MadeWorld,
        contents: &mut BlockContents,
        wanted: &HashSet<IVec2>,
    ) {
        let mut gone: Vec<IVec2> = world
            .made_chunks()
            .filter(|chunk| !wanted.contains(chunk))
            .collect();
        gone.sort_by_key(|chunk| (chunk.y, chunk.x));
        for chunk in gone {
            let extras = self.take_extras(contents, chunk);
            let has_items = world.items_in(chunk).next().is_some();
            if (world.is_changed(chunk) || has_items || !extras.is_empty())
                && let Some(mut save) = capture_chunk(world, chunk)
            {
                extras.add_to(&mut save);
                self.kept.insert(chunk, save);
            }
        }
        let mut new: Vec<IVec2> = wanted
            .iter()
            .copied()
            .filter(|&chunk| !world.is_made(chunk))
            .collect();
        new.sort_by_key(|chunk| (chunk.y, chunk.x));
        // Unload first, then put back the chunks the store holds, whole and
        // without making them from the seed (issue #500); only the others
        // are made from the seed.
        let staying: HashSet<IVec2> = world
            .made_chunks()
            .filter(|chunk| wanted.contains(chunk))
            .collect();
        world.follow(&staying);
        for chunk in new {
            self.restore(world, contents, chunk);
        }
        world.follow(wanted);
    }
}

/// The fluids still spreading in the chunks put back since the last tick go
/// on from where they were (`specification/FLUIDS.md`, Water and the world).
pub(super) fn go_on_spreading(
    world: Option<Res<MadeWorld>>,
    store: Option<ResMut<ChunkStore>>,
    mut fluids: SpreadingFluids,
) {
    if let (Some(world), Some(mut store)) = (world, store)
        && fluids.flow()
        && store.holds_spreading()
    {
        let spreading = store.take_spreading();
        fluids.go_on(&*world, &spreading);
    }
}

/// Why a saved world could not be opened.
#[derive(Debug)]
pub enum LoadError {
    /// There is no data folder to read worlds from.
    NoFolder,
    /// The world's file could not be read.
    Read(io::Error),
    /// The save is damaged beyond recovery.
    Open(OpenError),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoFolder => write!(f, "there is no data folder to read worlds from"),
            Self::Read(error) => write!(f, "the world's file could not be read: {error}"),
            Self::Open(error) => write!(f, "the world cannot be recovered: {error}"),
        }
    }
}

impl std::error::Error for LoadError {}

/// A saved world that was read and checked, ready to be entered.
#[derive(Debug)]
pub struct OpeningWorld {
    metadata: Metadata,
    notice: Option<FormatNotice>,
    open: OpenWorld,
    world: MadeWorld,
    store: ChunkStore,
    contents: BlockContents,
    creatures: SavedCreatures,
    players: SavedPlayers,
}

impl OpeningWorld {
    /// Reads the save of the world with `id` from `bytes`, the contents of
    /// its file, and checks its container, index and metadata. Damaged
    /// parts are recovered where possible; the save fails to open only when
    /// it cannot be recovered.
    pub fn read(id: WorldId, bytes: Vec<u8>) -> Result<Self, LoadError> {
        let opened = open_world(Cursor::new(bytes)).map_err(LoadError::Open)?;
        let metadata = opened.metadata().clone();
        let notice = opened.format_notice();
        let settings = &metadata.settings;
        let open = OpenWorld {
            id: Some(id),
            name: settings.name.clone(),
        };
        let creatures = opened.creatures().clone();
        let players = opened.players().clone();
        let store = ChunkStore {
            seed: Some(settings.seed),
            pending: opened.chunks().into_iter().collect(),
            damage: opened.damage().to_vec(),
            save: Some(opened),
            ..ChunkStore::default()
        };
        Ok(Self {
            notice,
            open,
            world: MadeWorld::new(settings.seed),
            store,
            contents: BlockContents::default(),
            creatures,
            players,
            metadata,
        })
    }

    /// What the save's metadata holds: the world's settings and the two
    /// versions.
    pub fn metadata(&self) -> &Metadata {
        &self.metadata
    }

    /// The notice the player is asked about before the world opens, when its
    /// `save_format` is newer than the game's: the world opens only if the
    /// player answers yes. `None` when the format is the same or older,
    /// whatever game version last wrote the save.
    pub fn notice(&self) -> Option<&FormatNotice> {
        self.notice.as_ref()
    }

    /// The world uses `packs` from now on. Gives the names of those it was saved with that
    /// are not among them.
    pub fn use_packs(&mut self, packs: WorldPacks) -> Vec<String> {
        let before = self.metadata.settings.packs.replace(packs.clone());
        let before = before.unwrap_or_default().0.into_iter();
        let gone = before.filter(|pack| !packs.lists(&pack.id));
        gone.map(|pack| pack.id).collect()
    }

    /// The parts of the save found damaged when it was opened.
    pub fn damage(&self) -> &[Damage] {
        self.store.damage()
    }

    /// Puts the world into the game and starts play in it: its name, seed,
    /// time of day, difficulty and game mode, the player where the save
    /// says (at the world's start when it names no place), its creatures, its
    /// other players as [`SavedPlayers`] and its chunks. The chunk the player
    /// was in and the one they enter in are loaded first, before play starts;
    /// every other chunk is read as it is made.
    pub fn enter(mut self, world: &mut World) {
        if let Some(packs) = &self.metadata.settings.packs {
            world.insert_resource(packs.clone());
        }
        world.trigger(WorldOpens);
        let settings = &self.metadata.settings;
        // The land the player enters on must be there before the first tick,
        // or they sink into it. A damaged save can name another chunk.
        let feet = settings
            .player
            .map_or_else(|| self.world.start_feet(), |place| place.feet);
        for chunk in [settings.player_chunk, chunk_of_feet(feet)] {
            self.world.make_chunk(chunk);
            self.store
                .restore(&mut self.world, &mut self.contents, chunk);
        }
        if let Some(place) = settings.player {
            world.insert_resource(EnterAt(place.body()));
        }
        // A save made before health and hunger were saved opens with a new
        // player's.
        if let Some(vitals) = settings.vitals {
            world.insert_resource(EnterWith(vitals));
        }
        // A save made before the inventory was saved opens with an empty
        // one.
        world.insert_resource(EnterCarrying(
            settings.inventory.clone().unwrap_or_default(),
        ));
        world.insert_resource(self.open);
        world.insert_resource(settings.difficulty);
        world.insert_resource(StartsAt(settings.time_of_day));
        world.insert_resource(WorldMode(self.metadata.settings.game_mode));
        world.insert_resource(self.world);
        world.insert_resource(self.store);
        world.insert_resource(self.contents);
        world.insert_resource(self.creatures);
        world.insert_resource(self.players);
        if let Some(mut next) = world.get_resource_mut::<NextState<AppState>>() {
            next.set(AppState::InGame);
        }
    }
}

/// Reads and checks the saved world with `id` from the data folder.
pub fn open_saved_world(folder: &DataFolder, id: WorldId) -> Result<OpeningWorld, LoadError> {
    let file = folder.world_file(&id).ok_or(LoadError::NoFolder)?;
    let bytes = std::fs::read(file).map_err(LoadError::Read)?;
    OpeningWorld::read(id, bytes)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use bevy::ecs::system::RunSystemOnce;
    use bevy::state::app::StatesPlugin;
    use bevy::state::state::FreelyMutableState;

    use super::*;
    use crate::app_state::{InGameOverlay, PauseState};
    use crate::blocks::kinds::bed::{BED, Bed, Half};
    use crate::blocks::kinds::chest::ChestPlaces;
    use crate::blocks::kinds::stairs::Facing;
    use crate::combat::burning::Burning;
    use crate::combat::damage::Health;
    use crate::creatures::saved::CreaturesToSave;
    use crate::day_night::PlayTime;
    use crate::difficulty::Difficulty;
    use crate::falling::FallingPlugin;
    use crate::falling::hurt::Buried;
    use crate::inventory::Inventory;
    use crate::items::stack::ItemStack;
    use crate::modes::GameMode;
    use crate::player::add_player;
    use crate::player::death::ReturnTo;
    use crate::player::hunger::PlayerHunger;
    use crate::player::movement::Body;
    use crate::player::poisoning::Poisoning;
    use crate::player::spawn::BedSpawn;
    use crate::player::testing::OwnPlayer;
    use crate::player::username::Username;
    use crate::save::chunk::tests::sample_chunk;
    use crate::save::compress::compress;
    use crate::save::creatures::tests::some_creatures;
    use crate::save::file::{INDEX_ENTRY, METADATA_ENTRY, chunk_entry, write_land};
    use crate::save::metadata::WorldSettings;
    use crate::save::open_world::{SavePlugin, Saved, WorldSaver};
    use crate::save::players::{Rest, SavedPlayer, tests::some_player};
    use crate::save::tar;
    use crate::save::version::{SAVE_FORMAT, Version, game_version};
    use crate::world::block_world::BlockWorld;
    use crate::world::simulation::{ChunkDistance, DistanceSettings};
    use crate::world::streaming::ChunkStreamingPlugin;

    const SEED: u64 = 0x5a7e;
    const STONE: &str = "wanderlands:block:stone";
    const FURNACE: &str = "wanderlands:block:furnace";

    fn corner(chunk: IVec2) -> IVec2 {
        BlockWorld::chunk_corner(chunk).unwrap_or_default()
    }

    /// A data folder of the test's own, removed when the test ends.
    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn scratch() -> (DataFolder, Scratch) {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let folder = std::env::temp_dir().join(format!(
            "wanderlands-load-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&folder);
        (DataFolder::open_folder(folder.clone()), Scratch(folder))
    }

    /// The middle of a chunk at a height above the ground.
    fn middle_of(chunk: IVec2) -> Vec3 {
        let corner = corner(chunk);
        Vec3::new(corner.x as f32 + 8.0, 200.0, corner.y as f32 + 8.0)
    }

    /// A test app with saving and chunk streaming, on the main menu, with
    /// the smallest distances so few chunks are made.
    fn app(folder: &DataFolder) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .insert_resource(folder.clone())
            .insert_resource(DistanceSettings {
                simulation: ChunkDistance::of_chunks(9),
                view: ChunkDistance::of_chunks(9),
            })
            .init_resource::<crate::modes::WorldMode>()
            .add_plugins((ChunkStreamingPlugin::<ChunkStore>::default(), SavePlugin));
        app.update();
        app
    }

    /// Starts a new world of seed [`SEED`] with the player in chunk `at`.
    fn enter_new_world(app: &mut App, at: IVec2) {
        app.insert_resource(MadeWorld::new(WorldSeed::chosen(SEED)));
        app.give(Body::at(middle_of(at), 0.0));
        set_state(app, AppState::InGame);
    }

    fn set_state<S: FreelyMutableState>(app: &mut App, state: S) {
        app.world_mut().resource_mut::<NextState<S>>().set(state);
        app.update();
        app.update();
    }

    /// Moves the player to chunk `to` and lets the chunks follow.
    fn walk_to(app: &mut App, to: IVec2) {
        let mut bodies = app.world_mut().query::<&mut Body>();
        for mut body in bodies.iter_mut(app.world_mut()) {
            body.feet = middle_of(to);
        }
        app.update();
    }

    #[expect(
        clippy::panic,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn save(app: &mut App) -> PathBuf {
        let saved = app
            .world_mut()
            .run_system_once(|mut saver: WorldSaver| saver.save());
        match saved {
            Ok(Ok(Saved::File(file))) => file,
            other => panic!("the world is saved: {other:?}"),
        }
    }

    fn world_id(app: &App) -> Option<WorldId> {
        app.world().get_resource::<OpenWorld>().and_then(|o| o.id)
    }

    fn block(app: &App, pos: IVec3) -> Option<String> {
        app.world()
            .get_resource::<MadeWorld>()
            .and_then(|world| world.block_id(pos).map(str::to_owned))
    }

    fn set_block(app: &mut App, pos: IVec3, id: &str) {
        let set = app
            .world_mut()
            .resource_mut::<MadeWorld>()
            .set_block(pos, id);
        assert_eq!(set, Ok(()), "{id} at {pos}");
    }

    #[expect(
        clippy::panic,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn opening(folder: &DataFolder, id: Option<WorldId>) -> OpeningWorld {
        let Some(id) = id else {
            panic!("the world has an id");
        };
        match open_saved_world(folder, id) {
            Ok(opening) => opening,
            Err(error) => panic!("the saved world opens: {error}"),
        }
    }

    /// Leaves the world, then opens it again from its file and enters it.
    fn leave_and_reopen(app: &mut App, folder: &DataFolder) {
        let id = world_id(app);
        set_state(app, AppState::MainMenu);
        assert!(
            app.world().get_resource::<MadeWorld>().is_none(),
            "the world is gone"
        );
        opening(folder, id).enter(app.world_mut());
        app.update();
        app.update();
    }

    // Acceptance: changed chunks, the seed, the name, the time of day, the
    // difficulty and the game mode reload identical in the running game.
    #[test]
    fn a_saved_world_reopens_with_its_changed_chunk_and_its_settings() {
        let (folder, _scratch) = scratch();
        let mut app = app(&folder);
        enter_new_world(&mut app, IVec2::ZERO);
        {
            let mut open = app.world_mut().resource_mut::<OpenWorld>();
            open.name = "Riverside".to_owned();
        }
        app.insert_resource(Difficulty::Hard)
            .insert_resource(PlayTime {
                start: 13_000,
                ticks: 0,
                ..default()
            });
        app.play_in(GameMode::Creative);
        let pos = IVec3::new(3, 140, 4);
        set_block(&mut app, pos, FURNACE);
        let id = world_id(&app);
        let expected_open = app.world().resource::<OpenWorld>().clone();
        save(&mut app);

        app.play_in(GameMode::Survival);
        leave_and_reopen(&mut app, &folder);
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::InGame
        );
        assert_eq!(
            block(&app, pos).as_deref(),
            Some(FURNACE),
            "the changed block"
        );
        assert_eq!(
            app.world().get_resource::<MadeWorld>().map(MadeWorld::seed),
            Some(WorldSeed::chosen(SEED))
        );
        assert_eq!(
            app.world().get_resource::<OpenWorld>(),
            Some(&expected_open)
        );
        assert_eq!(world_id(&app), id, "the same world, under its id");
        assert_eq!(
            app.world().get_resource::<Difficulty>(),
            Some(&Difficulty::Hard)
        );
        assert_eq!(
            app.world().get_resource::<StartsAt>(),
            Some(&StartsAt(13_000))
        );
        assert_eq!(
            app.world().get_resource::<crate::modes::WorldMode>(),
            Some(&WorldMode(GameMode::Creative))
        );
    }

    /// Every creature that a save made now holds, each with its numbers to the
    /// bit, in a fixed order.
    fn creatures_to_save(app: &mut App) -> Vec<(String, bool, [u32; 5], u32)> {
        let saved = app
            .world_mut()
            .run_system_once(|creatures: CreaturesToSave| creatures.snapshot())
            .unwrap_or_default();
        let mut creatures: Vec<_> = saved
            .creatures
            .into_iter()
            .map(|c| {
                let numbers = [c.feet.x, c.feet.y, c.feet.z, c.yaw, c.health];
                (c.kind, c.young, numbers.map(f32::to_bits), c.burning.left)
            })
            .collect();
        creatures.sort();
        creatures
    }

    #[test]
    fn a_world_with_creatures_of_each_kind_brings_each_back_unchanged() {
        // specification/MOBS.md, Rules: the kind, the place, the way it faces,
        // the health, whether it is young and how long it still burns; a dying
        // creature is not saved.
        use crate::creatures::kinds::{COW, all};
        use crate::creatures::{Creature, CreatureLifePlugin, CreaturesPlugin, creature};
        use bevy::time::TimeUpdateStrategy;

        let (folder, _scratch) = scratch();
        let mut app = app(&folder);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
            .add_plugins((CreaturesPlugin, CreatureLifePlugin::<MadeWorld>::default()));
        enter_new_world(&mut app, IVec2::ZERO);
        let mut put = 0;
        for (i, kind) in all().iter().enumerate() {
            for young in [false, true] {
                if young && kind.young.is_none() {
                    continue;
                }
                // The odd ones stand far away, in land that is not loaded.
                let far = if i % 2 == 0 { 0.1 } else { 5000.3 };
                let feet = Vec3::new(far - i as f32, 90.0 + i as f32 / 3.0, -far);
                app.world_mut()
                    .spawn(creature(kind, young, feet, i as f32 - 2.7))
                    .insert((
                        Health::of(kind.health - 1.3),
                        Burning::saved(7 * put as u32),
                    ));
                put += 1;
            }
        }
        let unknown = some_creatures().creatures.split_off(1);
        app.insert_resource(SavedCreatures {
            creatures: unknown.clone(),
            settled: Vec::new(),
        });
        let before = creatures_to_save(&mut app);
        assert_eq!(before.len(), put + unknown.len());
        let mut burning: Vec<u32> = before.iter().map(|creature| creature.3).collect();
        burning.sort_unstable();
        let mut given: Vec<u32> = (0..put as u32).map(|nth| 7 * nth).collect();
        given.extend(unknown.iter().map(|creature| creature.burning.left));
        given.sort_unstable();
        assert_eq!(burning, given, "each is saved with its own burning");
        // No tick passes before the save, so it is still in the world.
        app.world_mut()
            .spawn(creature(&COW, false, Vec3::new(3.0, 99.0, 3.0), 0.0))
            .insert(Health::of(0.0));
        assert_eq!(creatures_to_save(&mut app), before, "the dying one is not");
        save(&mut app);

        leave_and_reopen(&mut app, &folder);
        assert_eq!(creatures_to_save(&mut app), before);
        let mut living = app.world_mut().query::<&Creature>();
        assert_eq!(
            living.iter(app.world()).count(),
            put,
            "all but the unknown one are in the world"
        );
        assert!(app.world().resource::<ChunkStore>().damage().is_empty());
    }

    /// The items lying in the made world: kind, count and place to the bit,
    /// in a fixed order.
    fn lying_items(app: &App) -> Vec<(String, u32, [u32; 3])> {
        let mut items: Vec<_> = app
            .world()
            .get_resource::<MadeWorld>()
            .map(|world| {
                world
                    .items()
                    .iter()
                    .map(|item| {
                        (
                            item.stack.id.clone(),
                            item.stack.count,
                            item.position.to_array().map(f32::to_bits),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        items.sort();
        items
    }

    // The user's decision: each dropped item's position is stored in the
    // save and restored on load, also for a chunk that was unloaded before
    // the save. Not stated by the user, but kept: the inventory is saved and
    // restored with the world.
    #[test]
    fn dropped_items_and_the_inventory_reload_as_they_were() {
        use crate::inventory::Inventory;
        use crate::items::stack::ItemStack;

        let (folder, _scratch) = scratch();
        let mut app = app_with_player(&folder);
        app.insert_resource(MadeWorld::new(WorldSeed::chosen(SEED)));
        set_state(&mut app, AppState::InGame);
        walk_to(&mut app, IVec2::ZERO);
        let here = middle_of(IVec2::ZERO) + Vec3::new(0.1, -100.3, -2.7);
        {
            let mut world = app.world_mut().resource_mut::<MadeWorld>();
            let dirt = ItemStack::new("wanderlands:item:dirt", 1);
            world.put_item(here, dirt.clone(), true);
            world.put_item(here, dirt, true);
            world.put_item(
                here + Vec3::X,
                ItemStack::new("wanderlands:item:sand", 17),
                true,
            );
        }
        let expected_items = lying_items(&app);
        assert_eq!(expected_items.len(), 3);
        {
            let mut inventory = app.own_mut::<Inventory>();
            inventory.add(&ItemStack::new("wanderlands:item:dirt", 70));
            inventory.add(&ItemStack::new("gone_pack:item:gem", 2));
            inventory.select(6);
        }
        let expected_inventory = app.own::<Inventory>().clone();

        // Away and back: the chunk with the items is unloaded and kept.
        walk_to(&mut app, IVec2::new(20, 20));
        assert!(lying_items(&app).is_empty(), "unloaded with their chunk");
        walk_to(&mut app, IVec2::ZERO);
        assert_eq!(lying_items(&app), expected_items, "back with their chunk");

        walk_to(&mut app, IVec2::new(20, 20));
        save(&mut app);
        leave_and_reopen(&mut app, &folder);
        assert_eq!(app.own_if_any::<Inventory>(), Some(&expected_inventory));
        walk_to(&mut app, IVec2::ZERO);
        app.update();
        assert_eq!(lying_items(&app), expected_items);
    }

    // Acceptance (and #418): a changed chunk that was unloaded comes back as
    // it was changed, before and after a save.
    #[test]
    fn a_changed_chunk_that_was_unloaded_is_kept_and_saved() {
        let (folder, _scratch) = scratch();
        let mut app = app(&folder);
        enter_new_world(&mut app, IVec2::ZERO);
        let pos = IVec3::new(5, 150, 6);
        set_block(&mut app, pos, STONE);
        walk_to(&mut app, IVec2::new(20, 0));
        assert_eq!(block(&app, pos), None, "the chunk is unloaded");
        walk_to(&mut app, IVec2::ZERO);
        assert_eq!(block(&app, pos).as_deref(), Some(STONE), "kept while away");

        walk_to(&mut app, IVec2::new(20, 0));
        save(&mut app);
        leave_and_reopen(&mut app, &folder);
        walk_to(&mut app, IVec2::ZERO);
        assert_eq!(block(&app, pos).as_deref(), Some(STONE), "kept in the save");
    }

    // Issue #418, acceptance: a placed log keeps its orientation after its
    // chunk is unloaded and loaded again, and after the world is saved and
    // opened again.
    #[test]
    fn a_placed_log_keeps_its_orientation_when_its_chunk_comes_back() {
        use crate::blocks::state::{BlockStates, ORIENTATION, TREE_TYPE};

        let (folder, _scratch) = scratch();
        let mut app = app(&folder);
        enter_new_world(&mut app, IVec2::ZERO);
        let pos = IVec3::new(5, 150, 6);
        let lying = BlockStates::new()
            .with(TREE_TYPE, "oak")
            .and_then(|s| s.with(ORIENTATION, "x"))
            .unwrap_or_default();
        let placed = app
            .world_mut()
            .resource_mut::<MadeWorld>()
            .set_block_with_states(pos, "wanderlands:block:log", &lying);
        assert_eq!(placed, Ok(()));
        let states = |app: &App| {
            app.world()
                .get_resource::<MadeWorld>()
                .map(|world| world.block_states(pos).clone())
        };
        walk_to(&mut app, IVec2::new(20, 0));
        assert_eq!(block(&app, pos), None, "the chunk is unloaded");
        walk_to(&mut app, IVec2::ZERO);
        assert_eq!(block(&app, pos).as_deref(), Some("wanderlands:block:log"));
        assert_eq!(states(&app), Some(lying.clone()), "kept while away");

        save(&mut app);
        leave_and_reopen(&mut app, &folder);
        walk_to(&mut app, IVec2::ZERO);
        assert_eq!(block(&app, pos).as_deref(), Some("wanderlands:block:log"));
        assert_eq!(states(&app), Some(lying), "kept in the save");
    }

    // Issue #500, acceptance: changed chunks that leave the range and come
    // back hold exactly the blocks, states and fluid levels they had; they
    // are put back as they were kept, without first being made from the
    // seed, and wake neither falling nor the fluids.
    #[test]
    fn a_kept_chunk_comes_back_exactly_as_it_left() {
        use crate::save::made_world::tests::changed_world;

        let (mut world, chunks) = changed_world();
        let mut store = ChunkStore::default();
        let mut contents = BlockContents::default();
        let here: HashSet<IVec2> = chunks.iter().copied().collect();
        store.follow(&mut world, &mut contents, &here);
        let snapshot = |world: &MadeWorld| -> Vec<_> {
            chunks
                .iter()
                .flat_map(|&chunk| {
                    let corner = corner(chunk);
                    places().map(move |place| place.in_world(corner))
                })
                .map(|pos| {
                    (
                        world.block_id(pos).map(str::to_owned),
                        world.block_states(pos).clone(),
                        world.fluid_level(pos),
                    )
                })
                .collect()
        };
        let before = snapshot(&world);
        // Only the changed chunks are kept; the others are made from the
        // seed again.
        let unchanged = chunks.iter().filter(|&&c| !world.is_changed(c)).count();
        assert!(unchanged < chunks.len(), "some chunk is changed");
        let _ = world.take_touched();
        let _ = world.take_fluid_touched();

        let away: HashSet<IVec2> = chunks.iter().map(|&c| c + IVec2::new(40, 40)).collect();
        store.follow(&mut world, &mut contents, &away);
        assert!(
            chunks.iter().all(|&c| !world.is_made(c)),
            "the chunks are unloaded"
        );
        let made_before = world.made_from_seed();
        store.follow(&mut world, &mut contents, &here);
        assert_eq!(
            world.made_from_seed() - made_before,
            unchanged,
            "a kept chunk is not made from the seed"
        );
        let after = snapshot(&world);
        let first_difference = before.iter().zip(&after).position(|(a, b)| a != b);
        assert_eq!(first_difference, None, "every place is as it was");
        assert_eq!(before.len(), after.len());
        assert!(!world.has_touched(), "falling is not woken");
        assert!(
            world.take_fluid_touched().is_empty(),
            "the fluids are not woken"
        );

        // And once more, so a chunk put back is kept again when it leaves.
        store.follow(&mut world, &mut contents, &away);
        store.follow(&mut world, &mut contents, &here);
        assert!(snapshot(&world) == before, "kept and put back twice");
    }

    /// Writes a save of seed [`SEED`] holding `chunks` into the folder, as
    /// world `id`.
    fn write_save(folder: &DataFolder, id: WorldId, chunks: &[ChunkSave]) {
        let settings = WorldSettings {
            name: "Kept".to_owned(),
            seed: WorldSeed::chosen(SEED),
            time_of_day: 100,
            difficulty: Difficulty::Easy,
            game_mode: GameMode::Survival,
            player_chunk: IVec2::ZERO,
            player: None,
            inventory: None,
            vitals: None,
            packs: None,
        };
        let mut bytes = Vec::new();
        assert!(write_land(&mut bytes, &settings, chunks).is_ok());
        let file = folder.world_file(&id).unwrap_or_default();
        assert!(std::fs::write(file, bytes).is_ok());
    }

    #[expect(
        clippy::panic,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn test_id() -> WorldId {
        match WorldId::parse("abcdEF12") {
            Some(id) => id,
            None => panic!("a valid world id"),
        }
    }

    /// The chunks of the save file of world `id`.
    #[expect(
        clippy::panic,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn saved_chunk(folder: &DataFolder, id: WorldId, chunk: IVec2) -> LoadedChunk {
        let file = folder.world_file(&id).unwrap_or_default();
        let bytes = std::fs::read(file).unwrap_or_default();
        let Ok(mut opened) = open_world(Cursor::new(bytes)) else {
            panic!("the save opens");
        };
        match opened.load_chunk(chunk) {
            Some(loaded) => loaded,
            None => panic!("the save holds chunk {chunk}"),
        }
    }

    // Acceptance: items lying in the world and the items in a furnace, and
    // the water still spreading, reload and are saved again as they were,
    // also for a chunk the player never went near.
    #[test]
    fn a_chunk_the_player_did_not_visit_is_saved_again_as_it_was() {
        let (folder, _scratch) = scratch();
        let far = IVec2::new(40, -40);
        write_save(&folder, test_id(), &[sample_chunk(far)]);
        let mut app = app(&folder);
        app.give(Body::at(middle_of(IVec2::ZERO), 0.0));
        opening(&folder, Some(test_id())).enter(app.world_mut());
        app.update();
        app.update();
        save(&mut app);
        let again = saved_chunk(&folder, test_id(), far);
        assert!(again.damage.is_empty(), "{:?}", again.damage);
        assert!(again.chunk == sample_chunk(far), "saved again as it was");
    }

    // Acceptance: items lying in the world, the items in a furnace and in a
    // chest (specification/BLOCKS.md, Chest) and the water still spreading
    // come back in a chunk the player is in, and are saved again as they were,
    // fluid levels included.
    #[test]
    fn items_furnaces_chests_and_spreading_water_of_a_visited_chunk_are_saved_again() {
        let (folder, _scratch) = scratch();
        let here = IVec2::new(1, 1);
        write_save(&folder, test_id(), &[sample_chunk(here)]);
        let mut app = app(&folder);
        app.give(Body::at(middle_of(here), 0.0));
        opening(&folder, Some(test_id())).enter(app.world_mut());
        app.update();
        app.update();
        let corner = corner(here);
        assert_eq!(
            block(&app, IVec3::new(corner.x + 15, 64, corner.y + 15)).as_deref(),
            Some(STONE),
            "the chunk is put back as the save held it"
        );
        save(&mut app);
        let again = saved_chunk(&folder, test_id(), here);
        let sample = sample_chunk(here);
        assert_eq!(again.chunk.ground_items, sample.ground_items);
        assert_eq!(again.chunk.furnaces, sample.furnaces);
        assert_eq!(again.chunk.chests, sample.chests);
        assert_eq!(again.chunk.spreading, sample.spreading);
        let water = LocalPlace::new(6, 70, 2);
        assert_eq!(again.chunk.fluid_level(water), sample.fluid_level(water));
        assert!(again.chunk == sample, "the whole chunk, as it was");
    }

    #[test]
    fn a_large_chest_and_the_items_of_both_halves_are_there_after_reopening() {
        // specification/BLOCKS.md, Chest: the items stay in it. Its halves
        // stand in two chunks here.
        use crate::blocks::kinds::chest::{self, CHEST_ID};
        let (folder, _scratch) = scratch();
        let mut app = app(&folder);
        enter_new_world(&mut app, IVec2::ZERO);
        // Placed by a player who looks north, so it faces south and its left
        // half is the western one.
        let (left, right) = (IVec3::new(-1, 151, 4), IVec3::new(0, 151, 4));
        let mut world = app.world_mut().resource_mut::<MadeWorld>();
        for place in [left, right] {
            let states = chest::placed_states(0.0);
            assert_eq!(
                world.set_block_with_states(place, CHEST_ID, &states),
                Ok(())
            );
        }
        chest::join_placed(&mut *world, right);
        let places = ChestPlaces {
            upper: left,
            lower: Some(right),
        };
        assert_eq!(ChestPlaces::at(&*world, right), places);
        let stacks = [(3, 5), (30, 9)]
            .map(|(slot, count)| (slot, ItemStack::new("wanderlands:item:coal", count)));
        app.world_mut()
            .resource_mut::<BlockContents>()
            .change_chest(places, |slots| {
                for (slot, stack) in stacks.clone() {
                    slots[slot] = Some(stack);
                }
            });

        save(&mut app);
        leave_and_reopen(&mut app, &folder);
        app.update();
        let world = app.world().resource::<MadeWorld>();
        for place in [left, right] {
            assert_eq!(ChestPlaces::at(world, place), places, "{place}");
        }
        let contents = app.world().resource::<BlockContents>();
        let held: Vec<_> = (0..places.slots())
            .filter_map(|slot| Some((slot, contents.chest_slot(places, slot)?.clone())))
            .collect();
        assert_eq!(held, stacks);
    }

    const WATER: &str = "wanderlands:fluid:water";
    const LAVA: &str = "wanderlands:fluid:lava";

    /// Where the fluid of [`spread_of`] is poured: on a stone floor high in
    /// the air, over the corner of four chunks.
    const POURED: IVec3 = IVec3::new(0, 151, 0);

    /// [`app`] with fluids that flow, one game tick for each update.
    fn app_with_fluids(folder: &DataFolder) -> App {
        use crate::fluids::FluidsPlugin;
        use crate::tick::{TICK, TICKS_PER_SECOND};
        use bevy::time::TimeUpdateStrategy;
        let mut app = app(folder);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
            .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .add_plugins(FluidsPlugin::<MadeWorld>::default());
        app
    }

    /// The places around [`POURED`] that hold `fluid`, each with its level.
    fn places_of(app: &App, fluid: &str) -> Vec<(IVec3, Option<u8>)> {
        let world = app.world().resource::<MadeWorld>();
        (-9..=9)
            .flat_map(|x| (-9..=9).map(move |z| POURED + IVec3::new(x, 0, z)))
            .filter(|&pos| world.block_id(pos) == Some(fluid))
            .map(|pos| (pos, world.fluid_level(pos)))
            .collect()
    }

    /// Where `fluid` is in the end, when it is poured, spreads for `before`
    /// ticks, `then` happens, and the player is there while it settles.
    fn spread_of(
        fluid: &str,
        before: u32,
        then: impl FnOnce(App, &DataFolder) -> App,
    ) -> Vec<(IVec3, Option<u8>)> {
        use crate::fluids::FluidWorld;
        let (folder, _scratch) = scratch();
        let mut app = app_with_fluids(&folder);
        enter_new_world(&mut app, IVec2::ZERO);
        for x in -9..=9 {
            for z in -9..=9 {
                set_block(&mut app, POURED + IVec3::new(x, -1, z), STONE);
            }
        }
        let mut world = app.world_mut().resource_mut::<MadeWorld>();
        assert!(world.replace(POURED, Some(fluid), Some(0)));
        for _ in 0..before {
            app.update();
        }
        let so_far = places_of(&app, fluid).len();
        let mut app = then(app, &folder);
        walk_to(&mut app, IVec2::ZERO);
        for _ in 0..200 {
            app.update();
        }
        let settled = places_of(&app, fluid);
        assert!(so_far > 1, "{fluid} had begun to spread");
        assert!(
            settled.len() >= so_far,
            "{fluid} is still there: {settled:?}"
        );
        settled
    }

    /// Saves the world and opens it in a game started anew.
    fn save_and_start_anew(mut app: App, folder: &DataFolder) -> App {
        save(&mut app);
        let id = world_id(&app);
        let mut anew = app_with_fluids(folder);
        anew.world_mut()
            .spawn(Body::at(middle_of(IVec2::ZERO), 0.0));
        opening(folder, id).enter(anew.world_mut());
        anew.update();
        anew.update();
        anew
    }

    #[test]
    fn the_crater_of_a_blast_is_still_there_after_the_world_is_saved_and_loaded() {
        // Issue #890, acceptance.
        use crate::creatures::blast::{Blast, BlastPlugin};
        let (folder, _scratch) = scratch();
        let mut app = app_with_fluids(&folder);
        app.add_plugins(BlastPlugin::<MadeWorld>::default());
        enter_new_world(&mut app, IVec2::ZERO);
        let places = || (0..9).map(|x| IVec3::new(x, 150, 8));
        for pos in places() {
            set_block(&mut app, pos, STONE);
        }
        app.world_mut()
            .write_message(Blast::of_a_cackler(Vec3::new(0.5, 150.5, 8.5)));
        app.update();
        let stone = |app: &App| -> Vec<bool> {
            let here = places().map(|pos| block(app, pos).is_some());
            here.collect()
        };
        let left = stone(&app);
        assert!(
            left.contains(&true) && left.contains(&false),
            "a crater in the stone: {left:?}"
        );
        let app = save_and_start_anew(app, &folder);
        assert_eq!(stone(&app), left);
    }

    /// Ticks until water, or lava, has spread some blocks, but not all.
    const HALF_WAY: [(&str, u32); 2] = [(WATER, 17), (LAVA, 47)];

    // specification/FLUIDS.md, Water and the world: a fluid still spreading
    // when the world is saved goes on after it is loaded and never skips to
    // a different result.
    #[test]
    fn a_fluid_still_spreading_goes_on_after_the_world_is_saved_and_loaded() {
        for (fluid, half_way) in HALF_WAY {
            let watched = spread_of(fluid, half_way, |app, _| app);
            let loaded = spread_of(fluid, half_way, save_and_start_anew);
            assert_eq!(loaded, watched, "{fluid}");
        }
    }

    // specification/FLUIDS.md, Water and the world: when a part of the world
    // is not loaded, its water waits and goes on when it is loaded again.
    #[test]
    fn a_fluid_still_spreading_waits_while_its_part_of_the_world_is_unloaded() {
        for (fluid, half_way) in HALF_WAY {
            let watched = spread_of(fluid, half_way, |app, _| app);
            let left_alone = spread_of(fluid, half_way, |mut app, _| {
                walk_to(&mut app, IVec2::new(20, 0));
                assert_eq!(block(&app, POURED), None, "the chunk is unloaded");
                for _ in 0..100 {
                    app.update();
                }
                app
            });
            assert_eq!(left_alone, watched, "{fluid}");
        }
    }

    /// Tilled dirt 2 blocks from the water at [`POURED`]: it turns wet or dry
    /// 16 seconds, 320 ticks, after the water comes or goes
    /// (`game-mechanics/CROPS.md`, Crops).
    const TILLED: IVec3 = IVec3::new(2, 151, 0);

    /// [`app_with_fluids`] in a new world where tilled dirt turns wet and dry,
    /// with water at [`POURED`] that stays where it is and tilled dirt at
    /// [`TILLED`].
    fn tilled_beside_water(folder: &DataFolder) -> App {
        let mut app = app_with_crops(folder);
        enter_new_world(&mut app, IVec2::ZERO);
        set_block(&mut app, TILLED, "wanderlands:block:tilled_dirt");
        set_block(&mut app, POURED, WATER);
        app
    }

    /// [`app`] with crops and tilled dirt, one game tick for each update.
    fn app_with_crops(folder: &DataFolder) -> App {
        use crate::blocks::crop_growth::CropGrowthPlugin;
        use crate::tick::{TICK, TICKS_PER_SECOND};
        use bevy::time::TimeUpdateStrategy;
        let mut app = app(folder);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
            .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .add_sub_state::<crate::app_state::PauseState>()
            .add_plugins(CropGrowthPlugin::<MadeWorld>::default());
        app
    }

    /// The updates until the tilled dirt is wet or dry, as `to` says; `None`
    /// if that takes longer than a minute.
    fn until_wet(app: &mut App, to: bool) -> Option<u32> {
        (0..=60 * 20).find(|_| {
            let world = app.world().resource::<MadeWorld>();
            let reached = crate::blocks::kinds::crops::is_wet(world.block_states(TILLED)) == to;
            if !reached {
                app.update();
            }
            reached
        })
    }

    fn update(app: &mut App, times: u32) {
        for _ in 0..times {
            app.update();
        }
    }

    /// Checks that tilled dirt which has waited 200 of its 320 ticks to turn
    /// wet, and then to turn dry, goes on with the 120 left after `then`, in
    /// which a few ticks may pass.
    fn goes_on_after(then: impl Fn(App, &DataFolder) -> App) {
        for to in [true, false] {
            let (folder, _scratch) = scratch();
            let mut app = tilled_beside_water(&folder);
            if !to {
                assert!(until_wet(&mut app, true).is_some(), "it is wet");
                set_block(&mut app, POURED, "wanderlands:block:air");
            }
            update(&mut app, 200);
            let mut app = then(app, &folder);
            let left = until_wet(&mut app, to);
            assert!(
                left.is_some_and(|left| (110..=121).contains(&left)),
                "to wet {to}: about 120 ticks are left, not {left:?}"
            );
        }
    }

    // specification/WORLD.md, Saves: a world loads back as it was saved.
    #[test]
    fn tilled_dirt_goes_on_turning_wet_or_dry_after_the_world_is_saved_and_loaded() {
        goes_on_after(|mut app, folder| {
            save(&mut app);
            let id = world_id(&app);
            let mut anew = app_with_crops(folder);
            anew.world_mut()
                .spawn(Body::at(middle_of(IVec2::ZERO), 0.0));
            opening(folder, id).enter(anew.world_mut());
            update(&mut anew, 2);
            anew
        });
    }

    // Tilled dirt whose part of the world is not loaded waits, as the fluids
    // do.
    #[test]
    fn tilled_dirt_waits_while_its_part_of_the_world_is_unloaded() {
        goes_on_after(|mut app, _| {
            walk_to(&mut app, IVec2::new(20, 0));
            assert_eq!(block(&app, TILLED), None, "the chunk is unloaded");
            update(&mut app, 500);
            walk_to(&mut app, IVec2::ZERO);
            app
        });
    }

    // game-mechanics/CROPS.md, Crops: while the game is paused, tilled dirt
    // does not turn wet or dry.
    #[test]
    fn tilled_dirt_waits_while_the_game_is_paused() {
        use crate::app_state::PauseState;
        let set_pause = |app: &mut App, to: PauseState| {
            app.world_mut()
                .resource_mut::<NextState<PauseState>>()
                .set(to);
        };
        goes_on_after(|mut app, _| {
            set_pause(&mut app, PauseState::Paused);
            update(&mut app, 500);
            set_pause(&mut app, PauseState::Playing);
            app
        });
    }

    // A save made while the player goes on playing does not stop the fluids.
    #[test]
    fn a_fluid_still_spreading_goes_on_in_the_world_that_was_saved() {
        let watched = spread_of(WATER, 17, |app, _| app);
        let saved = spread_of(WATER, 17, |mut app, _| {
            save(&mut app);
            app
        });
        assert_eq!(saved, watched);
    }

    // A block changed just before the save, which the water beside it has
    // not noticed yet, still lets the water flow after loading.
    #[test]
    fn water_let_loose_just_before_a_save_flows_after_loading() {
        let watched = spread_of(WATER, 200, |app, _| app);
        let opened = spread_of(WATER, 200, |mut app, folder| {
            for side in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
                set_block(&mut app, POURED + side, STONE);
            }
            for _ in 0..200 {
                app.update();
            }
            assert_eq!(places_of(&app, WATER).len(), 1, "walled in");
            for side in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
                set_block(&mut app, POURED + side, "wanderlands:block:air");
            }
            save_and_start_anew(app, folder)
        });
        assert_eq!(opened, watched);
    }

    /// Writes a save that holds only `metadata`, as world `id`.
    fn write_metadata_only(folder: &DataFolder, id: WorldId, metadata: &Metadata) {
        let json = metadata.to_json().unwrap_or_default();
        let mut bytes = Vec::new();
        let packed = compress(&json).unwrap_or_default();
        assert!(tar::write_entry(&mut bytes, METADATA_ENTRY, &packed).is_ok());
        assert!(tar::write_end(&mut bytes).is_ok());
        let file = folder.world_file(&id).unwrap_or_default();
        assert!(std::fs::write(file, bytes).is_ok());
    }

    fn with_versions(last_saved_with: Version, save_format: Version) -> Metadata {
        Metadata {
            settings: WorldSettings {
                name: "Versions".to_owned(),
                seed: WorldSeed::chosen(SEED),
                time_of_day: 0,
                difficulty: Difficulty::Easy,
                game_mode: GameMode::Survival,
                player_chunk: IVec2::ZERO,
                player: None,
                inventory: None,
                vitals: None,
                packs: None,
            },
            last_saved_with,
            save_format,
        }
    }

    // Acceptance, with the operator decision on #34: opening a save of a
    // newer save_format gives the notice; another last_saved_with alone
    // gives none.
    #[test]
    fn opening_a_save_of_a_newer_format_gives_the_notice() {
        let (folder, _scratch) = scratch();
        let id = test_id();
        let newer = Version::new(SAVE_FORMAT.major + 1, 0, 0);
        write_metadata_only(&folder, id, &with_versions(game_version(), newer));
        let notice = opening(&folder, Some(id)).notice().cloned();
        assert_eq!(notice.map(|n| n.save_format), Some(newer));

        write_metadata_only(
            &folder,
            id,
            &with_versions(Version::new(99, 3, 1), SAVE_FORMAT),
        );
        assert_eq!(
            opening(&folder, Some(id)).notice(),
            None,
            "another game version alone gives no notice"
        );
    }

    /// Where an entry's stored bytes lie in a file.
    fn data_of(bytes: &[u8], name: &str) -> std::ops::Range<usize> {
        let found = tar::scan(&mut Cursor::new(bytes)).unwrap_or_default();
        found
            .entries
            .iter()
            .find(|e| e.name == name)
            .map_or(0..0, |e| e.offset as usize..(e.offset + e.size) as usize)
    }

    // Acceptance: a damaged save is never a crash. Its integrity is checked
    // when it opens (the index) and when a chunk loads (the chunk); it opens
    // with the damaged chunk as a placeholder, and both are reported.
    #[test]
    fn a_damaged_save_opens_with_placeholders_and_reports_the_damage() {
        let (folder, _scratch) = scratch();
        let id = test_id();
        let here = IVec2::ZERO;
        write_save(&folder, id, &[sample_chunk(here)]);
        let file = folder.world_file(&id).unwrap_or_default();
        let mut bytes = std::fs::read(&file).unwrap_or_default();
        for at in data_of(&bytes, &chunk_entry(here)).step_by(5) {
            bytes[at] ^= 0x5a;
        }
        let index = data_of(&bytes, INDEX_ENTRY);
        bytes[index.start + 2] ^= 0xff;
        assert!(std::fs::write(&file, &bytes).is_ok());

        let opening = opening(&folder, Some(id));
        assert!(
            opening.damage().contains(&Damage::Index),
            "the index is checked when the world opens: {:?}",
            opening.damage()
        );
        let mut app = app(&folder);
        app.give(Body::at(middle_of(here), 0.0));
        opening.enter(app.world_mut());
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::InGame
        );
        let damage = app.world().resource::<ChunkStore>().damage().to_vec();
        assert!(damage.contains(&Damage::Index), "{damage:?}");
        assert!(
            damage.iter().any(|d| match d {
                Damage::Chunk(c) | Damage::ChunkExtras(c) => *c == here,
                Damage::Band { chunk, .. } => *chunk == here,
                _ => false,
            }),
            "the damaged chunk is reported when it loads: {damage:?}"
        );
        // The save's bedrock floor is in band 0: a placeholder block where
        // that band was lost, the save's own bedrock where it was kept.
        let band_0_lost = damage.iter().any(|d| {
            *d == Damage::Chunk(here)
                || *d
                    == Damage::Band {
                        chunk: here,
                        band: 0,
                    }
        });
        let expected = if band_0_lost {
            crate::blocks::kinds::placeholder::PLACEHOLDER_ID
        } else {
            "wanderlands:block:bedrock"
        };
        assert_eq!(
            block(&app, IVec3::new(0, LOWEST_LEVEL, 0)).as_deref(),
            Some(expected),
            "a placeholder fills the damaged part, never a hole: {damage:?}"
        );
    }

    /// A test ground with nothing in it, whose start is the middle of chunk
    /// (0, 0), far from where the tests put the player.
    #[derive(Resource, Default)]
    struct StartGround;

    impl crate::player::ground::Ground for StartGround {
        fn is_solid(&self, _pos: IVec3) -> bool {
            false
        }

        fn start_feet(&self) -> Vec3 {
            middle_of(IVec2::ZERO)
        }
    }

    /// A test app with saving, chunk streaming and the player, who enters
    /// the world as the game puts them in. No game time passes, so the
    /// player does not fall.
    fn app_with_player(folder: &DataFolder) -> App {
        app_with_player_on::<StartGround>(folder)
    }

    /// [`app_with_player`] with the player on the ground `G`.
    fn app_with_player_on<G: crate::player::ground::Ground>(folder: &DataFolder) -> App {
        use bevy::input::mouse::AccumulatedMouseMotion;
        use bevy::time::TimeUpdateStrategy;
        use bevy::window::PrimaryWindow;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::ZERO,
            ))
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_state::<AppState>()
            .init_resource::<StartGround>()
            .insert_resource(folder.clone())
            .insert_resource(DistanceSettings {
                simulation: ChunkDistance::of_chunks(9),
                view: ChunkDistance::of_chunks(9),
            })
            .add_plugins((
                crate::player::PlayerPlugin,
                crate::player::local::OwnInputPlugin,
                crate::player::GroundPlugin::<G>::default(),
                ChunkStreamingPlugin::<ChunkStore>::default(),
                SavePlugin,
            ));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app
    }

    fn the_body(app: &mut App) -> Vec<Body> {
        let mut bodies = app.world_mut().query::<&Body>();
        bodies.iter(app.world()).copied().collect()
    }

    // Operator decision on #34 (specification/WORLD.md, Saves: saved worlds
    // load back with the player): the player stands where the save says,
    // looking the way they looked, not at the start of the test world.
    #[test]
    fn a_saved_world_reopens_with_the_player_where_they_were() {
        let (folder, _scratch) = scratch();
        let mut app = app_with_player(&folder);
        app.insert_resource(MadeWorld::new(WorldSeed::chosen(SEED)));
        set_state(&mut app, AppState::InGame);
        let there = IVec2::new(7, -5);
        let place = Body {
            feet: middle_of(there) + Vec3::new(0.25, 0.5, -0.75),
            vertical_speed: 0.0,
            yaw: 1.25,
            pitch: -0.5,
            ..Body::at(Vec3::ZERO, 0.0)
        };
        {
            let mut bodies = app.world_mut().query::<&mut Body>();
            for mut body in bodies.iter_mut(app.world_mut()) {
                *body = place;
            }
        }
        app.update();
        save(&mut app);

        leave_and_reopen(&mut app, &folder);
        let bodies = the_body(&mut app);
        assert_eq!(bodies.len(), 1, "one player");
        assert_eq!(bodies[0].feet, place.feet, "where the save says");
        assert_eq!((bodies[0].yaw, bodies[0].pitch), (place.yaw, place.pitch));
    }

    /// Lets a guest called `name` into the world.
    fn join(app: &mut App, name: &str, player: &SavedPlayer) -> Entity {
        let (Some(place), Some(name)) = (player.place, Username::new(name)) else {
            unreachable!("they have a place and a name");
        };
        let world = app.world_mut();
        let guest = add_player(
            &mut world.commands(),
            place.body(),
            player.vitals,
            default(),
        )
        .insert((name, player.inventory.clone(), Rest(player.rest.clone())))
        .id();
        world.flush();
        guest
    }

    fn saved_players(app: &App) -> Vec<(&str, &SavedPlayer)> {
        let players = app.world().resource::<SavedPlayers>().0.iter();
        players.map(|(name, player)| (&**name, player)).collect()
    }

    // specification/WORLD.md, Saves: a save holds every player who has been in
    // the world. Its own player is in it when it opens, the others when they
    // come back.
    #[test]
    fn a_save_holds_every_player_who_has_been_in_the_world() {
        let (folder, _scratch) = scratch();
        let mut app = app_with_player(&folder);
        app.insert_resource(MadeWorld::new(WorldSeed::chosen(SEED)));
        set_state(&mut app, AppState::InGame);
        let own = the_body(&mut app)[0].feet;
        let (anna, ben) = (
            some_player(own + Vec3::X * 3.0, 7),
            some_player(own - Vec3::X * 3.0, 9),
        );
        join(&mut app, "Anna", &anna);
        let left = join(&mut app, "ben", &ben);
        app.world_mut().despawn(left);
        save(&mut app);

        leave_and_reopen(&mut app, &folder);
        let feet: Vec<Vec3> = the_body(&mut app).iter().map(|body| body.feet).collect();
        assert_eq!(feet, [own]);
        assert_eq!(saved_players(&app), [("anna", &anna), ("ben", &ben)]);

        // Anna comes back, other than she left, and Ben does not.
        let later = some_player(own, 11);
        join(&mut app, "ANNA", &later);
        save(&mut app);
        leave_and_reopen(&mut app, &folder);
        assert_eq!(saved_players(&app), [("anna", &later), ("ben", &ben)]);
    }

    // specification/MULTIPLAYER.md: a player who comes back gets everything of
    // theirs back.
    #[test]
    fn what_a_guest_has_in_the_crafting_grid_is_saved_in_their_inventory() {
        use crate::inventory::Slot;
        let (folder, _scratch) = scratch();
        let mut app = app_with_player(&folder);
        app.insert_resource(MadeWorld::new(WorldSeed::chosen(SEED)));
        set_state(&mut app, AppState::InGame);
        let mut anna = some_player(middle_of(IVec2::ZERO), 7);
        let mut pointer = None;
        for slot in [Slot::Hotbar(3), Slot::Craft(0)] {
            let mode = GameMode::Survival;
            (anna.inventory).click(slot, &mut pointer, MouseButton::Left, mode);
        }
        assert_eq!(anna.inventory.hotbar()[3], None, "it is in the grid");
        join(&mut app, "anna", &anna);
        save(&mut app);

        leave_and_reopen(&mut app, &folder);
        let players = saved_players(&app);
        let inventory = players.first().map(|(_, anna)| &anna.inventory);
        let slots = inventory.into_iter().flat_map(Inventory::hotbar);
        let items: Vec<ItemStack> = slots.flatten().cloned().collect();
        assert_eq!(items, [ItemStack::new("wanderlands:item:dirt", 7)]);
    }

    // specification/MULTIPLAYER.md, Joining: nothing they had in the world is lost.
    #[test]
    fn what_a_guest_holds_with_a_full_inventory_is_saved_beside_it() {
        use crate::inventory::pointer::HeldStack;
        use crate::inventory::{STACK_LIMIT, Slot};
        let (folder, _scratch) = scratch();
        let mut app = app_with_player(&folder);
        app.insert_resource(MadeWorld::new(WorldSeed::chosen(SEED)));
        set_state(&mut app, AppState::InGame);
        let stack = |id: &str, count| ItemStack::new(&format!("wanderlands:item:{id}"), count);
        let full = || Some(stack("dirt", STACK_LIMIT));
        let slots = (
            std::array::from_fn(|_| full()),
            std::array::from_fn(|_| full()),
        );
        let mut anna = SavedPlayer {
            inventory: Inventory::from_slots(slots.0, slots.1, 0),
            ..some_player(middle_of(IVec2::ZERO), 7)
        };
        let guest = join(&mut app, "anna", &anna);
        let mut carried = app.world_mut().entity_mut(guest);
        let mode = GameMode::Survival;
        if let Some(mut inventory) = carried.get_mut::<Inventory>() {
            inventory.click(
                Slot::Craft(0),
                &mut Some(stack("stick", 3)),
                MouseButton::Left,
                mode,
            );
        }
        carried.insert(HeldStack(Some(stack("sand", 5))));
        save(&mut app);

        leave_and_reopen(&mut app, &folder);
        anna.rest = vec![stack("stick", 3), stack("sand", 5)];
        assert_eq!(saved_players(&app), [("anna", &anna)]);
    }

    // specification/MULTIPLAYER.md, Joining: nothing they had in the world is lost.
    // The player comes back to land that was changed and unloaded, so it is put
    // back from what the save keeps of it.
    #[test]
    fn what_had_no_room_lies_at_the_feet_of_a_player_who_comes_back_once_the_land_is_there() {
        let (folder, _scratch) = scratch();
        let mut app = app_with_player(&folder);
        app.insert_resource(MadeWorld::new(WorldSeed::chosen(SEED)));
        set_state(&mut app, AppState::InGame);
        let there = IVec2::new(7, -5);
        let sand = ItemStack::new("wanderlands:item:sand", 5);
        let anna = SavedPlayer {
            rest: vec![sand.clone()],
            ..some_player(middle_of(there), 7)
        };
        let lying = |app: &App| -> Vec<ItemStack> {
            let world = app.world().resource::<MadeWorld>();
            world
                .items_in(there)
                .map(|item| item.stack.clone())
                .collect()
        };
        let is_made = |app: &App| app.world().resource::<MadeWorld>().is_made(there);

        // Gone again before the land is there.
        let guest = join(&mut app, "anna", &anna);
        app.world_mut().despawn(guest);
        assert_eq!(saved_players(&app), [("anna", &anna)], "it is still theirs");

        // Land new to the world is made beside the frames.
        walk_to(&mut app, there);
        while !is_made(&app) {
            app.update();
        }
        set_block(&mut app, middle_of(there).as_ivec3(), STONE);
        walk_to(&mut app, IVec2::ZERO);
        assert!(!is_made(&app), "the land is unloaded");
        let guest = join(&mut app, "anna", &anna);
        app.update();
        app.update();
        assert_eq!(lying(&app), [sand]);
        app.world_mut().despawn(guest);
        let saved = saved_players(&app);
        assert!(saved[0].1.rest.is_empty(), "it is there only once");
    }

    #[test]
    fn a_new_world_knows_nobody_of_the_world_before() {
        let (folder, _scratch) = scratch();
        let mut app = app_with_player(&folder);
        for _ in 0..2 {
            app.insert_resource(MadeWorld::new(WorldSeed::chosen(SEED)));
            set_state(&mut app, AppState::InGame);
            assert_eq!(saved_players(&app), []);
            join(&mut app, "anna", &some_player(middle_of(IVec2::ZERO), 7));
            set_state(&mut app, AppState::MainMenu);
        }
    }

    /// The health and hunger of every player in the world.
    fn the_vitals(app: &mut App) -> Vec<(Health, PlayerHunger)> {
        let mut players = app.world_mut().query::<(&Health, &PlayerHunger)>();
        players
            .iter(app.world())
            .map(|(health, hunger)| (*health, *hunger))
            .collect()
    }

    // specification/WORLD.md, Saves (saved worlds load back exactly as they
    // were saved, the player included) and specification/FOOD-AND-HUNGER.md
    // (hunger and saturation are saved with the player): the player comes
    // back as hurt and as hungry as they were, not as a new player.
    #[test]
    fn a_saved_world_reopens_with_the_players_health_and_hunger() {
        let (folder, _scratch) = scratch();
        let mut app = app_with_player(&folder);
        app.insert_resource(MadeWorld::new(WorldSeed::chosen(SEED)));
        set_state(&mut app, AppState::InGame);
        let health = Health::of(6.5);
        let hunger = PlayerHunger {
            points: 9,
            saturation: 2,
            exhaustion: 1234,
            work: 0,
            starving: 0,
            healing: 0,
        };
        {
            let mut players = app.world_mut().query::<(&mut Health, &mut PlayerHunger)>();
            for (mut at, mut with) in players.iter_mut(app.world_mut()) {
                *at = health;
                *with = hunger;
            }
        }
        save(&mut app);

        leave_and_reopen(&mut app, &folder);
        assert_eq!(the_vitals(&mut app), vec![(health, hunger)]);
    }

    // specification/WORLD.md, Saves (saved worlds load back exactly as they
    // were saved, the player included): leaving and coming back neither
    // cures poisoning nor starts its draws over.
    #[test]
    fn a_saved_world_reopens_with_the_players_poisoning() {
        let (folder, _scratch) = scratch();
        let mut app = app_with_player(&folder);
        app.insert_resource(MadeWorld::new(WorldSeed::chosen(SEED)));
        set_state(&mut app, AppState::InGame);
        let saved = Poisoning { left: 60, meals: 3 };
        let mut players = app.world_mut().query::<&mut Poisoning>();
        for mut poisoning in players.iter_mut(app.world_mut()) {
            *poisoning = saved;
        }
        save(&mut app);

        leave_and_reopen(&mut app, &folder);
        let mut players = app.world_mut().query::<&Poisoning>();
        let found: Vec<_> = players.iter(app.world()).copied().collect();
        assert_eq!(found, [saved]);
    }

    // specification/WORLD.md, Saves (saved worlds load back exactly as they
    // were saved, the player included): leaving and coming back does not put
    // the player out.
    #[test]
    fn a_saved_world_reopens_with_the_player_still_burning() {
        let (folder, _scratch) = scratch();
        let mut app = app_with_player(&folder);
        app.insert_resource(MadeWorld::new(WorldSeed::chosen(SEED)));
        set_state(&mut app, AppState::InGame);
        let saved = Burning::saved(140);
        let mut players = app.world_mut().query::<&mut Burning>();
        for mut burning in players.iter_mut(app.world_mut()) {
            *burning = saved;
        }
        save(&mut app);

        leave_and_reopen(&mut app, &folder);
        let mut players = app.world_mut().query::<&Burning>();
        let found: Vec<_> = players.iter(app.world()).copied().collect();
        assert_eq!(found, [saved]);
    }

    // specification/PLAYER.md, Spawn point: the spawn point is part of the
    // player and is saved with the world.
    #[test]
    fn a_saved_world_reopens_with_the_bed_that_holds_the_spawn_point() {
        let (folder, _scratch) = scratch();
        let mut app = app_with_player(&folder);
        app.insert_resource(MadeWorld::new(WorldSeed::chosen(SEED)));
        set_state(&mut app, AppState::InGame);
        let saved = BedSpawn::At(IVec3::new(-3, 70, 21));
        let mut players = app.world_mut().query::<&mut BedSpawn>();
        for mut spawn in players.iter_mut(app.world_mut()) {
            *spawn = saved;
        }
        save(&mut app);

        leave_and_reopen(&mut app, &folder);
        let mut players = app.world_mut().query::<&BedSpawn>();
        let found: Vec<_> = players.iter(app.world()).copied().collect();
        assert_eq!(found, [saved]);
    }

    /// A player who died so far away from their bed that its chunk is
    /// unloaded, and where their feet are in the one free square beside it.
    fn dead_far_from_their_bed(folder: &DataFolder) -> (App, Vec3) {
        let mut app = app_with_player_on::<MadeWorld>(folder);
        app.add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .insert_resource(MadeWorld::new(WorldSeed::chosen(SEED)));
        set_state(&mut app, AppState::InGame);
        walk_to(&mut app, IVec2::ZERO);

        // High up in the air: a bed on stone, with stone two high in every
        // square around it but one.
        let bed = IVec3::new(6, 200, 6);
        let free = bed + IVec3::new(2, 0, -1);
        for square in (-1..=2).flat_map(|x| (-1..=1).map(move |z| bed + IVec3::new(x, 0, z))) {
            set_block(&mut app, square - IVec3::Y, STONE);
            let half = match square - bed {
                IVec3::ZERO => Half::Near,
                IVec3::X => Half::Far,
                _ => {
                    if square != free {
                        set_block(&mut app, square, STONE);
                        set_block(&mut app, square + IVec3::Y, STONE);
                    }
                    continue;
                }
            };
            let facing = Facing::East;
            let mut world = app.world_mut().resource_mut::<MadeWorld>();
            let set = world.set_block_with_states(square, BED.id, &Bed { facing, half }.states());
            assert_eq!(set, Ok(()), "a bed at {square}");
        }

        walk_to(&mut app, IVec2::new(250, 250));
        assert!(
            !app.world().resource::<MadeWorld>().is_made(IVec2::ZERO),
            "the bed's chunk is unloaded"
        );
        let mut players = app.world_mut().query::<(&mut BedSpawn, &mut Health)>();
        for (mut spawn, mut health) in players.iter_mut(app.world_mut()) {
            *spawn = BedSpawn::At(bed);
            health.points = 0.0;
        }
        app.update();
        app.update();
        (app, free.as_vec3() + Vec3::new(0.5, 0.0, 0.5))
    }

    fn feet(app: &mut App) -> Vec<Vec3> {
        the_body(app).iter().map(|body| body.feet).collect()
    }

    // specification/PLAYER.md, Spawn point: a player whose spawn point is a
    // bed returns in a free square beside it. Where the bed's chunk was
    // unloaded, the land the player left there says which square is free.
    #[test]
    fn a_player_who_dies_far_away_returns_beside_their_bed_on_the_land_they_left() {
        let (folder, _scratch) = scratch();
        let (mut app, free) = dead_far_from_their_bed(&folder);
        app.ask_to_return(ReturnTo::AtSpawnPoint);
        app.update();
        assert_eq!(feet(&mut app), [free]);
    }

    // The same rule: no land is made while the in-game menu pauses the world.
    // A player who returns just then still comes back beside their bed.
    #[test]
    fn a_player_who_returns_while_the_world_is_paused_still_finds_their_bed() {
        let (folder, _scratch) = scratch();
        let (mut app, free) = dead_far_from_their_bed(&folder);
        set_state(&mut app, PauseState::Paused);
        app.ask_to_return(ReturnTo::AtSpawnPoint);
        app.update();
        app.update();
        set_state(&mut app, PauseState::Playing);
        assert_eq!(feet(&mut app), [free]);
    }

    /// The health of a player who stood at `feet` on a stone, with stone in
    /// `blocks`, when the world was saved, 25 ticks after it is open again.
    /// `buried` is how many ticks before the save they were last hurt inside
    /// those blocks, `None` when the blocks did not hurt them.
    fn health_after_reopening_inside(feet: Vec3, blocks: [IVec3; 2], buried: Option<u32>) -> f32 {
        let (folder, _scratch) = scratch();
        let mut app = app_with_player_on::<MadeWorld>(&folder);
        app.add_plugins(FallingPlugin::<MadeWorld>::default())
            .insert_resource(MadeWorld::new(WorldSeed::chosen(SEED)));
        set_state(&mut app, AppState::InGame);
        let body = Body::at(feet, 0.0);
        let mut players = app.world_mut().query::<(Entity, &mut Body)>();
        let mut found = Vec::new();
        for (player, mut at) in players.iter_mut(app.world_mut()) {
            *at = body;
            found.push(player);
        }
        for player in found {
            if let Some(since_hit) = buried {
                app.world_mut()
                    .entity_mut(player)
                    .insert(Buried::saved(&body, since_hit));
            }
        }
        // The land around the new place is made.
        app.update();
        let floor = feet.floor().as_ivec3() - IVec3::Y;
        for pos in [floor, blocks[0], blocks[1]] {
            set_block(&mut app, pos, "wanderlands:block:stone");
        }
        save(&mut app);

        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            crate::tick::TICK,
        ));
        leave_and_reopen(&mut app, &folder);
        for _ in 0..23 {
            app.update();
        }
        let bodies = the_body(&mut app);
        assert_eq!(bodies.len(), 1, "one player");
        assert_eq!(bodies[0].feet, feet, "still inside the blocks");
        the_vitals(&mut app)[0].0.points
    }

    // specification/PLAYER.md, Spawn point (a player inside a block takes
    // damage until they are out of it) and specification/WORLD.md, Saves
    // (saved worlds load back exactly as they were saved): leaving and coming
    // back is no way out. game-mechanics/FALLING-BLOCKS.md, Landing damage:
    // 1 HP every 10 ticks.
    #[test]
    fn a_player_hurt_inside_blocks_is_still_hurt_after_reopening() {
        let feet = middle_of(IVec2::new(2, 3)) + Vec3::new(0.5, 0.0, 0.5);
        let at = feet.floor().as_ivec3();
        let health = health_after_reopening_inside(feet, [at, at + IVec3::Y], Some(0));
        assert_eq!(health, crate::player::health::MAX_HEALTH - 2.0);
    }

    // The same rule: the time to the next hurt goes on where it was. Last hurt
    // 5 ticks before the save, the player is hurt for the third time in the
    // 25th tick after it.
    #[test]
    fn reopening_does_not_put_off_the_next_hurt_inside_blocks() {
        let feet = middle_of(IVec2::new(2, 3)) + Vec3::new(0.5, 0.0, 0.5);
        let at = feet.floor().as_ivec3();
        let health = health_after_reopening_inside(feet, [at, at + IVec3::Y], Some(5));
        assert_eq!(health, crate::player::health::MAX_HEALTH - 3.0);
    }

    // The same rule, with the player inside blocks of the chunk beside their
    // own, which is made a little later than their own.
    #[test]
    fn a_player_hurt_inside_blocks_of_the_next_chunk_is_still_hurt_after_reopening() {
        let chunk = corner(IVec2::new(2, 3));
        let feet = Vec3::new(chunk.x as f32 + 0.1, 200.0, chunk.y as f32 + 8.5);
        let beside = feet.floor().as_ivec3() - IVec3::X;
        let health = health_after_reopening_inside(feet, [beside, beside + IVec3::Y], Some(0));
        assert_eq!(health, crate::player::health::MAX_HEALTH - 2.0);
    }

    // The same rule: a player whom no block hurt, as in a grown tree, is not
    // hurt after coming back either.
    #[test]
    fn a_player_not_hurt_inside_blocks_is_not_hurt_after_reopening() {
        let feet = middle_of(IVec2::new(2, 3)) + Vec3::new(0.5, 0.0, 0.5);
        let at = feet.floor().as_ivec3();
        let health = health_after_reopening_inside(feet, [at, at + IVec3::Y], None);
        assert_eq!(health, crate::player::health::MAX_HEALTH);
    }

    /// A new player's health and hunger (specification/FOOD-AND-HUNGER.md:
    /// full health, a full hunger bar, empty saturation).
    fn a_new_players_vitals() -> (Health, PlayerHunger) {
        (
            crate::player::health::full_health(),
            PlayerHunger {
                points: crate::player::hunger::MAX_HUNGER,
                saturation: 0,
                ..PlayerHunger::default()
            },
        )
    }

    // The saved health and hunger belong to the saved world only: after
    // leaving a reopened hurt and hungry world, a newly made world starts
    // with a new player's (specification/FOOD-AND-HUNGER.md).
    #[test]
    fn a_new_world_after_a_saved_one_starts_with_a_new_players_health_and_hunger() {
        let (folder, _scratch) = scratch();
        let mut app = app_with_player(&folder);
        app.insert_resource(MadeWorld::new(WorldSeed::chosen(SEED)));
        set_state(&mut app, AppState::InGame);
        let hurt = Health::of(4.0);
        {
            let mut players = app.world_mut().query::<(&mut Health, &mut PlayerHunger)>();
            for (mut health, mut hunger) in players.iter_mut(app.world_mut()) {
                *health = hurt;
                hunger.points = 5;
            }
        }
        save(&mut app);
        leave_and_reopen(&mut app, &folder);
        assert_eq!(
            the_vitals(&mut app).first().map(|(health, _)| *health),
            Some(hurt),
            "the saved world reopens hurt"
        );

        set_state(&mut app, AppState::MainMenu);
        app.insert_resource(MadeWorld::new(WorldSeed::chosen(SEED + 1)));
        set_state(&mut app, AppState::InGame);
        assert_eq!(the_vitals(&mut app), vec![a_new_players_vitals()]);
    }

    /// Writes a save of seed [`SEED`] as world `id` whose chunk `damaged`
    /// holds [`sample_chunk`] with its lowest band, band 0, damaged, and
    /// whose player was in chunk `player_chunk`, standing at `player`.
    fn write_save_with_a_damaged_band(
        folder: &DataFolder,
        id: WorldId,
        damaged: IVec2,
        player_chunk: IVec2,
        player: Option<crate::save::metadata::PlayerPlace>,
    ) {
        use crate::save::chunk::encode;
        let metadata = Metadata {
            settings: WorldSettings {
                name: "Damaged".to_owned(),
                seed: WorldSeed::chosen(SEED),
                time_of_day: 0,
                difficulty: Difficulty::Easy,
                game_mode: GameMode::Survival,
                player_chunk,
                player,
                inventory: None,
                vitals: None,
                packs: None,
            },
            last_saved_with: game_version(),
            save_format: SAVE_FORMAT,
        };
        let mut chunk = encode(&sample_chunk(damaged));
        // The header is 13 bytes; band 0 starts with its number and length,
        // then its own bytes, which its CRC-32 no longer matches.
        chunk[13 + 1 + 4] ^= 0xff;
        let mut bytes = Vec::new();
        let json = metadata.to_json().unwrap_or_default();
        let entries = [
            (METADATA_ENTRY.to_owned(), json),
            (chunk_entry(damaged), chunk),
        ];
        for (name, data) in entries {
            let packed = compress(&data).unwrap_or_default();
            assert!(tar::write_entry(&mut bytes, &name, &packed).is_ok());
        }
        assert!(tar::write_end(&mut bytes).is_ok());
        let file = folder.world_file(&id).unwrap_or_default();
        assert!(std::fs::write(file, bytes).is_ok());
    }

    // Issue #34, acceptance (specification/WORLD.md, Saves): a band whose
    // blocks cannot be read opens as placeholder blocks, is reported, and
    // the player stands where the save says, in that very chunk.
    #[test]
    fn a_damaged_band_of_the_players_chunk_opens_as_placeholders_with_the_player_restored() {
        use crate::blocks::kinds::placeholder::PLACEHOLDER_ID;
        use crate::save::metadata::PlayerPlace;
        let (folder, _scratch) = scratch();
        let id = test_id();
        let here = IVec2::new(3, -2);
        let place = PlayerPlace {
            feet: middle_of(here) + Vec3::new(0.5, 0.0, -0.25),
            yaw: 0.75,
            pitch: 0.25,
        };
        write_save_with_a_damaged_band(&folder, id, here, here, Some(place));
        let mut app = app_with_player(&folder);
        opening(&folder, Some(id)).enter(app.world_mut());
        app.update();
        app.update();

        let damage = app.world().resource::<ChunkStore>().damage().to_vec();
        assert!(
            damage.contains(&Damage::Band {
                chunk: here,
                band: 0
            }),
            "the damaged band is reported: {damage:?}"
        );
        let corner = corner(here);
        assert_eq!(
            block(&app, IVec3::new(corner.x, LOWEST_LEVEL, corner.y)).as_deref(),
            Some(PLACEHOLDER_ID),
            "the save's bedrock was in the damaged band"
        );
        assert_eq!(
            block(&app, IVec3::new(corner.x + 9, 7, corner.y + 4)).as_deref(),
            Some(PLACEHOLDER_ID),
            "every place of the damaged band is a placeholder"
        );
        assert_eq!(
            block(&app, IVec3::new(corner.x + 15, 64, corner.y + 15)).as_deref(),
            Some(STONE),
            "a whole band is as the save held it"
        );
        let bodies = the_body(&mut app);
        assert_eq!(bodies.len(), 1, "one player");
        assert_eq!(bodies[0].feet, place.feet, "where the save says");
        assert_eq!((bodies[0].yaw, bodies[0].pitch), (place.yaw, place.pitch));
    }

    // Issue #34: a damaged band of a chunk the player never went near is
    // saved again as it is put into the world, as placeholder blocks, not as
    // what the seed makes.
    #[test]
    fn a_damaged_band_not_visited_is_saved_again_as_placeholders() {
        use crate::blocks::kinds::placeholder::PLACEHOLDER_ID;
        let (folder, _scratch) = scratch();
        let id = test_id();
        let far = IVec2::new(40, -40);
        write_save_with_a_damaged_band(&folder, id, far, IVec2::ZERO, None);
        let mut app = app(&folder);
        app.give(Body::at(middle_of(IVec2::ZERO), 0.0));
        opening(&folder, Some(id)).enter(app.world_mut());
        app.update();
        app.update();
        save(&mut app);

        let again = saved_chunk(&folder, id, far);
        assert!(again.damage.is_empty(), "{:?}", again.damage);
        assert!(
            places()
                .filter(|place| place.y < 16)
                .all(|place| again.chunk.block(place) == Some(PLACEHOLDER_ID)),
            "the damaged band is saved as placeholders"
        );
        assert_eq!(
            again.chunk.block(LocalPlace::new(15, 64, 15)),
            Some(STONE),
            "a whole band is saved as it was"
        );
    }

    /// The feet of the player some ticks after the save says they stood at
    /// `feet`, in chunk `player_chunk`, and where the world's start is.
    fn feet_after_opening(feet: Vec3, player_chunk: IVec2) -> (Vec3, Vec3) {
        use crate::save::metadata::PlayerPlace;
        let (folder, _scratch) = scratch();
        let id = test_id();
        let place = PlayerPlace {
            feet,
            yaw: 0.0,
            pitch: 0.0,
        };
        let damaged = IVec2::new(40, -40);
        write_save_with_a_damaged_band(&folder, id, damaged, player_chunk, Some(place));
        let mut app = app_with_player_on::<MadeWorld>(&folder);
        app.add_plugins(FallingPlugin::<MadeWorld>::default())
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                crate::tick::TICK,
            ));
        opening(&folder, Some(id)).enter(app.world_mut());
        for _ in 0..5 {
            app.update();
        }
        let bodies = the_body(&mut app);
        assert_eq!(bodies.len(), 1, "one player");
        let start = app.world().resource::<MadeWorld>().start_feet();
        (bodies[0].feet, start)
    }

    // AGENTS.md rule 28: a save changed by hand can put the player at the end
    // of the block coordinates. The world opens with the player at its start.
    #[test]
    fn a_player_saved_at_the_end_of_the_world_enters_at_its_start() {
        let end = i32::MAX as f32;
        let last = i32::MAX / 16;
        for (feet, chunk) in [
            (Vec3::new(-end, 70.0, -end), IVec2::splat(-last - 1)),
            (Vec3::new(0.5, -end, 0.5), IVec2::ZERO),
            (Vec3::new(end, 70.0, end), IVec2::splat(last)),
            (Vec3::new(0.5, end, 0.5), IVec2::ZERO),
            (Vec3::new(-end, 70.0, -end), IVec2::splat(50)),
        ] {
            let (found, start) = feet_after_opening(feet, chunk);
            assert_eq!(found, start, "after {feet}, chunk {chunk}");
        }
    }

    // The same rule: the save names the player's chunk on its own, so it can be
    // at the end of the world while the player is not.
    #[test]
    fn a_player_chunk_at_the_end_of_the_world_is_no_trouble() {
        let feet = Vec3::new(0.5, 200.0, 0.5);
        for chunk in [i32::MIN / 16, i32::MIN, i32::MAX] {
            let (found, _) = feet_after_opening(feet, IVec2::splat(chunk));
            assert!(found.distance(feet) < 2.0, "{found}, chunk {chunk}");
        }
        // The land under the feet is made although the save names another chunk.
        let start = MadeWorld::new(WorldSeed::chosen(SEED)).start_feet();
        let (found, _) = feet_after_opening(start, IVec2::splat(50));
        assert_eq!(found, start);
    }

    // The same rule: the farthest places a save can still name are kept, and
    // are no trouble either.
    #[test]
    fn a_player_saved_just_within_the_farthest_place_enters_without_a_crash() {
        let far = ((1 << 30) - 64) as f32;
        for (feet, chunk) in [
            (Vec3::new(far, 70.0, far), IVec2::splat((1 << 26) - 4)),
            (Vec3::new(-far, 70.0, -far), IVec2::splat(4 - (1 << 26))),
            (Vec3::new(0.5, far, 0.5), IVec2::ZERO),
            (Vec3::new(0.5, -far, 0.5), IVec2::ZERO),
        ] {
            let (found, _) = feet_after_opening(feet, chunk);
            // Numbers this large are 64 apart.
            assert!(found.distance(feet) <= 128.0, "{found} after {feet}");
        }
    }

    // A save that cannot be recovered is an error, never a crash.
    #[test]
    fn a_save_that_cannot_be_recovered_is_an_error() {
        let (folder, _scratch) = scratch();
        let id = test_id();
        let file = folder.world_file(&id).unwrap_or_default();
        assert!(std::fs::write(&file, [0x5au8; 3000]).is_ok());
        assert!(matches!(
            open_saved_world(&folder, id),
            Err(LoadError::Open(_))
        ));
        assert!(std::fs::remove_file(&file).is_ok());
        assert!(matches!(
            open_saved_world(&folder, id),
            Err(LoadError::Read(_))
        ));
    }
}

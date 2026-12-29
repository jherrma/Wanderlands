//! The `.wlworld` file: a tar container whose entries are each compressed on
//! their own (`specification/WORLD.md`, Saves; `game-mechanics/SAVING.md`,
//! Save file).
//!
//! The entries, in order:
//! 1. `metadata.json`: the metadata.
//! 2. `chunks/<x>.<z>`: the chunk the player was in, if the save holds it.
//! 3. `chunks/<x>.<z>`: every other chunk, row by row.
//! 4. `creatures`: the creatures of the world, if it holds any.
//! 5. `players/<username>`: every player who has been in the world and is not
//!    the one at this computer.
//! 6. `index.json`: the index, listing every entry before it with its size
//!    and the CRC-32 of its stored bytes.
//!
//! The index comes last because it describes the stored bytes of the
//! entries before it. A reader lists the entries from their headers alone,
//! skipping their data, so one chunk is read without reading the others.
//!
//! Where the file lives is decided by the caller: this module writes to and
//! reads from any stream of bytes.

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::io::{self, Read, Seek, Write};

use bevy::math::IVec2;
use serde::{Deserialize, Serialize};

use super::chunk::{self, ChunkSave};
use super::compress::{MAX_UNPACKED, checksum, compress, decompress};
use super::creatures;
use super::metadata::{BadMetadata, Metadata, WorldSettings};
use super::players::{self, SavedPlayers};
use super::tar;
use super::version::{FormatNotice, SAVE_FORMAT, format_notice, game_version};
use crate::creatures::saved::SavedCreatures;
use crate::player::username::Username;

/// The name of the metadata entry.
pub const METADATA_ENTRY: &str = "metadata.json";
/// The name of the entry of the creatures.
pub const CREATURES_ENTRY: &str = "creatures";
/// The name of the index entry.
pub const INDEX_ENTRY: &str = "index.json";
const CHUNK_PREFIX: &str = "chunks/";
const PLAYER_PREFIX: &str = "players/";

/// The entry name of a chunk.
pub fn chunk_entry(chunk: IVec2) -> String {
    format!("{CHUNK_PREFIX}{}.{}", chunk.x, chunk.y)
}

/// The chunk an entry name stands for, if it names one.
fn chunk_of_entry(name: &str) -> Option<IVec2> {
    let (x, z) = name.strip_prefix(CHUNK_PREFIX)?.split_once('.')?;
    let number = |text: &str| -> Option<i32> {
        let digits = text.strip_prefix('-').unwrap_or(text);
        (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
            .then(|| text.parse().ok())
            .flatten()
    };
    Some(IVec2::new(number(x)?, number(z)?))
}

/// Why a world could not be saved. The stream may hold part of a save; the
/// caller keeps the last good save apart from it.
#[derive(Debug)]
pub enum SaveError {
    /// Writing failed.
    Write(io::Error),
    /// The settings cannot be saved.
    Settings(BadMetadata),
    /// Two chunks were given for the same place.
    SameChunkTwice(IVec2),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::Write(error) => write!(f, "the world could not be written: {error}"),
            SaveError::Settings(error) => write!(f, "{error}"),
            SaveError::SameChunkTwice(chunk) => write!(f, "chunk {chunk} was given twice"),
        }
    }
}

impl std::error::Error for SaveError {}

impl From<io::Error> for SaveError {
    fn from(error: io::Error) -> Self {
        SaveError::Write(error)
    }
}

/// The JSON form of the index.
#[derive(Serialize, Deserialize)]
struct IndexJson {
    entries: Vec<IndexEntryJson>,
}

#[derive(Serialize, Deserialize)]
struct IndexEntryJson {
    name: String,
    size: u64,
    crc32: u32,
}

/// Writes a world: its settings, the given chunks, its creatures and its other
/// players. The save records this game's version as `last_saved_with` and this
/// game's `save_format`.
pub fn write_world(
    out: &mut impl Write,
    settings: &WorldSettings,
    chunks: &[ChunkSave],
    creatures: &SavedCreatures,
    players: &SavedPlayers,
) -> Result<(), SaveError> {
    let metadata = Metadata {
        settings: settings.clone(),
        last_saved_with: game_version(),
        save_format: SAVE_FORMAT,
    };
    let metadata = metadata.to_json().map_err(SaveError::Settings)?;
    let mut by_place: HashMap<IVec2, &ChunkSave> = HashMap::new();
    for chunk in chunks {
        if by_place.insert(chunk.chunk(), chunk).is_some() {
            return Err(SaveError::SameChunkTwice(chunk.chunk()));
        }
    }
    let mut order: Vec<IVec2> = by_place.keys().copied().collect();
    order.sort_by_key(|chunk| (chunk != &settings.player_chunk, chunk.y, chunk.x));

    let mut entries: Vec<(String, Vec<u8>)> =
        vec![(METADATA_ENTRY.to_owned(), compress(&metadata)?)];
    for place in order {
        if let Some(chunk) = by_place.get(&place) {
            entries.push((chunk_entry(place), compress(&chunk::encode(chunk))?));
        }
    }
    if !creatures.is_empty() {
        let creatures = compress(&creatures::encode(creatures))?;
        entries.push((CREATURES_ENTRY.to_owned(), creatures));
    }
    for (name, player) in &players.0 {
        let player = players::encode(player).map_err(|error| SaveError::Write(error.into()))?;
        entries.push((format!("{PLAYER_PREFIX}{name}"), compress(&player)?));
    }
    let index = IndexJson {
        entries: entries
            .iter()
            .map(|(name, data)| IndexEntryJson {
                name: name.clone(),
                size: data.len() as u64,
                crc32: checksum(data),
            })
            .collect(),
    };
    let index = serde_json::to_vec(&index).map_err(|error| SaveError::Write(error.into()))?;
    entries.push((INDEX_ENTRY.to_owned(), compress(&index)?));
    for (name, data) in &entries {
        tar::write_entry(out, name, data)?;
    }
    tar::write_end(out)?;
    out.flush()?;
    Ok(())
}

/// [`write_world`] for a world with no creatures and no other players.
#[cfg(test)]
pub(crate) fn write_land(
    out: &mut impl Write,
    settings: &WorldSettings,
    chunks: &[ChunkSave],
) -> Result<(), SaveError> {
    write_world(
        out,
        settings,
        chunks,
        &SavedCreatures::default(),
        &SavedPlayers::default(),
    )
}

/// Why a save's name could not be changed. The save is left as it was.
#[derive(Debug)]
pub enum RenameError {
    /// Reading or packing the save failed.
    Io(io::Error),
    /// The save could not be opened at all.
    Open(OpenError),
    /// The save is damaged: its container or its index cannot be read
    /// whole. Writing it anew could lose what a later repair might recover.
    Damaged,
    /// The save was written in a newer save format than this game knows.
    NewerFormat,
    /// The metadata with the new name cannot be written.
    Metadata(BadMetadata),
}

impl fmt::Display for RenameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RenameError::Io(error) => write!(f, "the save could not be rewritten: {error}"),
            RenameError::Open(error) => write!(f, "{error}"),
            RenameError::Damaged => write!(f, "the save is damaged and is left as it is"),
            RenameError::NewerFormat => {
                write!(f, "the save was written by a newer version of the game")
            }
            RenameError::Metadata(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for RenameError {}

/// The save `bytes` with the world's name changed to `name`. Only the
/// metadata entry and the index line that describes it change: every other
/// entry is copied as its stored bytes, unread, and the metadata keeps the
/// versions the save was written with. A damaged save, or one of a newer
/// save format, is refused.
pub fn rename_world(bytes: &[u8], name: &str) -> Result<Vec<u8>, RenameError> {
    let mut input = io::Cursor::new(bytes);
    let scan = tar::scan(&mut input).map_err(RenameError::Io)?;
    if !scan.bad_headers.is_empty() || scan.cut_off {
        return Err(RenameError::Damaged);
    }
    let mut index = read_index(&mut input, &scan).ok_or(RenameError::Damaged)?;
    let metadata_entry = scan
        .entries
        .iter()
        .find(|e| e.name == METADATA_ENTRY)
        .ok_or(RenameError::Open(OpenError::NoMetadata))?;
    let stored = tar::read_data(&mut input, metadata_entry).map_err(RenameError::Io)?;
    let unpacked = decompress(&stored);
    if !unpacked.whole {
        return Err(RenameError::Damaged);
    }
    let mut metadata = Metadata::from_json(&unpacked.bytes)
        .map_err(|error| RenameError::Open(OpenError::Metadata(error)))?;
    if format_notice(metadata.save_format, SAVE_FORMAT).is_some() {
        return Err(RenameError::NewerFormat);
    }
    metadata.settings.name = name.to_owned();
    let renamed = metadata.to_json().map_err(RenameError::Metadata)?;
    let renamed = compress(&renamed).map_err(RenameError::Io)?;
    for listed in &mut index.entries {
        if listed.name == METADATA_ENTRY {
            listed.size = renamed.len() as u64;
            listed.crc32 = checksum(&renamed);
        }
    }

    let mut out = Vec::with_capacity(bytes.len());
    let mut metadata_written = false;
    for entry in &scan.entries {
        if entry.name == INDEX_ENTRY {
            continue;
        }
        if entry.name == METADATA_ENTRY {
            // A second metadata entry is never read; it is not kept.
            if !metadata_written {
                tar::write_entry(&mut out, METADATA_ENTRY, &renamed).map_err(RenameError::Io)?;
                metadata_written = true;
            }
            continue;
        }
        let data = tar::read_data(&mut input, entry).map_err(RenameError::Io)?;
        tar::write_entry(&mut out, &entry.name, &data).map_err(RenameError::Io)?;
    }
    let index = serde_json::to_vec(&index).map_err(|error| RenameError::Io(error.into()))?;
    let index = compress(&index).map_err(RenameError::Io)?;
    tar::write_entry(&mut out, INDEX_ENTRY, &index).map_err(RenameError::Io)?;
    tar::write_end(&mut out).map_err(RenameError::Io)?;
    Ok(out)
}

/// A part of a save that was found damaged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Damage {
    /// A block of the container that should have been an entry's header was
    /// not a valid one; the entry it began is lost.
    Container { offset: u64 },
    /// The file ends before its end.
    CutOff,
    /// The index is missing or cannot be read; the entries were found from
    /// their headers alone.
    Index,
    /// The metadata's stored bytes do not match the index, though they still
    /// read as valid metadata.
    Metadata,
    /// A chunk the index lists is not in the file, or cannot be read at all.
    /// It is a placeholder.
    Chunk(IVec2),
    /// A band of 16 levels of a chunk cannot be read. It is a placeholder.
    Band { chunk: IVec2, band: u8 },
    /// The items, furnaces, chests and spreading fluids of a chunk cannot be read.
    ChunkExtras(IVec2),
    /// Some or all of the creatures, or of the list of the land that had its
    /// creatures, cannot be read.
    Creatures,
    /// A player other than the one at this computer cannot be read, comes after
    /// more players than a save may hold, or is in the file twice; the first one
    /// is kept.
    Player(String),
    /// A chunk is in the file twice; the first one is kept.
    DuplicateChunk(IVec2),
}

/// Why a save could not be opened at all.
#[derive(Debug)]
pub enum OpenError {
    /// Reading the stream failed.
    Read(io::Error),
    /// The save holds no metadata entry.
    NoMetadata,
    /// The metadata cannot be read, so the world's seed and settings are
    /// lost.
    Metadata(BadMetadata),
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpenError::Read(error) => write!(f, "the save could not be read: {error}"),
            OpenError::NoMetadata => write!(f, "the save holds no metadata"),
            OpenError::Metadata(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for OpenError {}

/// Where a chunk lies in the file.
#[derive(Debug, Clone)]
struct ChunkEntry {
    /// `None` when the index lists the chunk but the file lost it.
    entry: Option<tar::ScannedEntry>,
}

/// An opened save: its metadata is read and checked, and its chunks are
/// listed; each chunk is read when it is asked for.
#[derive(Debug)]
pub struct OpenedWorld<R> {
    input: R,
    metadata: Metadata,
    chunks: HashMap<IVec2, ChunkEntry>,
    creatures: SavedCreatures,
    players: SavedPlayers,
    damage: Vec<Damage>,
}

/// A chunk read from a save.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedChunk {
    /// The chunk. Damaged bands are placeholders in it.
    pub chunk: ChunkSave,
    /// What was damaged, empty when the chunk read back whole.
    pub damage: Vec<Damage>,
}

/// Opens a save and checks its container, index and metadata. Damaged parts
/// are recovered where possible and listed in [`OpenedWorld::damage`]; the
/// save fails to open only when its metadata is lost.
pub fn open_world<R: Read + Seek>(mut input: R) -> Result<OpenedWorld<R>, OpenError> {
    let scan = tar::scan(&mut input).map_err(OpenError::Read)?;
    let mut damage: Vec<Damage> = scan
        .bad_headers
        .iter()
        .map(|&offset| Damage::Container { offset })
        .collect();
    if scan.cut_off {
        damage.push(Damage::CutOff);
    }

    let index = read_index(&mut input, &scan);
    if index.is_none() {
        damage.push(Damage::Index);
    }
    let listed = |name: &str| -> Option<u32> {
        index
            .as_ref()
            .and_then(|index| index.entries.iter().find(|e| e.name == name))
            .map(|e| e.crc32)
    };

    let metadata_entry = scan
        .entries
        .iter()
        .find(|e| e.name == METADATA_ENTRY)
        .ok_or(OpenError::NoMetadata)?;
    let stored = tar::read_data(&mut input, metadata_entry).map_err(OpenError::Read)?;
    let unpacked = decompress(&stored);
    let metadata = Metadata::from_json(&unpacked.bytes).map_err(OpenError::Metadata)?;
    if listed(METADATA_ENTRY).is_some_and(|crc| crc != checksum(&stored)) {
        damage.push(Damage::Metadata);
    }

    let mut chunks: HashMap<IVec2, ChunkEntry> = HashMap::new();
    for entry in &scan.entries {
        let Some(place) = chunk_of_entry(&entry.name) else {
            continue;
        };
        if chunks.contains_key(&place) {
            damage.push(Damage::DuplicateChunk(place));
            continue;
        }
        chunks.insert(
            place,
            ChunkEntry {
                entry: Some(entry.clone()),
            },
        );
    }
    if let Some(index) = &index {
        for listed in &index.entries {
            if let Some(place) = chunk_of_entry(&listed.name)
                && !chunks.contains_key(&place)
            {
                damage.push(Damage::Chunk(place));
                chunks.insert(place, ChunkEntry { entry: None });
            }
        }
    }

    let entry = scan.entries.iter().find(|e| e.name == CREATURES_ENTRY);
    let (creatures, whole) = match entry.map(|entry| tar::read_data(&mut input, entry)) {
        Some(Ok(stored)) => {
            // Damaged bytes are still unpacked as far as they go: each line's
            // own checksum decides what is kept.
            let unpacked = decompress(&stored);
            let (creatures, whole) = creatures::decode(&unpacked.bytes);
            (creatures, whole && unpacked.whole)
        }
        Some(Err(_)) => (SavedCreatures::default(), false),
        // A save made before creatures were saved lists none.
        None => (SavedCreatures::default(), listed(CREATURES_ENTRY).is_none()),
    };
    if !whole {
        damage.push(Damage::Creatures);
    }

    let (players, lost_players) = read_players(&mut input, &scan, index.as_ref(), MAX_UNPACKED);
    damage.extend(lost_players.into_iter().map(Damage::Player));

    Ok(OpenedWorld {
        input,
        metadata,
        chunks,
        creatures,
        players,
        damage,
    })
}

/// The players who are not at this computer, and the names of those who are
/// lost: the damaged ones, those under a name that is no [`Username::key`] or is
/// there already, and those that come once all unpack to `limit` bytes together.
fn read_players<R: Read + Seek>(
    input: &mut R,
    scan: &tar::Scan,
    index: Option<&IndexJson>,
    limit: u64,
) -> (SavedPlayers, BTreeSet<String>) {
    let mut players = SavedPlayers::default();
    let mut lost = BTreeSet::new();
    let mut left = limit;
    let mut read = |entry| {
        if left == 0 {
            return None;
        }
        let unpacked = decompress(&tar::read_data(input, entry).ok()?);
        left = left.saturating_sub(unpacked.bytes.len() as u64);
        (unpacked.whole && left > 0)
            .then(|| players::decode(&unpacked.bytes))
            .flatten()
    };
    for entry in &scan.entries {
        let Some(name) = entry.name.strip_prefix(PLAYER_PREFIX) else {
            continue;
        };
        let is_key = Username::new(name).is_some_and(|username| username.key() == name);
        if is_key
            && !players.0.contains_key(name)
            && let Some(player) = read(entry)
        {
            players.0.insert(name.to_owned(), player);
        } else {
            lost.insert(name.to_owned());
        }
    }
    let listed = index.iter().flat_map(|index| &index.entries);
    lost.extend(
        listed
            .filter_map(|listed| listed.name.strip_prefix(PLAYER_PREFIX))
            .filter(|name| !players.0.contains_key(*name))
            .map(str::to_owned),
    );
    (players, lost)
}

/// The index, if it is there, whole and readable.
fn read_index<R: Read + Seek>(input: &mut R, scan: &tar::Scan) -> Option<IndexJson> {
    let entry = scan.entries.iter().rev().find(|e| e.name == INDEX_ENTRY)?;
    let stored = tar::read_data(input, entry).ok()?;
    let unpacked = decompress(&stored);
    if !unpacked.whole {
        return None;
    }
    serde_json::from_slice(&unpacked.bytes).ok()
}

impl<R: Read + Seek> OpenedWorld<R> {
    /// The metadata: the world's settings and the two versions.
    pub fn metadata(&self) -> &Metadata {
        &self.metadata
    }

    /// The creatures of the world, those that could be read.
    pub fn creatures(&self) -> &SavedCreatures {
        &self.creatures
    }

    /// The players who are not at this computer, those who could be read.
    pub fn players(&self) -> &SavedPlayers {
        &self.players
    }

    /// What was found damaged when the save was opened.
    pub fn damage(&self) -> &[Damage] {
        &self.damage
    }

    /// The notice for a save whose format is newer than the game's; `None`
    /// when it is the same or older.
    pub fn format_notice(&self) -> Option<FormatNotice> {
        format_notice(self.metadata.save_format, SAVE_FORMAT)
    }

    /// The chunks the save holds: the player's chunk first, then the others
    /// row by row.
    pub fn chunks(&self) -> Vec<IVec2> {
        let player = self.metadata.settings.player_chunk;
        let mut chunks: Vec<IVec2> = self.chunks.keys().copied().collect();
        chunks.sort_by_key(|chunk| (chunk != &player, chunk.y, chunk.x));
        chunks
    }

    /// Reads one chunk and checks it. `None` when the save does not hold
    /// the chunk, so it is made from the seed. A chunk that cannot be read
    /// at all comes back with every band a placeholder.
    pub fn load_chunk(&mut self, place: IVec2) -> Option<LoadedChunk> {
        let listed = self.chunks.get(&place)?;
        let lost = || LoadedChunk {
            chunk: ChunkSave::all_damaged(place),
            damage: vec![Damage::Chunk(place)],
        };
        let Some(entry) = &listed.entry else {
            return Some(lost());
        };
        let Ok(stored) = tar::read_data(&mut self.input, entry) else {
            return Some(lost());
        };
        // Damaged bytes are still unpacked as far as they go: each band's
        // own checksum, and that of the items, decides what is kept.
        let unpacked = decompress(&stored);
        let Some((chunk, found)) = chunk::decode(&unpacked.bytes, place) else {
            return Some(lost());
        };
        let mut damage: Vec<Damage> = found
            .bands
            .iter()
            .map(|&band| Damage::Band { chunk: place, band })
            .collect();
        if found.extras {
            damage.push(Damage::ChunkExtras(place));
        }
        Some(LoadedChunk { chunk, damage })
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use bevy::math::{IVec3, Vec3};

    use super::*;
    use crate::difficulty::Difficulty;
    use crate::items::stack::ItemStack;
    use crate::modes::GameMode;
    use crate::player::spawn::BedSpawn;
    use crate::save::chunk::LocalPlace;
    use crate::save::chunk::tests::sample_chunk;
    use crate::save::creatures::tests::some_creatures;
    use crate::save::metadata::PlayerPlace;
    use crate::save::players::{SavedPlayer, tests::some_player};
    use crate::save::version::Version;
    use crate::worldgen::WorldSeed;

    fn settings() -> WorldSettings {
        WorldSettings {
            name: "Meadow".to_owned(),
            seed: WorldSeed::chosen(0x1234_5678_9abc_def0),
            time_of_day: 13_000,
            difficulty: Difficulty::Easy,
            game_mode: GameMode::Creative,
            player_chunk: IVec2::new(1, -1),
            player: None,
            inventory: None,
            vitals: None,
            packs: None,
        }
    }

    fn chunks() -> Vec<ChunkSave> {
        [IVec2::new(5, 5), IVec2::new(1, -1), IVec2::new(-2, 0)]
            .into_iter()
            .map(sample_chunk)
            .collect()
    }

    fn some_players() -> SavedPlayers {
        let player = |points| some_player(Vec3::new(-41.1, 70.3, 200.5), points);
        SavedPlayers(
            [
                ("anna".to_owned(), player(7)),
                ("ben".to_owned(), player(9)),
            ]
            .into(),
        )
    }

    fn saved() -> Vec<u8> {
        let mut out = Vec::new();
        let written = write_world(
            &mut out,
            &settings(),
            &chunks(),
            &some_creatures(),
            &some_players(),
        );
        assert!(written.is_ok(), "the world is saved: {written:?}");
        out
    }

    #[expect(
        clippy::panic,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn open(bytes: &[u8]) -> OpenedWorld<Cursor<&[u8]>> {
        match open_world(Cursor::new(bytes)) {
            Ok(world) => world,
            Err(error) => panic!("the save opens: {error}"),
        }
    }

    // Acceptance: the chunks, the seed, the name, the time of day, the
    // difficulty and the game mode reload identical.
    #[test]
    fn chunks_and_settings_reload_identical() {
        let bytes = saved();
        let mut world = open(&bytes);
        assert_eq!(world.metadata().settings, settings());
        assert!(world.damage().is_empty(), "{:?}", world.damage());
        for chunk in chunks() {
            let loaded = world.load_chunk(chunk.chunk());
            assert_eq!(
                loaded,
                Some(LoadedChunk {
                    chunk,
                    damage: Vec::new()
                })
            );
        }
        assert_eq!(world.load_chunk(IVec2::new(9, 9)), None, "never saved");
    }

    // Acceptance: items lying in the world and the items in a furnace reload
    // as they were; so do those in a chest (specification/BLOCKS.md, Chest).
    #[test]
    fn items_on_the_ground_in_furnaces_and_in_chests_reload_as_they_were() {
        let bytes = saved();
        let mut world = open(&bytes);
        for chunk in chunks() {
            let loaded = world.load_chunk(chunk.chunk()).map(|l| l.chunk);
            assert_eq!(
                loaded.as_ref().map(|c| &c.ground_items),
                Some(&chunk.ground_items)
            );
            assert_eq!(loaded.as_ref().map(|c| &c.furnaces), Some(&chunk.furnaces));
            assert_eq!(loaded.as_ref().map(|c| &c.chests), Some(&chunk.chests));
        }
    }

    // Acceptance: water still spreading at save goes on spreading after
    // load: the places still to spread, and their waits, reload.
    #[test]
    fn spreading_water_reloads_with_its_wait() {
        let bytes = saved();
        let mut world = open(&bytes);
        for chunk in chunks() {
            let loaded = world.load_chunk(chunk.chunk()).map(|l| l.chunk);
            assert_eq!(
                loaded.as_ref().map(|c| &c.spreading),
                Some(&chunk.spreading)
            );
            assert!(
                !chunk.spreading.is_empty(),
                "the sample has spreading water"
            );
            let place = chunk.spreading[0].place;
            assert_eq!(
                loaded.and_then(|c| c.fluid_level(place)),
                chunk.fluid_level(place),
                "the spreading water keeps its level"
            );
        }
    }

    // Acceptance: every save records last_saved_with (this game's version)
    // and save_format.
    #[test]
    fn every_save_records_both_versions() {
        let bytes = saved();
        let world = open(&bytes);
        assert_eq!(world.metadata().last_saved_with, game_version());
        assert_eq!(world.metadata().save_format, SAVE_FORMAT);
    }

    /// The bytes of a save whose metadata has other versions.
    fn with_versions(last_saved_with: &str, save_format: &str) -> Vec<u8> {
        let metadata = Metadata {
            settings: settings(),
            last_saved_with: last_saved_with.parse().unwrap_or(Version::new(0, 0, 0)),
            save_format: save_format.parse().unwrap_or(Version::new(0, 0, 0)),
        };
        let json = metadata.to_json().unwrap_or_default();
        let mut out = Vec::new();
        let packed = compress(&json).unwrap_or_default();
        assert!(tar::write_entry(&mut out, METADATA_ENTRY, &packed).is_ok());
        assert!(tar::write_end(&mut out).is_ok());
        out
    }

    // Acceptance, with the operator decision on #34: only a save of a newer
    // save_format gives the notice; an older save_format, or another
    // last_saved_with alone, gives none.
    #[test]
    fn only_a_newer_format_gives_a_notice_and_another_game_version_does_not() {
        let other_game = with_versions("99.3.1", &SAVE_FORMAT.to_string());
        assert_eq!(open(&other_game).format_notice(), None);
        let older = with_versions(&game_version().to_string(), "0.1.0");
        assert_eq!(open(&older).format_notice(), None, "an older format");
        let newer_format = Version::new(SAVE_FORMAT.major + 1, 0, 0);
        let newer = with_versions(&game_version().to_string(), &newer_format.to_string());
        let notice = open(&newer).format_notice();
        assert_eq!(notice.map(|n| n.save_format), Some(newer_format));
    }

    // Saving again writes this game's version, whatever wrote the save
    // before.
    #[test]
    fn saving_again_updates_last_saved_with() {
        let old = with_versions("0.0.1", &SAVE_FORMAT.to_string());
        let settings = open(&old).metadata().settings.clone();
        let mut again = Vec::new();
        assert!(write_land(&mut again, &settings, &[]).is_ok());
        assert_eq!(open(&again).metadata().last_saved_with, game_version());
    }

    // The same world saved twice gives the same bytes.
    #[test]
    fn the_same_world_gives_the_same_bytes() {
        assert!(saved() == saved());
    }

    /// Where an entry's stored bytes lie in the file.
    fn data_of(bytes: &[u8], name: &str) -> std::ops::Range<usize> {
        let found = tar::scan(&mut Cursor::new(bytes)).unwrap_or_default();
        found
            .entries
            .iter()
            .find(|e| e.name == name)
            .map_or(0..0, |e| e.offset as usize..(e.offset + e.size) as usize)
    }

    // Acceptance: a damaged chunk is never a crash. The rest of the world
    // opens, and the damaged chunk is reported and a placeholder.
    #[test]
    fn a_damaged_chunk_is_reported_and_a_placeholder() {
        let mut bytes = saved();
        let damaged = IVec2::new(5, 5);
        let range = data_of(&bytes, &chunk_entry(damaged));
        for at in range.clone().step_by(7) {
            bytes[at] ^= 0xa5;
        }
        let mut world = open(&bytes);
        let loaded = world.load_chunk(damaged);
        let damage = loaded
            .as_ref()
            .map(|l| l.damage.clone())
            .unwrap_or_default();
        assert!(!damage.is_empty(), "the damage is reported");
        let place = LocalPlace::new(15, 64, 15);
        let block = loaded.as_ref().and_then(|l| l.chunk.block(place));
        assert!(
            block.is_none() || block == Some("wanderlands:block:stone"),
            "a placeholder or the right block, never a wrong one: {block:?}"
        );
        let whole = world.load_chunk(IVec2::new(1, -1)).map(|l| l.damage);
        assert_eq!(whole, Some(Vec::new()), "the other chunks are whole");
    }

    #[test]
    fn damaged_or_lost_creatures_are_reported_and_the_rest_of_the_world_opens() {
        let whole = saved();
        assert_eq!(open(&whole).creatures(), &some_creatures());
        let data = data_of(&whole, CREATURES_ENTRY);
        let header = data.start - tar::BLOCK as usize;
        for at in data.step_by(11).chain([header]) {
            let mut bytes = whole.clone();
            bytes[at] ^= 0xa5;
            let mut world = open(&bytes);
            assert!(world.damage().contains(&Damage::Creatures), "byte {at}");
            let known = some_creatures().creatures;
            let read = &world.creatures().creatures;
            assert!(read.iter().all(|creature| known.contains(creature)));
            for chunk in chunks() {
                let loaded = world.load_chunk(chunk.chunk());
                assert!(loaded.is_some_and(|loaded| loaded.damage.is_empty()));
            }
        }
    }

    #[test]
    fn a_damaged_or_lost_player_is_reported_and_costs_nobody_else_anything() {
        let whole = saved();
        assert_eq!(open(&whole).players(), &some_players());
        assert_eq!(open(&whole).damage(), []);
        let mut others = some_players();
        others.0.remove("anna");
        let data = data_of(&whole, "players/anna");
        let header = data.start - tar::BLOCK as usize;
        for at in data.step_by(11).chain([header]) {
            let mut bytes = whole.clone();
            bytes[at] ^= 0xa5;
            let world = open(&bytes);
            let lost = Damage::Player("anna".to_owned());
            assert!(world.damage().contains(&lost), "byte {at}");
            assert_eq!(world.players(), &others, "byte {at}");
        }
    }

    fn anna_json() -> String {
        let json = players::encode(&some_players().0["anna"]).unwrap_or_default();
        String::from_utf8(json).unwrap_or_default()
    }

    // AGENTS.md rule 28: many small entries that unpack to much more cannot
    // fill the memory. The limit here is one that two of the three players fit.
    #[test]
    fn players_beyond_what_a_save_may_unpack_to_are_reported_and_left_out() {
        let json = anna_json();
        let packed = compress(json.as_bytes()).unwrap_or_default();
        let mut out = Vec::new();
        for name in ["anna", "ben", "cleo"] {
            assert!(tar::write_entry(&mut out, &format!("players/{name}"), &packed).is_ok());
        }
        assert!(tar::write_end(&mut out).is_ok());
        let mut input = Cursor::new(&out);
        let scan = tar::scan(&mut input).unwrap_or_default();
        let limit = json.len() as u64 * 5 / 2;
        let (players, lost) = read_players(&mut input, &scan, None, limit);
        assert!(players.0.keys().eq(["anna", "ben"]), "{players:?}");
        assert_eq!(lost, ["cleo".to_owned()].into());
    }

    /// The players and the damage of a save that holds these players' entries.
    fn with_players(entries: &[(&str, &str)]) -> (SavedPlayers, Vec<Damage>) {
        let mut out = with_versions("0.1.0", &SAVE_FORMAT.to_string());
        out.truncate(out.len() - 2 * tar::BLOCK as usize);
        for (name, json) in entries {
            let packed = compress(json.as_bytes()).unwrap_or_default();
            assert!(tar::write_entry(&mut out, name, &packed).is_ok());
        }
        assert!(tar::write_end(&mut out).is_ok());
        let world = open(&out);
        let mut damage = world.damage().to_vec();
        damage.retain(|damage| *damage != Damage::Index);
        (world.players().clone(), damage)
    }

    // AGENTS.md rule 28.
    #[test]
    fn an_entry_that_is_no_player_is_reported_and_left_out() {
        let good = some_players().0["anna"].clone();
        let json = anna_json();
        let negative = json.replace("\"hunger\":", "\"hunger\":-");
        for (name, entry) in [
            ("ben", ""),
            ("ben", "[]"),
            ("ben", "{}"),
            ("ben", &negative),
            // Names that are no key, and one that is there already.
            ("", &json),
            ("../ben", &json),
            ("Ben", &json),
            ("anna", &json.replace("-0.25", "0.25")),
        ] {
            let path = format!("players/{name}");
            let (players, damage) = with_players(&[("players/anna", &json), (&path, entry)]);
            assert_eq!(players.0, [("anna".to_owned(), good.clone())].into());
            assert_eq!(
                damage,
                [Damage::Player(name.to_owned())],
                "{name:?} {entry}"
            );
        }
    }

    // As for the player at this computer: one who stands where nobody can
    // starts at the world's start and keeps the rest.
    #[test]
    fn a_player_in_an_impossible_place_keeps_everything_else() {
        let mut expected = some_players().0["anna"].clone();
        let json = anna_json();
        expected.place = None;
        for (from, to) in [
            ("-0.25", "2.5"),
            ("\"feet\":[", "\"feet\":[1e30,0,0],\"was\":["),
        ] {
            let bad = json.replace(from, to);
            assert_ne!(bad, json, "{to} is in it");
            let (players, damage) = with_players(&[("players/anna", &bad)]);
            assert_eq!(players.0.get("anna"), Some(&expected), "{to}");
            assert_eq!(damage, []);
        }
        let nowhere = SavedPlayer {
            place: Some(PlayerPlace {
                feet: Vec3::NAN,
                yaw: 0.0,
                pitch: 0.0,
            }),
            ..expected.clone()
        };
        let bytes = players::encode(&nowhere).unwrap_or_default();
        assert_eq!(players::decode(&bytes), Some(expected), "as it is saved");
    }

    // The metadata of a save as the game wrote it before it saved other players.
    #[test]
    fn a_save_from_before_other_players_opens_with_its_player_and_all_of_theirs() {
        let metadata = r#"{
          "last_saved_with": "0.1.0",
          "save_format": "4.0.0",
          "name": "Old world",
          "seed": 12345,
          "time_of_day": 600,
          "difficulty": "easy",
          "game_mode": "survival",
          "player_chunk": [0, -1],
          "player": { "feet": [8.5, 70.0, -7.5], "yaw": 1.0, "pitch": 0.5 },
          "inventory": {
            "selected": 4,
            "hotbar": [{ "id": "wanderlands:item:dirt", "count": 12 }],
            "grid": []
          },
          "vitals": {
            "health": 13.5, "hunger": 17, "saturation": 3, "exhaustion": 0,
            "work": 0, "starving": 0, "healing": 0, "bed": [3, 70, 5]
          }
        }"#;
        let mut out = Vec::new();
        let packed = compress(metadata.as_bytes()).unwrap_or_default();
        assert!(tar::write_entry(&mut out, METADATA_ENTRY, &packed).is_ok());
        assert!(tar::write_end(&mut out).is_ok());
        let world = open(&out);
        assert_eq!(world.players(), &SavedPlayers::default());
        let settings = &world.metadata().settings;
        let place = PlayerPlace {
            feet: Vec3::new(8.5, 70.0, -7.5),
            yaw: 1.0,
            pitch: 0.5,
        };
        assert_eq!(settings.player, Some(place));
        let inventory = settings.inventory.clone().unwrap_or_default();
        let dirt = ItemStack::new("wanderlands:item:dirt", 12);
        assert_eq!(inventory.hotbar()[0], Some(dirt));
        assert_eq!(inventory.selected(), 4);
        let vitals = settings.vitals.unwrap_or_default();
        assert_eq!((vitals.health.points, vitals.hunger.points), (13.5, 17));
        assert_eq!(vitals.bed, BedSpawn::At(IVec3::new(3, 70, 5)));
    }

    // A damaged index is recovered from the entries' headers.
    #[test]
    fn a_damaged_index_is_recovered() {
        let mut bytes = saved();
        let range = data_of(&bytes, INDEX_ENTRY);
        bytes[range.start + 3] ^= 0xff;
        let mut world = open(&bytes);
        assert!(world.damage().contains(&Damage::Index));
        assert_eq!(world.chunks().len(), 3, "every chunk is still found");
        let loaded = world.load_chunk(IVec2::new(5, 5)).map(|l| l.chunk);
        assert_eq!(loaded, Some(sample_chunk(IVec2::new(5, 5))));
    }

    // A damaged chunk header loses that chunk only; the index still lists
    // it, so it is reported and a placeholder.
    #[test]
    fn a_damaged_chunk_header_loses_only_that_chunk() {
        let mut bytes = saved();
        let lost = IVec2::new(-2, 0);
        let header = data_of(&bytes, &chunk_entry(lost)).start - tar::BLOCK as usize;
        bytes[header] ^= 0xff;
        let mut world = open(&bytes);
        assert!(
            world.damage().contains(&Damage::Chunk(lost)),
            "{:?}",
            world.damage()
        );
        let loaded = world.load_chunk(lost);
        assert_eq!(loaded.map(|l| l.chunk), Some(ChunkSave::all_damaged(lost)));
        assert!(
            world
                .load_chunk(IVec2::new(5, 5))
                .is_some_and(|l| l.damage.is_empty())
        );
    }

    // Malformed input: no bytes, garbage, a cut-off save or a lost metadata
    // entry is an error or a recovered save, never a crash.
    #[test]
    fn malformed_saves_never_crash() {
        let bytes = saved();
        assert!(open_world(Cursor::new(&b""[..])).is_err());
        assert!(open_world(Cursor::new(&[0x5au8; 4096][..])).is_err());
        for cut in (0..bytes.len()).step_by(97) {
            if let Ok(mut world) = open_world(Cursor::new(&bytes[..cut])) {
                for chunk in world.chunks() {
                    let _ = world.load_chunk(chunk);
                }
            }
        }
        let mut metadata_gone = bytes.clone();
        let range = data_of(&bytes, METADATA_ENTRY);
        metadata_gone[range.start] ^= 0xff;
        assert!(
            open_world(Cursor::new(&metadata_gone[..])).is_err(),
            "the seed is lost"
        );
    }

    // A save may not name one chunk twice, and the time of day must be a
    // tick of the day.
    #[test]
    fn invalid_worlds_are_not_saved() {
        let mut out = Vec::new();
        let twice = [sample_chunk(IVec2::ZERO), sample_chunk(IVec2::ZERO)];
        assert!(matches!(
            write_land(&mut out, &settings(), &twice),
            Err(SaveError::SameChunkTwice(_))
        ));
        let mut late = settings();
        late.time_of_day = 24_000;
        assert!(matches!(
            write_land(&mut out, &late, &[]),
            Err(SaveError::Settings(_))
        ));
    }

    #[test]
    fn chunk_entry_names_read_back() {
        for chunk in [
            IVec2::ZERO,
            IVec2::new(-1, 7),
            IVec2::new(i32::MIN, i32::MAX),
        ] {
            assert_eq!(chunk_of_entry(&chunk_entry(chunk)), Some(chunk));
        }
        for bad in [
            "chunks/",
            "chunks/1",
            "chunks/1.x",
            "chunks/+1.2",
            "other/1.2",
            "chunks/1.2.3",
        ] {
            assert_eq!(chunk_of_entry(bad), None, "{bad}");
        }
    }
}

//! One chunk of a save: its blocks, the levels of its fluids, the items
//! lying in it, its furnaces and chests, the fluids still spreading in it and the tilled
//! dirt turning wet or dry in it (`specification/WORLD.md`, Saves;
//! `specification/FLUIDS.md`, Water and the world).
//!
//! A chunk is 16 by 16 columns (`game-mechanics/WORLD.md`, Chunks). Its
//! height is kept in bands of 16 levels. Each band names its blocks by full
//! id in a palette of its own and carries a CRC-32 of its own, so one damaged
//! band costs only that band. A band of air only is left out. Each palette
//! entry is an id with the block's states (`game-mechanics/BLOCKS.md`, Blocks:
//! ids and states), so blocks of one id with different states are different
//! entries.
//!
//! The stored form, before compression, little endian:
//!
//! ```text
//! "WLCS", chunk x (i32), chunk z (i32), band count (u8)
//! per band:  band number (u8), length (u32), band bytes, CRC-32 of them (u32)
//! band bytes: palette length (u16), per entry: id length (u8), id bytes,
//!             state count (u8), per state in the order of the names: name
//!             length (u8), name bytes, value length (u8), value bytes; the
//!             palette index of each of the 4096 places, x fastest, then
//!             z, then level: none for a palette of one id, one byte for up
//!             to 256 ids, two bytes beyond; fluid count (u16), per fluid:
//!             place (u16) and level (u8)
//! extras:    length (u32), JSON bytes, CRC-32 of them (u32)
//! ```
//!
//! A chunk that starts with "WLCK" is of the earlier layout, written before
//! block states were saved: the same, but with no state count and no states
//! in its palette entries. It is still read, with no states on any block.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use bevy::math::{IVec2, IVec3, Vec3};
use serde::{Deserialize, Serialize};

use crate::blocks::breaking::{LAVA_ID, WATER_ID};
use crate::blocks::kinds::air::AIR_ID;
use crate::blocks::kinds::chest::Chest;
use crate::blocks::kinds::furnace::{Furnace, FurnaceSlots};
use crate::blocks::soil_water::{DISTANCES, SoilWait};
use crate::blocks::state::{BlockStates, MAX_STATES, NO_STATES, is_valid_state_part};
use crate::ids::{current_block_id, is_earlier_form_id, is_valid_id};
use crate::inventory::spread;
use crate::items::stack::ItemStack;
use crate::world::block_world::{CHUNK_WIDTH, HIGHEST_LEVEL, LOWEST_LEVEL};

use super::compress::checksum;
use super::stack::StackJson;

/// Levels in one band.
pub const BAND_HEIGHT: i32 = 16;
/// Bands in one chunk, from the lowest level to the highest.
pub const BANDS: u8 = ((HIGHEST_LEVEL - LOWEST_LEVEL + 1) / BAND_HEIGHT) as u8;
/// Places in one band.
pub const BAND_PLACES: usize = (CHUNK_WIDTH * CHUNK_WIDTH * BAND_HEIGHT) as usize;
/// The highest fluid level: water that falls straight down
/// (`game-mechanics/FLUIDS.md`, Water).
pub const HIGHEST_FLUID_LEVEL: u8 = 8;

/// The mark of a chunk whose palette entries carry block states.
const MAGIC: &[u8; 4] = b"WLCS";
/// The mark of a chunk of the earlier layout, written before block states
/// were saved: its palette entries are ids only, and every block reads back
/// with no states. A newer game always opens an older save
/// (`specification/WORLD.md`, Saves).
const MAGIC_WITHOUT_STATES: &[u8; 4] = b"WLCK";

/// Ids that saves written before water and lava carried their fluid ids
/// hold, each with the id that took its place (`game-mechanics/BLOCKS.md`,
/// Ids). A band read from a save names these kinds by their current ids.
const EARLIER_IDS: [(&str, &str); 2] = [
    ("wanderlands:water", WATER_ID),
    ("wanderlands:lava", LAVA_ID),
];

/// The current id of `id`: the id that took its place, the block or fluid an id of the earlier
/// form `namespace:name` names (`game-mechanics/BLOCKS.md`, Ids), or `id` itself.
fn current_id(id: &str) -> String {
    match EARLIER_IDS.iter().find(|(earlier, _)| *earlier == id) {
        Some((_, current)) => (*current).to_owned(),
        None => current_block_id(id).unwrap_or_else(|| id.to_owned()),
    }
}

/// A place inside a chunk: x and z from 0 to 15, and the level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LocalPlace {
    pub x: u8,
    pub y: u16,
    pub z: u8,
}

impl LocalPlace {
    pub const fn new(x: u8, y: u16, z: u8) -> Self {
        LocalPlace { x, y, z }
    }

    /// Whether the place lies inside a chunk and the world height.
    pub fn is_inside(self) -> bool {
        i32::from(self.x) < CHUNK_WIDTH
            && i32::from(self.z) < CHUNK_WIDTH
            && (LOWEST_LEVEL..=HIGHEST_LEVEL).contains(&i32::from(self.y))
    }

    /// The place in the world, in the chunk whose north-west column is
    /// `corner`.
    pub fn in_world(self, corner: IVec2) -> IVec3 {
        IVec3::new(
            corner.x + i32::from(self.x),
            i32::from(self.y),
            corner.y + i32::from(self.z),
        )
    }

    /// The band that holds the place and its index inside the band.
    fn band_and_index(self) -> Option<(u8, usize)> {
        if !self.is_inside() {
            return None;
        }
        let level = i32::from(self.y) - LOWEST_LEVEL;
        let band = u8::try_from(level / BAND_HEIGHT).ok()?;
        let y = (level % BAND_HEIGHT) as usize;
        let width = CHUNK_WIDTH as usize;
        Some((
            band,
            y * width * width + usize::from(self.z) * width + usize::from(self.x),
        ))
    }
}

/// Why a chunk could not be changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChunkError {
    /// The place is not inside the chunk.
    Outside(LocalPlace),
    /// The id breaks the id rules (`game-mechanics/BLOCKS.md`, Ids).
    InvalidId(String),
    /// The band of the place was damaged in the save and holds no blocks.
    Damaged(u8),
    /// A fluid level above the highest one.
    FluidLevel(u8),
}

impl fmt::Display for ChunkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChunkError::Outside(place) => write!(f, "{place:?} is not inside a chunk"),
            ChunkError::InvalidId(id) => write!(f, "{id:?} is not a valid block id"),
            ChunkError::Damaged(band) => write!(f, "band {band} was damaged in the save"),
            ChunkError::FluidLevel(level) => write!(f, "fluid level {level} is too high"),
        }
    }
}

/// One block as a band's palette names it: its full id and its states.
type Entry = (String, BlockStates);

/// The blocks and fluid levels of one band.
#[derive(Debug, Clone)]
struct Band {
    /// The blocks the band uses, in the order they first appeared.
    palette: Vec<Entry>,
    /// The palette index of each place.
    indices: Box<[u16]>,
    /// The fluid level of each place that holds a fluid.
    fluids: BTreeMap<u16, u8>,
}

impl Band {
    fn air() -> Self {
        Band {
            palette: vec![(AIR_ID.to_owned(), BlockStates::new())],
            indices: vec![0; BAND_PLACES].into_boxed_slice(),
            fluids: BTreeMap::new(),
        }
    }

    /// The id and the states of the block at a place.
    fn entry(&self, index: usize) -> (&str, &BlockStates) {
        self.indices
            .get(index)
            .and_then(|&i| self.palette.get(usize::from(i)))
            .map_or((AIR_ID, &NO_STATES), |(id, states)| (id.as_str(), states))
    }

    fn id(&self, index: usize) -> &str {
        self.entry(index).0
    }

    fn set(&mut self, index: usize, id: &str, states: &BlockStates) {
        let known = |entry: &Entry| entry.0 == id && entry.1 == *states;
        if self.palette.len() > BAND_PLACES && !self.palette.iter().any(known) {
            self.compact();
        }
        let slot = match self.palette.iter().position(known) {
            Some(slot) => slot,
            None => {
                self.palette.push((id.to_owned(), states.clone()));
                self.palette.len() - 1
            }
        };
        if let (Some(place), Ok(slot)) = (self.indices.get_mut(index), u16::try_from(slot)) {
            *place = slot;
        }
    }

    /// Drops the entries no place uses any more. A band has at most one
    /// entry per place, so afterwards a new entry always fits.
    fn compact(&mut self) {
        let mut palette: Vec<Entry> = Vec::new();
        let mut indices = vec![0u16; BAND_PLACES];
        for (i, slot) in indices.iter_mut().enumerate() {
            let (id, states) = self.entry(i);
            let at = match palette
                .iter()
                .position(|known| known.0 == id && known.1 == *states)
            {
                Some(at) => at,
                None => {
                    palette.push((id.to_owned(), states.clone()));
                    palette.len() - 1
                }
            };
            *slot = at as u16;
        }
        self.palette = palette;
        self.indices = indices.into_boxed_slice();
    }

    fn is_air(&self) -> bool {
        if !self.fluids.is_empty() {
            return false;
        }
        // Each palette entry's id is compared once, not once per place.
        let air: Vec<bool> = self.palette.iter().map(|(id, _)| id == AIR_ID).collect();
        // An index that names no entry reads as air ([`Band::entry`]).
        self.indices
            .iter()
            .all(|&i| air.get(usize::from(i)).copied().unwrap_or(true))
    }

    /// The same blocks, states and fluids, place by place.
    fn same_as(&self, other: &Band) -> bool {
        self.fluids == other.fluids && (0..BAND_PLACES).all(|i| self.entry(i) == other.entry(i))
    }
}

/// A band as a chunk holds it.
#[derive(Debug, Clone)]
enum BandSlot {
    Blocks(Band),
    /// The band was damaged in the save; what it held is lost.
    Damaged,
}

/// One band of a saved chunk, read whole ([`ChunkSave::band_blocks`]).
#[derive(Debug, Clone, Copy)]
pub enum BandBlocks<'a> {
    /// No place of the band was set: air only, with no fluid level.
    Air,
    /// The blocks the band uses, as ids with their states (air has none),
    /// the palette index of each of its [`BAND_PLACES`] places, level by
    /// level, row by row, and the fluid level of each place that holds one,
    /// by the same index.
    Blocks {
        palette: &'a [(String, BlockStates)],
        indices: &'a [u16],
        fluids: &'a BTreeMap<u16, u8>,
    },
    /// The band was damaged in the save; what it held is lost.
    Damaged,
}

/// An item lying in the world.
#[derive(Debug, Clone, PartialEq)]
pub struct GroundItem {
    pub stack: ItemStack,
    /// Where it lies, in blocks.
    pub position: Vec3,
    /// How fast it moves, in blocks per tick.
    pub velocity: Vec3,
    /// How many ticks it has lain while its chunk was loaded
    /// (`game-mechanics/MISC.md`, Items on the ground).
    pub ticks_lying: u32,
}

/// A furnace and its place in the chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedFurnace {
    pub place: LocalPlace,
    pub furnace: Furnace,
}

/// What a chest holds and its place in the chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedChest {
    pub place: LocalPlace,
    pub chest: Chest,
}

/// A place whose fluid is still spreading: it spreads on once its wait is
/// over (`specification/FLUIDS.md`, Water and the world).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpreadingFluid {
    pub place: LocalPlace,
    /// Ticks left until the fluid spreads from this place. The wait counts
    /// only while the chunk is loaded, so it is kept as ticks left.
    pub ticks_left: u32,
}

/// A tilled dirt on its way to turning wet or dry
/// (`game-mechanics/CROPS.md`, Crops). Its waits count only while its chunk
/// is loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlacedSoil {
    pub place: LocalPlace,
    pub wait: SoilWait,
}

/// One chunk as a save holds it.
#[derive(Debug, Clone)]
pub struct ChunkSave {
    chunk: IVec2,
    bands: BTreeMap<u8, BandSlot>,
    pub ground_items: Vec<GroundItem>,
    pub furnaces: Vec<PlacedFurnace>,
    pub chests: Vec<PlacedChest>,
    pub spreading: Vec<SpreadingFluid>,
    pub soils: Vec<PlacedSoil>,
}

/// Two chunks are equal when every place holds the same block and fluid
/// level and the rest is the same, however their palettes are ordered.
impl PartialEq for ChunkSave {
    fn eq(&self, other: &Self) -> bool {
        self.chunk == other.chunk
            && self.ground_items == other.ground_items
            && self.furnaces == other.furnaces
            && self.chests == other.chests
            && self.spreading == other.spreading
            && self.soils == other.soils
            && (0..BANDS).all(
                |band| match (self.bands.get(&band), other.bands.get(&band)) {
                    (None, None) => true,
                    (Some(BandSlot::Damaged), Some(BandSlot::Damaged)) => true,
                    (Some(BandSlot::Blocks(a)), Some(BandSlot::Blocks(b))) => a.same_as(b),
                    (Some(BandSlot::Blocks(a)), None) | (None, Some(BandSlot::Blocks(a))) => {
                        a.is_air()
                    }
                    _ => false,
                },
            )
    }
}

impl ChunkSave {
    /// A chunk of air only, with nothing in it.
    pub fn new(chunk: IVec2) -> Self {
        ChunkSave {
            chunk,
            bands: BTreeMap::new(),
            ground_items: Vec::new(),
            furnaces: Vec::new(),
            chests: Vec::new(),
            spreading: Vec::new(),
            soils: Vec::new(),
        }
    }

    /// Which chunk this is, counted in chunks.
    pub fn chunk(&self) -> IVec2 {
        self.chunk
    }

    /// The full id of the block at a place: air where nothing was set, and
    /// `None` outside the chunk or in a band that was damaged in the save.
    pub fn block(&self, place: LocalPlace) -> Option<&str> {
        let (band, index) = place.band_and_index()?;
        match self.bands.get(&band) {
            None => Some(AIR_ID),
            Some(BandSlot::Blocks(blocks)) => Some(blocks.id(index)),
            Some(BandSlot::Damaged) => None,
        }
    }

    /// Puts the block with full id `id` and no states at a place.
    pub fn set_block(&mut self, place: LocalPlace, id: &str) -> Result<(), ChunkError> {
        self.set_block_with_states(place, id, &NO_STATES)
    }

    /// The states of the block at a place: none where nothing was set, and
    /// `None` outside the chunk or in a band that was damaged in the save.
    pub fn block_states(&self, place: LocalPlace) -> Option<&BlockStates> {
        let (band, index) = place.band_and_index()?;
        match self.bands.get(&band) {
            None => Some(&NO_STATES),
            Some(BandSlot::Blocks(blocks)) => Some(blocks.entry(index).1),
            Some(BandSlot::Damaged) => None,
        }
    }

    /// Puts the block with full id `id` and the states `states` at a place.
    pub fn set_block_with_states(
        &mut self,
        place: LocalPlace,
        id: &str,
        states: &BlockStates,
    ) -> Result<(), ChunkError> {
        if !is_valid_id(id) {
            return Err(ChunkError::InvalidId(id.to_owned()));
        }
        // Air has no states.
        let states = if id == AIR_ID { &NO_STATES } else { states };
        let index = self.writable(place)?;
        if let Some((band, _)) = place.band_and_index()
            && let Some(BandSlot::Blocks(blocks)) = self.bands.get_mut(&band)
        {
            blocks.set(index, id, states);
        }
        Ok(())
    }

    /// The fluid level at a place, if it holds a fluid.
    pub fn fluid_level(&self, place: LocalPlace) -> Option<u8> {
        let (band, index) = place.band_and_index()?;
        match self.bands.get(&band) {
            Some(BandSlot::Blocks(blocks)) => blocks.fluids.get(&(index as u16)).copied(),
            _ => None,
        }
    }

    /// Sets the fluid level at a place, or clears it with `None`.
    pub fn set_fluid_level(
        &mut self,
        place: LocalPlace,
        level: Option<u8>,
    ) -> Result<(), ChunkError> {
        if let Some(level) = level
            && level > HIGHEST_FLUID_LEVEL
        {
            return Err(ChunkError::FluidLevel(level));
        }
        let index = self.writable(place)? as u16;
        if let Some((band, _)) = place.band_and_index()
            && let Some(BandSlot::Blocks(blocks)) = self.bands.get_mut(&band)
        {
            match level {
                Some(level) => blocks.fluids.insert(index, level),
                None => blocks.fluids.remove(&index),
            };
        }
        Ok(())
    }

    /// Puts a whole band at once, replacing what it held: its blocks as a
    /// palette of ids with their states and the palette index of each of
    /// its [`BAND_PLACES`] places (level by level, row by row, as
    /// [`LocalPlace`] orders them), and the fluid level of each place that
    /// holds one, by the same index. Quicker than setting the band place by
    /// place, and the same afterwards. Refused, leaving the chunk as it was,
    /// when the band is not part of a chunk or was damaged in the save, an
    /// index has no palette entry, an id is not valid or a level is above
    /// the highest.
    pub fn put_band(
        &mut self,
        band: u8,
        mut palette: Vec<(String, BlockStates)>,
        indices: Box<[u16]>,
        fluids: BTreeMap<u16, u8>,
    ) -> Result<(), ChunkError> {
        let outside = ChunkError::Outside(LocalPlace::new(0, u16::from(band) * 16, 0));
        if band >= BANDS || indices.len() != BAND_PLACES {
            return Err(outside);
        }
        if let Some(BandSlot::Damaged) = self.bands.get(&band) {
            return Err(ChunkError::Damaged(band));
        }
        if indices.iter().any(|&i| usize::from(i) >= palette.len())
            || fluids
                .keys()
                .any(|&place| usize::from(place) >= BAND_PLACES)
        {
            return Err(outside);
        }
        if let Some((id, _)) = palette.iter().find(|(id, _)| !is_valid_id(id)) {
            return Err(ChunkError::InvalidId(id.clone()));
        }
        if let Some(&level) = fluids.values().find(|&&level| level > HIGHEST_FLUID_LEVEL) {
            return Err(ChunkError::FluidLevel(level));
        }
        for (id, states) in &mut palette {
            // Air has no states.
            if id == AIR_ID {
                *states = BlockStates::new();
            }
        }
        self.bands.insert(
            band,
            BandSlot::Blocks(Band {
                palette,
                indices,
                fluids,
            }),
        );
        Ok(())
    }

    /// One band as the save holds it, read whole: for putting a chunk back
    /// band by band instead of place by place (issue #500). A band number
    /// beyond the chunk reads as air.
    pub fn band_blocks(&self, band: u8) -> BandBlocks<'_> {
        match self.bands.get(&band) {
            None => BandBlocks::Air,
            Some(BandSlot::Damaged) => BandBlocks::Damaged,
            Some(BandSlot::Blocks(blocks)) => BandBlocks::Blocks {
                palette: &blocks.palette,
                indices: &blocks.indices,
                fluids: &blocks.fluids,
            },
        }
    }

    /// The bands that were damaged in the save, from the lowest.
    pub fn damaged_bands(&self) -> impl Iterator<Item = u8> + '_ {
        self.bands
            .iter()
            .filter(|(_, slot)| matches!(slot, BandSlot::Damaged))
            .map(|(&band, _)| band)
    }

    /// Makes the band of a place ready for writing and gives the place's
    /// index in it.
    fn writable(&mut self, place: LocalPlace) -> Result<usize, ChunkError> {
        let (band, index) = place.band_and_index().ok_or(ChunkError::Outside(place))?;
        match self
            .bands
            .entry(band)
            .or_insert_with(|| BandSlot::Blocks(Band::air()))
        {
            BandSlot::Blocks(_) => Ok(index),
            BandSlot::Damaged => Err(ChunkError::Damaged(band)),
        }
    }

    /// A chunk whose every band is damaged: what a chunk that cannot be read
    /// at all becomes.
    pub fn all_damaged(chunk: IVec2) -> Self {
        let mut save = ChunkSave::new(chunk);
        for band in 0..BANDS {
            save.bands.insert(band, BandSlot::Damaged);
        }
        save
    }
}

/// What reading a chunk found damaged. Damaged bands are also marked in the
/// chunk itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChunkDamage {
    /// The bands that could not be read.
    pub bands: Vec<u8>,
    /// Whether the items, furnaces, chests and spreading fluids could not be read.
    pub extras: bool,
}

impl ChunkDamage {
    pub fn is_empty(&self) -> bool {
        self.bands.is_empty() && !self.extras
    }
}

/// The stored bytes of a chunk, before compression. Bands of air only are
/// left out.
pub fn encode(chunk: &ChunkSave) -> Vec<u8> {
    encode_layout(chunk, true)
}

/// The stored bytes of a chunk in the layout with states, or in the earlier
/// layout without them, which only tests write.
fn encode_layout(chunk: &ChunkSave, with_states: bool) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(if with_states {
        MAGIC
    } else {
        MAGIC_WITHOUT_STATES
    });
    out.extend_from_slice(&chunk.chunk.x.to_le_bytes());
    out.extend_from_slice(&chunk.chunk.y.to_le_bytes());
    let bands: Vec<(u8, Vec<u8>)> = chunk
        .bands
        .iter()
        .filter_map(|(&number, slot)| match slot {
            BandSlot::Blocks(band) if !band.is_air() => {
                Some((number, encode_band_layout(band, with_states)))
            }
            // A damaged band has nothing left to keep: it is written as air.
            _ => None,
        })
        .collect();
    out.push(bands.len() as u8);
    for (number, bytes) in bands {
        out.push(number);
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&bytes);
        out.extend_from_slice(&checksum(&bytes).to_le_bytes());
    }
    let extras = encode_extras(chunk);
    out.extend_from_slice(&(extras.len() as u32).to_le_bytes());
    out.extend_from_slice(&extras);
    out.extend_from_slice(&checksum(&extras).to_le_bytes());
    out
}

#[cfg(test)]
fn encode_band(band: &Band) -> Vec<u8> {
    encode_band_layout(band, true)
}

fn encode_band_layout(band: &Band, with_states: bool) -> Vec<u8> {
    // The palette is made anew: only entries in use, in the order of the
    // places. Each entry is looked up by its id and states only at the first
    // place that uses it; `known` then gives its slot for every other place.
    let mut palette: Vec<(&str, &BlockStates)> = Vec::new();
    let mut slots: HashMap<(&str, &BlockStates), u16> = HashMap::new();
    let mut known: Vec<Option<u16>> = vec![None; band.palette.len()];
    let indices: Vec<u16> = band
        .indices
        .iter()
        .enumerate()
        .map(|(place, &old)| {
            let old = usize::from(old);
            if let Some(slot) = known.get(old).copied().flatten() {
                return slot;
            }
            let entry = band.entry(place);
            // Two entries of the band's palette may name the same block, so
            // the id and states decide the slot, not the entry's number.
            let slot = *slots.entry(entry).or_insert_with(|| {
                palette.push(entry);
                (palette.len() - 1) as u16
            });
            if let Some(known) = known.get_mut(old) {
                *known = Some(slot);
            }
            slot
        })
        .collect();
    let mut out = Vec::new();
    out.extend_from_slice(&(palette.len() as u16).to_le_bytes());
    for (id, states) in &palette {
        // An id has no upper limit on its length (`game-mechanics/BLOCKS.md`,
        // Ids), so its length is stored in as many bytes as it needs. State
        // names and values are at most 64 bytes, and a block has at most
        // `MAX_STATES` states, so each of their lengths fits in one byte.
        push_length(&mut out, id.len());
        out.extend_from_slice(id.as_bytes());
        if !with_states {
            continue;
        }
        out.push(states.len() as u8);
        for (name, value) in states.iter() {
            out.push(name.len() as u8);
            out.extend_from_slice(name.as_bytes());
            out.push(value.len() as u8);
            out.extend_from_slice(value.as_bytes());
        }
    }
    match palette.len() {
        1 => {}
        2..=256 => out.extend(indices.iter().map(|&i| i as u8)),
        _ => indices
            .iter()
            .for_each(|i| out.extend_from_slice(&i.to_le_bytes())),
    }
    out.extend_from_slice(&(band.fluids.len() as u16).to_le_bytes());
    for (&place, &level) in &band.fluids {
        out.extend_from_slice(&place.to_le_bytes());
        out.push(level);
    }
    out
}

/// The JSON form of a chunk's items, furnaces, chests, spreading fluids and
/// tilled dirt turning wet or dry.
#[derive(Serialize, Deserialize, Default)]
struct Extras {
    ground_items: Vec<GroundItemJson>,
    furnaces: Vec<FurnaceJson>,
    spreading: Vec<SpreadingJson>,
    /// None in a save made before tilled dirt turned wet and dry gradually;
    /// an older game leaves it out.
    #[serde(default)]
    soils: Vec<SoilJson>,
    /// None in a save made before there were chests; an older game leaves it
    /// out.
    #[serde(default)]
    chests: Vec<ChestJson>,
}

/// Positions and speeds are kept as the bits of their numbers, so they read
/// back exactly.
#[derive(Serialize, Deserialize)]
struct GroundItemJson {
    item: StackJson,
    position: [u32; 3],
    velocity: [u32; 3],
    ticks_lying: u32,
}

#[derive(Serialize, Deserialize)]
struct FurnaceJson {
    place: LocalPlace,
    input: Option<StackJson>,
    fuel: Option<StackJson>,
    output: Option<StackJson>,
    /// Whether it burns; written for older games, which read only this.
    /// The burn time and the progress below say it in full.
    #[serde(default)]
    burning: bool,
    #[serde(default)]
    burn_left: u32,
    #[serde(default)]
    progress: u32,
}

/// A chest's slots, every one of them, in slot order.
#[derive(Serialize, Deserialize)]
struct ChestJson {
    place: LocalPlace,
    slots: Vec<Option<StackJson>>,
}

#[derive(Serialize, Deserialize)]
struct SpreadingJson {
    place: LocalPlace,
    ticks_left: u32,
}

/// The numbers of a [`SoilWait`], under the same names.
#[derive(Serialize, Deserialize)]
struct SoilJson {
    place: LocalPlace,
    coming: [u16; DISTANCES],
    last: u8,
    gone: u16,
    /// Not in older saves; an older game leaves it out.
    #[serde(default)]
    beside: Option<u16>,
}

fn bits(v: Vec3) -> [u32; 3] {
    [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()]
}

fn encode_extras(chunk: &ChunkSave) -> Vec<u8> {
    let extras = Extras {
        ground_items: chunk
            .ground_items
            .iter()
            .map(|item| GroundItemJson {
                item: StackJson::of(&item.stack),
                position: bits(item.position),
                velocity: bits(item.velocity),
                ticks_lying: item.ticks_lying,
            })
            .collect(),
        furnaces: chunk
            .furnaces
            .iter()
            .map(|f| FurnaceJson {
                place: f.place,
                input: f.furnace.slots.input.as_ref().map(StackJson::of),
                fuel: f.furnace.slots.fuel.as_ref().map(StackJson::of),
                output: f.furnace.slots.output.as_ref().map(StackJson::of),
                burning: f.furnace.burning(),
                burn_left: f.furnace.burn_left,
                progress: f.furnace.progress,
            })
            .collect(),
        spreading: chunk
            .spreading
            .iter()
            .map(|s| SpreadingJson {
                place: s.place,
                ticks_left: s.ticks_left,
            })
            .collect(),
        soils: chunk
            .soils
            .iter()
            .map(|s| SoilJson {
                place: s.place,
                coming: s.wait.coming,
                last: s.wait.last,
                gone: s.wait.gone,
                beside: s.wait.beside,
            })
            .collect(),
        chests: chunk
            .chests
            .iter()
            .map(|c| ChestJson {
                place: c.place,
                slots: c
                    .chest
                    .slots
                    .iter()
                    .map(|slot| slot.as_ref().map(StackJson::of))
                    .collect(),
            })
            .collect(),
    };
    // Plain structs of numbers, strings and lists always serialise.
    serde_json::to_vec(&extras).unwrap_or_default()
}

/// Writes `length` seven bits to a byte, lowest first, with the high bit set
/// on every byte but the last. A length below 128 is one byte, the same byte
/// that saves of `save_format` 3.0.0 and before wrote for every id.
fn push_length(out: &mut Vec<u8>, mut length: usize) {
    while length >= 0x80 {
        out.push((length & 0x7f) as u8 | 0x80);
        length >>= 7;
    }
    out.push(length as u8);
}

/// Reads stored bytes little by little, never past their end.
struct Bytes<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Bytes<'a> {
    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(len)?;
        let part = self.data.get(self.at..end)?;
        self.at = end;
        Some(part)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }

    /// A length written by [`push_length`]. `None` when it is cut off or
    /// does not fit in a `usize`.
    fn length(&mut self) -> Option<usize> {
        let mut length: usize = 0;
        let mut shift: u32 = 0;
        loop {
            let byte = self.u8()?;
            let part = usize::from(byte & 0x7f);
            if shift >= usize::BITS || (part << shift) >> shift != part {
                return None;
            }
            length |= part << shift;
            if byte & 0x80 == 0 {
                return Some(length);
            }
            shift += 7;
        }
    }

    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn i32(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn is_done(&self) -> bool {
        self.at == self.data.len()
    }
}

/// Reads a chunk's stored bytes. Each band whose bytes are cut off, whose
/// checksum does not match or which breaks the layout becomes a damaged
/// band; bands that cannot even be found are damaged too. Damaged extras
/// leave the chunk without items, furnaces, chests, spreading fluids or tilled dirt
/// turning wet or dry. `None` when
/// the bytes are not a chunk or are of another chunk than `expected`.
pub fn decode(bytes: &[u8], expected: IVec2) -> Option<(ChunkSave, ChunkDamage)> {
    let mut input = Bytes { data: bytes, at: 0 };
    let with_states = match input.take(4)? {
        magic if magic == MAGIC => true,
        magic if magic == MAGIC_WITHOUT_STATES => false,
        _ => return None,
    };
    let chunk = IVec2::new(input.i32()?, input.i32()?);
    if chunk != expected {
        return None;
    }
    let mut save = ChunkSave::new(chunk);
    let mut damage = ChunkDamage::default();
    let mut lost_track = false;
    match input.u8() {
        Some(count) => {
            for _ in 0..count {
                let Some((number, band)) = read_band(&mut input, with_states) else {
                    lost_track = true;
                    break;
                };
                match band {
                    Some(band) if number < BANDS && !save.bands.contains_key(&number) => {
                        save.bands.insert(number, BandSlot::Blocks(band));
                    }
                    _ if number < BANDS => {
                        save.bands.insert(number, BandSlot::Damaged);
                    }
                    // A band beyond the world height is not part of the chunk.
                    _ => {}
                }
            }
        }
        None => lost_track = true,
    }
    if lost_track {
        // Where the bands stop being readable, the bands not yet read cannot
        // be told from bands of air: all of them count as damaged.
        for number in 0..BANDS {
            save.bands.entry(number).or_insert(BandSlot::Damaged);
        }
        damage.extras = true;
    } else {
        match read_extras(&mut input) {
            Some(extras) if input.is_done() => {
                save.ground_items = extras.ground_items;
                save.furnaces = extras.furnaces;
                save.chests = extras.chests;
                save.spreading = extras.spreading;
                save.soils = extras.soils;
            }
            _ => damage.extras = true,
        }
    }
    damage.bands = save.damaged_bands().collect();
    Some((save, damage))
}

/// Reads one band's frame. `None` when the frame itself is cut off, so no
/// later band can be found; `Some((number, None))` for a damaged band whose
/// frame was whole.
fn read_band(input: &mut Bytes, with_states: bool) -> Option<(u8, Option<Band>)> {
    let number = input.u8()?;
    let len = usize::try_from(input.u32()?).ok()?;
    let bytes = input.take(len)?;
    let stored = input.u32()?;
    if checksum(bytes) != stored {
        return Some((number, None));
    }
    Some((number, decode_band_layout(bytes, with_states)))
}

#[cfg(test)]
fn decode_band(bytes: &[u8]) -> Option<Band> {
    decode_band_layout(bytes, true)
}

/// Reads a band's bytes; `with_states` is false for the earlier layout,
/// whose palette entries are ids only.
fn decode_band_layout(bytes: &[u8], with_states: bool) -> Option<Band> {
    let mut input = Bytes { data: bytes, at: 0 };
    let palette_len = usize::from(input.u16()?);
    if palette_len == 0 || palette_len > BAND_PLACES {
        return None;
    }
    let mut palette: Vec<Entry> = Vec::with_capacity(palette_len);
    for _ in 0..palette_len {
        let len = input.length()?;
        let id = std::str::from_utf8(input.take(len)?).ok()?;
        // A save of an earlier `save_format` holds ids of the form `namespace:name`, which
        // [`with_current_ids`] reads as the current ids.
        if !is_valid_id(id) && !is_earlier_form_id(id) {
            return None;
        }
        let states = if with_states {
            read_states(&mut input)?
        } else {
            BlockStates::new()
        };
        if (id == AIR_ID && !states.is_empty())
            || palette
                .iter()
                .any(|known| known.0 == id && known.1 == states)
        {
            return None;
        }
        palette.push((id.to_owned(), states));
    }
    let indices: Vec<u16> = match palette_len {
        1 => vec![0; BAND_PLACES],
        2..=256 => input
            .take(BAND_PLACES)?
            .iter()
            .map(|&i| u16::from(i))
            .collect(),
        _ => input
            .take(BAND_PLACES * 2)?
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| u16::from_le_bytes(pair))
            .collect(),
    };
    if indices.iter().any(|&i| usize::from(i) >= palette_len) {
        return None;
    }
    let (palette, indices) = with_current_ids(&palette, indices);
    let mut fluids = BTreeMap::new();
    for _ in 0..input.u16()? {
        let place = input.u16()?;
        let level = input.u8()?;
        if usize::from(place) >= BAND_PLACES
            || level > HIGHEST_FLUID_LEVEL
            || fluids.insert(place, level).is_some()
        {
            return None;
        }
    }
    if !input.is_done() {
        return None;
    }
    Some(Band {
        palette,
        indices: indices.into_boxed_slice(),
        fluids,
    })
}

/// The palette with each earlier id replaced by its current id, and the
/// indices to match. Ids that become the same share one palette entry.
fn with_current_ids(palette: &[Entry], indices: Vec<u16>) -> (Vec<Entry>, Vec<u16>) {
    let mut current: Vec<Entry> = Vec::with_capacity(palette.len());
    let slots: Vec<u16> = palette
        .iter()
        .map(|(id, states)| {
            let id = current_id(id);
            let at = match current
                .iter()
                .position(|known| known.0 == id && known.1 == *states)
            {
                Some(at) => at,
                None => {
                    current.push((id, states.clone()));
                    current.len() - 1
                }
            };
            at as u16
        })
        .collect();
    let indices = indices
        .into_iter()
        .map(|i| slots.get(usize::from(i)).copied().unwrap_or(0))
        .collect();
    (current, indices)
}

/// Reads the states of one palette entry. `None` when they are cut off,
/// break the state rules, or are not in the order of their names, each name
/// once.
fn read_states(input: &mut Bytes) -> Option<BlockStates> {
    let count = usize::from(input.u8()?);
    if count > MAX_STATES {
        return None;
    }
    let mut states = BlockStates::new();
    let mut last: Option<&str> = None;
    for _ in 0..count {
        let len = usize::from(input.u8()?);
        let name = std::str::from_utf8(input.take(len)?).ok()?;
        let len = usize::from(input.u8()?);
        let value = std::str::from_utf8(input.take(len)?).ok()?;
        if !is_valid_state_part(name) || last.is_some_and(|last| last >= name) {
            return None;
        }
        states.set(name, value).ok()?;
        last = Some(name);
    }
    Some(states)
}

/// The items, furnaces, chests, spreading fluids and tilled dirt turning wet or dry,
/// kept only if every one of them is valid.
struct ReadExtras {
    ground_items: Vec<GroundItem>,
    furnaces: Vec<PlacedFurnace>,
    chests: Vec<PlacedChest>,
    spreading: Vec<SpreadingFluid>,
    soils: Vec<PlacedSoil>,
}

fn read_extras(input: &mut Bytes) -> Option<ReadExtras> {
    let len = usize::try_from(input.u32()?).ok()?;
    let bytes = input.take(len)?;
    let stored = input.u32()?;
    if checksum(bytes) != stored {
        return None;
    }
    let extras: Extras = serde_json::from_slice(bytes).ok()?;
    let stack = StackJson::stack;
    let slot = |json: Option<StackJson>| match json {
        Some(json) => stack(json).map(Some),
        None => Some(None),
    };
    let vec = |b: [u32; 3]| {
        Vec3::new(
            f32::from_bits(b[0]),
            f32::from_bits(b[1]),
            f32::from_bits(b[2]),
        )
    };
    let ground_items = extras
        .ground_items
        .into_iter()
        .map(|item| {
            Some(GroundItem {
                stack: stack(item.item)?,
                position: vec(item.position),
                velocity: vec(item.velocity),
                ticks_lying: item.ticks_lying,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let furnaces = extras
        .furnaces
        .into_iter()
        .map(|f| {
            f.place.is_inside().then_some(())?;
            Some(PlacedFurnace {
                place: f.place,
                furnace: Furnace {
                    slots: FurnaceSlots {
                        input: slot(f.input)?,
                        fuel: slot(f.fuel)?,
                        output: slot(f.output)?,
                    },
                    burn_left: f.burn_left,
                    progress: f.progress,
                },
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let chests = extras
        .chests
        .into_iter()
        .map(|c| {
            c.place.is_inside().then_some(())?;
            let slots = c.slots.into_iter().map(slot).collect::<Option<Vec<_>>>()?;
            let mut chest = Chest {
                slots: slots.try_into().ok()?,
            };
            spread(chest.slots.iter_mut().collect());
            Some(PlacedChest {
                place: c.place,
                chest,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let spreading = extras
        .spreading
        .into_iter()
        .map(|s| {
            s.place.is_inside().then_some(SpreadingFluid {
                place: s.place,
                ticks_left: s.ticks_left,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let soils = extras
        .soils
        .into_iter()
        .map(|s| {
            let valid = s.place.is_inside() && usize::from(s.last) <= DISTANCES;
            valid.then_some(PlacedSoil {
                place: s.place,
                wait: SoilWait {
                    coming: s.coming,
                    last: s.last,
                    gone: s.gone,
                    beside: s.beside,
                },
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(ReadExtras {
        ground_items,
        furnaces,
        chests,
        spreading,
        soils,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const STONE: &str = "wanderlands:block:stone";
    /// The fluid ids of water and lava (`game-mechanics/BLOCKS.md`, Ids).
    const WATER: &str = "wanderlands:fluid:water";
    const LAVA: &str = "wanderlands:fluid:lava";

    /// A chunk with blocks in several bands, many ids in one band, water
    /// with levels, items, a furnace, a chest and spreading water.
    pub(crate) fn sample_chunk(chunk: IVec2) -> ChunkSave {
        let mut save = ChunkSave::new(chunk);
        let mut set = |place, id: &str| assert_eq!(save.set_block(place, id), Ok(()));
        set(LocalPlace::new(0, 0, 0), "wanderlands:block:bedrock");
        set(LocalPlace::new(15, 64, 15), STONE);
        set(
            LocalPlace::new(3, HIGHEST_LEVEL as u16, 9),
            "a_pack:block:odd_block",
        );
        set(LocalPlace::new(7, 70, 5), "wanderlands:block:tilled_dirt");
        // More than 256 ids in one band, so its indices need two bytes.
        for i in 0..300u16 {
            let place = LocalPlace::new((i % 16) as u8, 200 + i / 256, ((i / 16) % 16) as u8);
            set(place, &format!("wanderlands:block:kind_{i}"));
        }
        // Logs and stairs of one id that differ only in their states, in
        // one band (game-mechanics/BLOCKS.md, Blocks: ids and states).
        for (place, id, states) in sample_states() {
            assert_eq!(save.set_block_with_states(place, id, &states), Ok(()));
        }
        for (x, level) in [(4u8, 0u8), (5, 1), (6, 8)] {
            let place = LocalPlace::new(x, 70, 2);
            assert_eq!(save.set_block(place, WATER), Ok(()));
            assert_eq!(save.set_fluid_level(place, Some(level)), Ok(()));
        }
        save.ground_items.push(GroundItem {
            stack: ItemStack::new("wanderlands:item:dirt", 3),
            position: Vec3::new(chunk.x as f32 * 16.0 + 0.1, 70.25, -0.0),
            velocity: Vec3::new(0.0, -0.04, 1e-7),
            ticks_lying: 5999,
        });
        save.furnaces.push(PlacedFurnace {
            place: LocalPlace::new(1, 65, 1),
            furnace: Furnace {
                slots: FurnaceSlots {
                    input: Some(ItemStack::new("wanderlands:item:sand", 5)),
                    fuel: Some(ItemStack::new("wanderlands:item:coal", 1)),
                    output: None,
                },
                burn_left: 1234,
                progress: 57,
            },
        });
        let mut chest = Chest::default();
        chest.slots[0] = Some(ItemStack::new("wanderlands:item:sand", 64));
        chest.slots[26] = Some(
            ItemStack::new("wanderlands:item:planks", 7)
                .with_states(crate::blocks::state::tree_states("birch")),
        );
        save.chests.push(PlacedChest {
            place: LocalPlace::new(2, 65, 1),
            chest,
        });
        save.spreading.push(SpreadingFluid {
            place: LocalPlace::new(5, 70, 2),
            ticks_left: 3,
        });
        save.soils.push(PlacedSoil {
            place: LocalPlace::new(7, 70, 5),
            wait: SoilWait {
                coming: [0, 0, 41, 7],
                last: 3,
                gone: 0,
                beside: Some(25),
            },
        });
        save
    }

    /// States of the sample chunk: blocks of one id with different states.
    pub(crate) fn sample_states() -> Vec<(LocalPlace, &'static str, BlockStates)> {
        use crate::blocks::state::{FACING, GROWTH_STAGE, ORIENTATION, TREE_TYPE};
        let states = |pairs: &[(&str, &str)]| {
            pairs
                .iter()
                .try_fold(BlockStates::new(), |s, (name, value)| s.with(name, value))
                .unwrap_or_default()
        };
        vec![
            (
                LocalPlace::new(2, 66, 3),
                "wanderlands:block:log",
                states(&[(TREE_TYPE, "oak"), (ORIENTATION, "x")]),
            ),
            (
                LocalPlace::new(3, 66, 3),
                "wanderlands:block:log",
                states(&[(TREE_TYPE, "oak"), (ORIENTATION, "z")]),
            ),
            (
                LocalPlace::new(4, 66, 3),
                "wanderlands:block:log",
                states(&[(TREE_TYPE, "pine"), (ORIENTATION, "y")]),
            ),
            (
                LocalPlace::new(5, 66, 3),
                "wanderlands:block:wooden_stairs",
                states(&[(TREE_TYPE, "beech"), (FACING, "west")]),
            ),
            (
                LocalPlace::new(6, 67, 3),
                "wanderlands:block:wheat_crop",
                states(&[(GROWTH_STAGE, "5")]),
            ),
            (
                LocalPlace::new(7, 67, 3),
                "gone_pack:block:lamp",
                states(&[("glow", "bright")]),
            ),
        ]
    }

    /// A band's bytes written the simple way, straight from the layout in the
    /// module's documentation: every place's block is searched in the new
    /// palette by its full id and states.
    fn band_place_by_place(band: &Band) -> Vec<u8> {
        let mut palette: Vec<(&str, &BlockStates)> = Vec::new();
        let mut indices = Vec::new();
        for place in 0..BAND_PLACES {
            let block = band.entry(place);
            let slot = palette.iter().position(|known| *known == block);
            indices.push(slot.unwrap_or(palette.len()));
            if slot.is_none() {
                palette.push(block);
            }
        }
        let mut out = (palette.len() as u16).to_le_bytes().to_vec();
        for (id, states) in &palette {
            push_length(&mut out, id.len());
            out.extend_from_slice(id.as_bytes());
            out.push(states.len() as u8);
            for (name, value) in states.iter() {
                for part in [name, value] {
                    out.push(part.len() as u8);
                    out.extend_from_slice(part.as_bytes());
                }
            }
        }
        for index in indices {
            match palette.len() {
                1 => {}
                2..=256 => out.push(index as u8),
                _ => out.extend_from_slice(&(index as u16).to_le_bytes()),
            }
        }
        out.extend_from_slice(&(band.fluids.len() as u16).to_le_bytes());
        for (place, level) in &band.fluids {
            out.extend_from_slice(&place.to_le_bytes());
            out.push(*level);
        }
        out
    }

    /// A chunk's bytes written the simple way, with
    /// [`band_place_by_place`].
    fn chunk_place_by_place(chunk: &ChunkSave) -> Vec<u8> {
        let mut bands = Vec::new();
        let mut count = 0u8;
        for (number, slot) in &chunk.bands {
            let BandSlot::Blocks(band) = slot else {
                continue;
            };
            if band.fluids.is_empty() && (0..BAND_PLACES).all(|place| band.id(place) == AIR_ID) {
                continue;
            }
            let bytes = band_place_by_place(band);
            count += 1;
            bands.push(*number);
            bands.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            bands.extend_from_slice(&bytes);
            bands.extend_from_slice(&checksum(&bytes).to_le_bytes());
        }
        let extras = encode_extras(chunk);
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&chunk.chunk.x.to_le_bytes());
        out.extend_from_slice(&chunk.chunk.y.to_le_bytes());
        out.push(count);
        out.extend_from_slice(&bands);
        out.extend_from_slice(&(extras.len() as u32).to_le_bytes());
        out.extend_from_slice(&extras);
        out.extend_from_slice(&checksum(&extras).to_le_bytes());
        out
    }

    // Issue #1041: looking each block up once per band writes the same bytes
    // as looking it up at every place. The bands mix ids and states, name
    // one block by two palette entries, hold entries no place uses, need
    // two-byte indices, or are air by several entries.
    #[test]
    fn a_chunk_is_stored_as_the_same_bytes_as_place_by_place() {
        let mut save = sample_chunk(IVec2::new(-6, 11));
        let mut blocks: Vec<Entry> = vec![
            (AIR_ID.to_owned(), BlockStates::new()),
            (
                "wanderlands:block:never_used".to_owned(),
                BlockStates::new(),
            ),
            (STONE.to_owned(), BlockStates::new()),
            (WATER.to_owned(), BlockStates::new()),
        ];
        blocks.extend(
            sample_states()
                .into_iter()
                .map(|(_, id, states)| (id.to_owned(), states)),
        );
        blocks.push((STONE.to_owned(), BlockStates::new()));
        blocks.push((AIR_ID.to_owned(), BlockStates::new()));
        let len = blocks.len();
        // Every entry but the one never used, mixed by a fixed rule with the
        // last entries first.
        let mixed: Box<[u16]> = (0..BAND_PLACES)
            .map(|place| match len - 1 - (place * place / 7 + place) % len {
                1 => 2,
                entry => entry as u16,
            })
            .collect();
        let levels = BTreeMap::from([(0u16, 1u8), (4095, 8)]);
        let air: Box<[u16]> = (0..BAND_PLACES)
            .map(|place| if place % 3 == 0 { 0 } else { len as u16 - 1 })
            .collect();
        for (band, indices, fluids) in [
            (1, mixed, levels.clone()),
            (2, air.clone(), BTreeMap::new()),
            (3, air, levels),
        ] {
            assert_eq!(save.put_band(band, blocks.clone(), indices, fluids), Ok(()));
        }
        save.bands.insert(5, BandSlot::Damaged);
        let quick = encode(&save);
        assert!(
            quick == chunk_place_by_place(&save),
            "the stored bytes differ from the place-by-place ones"
        );
        let read = decode(&quick, save.chunk()).map(|(read, _)| read);
        assert_eq!(
            read.and_then(|read| read.block(LocalPlace::new(0, 32, 0)).map(str::to_owned)),
            Some(AIR_ID.to_owned()),
            "a band of air only is left out"
        );
    }

    // Issue #418, acceptance: saving and reading a chunk back gives the same
    // blocks, states included.
    // Issue #501: a whole band put at once is refused when it is not
    // valid, and the chunk stays as it was: an index with no palette entry,
    // an id that breaks the id rules, a level above the highest, a band
    // beyond the chunk or a band of the wrong size.
    #[test]
    fn a_band_that_is_not_valid_is_refused_and_changes_nothing() {
        let air = || (AIR_ID.to_owned(), BlockStates::new());
        let stone = || ("wanderlands:block:stone".to_owned(), BlockStates::new());
        let indices = |at: u16| {
            let mut indices = vec![0u16; BAND_PLACES];
            indices[5] = at;
            indices.into_boxed_slice()
        };
        let mut chunk = ChunkSave::new(IVec2::new(1, 1));
        assert_eq!(
            chunk.set_block(LocalPlace::new(5, 0, 0), "wanderlands:block:dirt"),
            Ok(())
        );
        let before = chunk.clone();
        let high = BTreeMap::from([(5u16, HIGHEST_FLUID_LEVEL + 1)]);
        let outside = BTreeMap::from([(BAND_PLACES as u16, 1u8)]);
        let tries = [
            (0, vec![air(), stone()], indices(2), BTreeMap::new()),
            (
                0,
                vec![air(), ("Not An Id".to_owned(), BlockStates::new())],
                indices(1),
                BTreeMap::new(),
            ),
            (0, vec![air(), stone()], indices(1), high),
            (0, vec![air(), stone()], indices(1), outside),
            (BANDS, vec![air(), stone()], indices(1), BTreeMap::new()),
            (
                0,
                vec![air()],
                vec![0u16; 3].into_boxed_slice(),
                BTreeMap::new(),
            ),
        ];
        for (band, palette, indices, fluids) in tries {
            assert!(
                chunk.put_band(band, palette, indices, fluids).is_err(),
                "band {band} refused"
            );
            assert!(chunk == before, "the chunk is as it was");
        }
        assert_eq!(
            chunk.put_band(0, vec![air(), stone()], indices(1), BTreeMap::new()),
            Ok(())
        );
        assert_eq!(
            chunk.block(LocalPlace::new(5, 0, 0)),
            Some("wanderlands:block:stone")
        );
    }

    #[test]
    fn block_states_read_back_identical() {
        let chunk = IVec2::new(3, -9);
        let save = sample_chunk(chunk);
        for (place, id, states) in sample_states() {
            assert_eq!(save.block(place), Some(id), "{place:?}");
            assert_eq!(save.block_states(place), Some(&states), "{place:?} set");
        }
        let (read, damage) = decode(&encode(&save), chunk)
            .unwrap_or_else(|| (ChunkSave::new(chunk), ChunkDamage::default()));
        assert!(damage.is_empty(), "nothing is damaged: {damage:?}");
        for (place, id, states) in sample_states() {
            assert_eq!(read.block(place), Some(id), "{place:?}");
            assert_eq!(read.block_states(place), Some(&states), "{place:?} read");
        }
        assert_eq!(
            read.block_states(LocalPlace::new(15, 64, 15)),
            Some(&BlockStates::new()),
            "stone has no states"
        );
    }

    // A chunk saved before block states were saved still reads: every
    // block as it was, with no states (specification/WORLD.md, Saves: a
    // newer game always opens a save of an older version).
    #[test]
    fn a_chunk_of_the_layout_without_states_still_reads() {
        let chunk = IVec2::new(-2, 5);
        // The earlier layout held no states, so its blocks have none.
        let mut save = sample_chunk(chunk);
        for (place, id, _) in sample_states() {
            assert_eq!(save.set_block(place, id), Ok(()));
        }
        let bytes = encode_layout(&save, false);
        assert_eq!(&bytes[..4], MAGIC_WITHOUT_STATES);
        let read = decode(&bytes, chunk);
        assert!(read.is_some(), "the chunk is read");
        let (read, damage) =
            read.unwrap_or_else(|| (ChunkSave::new(chunk), ChunkDamage::default()));
        assert!(damage.is_empty(), "nothing is damaged: {damage:?}");
        for (place, id, _) in sample_states() {
            assert_eq!(read.block(place), Some(id), "{place:?}");
            assert_eq!(read.block_states(place), Some(&NO_STATES), "{place:?}");
        }
        assert!(read == save, "every block as it was, without states");
    }

    // Two chunks whose blocks differ only in their states are not the same.
    #[test]
    fn chunks_that_differ_only_in_states_differ() {
        let chunk = IVec2::ZERO;
        let save = sample_chunk(chunk);
        let mut other = save.clone();
        let (place, id, _) = sample_states()[0].clone();
        let turned = BlockStates::new()
            .with(crate::blocks::state::TREE_TYPE, "oak")
            .and_then(|s| s.with(crate::blocks::state::ORIENTATION, "y"))
            .unwrap_or_default();
        assert_eq!(other.set_block_with_states(place, id, &turned), Ok(()));
        assert!(save != other, "the log's orientation differs");
    }

    // A band whose states break the state rules is damaged, never kept with
    // a broken state.
    #[test]
    fn a_band_naming_a_broken_state_is_damaged() {
        let mut save = ChunkSave::new(IVec2::ZERO);
        let place = LocalPlace::new(0, 0, 0);
        let states = BlockStates::new()
            .with("tree_type", "oak")
            .unwrap_or_default();
        assert_eq!(
            save.set_block_with_states(place, "wanderlands:block:log", &states),
            Ok(())
        );
        let Some(BandSlot::Blocks(band)) = save.bands.get(&0) else {
            unreachable!("band 0 was written");
        };
        let bytes = encode_band(band);
        assert!(decode_band(&bytes).is_some(), "the band as written reads");
        let at = bytes
            .windows(9)
            .position(|w| w == b"tree_type")
            .unwrap_or(0);
        let mut broken = bytes.clone();
        broken[at] = b'T';
        assert!(decode_band(&broken).is_none(), "an upper-case state name");
        let mut cut = bytes;
        cut.truncate(at + 3);
        assert!(decode_band(&cut).is_none(), "a state cut off");
    }

    #[test]
    fn a_chunk_reads_back_identical() {
        let chunk = IVec2::new(-4, 7);
        let save = sample_chunk(chunk);
        let read = decode(&encode(&save), chunk);
        let (read, damage) =
            read.unwrap_or_else(|| (ChunkSave::new(chunk), ChunkDamage::default()));
        assert!(damage.is_empty(), "nothing is damaged: {damage:?}");
        assert_eq!(read, save);
        assert_eq!(read.fluid_level(LocalPlace::new(6, 70, 2)), Some(8));
        assert_eq!(
            read.block(LocalPlace::new(3, 255, 9)),
            Some("a_pack:block:odd_block")
        );
    }

    // specification/ITEMS.md, What an item is: an item lying on the ground
    // keeps its tree type when the world is saved and opened again.
    #[test]
    fn a_lying_item_keeps_its_states() {
        let beech = crate::blocks::state::tree_states("beech");
        let chunk = IVec2::new(1, 0);
        let mut save = ChunkSave::new(chunk);
        let stack = ItemStack::new("wanderlands:item:log", 2).with_states(beech);
        save.ground_items.push(GroundItem {
            stack: stack.clone(),
            position: Vec3::new(16.5, 70.0, 0.5),
            velocity: Vec3::ZERO,
            ticks_lying: 0,
        });
        let read = decode(&encode(&save), chunk).map(|(read, _)| read.ground_items);
        assert_eq!(
            read.map(|items| items.into_iter().map(|item| item.stack).collect()),
            Some(vec![stack])
        );
    }

    // A damaged band costs only that band: the others read back.
    #[test]
    fn a_damaged_band_costs_only_that_band() {
        let chunk = IVec2::new(2, 2);
        let save = sample_chunk(chunk);
        let mut bytes = encode(&save);
        // The first band (level 0) starts after the magic, the chunk, the
        // count, its number and its length; flip a byte inside its bytes.
        bytes[4 + 8 + 1 + 1 + 4 + 2] ^= 0x55;
        let (read, damage) = decode(&bytes, chunk)
            .unwrap_or_else(|| (ChunkSave::new(chunk), ChunkDamage::default()));
        assert_eq!(damage.bands, vec![0], "only band 0 is damaged");
        assert!(!damage.extras, "the items are kept");
        assert_eq!(read.block(LocalPlace::new(0, 0, 0)), None, "a placeholder");
        assert_eq!(read.block(LocalPlace::new(15, 64, 15)), Some(STONE));
        assert_eq!(read.furnaces, save.furnaces);
    }

    /// Where the frames of the stored bytes of a chunk begin and end: the
    /// end of the header, the start of each band's frame, the start of the
    /// extras and the end of the bytes.
    fn frame_edges(bytes: &[u8]) -> Vec<usize> {
        // The magic, the chunk's x and z, and the count of bands.
        let header = 4 + 4 + 4 + 1;
        let mut edges = vec![0, header];
        let mut at = header;
        for _ in 0..bytes[header - 1] {
            let mut len = [0; 4];
            len.copy_from_slice(&bytes[at + 1..at + 5]);
            // The band's number, its length, its bytes and its checksum.
            at += 1 + 4 + u32::from_le_bytes(len) as usize + 4;
            edges.push(at);
        }
        edges.push(bytes.len());
        edges
    }

    // A chunk cut off is read without a crash, and every band it still
    // holds whole reads back. It is cut at every place within 16 bytes of
    // the edge of a frame, where the header, a length or a checksum is cut,
    // and at every 29th place of the rest: a cut inside the bytes of a frame
    // is read the same way wherever it falls, as a frame that is not whole.
    /// A chunk with no blocks whose extras are the JSON `extras`, read back.
    fn read_with_extras(extras: &str) -> Option<(ChunkSave, ChunkDamage)> {
        let mut bytes = encode(&ChunkSave::new(IVec2::ZERO));
        // The mark, the chunk's x and z and the count of bands, which is 0.
        bytes.truncate(4 + 4 + 4 + 1);
        bytes.extend_from_slice(&(extras.len() as u32).to_le_bytes());
        bytes.extend_from_slice(extras.as_bytes());
        bytes.extend_from_slice(&checksum(extras.as_bytes()).to_le_bytes());
        decode(&bytes, IVec2::ZERO)
    }

    // specification/WORLD.md, Saves: a newer game opens an older save.
    #[test]
    fn a_chunk_saved_before_tilled_dirt_had_waits_reads_whole() {
        let read = read_with_extras(r#"{"ground_items":[],"furnaces":[],"spreading":[]}"#);
        assert!(read.is_some_and(|(save, damage)| save.soils.is_empty() && !damage.extras));
    }

    // AGENTS.md, rule 28: bad input is reported, never a crash.
    #[test]
    fn a_broken_wait_of_tilled_dirt_is_reported_as_damage() {
        let place = r#"{"x":1,"y":70,"z":1}"#;
        let good = format!(r#"{{"place":{place},"coming":[1,2,3,4],"last":4,"gone":0}}"#);
        for (soil, whole) in [
            (good.clone(), true),
            (good.replace(r#""last":4"#, r#""last":5"#), false),
            (good.replace(r#""gone":0"#, r#""gone":70000"#), false),
            (good.replace(r#""gone":0"#, r#""gone":-1"#), false),
            (good.replace("[1,2,3,4]", "[1,2,3]"), false),
            (good.replace(r#""x":1"#, r#""x":16"#), false),
        ] {
            let read = read_with_extras(&format!(
                r#"{{"ground_items":[],"furnaces":[],"spreading":[],"soils":[{soil}]}}"#
            ));
            let kept = read.map(|(save, damage)| (save.soils.len(), damage.extras));
            assert_eq!(kept, Some((usize::from(whole), !whole)), "{soil}");
        }
    }

    // specification/WORLD.md, Saves: a newer game opens an older save;
    // AGENTS.md, rule 28: bad input is reported, never a crash.
    #[test]
    fn a_chunk_saved_before_chests_reads_whole_and_a_broken_chest_is_damage() {
        let empty = vec!["null"; 27].join(",");
        let good = format!(r#"{{"place":{{"x":1,"y":70,"z":1}},"slots":[{empty}]}}"#);
        let stack = r#"{"id":"wanderlands:item:sand","count":3}"#;
        let filled = good.replacen("null", stack, 1);
        for (chests, kept) in [
            (String::new(), Some(0)),
            (format!(r#","chests":[{good}]"#), Some(1)),
            (format!(r#","chests":[{filled}]"#), Some(1)),
            // A slot too few, a place outside the chunk, an id that is none.
            (
                format!(r#","chests":[{}]"#, good.replacen("null,", "", 1)),
                None,
            ),
            (
                format!(r#","chests":[{}]"#, good.replace(r#""x":1"#, r#""x":16"#)),
                None,
            ),
            (
                format!(r#","chests":[{}]"#, filled.replace("wanderlands:item:", "")),
                None,
            ),
        ] {
            let read = read_with_extras(&format!(
                r#"{{"ground_items":[],"furnaces":[],"spreading":[]{chests}}}"#
            ));
            let found = read.map(|(save, damage)| (save.chests.len(), damage.extras));
            assert_eq!(found, Some((kept.unwrap_or(0), kept.is_none())), "{chests}");
        }
    }

    // specification/ITEMS.md, Inventory and stacking: tools never stack. A
    // chest saved with a stack of them opens with every one of them.
    #[test]
    fn a_stack_of_tools_in_a_saved_chest_takes_a_slot_for_each() {
        let axes = r#"{"id":"wanderlands:item:iron_axe","count":5}"#;
        let slots = format!("{axes}{}", ",null".repeat(26));
        let read = read_with_extras(&format!(
            r#"{{"ground_items":[],"furnaces":[],"spreading":[],"chests":[{{"place":{{"x":1,"y":70,"z":1}},"slots":[{slots}]}}]}}"#
        ));
        let counts = read.map(|(save, _)| {
            let chests = save.chests.iter();
            chests
                .flat_map(|placed| placed.chest.stacks())
                .map(|stack| stack.count)
                .collect::<Vec<_>>()
        });
        assert_eq!(counts, Some(vec![1; 5]));
    }

    #[test]
    fn a_cut_off_chunk_never_crashes() {
        let chunk = IVec2::new(0, 0);
        let save = sample_chunk(chunk);
        let bytes = encode(&save);
        let edges = frame_edges(&bytes);
        assert!(edges.len() > 4, "the sample holds several bands");
        assert!(
            edges[edges.len() - 2] + 8 < bytes.len(),
            "after the bands come the extras, which hold something"
        );
        let cuts = (0..bytes.len())
            .filter(|&cut| cut % 29 == 0 || edges.iter().any(|&edge| cut.abs_diff(edge) <= 16));
        for cut in cuts {
            if let Some((read, damage)) = decode(&bytes[..cut], chunk) {
                assert!(!damage.is_empty(), "cut at {cut} is reported");
                for band in 0..BANDS {
                    let place = LocalPlace::new(0, u16::from(band) * 16, 0);
                    if let Some(id) = read.block(place) {
                        assert_eq!(Some(id), save.block(place), "cut at {cut}, band {band}");
                    }
                }
            }
        }
    }

    // Bytes of another chunk, or bytes that are no chunk, are refused.
    #[test]
    fn another_chunk_or_no_chunk_is_refused() {
        let bytes = encode(&sample_chunk(IVec2::new(1, 1)));
        assert!(decode(&bytes, IVec2::new(1, 2)).is_none());
        assert!(decode(b"WLCX\0\0\0\0\0\0\0\0", IVec2::ZERO).is_none());
    }

    // A band with an invalid id is damaged, never kept with a broken id.
    #[test]
    fn a_band_naming_an_invalid_id_is_damaged() {
        let mut band = Band::air();
        band.set(0, "Not An Id", &NO_STATES);
        let bytes = encode_band(&band);
        assert!(decode_band(&bytes).is_none());
    }

    // A world saved before water and lava carried their fluid ids holds them
    // under their earlier ids; they load in place, under the fluid ids, with
    // their levels, and nothing else changes.
    #[test]
    fn water_and_lava_under_earlier_ids_load_under_their_fluid_ids() {
        let chunk = IVec2::new(3, -1);
        let mut save = ChunkSave::new(chunk);
        let water = LocalPlace::new(1, 70, 1);
        let lava = LocalPlace::new(2, 70, 1);
        let stone = LocalPlace::new(3, 70, 1);
        // The earlier ids break today's id rules, so the band is written as such a save holds it.
        let mut band = Band::air();
        for (place, id) in [
            (water, "wanderlands:water"),
            (lava, "wanderlands:lava"),
            (stone, STONE),
        ] {
            let index = place.band_and_index().map_or(0, |(_, index)| index);
            band.set(index, id, &NO_STATES);
        }
        save.bands.insert(70 / 16, BandSlot::Blocks(band));
        for (place, level) in [(water, Some(3)), (lava, Some(2))] {
            assert_eq!(save.set_fluid_level(place, level), Ok(()));
        }
        let (read, damage) = decode(&encode(&save), chunk)
            .unwrap_or_else(|| (ChunkSave::all_damaged(chunk), ChunkDamage::default()));
        assert!(damage.is_empty(), "nothing is lost: {damage:?}");
        assert_eq!(read.block(water), Some(WATER));
        assert_eq!(
            read.fluid_level(water),
            Some(3),
            "the water keeps its level"
        );
        assert_eq!(read.block(lava), Some(LAVA));
        assert_eq!(read.fluid_level(lava), Some(2), "the lava keeps its level");
        assert_eq!(read.block(stone), Some(STONE), "other ids are kept");
    }

    // A save of an earlier `save_format` names blocks `namespace:name`; they read as the
    // blocks and fluids those names stand for (game-mechanics/BLOCKS.md, Ids).
    #[test]
    fn a_band_under_ids_of_the_earlier_form_reads_under_the_current_ids() {
        let mut band = Band::air();
        for (index, earlier) in [
            "wanderlands:dirt",
            "wanderlands:fluid_water",
            "a_pack:odd_block",
        ]
        .into_iter()
        .enumerate()
        {
            band.set(index, earlier, &NO_STATES);
        }
        let read = decode_band(&encode_band(&band)).unwrap_or_else(Band::air);
        assert_eq!(read.id(0), "wanderlands:block:dirt");
        assert_eq!(read.id(1), WATER);
        assert_eq!(
            read.id(2),
            "a_pack:block:odd_block",
            "a pack's block keeps its pack"
        );
        assert_eq!(read.id(3), AIR_ID);
    }

    // A band holding water under both its earlier and its fluid id reads
    // every place of it as water under the fluid id.
    #[test]
    fn a_band_with_an_earlier_and_a_fluid_id_reads_both_as_one() {
        let mut band = Band::air();
        band.set(0, "wanderlands:water", &NO_STATES);
        band.set(1, WATER, &NO_STATES);
        band.set(2, STONE, &NO_STATES);
        let read = decode_band(&encode_band(&band));
        let read = read.unwrap_or_else(Band::air);
        assert_eq!(read.id(0), WATER);
        assert_eq!(read.id(1), WATER);
        assert_eq!(read.id(2), STONE);
        assert_eq!(read.id(3), AIR_ID);
        assert_eq!(
            read.palette.iter().filter(|entry| entry.0 == WATER).count(),
            1,
            "one palette entry for water"
        );
    }

    // An id has no upper limit on its length (game-mechanics/BLOCKS.md, Ids): a block of a long
    // id comes back unchanged after save and load.
    #[test]
    fn a_block_of_a_long_id_comes_back_unchanged_after_save_and_load() {
        let long = format!("a_pack:block:{}", "x".repeat(300));
        let mut band = Band::air();
        band.set(0, &long, &NO_STATES);
        band.set(1, STONE, &NO_STATES);
        let read = decode_band(&encode_band(&band));
        assert!(read.is_some(), "the band reads back");
        let read = read.unwrap_or_else(Band::air);
        assert_eq!(read.id(0), long);
        assert_eq!(read.id(1), STONE);
    }

    // Writing outside the chunk or a broken id is refused.
    #[test]
    fn writing_outside_or_with_a_broken_id_is_refused() {
        let mut save = ChunkSave::new(IVec2::ZERO);
        let outside = LocalPlace::new(0, 256, 0);
        assert_eq!(
            save.set_block(outside, STONE),
            Err(ChunkError::Outside(outside))
        );
        let inside = LocalPlace::new(0, 0, 0);
        assert!(save.set_block(inside, "stone").is_err());
        assert_eq!(
            save.set_fluid_level(inside, Some(9)),
            Err(ChunkError::FluidLevel(9))
        );
        assert_eq!(save, ChunkSave::new(IVec2::ZERO), "nothing changed");
    }
}

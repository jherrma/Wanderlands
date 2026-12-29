//! The land on its way from the world of the host to that of a guest
//! (`PROTOCOL.md`, Playing and Land), and the numbers that stand for the ids of
//! blocks and items in the messages.

use std::collections::{BTreeMap, HashMap, VecDeque};

use bevy::prelude::*;

use crate::blocks::kinds::air::AIR_ID;
use crate::blocks::state::BlockStates;
use crate::protocol::{
    BadMessage, BlockChange, Blocks, Chunk, ChunkGone, Digest, FluidAt, FullId, Kind, Land, Look,
    PackedLand, States, Within, digest_of,
};
use crate::scripting::content::active;
use crate::world::block_world::{BlockWorld, CHUNK_PLACES};
use crate::world::registry::AIR;
use crate::world::simulation::DistanceSettings;
use crate::world::streaming::{MadeWorld, chunks_around, place_in_chunk};

/// The numbers a host gives to ids. They are the same for all its guests.
#[derive(Debug, Default)]
pub(super) struct Kinds {
    ids: Vec<FullId>,
    numbers: HashMap<String, Kind>,
}

impl Kinds {
    /// The numbers of everything the open world's content defines.
    pub fn of_content() -> Self {
        let mut kinds = Self::default();
        for id in active().ids() {
            kinds.number(id);
        }
        kinds
    }

    /// The number of `id`, which gets one if it has none. `None` for an id that
    /// no message can carry.
    pub fn number(&mut self, id: &str) -> Option<Kind> {
        if let Some(kind) = self.numbers.get(id) {
            return Some(*kind);
        }
        let kind = Kind(u16::try_from(self.ids.len()).ok()?);
        self.ids.push(FullId::new(id)?);
        self.numbers.insert(id.to_owned(), kind);
        Some(kind)
    }

    /// The ids, in the order of their numbers.
    pub fn ids(&self) -> &[FullId] {
        &self.ids
    }

    /// The look of the block or item `id`. One that no message can carry looks
    /// like air.
    pub fn look(&mut self, id: &str, states: &BlockStates) -> Look {
        let kind = self.number(id).or_else(|| self.number(AIR_ID));
        Look {
            kind: kind.unwrap_or(Kind(0)),
            states: States(states.clone()),
        }
    }
}

/// What tells the content of the open world from another (`PROTOCOL.md`, Joining).
pub(super) fn content_digest() -> Digest {
    digest_of(active().listing().as_bytes())
}

/// The land of `chunk`; `None` while it is not made.
pub(super) fn pack(world: &MadeWorld, chunk: IVec2, kinds: &mut Kinds) -> Option<PackedLand> {
    let blocks = world.chunk_blocks(chunk)?;
    let (stored, states) = blocks.stored.unzip();
    let mut states = states.into_iter().flatten().peekable();
    let mut palette = Vec::new();
    let mut numbers = HashMap::new();
    // A chunk is mostly long runs of one block.
    let mut last = None;
    let mut places = Vec::with_capacity(CHUNK_PLACES);
    for place in 0..CHUNK_PLACES {
        let kind = stored.and_then(|stored| stored.get(place)).unwrap_or(&AIR);
        let own = states.next_if(|(at, _)| **at == place).map(|(_, own)| own);
        let number = match last {
            Some((block, number)) if block == (kind, own) => number,
            _ => *numbers.entry((kind, own)).or_insert_with(|| {
                let id = blocks.registry.id(*kind).unwrap_or(AIR_ID);
                palette.push(kinds.look(id, own.unwrap_or(&BlockStates::new())));
                (palette.len() - 1) as u16
            }),
        };
        last = Some(((kind, own), number));
        places.push(number);
    }
    let mut fluids: Vec<FluidAt> = (world.fluid_levels_in(chunk))
        .filter_map(|(pos, level)| {
            Some(FluidAt {
                place: BlockWorld::place_index(pos)? as u16,
                level: Within::new(level.into())?,
            })
        })
        .collect();
    fluids.sort_by_key(|fluid| fluid.place);
    match Land::new(palette, places, fluids)?.pack() {
        Ok(land) => Some(land),
        Err(error) => {
            error!("chunk {chunk}: {error}");
            None
        }
    }
}

/// What is at each of `places`, all in one chunk, now.
pub(super) fn changes(world: &MadeWorld, places: &[IVec3], kinds: &mut Kinds) -> Vec<BlockChange> {
    let change = |&pos: &IVec3| {
        let id = world.block_id(pos).unwrap_or(AIR_ID);
        let level = world.fluid_level(pos);
        Some(BlockChange {
            place: BlockWorld::place_index(pos)? as u16,
            block: kinds.look(id, world.block_states(pos)),
            fluid_level: level.and_then(|level| Within::new(level.into())),
        })
    };
    places.iter().filter_map(change).collect()
}

/// The most states the different blocks of a chunk have together. Each state costs
/// a hundred times the memory it needs in a message.
const MOST_STATES: usize = 16_384;
/// The most changes that wait for their chunk.
const MOST_EARLY: usize = CHUNK_PLACES;

/// The land a guest is sent. The channel of the chunks and that of all else keep
/// no order between them, so what comes before its chunk waits for it, and a
/// chunk that comes after its end is passed over; the revisions tell which.
#[derive(Debug, Default)]
pub(super) struct Arrivals {
    /// The ids of the kinds, by their numbers.
    pub names: Vec<FullId>,
    /// The chunks that are there, each with its revision.
    there: HashMap<IVec2, u32>,
    /// The chunks not taken yet, in the order they came.
    chunks: VecDeque<Chunk>,
    /// The ends that came before their chunk.
    gone: HashMap<IVec2, u32>,
    /// The changes that came before their chunk.
    early: Vec<Blocks>,
    /// The most chunks the server may have sent and not taken away.
    pub most: usize,
}

impl Arrivals {
    /// The player wishes to see `view` chunks. Where they come to somewhere else, the
    /// new land may be there before the old land is gone; so may the land of a wider
    /// wish before.
    pub fn expect(&mut self, view: u16) {
        let needs = chunks_around(IVec2::ZERO, DistanceSettings::of_view(view.into())).len();
        self.most = self.most.max(2 * needs);
    }

    /// The id that `kind` stands for.
    pub fn name(&self, kind: Kind) -> Result<&str, BadMessage> {
        let name = self.names.get(usize::from(kind.0));
        Ok(name.ok_or(BadMessage::Damaged)?.as_str())
    }

    /// The number of the item or block `id`, if it has one.
    pub fn kind(&self, id: &str) -> Option<Kind> {
        let number = self.names.iter().position(|name| name.as_str() == id)?;
        u16::try_from(number).ok().map(Kind)
    }

    pub fn has(&self, chunk: IVec2) -> bool {
        self.there.contains_key(&chunk)
    }

    /// Whether chunks have come that are not in the world yet.
    pub fn waits(&self) -> bool {
        !self.chunks.is_empty()
    }

    pub fn chunk(&mut self, chunk: Chunk) -> Result<(), BadMessage> {
        self.chunks.push_back(chunk);
        self.within_limits()
    }

    pub fn blocks(&mut self, world: &mut MadeWorld, blocks: Blocks) -> Result<(), BadMessage> {
        match self.there.get(&blocks.chunk.get()) {
            Some(revision) if *revision > blocks.revision => Ok(()),
            Some(_) => self.change(world, &blocks),
            None => {
                self.early.push(blocks);
                self.within_limits()
            }
        }
    }

    pub fn gone(&mut self, world: &mut MadeWorld, gone: &ChunkGone) -> Result<(), BadMessage> {
        let chunk = gone.chunk.get();
        match self.there.get(&chunk) {
            Some(revision) if *revision > gone.revision => {}
            Some(_) => {
                self.there.remove(&chunk);
                world.unload_chunk(chunk);
            }
            None => _ = self.gone.insert(chunk, gone.revision),
        }
        self.within_limits()
    }

    fn within_limits(&self) -> Result<(), BadMessage> {
        let early: usize = self
            .early
            .iter()
            .map(|blocks| blocks.changes.len().max(1))
            .sum();
        let chunks = self.there.len() + self.chunks.len();
        let fits = chunks <= self.most && self.gone.len() <= self.most && early <= MOST_EARLY;
        fits.then_some(()).ok_or(BadMessage::Damaged)
    }

    /// Puts at most `count` of the chunks that came into `world`. One with a kind
    /// whose name has not come yet waits, and those behind it too.
    pub fn take(&mut self, world: &mut MadeWorld, count: usize) -> Result<(), BadMessage> {
        for _ in 0..count {
            let Some(Chunk {
                chunk,
                revision,
                land,
            }) = self.chunks.front()
            else {
                break;
            };
            let (chunk, revision) = (chunk.get(), *revision);
            if self.gone.get(&chunk).is_none_or(|gone| *gone < revision) {
                let land = land.unpack()?;
                if land
                    .palette()
                    .iter()
                    .any(|look| self.name(look.kind).is_err())
                {
                    break;
                }
                self.put(world, chunk, &land)?;
                self.there.insert(chunk, revision);
                for blocks in std::mem::take(&mut self.early) {
                    if blocks.chunk.get() != chunk {
                        self.early.push(blocks);
                    } else if blocks.revision > revision {
                        self.change(world, &blocks)?;
                    }
                }
            }
            self.chunks.pop_front();
            // The chunks still to come are all newer.
            self.gone.retain(|_, gone| *gone > revision);
            self.early.retain(|blocks| blocks.revision > revision);
        }
        Ok(())
    }

    fn put(&self, world: &mut MadeWorld, chunk: IVec2, land: &Land) -> Result<(), BadMessage> {
        let states = land.palette().iter().map(|look| look.states.0.len());
        if states.sum::<usize>() > MOST_STATES {
            return Err(BadMessage::Damaged);
        }
        let mut palette = Vec::new();
        for look in land.palette() {
            let kind = world.kind_of(self.name(look.kind)?);
            palette.push((kind.map_err(|_| BadMessage::Damaged)?, &look.states.0));
        }
        let looks = || land.places().iter().map(|at| palette[usize::from(*at)]);
        let states: BTreeMap<usize, BlockStates> = (looks().enumerate())
            .filter(|(_, (_, states))| !states.is_empty())
            .map(|(place, (_, states))| (place, states.clone()))
            .collect();
        let level = |fluid: &FluidAt| (usize::from(fluid.place), fluid.level.get() as u8);
        let levels: Vec<_> = land.fluids().iter().map(level).collect();
        let kinds = looks().map(|(kind, _)| kind).collect();
        let put = world.load_chunk(chunk, kinds, states, &levels);
        put.map_err(|_| BadMessage::Damaged)
    }

    fn change(&self, world: &mut MadeWorld, blocks: &Blocks) -> Result<(), BadMessage> {
        let corner = BlockWorld::chunk_corner(blocks.chunk.get()).ok_or(BadMessage::Damaged)?;
        for change in blocks.changes.iter() {
            let pos = place_in_chunk(corner, change.place.into());
            let id = self.name(change.block.kind)?;
            let level = change.fluid_level.map(|level| level.get() as u8);
            let put = world.load_block(pos, id, &change.block.states.0, level);
            put.map_err(|_| BadMessage::Damaged)?;
        }
        Ok(())
    }
}

//! Making and unloading chunks around the players (`specification/WORLD.md`,
//! Scale; `game-mechanics/WORLD.md`, Chunks, Simulation distance).
//!
//! Which chunks are made: every chunk the world must hold for a player, the
//! chunks within the view distance, which are shown, and the chunks within
//! the simulation distance, which keep working. Both are squares of chunks
//! centred on the player's chunk, so the made area is the larger of the two
//! squares. Whether the world is made further out than that is an open
//! question (`specification/WORLD.md`, "How far from the player is the world
//! made?"). A made chunk that lies outside every player's area is unloaded.
//!
//! A chunk is made by world generation from the seed alone, one chunk at a
//! time, and only its own columns are written. So a chunk is the same
//! whichever chunks were made before it, and in whatever order.
//!
//! The made world is the world the player plays in (`played.rs`): it is
//! drawn, the player stands in it and changes its blocks, and a chunk can be
//! put back as a save held it. While saving runs in the game, a changed chunk
//! is kept when it is unloaded and put back when it is made again
//! (`crate::save::ChunkStore`); without it, unloading a chunk forgets its
//! changes.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task};

use crate::app_state::{AppState, playing};
use crate::blocks::kinds::air::AIR_ID;
use crate::blocks::kinds::crops::Crop;
use crate::blocks::kinds::leaves;
use crate::blocks::kinds::wood::{LogAxis, WoodKind};
use crate::blocks::state::{BlockStates, NO_STATES};
use crate::blocks::state::{ORIENTATION, TREE_TYPE};
use crate::blocks::tree_type::TreeType;
use crate::inventory::drops::LyingItem;
use crate::items::stack::ItemStack;
use crate::player::movement::Body;
use crate::save::ChunkStore;
use crate::worldgen::features::trees::clear_of_trees_tuned;
use crate::worldgen::{Generated, Tuning, WorldSeed, generate_tuned, spawn_column_tuned};

use super::block_world::{
    BlockWorld, CHUNK_AREA, CHUNK_PLACES, CHUNK_WIDTH, HIGHEST_LEVEL, LOWEST_LEVEL, OutsideWorld,
    WrongChunkSize,
};
use super::registry::{AIR, BlockKind, BlockRegistry, RegistryError};
use super::simulation::DistanceSettings;
use crate::settings::Settings;

/// The stored blocks of one made chunk ([`MadeWorld::chunk_blocks`]).
pub struct ChunkBlocks<'a> {
    /// Names the kinds of `stored`.
    pub registry: &'a BlockRegistry,
    /// The kind of each place and the states of the places that have any,
    /// as [`BlockWorld::chunk_blocks`] gives them; `None` when the chunk is
    /// air only.
    pub stored: Option<(
        &'a [super::registry::BlockKind],
        &'a std::collections::BTreeMap<usize, BlockStates>,
    )>,
}

/// The chunks made around the players of one world, and their blocks.
#[derive(Resource, Debug, Clone)]
pub struct MadeWorld {
    seed: WorldSeed,
    /// The inputs of world generation; the game spec's own unless the
    /// debug world generation tool changed them.
    tuning: Tuning,
    /// Shared with the copies drawing makes ([`MadeWorld::copy_around`])
    /// until a new kind is added.
    registry: Arc<BlockRegistry>,
    blocks: BlockWorld,
    /// What the world keeps about each made chunk besides its blocks; a
    /// chunk is made while it has an entry here.
    chunks: HashMap<IVec2, MadeChunk>,
    /// The places changed since falling last looked, as (x, y, z), so that
    /// falling blocks start only where something changed.
    touched: BTreeSet<(i32, i32, i32)>,
    /// The places changed since the fluids last looked, as (x, y, z).
    fluid_touched: BTreeSet<(i32, i32, i32)>,
    /// The places changed since leaf decay last looked, as (x, y, z).
    leaf_touched: BTreeSet<(i32, i32, i32)>,
    /// The leaves a save put back since leaf decay last looked, as
    /// (x, y, z): they may have lost their log before the save was made.
    loaded_leaves: BTreeSet<(i32, i32, i32)>,
    /// The crops in the made chunks, as (x, y, z), for crop growth.
    crops: BTreeSet<(i32, i32, i32)>,
    /// Chunks made from the seed on other cores and not put into the world
    /// yet (issue #702), each with the seed and tuning it was made with.
    ready: HashMap<IVec2, (WorldSeed, Tuning, SeedChunk)>,
    /// The items lying in the made chunks, each an item of its own: what
    /// water swept away, the blocks the player broke dropped, what the
    /// player dropped and what a save put back.
    items: Vec<LyingItem>,
    /// The key of the next item put down.
    next_item: u64,
    /// The next stamp to give.
    next_stamp: u64,
    /// The chunks the players stand in, nearest of which is drawn first.
    focus: Vec<IVec2>,
    /// A number that changes whenever a chunk is made or unloaded or the
    /// players move into other chunks: whenever the drawn chunks or their
    /// order may change (issue #723).
    layout: u64,
    /// The chunks given a new stamp, each with that stamp, oldest first, so
    /// that drawing finds the chunks a change touched without comparing
    /// every drawn chunk (issue #723). The oldest are let go beyond
    /// [`RESTAMPED_KEPT`].
    restamped: std::collections::VecDeque<(u64, IVec2)>,
    /// The stamp of the newest restamp let go from `restamped`: since
    /// any older stamp the world no longer knows every restamped chunk.
    restamped_from: u64,
    /// How many chunks this world made from the seed: lets a test see that a
    /// chunk put back as a save held it is not first made from the seed
    /// (issue #500). Counted by the world, not by the thread: making chunks
    /// side by side lets a thread run other work while it waits.
    #[cfg(test)]
    made_from_seed: usize,
}

/// How many restamps the made world keeps for drawing to find the chunks
/// that changed since it last looked (issue #723); drawing looks every
/// frame, so it falls back to comparing every drawn chunk only after a
/// frame with more changes than these.
const RESTAMPED_KEPT: usize = 4096;

/// What the world keeps about one made chunk besides its blocks.
#[derive(Debug, Clone)]
struct MadeChunk {
    /// Its blocks were changed since it was made.
    changed: bool,
    /// A number that changes whenever a block its mesh shows changes: its
    /// own blocks, or a neighbour's beside its edge.
    stamp: u64,
    /// A number that changes whenever a block its mesh shows changes, but
    /// not when a neighbour is only made or unloaded.
    block_stamp: u64,
    /// The places whose changes gave it its latest stamps, so that drawing
    /// draws again only the blocks around them (issue #499).
    edits: Edits,
    /// A level at or above its highest block.
    top: i32,
    /// The fluid level of each of its places that holds a fluid with a level.
    levels: HashMap<IVec3, u8>,
}

impl MadeChunk {
    /// A chunk just made or put back, with `top` at or above its highest
    /// block; [`MadeWorld::restamp`] gives it its stamps.
    fn new(changed: bool, top: i32) -> Self {
        Self {
            changed,
            stamp: 0,
            block_stamp: 0,
            edits: Edits {
                whole: 0,
                places: Vec::new(),
            },
            top,
            levels: HashMap::new(),
        }
    }
}

impl MadeWorld {
    /// A world of the given seed with no chunk made yet.
    pub fn new(seed: WorldSeed) -> Self {
        Self {
            seed,
            tuning: Tuning::default(),
            registry: Arc::new(BlockRegistry::new()),
            blocks: BlockWorld::new(),
            chunks: HashMap::new(),
            touched: BTreeSet::new(),
            fluid_touched: BTreeSet::new(),
            leaf_touched: BTreeSet::new(),
            loaded_leaves: BTreeSet::new(),
            crops: BTreeSet::new(),
            ready: HashMap::new(),
            items: Vec::new(),
            next_item: 1,
            next_stamp: 1,
            focus: Vec::new(),
            layout: 0,
            restamped: std::collections::VecDeque::new(),
            restamped_from: 0,
            #[cfg(test)]
            made_from_seed: 0,
        }
    }

    /// A new world of the given seed, with the chunks around the place its
    /// player starts already made, so the player stands on ground from the
    /// first moment.
    pub fn new_world(seed: WorldSeed) -> Self {
        Self::new_tuned_world(seed, Tuning::default())
    }

    /// A new world as [`MadeWorld::new_world`] makes it, with the inputs of
    /// world generation set by `tuning`.
    pub fn new_tuned_world(seed: WorldSeed, tuning: Tuning) -> Self {
        let mut world = Self::new(seed);
        world.tuning = tuning;
        let start = chunk_of_feet(world.start_feet());
        for dz in -1..=1 {
            for dx in -1..=1 {
                world.make_chunk(start + IVec2::new(dx, dz));
            }
        }
        world
    }

    /// Where a new player of this world first stands: on top of the land at
    /// the start column world generation picks for the seed, moved to the
    /// nearest column clear of trees so the player never starts inside a
    /// trunk or a crown (issue #521). It does not
    /// need the chunk to be made.
    pub fn start_feet(&self) -> Vec3 {
        let (column, _) = spawn_column_tuned(self.seed, self.tuning);
        let (column, land) = clear_of_trees_tuned(self.seed, self.tuning, column);
        let ground = land.surface.max(land.sea_level);
        Vec3::new(
            column.x as f32 + 0.5,
            (ground + 1) as f32,
            column.y as f32 + 0.5,
        )
    }

    /// The seed the chunks are made from.
    pub fn seed(&self) -> WorldSeed {
        self.seed
    }

    /// The inputs of world generation the chunks are made with.
    pub fn tuning(&self) -> Tuning {
        self.tuning
    }

    /// Makes the world again with the inputs of world generation set by
    /// `tuning`: every made chunk is unloaded and made again from the seed
    /// with the new inputs, and every chunk made later uses them too.
    /// Changes made to the world, and the items lying in it, are lost.
    pub fn retune(&mut self, tuning: Tuning) {
        self.tuning = tuning;
        let made: HashSet<IVec2> = self.made_chunks().collect();
        self.follow(&HashSet::new());
        self.follow(&made);
    }

    /// The chunks that are made now, in no particular order.
    pub fn made_chunks(&self) -> impl ExactSizeIterator<Item = IVec2> + '_ {
        self.chunks.keys().copied()
    }

    /// Whether `chunk` is made now.
    pub fn is_made(&self, chunk: IVec2) -> bool {
        self.chunks.contains_key(&chunk)
    }

    /// Whether a made chunk's blocks were changed since it was made.
    pub fn is_changed(&self, chunk: IVec2) -> bool {
        self.chunks.get(&chunk).is_some_and(|made| made.changed)
    }

    /// The full id of the block at a place; `None` for air, for a place
    /// outside the world height and for a place in a chunk that is not made.
    pub fn block_id(&self, pos: IVec3) -> Option<&str> {
        if !self.is_made(BlockWorld::chunk_of(pos)) {
            return None;
        }
        let kind = self.blocks.get(pos).ok()?;
        (kind != AIR).then(|| self.registry.id(kind)).flatten()
    }

    /// Hands `each` the full id and the fluid level of every place of the
    /// box from `min` to `max`, both included, x fastest, then z, then y:
    /// what [`MadeWorld::block_id`] and [`MadeWorld::fluid_level`] tell of
    /// it, the level only for a place that holds a block. The blocks are
    /// read a chunk at a time, so a box of thousands of places looks up
    /// each chunk it touches once, not once for each place.
    pub fn read_box<'a>(
        &'a self,
        min: IVec3,
        max: IVec3,
        mut each: impl FnMut(Option<&'a str>, Option<u8>),
    ) {
        if min.x > max.x || min.y > max.y || min.z > max.z {
            return;
        }
        let (first, last) = (BlockWorld::chunk_of(min), BlockWorld::chunk_of(max));
        // The stored places and the fluid levels of each chunk the box
        // touches, row by row; `None` for a chunk that is not made or never
        // held a block.
        type Stored<'b> = (&'b [BlockKind], &'b HashMap<IVec3, u8>);
        let chunks: Vec<Option<Stored<'_>>> = (first.y..=last.y)
            .flat_map(|z| (first.x..=last.x).map(move |x| IVec2::new(x, z)))
            .map(|chunk| {
                let made = self.chunks.get(&chunk)?;
                let (kinds, _) = self.blocks.chunk_blocks(chunk)?;
                Some((kinds, &made.levels))
            })
            .collect();
        let across = chunks.len() / (first.y..=last.y).count().max(1);
        let width = CHUNK_WIDTH as usize;
        // For each x and each z of the box: the coordinate, the chunk's
        // place in the row or column of chunks, and the place in the chunk.
        let split =
            |coords: std::ops::RangeInclusive<i32>, first: i32| -> Vec<(i32, usize, usize)> {
                coords
                    .map(|c| {
                        let chunk = c.div_euclid(CHUNK_WIDTH).abs_diff(first) as usize;
                        (c, chunk, c.rem_euclid(CHUNK_WIDTH) as usize)
                    })
                    .collect()
            };
        let xs = split(min.x..=max.x, first.x);
        let zs = split(min.z..=max.z, first.y);
        for y in min.y..=max.y {
            let level = (LOWEST_LEVEL..=HIGHEST_LEVEL)
                .contains(&y)
                .then(|| (y - LOWEST_LEVEL) as usize * CHUNK_AREA);
            for &(z, chunk_z, in_z) in &zs {
                for &(x, chunk_x, in_x) in &xs {
                    let found = level.and_then(|level| {
                        let (kinds, levels) = chunks.get(chunk_z * across + chunk_x).copied()??;
                        let kind = kinds.get(level + in_z * width + in_x).copied()?;
                        let id = (kind != AIR).then(|| self.registry.id(kind)).flatten()?;
                        Some((id, levels))
                    });
                    let fluid = match found {
                        Some((_, levels)) if !levels.is_empty() => {
                            levels.get(&IVec3::new(x, y, z)).copied()
                        }
                        _ => None,
                    };
                    each(found.map(|(id, _)| id), fluid);
                }
            }
        }
    }

    /// Puts the block with full id `id` at a place of a made chunk. An id
    /// the world does not know yet is added, so a kind that is not present
    /// is kept (`specification/WORLD.md`, Saves).
    pub fn set_block(&mut self, pos: IVec3, id: &str) -> Result<(), SetBlockError> {
        self.set_block_with_states(pos, id, &NO_STATES)
    }

    /// The states of the block at a place: none for air, for a block that
    /// has none, outside the world height and in a chunk that is not made.
    pub fn block_states(&self, pos: IVec3) -> &BlockStates {
        if !self.is_made(BlockWorld::chunk_of(pos)) {
            return &NO_STATES;
        }
        self.blocks.states(pos).unwrap_or(&NO_STATES)
    }

    /// Puts the block with full id `id` and the states `states` at a place
    /// of a made chunk, as [`MadeWorld::set_block`] does.
    pub fn set_block_with_states(
        &mut self,
        pos: IVec3,
        id: &str,
        states: &BlockStates,
    ) -> Result<(), SetBlockError> {
        self.load_block(pos, id, states, None)?;
        self.touched.insert(pos.into());
        self.fluid_touched.insert(pos.into());
        self.leaf_touched.insert(pos.into());
        Ok(())
    }

    /// Puts a block a save held, with its states and its fluid level, at a
    /// place of a made chunk. Unlike a change in play, it wakes neither
    /// falling nor the fluids: the save held the world as it was.
    pub fn load_block(
        &mut self,
        pos: IVec3,
        id: &str,
        states: &BlockStates,
        level: Option<u8>,
    ) -> Result<(), SetBlockError> {
        let chunk = BlockWorld::chunk_of(pos);
        if !self.is_made(chunk) {
            return Err(SetBlockError::NotMade(chunk));
        }
        put(&mut self.registry, &mut self.blocks, pos, id, states)?;
        if Crop::from_id(id).is_some() {
            self.crops.insert(pos.into());
        } else {
            self.crops.remove(&pos.into());
        }
        if let Some(made) = self.chunks.get_mut(&chunk) {
            match level {
                Some(level) => made.levels.insert(pos, level),
                None => made.levels.remove(&pos),
            };
            if id != AIR_ID {
                made.top = made.top.max(pos.y);
            }
            made.changed = true;
        }
        self.restamp(chunk, Some(pos));
        Ok(())
    }

    /// The kind the world gives the block with full id `id`; an id not
    /// known yet is added, as [`MadeWorld::set_block`] adds it.
    pub fn kind_of(&mut self, id: &str) -> Result<BlockKind, SetBlockError> {
        kind_in(&mut self.registry, id)
    }

    /// Puts a whole chunk a save held into the made world at once, made or
    /// not, replacing what it held (issue #500): the kind of each place and
    /// the states of the places that have any, indexed as
    /// [`BlockWorld::chunk_blocks`] gives them, and the fluid level of each
    /// place that holds one, by the same index. The chunk is not made from
    /// the seed first. As [`MadeWorld::load_block`] does for one place, the
    /// chunk counts as changed, so it is kept again when it is unloaded, and
    /// it wakes neither falling nor the fluids. Its leaves are handed to leaf
    /// decay, as they may have lost their log before the save was made. Its
    /// neighbours are drawn again as for a chunk just made.
    pub fn load_chunk(
        &mut self,
        chunk: IVec2,
        blocks: Box<[BlockKind]>,
        states: std::collections::BTreeMap<usize, BlockStates>,
        levels: &[(usize, u8)],
    ) -> Result<(), SetBlockError> {
        let Some(corner) = BlockWorld::chunk_corner(chunk) else {
            return Err(SetBlockError::NotMade(chunk));
        };
        let leaves = self.registry.kind(leaves::ID);
        let place_of = |index: usize| place_in_chunk(corner, index);
        let loaded_leaves: Vec<IVec3> = leaves
            .map(|leaves| {
                blocks
                    .iter()
                    .enumerate()
                    .filter(|&(_, &kind)| kind == leaves)
                    .map(|(index, _)| place_of(index))
                    .collect()
            })
            .unwrap_or_default();
        let crop_kinds: Vec<BlockKind> = Crop::ALL
            .iter()
            .filter_map(|crop| self.registry.kind(crop.id()))
            .collect();
        let loaded_crops: Vec<IVec3> = blocks
            .iter()
            .enumerate()
            .filter(|(_, kind)| crop_kinds.contains(kind))
            .map(|(index, _)| place_of(index))
            .collect();
        let top = blocks
            .iter()
            .rposition(|&kind| kind != AIR)
            .map_or(LOWEST_LEVEL, |index| {
                LOWEST_LEVEL + (index / CHUNK_AREA) as i32
            });
        self.blocks
            .put_chunk(chunk, blocks, states)
            .map_err(SetBlockError::ChunkSize)?;
        let mut made = MadeChunk::new(true, top);
        // An index beyond the chunk would lie above the world and is left out.
        made.levels = levels
            .iter()
            .map(|&(index, level)| (place_of(index), level))
            .filter(|(pos, _)| pos.y <= HIGHEST_LEVEL)
            .collect();
        self.chunks.insert(chunk, made);
        self.loaded_leaves
            .extend(loaded_leaves.into_iter().map(<(i32, i32, i32)>::from));
        self.crops
            .retain(|&pos| BlockWorld::chunk_of(IVec3::from(pos)) != chunk);
        self.crops
            .extend(loaded_crops.into_iter().map(<(i32, i32, i32)>::from));
        self.restamp(chunk, None);
        Ok(())
    }

    /// The fluid level of the block at a place, if it holds a fluid with a
    /// level; `None` also for still water that world generation made.
    pub fn fluid_level(&self, pos: IVec3) -> Option<u8> {
        let made = self.chunks.get(&BlockWorld::chunk_of(pos))?;
        made.levels.get(&pos).copied()
    }

    /// The blocks of a made chunk as stored, with the registry that names
    /// their kinds, for copying the whole chunk at once (a save). `None` for
    /// a chunk that is not made; a made chunk of air only has no stored
    /// blocks.
    pub fn chunk_blocks(&self, chunk: IVec2) -> Option<ChunkBlocks<'_>> {
        self.is_made(chunk).then(|| ChunkBlocks {
            registry: &self.registry,
            stored: self.blocks.chunk_blocks(chunk),
        })
    }

    /// Each place that holds a fluid with a level, with its level, in no
    /// particular order.
    pub fn fluid_levels(&self) -> impl Iterator<Item = (IVec3, u8)> + '_ {
        self.chunks
            .values()
            .flat_map(|made| made.levels.iter().map(|(&pos, &level)| (pos, level)))
    }

    /// Whether a place lies in a made chunk and inside the world height.
    pub fn holds(&self, pos: IVec3) -> bool {
        self.is_made(BlockWorld::chunk_of(pos)) && (LOWEST_LEVEL..=HIGHEST_LEVEL).contains(&pos.y)
    }

    /// The stamp of a made chunk: it changes whenever a block the chunk's
    /// mesh shows changes. 0 for a chunk that is not made.
    pub fn chunk_stamp(&self, chunk: IVec2) -> u64 {
        self.chunks.get(&chunk).map_or(0, |made| made.stamp)
    }

    /// The block stamp of a made chunk: it changes whenever a block of the
    /// chunk, or one across its edge, changes, but not when a neighbouring
    /// chunk is only made or unloaded. 0 for a chunk that is not made.
    pub fn chunk_block_stamp(&self, chunk: IVec2) -> u64 {
        self.chunks.get(&chunk).map_or(0, |made| made.block_stamp)
    }

    /// The chunks the players stand in, from the last time they were
    /// followed.
    pub fn focus(&self) -> &[IVec2] {
        &self.focus
    }

    /// Sets the chunks the players stand in.
    fn set_focus(&mut self, focus: Vec<IVec2>) {
        if self.focus != focus {
            self.focus = focus;
            self.layout += 1;
        }
    }

    /// A number that changes whenever the drawable chunks or their order
    /// may change ([`MadeWorld::drawable_chunks`]): a chunk was made or
    /// unloaded, or the players moved into other chunks.
    pub fn layout(&self) -> u64 {
        self.layout
    }

    /// The newest stamp given to a chunk; 0 before any.
    pub fn latest_stamp(&self) -> u64 {
        self.next_stamp - 1
    }

    /// The chunks given a new stamp after `stamp`, each once, if the world
    /// still knows them all.
    pub fn restamped_since(&self, stamp: u64) -> Option<Vec<IVec2>> {
        if stamp < self.restamped_from {
            return None;
        }
        let mut chunks: Vec<IVec2> = self
            .restamped
            .iter()
            .rev()
            .take_while(|(at, _)| *at > stamp)
            .map(|(_, chunk)| *chunk)
            .collect();
        chunks.sort_by_key(|chunk| (chunk.y, chunk.x));
        chunks.dedup();
        Some(chunks)
    }

    /// The made chunks, nearest to a player first (issue #498), so the
    /// land around the player is drawn before the land far away.
    pub fn chunks_nearest_first(&self) -> Vec<IVec2> {
        let mut chunks: Vec<IVec2> = self.made_chunks().collect();
        chunks.sort_by_key(|&chunk| (nearness(chunk, &self.focus), chunk.y, chunk.x));
        chunks
    }

    /// How many chunks this world made from the seed so far.
    #[cfg(test)]
    pub(crate) fn made_from_seed(&self) -> usize {
        self.made_from_seed
    }

    /// The made chunks whose eight neighbours are made too, nearest to a
    /// player first: the chunks that are drawn (issue #675). A chunk is
    /// drawn once all the blocks its faces look at are there, so it is
    /// drawn once, not again as each neighbour comes; the ring of chunks
    /// made around the view ([`chunks_around`]) gives the chunks at the edge
    /// of the view their neighbours. A neighbour beyond the range of block
    /// coordinates is never made and does not hold a chunk back.
    pub fn drawable_chunks(&self) -> Vec<IVec2> {
        let there = |chunk: IVec2| self.is_made(chunk) || BlockWorld::chunk_corner(chunk).is_none();
        let mut chunks = self.chunks_nearest_first();
        chunks.retain(|&chunk| {
            (-1..=1).all(|dz| {
                (-1..=1).all(
                    |dx| match (chunk.x.checked_add(dx), chunk.y.checked_add(dz)) {
                        (Some(x), Some(z)) => there(IVec2::new(x, z)),
                        _ => true,
                    },
                )
            })
        });
        chunks
    }

    /// The places whose changes gave `chunk` a new stamp after `stamp`, if
    /// the world still knows them all (`DrawnWorld::changed_since`).
    pub fn changed_since(&self, chunk: IVec2, stamp: u64) -> Option<Vec<IVec3>> {
        let edits = &self.chunks.get(&chunk)?.edits;
        (stamp >= edits.whole).then(|| {
            edits
                .places
                .iter()
                .filter(|(at, _)| *at > stamp)
                .map(|(_, pos)| *pos)
                .collect()
        })
    }

    /// A world that holds only `chunk` and the made chunks around it, as
    /// this world holds them now: their blocks, states, fluid levels, tops
    /// and stamps, under the same ids, with the same players' chunks.
    /// Everything drawing the faces of `chunk` reads lies there, so they can
    /// be worked out from the copy on other cores while this world goes on
    /// (issue #750). The blocks and the ids are shared with this world until
    /// either changes them, so the copy costs little.
    pub fn copy_around(&self, chunk: IVec2) -> MadeWorld {
        let mut copy = MadeWorld::new(self.seed);
        copy.tuning = self.tuning;
        copy.registry = Arc::clone(&self.registry);
        for dz in -1..=1 {
            for dx in -1..=1 {
                let (Some(x), Some(z)) = (chunk.x.checked_add(dx), chunk.y.checked_add(dz)) else {
                    continue;
                };
                let near = IVec2::new(x, z);
                if let Some(made) = self.chunks.get(&near) {
                    copy.chunks.insert(near, made.clone());
                    copy.blocks.share_chunk(&self.blocks, near);
                }
            }
        }
        copy.focus = self.focus.clone();
        copy
    }

    /// A level at or above the highest block of a made chunk.
    pub fn chunk_top(&self, chunk: IVec2) -> i32 {
        self.chunks
            .get(&chunk)
            .map_or(LOWEST_LEVEL, |made| made.top)
    }

    /// Gives `chunk` a new stamp, and so do its made neighbours that touch
    /// `pos` (every made neighbour when `pos` is `None`), whose meshes show
    /// the faces beside it. A block change (`pos` given) also gives them a
    /// new block stamp; a chunk made or unloaded (`pos` is `None`) gives one
    /// only to itself, so its neighbours, which only gained or lost a
    /// neighbour, are drawn again later than new chunks (issue #498).
    fn restamp(&mut self, chunk: IVec2, pos: Option<IVec3>) {
        let mut chunks = vec![chunk];
        for side in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
            let touches = pos.is_none_or(|pos| {
                let beside = BlockWorld::chunk_of(pos + IVec3::new(side.x, 0, side.y));
                beside != chunk
            });
            if touches {
                chunks.push(chunk + side);
            }
        }
        if pos.is_none() {
            self.layout += 1;
        }
        for (index, beside) in chunks.into_iter().enumerate() {
            if let Some(made) = self.chunks.get_mut(&beside) {
                let stamp = self.next_stamp;
                self.restamped.push_back((stamp, beside));
                if self.restamped.len() > RESTAMPED_KEPT
                    && let Some((gone, _)) = self.restamped.pop_front()
                {
                    self.restamped_from = gone;
                }
                made.stamp = stamp;
                if pos.is_some() || index == 0 {
                    made.block_stamp = stamp;
                }
                self.next_stamp += 1;
                match pos {
                    Some(pos) => made.edits.add(stamp, pos),
                    None => {
                        made.edits = Edits {
                            whole: stamp,
                            places: Vec::new(),
                        }
                    }
                }
            }
        }
    }

    /// Takes the places changed since falling last looked.
    pub fn take_touched(&mut self) -> Vec<IVec3> {
        std::mem::take(&mut self.touched)
            .into_iter()
            .map(IVec3::from)
            .collect()
    }

    /// Whether a place changed since falling last looked.
    pub fn has_touched(&self) -> bool {
        !self.touched.is_empty()
    }

    /// Takes the places changed since the fluids last looked.
    pub fn take_fluid_touched(&mut self) -> Vec<IVec3> {
        std::mem::take(&mut self.fluid_touched)
            .into_iter()
            .map(IVec3::from)
            .collect()
    }

    /// Takes the places changed since leaf decay last looked.
    pub fn take_leaf_touched(&mut self) -> Vec<IVec3> {
        std::mem::take(&mut self.leaf_touched)
            .into_iter()
            .map(IVec3::from)
            .collect()
    }

    /// Every crop in the made chunks, in a fixed order.
    pub fn crop_places(&self) -> Vec<IVec3> {
        self.crops.iter().copied().map(IVec3::from).collect()
    }

    /// Takes the leaves a save put back since leaf decay last looked.
    pub fn take_loaded_leaves(&mut self) -> Vec<IVec3> {
        std::mem::take(&mut self.loaded_leaves)
            .into_iter()
            .map(IVec3::from)
            .collect()
    }

    /// The places that hold a fluid with a level.
    pub fn fluid_places(&self) -> Vec<IVec3> {
        let mut places: Vec<IVec3> = self.fluid_levels().map(|(pos, _)| pos).collect();
        places.sort_by_key(|pos| (pos.y, pos.z, pos.x));
        places
    }

    /// Puts `count` of the item `item` down at a place, as one lying item
    /// of its own at the middle of the bottom of the place, from where it
    /// falls to the ground: the drop of a block broken there.
    pub fn drop_item(&mut self, pos: IVec3, item: &str, count: u32) {
        self.drop_stack(pos, ItemStack::new(item, count));
    }

    /// Puts `stack` down at a place, as one lying item of its own at the
    /// middle of the bottom of the place, from where it falls to the ground:
    /// the drop of a block broken there, in the item's states.
    pub fn drop_stack(&mut self, pos: IVec3, stack: ItemStack) {
        let bottom = Vec3::new(pos.x as f32 + 0.5, pos.y as f32, pos.z as f32 + 0.5);
        self.put_item(bottom, stack, true);
    }

    /// Puts `stack` down as a lying item of its own with its bottom at
    /// `position`; it belongs to the chunk of that place.
    pub fn put_item(&mut self, position: Vec3, stack: ItemStack, can_pick_up: bool) {
        let chunk = BlockWorld::chunk_of(position.floor().as_ivec3());
        self.load_item(chunk, stack, position, Vec3::ZERO, 0);
        if let Some(item) = self.items.last_mut() {
            item.can_pick_up = can_pick_up;
        }
    }

    /// Puts an item a save held back down, as it lay in `chunk`. A stack of
    /// no items is left out.
    pub fn load_item(
        &mut self,
        chunk: IVec2,
        stack: ItemStack,
        position: Vec3,
        velocity: Vec3,
        ticks_lying: u32,
    ) {
        if stack.count == 0 {
            return;
        }
        let key = self.next_item;
        self.next_item += 1;
        self.items.push(LyingItem {
            key,
            chunk,
            stack,
            position,
            velocity,
            ticks_lying,
            can_pick_up: true,
        });
    }

    /// The items lying in the made chunks, each an item of its own.
    pub fn items(&self) -> &[LyingItem] {
        &self.items
    }

    /// The items lying in the made chunks, to change.
    pub fn items_mut(&mut self) -> &mut Vec<LyingItem> {
        &mut self.items
    }

    /// The items that belong to `chunk`.
    pub fn items_in(&self, chunk: IVec2) -> impl Iterator<Item = &LyingItem> + '_ {
        self.items.iter().filter(move |item| item.chunk == chunk)
    }

    /// Takes away every item that belongs to `chunk`.
    pub fn forget_items_in(&mut self, chunk: IVec2) {
        self.items.retain(|item| item.chunk != chunk);
    }

    /// Makes one chunk from the seed if it is not made yet.
    pub fn make_chunk(&mut self, chunk: IVec2) {
        if !self.is_made(chunk) {
            self.make(chunk);
        }
    }

    /// Makes every chunk of `wanted` that is not made yet and unloads every
    /// made chunk that is not in `wanted`. A chunk beyond the range of block
    /// coordinates is not part of the world and is never made.
    pub fn follow(&mut self, wanted: &HashSet<IVec2>) {
        let gone: Vec<IVec2> = self
            .made_chunks()
            .filter(|chunk| !wanted.contains(chunk))
            .collect();
        for chunk in gone {
            self.blocks.remove_chunk(chunk);
            self.chunks.remove(&chunk);
            self.forget_places_in(chunk);
            self.items.retain(|item| item.chunk != chunk);
            self.restamp(chunk, None);
        }
        let mut missing: Vec<IVec2> = wanted
            .iter()
            .copied()
            .filter(|&chunk| !self.is_made(chunk))
            .collect();
        // The order does not change any chunk; a fixed one keeps the work the
        // same from run to run.
        missing.sort_by_key(|chunk| (chunk.y, chunk.x));
        self.make_all(&missing);
    }

    /// Forgets the places of `chunk` that falling, the fluids and leaf decay
    /// have still to look at: the chunk is unloaded.
    fn forget_places_in(&mut self, chunk: IVec2) {
        let outside = |&pos: &(i32, i32, i32)| BlockWorld::chunk_of(IVec3::from(pos)) != chunk;
        for places in [
            &mut self.touched,
            &mut self.fluid_touched,
            &mut self.leaf_touched,
            &mut self.loaded_leaves,
            &mut self.crops,
        ] {
            places.retain(outside);
        }
    }

    /// Makes the chunks `chunks` from the seed, each on a core of its own
    /// where the processor has several (issue #674): making a chunk reads
    /// only the seed and the tuning, so the chunks are made apart and then
    /// put into the world one after another, in the order given. The
    /// chunks are the same whichever core made them.
    fn make_all(&mut self, chunks: &[IVec2]) {
        let (seed, tuning) = (self.seed, self.tuning);
        // The chunks already made on other cores are put in as they are
        // (issue #702); the rest are made now.
        let mut ready = Vec::new();
        let mut missing = Vec::new();
        for &chunk in chunks {
            match self.ready.remove(&chunk) {
                Some((by, with, made)) if by == seed && with == tuning => ready.push((chunk, made)),
                _ => missing.push(chunk),
            }
        }
        let made: Vec<Option<SeedChunk>> = match bevy::tasks::ComputeTaskPool::try_get() {
            Some(pool) if missing.len() > 1 => pool.scope(|scope| {
                for &chunk in &missing {
                    scope.spawn(async move { SeedChunk::make(seed, &tuning, chunk) });
                }
            }),
            _ => missing
                .iter()
                .map(|&chunk| SeedChunk::make(seed, &tuning, chunk))
                .collect(),
        };
        let made = missing
            .iter()
            .copied()
            .zip(made)
            .filter_map(|(chunk, made)| made.map(|made| (chunk, made)));
        let mut all: Vec<(IVec2, SeedChunk)> = ready.into_iter().chain(made).collect();
        // In the order given, whichever way each was made.
        all.sort_by_key(|(chunk, _)| chunks.iter().position(|c| c == chunk));
        for (chunk, made) in all {
            self.put_seed_chunk(chunk, made);
        }
    }

    /// Takes the chunk `made`, made from the seed `seed` with `tuning` on
    /// another core, to put into the world when it is wanted (issue
    /// #702). A chunk made already, or one made with another seed or
    /// tuning, is dropped.
    pub(crate) fn offer(&mut self, chunk: IVec2, seed: WorldSeed, tuning: Tuning, made: SeedChunk) {
        if !self.is_made(chunk) && seed == self.seed && tuning == self.tuning {
            self.ready.insert(chunk, (seed, tuning, made));
        }
    }

    /// Whether the chunk `chunk` is made on another core and waits to be
    /// put into the world.
    pub(crate) fn is_ready(&self, chunk: IVec2) -> bool {
        self.ready.contains_key(&chunk)
    }

    /// Lets go of the chunks made on other cores that are no longer
    /// wanted, or were put into the world another way, as from a save.
    fn drop_ready_except(&mut self, wanted: &HashSet<IVec2>) {
        let made: HashSet<IVec2> = self.chunks.keys().copied().collect();
        self.ready
            .retain(|chunk, _| wanted.contains(chunk) && !made.contains(chunk));
    }

    /// The seed and tuning the chunks of this world are made with.
    pub(crate) fn making(&self) -> (WorldSeed, Tuning) {
        (self.seed, self.tuning)
    }

    /// Makes one chunk from the seed.
    fn make(&mut self, chunk: IVec2) {
        self.make_all(&[chunk]);
    }

    /// Puts the chunk `made`, made from the seed, into the world as a whole
    /// chunk, the way a saved chunk is put back: putting each of the
    /// chunk's thousands of blocks into the world by itself looked its chunk
    /// up again for every block, and that made making a chunk cost several
    /// milliseconds of the frame.
    fn put_seed_chunk(&mut self, chunk: IVec2, made: SeedChunk) {
        #[cfg(test)]
        {
            self.made_from_seed += 1;
        }
        let SeedChunk {
            ids,
            places,
            states,
            top,
        } = made;
        // The kind of each id world generation named: it names only a few,
        // each for thousands of places. An id that cannot be added stays
        // air, with a warning.
        let kinds: Vec<BlockKind> = ids
            .iter()
            .map(|id| {
                kind_in(&mut self.registry, id).unwrap_or_else(|error| {
                    warn!("chunk {chunk}: block {id} is not made: {error}");
                    AIR
                })
            })
            .collect();
        let places: Box<[BlockKind]> = places
            .iter()
            .map(|&id| match id {
                0 => AIR,
                id => kinds.get(usize::from(id) - 1).copied().unwrap_or(AIR),
            })
            .collect();
        if let Err(error) = self.blocks.put_chunk(chunk, places, states) {
            warn!("chunk {chunk} is not made: a chunk of {} places", error.0);
            return;
        }
        self.chunks.insert(chunk, MadeChunk::new(false, top));
        self.restamp(chunk, None);
    }
}

/// A chunk made from the seed and not yet put into the world: for each
/// place, 0 for air or one more than the index in `ids` of the block world
/// generation put there, the states of the logs and leaves it put (their
/// tree type; the logs of its trees stand upright), and a level at or above
/// its highest block. Only places inside the chunk are written, so no chunk
/// changes another.
#[derive(Debug, Clone)]
pub(crate) struct SeedChunk {
    ids: Vec<&'static str>,
    places: Vec<u16>,
    states: BTreeMap<usize, BlockStates>,
    top: i32,
}

impl SeedChunk {
    /// The chunk `chunk` of the world of `seed`, made with `tuning`. `None`
    /// for a chunk beyond the range of block coordinates.
    fn make(seed: WorldSeed, tuning: &Tuning, chunk: IVec2) -> Option<Self> {
        let columns = BlockWorld::chunk_columns(chunk)?;
        let mut made = Self {
            ids: Vec::new(),
            places: vec![0; CHUNK_PLACES],
            states: BTreeMap::new(),
            top: LOWEST_LEVEL,
        };
        // The id before: a column is mostly long runs of one block, and the
        // same id is mostly the same text in memory.
        let mut last: Option<(&'static str, u16)> = None;
        generate_tuned(seed, tuning, &columns, LOWEST_LEVEL, |pos, block| {
            let Generated { id, tree } = block;
            if BlockWorld::chunk_of(pos) != chunk {
                return;
            }
            made.top = made.top.max(pos.y);
            let Some(index) = BlockWorld::place_index(pos) else {
                let error = SetBlockError::Outside(OutsideWorld(pos));
                warn!("chunk {chunk}: block {id} at {pos} is not made: {error}");
                return;
            };
            let number = match last {
                Some((known, number)) if std::ptr::eq(known, id) => number,
                _ => match made.ids.iter().position(|known| *known == id) {
                    Some(at) => u16::try_from(at + 1).unwrap_or(0),
                    None => {
                        made.ids.push(id);
                        u16::try_from(made.ids.len()).unwrap_or(0)
                    }
                },
            };
            last = Some((id, number));
            if let Some(place) = made.places.get_mut(index) {
                *place = number;
            }
            match tree.map(|tree| generated_states(id, tree)) {
                Some(Ok(found)) => {
                    made.states.insert(index, found);
                }
                Some(Err(error)) => {
                    warn!("chunk {chunk}: block {id} at {pos} has no tree type: {error}");
                    made.states.remove(&index);
                }
                None => {
                    made.states.remove(&index);
                }
            }
        });
        Some(made)
    }
}

/// The place of the index `index` of a chunk whose corner is `corner`, the
/// index as [`BlockWorld::chunk_blocks`] gives it: x fastest, then z, then y.
fn place_in_chunk(corner: IVec2, index: usize) -> IVec3 {
    let width = CHUNK_WIDTH as usize;
    let y = LOWEST_LEVEL + (index / CHUNK_AREA) as i32;
    let z = ((index / width) % width) as i32;
    let x = (index % width) as i32;
    IVec3::new(corner.x + x, y, corner.y + z)
}

/// How many changed places a chunk keeps for drawing. Drawing looks at them
/// every frame, so only a world that changes very fast within one frame
/// runs over it; then the chunk is drawn again as a whole.
const MOST_EDITS: usize = 256;

/// The changes that gave a chunk its stamps since it was last given one as
/// a whole: when it was made, or a neighbour came or went.
#[derive(Debug, Clone)]
struct Edits {
    /// The stamp from which on every change is known: drawing at an older
    /// stamp must draw the whole chunk again.
    whole: u64,
    /// Each change after `whole`, with the stamp it gave.
    places: Vec<(u64, IVec3)>,
}

impl Edits {
    /// Notes the change at `pos` that gave the chunk the stamp `stamp`,
    /// forgetting the older half when too many are kept.
    fn add(&mut self, stamp: u64, pos: IVec3) {
        self.places.push((stamp, pos));
        if self.places.len() > MOST_EDITS {
            let forgotten = self.places.len() / 2;
            self.whole = self.places[forgotten - 1].0;
            self.places.drain(..forgotten);
        }
    }
}

/// Puts the block `id` with the states `states` at a place: the one way a
/// block gets into the made world, whether world generation made it, a
/// player placed it or a save held it. An id not known yet is added.
fn put(
    registry: &mut Arc<BlockRegistry>,
    blocks: &mut BlockWorld,
    pos: IVec3,
    id: &str,
    states: &BlockStates,
) -> Result<(), SetBlockError> {
    let kind = kind_in(registry, id)?;
    blocks
        .set_with_states(pos, kind, states.clone())
        .map_err(SetBlockError::Outside)
}

/// The states of a log or leaves block that world generation made with the
/// tree type `tree`: the tree type, and for a log the upright orientation of
/// a grown tree (`specification/BLOCKS.md`, Trees, Log orientation).
fn generated_states(
    id: &str,
    tree: TreeType,
) -> Result<BlockStates, crate::blocks::state::StateError> {
    let states = BlockStates::new().with(TREE_TYPE, tree.state_value())?;
    if id == WoodKind::Log.id() {
        states.with(ORIENTATION, LogAxis::Y.state_value())
    } else {
        Ok(states)
    }
}

/// The kind `registry` gives the block `id`; an id not known yet is added.
/// Only adding one changes the registry, so a registry shared with a copy
/// of the world is copied only then.
fn kind_in(registry: &mut Arc<BlockRegistry>, id: &str) -> Result<BlockKind, SetBlockError> {
    match registry.kind(id) {
        Some(kind) => Ok(kind),
        None => Arc::make_mut(registry)
            .register(id)
            .map_err(SetBlockError::Kind),
    }
}

/// Why a block could not be put into the made world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetBlockError {
    /// The chunk of the place is not made.
    NotMade(IVec2),
    /// The place is outside the world height.
    Outside(OutsideWorld),
    /// The block kind cannot be added.
    Kind(RegistryError),
    /// A whole chunk was given with a wrong number of places.
    ChunkSize(WrongChunkSize),
}

impl fmt::Display for SetBlockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SetBlockError::NotMade(chunk) => write!(f, "chunk {chunk} is not made"),
            SetBlockError::Outside(error) => write!(f, "{error}"),
            SetBlockError::Kind(error) => write!(f, "{error}"),
            SetBlockError::ChunkSize(WrongChunkSize(places)) => {
                write!(f, "a chunk of {places} places is not a whole chunk")
            }
        }
    }
}

/// The chunk that holds a player whose feet are at `feet`.
pub fn chunk_of_feet(feet: Vec3) -> IVec2 {
    // `as` turns a value beyond the range of i32 into its nearest end, so a
    // player far out stands in the last chunk, never in a wrong one.
    BlockWorld::chunk_of(IVec3::new(feet.x.floor() as i32, 0, feet.z.floor() as i32))
}

/// The chunks that are made for a player in chunk `centre`: the larger of
/// the squares of the view distance and of the simulation distance, centred
/// on `centre`, and one ring of chunks around it. The ring is made but not
/// drawn: it lets every shown chunk be drawn once, with all its neighbours
/// there (issue #675; [`MadeWorld::drawable_chunks`]). Chunks beyond the
/// range of block coordinates are left out.
pub fn chunks_around(centre: IVec2, settings: DistanceSettings) -> Vec<IVec2> {
    let half = settings.view.side().max(settings.simulation.side()) / 2 + 1;
    (-half..=half)
        .flat_map(|dz| (-half..=half).map(move |dx| (dx, dz)))
        .filter_map(|(dx, dz)| {
            Some(IVec2::new(
                centre.x.checked_add(dx)?,
                centre.y.checked_add(dz)?,
            ))
        })
        .filter(|&chunk| BlockWorld::chunk_corner(chunk).is_some())
        .collect()
}

/// How many chunks are made at once beyond the chunks the players need at
/// once (issues #498, #674 and #702). The chunk each player stands in and
/// the eight around it are always made in the frame, so no player stands or
/// walks in a chunk that is not made; the rest of the view, nearest first,
/// is made on other cores, across frames, up to `chunks` at a time, and
/// each finished chunk is put into the world in the frame after it is
/// done. Where there are no other cores to make them on, a frame makes up
/// to `chunks` of them itself.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MakeBudget {
    /// The most chunks under way at once beyond the needed ones.
    pub chunks: usize,
}

impl Default for MakeBudget {
    /// Eight chunks: enough to keep the cores the engine gives to work in
    /// the background busy, few enough that the chunks made for a view
    /// left behind are not many. Placeholder number; no spec sets it.
    fn default() -> Self {
        Self { chunks: 8 }
    }
}

/// The chunks being made from the seed on other cores, across frames
/// (issue #702), each with the seed and tuning it is made with.
#[derive(Resource, Default)]
pub struct ChunksUnderWay {
    tasks: HashMap<IVec2, (WorldSeed, Tuning, Task<Option<SeedChunk>>)>,
}

impl ChunksUnderWay {
    /// Whether `chunk` is being made.
    pub fn holds(&self, chunk: IVec2) -> bool {
        self.tasks.contains_key(&chunk)
    }

    /// How many chunks are being made.
    pub fn len(&self) -> usize {
        self.tasks.len()
    }

    /// Whether no chunk is being made.
    pub fn is_empty(&self) -> bool {
        self.tasks.is_empty()
    }

    /// Hands the chunks that are done to `world`, which puts them in when
    /// they are wanted.
    fn collect(&mut self, world: &mut MadeWorld) {
        let done: Vec<IVec2> = self
            .tasks
            .iter()
            .filter(|(_, (_, _, task))| task.is_finished())
            .map(|(chunk, _)| *chunk)
            .collect();
        for chunk in done {
            if let Some((seed, tuning, task)) = self.tasks.remove(&chunk)
                && let Some(made) = bevy::tasks::block_on(task)
            {
                world.offer(chunk, seed, tuning, made);
            }
        }
    }

    /// Starts making `chunks` of `world` on other cores, in their order,
    /// while fewer than `most` are under way.
    fn start(
        &mut self,
        pool: &AsyncComputeTaskPool,
        world: &MadeWorld,
        chunks: &[IVec2],
        most: usize,
    ) {
        let (seed, tuning) = world.making();
        for &chunk in chunks {
            if self.tasks.len() >= most {
                break;
            }
            if self.holds(chunk) || world.is_made(chunk) || world.is_ready(chunk) {
                continue;
            }
            let task = pool.spawn(async move { SeedChunk::make(seed, &tuning, chunk) });
            self.tasks.insert(chunk, (seed, tuning, task));
        }
    }

    /// Stops making the chunks that are not in `wanted`, or that are made
    /// with another seed or tuning than `world`'s.
    fn keep_only(&mut self, wanted: &HashSet<IVec2>, world: &MadeWorld) {
        let making = world.making();
        self.tasks.retain(|chunk, (seed, tuning, _)| {
            wanted.contains(chunk) && (*seed, *tuning) == making
        });
    }
}

/// How near `chunk` is to the nearest of the chunks `centres`: first the
/// ring it lies on (the larger of the distances along x and z), then the
/// square of the straight distance, so the sides of a ring come before its
/// corners. Computed in 64 bits, so chunks at the ends of the coordinates
/// do not overflow.
pub fn nearness(chunk: IVec2, centres: &[IVec2]) -> (i64, i64) {
    centres
        .iter()
        .map(|centre| {
            let dx = (i64::from(chunk.x) - i64::from(centre.x)).abs();
            let dz = (i64::from(chunk.y) - i64::from(centre.y)).abs();
            (dx.max(dz), dx * dx + dz * dz)
        })
        .min()
        .unwrap_or((0, 0))
}

/// Makes and unloads the chunks of the made world around the players while
/// the player is in the world. The world area adds it.
pub struct ChunkStreamingPlugin;

impl Plugin for ChunkStreamingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DistanceSettings>()
            .init_resource::<MakeBudget>()
            .init_resource::<ChunksUnderWay>()
            // Before play starts, so that the world is there when the
            // player is put into it.
            .add_systems(OnExit(AppState::MainMenu), start_made_world)
            // While the in-game menu pauses the world, no chunk is made or
            // unloaded; streaming goes on where it stood when play resumes.
            // The two distances are the player's settings, at start and
            // whenever the settings page changes them.
            .add_systems(
                Update,
                follow_settings
                    .run_if(resource_exists_and_changed::<Settings>)
                    .before(follow_players),
            )
            .add_systems(
                Update,
                follow_players
                    // A player put back at the spawn point is followed in
                    // the same frame, before the next tick walks them.
                    .after(crate::player::death::ReturnsToWorld)
                    .run_if(playing)
                    .run_if(resource_exists::<MadeWorld>),
            )
            .add_systems(OnExit(AppState::InGame), forget_made_world);
    }
}

/// Starts the made world as the player leaves the menu for play. A world
/// that is already there, opened from its save or with a seed chosen
/// before, is kept; otherwise this is a new world: it gets a random seed
/// (`specification/WORLD.md`, Seeds and generation), which the world keeps
/// and its save stores, and the chunks where its player starts are made
/// from that seed.
fn start_made_world(mut commands: Commands, existing: Option<Res<MadeWorld>>) {
    if existing.is_some() {
        return;
    }
    match WorldSeed::random() {
        Ok(seed) => commands.insert_resource(MadeWorld::new_world(seed)),
        Err(error) => error!("no world is made: {error}"),
    }
}

/// The made world does not outlast the player's stay in it.
fn forget_made_world(mut commands: Commands) {
    commands.remove_resource::<MadeWorld>();
}

/// Takes the view distance, and the simulation distance that follows it,
/// from the player's settings. The chunks around the players then follow
/// the new distances: a lower view distance unloads the chunks beyond it,
/// which are then no longer drawn, and a higher one makes and draws more.
fn follow_settings(settings: Res<Settings>, mut distances: ResMut<DistanceSettings>) {
    let wanted = DistanceSettings::of(&settings);
    if *distances != wanted {
        *distances = wanted;
    }
}

/// Makes the chunks around every player and unloads the chunks no player
/// needs any more. While saving runs, the chunk store keeps the changed
/// chunks that are unloaded and puts saved chunks back as they are made.
///
/// Chunks no player needs are unloaded at once, and the chunk each player
/// stands in and the eight around it are made at once; the other chunks are
/// made nearest first on other cores, across frames, within the
/// [`MakeBudget`], and put in as they are done (issues #498 and #702), so
/// neither the frames nor the frame rate hold them up. The web version has no
/// other cores: there each frame makes up to the budget of them itself. While
/// they wait, the land that is made is shown and the player walks on it; a
/// player cannot reach a chunk that is not made, since walking leaves a chunk
/// only into one of the eight around it, and the one move that jumps, the
/// return to the spawn point after death, runs before this system
/// (`ReturnsToWorld`).
fn follow_players(
    players: Query<&Body>,
    settings: Res<DistanceSettings>,
    budget: Res<MakeBudget>,
    mut under_way: ResMut<ChunksUnderWay>,
    mut world: ResMut<MadeWorld>,
    mut store: Option<ResMut<ChunkStore>>,
) {
    // A world with no player in it yet keeps the chunks it has: those of a
    // new world's start are made before its player is put in.
    if players.is_empty() {
        return;
    }
    let mut centres: Vec<IVec2> = players
        .iter()
        .map(|body| chunk_of_feet(body.feet))
        .collect();
    centres.sort_by_key(|chunk| (chunk.y, chunk.x));
    centres.dedup();
    if world.focus() != centres.as_slice() {
        world.set_focus(centres.clone());
    }
    let wanted: HashSet<IVec2> = centres
        .iter()
        .flat_map(|&centre| chunks_around(centre, *settings))
        .collect();
    if wanted.len() == world.made_chunks().len() && wanted.iter().all(|&c| world.is_made(c)) {
        if !under_way.is_empty() {
            under_way.keep_only(&wanted, &world);
        }
        return;
    }
    // The chunks done on other cores since the last frame; handing them
    // over changes nothing that is drawn.
    under_way.collect(world.bypass_change_detection());
    let mut follow = |world: &mut MadeWorld, step: &HashSet<IVec2>| match store.as_deref_mut() {
        Some(store) => store.follow(world, step),
        None => world.follow(step),
    };
    // First: unload what no player needs and make what the players need at
    // once.
    let mut step: HashSet<IVec2> = world
        .made_chunks()
        .filter(|chunk| wanted.contains(chunk))
        .chain(
            wanted
                .iter()
                .copied()
                .filter(|&chunk| nearness(chunk, &centres).0 <= 1),
        )
        .collect();
    follow(&mut world, &step);
    // Then the rest, nearest first: those done on other cores are put in
    // now, and the next are started there (issue #702). Without other
    // cores, as many as the budget allows are made in this frame, side by
    // side.
    under_way.keep_only(&wanted, &world);
    world.bypass_change_detection().drop_ready_except(&wanted);
    let mut waiting: Vec<IVec2> = wanted.difference(&step).copied().collect();
    if waiting.is_empty() {
        return;
    }
    waiting.sort_by_key(|&chunk| (nearness(chunk, &centres), chunk.y, chunk.x));
    let Some(pool) = background_pool() else {
        step.extend(waiting.into_iter().take(budget.chunks.max(1)));
        follow(&mut world, &step);
        return;
    };
    let ready: Vec<IVec2> = waiting
        .iter()
        .copied()
        .filter(|&chunk| world.is_ready(chunk))
        .collect();
    if !ready.is_empty() {
        step.extend(ready);
        follow(&mut world, &step);
    }
    under_way.start(pool, &world, &waiting, budget.chunks.max(1));
}

/// The pool of other cores that makes chunks, or `None` in the web version:
/// it has no other cores, and a task handed to the pool there runs only when
/// the browser gets control back, so a frame makes the chunks itself, up to
/// the budget (issue #702).
fn background_pool() -> Option<&'static AsyncComputeTaskPool> {
    if cfg!(target_arch = "wasm32") {
        None
    } else {
        AsyncComputeTaskPool::try_get()
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::world::block_world::{CHUNK_WIDTH, HIGHEST_LEVEL};
    use crate::world::simulation::ChunkDistance;
    use crate::worldgen::generate_blocks;

    /// The bedrock id (`game-mechanics/BLOCKS.md`, Ids).
    const BEDROCK_ID: &str = "wanderlands:bedrock";

    /// Every choice of each distance (`game-mechanics/WORLD.md`,
    /// Simulation distance).
    const CHOICES: [ChunkDistance; 12] = ChunkDistance::ALL;

    fn seed() -> WorldSeed {
        WorldSeed::chosen(0x5eed)
    }

    fn around(centre: IVec2, settings: DistanceSettings) -> HashSet<IVec2> {
        chunks_around(centre, settings).into_iter().collect()
    }

    /// A world that followed a player through the given chunks, in order.
    fn walked(path: &[IVec2], settings: DistanceSettings) -> MadeWorld {
        let mut world = MadeWorld::new(seed());
        for &centre in path {
            world.follow(&around(centre, settings));
        }
        world
    }

    /// Every block of a chunk, by id, from level 0 to the highest level.
    fn chunk_blocks(world: &MadeWorld, chunk: IVec2) -> Vec<Option<String>> {
        let columns = BlockWorld::chunk_columns(chunk).unwrap_or_default();
        assert_eq!(columns.len(), 256, "chunk {chunk} has 16 by 16 columns");
        columns
            .iter()
            .flat_map(|c| (LOWEST_LEVEL..=HIGHEST_LEVEL).map(move |y| IVec3::new(c.x, y, c.y)))
            .map(|pos| world.block_id(pos).map(str::to_owned))
            .collect()
    }

    // Issue #674: the chunks a frame makes are made side by side on the
    // processor's cores; they are the very chunks made one after another,
    // with the same blocks, states and tops, whatever core made each.
    #[test]
    fn chunks_made_side_by_side_are_the_chunks_made_one_by_one() {
        bevy::tasks::ComputeTaskPool::get_or_init(bevy::tasks::TaskPool::default);
        // Six chunks: more than one for each core to take, each with a
        // neighbour made on another.
        let chunks: HashSet<IVec2> = (0..=1)
            .flat_map(|z| (-1..=1).map(move |x| IVec2::new(x, z)))
            .collect();
        let mut together = MadeWorld::new(seed());
        together.follow(&chunks);
        let mut alone = MadeWorld::new(seed());
        let mut order: Vec<IVec2> = chunks.iter().copied().collect();
        order.sort_by_key(|chunk| (std::cmp::Reverse(chunk.x), chunk.y));
        for chunk in order {
            alone.make_chunk(chunk);
        }
        for &chunk in &chunks {
            assert_eq!(
                chunk_blocks(&together, chunk),
                chunk_blocks(&alone, chunk),
                "blocks of {chunk}"
            );
            assert_eq!(together.chunk_top(chunk), alone.chunk_top(chunk), "{chunk}");
            let corner = BlockWorld::chunk_corner(chunk).unwrap_or_default();
            for x in 0..CHUNK_WIDTH {
                for z in 0..CHUNK_WIDTH {
                    for y in LOWEST_LEVEL..=together.chunk_top(chunk) {
                        let pos = IVec3::new(corner.x + x, y, corner.y + z);
                        assert_eq!(
                            together.block_states(pos),
                            alone.block_states(pos),
                            "states at {pos}"
                        );
                    }
                }
            }
        }
    }

    // Issue #675: while the land loads and while the player walks, each
    // shown chunk is drawn once. A drawing redraws a chunk when it is new to
    // the drawn chunks or its stamp changed since it was drawn, as the
    // drawing of the world does; the chunks are made one at a time, nearest
    // first, as streaming makes them.
    #[test]
    fn walking_draws_each_shown_chunk_once() {
        // The smallest view distance: the chunks around the view are made
        // and drawn in the same way at every distance.
        let view = ChunkDistance::of_chunks(9);
        let settings = DistanceSettings {
            simulation: view,
            view,
        };
        let mut world = MadeWorld::new(seed());
        let mut drawn: HashMap<IVec2, u64> = HashMap::new();
        let mut ever: HashSet<IVec2> = HashSet::new();
        let mut draws = 0;
        let mut draw = |world: &MadeWorld| {
            let shown = world.drawable_chunks();
            drawn.retain(|chunk, _| shown.contains(chunk));
            for chunk in shown {
                let stamp = world.chunk_stamp(chunk);
                if drawn.get(&chunk) != Some(&stamp) {
                    draws += 1;
                    ever.insert(chunk);
                    drawn.insert(chunk, stamp);
                }
            }
        };
        for step in 0..8 {
            let centre = IVec2::new(step, step / 2);
            world.set_focus(vec![centre]);
            let wanted: HashSet<IVec2> = chunks_around(centre, settings).into_iter().collect();
            let mut made: HashSet<IVec2> = world
                .made_chunks()
                .filter(|chunk| wanted.contains(chunk))
                .collect();
            world.follow(&made);
            let mut waiting: Vec<IVec2> = wanted.difference(&made).copied().collect();
            waiting.sort_by_key(|&chunk| (nearness(chunk, &[centre]), chunk.y, chunk.x));
            for chunk in waiting {
                made.insert(chunk);
                world.follow(&made);
                draw(&world);
            }
            draw(&world);
        }
        let shown = ever.len();
        assert!(
            shown > view.chunks() as usize,
            "the walk shows new chunks: {shown}"
        );
        assert_eq!(draws, shown, "{draws} drawings for {shown} chunks shown");
    }

    // Issue #675: the ring made around the view is not drawn; every chunk of
    // the view is.
    #[test]
    fn the_view_is_drawn_and_the_ring_around_it_is_only_made() {
        let view = ChunkDistance::of_chunks(81);
        let settings = DistanceSettings {
            simulation: view,
            view,
        };
        let mut world = MadeWorld::new(seed());
        world.set_focus(vec![IVec2::ZERO]);
        world.follow(&chunks_around(IVec2::ZERO, settings).into_iter().collect());
        let shown: HashSet<IVec2> = world.drawable_chunks().into_iter().collect();
        let half = view.side() / 2;
        let in_view: HashSet<IVec2> = (-half..=half)
            .flat_map(|z| (-half..=half).map(move |x| IVec2::new(x, z)))
            .collect();
        assert_eq!(shown, in_view);
        assert_eq!(world.made_chunks().len(), (view.side() as usize + 2).pow(2));
    }

    // Issue #676: the chunks near a player keep their faces once drawn,
    // where blocks change most; the chunks farther out do not.
    #[test]
    fn only_the_chunks_near_a_player_keep_their_faces() {
        use crate::render::flat_world::DrawnWorld;
        let mut world = MadeWorld::new(seed());
        world.set_focus(vec![IVec2::new(4, -1)]);
        for (chunk, kept) in [
            (IVec2::new(4, -1), true),
            (IVec2::new(6, -3), true),
            (IVec2::new(2, 1), true),
            (IVec2::new(7, -1), false),
            (IVec2::new(4, 2), false),
            (IVec2::new(-10, 9), false),
        ] {
            assert_eq!(DrawnWorld::keeps_faces(&world, chunk), kept, "{chunk}");
        }
    }

    // Acceptance: chunks are made around the player, and each made chunk is
    // whole: every one of its 16 by 16 columns has the bedrock floor. The
    // 25 chunks of the view and the ring around them are made (issue #675).
    #[test]
    fn the_chunks_around_the_player_are_made_with_every_column() {
        let centre = IVec2::new(3, -2);
        let world = walked(&[centre], DistanceSettings::default());
        assert_eq!(world.made_chunks().len(), 49, "7 by 7 chunks to start");
        for chunk in world.made_chunks() {
            let apart = (chunk - centre).abs();
            assert!(apart.x <= 3 && apart.y <= 3, "{chunk} is around {centre}");
            for column in BlockWorld::chunk_columns(chunk).unwrap_or_default() {
                let floor = IVec3::new(column.x, LOWEST_LEVEL, column.y);
                assert_eq!(world.block_id(floor), Some(BEDROCK_ID), "floor at {floor}");
            }
        }
    }

    // Acceptance: the made area holds every chunk within the view distance
    // and every chunk within the simulation distance, for every choice of
    // each, and the ring of chunks around them (issue #675), and no chunk
    // beyond. Checked against `reaches`, the rule of the simulation
    // distance.
    #[test]
    fn the_made_area_covers_the_view_and_the_simulation_distance() {
        let centre = IVec2::new(-1, 4);
        let player = IVec3::new(centre.x * CHUNK_WIDTH + 5, 70, centre.y * CHUNK_WIDTH + 9);
        for view in CHOICES {
            for simulation in CHOICES {
                let settings = DistanceSettings { simulation, view };
                let made = around(centre, settings);
                for x in -15..=15 {
                    for z in -15..=15 {
                        let chunk = centre + IVec2::new(x, z);
                        let reached = |chunk: IVec2| {
                            let place = IVec3::new(chunk.x * CHUNK_WIDTH, 0, chunk.y * CHUNK_WIDTH);
                            view.reaches(player, place) || simulation.reaches(player, place)
                        };
                        let needed = (-1..=1)
                            .any(|dz| (-1..=1).any(|dx| reached(chunk + IVec2::new(dx, dz))));
                        assert_eq!(
                            made.contains(&chunk),
                            needed,
                            "view {view:?}, simulation {simulation:?}, chunk {chunk}"
                        );
                    }
                }
            }
        }
    }

    // Acceptance: chunks the player left behind are unloaded, and the chunks
    // around the player's new place are made.
    #[test]
    fn chunks_left_behind_are_unloaded() {
        let settings = DistanceSettings::default();
        let start = IVec2::ZERO;
        let later = IVec2::new(3, 0);
        let world = walked(&[start, later], settings);
        assert_eq!(
            world.made_chunks().collect::<HashSet<_>>(),
            around(later, settings)
        );
        let left = IVec2::new(-2, 0);
        assert!(!world.is_made(left), "{left} was left behind");
        let floor = IVec3::new(left.x * CHUNK_WIDTH, LOWEST_LEVEL, 0);
        assert_eq!(
            world.block_id(floor),
            None,
            "an unloaded chunk holds nothing"
        );
    }

    /// A world that followed squares of three by three chunks around the
    /// given chunks, in order: the smallest square in which a chunk has
    /// every neighbour.
    fn walked_in_small_squares(path: &[IVec2]) -> MadeWorld {
        let mut world = MadeWorld::new(seed());
        for &centre in path {
            let square: HashSet<IVec2> = (-1..=1)
                .flat_map(|dz| (-1..=1).map(move |dx| centre + IVec2::new(dx, dz)))
                .collect();
            world.follow(&square);
        }
        world
    }

    // Acceptance: a chunk is identical however and in whatever order it was
    // made: alone, as part of a square, reached step by step from either
    // direction, and made again after it was unloaded. The squares are
    // small and the walks short, so few chunks are made: the chunk's
    // neighbours are made before it, after it and with it all the same.
    #[test]
    fn a_chunk_is_the_same_however_and_in_whatever_order_it_was_made() {
        let target = IVec2::new(-7, 5);
        let mut alone = MadeWorld::new(seed());
        alone.follow(&HashSet::from([target]));
        let reference = chunk_blocks(&alone, target);
        assert!(
            reference.iter().any(Option::is_some),
            "the chunk holds blocks"
        );

        let from_east: Vec<IVec2> = (0..=2).rev().map(|dx| target + IVec2::new(dx, 0)).collect();
        let from_south: Vec<IVec2> = (0..=2).rev().map(|dz| target + IVec2::new(0, dz)).collect();
        let smallest = ChunkDistance::of_chunks(9);
        let worlds = [
            (
                "as part of the square of the smallest distances",
                walked(
                    &[target],
                    DistanceSettings {
                        simulation: smallest,
                        view: smallest,
                    },
                ),
            ),
            (
                "walking in from the east",
                walked_in_small_squares(&from_east),
            ),
            (
                "walking in from the south",
                walked_in_small_squares(&from_south),
            ),
            (
                "made again after it was unloaded",
                walked_in_small_squares(&[target, target + IVec2::new(20, 0), target]),
            ),
        ];
        for (how, world) in &worlds {
            assert!(chunk_blocks(world, target) == reference, "made {how}");
        }
    }

    // specification/MENUS.md, Debug world generation: when a value changes,
    // the chunks that were already made are made again with the new values,
    // and chunks made later use them too.
    #[test]
    fn a_retuned_world_makes_its_made_chunks_again_with_the_new_inputs() {
        let tuning = Tuning {
            sea_level: 110,
            ..Tuning::default()
        };
        let made_chunk = IVec2::new(1, 1);
        let later_chunk = IVec2::new(-4, 2);
        let mut world = MadeWorld::new(seed());
        world.make_chunk(made_chunk);
        world
            .set_block(IVec3::new(17, 200, 17), "wanderlands:stone")
            .ok();
        world.retune(tuning);
        assert_eq!(world.tuning(), tuning);
        assert!(world.is_made(made_chunk), "still made");
        world.make_chunk(later_chunk);
        let mut fresh = MadeWorld::new_tuned_world(seed(), tuning);
        fresh.make_chunk(made_chunk);
        fresh.make_chunk(later_chunk);
        for chunk in [made_chunk, later_chunk] {
            assert!(
                chunk_blocks(&world, chunk) == chunk_blocks(&fresh, chunk),
                "chunk {chunk} as a world made with the new inputs has it"
            );
        }
        assert_eq!(
            world.block_id(IVec3::new(17, 110, 17)),
            Some(crate::blocks::breaking::WATER_ID),
            "water up to the new sea level"
        );
    }

    // A made chunk holds at each place the last block world generation
    // names for it, and air where it names none. It is put into the world
    // as a whole chunk, without one look-up for each of its places, which
    // made making a chunk cost several milliseconds of a frame.
    #[test]
    fn a_made_chunk_holds_what_world_generation_names() {
        use crate::world::block_world::PLACE_LOOKUPS;

        let chunk = IVec2::new(-3, 4);
        let columns = BlockWorld::chunk_columns(chunk).unwrap_or_default();
        let mut named: HashMap<IVec3, &str> = HashMap::new();
        let mut trees: HashMap<IVec3, TreeType> = HashMap::new();
        generate_blocks(seed(), &columns, LOWEST_LEVEL, |pos, block| {
            named.insert(pos, block.id);
            match block.tree {
                Some(tree) => trees.insert(pos, tree),
                None => trees.remove(&pos),
            };
        });
        assert!(!named.is_empty(), "world generation names blocks");
        let mut world = MadeWorld::new(seed());
        PLACE_LOOKUPS.with(|count| count.set(0));
        world.make_chunk(chunk);
        assert_eq!(
            PLACE_LOOKUPS.with(std::cell::Cell::get),
            0,
            "places looked up one by one while making the chunk"
        );
        for column in &columns {
            for y in LOWEST_LEVEL..=HIGHEST_LEVEL {
                let pos = IVec3::new(column.x, y, column.y);
                let id = named.get(&pos).copied().filter(|&id| id != AIR_ID);
                assert_eq!(world.block_id(pos), id, "block at {pos}");
                let tree = world.block_states(pos).get(TREE_TYPE);
                let expected = trees.get(&pos).map(|tree| tree.state_value());
                assert_eq!(tree, expected, "tree type at {pos}");
                if !trees.contains_key(&pos) {
                    assert_eq!(world.block_states(pos), &NO_STATES, "states at {pos}");
                }
            }
        }
        let highest = named.keys().map(|pos| pos.y).max();
        assert_eq!(Some(world.chunk_top(chunk)), highest, "highest block");
    }

    // Acceptance: a chunk made on another thread is the same.
    #[test]
    #[cfg_attr(
        target_arch = "wasm32",
        ignore = "starts threads, which the web version cannot start"
    )]
    fn a_chunk_made_on_another_thread_is_the_same() {
        let chunk = IVec2::new(2, 9);
        let make = || {
            let mut world = MadeWorld::new(seed());
            world.follow(&HashSet::from([chunk]));
            chunk_blocks(&world, chunk)
        };
        let here = make();
        let on_threads: Vec<_> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..3).map(|_| scope.spawn(make)).collect();
            handles.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        assert_eq!(on_threads.len(), 3, "every thread finished");
        for there in on_threads {
            assert!(there == here, "the same chunk on every thread");
        }
    }

    // A player at the end of the coordinate range gets the chunks that exist
    // there, without a crash, and none beyond the range.
    #[test]
    fn a_player_at_the_end_of_the_coordinates_gets_only_chunks_that_exist() {
        // The smallest distances: the end of the coordinates cuts the
        // square of every distance in the same way.
        let smallest = ChunkDistance::of_chunks(9);
        let settings = DistanceSettings {
            simulation: smallest,
            view: smallest,
        };
        for feet in [
            Vec3::new(f32::MAX, 70.0, f32::MAX),
            Vec3::new(f32::MIN, 70.0, f32::MIN),
            Vec3::new(f32::NAN, 70.0, 0.0),
        ] {
            let centre = chunk_of_feet(feet);
            let world = walked(&[centre], settings);
            assert!(
                world.made_chunks().next().is_some(),
                "feet {feet}: chunks are made"
            );
            for chunk in world.made_chunks() {
                assert!(
                    BlockWorld::chunk_columns(chunk).is_some(),
                    "feet {feet}: chunk {chunk} lies inside the coordinates"
                );
            }
        }
    }

    /// An app with chunk streaming and one player at `feet`, entered into
    /// the world with a chosen seed, with the in-game menu closed.
    fn streaming_app(feet: Vec3) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_sub_state::<crate::app_state::PauseState>()
            .add_plugins(ChunkStreamingPlugin)
            .insert_resource(MadeWorld::new(seed()));
        app.world_mut().spawn(Body::at(feet, 0.0));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    /// Runs frames until the made world holds every chunk the players
    /// need, as it does a few frames after each move (issue #498), and no
    /// chunk is under way on other cores any more (issue #702). The chunks
    /// made there are done after some frames; how many is not fixed, so
    /// frames run until they are, up to a bound far above what they take.
    fn settle(app: &mut App) {
        for _ in 0..200 {
            app.update();
        }
        for _ in 0..1_000_000 {
            if app.world().resource::<ChunksUnderWay>().is_empty() {
                break;
            }
            app.update();
        }
        for _ in 0..10 {
            app.update();
        }
    }

    /// Moves every player to `feet`.
    fn move_players(app: &mut App, feet: Vec3) {
        let mut bodies = app.world_mut().query::<&mut Body>();
        for mut body in bodies.iter_mut(app.world_mut()) {
            body.feet = feet;
        }
    }

    fn shown(app: &App) -> HashSet<IVec2> {
        app.world()
            .get_resource::<MadeWorld>()
            .map(|world| world.drawable_chunks().into_iter().collect())
            .unwrap_or_default()
    }

    fn made(app: &App) -> HashSet<IVec2> {
        app.world()
            .get_resource::<MadeWorld>()
            .map(|world| world.made_chunks().collect::<HashSet<IVec2>>())
            .unwrap_or_default()
    }

    // Acceptance: in the running game the chunks follow the player.
    #[test]
    fn in_the_game_the_chunks_follow_the_player() {
        let mut app = streaming_app(Vec3::new(8.0, 70.0, 8.0));
        settle(&mut app);
        let settings = DistanceSettings::default();
        assert_eq!(
            made(&app),
            around(IVec2::ZERO, settings),
            "made on entering"
        );

        move_players(&mut app, Vec3::new(-40.0, 70.0, 100.0));
        settle(&mut app);
        assert_eq!(
            made(&app),
            around(IVec2::new(-3, 6), settings),
            "made around the new place, the old ones unloaded"
        );
    }

    // The user's decision: while the in-game menu pauses the world, chunk
    // streaming pauses too, and it goes on once play resumes.
    #[test]
    fn streaming_stops_while_the_game_is_paused_and_goes_on_after() {
        use crate::app_state::PauseState;
        let mut app = streaming_app(Vec3::new(8.0, 70.0, 8.0));
        settle(&mut app);
        let before = made(&app);
        let set_pause = |app: &mut App, pause: PauseState| {
            app.world_mut()
                .resource_mut::<NextState<PauseState>>()
                .set(pause);
            app.update();
        };
        set_pause(&mut app, PauseState::Paused);
        move_players(&mut app, Vec3::new(-40.0, 70.0, 100.0));
        settle(&mut app);
        assert_eq!(made(&app), before, "nothing is made or unloaded");

        set_pause(&mut app, PauseState::Playing);
        settle(&mut app);
        assert_eq!(
            made(&app),
            around(IVec2::new(-3, 6), DistanceSettings::default()),
            "streaming goes on after resume"
        );
    }

    #[test]
    fn a_wider_view_distance_makes_more_chunks_in_the_game() {
        let mut app = streaming_app(Vec3::new(8.0, 70.0, 8.0));
        app.world_mut().resource_mut::<DistanceSettings>().view = ChunkDistance::of_chunks(81);
        settle(&mut app);
        assert_eq!(shown(&app).len(), 81);
        assert_eq!(made(&app).len(), 121, "and the ring around them");
    }

    #[test]
    fn the_chunks_in_the_game_follow_the_distances_of_the_settings() {
        // specification/MENUS.md, Settings: the view distance is how far
        // the world is shown. 81 chunks, then 9 after the player lowers it.
        let mut app = streaming_app(Vec3::new(8.0, 70.0, 8.0));
        let mut settings = Settings::default();
        settings.set_view_distance(81);
        app.insert_resource(settings);
        settle(&mut app);
        assert_eq!(shown(&app).len(), 81);
        app.world_mut()
            .resource_mut::<Settings>()
            .set_view_distance(9);
        settle(&mut app);
        assert_eq!(
            made(&app),
            around(
                IVec2::ZERO,
                DistanceSettings::of(&{
                    let mut lowest = Settings::default();
                    lowest.set_view_distance(9);
                    lowest
                })
            )
        );
        assert_eq!(
            shown(&app).len(),
            9,
            "the chunks beyond the view are no longer shown"
        );
        assert_eq!(made(&app).len(), 25, "and beyond its ring unloaded");
    }

    #[test]
    fn the_simulation_distance_makes_no_chunks_beyond_the_view() {
        // The simulation distance follows the view distance, so the
        // smallest view distance makes its 9 chunks and no more.
        let mut app = streaming_app(Vec3::new(8.0, 70.0, 8.0));
        app.insert_resource(Settings {
            view_distance: 9,
            ..Settings::default()
        });
        settle(&mut app);
        assert_eq!(shown(&app).len(), 9);
        assert_eq!(made(&app).len(), 25, "the 9 and the ring around them");
    }

    /// The chunk a player stands in and the eight around it.
    fn needed_at_once(centre: IVec2) -> HashSet<IVec2> {
        (-1..=1)
            .flat_map(|dz| (-1..=1).map(move |dx| centre + IVec2::new(dx, dz)))
            .collect()
    }

    // Issue #702: the chunks made on other cores, across frames, are the
    // very chunks made in the frame.
    #[test]
    #[expect(
        clippy::panic,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn chunks_made_on_other_cores_are_the_chunks_made_in_the_frame() {
        let mut app = streaming_app(Vec3::new(8.0, 70.0, 8.0));
        settle(&mut app);
        let Some(world) = app.world().get_resource::<MadeWorld>() else {
            panic!("the made world is there");
        };
        let far: Vec<IVec2> = world
            .made_chunks()
            .filter(|chunk| chunk.abs().max_element() >= 2)
            .take(4)
            .collect();
        assert!(!far.is_empty(), "chunks beyond the needed ones are made");
        for chunk in far {
            let mut alone = MadeWorld::new(seed());
            alone.make_chunk(chunk);
            assert_eq!(
                chunk_blocks(world, chunk),
                chunk_blocks(&alone, chunk),
                "{chunk}"
            );
            assert_eq!(world.chunk_top(chunk), alone.chunk_top(chunk), "{chunk}");
        }
    }

    // Issues #498 and #702, acceptance: one border crossing makes no chunk
    // in its frame beyond those the player needs at once; the rest are made
    // on other cores, no more than the budget at a time, over the next
    // frames.
    #[test]
    #[cfg_attr(
        target_arch = "wasm32",
        ignore = "the web version has no other cores: a frame there makes the chunks itself"
    )]
    fn a_border_crossing_makes_the_rest_of_the_view_on_other_cores() {
        let mut app = streaming_app(Vec3::new(8.0, 70.0, 8.0));
        settle(&mut app);
        app.insert_resource(MakeBudget { chunks: 2 });
        let before = made(&app);
        move_players(&mut app, Vec3::new(24.0, 70.0, 8.0));
        app.update();
        let new = made(&app).difference(&before).count();
        assert_eq!(new, 0, "{new} chunks made in the frame of the crossing");
        let under_way = app.world().resource::<ChunksUnderWay>().len();
        assert!(
            (1..=2).contains(&under_way),
            "{under_way} chunks under way, the making starts at once"
        );
        settle(&mut app);
        assert_eq!(
            made(&app),
            around(IVec2::X, DistanceSettings::default()),
            "the whole row is made over the next frames"
        );
    }

    // Issues #498 and #702, in the web version, which has no other cores:
    // the frame of a long move makes the chunk the player stands in, the
    // eight around it and, as before #702, the budget of the waiting chunks
    // besides, nearest first. Nothing is handed to other cores.
    #[cfg(target_arch = "wasm32")]
    #[test]
    fn in_the_web_version_the_frame_makes_the_budget_besides() {
        let mut app = streaming_app(Vec3::new(8.0, 70.0, 8.0));
        settle(&mut app);
        app.insert_resource(MakeBudget { chunks: 1 });
        let far = IVec2::new(-7, 12);
        move_players(&mut app, Vec3::new(-104.0, 70.0, 196.0));
        app.update();
        let first = made(&app);
        assert!(
            first.is_superset(&needed_at_once(far)),
            "the player's chunk and its neighbours are made at once"
        );
        let besides: Vec<IVec2> = first.difference(&needed_at_once(far)).copied().collect();
        assert_eq!(besides.len(), 1, "the budget of 1 besides: {besides:?}");
        for chunk in besides {
            let apart = (chunk - far).abs();
            assert_eq!(apart.x.max(apart.y), 2, "{chunk}: the next ring");
            assert_eq!(apart.x.min(apart.y), 0, "{chunk}: nearest first");
        }
        assert!(
            app.world().resource::<ChunksUnderWay>().is_empty(),
            "nothing is handed to other cores"
        );
    }

    // Issue #498, acceptance: while the rest waits, the chunk the player
    // stands in and the eight around it are made, so the player is never
    // left in a world that is not made; the waiting chunks are made nearest
    // first.
    #[test]
    #[cfg_attr(
        target_arch = "wasm32",
        ignore = "the web version has no other cores: a frame there makes the chunks itself"
    )]
    fn the_player_stands_in_made_chunks_while_the_rest_waits() {
        let mut app = streaming_app(Vec3::new(8.0, 70.0, 8.0));
        settle(&mut app);
        app.insert_resource(MakeBudget { chunks: 1 });
        let far = IVec2::new(-7, 12);
        move_players(&mut app, Vec3::new(-104.0, 70.0, 196.0));
        app.update();
        let first = made(&app);
        assert!(
            first.is_superset(&needed_at_once(far)),
            "the player's chunk and its neighbours are made at once"
        );
        assert_eq!(first.len(), 9, "and no more in this frame (issue #702)");
        // The rest is started on other cores, nearest first.
        let under_way: Vec<IVec2> = (-3..=3)
            .flat_map(|dz| (-3..=3).map(move |dx| far + IVec2::new(dx, dz)))
            .filter(|&chunk| app.world().resource::<ChunksUnderWay>().holds(chunk))
            .collect();
        assert_eq!(under_way.len(), 1, "one within the budget: {under_way:?}");
        for chunk in under_way {
            let apart = (chunk - far).abs();
            assert_eq!(apart.x.max(apart.y), 2, "{chunk}: the next ring");
            assert_eq!(apart.x.min(apart.y), 0, "{chunk}: nearest first");
        }
    }

    // Issue #498: the made world is drawn nearest first, from the chunk the
    // player stands in outwards.
    #[test]
    #[expect(
        clippy::panic,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn the_made_world_is_drawn_nearest_first() {
        use crate::render::flat_world::DrawnWorld;
        let mut app = streaming_app(Vec3::new(40.0, 70.0, -8.0));
        settle(&mut app);
        let centre = IVec2::new(2, -1);
        let Some(world) = app.world().get_resource::<MadeWorld>() else {
            panic!("the made world is there");
        };
        let order = DrawnWorld::drawn_chunks(world);
        assert_eq!(order.first(), Some(&centre), "the player's chunk first");
        let rings: Vec<i32> = order
            .iter()
            .map(|chunk| {
                let apart = (*chunk - centre).abs();
                apart.x.max(apart.y)
            })
            .collect();
        assert!(rings.is_sorted(), "ring by ring outwards: {rings:?}");
    }

    // Issue #498: a chunk that only gains or loses a neighbour gets a new
    // stamp, so its edge is drawn again, but not a new block stamp, so it
    // is not drawn again with the new chunks; a block change gives both.
    #[test]
    fn a_new_neighbour_changes_the_stamp_but_not_the_block_stamp() {
        let mut world = MadeWorld::new(seed());
        world.make_chunk(IVec2::ZERO);
        let (stamp, block_stamp) = (
            world.chunk_stamp(IVec2::ZERO),
            world.chunk_block_stamp(IVec2::ZERO),
        );
        world.make_chunk(IVec2::X);
        assert_ne!(world.chunk_stamp(IVec2::ZERO), stamp, "its edge changed");
        assert_eq!(
            world.chunk_block_stamp(IVec2::ZERO),
            block_stamp,
            "its blocks did not"
        );
        world.follow(&HashSet::from([IVec2::ZERO]));
        assert_eq!(
            world.chunk_block_stamp(IVec2::ZERO),
            block_stamp,
            "unloaded"
        );
        assert_eq!(
            world.set_block(IVec3::new(15, 200, 3), "wanderlands:stone"),
            Ok(())
        );
        assert_ne!(world.chunk_block_stamp(IVec2::ZERO), block_stamp, "a block");
    }

    /// Whether the made world was there when play started.
    #[derive(Resource, Default)]
    struct SeenOnEntering(Option<bool>);

    fn note_world_on_entering(world: Option<Res<MadeWorld>>, mut seen: ResMut<SeenOnEntering>) {
        seen.0 = Some(world.is_some());
    }

    // Issue #491, acceptance: creating a new world picks a seed and keeps
    // it with the world, and the world is there, made from that seed, as
    // soon as play starts, so the player is put into it.
    #[test]
    fn a_new_world_with_its_seed_is_there_when_play_starts() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .init_resource::<SeenOnEntering>()
            .add_plugins(ChunkStreamingPlugin)
            .add_systems(OnEnter(AppState::InGame), note_world_on_entering);
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        assert_eq!(
            app.world().resource::<SeenOnEntering>().0,
            Some(true),
            "the made world is there when play starts"
        );
        let world = app.world().get_resource::<MadeWorld>();
        assert!(
            world.is_some_and(|world| world.is_made(chunk_of_feet(world.start_feet()))),
            "the chunk where the player starts is made"
        );
    }

    // Issue #491: a new world's start is made from its seed, the same way
    // streaming makes every chunk: the chunks there hold the same blocks as
    // chunks made by following a player.
    #[test]
    fn a_new_world_starts_with_the_chunks_streaming_makes() {
        let new = MadeWorld::new_world(seed());
        let start = chunk_of_feet(new.start_feet());
        let followed = {
            let mut world = MadeWorld::new(seed());
            world.follow(&HashSet::from([start]));
            world
        };
        assert!(chunk_blocks(&new, start) == chunk_blocks(&followed, start));
    }

    // Issue #491: the place a new world's player starts is on top of the
    // generated land, with air at the feet.
    #[test]
    fn a_new_worlds_player_starts_on_top_of_the_land() {
        for value in [0, 9, u64::MAX] {
            let world = MadeWorld::new_world(WorldSeed::chosen(value));
            let feet = world.start_feet().floor().as_ivec3();
            assert!(
                world.block_id(feet - IVec3::Y).is_some(),
                "seed {value}: ground"
            );
            assert_eq!(world.block_id(feet), None, "seed {value}: air at the feet");
            assert_eq!(
                world.block_id(feet + IVec3::Y),
                None,
                "seed {value}: air at the head"
            );
        }
    }

    // specification/PLAYER.md, Spawn point: the player of a new world
    // stands on grass in the plains, also after stepping aside from trees.
    #[test]
    fn a_new_worlds_player_stands_on_grass_in_the_plains() {
        use crate::blocks::def::GRASS_BLOCK_ID;
        use crate::worldgen::biome::Biome;
        use crate::worldgen::terrain::Terrain;
        for value in [0, 9, 31, 42, 15_801_663_922_195_724_746, u64::MAX] {
            let seed = WorldSeed::chosen(value);
            let world = MadeWorld::new_world(seed);
            let feet = world.start_feet().floor().as_ivec3();
            assert_eq!(
                Terrain::new(seed).biome(feet.xz()),
                Biome::Plains,
                "seed {value}: {feet}"
            );
            assert_eq!(
                world.block_id(feet - IVec3::Y),
                Some(GRASS_BLOCK_ID),
                "seed {value}: {feet}"
            );
        }
    }

    // A change at the edge of a chunk is drawn again in the neighbour that
    // shows the faces beside it; a change inside the chunk only in the
    // chunk.
    #[test]
    fn a_change_restamps_its_chunk_and_the_neighbour_it_touches() {
        let mut world = walked(&[IVec2::ZERO], DistanceSettings::default());
        let stamps = |world: &MadeWorld| {
            [IVec2::ZERO, IVec2::NEG_X, IVec2::X].map(|chunk| world.chunk_stamp(chunk))
        };
        let before = stamps(&world);
        assert_eq!(
            world.set_block(IVec3::new(7, 200, 7), "wanderlands:stone"),
            Ok(())
        );
        let inside = stamps(&world);
        assert_ne!(inside[0], before[0], "the chunk is drawn again");
        assert_eq!(inside[1..], before[1..], "its neighbours are not");
        assert_eq!(
            world.set_block(IVec3::new(0, 200, 7), "wanderlands:stone"),
            Ok(())
        );
        let edge = stamps(&world);
        assert_ne!(edge[0], inside[0]);
        assert_ne!(edge[1], inside[1], "the neighbour at -X is drawn again");
        assert_eq!(edge[2], inside[2], "the one at +X is not");
    }

    // Issue #723: a block change names the chunks it gave new stamps, so
    // drawing need not compare every drawn chunk; only making or unloading
    // a chunk or moving into another chunk changes which chunks are drawn.
    #[test]
    fn a_block_change_names_its_chunks_and_keeps_the_layout() {
        let mut world = walked(&[IVec2::ZERO], DistanceSettings::default());
        let (layout, stamp) = (world.layout(), world.latest_stamp());
        assert_eq!(
            world.set_block(IVec3::new(0, 200, 7), "wanderlands:stone"),
            Ok(())
        );
        assert_eq!(world.layout(), layout, "the drawn chunks stay");
        assert_eq!(
            world.restamped_since(stamp),
            Some(vec![IVec2::NEG_X, IVec2::ZERO]),
            "the chunk and the neighbour the change touches"
        );
        assert_eq!(
            world.restamped_since(world.latest_stamp()),
            Some(Vec::new()),
            "nothing since"
        );
        world.make_chunk(IVec2::new(40, 40));
        assert_ne!(world.layout(), layout, "a new chunk is drawn");
        let layout = world.layout();
        world.set_focus(vec![IVec2::X]);
        assert_ne!(world.layout(), layout, "the players moved");
        // More changes than the world keeps: it no longer knows them all.
        let stamp = world.latest_stamp();
        for step in 0..=RESTAMPED_KEPT {
            let id = if step % 2 == 0 {
                "wanderlands:dirt"
            } else {
                "wanderlands:stone"
            };
            assert_eq!(world.set_block(IVec3::new(7, 200, 7), id), Ok(()));
        }
        assert_eq!(world.restamped_since(stamp), None);
    }

    // A block a save puts back does not wake falling or the fluids; a block
    // changed in play does.
    #[test]
    fn only_changes_in_play_wake_falling_and_the_fluids() {
        let mut world = walked(&[IVec2::ZERO], DistanceSettings::default());
        let pos = IVec3::new(3, 200, 3);
        assert_eq!(
            world.load_block(pos, "wanderlands:sand", &NO_STATES, None),
            Ok(())
        );
        assert!(world.take_touched().is_empty());
        assert!(world.take_fluid_touched().is_empty());
        assert_eq!(world.set_block(pos + IVec3::Y, "wanderlands:sand"), Ok(()));
        assert_eq!(world.take_touched(), vec![pos + IVec3::Y]);
        assert_eq!(world.take_fluid_touched(), vec![pos + IVec3::Y]);
    }

    #[test]
    fn leaving_the_world_forgets_its_chunks() {
        let mut app = streaming_app(Vec3::new(8.0, 70.0, 8.0));
        assert!(!made(&app).is_empty());
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        assert!(app.world().get_resource::<MadeWorld>().is_none());
    }

    /// A world with one changed chunk next to the player's: a block with a
    /// fluid level put there in play, so it was changed, restamped, raised its
    /// top and woke falling, the fluids and leaf decay.
    fn changed_neighbour() -> (MadeWorld, IVec2, IVec3) {
        let mut world = MadeWorld::new(seed());
        let settings = DistanceSettings::default();
        world.follow(&around(IVec2::ZERO, settings));
        let chunk = IVec2::new(1, 0);
        let pos = IVec3::new(CHUNK_WIDTH + 3, HIGHEST_LEVEL, 3);
        assert_eq!(world.set_block(pos, "wanderlands:stone"), Ok(()));
        assert_eq!(
            world.load_block(
                pos + IVec3::NEG_Y,
                "wanderlands:fluid_water",
                &NO_STATES,
                Some(3)
            ),
            Ok(())
        );
        assert!(world.is_changed(chunk) && world.fluid_level(pos + IVec3::NEG_Y) == Some(3));
        (world, chunk, pos)
    }

    // The module's description: without the store, unloading a chunk
    // forgets it; nothing of it stays behind once it is unloaded.
    #[test]
    fn an_unloaded_chunk_leaves_nothing_of_itself_behind() {
        let (mut world, chunk, pos) = changed_neighbour();
        let wanted: HashSet<IVec2> = world.made_chunks().filter(|&c| c != chunk).collect();
        world.follow(&wanted);
        assert!(!world.is_made(chunk));
        assert!(!world.is_changed(chunk), "no longer changed");
        assert_eq!(world.chunk_stamp(chunk), 0, "a chunk not made has stamp 0");
        assert_eq!(world.chunk_block_stamp(chunk), 0, "nor a block stamp");
        assert_eq!(world.chunk_top(chunk), LOWEST_LEVEL, "nor a top");
        assert_eq!(
            world.changed_since(chunk, 0),
            None,
            "nor changes for drawing"
        );
        assert_eq!(world.fluid_level(pos + IVec3::NEG_Y), None);
        assert_eq!(world.fluid_levels().count(), 0, "no fluid level is kept");
        let inside = |places: Vec<IVec3>| {
            places
                .into_iter()
                .any(|place| BlockWorld::chunk_of(place) == chunk)
        };
        assert!(!inside(world.take_touched()), "falling forgets it");
        assert!(!inside(world.take_fluid_touched()), "the fluids forget it");
        assert!(!inside(world.take_leaf_touched()), "leaf decay forgets it");
    }

    // Making an unloaded chunk again makes it from the seed alone: what was
    // changed in it before is gone (the module's description).
    #[test]
    fn a_chunk_made_again_is_made_afresh() {
        let (mut world, chunk, pos) = changed_neighbour();
        let all: HashSet<IVec2> = world.made_chunks().collect();
        let without: HashSet<IVec2> = all.iter().copied().filter(|&c| c != chunk).collect();
        world.follow(&without);
        world.follow(&all);
        assert!(world.is_made(chunk));
        assert!(!world.is_changed(chunk), "made from the seed, not changed");
        assert_eq!(world.block_id(pos), None, "the placed block is gone");
        assert_eq!(world.fluid_level(pos + IVec3::NEG_Y), None, "and its water");
    }

    // A chunk a save puts back over a made one holds the save's fluid levels
    // only (`MadeWorld::load_chunk` replaces what it held).
    #[test]
    fn a_chunk_put_back_over_a_made_one_holds_only_the_saved_levels() {
        let (mut world, chunk, pos) = changed_neighbour();
        let blocks = vec![AIR; CHUNK_PLACES].into_boxed_slice();
        assert_eq!(
            world.load_chunk(chunk, blocks, BTreeMap::new(), &[(0, 5)]),
            Ok(())
        );
        assert_eq!(
            world.fluid_level(pos + IVec3::NEG_Y),
            None,
            "the old level is gone"
        );
        let corner = BlockWorld::chunk_corner(chunk).unwrap_or_default();
        let first = IVec3::new(corner.x, LOWEST_LEVEL, corner.y);
        assert_eq!(
            world.fluid_level(first),
            Some(5),
            "index 0 is the corner's lowest place"
        );
        assert!(
            world.is_changed(chunk),
            "a chunk a save held counts as changed"
        );
    }
}

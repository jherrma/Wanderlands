//! The world as data: every place holds exactly one block, and empty space is
//! air (`specification/BLOCKS.md`, What a block is). This module holds no
//! rendering; a renderer reads it.
//!
//! Places run from level 0 to level 255, and the world is grouped into chunks
//! of 16 by 16 blocks, each reaching the full height
//! (`game-mechanics/WORLD.md`, World height, Chunks). Until the block list is
//! loaded as data, the world knows two kinds, air and stone (`WORK.md`, BLK).

#![allow(
    dead_code,
    reason = "the world is read by world generation and the renderer, which do not use it yet"
)]

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::Arc;

use bevy::math::{IVec2, IVec3};

use crate::blocks::state::{BlockStates, NO_STATES};

use super::registry::{AIR, BlockKind};

/// The lowest level (`game-mechanics/WORLD.md`, World height).
pub const LOWEST_LEVEL: i32 = 0;
/// The highest level (`game-mechanics/WORLD.md`, World height).
pub const HIGHEST_LEVEL: i32 = 255;
/// Chunk width and depth in blocks (`game-mechanics/WORLD.md`, Chunks).
pub const CHUNK_WIDTH: i32 = 16;

/// Levels in one chunk column, from the lowest to the highest level.
const HEIGHT: usize = (HIGHEST_LEVEL - LOWEST_LEVEL + 1) as usize;
pub const CHUNK_AREA: usize = (CHUNK_WIDTH * CHUNK_WIDTH) as usize;
/// Places in one chunk, from the lowest level to the highest.
pub const CHUNK_PLACES: usize = CHUNK_AREA * HEIGHT;

/// A whole chunk given with a number of places other than
/// [`CHUNK_PLACES`] ([`BlockWorld::put_chunk`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WrongChunkSize(pub usize);

/// A place that is not part of the world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutsideWorld(pub IVec3);

impl fmt::Display for OutsideWorld {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "level {} at ({}, {}) is outside the world (levels {LOWEST_LEVEL} to {HIGHEST_LEVEL})",
            self.0.y, self.0.x, self.0.z
        )
    }
}

/// One chunk: a column of 16 by 16 blocks, the full height of the world.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Chunk {
    blocks: Box<[BlockKind]>,
    /// The states of each place whose block has any, by index.
    states: BTreeMap<usize, BlockStates>,
}

impl Chunk {
    fn empty() -> Self {
        Chunk {
            blocks: vec![AIR; CHUNK_PLACES].into_boxed_slice(),
            states: BTreeMap::new(),
        }
    }

    fn is_all_air(&self) -> bool {
        self.states.is_empty() && self.blocks.iter().all(|&kind| kind == AIR)
    }
}

/// The blocks of a world, grouped into chunks. Every place never set is air.
/// A chunk is shared with the copies made of it ([`BlockWorld::share_chunk`])
/// until one of them changes it, so a copy costs no copying of blocks.
#[derive(Debug, Clone, Default)]
pub struct BlockWorld {
    chunks: HashMap<IVec2, Arc<Chunk>>,
}

/// Two worlds are equal when every place holds the same block; a chunk that
/// holds only air equals a chunk never made.
impl PartialEq for BlockWorld {
    fn eq(&self, other: &Self) -> bool {
        let covered = |a: &Self, b: &Self| {
            a.chunks.iter().all(|(pos, chunk)| match b.chunks.get(pos) {
                Some(other) => chunk == other,
                None => chunk.is_all_air(),
            })
        };
        covered(self, other) && covered(other, self)
    }
}

impl Eq for BlockWorld {}

#[cfg(test)]
thread_local! {
    /// How many places this thread looked up or wrote one by one, with
    /// [`BlockWorld::get`], [`BlockWorld::states`] or [`BlockWorld::set`]:
    /// lets a test see that a whole-chunk copy reads no place by itself
    /// (issue #501), and that putting a chunk back writes none by itself
    /// (issue #500).
    pub(crate) static PLACE_LOOKUPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Counts one place looked up by itself, in tests only.
fn count_place_lookup() {
    #[cfg(test)]
    PLACE_LOOKUPS.with(|count| count.set(count.get() + 1));
}

/// The chunk that holds a place and the place's index inside it, or an error
/// if the place is outside the world height.
fn locate(pos: IVec3) -> Result<(IVec2, usize), OutsideWorld> {
    if !(LOWEST_LEVEL..=HIGHEST_LEVEL).contains(&pos.y) {
        return Err(OutsideWorld(pos));
    }
    let chunk = BlockWorld::chunk_of(pos);
    // Each part is in range: rem_euclid gives 0..16, and y was checked above.
    let x = pos.x.rem_euclid(CHUNK_WIDTH) as usize;
    let z = pos.z.rem_euclid(CHUNK_WIDTH) as usize;
    let y = (pos.y - LOWEST_LEVEL) as usize;
    Ok((chunk, (y * CHUNK_AREA) + (z * CHUNK_WIDTH as usize) + x))
}

impl BlockWorld {
    /// A world of air only.
    pub fn new() -> Self {
        Self::default()
    }

    /// The block at a place. A place never set is air.
    pub fn get(&self, pos: IVec3) -> Result<BlockKind, OutsideWorld> {
        count_place_lookup();
        let (chunk, index) = locate(pos)?;
        Ok(self
            .chunks
            .get(&chunk)
            .and_then(|chunk| chunk.blocks.get(index))
            .copied()
            .unwrap_or(AIR))
    }

    /// Puts `kind` at a place, replacing the block that was there.
    pub fn set(&mut self, pos: IVec3, kind: BlockKind) -> Result<(), OutsideWorld> {
        count_place_lookup();
        let (chunk, index) = locate(pos)?;
        if kind == AIR && !self.chunks.contains_key(&chunk) {
            return Ok(());
        }
        let chunk = Arc::make_mut(
            self.chunks
                .entry(chunk)
                .or_insert_with(|| Arc::new(Chunk::empty())),
        );
        if let Some(slot) = chunk.blocks.get_mut(index) {
            *slot = kind;
        }
        chunk.states.remove(&index);
        Ok(())
    }

    /// Puts `kind` with the states `states` at a place, replacing the block
    /// that was there and its states.
    pub fn set_with_states(
        &mut self,
        pos: IVec3,
        kind: BlockKind,
        states: BlockStates,
    ) -> Result<(), OutsideWorld> {
        self.set(pos, kind)?;
        if kind == AIR || states.is_empty() {
            // Air has no states.
            return Ok(());
        }
        let (chunk, index) = locate(pos)?;
        if let Some(chunk) = self.chunks.get_mut(&chunk) {
            Arc::make_mut(chunk).states.insert(index, states);
        }
        Ok(())
    }

    /// The states of the block at a place: none for a block that has none
    /// and for a place never set.
    pub fn states(&self, pos: IVec3) -> Result<&BlockStates, OutsideWorld> {
        count_place_lookup();
        let (chunk, index) = locate(pos)?;
        Ok(self
            .chunks
            .get(&chunk)
            .and_then(|chunk| chunk.states.get(&index))
            .unwrap_or(&NO_STATES))
    }

    /// The blocks of a chunk as stored, for copying a whole chunk at once:
    /// the kind of each place, indexed level by level, row by row (y, then
    /// z, then x, as a save's bands are), and the states of each place that
    /// has any, by the same index. `None` for a chunk that holds only air
    /// because no block of it was ever set.
    pub fn chunk_blocks(
        &self,
        chunk: IVec2,
    ) -> Option<(&[BlockKind], &BTreeMap<usize, BlockStates>)> {
        self.chunks
            .get(&chunk)
            .map(|chunk| (&chunk.blocks[..], &chunk.states))
    }

    /// Puts a whole chunk at once, replacing what it held: the kind of each
    /// of its [`CHUNK_PLACES`] places and the states of the places that have
    /// any, indexed as [`BlockWorld::chunk_blocks`] gives them. States of a
    /// place of air are dropped, as [`BlockWorld::set_with_states`] does.
    /// Refused, changing nothing, when `blocks` is not one per place.
    pub fn put_chunk(
        &mut self,
        chunk: IVec2,
        blocks: Box<[BlockKind]>,
        mut states: BTreeMap<usize, BlockStates>,
    ) -> Result<(), WrongChunkSize> {
        if blocks.len() != CHUNK_PLACES {
            return Err(WrongChunkSize(blocks.len()));
        }
        states.retain(|&index, found| {
            !found.is_empty() && blocks.get(index).is_some_and(|&kind| kind != AIR)
        });
        self.chunks
            .insert(chunk, Arc::new(Chunk { blocks, states }));
        Ok(())
    }

    /// The index of a place among the places of its chunk, as
    /// [`BlockWorld::chunk_blocks`] and [`BlockWorld::put_chunk`] order
    /// them; `None` for a place outside the world height.
    pub fn place_index(pos: IVec3) -> Option<usize> {
        locate(pos).ok().map(|(_, index)| index)
    }

    /// Which chunk holds a place: its column, counted in chunks.
    pub fn chunk_of(pos: IVec3) -> IVec2 {
        IVec2::new(pos.x.div_euclid(CHUNK_WIDTH), pos.z.div_euclid(CHUNK_WIDTH))
    }

    /// The north-west column (x, z) of a chunk, its lowest x and z; `None`
    /// when the chunk lies beyond the range of block coordinates. A chunk
    /// whose corner is in range lies wholly in range: the width divides 2^31.
    pub fn chunk_corner(chunk: IVec2) -> Option<IVec2> {
        let west = chunk.x.checked_mul(CHUNK_WIDTH)?;
        let north = chunk.y.checked_mul(CHUNK_WIDTH)?;
        Some(IVec2::new(west, north))
    }

    /// The block columns (x, z) of a chunk, row by row; `None` when the chunk
    /// lies beyond the range of block coordinates.
    pub fn chunk_columns(chunk: IVec2) -> Option<Vec<IVec2>> {
        let IVec2 { x: west, y: north } = Self::chunk_corner(chunk)?;
        Some(
            (0..CHUNK_WIDTH)
                .flat_map(|z| (0..CHUNK_WIDTH).map(move |x| IVec2::new(west + x, north + z)))
                .collect(),
        )
    }

    /// Gives this world the blocks `other` holds in `chunk`, sharing them
    /// with `other` until either changes them: a copy of a few chunks for
    /// work on other cores costs no copying of blocks (issue #750).
    pub fn share_chunk(&mut self, other: &BlockWorld, chunk: IVec2) {
        match other.chunks.get(&chunk) {
            Some(blocks) => self.chunks.insert(chunk, Arc::clone(blocks)),
            None => self.chunks.remove(&chunk),
        };
    }

    /// Forgets every block of a chunk: its places read as air again.
    pub fn remove_chunk(&mut self, chunk: IVec2) {
        self.chunks.remove(&chunk);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::blocks::state::{ORIENTATION, TREE_TYPE};
    use crate::world::registry::BlockRegistry;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    fn stone_world() -> (BlockRegistry, BlockKind) {
        let registry = BlockRegistry::bootstrap();
        let stone = registry.kind(STONE_ID);
        assert!(
            stone.is_some(),
            "the first world knows stone (WORK.md, BLK)"
        );
        (registry, stone.unwrap_or(AIR))
    }

    /// Places across chunk borders, negative columns and the full height.
    fn sample_places() -> Vec<IVec3> {
        let mut places = Vec::new();
        for x in [-17, -16, -1, 0, 1, 15, 16, 31, 1000] {
            for z in [-33, -1, 0, 15, 16, 999] {
                for y in [LOWEST_LEVEL, 1, 64, 255, HIGHEST_LEVEL] {
                    places.push(IVec3::new(x, y, z));
                }
            }
        }
        places
    }

    /// A small seeded generator for the tests, so every run is the same.
    struct TestRng(u64);

    impl TestRng {
        fn next(&mut self) -> u64 {
            // xorshift64
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn range(&mut self, low: i32, high: i32) -> i32 {
            let span = (high - low + 1) as u64;
            low + (self.next() % span) as i32
        }
    }

    #[derive(Debug, Clone, Copy)]
    enum Op {
        Set(IVec3, BlockKind),
        Get(IVec3),
    }

    /// A mix of sets and reads, crowded into a few chunks so places repeat.
    fn random_ops(seed: u64, count: usize, kinds: &[BlockKind]) -> Vec<Op> {
        let mut rng = TestRng(seed);
        (0..count)
            .map(|_| {
                let pos = IVec3::new(
                    rng.range(-40, 40),
                    rng.range(LOWEST_LEVEL, 20),
                    rng.range(-40, 40),
                );
                if rng.next().is_multiple_of(2) {
                    let kind = kinds[(rng.next() % kinds.len() as u64) as usize];
                    Op::Set(pos, kind)
                } else {
                    Op::Get(pos)
                }
            })
            .collect()
    }

    // Acceptance: a block that is set is the block that is read back.
    #[test]
    fn a_block_that_is_set_is_read_back() {
        let (_, stone) = stone_world();
        let mut world = BlockWorld::new();
        for pos in sample_places() {
            assert_eq!(world.set(pos, stone), Ok(()), "{pos} is inside the world");
            assert_eq!(world.get(pos), Ok(stone), "stone was set at {pos}");
        }
    }

    /// A log's states: its tree type and its orientation
    /// (`game-mechanics/BLOCKS.md`, Blocks: ids and states).
    fn log_states(tree: &str, orientation: &str) -> BlockStates {
        BlockStates::new()
            .with(TREE_TYPE, tree)
            .and_then(|s| s.with(ORIENTATION, orientation))
            .unwrap_or_default()
    }

    // Issue #418, acceptance: every block in the world keeps its states.
    #[test]
    fn a_block_keeps_the_states_it_was_set_with() {
        let (mut registry, _) = stone_world();
        let log = registry.register("wanderlands:log").unwrap_or(AIR);
        let mut world = BlockWorld::new();
        for (i, pos) in sample_places().into_iter().enumerate() {
            let states = log_states(["oak", "birch"][i % 2], ["x", "y", "z"][i % 3]);
            assert_eq!(world.set_with_states(pos, log, states.clone()), Ok(()));
            assert_eq!(world.get(pos), Ok(log), "{pos}");
            assert_eq!(world.states(pos), Ok(&states), "{pos} keeps its states");
        }
    }

    // A new block replaces the old one with its states: a block set without
    // states has none, and neither has a place never set.
    #[test]
    fn a_new_block_replaces_the_states_of_the_old_one() {
        let (mut registry, stone) = stone_world();
        let log = registry.register("wanderlands:log").unwrap_or(AIR);
        let mut world = BlockWorld::new();
        let pos = IVec3::new(-3, 70, 18);
        assert_eq!(
            world.set_with_states(pos, log, log_states("pine", "z")),
            Ok(())
        );
        assert_eq!(world.states(pos + IVec3::X), Ok(&BlockStates::new()));
        assert_eq!(world.set(pos, stone), Ok(()));
        assert_eq!(world.states(pos), Ok(&BlockStates::new()), "stone has none");
        assert_eq!(
            world.set_with_states(pos, log, log_states("pine", "z")),
            Ok(())
        );
        assert_eq!(world.set(pos, AIR), Ok(()));
        assert_eq!(world.states(pos), Ok(&BlockStates::new()), "air has none");
        assert_eq!(world, BlockWorld::new(), "only air is left");
    }

    // Two worlds whose blocks differ only in their states are not the same.
    #[test]
    fn worlds_that_differ_only_in_states_differ() {
        let (mut registry, _) = stone_world();
        let log = registry.register("wanderlands:log").unwrap_or(AIR);
        let pos = IVec3::new(1, 2, 3);
        let mut one = BlockWorld::new();
        let mut other = BlockWorld::new();
        assert_eq!(
            one.set_with_states(pos, log, log_states("oak", "x")),
            Ok(())
        );
        assert_eq!(
            other.set_with_states(pos, log, log_states("oak", "z")),
            Ok(())
        );
        assert!(one != other, "the orientation differs");
    }

    // Acceptance: every place never set is air.
    #[test]
    fn every_place_never_set_is_air() {
        let (_, stone) = stone_world();
        let mut world = BlockWorld::new();
        for pos in sample_places() {
            assert_eq!(world.get(pos), Ok(AIR), "nothing was set at {pos}");
        }
        // Setting one place leaves its neighbours, in the same chunk and in
        // the next one, as air.
        let set = IVec3::new(15, 64, 15);
        assert_eq!(world.set(set, stone), Ok(()));
        for offset in [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z] {
            let pos = set + offset;
            assert_eq!(world.get(pos), Ok(AIR), "{pos} was never set");
        }
    }

    // Acceptance: a place below level 0 is not part of the world.
    #[test]
    fn a_place_below_level_0_is_an_error() {
        let (_, stone) = stone_world();
        let mut world = BlockWorld::new();
        for y in [LOWEST_LEVEL - 1, -64, i32::MIN] {
            let pos = IVec3::new(3, y, -7);
            assert_eq!(
                world.get(pos),
                Err(OutsideWorld(pos)),
                "level {y} is below 0"
            );
            assert_eq!(world.set(pos, stone), Err(OutsideWorld(pos)), "level {y}");
        }
        assert_eq!(world, BlockWorld::new(), "a failed set changes nothing");
    }

    // Acceptance: a place above the highest level is not part of the world.
    #[test]
    fn a_place_above_the_highest_level_is_an_error() {
        let (_, stone) = stone_world();
        let mut world = BlockWorld::new();
        // game-mechanics/WORLD.md, World height: the highest level is 255.
        for y in [256, 511, 1000, i32::MAX] {
            let pos = IVec3::new(-3, y, 7);
            assert_eq!(
                world.get(pos),
                Err(OutsideWorld(pos)),
                "level {y} is above 255"
            );
            assert_eq!(world.set(pos, stone), Err(OutsideWorld(pos)), "level {y}");
        }
        assert_eq!(world, BlockWorld::new(), "a failed set changes nothing");
    }

    // The edges of the world height are inside it (game-mechanics/WORLD.md,
    // World height: level 0 to level 255).
    #[test]
    fn level_0_and_level_255_are_part_of_the_world() {
        let (_, stone) = stone_world();
        let mut world = BlockWorld::new();
        for y in [0, 255] {
            let pos = IVec3::new(0, y, 0);
            assert_eq!(world.set(pos, stone), Ok(()), "level {y} is in the world");
            assert_eq!(world.get(pos), Ok(stone));
        }
    }

    // game-mechanics/WORLD.md, World height: the world is 256 blocks tall,
    // levels 0 to 255.
    #[test]
    fn the_world_is_256_levels_from_0_to_255() {
        assert_eq!(LOWEST_LEVEL, 0, "the lowest level is level 0");
        assert_eq!(HIGHEST_LEVEL, 255, "the highest level is level 255");
        assert_eq!(HEIGHT, 256, "a chunk column holds 256 levels");
    }

    #[test]
    fn chunks_are_16_by_16_blocks() {
        // game-mechanics/WORLD.md, Chunks.
        for x in [0, 15] {
            for z in [0, 15] {
                assert_eq!(BlockWorld::chunk_of(IVec3::new(x, 0, z)), IVec2::ZERO);
            }
        }
        assert_eq!(BlockWorld::chunk_of(IVec3::new(16, 0, 0)), IVec2::new(1, 0));
        assert_eq!(BlockWorld::chunk_of(IVec3::new(0, 0, 16)), IVec2::new(0, 1));
        assert_eq!(
            BlockWorld::chunk_of(IVec3::new(-1, 0, -16)),
            IVec2::new(-1, -1)
        );
        assert_eq!(
            BlockWorld::chunk_of(IVec3::new(-17, 0, 0)),
            IVec2::new(-2, 0)
        );
        assert_eq!(
            BlockWorld::chunk_of(IVec3::new(5, HIGHEST_LEVEL, 5)),
            BlockWorld::chunk_of(IVec3::new(5, LOWEST_LEVEL, 5)),
            "a chunk reaches the full height of the world"
        );
    }

    // A chunk's columns are its 16 by 16 columns: each lies in the chunk, and
    // no two are the same (game-mechanics/WORLD.md, Chunks).
    #[test]
    fn a_chunk_has_16_by_16_columns_all_inside_it() {
        for chunk in [IVec2::ZERO, IVec2::new(-1, 3), IVec2::new(-500, -7)] {
            let columns = BlockWorld::chunk_columns(chunk).unwrap_or_default();
            let unique: std::collections::HashSet<IVec2> = columns.iter().copied().collect();
            assert_eq!(unique.len(), 256, "chunk {chunk}: 256 different columns");
            for c in columns {
                assert_eq!(BlockWorld::chunk_of(IVec3::new(c.x, 0, c.y)), chunk, "{c}");
            }
        }
    }

    // A chunk that would reach beyond the range of block coordinates is not
    // part of the world, and asking for it does not crash.
    #[test]
    fn a_chunk_beyond_the_coordinates_has_no_columns() {
        let last = i32::MAX.div_euclid(CHUNK_WIDTH);
        let first = i32::MIN.div_euclid(CHUNK_WIDTH);
        assert!(BlockWorld::chunk_columns(IVec2::new(last, first)).is_some());
        for chunk in [
            IVec2::new(last + 1, 0),
            IVec2::new(0, first - 1),
            IVec2::new(i32::MAX, i32::MIN),
        ] {
            assert_eq!(BlockWorld::chunk_columns(chunk), None, "chunk {chunk}");
        }
    }

    /// Differential check against a plain list of what was set, read back
    /// with the last set winning and air where nothing was set.
    fn check_against_list(seed: u64) {
        let mut registry = BlockRegistry::bootstrap();
        let mut kinds = vec![AIR];
        kinds.extend(registry.kind(STONE_ID));
        kinds.extend(registry.register("wanderlands:dirt").ok());
        let mut world = BlockWorld::new();
        let mut list: Vec<(IVec3, BlockKind)> = Vec::new();
        let ops = random_ops(seed, 4000, &kinds);
        for op in &ops {
            match *op {
                Op::Set(pos, kind) => {
                    assert_eq!(world.set(pos, kind), Ok(()));
                    list.push((pos, kind));
                }
                Op::Get(pos) => {
                    let expected = list
                        .iter()
                        .rev()
                        .find(|(set, _)| *set == pos)
                        .map_or(AIR, |&(_, kind)| kind);
                    assert_eq!(world.get(pos), Ok(expected), "seed {seed}, read at {pos}");
                }
            }
        }
        for op in ops {
            let pos = match op {
                Op::Set(pos, _) | Op::Get(pos) => pos,
            };
            let expected = list
                .iter()
                .rev()
                .find(|(set, _)| *set == pos)
                .map_or(AIR, |&(_, kind)| kind);
            assert_eq!(
                world.get(pos),
                Ok(expected),
                "seed {seed}, final read at {pos}"
            );
        }
    }

    // Acceptance: after any mix of sets and reads the world agrees with a
    // plain list of what was set.
    #[test]
    fn the_world_agrees_with_a_plain_list_of_what_was_set() {
        // A few seeds: each is a mix of its own of thousands of sets and
        // reads.
        for seed in 1..=8 {
            check_against_list(seed);
        }
    }

    fn build(ops: &[Op]) -> BlockWorld {
        let mut world = BlockWorld::new();
        for op in ops {
            if let Op::Set(pos, kind) = *op {
                assert_eq!(world.set(pos, kind), Ok(()));
            }
        }
        world
    }

    // Acceptance: the world does not depend on the clock or on how the work
    // is spread over the machine.
    #[test]
    #[cfg_attr(
        target_arch = "wasm32",
        ignore = "starts threads, which the web version cannot start"
    )]
    fn the_same_sets_give_the_same_world_on_any_number_of_threads() {
        let (_, stone) = stone_world();
        let ops = random_ops(7, 4000, &[AIR, stone]);
        let alone = build(&ops);
        let on_threads: Vec<BlockWorld> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..4).map(|_| scope.spawn(|| build(&ops))).collect();
            handles.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        assert_eq!(on_threads.len(), 4, "every thread finished");
        for world in &on_threads {
            assert!(
                *world == alone,
                "a world built on another thread is the same"
            );
        }
        assert!(build(&ops) == alone, "a world built later is the same");
    }

    // Splitting the work by chunk and doing it in another order gives the
    // same world: places in different chunks do not affect each other.
    #[test]
    fn sets_split_by_chunk_in_any_order_give_the_same_world() {
        let (_, stone) = stone_world();
        let ops = random_ops(11, 4000, &[AIR, stone]);
        let in_order = build(&ops);
        let mut by_chunk: Vec<Op> = ops.clone();
        // A stable sort keeps the order of sets within one chunk.
        by_chunk.sort_by_key(|op| match *op {
            Op::Set(pos, _) | Op::Get(pos) => {
                let chunk = BlockWorld::chunk_of(pos);
                (-chunk.x, chunk.y)
            }
        });
        assert!(build(&by_chunk) == in_order);
    }

    // Issue #750: a chunk shared with a copy of the world is the same in
    // both, and a change to either after the sharing leaves the other as
    // it was.
    #[test]
    fn a_shared_chunk_changes_only_in_the_world_that_changes_it() {
        let (_, stone) = stone_world();
        let mut world = BlockWorld::new();
        let pos = IVec3::new(3, 5, 7);
        let chunk = BlockWorld::chunk_of(pos);
        assert!(world.set(pos, stone).is_ok());
        let mut copy = BlockWorld::new();
        copy.share_chunk(&world, chunk);
        assert_eq!(copy.get(pos), Ok(stone), "the copy holds the block");
        assert!(world.set(pos, AIR).is_ok());
        assert_eq!(copy.get(pos), Ok(stone), "the copy keeps its block");
        assert!(copy.set(pos + IVec3::Y, stone).is_ok());
        assert_eq!(
            world.get(pos + IVec3::Y),
            Ok(AIR),
            "the world keeps its air"
        );
        copy.share_chunk(&BlockWorld::new(), chunk);
        assert_eq!(copy.get(pos), Ok(AIR), "a chunk the other lacks is let go");
    }
}

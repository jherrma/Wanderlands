//! The world as data: every place holds exactly one block, and empty space is
//! air (`specification/BLOCKS.md`, What a block is). This module holds no
//! rendering; a renderer reads it.
//!
//! Places run from level 0 to level 511, and the world is grouped into chunks
//! of 16 by 16 blocks, each reaching the full height
//! (`game-mechanics/WORLD.md`, World height, Chunks). Until the block list is
//! loaded as data, the world knows two kinds, air and stone (`WORK.md`, BLK).

#![allow(
    dead_code,
    reason = "the world is read by world generation and the renderer, which do not use it yet"
)]

use std::collections::HashMap;
use std::fmt;

use bevy::math::{IVec2, IVec3};

use crate::blocks::is_valid_id;

/// The lowest level (`game-mechanics/WORLD.md`, World height).
pub const LOWEST_LEVEL: i32 = 0;
/// The highest level (`game-mechanics/WORLD.md`, World height).
pub const HIGHEST_LEVEL: i32 = 511;
/// Chunk width and depth in blocks (`game-mechanics/WORLD.md`, Chunks).
pub const CHUNK_WIDTH: i32 = 16;

/// The id of air (`game-mechanics/BLOCKS.md`, Ids).
pub const AIR_ID: &str = "wanderlands:air";
/// The id of stone (`game-mechanics/BLOCKS.md`, Ids).
pub const STONE_ID: &str = "wanderlands:stone";

/// Levels in one chunk column, from the lowest to the highest level.
const HEIGHT: usize = (HIGHEST_LEVEL - LOWEST_LEVEL + 1) as usize;
const CHUNK_AREA: usize = (CHUNK_WIDTH * CHUNK_WIDTH) as usize;

/// A block kind known to a registry. Only the registry that made it can name
/// its id; saves and messages store the id, never this number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockKind(u16);

/// Air is always the first kind of every registry.
pub const AIR: BlockKind = BlockKind(0);

/// Why a block kind could not be added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    /// The id is already taken by another kind.
    Duplicate(String),
    /// The id breaks the id rules (`AGENTS.md`, Block and item ids).
    InvalidId(String),
    /// No more kinds fit.
    Full,
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegistryError::Duplicate(id) => write!(f, "block kind {id} is already defined"),
            RegistryError::InvalidId(id) => write!(f, "{id:?} is not a valid block id"),
            RegistryError::Full => write!(f, "no more block kinds can be added"),
        }
    }
}

/// The block kinds the world can hold, each under exactly one id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockRegistry {
    ids: Vec<String>,
    by_id: HashMap<String, BlockKind>,
}

impl BlockRegistry {
    /// A registry that holds only air.
    pub fn new() -> Self {
        let mut registry = BlockRegistry {
            ids: Vec::new(),
            by_id: HashMap::new(),
        };
        registry.ids.push(AIR_ID.to_owned());
        registry.by_id.insert(AIR_ID.to_owned(), AIR);
        registry
    }

    /// The two kinds of the first world: air and stone (`WORK.md`, BLK).
    pub fn bootstrap() -> Self {
        let mut registry = Self::new();
        // Stone is a valid, new id, so adding it cannot fail; if it ever did,
        // the registry still holds air and the world stays usable.
        let _ = registry.register(STONE_ID);
        registry
    }

    /// Adds a block kind under `id`. An id can be added only once.
    pub fn register(&mut self, id: &str) -> Result<BlockKind, RegistryError> {
        if !is_valid_id(id) {
            return Err(RegistryError::InvalidId(id.to_owned()));
        }
        if self.by_id.contains_key(id) {
            return Err(RegistryError::Duplicate(id.to_owned()));
        }
        let index = u16::try_from(self.ids.len()).map_err(|_| RegistryError::Full)?;
        let kind = BlockKind(index);
        self.ids.push(id.to_owned());
        self.by_id.insert(id.to_owned(), kind);
        Ok(kind)
    }

    /// The kind with this full id, if it is defined.
    pub fn kind(&self, id: &str) -> Option<BlockKind> {
        self.by_id.get(id).copied()
    }

    /// The full id of a kind, if this registry made it.
    pub fn id(&self, kind: BlockKind) -> Option<&str> {
        self.ids.get(usize::from(kind.0)).map(String::as_str)
    }
}

impl Default for BlockRegistry {
    fn default() -> Self {
        Self::new()
    }
}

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
}

impl Chunk {
    fn empty() -> Self {
        Chunk {
            blocks: vec![AIR; CHUNK_AREA * HEIGHT].into_boxed_slice(),
        }
    }

    fn is_all_air(&self) -> bool {
        self.blocks.iter().all(|&kind| kind == AIR)
    }
}

/// The blocks of a world, grouped into chunks. Every place never set is air.
#[derive(Debug, Clone, Default)]
pub struct BlockWorld {
    chunks: HashMap<IVec2, Chunk>,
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
        let (chunk, index) = locate(pos)?;
        if kind == AIR && !self.chunks.contains_key(&chunk) {
            return Ok(());
        }
        let chunk = self.chunks.entry(chunk).or_insert_with(Chunk::empty);
        if let Some(slot) = chunk.blocks.get_mut(index) {
            *slot = kind;
        }
        Ok(())
    }

    /// Which chunk holds a place: its column, counted in chunks.
    pub fn chunk_of(pos: IVec3) -> IVec2 {
        IVec2::new(pos.x.div_euclid(CHUNK_WIDTH), pos.z.div_euclid(CHUNK_WIDTH))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        for y in [HIGHEST_LEVEL + 1, 1000, i32::MAX] {
            let pos = IVec3::new(-3, y, 7);
            assert_eq!(
                world.get(pos),
                Err(OutsideWorld(pos)),
                "level {y} is above 511"
            );
            assert_eq!(world.set(pos, stone), Err(OutsideWorld(pos)), "level {y}");
        }
        assert_eq!(world, BlockWorld::new(), "a failed set changes nothing");
    }

    // The edges of the world height are inside it (game-mechanics/WORLD.md:
    // level 0 to level 511).
    #[test]
    fn level_0_and_level_511_are_part_of_the_world() {
        let (_, stone) = stone_world();
        let mut world = BlockWorld::new();
        for y in [LOWEST_LEVEL, HIGHEST_LEVEL] {
            let pos = IVec3::new(0, y, 0);
            assert_eq!(world.set(pos, stone), Ok(()), "level {y} is in the world");
            assert_eq!(world.get(pos), Ok(stone));
        }
    }

    // Acceptance: a block kind cannot be added twice under one id.
    #[test]
    fn a_block_kind_cannot_be_added_twice_under_one_id() {
        let mut registry = BlockRegistry::bootstrap();
        for id in [AIR_ID, STONE_ID] {
            assert_eq!(
                registry.register(id),
                Err(RegistryError::Duplicate(id.to_owned())),
                "{id} is already defined"
            );
        }
        let first = registry.register("wanderlands:dirt");
        assert!(first.is_ok(), "a new id can be added once");
        assert_eq!(
            registry.register("wanderlands:dirt"),
            Err(RegistryError::Duplicate("wanderlands:dirt".to_owned()))
        );
        assert_eq!(
            registry.kind("wanderlands:dirt"),
            first.ok(),
            "the first kind stays"
        );
    }

    #[test]
    fn the_first_world_has_air_and_stone_under_their_ids() {
        let registry = BlockRegistry::bootstrap();
        assert_eq!(registry.kind(AIR_ID), Some(AIR));
        let stone = registry.kind(STONE_ID);
        assert!(
            stone.is_some() && stone != Some(AIR),
            "stone is its own kind"
        );
        assert_eq!(stone.and_then(|kind| registry.id(kind)), Some(STONE_ID));
    }

    #[test]
    fn an_invalid_id_is_refused() {
        // AGENTS.md, Block and item ids.
        let mut registry = BlockRegistry::new();
        for bad in ["stone", "Wanderlands:stone", "wanderlands:", ""] {
            assert_eq!(
                registry.register(bad),
                Err(RegistryError::InvalidId(bad.to_owned()))
            );
        }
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
        for seed in 1..=20 {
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
}

//! Ore veins and the pockets of dirt and gravel in the stone
//! (`specification/WORLD.md`, Terrain; `game-mechanics/WORLD.md`, Ore; issue
//! #66).
//!
//! What lies in the ground, how much of it and at which levels is defined in
//! `data/scripts/core/ores.lua`. This file finds the places: the veins that
//! start in a chunk are drawn from streams of the seed named for that chunk
//! and for the kind of vein, so they are the same whichever chunk asks for
//! them. A chunk asks for the veins of the chunks around it too, always in
//! the same order, so a vein that crosses a chunk border is whole however
//! its chunks are made.

use std::collections::BTreeSet;
use std::rc::Rc;

use bevy::math::{IVec2, IVec3};
use bevy::platform::collections::{HashMap, HashSet};

use super::super::caves::draw_in;
use super::super::seed::{SeedStream, WorldSeed};
use super::super::terrain::Terrain;

/// The width of a chunk in blocks (`game-mechanics/WORLD.md`, Chunks).
const CHUNK: i32 = 16;

/// The most blocks a vein may have.
pub const MOST_BLOCKS: u32 = 64;
/// The most veins of one kind that may be tried in a chunk.
pub const MOST_TRIES: u32 = 64;

/// A vein stays within this many columns of where it starts, so that it
/// reaches no farther than the chunks next to the one it starts in. A vein of
/// the base game comes nowhere near it.
const REACH: i32 = CHUNK;

/// The most chunks whose veins are kept at once.
const MOST_KEPT: usize = 4096;

/// How the veins of a kind are spread over its levels
/// (`game-mechanics/WORLD.md`, Ore).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spread {
    /// As common at every level.
    Uniform,
    /// Most common at the middle level, thinning out towards both ends.
    Triangle,
}

/// One kind of vein or pocket. Each pair is the least and the most.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VeinKind {
    /// The block it is made of.
    pub block: &'static str,
    /// The blocks of one vein.
    pub size: (u32, u32),
    /// The veins tried in each chunk.
    pub tries: (u32, u32),
    /// The chance of each try, in percent.
    pub chance: u32,
    /// The levels at which its blocks lie.
    pub levels: (i32, i32),
    pub spread: Spread,
}

impl VeinKind {
    /// The level a vein starts at.
    fn start_level(&self, stream: &mut SeedStream) -> i32 {
        let (low, high) = self.levels;
        let span = high.abs_diff(low);
        let up = match self.spread {
            Spread::Uniform => draw_up_to(stream, span),
            // The sum of two draws of half the levels each.
            Spread::Triangle => draw_up_to(stream, span / 2) + draw_up_to(stream, span - span / 2),
        };
        low + up
    }

    /// One vein that starts at `start`: it grows by one block at a time, at a
    /// random side of a random block it has, so its form is irregular.
    fn grow(&self, stream: &mut SeedStream, start: IVec3) -> Vec<IVec3> {
        let size = draw(stream, self.size) as usize;
        let mut blocks = vec![start];
        while blocks.len() < size {
            let from = blocks[(stream.next_u64() % blocks.len() as u64) as usize];
            let side = SIDES[(stream.next_u64() % SIDES.len() as u64) as usize];
            // Past the last coordinate this is `from` again, which it has.
            let next = from.saturating_add(side);
            let off = (next - start).abs();
            if next.y < self.levels.0
                || next.y > self.levels.1
                || off.x > REACH
                || off.z > REACH
                || blocks.contains(&next)
            {
                continue;
            }
            blocks.push(next);
            // game-mechanics/WORLD.md, Ore: never a cube.
            if blocks.len() == size && is_cube(&blocks) {
                blocks.pop();
            }
        }
        blocks
    }
}

/// The six sides of a block.
const SIDES: [IVec3; 6] = [
    IVec3::X,
    IVec3::NEG_X,
    IVec3::Y,
    IVec3::NEG_Y,
    IVec3::Z,
    IVec3::NEG_Z,
];

fn draw(stream: &mut SeedStream, (least, most): (u32, u32)) -> u32 {
    draw_in(stream, (u64::from(least), u64::from(most))) as u32
}

/// A whole number from 0 to `most`, both included.
fn draw_up_to(stream: &mut SeedStream, most: u32) -> i32 {
    draw(stream, (0, most)) as i32
}

/// Whether `blocks`, all different, fill a cube of more than one block.
fn is_cube(blocks: &[IVec3]) -> bool {
    let low = blocks.iter().copied().reduce(IVec3::min);
    let high = blocks.iter().copied().reduce(IVec3::max);
    let (Some(low), Some(high)) = (low, high) else {
        return false;
    };
    let sides = high - low + IVec3::ONE;
    sides.x > 1
        && sides.x == sides.y
        && sides.x == sides.z
        && sides.x.pow(3) as usize == blocks.len()
}

/// The veins that start in one chunk, those of each kind apart.
type ChunkVeins = Vec<Vec<Vec<IVec3>>>;

/// The veins of one world. Those of a chunk are kept, as every chunk next to
/// it asks for them too.
#[derive(Debug)]
pub struct Ores {
    seed: WorldSeed,
    /// Each kind with the name of its stream.
    kinds: Vec<(VeinKind, String)>,
    kept: HashMap<IVec2, Rc<ChunkVeins>>,
}

impl Ores {
    /// The veins of the kinds `kinds` in the world of `seed`.
    pub fn new(seed: WorldSeed, kinds: &[VeinKind]) -> Self {
        // A stream is named for the block and for how many kinds of that
        // block come before it, so that a change to one kind moves no other.
        let named = kinds.iter().enumerate().map(|(at, kind)| {
            let before = kinds[..at].iter().filter(|k| k.block == kind.block);
            (*kind, format!("veins/{}/{}", kind.block, before.count()))
        });
        Self {
            seed,
            kinds: named.collect(),
            kept: HashMap::default(),
        }
    }

    /// The veins that start in `chunk`, before anything is known of the land
    /// they lie in.
    fn starting_in(&mut self, chunk: IVec2) -> Rc<ChunkVeins> {
        if let Some(known) = self.kept.get(&chunk) {
            return Rc::clone(known);
        }
        let veins = self.kinds.iter().map(|(kind, name)| {
            let mut stream = self.seed.stream_at(name, chunk.x, chunk.y);
            let tries = draw(&mut stream, kind.tries);
            (0..tries)
                .filter_map(|_| {
                    let made = draw(&mut stream, (1, 100)) <= kind.chance;
                    made.then(|| {
                        let x = chunk.x * CHUNK + draw_up_to(&mut stream, CHUNK as u32 - 1);
                        let z = chunk.y * CHUNK + draw_up_to(&mut stream, CHUNK as u32 - 1);
                        let y = kind.start_level(&mut stream);
                        kind.grow(&mut stream, IVec3::new(x, y, z))
                    })
                })
                .collect()
        });
        let veins: Rc<ChunkVeins> = Rc::new(veins.collect());
        if self.kept.len() >= MOST_KEPT {
            self.kept.clear();
        }
        self.kept.insert(chunk, Rc::clone(&veins));
        veins
    }
}

/// Puts the veins and pockets of the given columns into the stone: hands
/// `put` each place with its block. `carved` are the places caves and ravines
/// opened in these columns, where no stone is left.
pub fn write_ores(
    terrain: &Terrain,
    ores: &mut Ores,
    carved: &HashSet<IVec3>,
    columns: &[IVec2],
    mut put: impl FnMut(IVec3, &'static str),
) {
    let wanted: HashSet<IVec2> = columns.iter().copied().collect();
    let chunks: BTreeSet<(i32, i32)> = columns
        .iter()
        .map(|column| column.div_euclid(IVec2::splat(CHUNK)).into())
        .collect();
    // The chunks next to the last ones there are do not exist.
    let there_is = |at: i32| (i32::MIN / CHUNK..=i32::MAX / CHUNK).contains(&at);
    // A set in order: where two veins meet, the same one gets the place
    // whichever chunks are asked for.
    let around: BTreeSet<(i32, i32)> = chunks
        .iter()
        .flat_map(|&(x, z)| (-1..=1).flat_map(move |dx| (-1..=1).map(move |dz| (x + dx, z + dz))))
        .filter(|&(x, z)| there_is(x) && there_is(z))
        .collect();
    let veins: Vec<Rc<ChunkVeins>> = around
        .into_iter()
        .map(|chunk| ores.starting_in(chunk.into()))
        .collect();
    let mut taken: HashSet<IVec3> = HashSet::default();
    for (at, (kind, _)) in ores.kinds.iter().enumerate() {
        for &pos in veins
            .iter()
            .flat_map(|of_chunk| of_chunk[at].iter().flatten())
        {
            if wanted.contains(&IVec2::new(pos.x, pos.z))
                && terrain.is_stone(pos)
                && !carved.contains(&pos)
                && taken.insert(pos)
            {
                put(pos, kind.block);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::kinds::air::AIR_ID;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::scripting::content::core;
    use crate::worldgen::caves::{Caves, write_caves};
    use crate::worldgen::generate::generate_blocks;
    use crate::worldgen::terrain::write_terrain;

    type Blocks = HashMap<IVec3, &'static str>;

    /// A block, the levels of its veins and the blocks of one vein.
    type Row = (&'static str, (i32, i32), (usize, usize));

    /// The rows of the MVP of the tables in `game-mechanics/WORLD.md`, Ore.
    const TABLE: [Row; 9] = [
        ("wanderlands:block:coal_ore", (0, 192), (3, 8)),
        ("wanderlands:block:coal_ore", (0, 96), (3, 8)),
        ("wanderlands:block:copper_ore", (0, 112), (3, 5)),
        ("wanderlands:block:iron_ore", (0, 72), (3, 8)),
        ("wanderlands:block:iron_ore", (80, 192), (3, 8)),
        ("wanderlands:block:gold_ore", (0, 31), (2, 6)),
        ("wanderlands:block:diamond_ore", (0, 15), (2, 6)),
        ("wanderlands:block:dirt", (0, 160), (33, 33)),
        ("wanderlands:block:gravel", (0, 192), (33, 33)),
    ];

    fn is_ore(id: &str) -> bool {
        id.ends_with("_ore")
    }

    fn columns_of(chunk: IVec2) -> Vec<IVec2> {
        (0..CHUNK)
            .flat_map(|z| (0..CHUNK).map(move |x| chunk * CHUNK + IVec2::new(x, z)))
            .collect()
    }

    fn generated(seed: WorldSeed, columns: &[IVec2]) -> Blocks {
        let mut blocks = Blocks::default();
        generate_blocks(seed, columns, 0, |pos, block| {
            blocks.insert(pos, block.id);
        });
        blocks
    }

    /// The land with its caves, as it is before any vein is put into it.
    fn bare_land(seed: WorldSeed, columns: &[IVec2]) -> Blocks {
        let mut blocks = Blocks::default();
        let terrain = Terrain::new(seed);
        write_terrain(&terrain, columns, |pos, id| {
            blocks.insert(pos, id);
        });
        let mut caves = Caves::new(&terrain);
        write_caves(&terrain, &mut caves, columns, |pos, id| {
            blocks.insert(pos, id);
        });
        blocks
    }

    /// A few chunks far apart, for a small sample of many places.
    fn some_chunks() -> impl Iterator<Item = IVec2> {
        (0..8).map(|i| IVec2::new(i * 37 - 90, 60 - i * 29))
    }

    // Issue #66 and game-mechanics/WORLD.md, Ore: ore and pockets take the
    // place of stone only, each within its levels, and every ore is found.
    #[test]
    fn ores_and_pockets_lie_only_in_stone_and_within_their_levels() {
        let seed = WorldSeed::chosen(66);
        let mut found = BTreeSet::new();
        for chunk in some_chunks() {
            let columns = columns_of(chunk);
            let before = bare_land(seed, &columns);
            for (pos, id) in generated(seed, &columns) {
                if before.get(&pos) == Some(&id) || !TABLE.iter().any(|row| row.0 == id) {
                    continue;
                }
                assert_eq!(before.get(&pos), Some(&STONE_ID), "{id} at {pos}");
                assert!(
                    TABLE
                        .iter()
                        .any(|(of, (low, high), _)| *of == id && (*low..=*high).contains(&pos.y)),
                    "{id} at level {}",
                    pos.y
                );
                found.insert(id);
            }
        }
        let all: BTreeSet<&str> = TABLE.iter().map(|row| row.0).collect();
        assert_eq!(found, all, "every kind is found in the sample");
    }

    // AGENTS.md rule 27: a vein that crosses a chunk border is the same
    // whichever chunk is made first, and whole.
    #[test]
    fn veins_cross_chunk_borders_and_do_not_depend_on_the_order_of_the_chunks() {
        let seed = WorldSeed::chosen(1066);
        let chunks: Vec<IVec2> = (0..2)
            .flat_map(|z| (0..2).map(move |x| IVec2::new(x - 1, z)))
            .collect();
        let one_by_one = |chunks: &mut dyn Iterator<Item = &IVec2>| -> Blocks {
            chunks
                .flat_map(|&chunk| generated(seed, &columns_of(chunk)))
                .collect()
        };
        let forwards = one_by_one(&mut chunks.iter());
        let backwards = one_by_one(&mut chunks.iter().rev());
        let columns: Vec<IVec2> = chunks.iter().flat_map(|&chunk| columns_of(chunk)).collect();
        let at_once = generated(seed, &columns);
        assert!(forwards == backwards, "backwards");
        assert!(forwards == at_once, "all at once");
        // The veins themselves, uncut, and whether the world holds them so.
        let content = core();
        let mut ores = Ores::new(seed, content.veins());
        let before = bare_land(seed, &columns);
        let mut crossing = 0;
        for (kind, vein) in chunks.iter().flat_map(|&chunk| {
            let of_chunk = ores.starting_in(chunk);
            content
                .veins()
                .iter()
                .zip(of_chunk.iter())
                .flat_map(|(kind, veins)| veins.iter().map(move |vein| (kind, vein.clone())))
                .collect::<Vec<_>>()
        }) {
            let in_stone = |pos: &IVec3| before.get(pos) == Some(&STONE_ID);
            let chunks: BTreeSet<(i32, i32)> = vein
                .iter()
                .map(|pos| (pos.x.div_euclid(CHUNK), pos.z.div_euclid(CHUNK)))
                .collect();
            if chunks.len() < 2 || !vein.iter().all(in_stone) || !is_ore(kind.block) {
                continue;
            }
            crossing += 1;
            for pos in &vein {
                assert!(
                    forwards.get(pos).is_some_and(|id| is_ore(id)),
                    "{} at {pos} is missing",
                    kind.block
                );
            }
        }
        assert!(crossing > 0, "some veins of the sample cross a border");
    }

    // game-mechanics/WORLD.md, Ore: the size of a vein is that of its kind,
    // and its blocks hang together, inside its levels.
    #[test]
    fn a_vein_is_one_piece_of_the_size_of_its_kind() {
        let kinds = core().veins();
        assert_eq!(kinds.len(), TABLE.len(), "the rows of the MVP");
        let mut ores = Ores::new(WorldSeed::chosen(5), kinds);
        for chunk in columns_of(IVec2::new(-1, 0)) {
            let veins = ores.starting_in(chunk);
            for ((block, (low, high), (least, most)), of_kind) in TABLE.iter().zip(veins.iter()) {
                for vein in of_kind {
                    assert!((*least..=*most).contains(&vein.len()), "{block}: {vein:?}");
                    let all: HashSet<IVec3> = vein.iter().copied().collect();
                    let mut reached: HashSet<IVec3> = HashSet::default();
                    let mut next = vec![vein[0]];
                    while let Some(pos) = next.pop() {
                        if all.contains(&pos) && reached.insert(pos) {
                            next.extend(SIDES.map(|side| pos + side));
                        }
                    }
                    assert_eq!(reached.len(), vein.len(), "{block} in pieces: {vein:?}");
                    assert!(
                        vein.iter().all(|pos| (*low..=*high).contains(&pos.y)),
                        "{block}: {vein:?}"
                    );
                }
            }
        }
    }

    // Issue #66: an irregular form, not a cube. Two levels only, so that
    // eight blocks often come near to one.
    #[test]
    fn a_vein_is_never_a_cube() {
        let flat = VeinKind {
            block: STONE_ID,
            size: (8, 8),
            tries: (64, 64),
            chance: 100,
            levels: (4, 5),
            spread: Spread::Uniform,
        };
        let mut ores = Ores::new(WorldSeed::chosen(8), &[flat]);
        for chunk in columns_of(IVec2::ZERO) {
            for vein in &ores.starting_in(chunk)[0] {
                let low = vein.iter().copied().fold(vein[0], IVec3::min);
                let high = vein.iter().copied().fold(vein[0], IVec3::max);
                assert_ne!(high - low, IVec3::ONE, "{vein:?} is a cube");
            }
        }
    }

    // game-mechanics/WORLD.md, Ore: how many veins a chunk has on average,
    // and "triangle" and "uniform".
    #[test]
    fn veins_are_as_common_as_their_tries_and_spread_as_their_kind_says() {
        let chunks = columns_of(IVec2::new(3, -2));
        let mut ores = Ores::new(WorldSeed::chosen(12), core().veins());
        let mut starts: Vec<Vec<i32>> = vec![Vec::new(); TABLE.len()];
        for &chunk in &chunks {
            for (starts, veins) in starts.iter_mut().zip(ores.starting_in(chunk).iter()) {
                starts.extend(veins.iter().map(|vein| vein[0].y));
            }
        }
        // 256 chunks; the average tries of the table, in the order of TABLE.
        let average = [1.5, 1.5, 1.5, 1.5, 1.5, 0.25, 0.15, 7.0, 14.0];
        for ((row, average), starts) in TABLE.iter().zip(average).zip(&starts) {
            let expected = average * chunks.len() as f64;
            // At most four standard deviations of a yes or no in each chunk.
            let off = (starts.len() as f64 - expected).abs();
            assert!(off <= 32.0, "{}: {} veins", row.0, starts.len());
        }
        // The share of the veins in the middle half of the levels: a half
        // where they are spread evenly, three quarters in a triangle.
        let in_the_middle = |at: usize| {
            let (low, high) = TABLE[at].1;
            let quarter = (high - low) / 4;
            let middle = low + quarter..=high - quarter;
            let count = starts[at].iter().filter(|y| middle.contains(y)).count();
            count as f64 / starts[at].len() as f64
        };
        let (coal, lower_coal, iron) = (in_the_middle(0), in_the_middle(1), in_the_middle(3));
        assert!((0.65..0.85).contains(&coal), "coal, a triangle: {coal}");
        assert!(
            (0.4..0.6).contains(&lower_coal),
            "lower coal, uniform: {lower_coal}"
        );
        assert!((0.4..0.6).contains(&iron), "iron, uniform: {iron}");
    }

    // specification/WORLD.md, Caves: ore is often exposed in cave walls.
    #[test]
    fn ore_shows_in_cave_walls() {
        let seed = WorldSeed::chosen(66);
        let shown = some_chunks()
            .map(|chunk| {
                let blocks = generated(seed, &columns_of(chunk));
                let terrain = Terrain::new(seed);
                blocks
                    .iter()
                    .filter(|(pos, id)| {
                        is_ore(id)
                            && SIDES.iter().any(|&side| {
                                let next = **pos + side;
                                let surface = terrain.column(IVec2::new(next.x, next.z)).surface;
                                next.y < surface && blocks.get(&next) == Some(&AIR_ID)
                            })
                    })
                    .count()
            })
            .sum::<usize>();
        assert!(shown > 0, "ore beside the open space of a cave");
    }
}

//! Caves and ravines, carved out of the land after it has been shaped
//! (`specification/WORLD.md`, Caves, Ravines; `game-mechanics/WORLD.md`,
//! Caves and ravines, Reference heights).
//!
//! Four kinds of open space are carved:
//!
//! - Carved tunnels: a winding tunnel that starts in one chunk in 256 and
//!   runs 85 to 112 blocks, across several chunks; one in four widens into a
//!   main room at its start.
//! - Ravines: a long, deep, narrow cut that starts in one chunk in 256 and
//!   runs 85 to 127 blocks.
//! - Large open caverns, where one three-dimensional noise value is high.
//! - Long thin winding caves, where two three-dimensional noise values are
//!   both near zero.
//!
//! Whether a place is carved is a pure function of the seed and the place:
//! a tunnel or ravine is worked out from the seed and the chunk it starts in,
//! and every chunk within its reach works it out the same way. So a cave
//! that crosses a chunk border is the same from both chunks, and the order in
//! which chunks are made changes nothing.
//!
//! Air that a cave leaves at level 10 and below is lava. Level 0, the
//! bedrock floor, is never carved. Under water the top blocks of a column
//! are kept, so no cave opens under the sea or a river.
//!
//! The paths use only additions and multiplications of `f64` and fixed
//! directions from a table, never sine or cosine, so they are the same on
//! every target.

use std::collections::HashMap;
use std::f64::consts::FRAC_1_SQRT_2;

use bevy::math::{IVec2, IVec3};

use crate::blocks::breaking::LAVA_ID;
use crate::blocks::kinds::air::AIR_ID;

use super::noise::Noise3;
use super::seed::{SeedStream, WorldSeed};
use super::terrain::{Column, Terrain};
use super::tuning::{AS_SPEC, Tuning};

/// The width of a chunk in blocks (`game-mechanics/WORLD.md`, Chunks).
const CHUNK: i32 = 16;

/// One carved tunnel starts in one chunk in this many, and one ravine in
/// one chunk in this many (`game-mechanics/WORLD.md`, Caves and ravines).
const TUNNEL_ONE_IN_CHUNKS: u64 = 256;
const RAVINE_ONE_IN_CHUNKS: u64 = 256;

/// A tunnel is 85 to 112 blocks long (Caves and ravines).
const TUNNEL_LENGTH: (u64, u64) = (85, 112);
/// A ravine is 85 to 127 blocks long.
const RAVINE_LENGTH: (u64, u64) = (85, 127);
/// Carved caves lie between levels 8 and 180, more likely between 8 and 47.
const CAVE_LOWEST: f64 = 8.0;
const CAVE_HIGHEST: f64 = 180.0;
const CAVE_LIKELY_TOP: u64 = 47;
/// Three tunnels in four start between levels 8 and 47. Default chosen: the
/// spec says only "more likely".
const LIKELY_LOW_ONE_IN: u64 = 4;
/// A ravine starts at a level from 10 to 72.
const RAVINE_START: (u64, u64) = (10, 72);
/// A ravine is up to 62 blocks deep: half of it above its start level, half
/// below. The least half depth is a default chosen.
const RAVINE_HALF_DEPTH: (u64, u64) = (3, 31);
/// A ravine is usually under 15 blocks wide: its half width at the middle.
/// Defaults chosen within that.
const RAVINE_HALF_WIDTH: (u64, u64) = (2, 6);
/// One tunnel in four has a main room, 5 to 15 blocks across and 1 to 14
/// blocks high.
const ROOM_ONE_IN: u64 = 4;
const ROOM_ACROSS: (u64, u64) = (5, 15);
const ROOM_HIGH: (u64, u64) = (1, 14);
/// A tunnel is 2 to 38 blocks wide and 1 to 36 high. Most tunnels are
/// narrow; one in eight is wide. The split is a default chosen.
const WIDE_TUNNEL_ONE_IN: u64 = 8;
const NARROW_HALF_WIDTH: (u64, u64) = (1, 3);
const WIDE_HALF_WIDTH: (u64, u64) = (4, 19);
const MOST_HALF_HEIGHT: f64 = 18.0;

/// How far a tunnel or ravine can reach from the chunk it starts in, in
/// chunks: its greatest length and width, rounded up.
const REACH_CHUNKS: i32 = 10;

/// Large open caverns: the noise boxes, the levels they lie between, how far
/// below the surface they stay, and the noise value above which a place is
/// carved. Defaults chosen: their sizes are open in the game spec.
const CAVERN_CELL: (u32, u32) = (64, 24);
const CAVERN_LEVELS: (i32, i32) = (8, 56);
const CAVERN_ROOF: i32 = 8;
const CAVERN_FROM: f64 = 0.42;
/// Long thin winding caves: the noise boxes, the levels they lie between,
/// and how near zero both noise values must be. Defaults chosen.
const THIN_CELL: (u32, u32) = (48, 24);
const THIN_LEVELS: (i32, i32) = (8, 128);
const THIN_WIDTH: f64 = 0.035;

/// Under water (a column whose surface is at sea level or below) this many
/// top blocks are never carved, so no cave opens under the water. Default
/// chosen: the spec does not say how caves meet the sea.
const WET_ROOF: i32 = 4;

/// Air that generation leaves at this level and below is lava
/// (`game-mechanics/WORLD.md`, Reference heights).
pub const LAVA_UP_TO: i32 = 10;

/// The noise is worked out at every fourth block and blended in between,
/// which gives the same value whichever chunk asks, at a fraction of the
/// work.
const LATTICE: i32 = 4;
/// The lattice reaches up to this level, above the highest land.
const LATTICE_TOP: i32 = 196;

/// The 16 directions a tunnel or ravine can head in, a sixteenth of a turn
/// apart, as (x, z) steps of one block.
fn heading(index: u64) -> (f64, f64) {
    const QUARTER: [(f64, f64); 4] = [
        (1.0, 0.0),
        (0.923_879_532_511_286_7, 0.382_683_432_365_089_8),
        (FRAC_1_SQRT_2, FRAC_1_SQRT_2),
        (0.382_683_432_365_089_8, 0.923_879_532_511_286_7),
    ];
    let (mut x, mut z) = QUARTER[(index % 4) as usize];
    for _ in 0..(index / 4) % 4 {
        (x, z) = (-z, x);
    }
    (x, z)
}

/// A whole number from `range.0` to `range.1`, both included.
fn draw_in(stream: &mut SeedStream, range: (u64, u64)) -> u64 {
    range.0 + stream.next_u64() % (range.1 - range.0 + 1)
}

/// One carved ellipsoid: a centre, a radius across and a radius up.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Blob {
    centre: [f64; 3],
    across: f64,
    up: f64,
}

impl Blob {
    /// Whether the block at `pos` lies inside, measured at its middle.
    fn holds(&self, pos: IVec3) -> bool {
        let dx = (f64::from(pos.x) + 0.5 - self.centre[0]) / self.across;
        let dy = (f64::from(pos.y) + 0.5 - self.centre[1]) / self.up;
        let dz = (f64::from(pos.z) + 0.5 - self.centre[2]) / self.across;
        dx * dx + dy * dy + dz * dz <= 1.0
    }

    /// Whether the blob reaches the column (x, z) at all.
    fn reaches_column(&self, column: IVec2) -> bool {
        let dx = (f64::from(column.x) + 0.5 - self.centre[0]).abs();
        let dz = (f64::from(column.y) + 0.5 - self.centre[2]).abs();
        dx <= self.across && dz <= self.across
    }

    /// Whether the blob reaches the box of columns from `min` to `max`.
    fn reaches_box(&self, min: IVec2, max: IVec2) -> bool {
        let r = self.across + 1.0;
        self.centre[0] + r >= f64::from(min.x)
            && self.centre[0] - r <= f64::from(max.x) + 1.0
            && self.centre[2] + r >= f64::from(min.y)
            && self.centre[2] - r <= f64::from(max.y) + 1.0
    }
}

/// A thinner end: 0 at the ends of a path and 1 at its middle, in straight
/// lines.
fn taper(step: u64, length: u64) -> f64 {
    let t = step as f64 / length.max(1) as f64;
    1.0 - (2.0 * t - 1.0).abs()
}

/// Whether a tunnel or ravine starts, for one draw: one chunk in `one_in`,
/// times `quarters` quarters. The spec's share is exactly a draw that is a
/// multiple of `one_in`.
fn starts(draw: u64, one_in: u64, quarters: u32) -> bool {
    if quarters == AS_SPEC {
        return draw.is_multiple_of(one_in);
    }
    u128::from(draw % one_in) * u128::from(AS_SPEC) < u128::from(quarters)
}

/// The blobs of the tunnel that starts in `chunk`, if one does.
fn tunnel(seed: WorldSeed, chunk: IVec2, quarters: u32) -> Vec<Blob> {
    let mut stream = seed.stream_at("caves/tunnel", chunk.x, chunk.y);
    if !starts(stream.next_u64(), TUNNEL_ONE_IN_CHUNKS, quarters) {
        return Vec::new();
    }
    let x = f64::from(chunk.x) * f64::from(CHUNK) + (stream.next_u64() % 16) as f64 + 0.5;
    let z = f64::from(chunk.y) * f64::from(CHUNK) + (stream.next_u64() % 16) as f64 + 0.5;
    let y = if !stream.next_u64().is_multiple_of(LIKELY_LOW_ONE_IN) {
        draw_in(&mut stream, (CAVE_LOWEST as u64, CAVE_LIKELY_TOP))
    } else {
        draw_in(&mut stream, (CAVE_LIKELY_TOP + 1, CAVE_HIGHEST as u64))
    } as f64
        + 0.5;
    let length = draw_in(&mut stream, TUNNEL_LENGTH);
    let half_width = if stream.next_u64().is_multiple_of(WIDE_TUNNEL_ONE_IN) {
        draw_in(&mut stream, WIDE_HALF_WIDTH)
    } else {
        draw_in(&mut stream, NARROW_HALF_WIDTH)
    } as f64;
    // Height: a half, three quarters or all of the width.
    let half_height =
        (half_width * (2 + stream.next_u64() % 3) as f64 / 4.0).clamp(1.0, MOST_HALF_HEIGHT);
    let mut blobs = Vec::with_capacity(length as usize + 1);
    if stream.next_u64().is_multiple_of(ROOM_ONE_IN) {
        let across = draw_in(&mut stream, ROOM_ACROSS) as f64 / 2.0;
        let high = draw_in(&mut stream, ROOM_HIGH) as f64 / 2.0;
        blobs.push(Blob {
            centre: [x, y, z],
            across,
            up: high,
        });
    }
    let path = Path {
        start: [x, y, z],
        length,
        turn_one_in: 4,
        climb_one_in: 6,
        steepest: 2,
    };
    for (step, centre) in path.walk(&mut stream) {
        let shape = 0.4 + 0.6 * taper(step, length);
        blobs.push(Blob {
            centre,
            across: (half_width * shape).max(1.0),
            up: (half_height * shape).max(1.0),
        });
    }
    blobs
}

/// The blobs of the ravine that starts in `chunk`, if one does.
fn ravine(seed: WorldSeed, chunk: IVec2, quarters: u32) -> Vec<Blob> {
    let mut stream = seed.stream_at("caves/ravine", chunk.x, chunk.y);
    if !starts(stream.next_u64(), RAVINE_ONE_IN_CHUNKS, quarters) {
        return Vec::new();
    }
    let x = f64::from(chunk.x) * f64::from(CHUNK) + (stream.next_u64() % 16) as f64 + 0.5;
    let z = f64::from(chunk.y) * f64::from(CHUNK) + (stream.next_u64() % 16) as f64 + 0.5;
    let y = draw_in(&mut stream, RAVINE_START) as f64 + 0.5;
    let length = draw_in(&mut stream, RAVINE_LENGTH);
    let half_width = draw_in(&mut stream, RAVINE_HALF_WIDTH) as f64;
    let half_depth = draw_in(&mut stream, RAVINE_HALF_DEPTH) as f64;
    let path = Path {
        start: [x, y, z],
        length,
        turn_one_in: 8,
        climb_one_in: 12,
        steepest: 1,
    };
    path.walk(&mut stream)
        .map(|(step, centre)| {
            let shape = taper(step, length);
            Blob {
                centre,
                across: (half_width * (0.3 + 0.7 * shape)).max(1.0),
                up: (half_depth * (0.5 + 0.5 * shape)).max(1.0),
            }
        })
        .collect()
}

/// A winding path of one block per step.
struct Path {
    start: [f64; 3],
    length: u64,
    /// At each step the heading turns a sixteenth with a chance of one in
    /// this many. Defaults chosen.
    turn_one_in: u64,
    /// ... and the climb changes with a chance of one in this many.
    climb_one_in: u64,
    /// The steepest climb, in eighths of a block per step.
    steepest: i64,
}

impl Path {
    /// Each step and the centre of the path at it.
    fn walk<'a>(&self, stream: &'a mut SeedStream) -> impl Iterator<Item = (u64, [f64; 3])> + 'a {
        let mut direction = stream.next_u64() % 16;
        let mut climb: i64 = 0;
        let mut at = self.start;
        let (length, turn, change, steepest) = (
            self.length,
            self.turn_one_in,
            self.climb_one_in,
            self.steepest,
        );
        (0..=length).map(move |step| {
            let here = at;
            let (dx, dz) = heading(direction);
            at[0] += dx;
            at[2] += dz;
            at[1] = (at[1] + climb as f64 * 0.125).clamp(1.5, CAVE_HIGHEST);
            if stream.next_u64().is_multiple_of(turn) {
                direction = if stream.next_u64().is_multiple_of(2) {
                    (direction + 1) % 16
                } else {
                    (direction + 15) % 16
                };
            }
            if stream.next_u64().is_multiple_of(change) {
                climb = (climb + (stream.next_u64() % 3) as i64 - 1).clamp(-steepest, steepest);
            }
            (step, here)
        })
    }
}

/// The three cave noise values at one place: caverns and the two values of
/// the thin winding caves.
type CaveNoise = [f64; 3];

/// The caves of one world around a set of columns.
pub struct Caves {
    blobs: Vec<Blob>,
    /// For each chunk, the blobs that reach into it, by their place in
    /// `blobs`.
    by_chunk: HashMap<IVec2, Vec<usize>>,
    cavern: Noise3,
    thin_a: Noise3,
    thin_b: Noise3,
    /// The noise at every [`LATTICE`]-th level of a lattice column, by the
    /// column's (x, z), worked out once.
    lattice: HashMap<IVec2, Vec<CaveNoise>>,
    /// The cavern noise above which a cavern opens.
    cavern_from: f64,
    /// How far from zero both thin noise values may be in a thin cave.
    thin_width: f64,
}

impl Caves {
    /// The caves that can reach the given columns.
    pub fn new(seed: WorldSeed, columns: &[IVec2]) -> Self {
        Self::tuned(seed, Tuning::default(), columns)
    }

    /// The caves that can reach the given columns, made with `tuning`.
    pub fn tuned(seed: WorldSeed, tuning: Tuning, columns: &[IVec2]) -> Self {
        let mut blobs = Vec::new();
        if let (Some(min), Some(max)) = (
            columns.iter().copied().reduce(IVec2::min),
            columns.iter().copied().reduce(IVec2::max),
        ) {
            let first = min.div_euclid(IVec2::splat(CHUNK)) - REACH_CHUNKS;
            let last = max.div_euclid(IVec2::splat(CHUNK)) + REACH_CHUNKS;
            for cz in first.y..=last.y {
                for cx in first.x..=last.x {
                    let chunk = IVec2::new(cx, cz);
                    let tunnel = tunnel(seed, chunk, tuning.caves);
                    for blob in tunnel.into_iter().chain(ravine(seed, chunk, tuning.caves)) {
                        if blob.reaches_box(min, max) {
                            blobs.push(blob);
                        }
                    }
                }
            }
        }
        let mut by_chunk: HashMap<IVec2, Vec<usize>> = HashMap::new();
        for (index, blob) in blobs.iter().enumerate() {
            let low = |c: f64| ((c - blob.across - 1.0).floor() as i32).div_euclid(CHUNK);
            let high = |c: f64| ((c + blob.across + 1.0).floor() as i32).div_euclid(CHUNK);
            for cz in low(blob.centre[2])..=high(blob.centre[2]) {
                for cx in low(blob.centre[0])..=high(blob.centre[0]) {
                    by_chunk.entry(IVec2::new(cx, cz)).or_default().push(index);
                }
            }
        }
        Self {
            blobs,
            by_chunk,
            cavern: Noise3::new(seed, "caves/caverns", CAVERN_CELL.0, CAVERN_CELL.1),
            thin_a: Noise3::new(seed, "caves/thin_a", THIN_CELL.0, THIN_CELL.1),
            thin_b: Noise3::new(seed, "caves/thin_b", THIN_CELL.0, THIN_CELL.1),
            lattice: HashMap::new(),
            // At the spec's share both are the spec's own values; fewer
            // caves raise the cavern threshold towards the top of the noise
            // and narrow the thin caves, and none leave no cave at all.
            cavern_from: if tuning.caves == AS_SPEC {
                CAVERN_FROM
            } else {
                CAVERN_FROM + (1.0 - CAVERN_FROM) * (1.0 - tuning.caves_factor())
            },
            thin_width: if tuning.caves == AS_SPEC {
                THIN_WIDTH
            } else {
                THIN_WIDTH * tuning.caves_factor()
            },
        }
    }

    /// The noise of the lattice column at (x, z), every [`LATTICE`] levels.
    fn lattice_column(&mut self, at: IVec2) -> &[CaveNoise] {
        let (cavern, thin_a, thin_b) = (self.cavern, self.thin_a, self.thin_b);
        self.lattice.entry(at).or_insert_with(|| {
            (0..=LATTICE_TOP / LATTICE)
                .map(|i| {
                    let pos = IVec3::new(at.x, i * LATTICE, at.y);
                    [cavern.at(pos), thin_a.at(pos), thin_b.at(pos)]
                })
                .collect()
        })
    }

    /// The cave noise of every lattice level of a column, blended from the
    /// four lattice columns around it.
    fn column_noise(&mut self, column: IVec2) -> Vec<CaveNoise> {
        let x0 = column.x.div_euclid(LATTICE) * LATTICE;
        let z0 = column.y.div_euclid(LATTICE) * LATTICE;
        let tx = f64::from(column.x - x0) / f64::from(LATTICE);
        let tz = f64::from(column.y - z0) / f64::from(LATTICE);
        // At the far end of the coordinates the next lattice column is cut
        // to the last one, so nothing runs over.
        let (x1, z1) = (x0.saturating_add(LATTICE), z0.saturating_add(LATTICE));
        let a = self.lattice_column(IVec2::new(x0, z0)).to_vec();
        let b = self.lattice_column(IVec2::new(x1, z0)).to_vec();
        let c = self.lattice_column(IVec2::new(x0, z1)).to_vec();
        let d = self.lattice_column(IVec2::new(x1, z1)).to_vec();
        (0..a.len())
            .map(|i| {
                let mut out = [0.0; 3];
                for (k, value) in out.iter_mut().enumerate() {
                    let get = |v: &Vec<CaveNoise>| v.get(i).map_or(0.0, |n| n[k]);
                    let top = get(&a) + (get(&b) - get(&a)) * tx;
                    let bottom = get(&c) + (get(&d) - get(&c)) * tx;
                    *value = top + (bottom - top) * tz;
                }
                out
            })
            .collect()
    }

    /// The levels of a column that are carved, from the lowest up, for the
    /// land `land` of that column.
    pub fn carved_levels(&mut self, column: IVec2, land: Column) -> Vec<i32> {
        let top = if land.surface <= land.sea_level {
            land.surface - WET_ROOF
        } else {
            land.surface
        };
        if top < 1 {
            return Vec::new();
        }
        let chunk = column.div_euclid(IVec2::splat(CHUNK));
        let blobs: Vec<Blob> = self
            .by_chunk
            .get(&chunk)
            .into_iter()
            .flatten()
            .filter_map(|&index| self.blobs.get(index))
            .filter(|blob| blob.reaches_column(column))
            .copied()
            .collect();
        let noise = self.column_noise(column);
        let at_level = |y: i32| -> CaveNoise {
            let i = (y / LATTICE) as usize;
            let t = f64::from(y % LATTICE) / f64::from(LATTICE);
            let low = noise.get(i).copied().unwrap_or_default();
            let high = noise.get(i + 1).copied().unwrap_or(low);
            [
                low[0] + (high[0] - low[0]) * t,
                low[1] + (high[1] - low[1]) * t,
                low[2] + (high[2] - low[2]) * t,
            ]
        };
        (1..=top)
            .filter(|&y| {
                let pos = IVec3::new(column.x, y, column.y);
                if blobs.iter().any(|blob| blob.holds(pos)) {
                    return true;
                }
                let [cavern, thin_a, thin_b] = at_level(y);
                let in_cavern = (CAVERN_LEVELS.0..=CAVERN_LEVELS.1).contains(&y)
                    && y <= land.surface - CAVERN_ROOF
                    && cavern > self.cavern_from;
                let in_thin = (THIN_LEVELS.0..=THIN_LEVELS.1).contains(&y)
                    && thin_a.abs() < self.thin_width
                    && thin_b.abs() < self.thin_width;
                in_cavern || in_thin
            })
            .collect()
    }

    /// Whether the block at `pos` is carved, for the land `land` of its
    /// column.
    pub fn carves(&mut self, pos: IVec3, land: Column) -> bool {
        self.carved_levels(IVec2::new(pos.x, pos.z), land)
            .contains(&pos.y)
    }
}

/// The block a cave leaves at level `y`: lava at level 10 and below, air
/// above.
pub fn cave_block(y: i32) -> &'static str {
    if y <= LAVA_UP_TO { LAVA_ID } else { AIR_ID }
}

/// Carves the caves and ravines of the given columns out of the land: hands
/// `put` every carved place with air, or lava at level 10 and below.
pub fn write_caves(seed: WorldSeed, columns: &[IVec2], put: impl FnMut(IVec3, &'static str)) {
    write_caves_tuned(seed, Tuning::default(), columns, put);
}

/// Carves the caves and ravines as [`write_caves`] does, made with
/// `tuning`.
pub fn write_caves_tuned(
    seed: WorldSeed,
    tuning: Tuning,
    columns: &[IVec2],
    mut put: impl FnMut(IVec3, &'static str),
) {
    let terrain = Terrain::tuned(seed, tuning);
    let mut caves = Caves::tuned(seed, tuning, columns);
    for &column in columns {
        let land = terrain.column(column);
        for y in caves.carved_levels(column, land) {
            put(IVec3::new(column.x, y, column.y), cave_block(y));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    fn chunk_columns(chunk: IVec2) -> Vec<IVec2> {
        (0..CHUNK)
            .flat_map(|z| (0..CHUNK).map(move |x| chunk * CHUNK + IVec2::new(x, z)))
            .collect()
    }

    fn carved(seed: u64, columns: &[IVec2]) -> HashSet<(IVec3, &'static str)> {
        let mut out = HashSet::new();
        write_caves(WorldSeed::chosen(seed), columns, |pos, id| {
            out.insert((pos, id));
        });
        out
    }

    /// The first chunk, searching outwards from the origin, in which a
    /// tunnel starts for `seed`.
    fn tunnel_chunk(seed: WorldSeed) -> Option<IVec2> {
        (0..64).find_map(|r| {
            (-r..=r)
                .flat_map(|x| (-r..=r).map(move |z| IVec2::new(x, z)))
                .find(|&chunk| !tunnel(seed, chunk, AS_SPEC).is_empty())
        })
    }

    // specification/WORLD.md, Caves: the same seed gives the same caves.
    #[test]
    fn the_same_seed_gives_the_same_caves() {
        let columns = chunk_columns(IVec2::new(2, -3));
        assert_eq!(carved(5, &columns), carved(5, &columns));
    }

    // game-mechanics/WORLD.md, Caves and ravines: a cave is not limited to
    // one chunk. A tunnel crossing a chunk border is carved the same whether
    // its chunks are made one by one or together.
    #[test]
    fn a_cave_is_the_same_whichever_chunk_carves_it() {
        let seed = WorldSeed::chosen(77);
        let start = tunnel_chunk(seed);
        assert!(
            start.is_some(),
            "a tunnel starts within 64 chunks of the origin"
        );
        let Some(start) = start else {
            return;
        };
        let chunks: Vec<IVec2> = (-2..=2)
            .flat_map(|x| (-2..=2).map(move |z| start + IVec2::new(x, z)))
            .collect();
        let mut alone = HashSet::new();
        for &chunk in &chunks {
            alone.extend(carved(77, &chunk_columns(chunk)));
        }
        let all: Vec<IVec2> = chunks.iter().flat_map(|&c| chunk_columns(c)).collect();
        assert_eq!(alone, carved(77, &all));
        let reached: HashSet<IVec2> = alone
            .iter()
            .map(|(pos, _)| IVec2::new(pos.x, pos.z).div_euclid(IVec2::splat(CHUNK)))
            .collect();
        assert!(reached.len() > 1, "the caves cross chunk borders");
    }

    // game-mechanics/WORLD.md, Caves and ravines: one tunnel and one ravine
    // start per 256 chunks on average.
    #[test]
    fn about_one_tunnel_and_one_ravine_start_per_256_chunks() {
        let seed = WorldSeed::chosen(3);
        let side = 64;
        let (mut tunnels, mut ravines) = (0, 0);
        for x in 0..side {
            for z in 0..side {
                let chunk = IVec2::new(x, z);
                tunnels += usize::from(!tunnel(seed, chunk, AS_SPEC).is_empty());
                ravines += usize::from(!ravine(seed, chunk, AS_SPEC).is_empty());
            }
        }
        // 4096 chunks: 16 expected of each; a wide margin for chance.
        for (what, count) in [("tunnels", tunnels), ("ravines", ravines)] {
            assert!((4..=40).contains(&count), "{what}: {count}");
        }
    }

    // Lava fills cave air at level 10 and below; above it caves are air;
    // the bedrock floor at level 0 is never carved.
    #[test]
    fn caves_hold_lava_only_at_level_10_and_below_and_never_reach_level_0() {
        let columns: Vec<IVec2> = (0..4)
            .flat_map(|c| chunk_columns(IVec2::new(c, 1)))
            .collect();
        for (pos, id) in carved(12, &columns) {
            assert!(pos.y >= 1, "{pos}");
            assert_eq!(id, cave_block(pos.y), "{pos}");
        }
        assert_eq!(cave_block(LAVA_UP_TO), LAVA_ID);
        assert_eq!(cave_block(LAVA_UP_TO + 1), AIR_ID);
    }

    // specification/WORLD.md, Caves: caves are carved under the land; they
    // never take a block above the surface, and under water they keep the
    // top blocks so the water does not drain into them.
    #[test]
    fn caves_stay_under_the_surface_and_keep_a_roof_under_water() {
        let seed = WorldSeed::chosen(21);
        let terrain = Terrain::new(seed);
        let columns: Vec<IVec2> = (0..6)
            .flat_map(|c| chunk_columns(IVec2::new(c * 7, -c * 5)))
            .collect();
        for (pos, _) in carved(21, &columns) {
            let land = terrain.column(IVec2::new(pos.x, pos.z));
            assert!(pos.y <= land.surface, "{pos} above {}", land.surface);
            if land.surface <= land.sea_level {
                assert!(pos.y <= land.surface - WET_ROOF, "{pos} under water");
            }
        }
    }

    // specification/WORLD.md, Caves: the world has caves; below the surface
    // the world is mostly stone, so they are a small share of the ground.
    #[test]
    fn caves_are_found_but_leave_most_of_the_ground_solid() {
        let seed = WorldSeed::chosen(8);
        let terrain = Terrain::new(seed);
        let columns: Vec<IVec2> = (0..4)
            .flat_map(|x| (0..4).map(move |z| IVec2::new(x * 5, z * 5)))
            .flat_map(chunk_columns)
            .collect();
        let ground: i64 = columns
            .iter()
            .map(|&c| i64::from(terrain.column(c).surface))
            .sum();
        let open = carved(8, &columns).len() as i64;
        assert!(open > 0, "some caves");
        assert!(open * 10 < ground, "{open} carved of {ground}");
    }

    // The sixteen headings are steps of one block, all different.
    #[test]
    fn the_headings_are_sixteen_steps_of_one_block() {
        let mut seen = Vec::new();
        for i in 0..16 {
            let (x, z) = heading(i);
            assert!((x * x + z * z - 1.0).abs() < 1e-12, "{i}");
            assert!(!seen.contains(&(x.to_bits(), z.to_bits())), "{i}");
            seen.push((x.to_bits(), z.to_bits()));
        }
    }
}

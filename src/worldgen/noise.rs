//! Smooth noise for world making: a number from -1 to 1 for every column,
//! that changes slowly across the land (`game-mechanics/BIOMES.md`, Terrain
//! parameters: Noise values).
//!
//! The noise is value noise: a random number at every corner of a square
//! grid, and between the corners a smooth blend of the four around. Finer
//! grids of half the size, each half as strong, add detail. The random
//! numbers come from a key taken from the world seed, so the noise depends
//! only on the seed (AGENTS.md rule 27).
//!
//! Only arithmetic that IEEE 754 defines to the bit is used (add, subtract,
//! multiply, divide, rounding down and comparison, on `f64`), so a column has
//! the same noise value on every target.

use bevy::math::{IVec2, IVec3};

use super::seed::WorldSeed;

/// How many grids of finer detail each noise value adds to its coarsest one.
/// Default chosen for the first terrain generator: the spec leaves the layers
/// open (`game-mechanics/WORLD.md`, Noise scales).
const DETAIL_LAYERS: u32 = 4;

/// How much the summed noise is stretched before it is cut to -1 to 1, so
/// that the far ends of each value's bands (the deep sea, the highest
/// mountains) are reached as well as its middle. Default chosen for the first
/// terrain generator; the spec leaves it open.
const CONTRAST: f64 = 1.6;

/// One noise value of a world: for each column a number from -1 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Noise {
    key: u64,
    /// The side of a square of the coarsest grid, in blocks: half of one
    /// cycle, from low to high.
    cell: u32,
}

impl Noise {
    /// The noise value `name` of a world, with one cycle of its coarsest
    /// grid spanning `blocks_per_cycle` blocks (`game-mechanics/WORLD.md`,
    /// Noise scales). Each name gives a noise of its own.
    pub fn new(seed: WorldSeed, name: &str, blocks_per_cycle: u32) -> Self {
        Self {
            key: seed.stream(name).next_u64(),
            cell: (blocks_per_cycle / 2).max(1),
        }
    }

    /// The value at a column, from -1 to 1.
    pub fn at(&self, column: IVec2) -> f64 {
        self.broad(column, DETAIL_LAYERS).clamp(-1.0, 1.0)
    }

    /// The value at a column with only `detail` grids of finer detail, and
    /// not cut to -1 to 1, so that it has no flat places: the broad run of
    /// the noise.
    pub fn broad(&self, column: IVec2, detail: u32) -> f64 {
        let mut sum = 0.0;
        let mut strength = 1.0;
        let mut total = 0.0;
        let mut cell = f64::from(self.cell);
        for layer in 0..=detail {
            sum += strength * layer_value(self.key.wrapping_add(u64::from(layer)), cell, column);
            total += strength;
            strength *= 0.5;
            cell = (cell * 0.5).max(1.0);
        }
        sum / total * CONTRAST
    }
}

/// A noise value in three dimensions, for the caves: for each place a
/// number from -1 to 1 that changes slowly through the ground. It is value
/// noise like [`Noise`], over a grid of boxes `cell_xz` blocks wide and
/// `cell_y` blocks high, with one finer grid of half the size, half as
/// strong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Noise3 {
    key: u64,
    cell_xz: u32,
    cell_y: u32,
}

impl Noise3 {
    /// The noise value `name` of a world, with boxes of `cell_xz` by
    /// `cell_y` blocks. Each name gives a noise of its own.
    pub fn new(seed: WorldSeed, name: &str, cell_xz: u32, cell_y: u32) -> Self {
        Self {
            key: seed.stream(name).next_u64(),
            cell_xz: cell_xz.max(1),
            cell_y: cell_y.max(1),
        }
    }

    /// The value at a place, from -1 to 1.
    pub fn at(&self, pos: IVec3) -> f64 {
        let coarse = box_value(
            self.key,
            f64::from(self.cell_xz),
            f64::from(self.cell_y),
            pos,
        );
        let fine = box_value(
            self.key.wrapping_add(1),
            (f64::from(self.cell_xz) * 0.5).max(1.0),
            (f64::from(self.cell_y) * 0.5).max(1.0),
            pos,
        );
        (coarse + 0.5 * fine) / 1.5
    }
}

/// The value of one three-dimensional grid at a place: the blend of the
/// random numbers at the eight corners of the box that holds the place.
fn box_value(key: u64, cell_xz: f64, cell_y: f64, pos: IVec3) -> f64 {
    let x = f64::from(pos.x) / cell_xz;
    let y = f64::from(pos.y) / cell_y;
    let z = f64::from(pos.z) / cell_xz;
    let (x0, y0, z0) = (x.floor(), y.floor(), z.floor());
    let (tx, ty, tz) = (smooth(x - x0), smooth(y - y0), smooth(z - z0));
    let (ix, iy, iz) = (x0 as i64, y0 as i64, z0 as i64);
    let layer = |iy: i64| {
        let key = mix(key ^ (iy as u64).wrapping_mul(0xd6e8_feb8_6659_fd93));
        let a = corner(key, ix, iz);
        let b = corner(key, ix + 1, iz);
        let c = corner(key, ix, iz + 1);
        let d = corner(key, ix + 1, iz + 1);
        let top = a + (b - a) * tx;
        let bottom = c + (d - c) * tx;
        top + (bottom - top) * tz
    };
    let low = layer(iy);
    let high = layer(iy + 1);
    low + (high - low) * ty
}

/// The value of one grid at a column: the blend of the random numbers at the
/// four corners of the square that holds the column.
fn layer_value(key: u64, cell: f64, column: IVec2) -> f64 {
    let x = f64::from(column.x) / cell;
    let z = f64::from(column.y) / cell;
    let (x0, z0) = (x.floor(), z.floor());
    let (tx, tz) = (smooth(x - x0), smooth(z - z0));
    // Corners of a grid of at least one block lie within the range of i64.
    let (ix, iz) = (x0 as i64, z0 as i64);
    let a = corner(key, ix, iz);
    let b = corner(key, ix + 1, iz);
    let c = corner(key, ix, iz + 1);
    let d = corner(key, ix + 1, iz + 1);
    let top = a + (b - a) * tx;
    let bottom = c + (d - c) * tx;
    top + (bottom - top) * tz
}

/// A smooth step from 0 to 1, flat at both ends, so the blend has no edges.
pub fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// The random number at a corner of a grid, from -1 to 1.
fn corner(key: u64, x: i64, z: i64) -> f64 {
    let mixed = mix(key ^ mix((x as u64) ^ mix(z as u64 ^ 0x9e37_79b9_7f4a_7c15)));
    // The top 53 bits as a number from 0 to 1, exact in an f64.
    let unit = (mixed >> 11) as f64 / (1u64 << 53) as f64;
    unit * 2.0 - 1.0
}

/// The finaliser of SplitMix64 (Steele, Lea and Flood, OOPSLA 2014): mixes
/// every bit of a number into every other.
pub fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_columns() -> Vec<IVec2> {
        let coords = [i32::MIN, -100_000, -17, -1, 0, 1, 15, 16, 999, i32::MAX];
        coords
            .iter()
            .flat_map(|&x| coords.iter().map(move |&z| IVec2::new(x, z)))
            .collect()
    }

    // game-mechanics/BIOMES.md, Noise values: each is a number from -1 to 1.
    #[test]
    fn every_noise_value_lies_from_minus_1_to_1() {
        for value in [0, 1, u64::MAX] {
            let noise = Noise::new(WorldSeed::chosen(value), "test", 64);
            for column in sample_columns() {
                let at = noise.at(column);
                assert!((-1.0..=1.0).contains(&at), "{column}: {at}");
            }
        }
    }

    // game-mechanics/WORLD.md, Noise scales: the values vary slowly across
    // the land, so neighbouring columns have close values.
    #[test]
    fn neighbouring_columns_have_close_values() {
        let noise = Noise::new(WorldSeed::chosen(5), "test", 1024);
        for x in -300..300 {
            let here = noise.at(IVec2::new(x, 7));
            let next = noise.at(IVec2::new(x + 1, 7));
            assert!((here - next).abs() < 0.1, "{x}: {here} then {next}");
        }
    }

    // The cave noise is a number from -1 to 1 everywhere and changes
    // slowly between neighbouring places.
    #[test]
    fn the_three_dimensional_noise_lies_from_minus_1_to_1_and_is_smooth() {
        let noise = Noise3::new(WorldSeed::chosen(5), "test", 32, 16);
        for y in 0..64 {
            for x in -40..40 {
                let here = noise.at(IVec3::new(x, y, 3));
                let next = noise.at(IVec3::new(x + 1, y, 3));
                assert!((-1.0..=1.0).contains(&here), "{x} {y}: {here}");
                assert!((here - next).abs() < 0.3, "{x} {y}: {here} then {next}");
            }
        }
    }

    // game-mechanics/WORLD.md, Noise scales: each noise value comes from its
    // own seed.
    #[test]
    fn two_names_give_two_noises() {
        let seed = WorldSeed::chosen(5);
        let a = Noise::new(seed, "a", 64);
        let b = Noise::new(seed, "b", 64);
        let columns = sample_columns();
        assert!(columns.iter().any(|&c| a.at(c) != b.at(c)));
    }
}

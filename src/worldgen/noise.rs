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

use bevy::math::IVec2;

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
        let mut sum = 0.0;
        let mut strength = 1.0;
        let mut total = 0.0;
        let mut cell = f64::from(self.cell);
        for layer in 0..=DETAIL_LAYERS {
            sum += strength * layer_value(self.key.wrapping_add(u64::from(layer)), cell, column);
            total += strength;
            strength *= 0.5;
            cell = (cell * 0.5).max(1.0);
        }
        (sum / total * CONTRAST).clamp(-1.0, 1.0)
    }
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
fn smooth(t: f64) -> f64 {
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
fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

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

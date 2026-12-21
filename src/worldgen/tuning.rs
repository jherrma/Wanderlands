//! The inputs of world generation that the debug world generation tool
//! changes while the world is open (`specification/MENUS.md`, Debug world
//! generation; issue #525).
//!
//! A world is always made with a [`Tuning`]. The default tuning is the
//! world of the game spec: every value is the spec's own, and a world made
//! with it is the same, block for block, as one made without a tuning. Only
//! debug builds offer a way to change it, and a tuned world is never saved.
//!
//! Every value is a whole number, and a share is counted in quarters, so
//! that the default changes no arithmetic at all and the same seed and
//! tuning give the same world on every target (AGENTS.md rule 27).

use super::terrain::SEA_LEVEL;

/// The quarters of a share that leave a value as the spec gives it.
pub const AS_SPEC: u32 = 4;

/// The inputs of world generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tuning {
    /// The level of the topmost water block of the sea.
    pub sea_level: i32,
    /// Blocks added to the height of the land everywhere; negative lowers it.
    pub land_height: i32,
    /// The height of hills and mountains, in quarters of the spec's.
    pub hills: u32,
    /// The size of biomes, continents and the other broad shapes of the
    /// land, in quarters of the spec's.
    pub biome_size: u32,
    /// The chance of a tree, in quarters of the spec's.
    pub trees: u32,
    /// How many caves, caverns and ravines there are, in quarters of the
    /// spec's.
    pub caves: u32,
}

impl Default for Tuning {
    /// The world of the game spec.
    fn default() -> Self {
        Self {
            sea_level: SEA_LEVEL,
            land_height: 0,
            hills: AS_SPEC,
            biome_size: AS_SPEC,
            trees: AS_SPEC,
            caves: AS_SPEC,
        }
    }
}

impl Tuning {
    /// How far the sea level lies above the spec's.
    pub fn sea_shift(&self) -> i32 {
        self.sea_level - SEA_LEVEL
    }

    /// A count of blocks per noise cycle, scaled by the biome size; never
    /// below one block.
    pub fn cycle(&self, blocks_per_cycle: u32) -> u32 {
        if self.biome_size == AS_SPEC {
            return blocks_per_cycle;
        }
        let scaled = u64::from(blocks_per_cycle) * u64::from(self.biome_size) / u64::from(AS_SPEC);
        u32::try_from(scaled).unwrap_or(u32::MAX).max(1)
    }

    /// The share of the hills as a factor.
    pub fn hills_factor(&self) -> f64 {
        f64::from(self.hills) / f64::from(AS_SPEC)
    }

    /// The share of the caves as a factor.
    pub fn caves_factor(&self) -> f64 {
        f64::from(self.caves) / f64::from(AS_SPEC)
    }
}

/// One input of world generation as the debug tool shows it: a slider from
/// its lowest to its highest value, in whole steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Knob {
    SeaLevel,
    LandHeight,
    Hills,
    BiomeSize,
    Trees,
    Caves,
}

impl Knob {
    /// Every input, in the order the tool shows them.
    pub const ALL: [Knob; 6] = [
        Knob::SeaLevel,
        Knob::LandHeight,
        Knob::Hills,
        Knob::BiomeSize,
        Knob::Trees,
        Knob::Caves,
    ];

    /// The name the tool shows.
    pub fn label(self) -> &'static str {
        match self {
            Knob::SeaLevel => "Sea level",
            Knob::LandHeight => "Land height",
            Knob::Hills => "Hills",
            Knob::BiomeSize => "Biome size",
            Knob::Trees => "Trees",
            Knob::Caves => "Caves",
        }
    }

    /// The lowest and the highest value of the slider. Defaults chosen: the
    /// spec gives no ranges for the debug tool; each range holds the spec's
    /// own value and reaches far enough either side to see a change.
    pub fn range(self) -> (i32, i32) {
        match self {
            // Level 1 up to well below the highest land.
            Knob::SeaLevel => (20, 120),
            Knob::LandHeight => (-40, 40),
            // Quarters: none up to three times the spec's.
            Knob::Hills => (0, 12),
            // Quarters: a quarter up to four times the spec's.
            Knob::BiomeSize => (1, 16),
            Knob::Trees => (0, 16),
            Knob::Caves => (0, 12),
        }
    }

    /// The value of this input in `tuning`.
    pub fn get(self, tuning: &Tuning) -> i32 {
        let quarters = |q: u32| i32::try_from(q).unwrap_or(i32::MAX);
        match self {
            Knob::SeaLevel => tuning.sea_level,
            Knob::LandHeight => tuning.land_height,
            Knob::Hills => quarters(tuning.hills),
            Knob::BiomeSize => quarters(tuning.biome_size),
            Knob::Trees => quarters(tuning.trees),
            Knob::Caves => quarters(tuning.caves),
        }
    }

    /// Sets this input of `tuning` to `value`, kept within the range.
    pub fn set(self, tuning: &mut Tuning, value: i32) {
        let (low, high) = self.range();
        let value = value.clamp(low, high);
        let quarters = u32::try_from(value).unwrap_or(0);
        match self {
            Knob::SeaLevel => tuning.sea_level = value,
            Knob::LandHeight => tuning.land_height = value,
            Knob::Hills => tuning.hills = quarters,
            Knob::BiomeSize => tuning.biome_size = quarters,
            Knob::Trees => tuning.trees = quarters,
            Knob::Caves => tuning.caves = quarters,
        }
    }

    /// The value as the tool shows it: a level or a count of blocks, or a
    /// share of the spec's value as a percentage.
    pub fn shown(self, tuning: &Tuning) -> String {
        let value = self.get(tuning);
        match self {
            Knob::SeaLevel => format!("{value}"),
            Knob::LandHeight => format!("{value:+}"),
            _ => format!("{}%", value * 25),
        }
    }

    /// Where the value sits along the slider, from 0 at its lowest to 1 at
    /// its highest.
    pub fn fraction(self, tuning: &Tuning) -> f32 {
        let (low, high) = self.range();
        let span = (high - low).max(1);
        (self.get(tuning) - low) as f32 / span as f32
    }

    /// The value at `fraction` of the way along the slider, rounded to the
    /// nearest whole step.
    pub fn value_at(self, fraction: f32) -> i32 {
        let (low, high) = self.range();
        let fraction = fraction.clamp(0.0, 1.0);
        low + ((high - low) as f32 * fraction).round() as i32
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};

    use bevy::math::{IVec2, IVec3};

    use super::*;
    use crate::worldgen::generate::{generate_blocks, generate_tuned};
    use crate::worldgen::seed::WorldSeed;
    use crate::worldgen::terrain::Terrain;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use crate::blocks::breaking::WATER_ID;
    const LOG_ID: &str = "wanderlands:log";
    const AIR_ID: &str = "wanderlands:air";
    const LAVA_ID: &str = "wanderlands:lava";

    fn chunk_columns(chunk: IVec2) -> Vec<IVec2> {
        (0..16)
            .flat_map(|z| (0..16).map(move |x| chunk * 16 + IVec2::new(x, z)))
            .collect()
    }

    /// Nine chunks spread over the land, so sea, coast and inland are met.
    fn spread_chunks() -> Vec<IVec2> {
        (0..3)
            .flat_map(|i| (0..3).map(move |j| IVec2::new(i * 23 - 40, j * 19 - 30)))
            .collect()
    }

    /// The columns of [`spread_chunks`].
    fn spread_columns() -> Vec<IVec2> {
        spread_chunks()
            .into_iter()
            .flat_map(chunk_columns)
            .collect()
    }

    fn tuned(tuning: Tuning, seed: u64, columns: &[IVec2]) -> HashMap<IVec3, &'static str> {
        let mut blocks = HashMap::new();
        generate_tuned(
            WorldSeed::chosen(seed),
            &tuning,
            columns,
            0,
            |pos, block| {
                blocks.insert(pos, block.id);
            },
        );
        blocks
    }

    /// The blocks of [`spread_chunks`], each chunk made on its own, as the
    /// game makes chunks: made in one go, chunks that lie far apart take
    /// many times as long.
    fn tuned_spread(tuning: Tuning, seed: u64) -> HashMap<IVec3, &'static str> {
        let mut blocks = HashMap::new();
        for chunk in spread_chunks() {
            blocks.extend(tuned(tuning, seed, &chunk_columns(chunk)));
        }
        blocks
    }

    fn count(blocks: &HashMap<IVec3, &'static str>, id: &str) -> usize {
        blocks.values().filter(|&&found| found == id).count()
    }

    // The default tuning is the world of the game spec: a world made with it
    // is the same block for block as one made without a tuning.
    #[test]
    fn the_default_tuning_makes_the_world_of_the_spec() {
        for seed in [3, 99] {
            // Each chunk on its own, as the game makes chunks.
            for chunk in spread_chunks() {
                let columns = chunk_columns(chunk);
                let mut plain = HashMap::new();
                generate_blocks(WorldSeed::chosen(seed), &columns, 0, |pos, block| {
                    plain.insert(pos, block);
                });
                let mut with_default = HashMap::new();
                generate_tuned(
                    WorldSeed::chosen(seed),
                    &Tuning::default(),
                    &columns,
                    0,
                    |pos, block| {
                        with_default.insert(pos, block);
                    },
                );
                assert!(plain == with_default, "seed {seed}, chunk {chunk}");
            }
        }
    }

    // AGENTS.md rule 27: the same seed and the same tuning give the same
    // world.
    #[test]
    fn the_same_seed_and_tuning_give_the_same_world() {
        let tuning = Tuning {
            sea_level: 80,
            hills: 9,
            trees: 10,
            ..Tuning::default()
        };
        let columns = chunk_columns(IVec2::new(2, -3));
        assert_eq!(tuned(tuning, 5, &columns), tuned(tuning, 5, &columns));
    }

    // A higher sea level fills the land with water up to that level.
    #[test]
    fn a_higher_sea_level_puts_water_up_to_it() {
        let high = 90;
        let tuning = Tuning {
            sea_level: high,
            ..Tuning::default()
        };
        let columns = spread_columns();
        let blocks = tuned_spread(tuning, 11);
        let terrain = Terrain::tuned(WorldSeed::chosen(11), tuning);
        let low: Vec<IVec2> = columns
            .iter()
            .copied()
            .filter(|&c| terrain.column(c).surface < high)
            .collect();
        assert!(!low.is_empty(), "some land lies below the raised sea");
        for column in low {
            let top = blocks.get(&IVec3::new(column.x, high, column.y)).copied();
            assert_eq!(top, Some(WATER_ID), "{column}: water at the sea level");
            let above = blocks
                .get(&IVec3::new(column.x, high + 1, column.y))
                .copied();
            assert_ne!(above, Some(WATER_ID), "{column}: no water above it");
        }
    }

    // Raising the land lifts its surface.
    #[test]
    fn a_higher_land_height_lifts_the_land() {
        let seed = WorldSeed::chosen(4);
        let columns = spread_columns();
        let total = |tuning: Tuning| -> i64 {
            let terrain = Terrain::tuned(seed, tuning);
            columns
                .iter()
                .map(|&c| i64::from(terrain.column(c).surface))
                .sum()
        };
        let raised = Tuning {
            land_height: 20,
            ..Tuning::default()
        };
        assert!(total(raised) > total(Tuning::default()));
    }

    /// The highest minus the lowest surface of the columns.
    fn spread(tuning: Tuning, seed: u64, columns: &[IVec2]) -> i32 {
        let terrain = Terrain::tuned(WorldSeed::chosen(seed), tuning);
        let surfaces: Vec<i32> = columns.iter().map(|&c| terrain.column(c).surface).collect();
        surfaces.iter().max().unwrap_or(&0) - surfaces.iter().min().unwrap_or(&0)
    }

    // Without hills the land is flatter, and with higher hills it is
    // rougher.
    #[test]
    fn the_hills_set_how_rough_the_land_is() {
        let columns: Vec<IVec2> = (-30..30)
            .flat_map(|x| (-30..30).map(move |z| IVec2::new(x * 61, z * 53)))
            .collect();
        let flat = Tuning {
            hills: 0,
            ..Tuning::default()
        };
        let rough = Tuning {
            hills: 12,
            ..Tuning::default()
        };
        let normal = spread(Tuning::default(), 6, &columns);
        assert!(spread(flat, 6, &columns) < normal, "no hills is flatter");
        assert!(
            spread(rough, 6, &columns) > normal,
            "high hills are rougher"
        );
    }

    /// How often the biome changes from one column to the next along a line.
    fn biome_changes(tuning: Tuning) -> usize {
        let terrain = Terrain::tuned(WorldSeed::chosen(8), tuning);
        let biomes: Vec<_> = (0..4000)
            .map(|x| terrain.column(IVec2::new(x * 4, 17)).biome)
            .collect();
        biomes.windows(2).filter(|pair| pair[0] != pair[1]).count()
    }

    // Larger biomes change less often along the same way.
    #[test]
    fn larger_biomes_change_less_often() {
        let small = Tuning {
            biome_size: 1,
            ..Tuning::default()
        };
        let large = Tuning {
            biome_size: 16,
            ..Tuning::default()
        };
        assert!(biome_changes(large) < biome_changes(small));
    }

    // No trees grow without the share of trees, and more grow with a larger
    // one.
    #[test]
    fn the_tree_share_sets_how_many_trees_grow() {
        let logs = |trees: u32| {
            count(
                &tuned_spread(
                    Tuning {
                        trees,
                        ..Tuning::default()
                    },
                    12,
                ),
                LOG_ID,
            )
        };
        let normal = logs(AS_SPEC);
        assert!(normal > 0, "the spec's world has trees here");
        assert_eq!(logs(0), 0, "no trees");
        assert!(logs(16) > normal, "more trees");
    }

    /// The carved places of the columns: air or lava below the surface.
    fn carved(tuning: Tuning, columns: &[IVec2]) -> usize {
        let seed = WorldSeed::chosen(8);
        let terrain = Terrain::tuned(seed, tuning);
        let blocks = tuned(tuning, 8, columns);
        let open: HashSet<(i32, i32, i32)> = blocks
            .iter()
            .filter(|(pos, id)| {
                (**id == AIR_ID || **id == LAVA_ID)
                    && pos.y < terrain.column(IVec2::new(pos.x, pos.z)).surface
            })
            .map(|(pos, _)| (pos.x, pos.y, pos.z))
            .collect();
        open.len()
    }

    // No caves are carved without the share of caves, and more with a
    // larger one.
    #[test]
    fn the_cave_share_sets_how_much_is_carved() {
        let columns: Vec<IVec2> = (0..3)
            .flat_map(|x| (0..3).map(move |z| IVec2::new(x * 5, z * 5)))
            .flat_map(chunk_columns)
            .collect();
        let normal = carved(Tuning::default(), &columns);
        assert!(normal > 0, "the spec's world has caves here");
        let none = Tuning {
            caves: 0,
            ..Tuning::default()
        };
        assert_eq!(carved(none, &columns), 0, "no caves");
        let more = Tuning {
            caves: 8,
            ..Tuning::default()
        };
        assert!(carved(more, &columns) > normal, "more caves");
    }

    // Each slider keeps its value within its range, and its default lies
    // inside it.
    #[test]
    fn every_slider_holds_the_spec_value_and_stays_in_its_range() {
        let spec = Tuning::default();
        for knob in Knob::ALL {
            let (low, high) = knob.range();
            let value = knob.get(&spec);
            assert!(low <= value && value <= high, "{knob:?}: {value}");
            let mut tuning = spec;
            knob.set(&mut tuning, high + 100);
            assert_eq!(knob.get(&tuning), high, "{knob:?} above its range");
            knob.set(&mut tuning, low - 100);
            assert_eq!(knob.get(&tuning), low, "{knob:?} below its range");
            assert_eq!(knob.value_at(0.0), low, "{knob:?} at the left end");
            assert_eq!(knob.value_at(1.0), high, "{knob:?} at the right end");
        }
    }
}

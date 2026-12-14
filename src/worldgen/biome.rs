//! The biomes of the world and how each place gets one
//! (`specification/BIOMES.md`, How biomes are placed, The MVP biomes;
//! `game-mechanics/BIOMES.md`, Biome list, Terrain parameters: Bands, Biome
//! choice).
//!
//! The biome of a column follows from five noise values of the world seed:
//! continentalness, erosion, peaks and valleys (from weirdness), temperature
//! and humidity. [`choose`] is the table of `game-mechanics/BIOMES.md`
//! (Biome choice), tried from the top; it is a pure function, so the same
//! seed gives the same biome at the same column on every thread and target.
//! The noise values are read in `terrain.rs`, which also shapes the land.

/// The six MVP biomes (`game-mechanics/BIOMES.md`, Biome list). The labels
/// are descriptions, not names shown to the player (`FEATURE-NAMES.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Biome {
    Plains,
    Forest,
    Desert,
    Ocean,
    Mountains,
    ConiferForest,
}

impl Biome {
    /// Every biome, once.
    pub const ALL: [Biome; 6] = [
        Biome::Plains,
        Biome::Forest,
        Biome::Desert,
        Biome::Ocean,
        Biome::Mountains,
        Biome::ConiferForest,
    ];

    /// A short label for logs and checks. Not shown to the player.
    pub fn label(self) -> &'static str {
        match self {
            Biome::Plains => "plains",
            Biome::Forest => "forest",
            Biome::Desert => "desert",
            Biome::Ocean => "ocean",
            Biome::Mountains => "mountains",
            Biome::ConiferForest => "conifer forest",
        }
    }
}

/// The five noise values of one column, each from -1 to 1, with peaks and
/// valleys already worked out from weirdness (`game-mechanics/BIOMES.md`,
/// Noise values).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Climate {
    /// Continentalness (C).
    pub c: f64,
    /// Erosion (E).
    pub e: f64,
    /// Peaks and valleys (PV).
    pub pv: f64,
    /// Temperature (T).
    pub t: f64,
    /// Humidity (H).
    pub h: f64,
}

/// Continentalness below which a place is ocean (Biome choice, row 1).
pub const OCEAN_BELOW_C: f64 = -0.19;
/// Temperature from which a place is desert: the hot band T4 (row 2).
pub const DESERT_FROM_T: f64 = 0.55;
/// Continentalness from which mountains can stand (row 3).
pub const MOUNTAINS_FROM_C: f64 = -0.11;
/// Erosion below which mountains stand: E0 and E1 (row 3).
pub const MOUNTAINS_BELOW_E: f64 = -0.375;
/// Peaks and valleys from which mountains stand: high and peaks (row 3).
pub const MOUNTAINS_FROM_PV: f64 = 0.2;
/// Humidity below which a place is plains: H0 and H1 (row 4).
pub const PLAINS_BELOW_H: f64 = -0.1;
/// Temperature from which the rest is forest: T2 and T3 (row 5).
pub const FOREST_FROM_T: f64 = -0.15;

/// The biome of a place with the noise values `climate`: the first row of
/// `game-mechanics/BIOMES.md` (Biome choice) whose conditions hold. Every
/// combination of values gives exactly one biome.
pub fn choose(climate: Climate) -> Biome {
    let Climate { c, e, pv, t, h } = climate;
    if c < OCEAN_BELOW_C {
        Biome::Ocean
    } else if t >= DESERT_FROM_T {
        Biome::Desert
    } else if c >= MOUNTAINS_FROM_C && e < MOUNTAINS_BELOW_E && pv >= MOUNTAINS_FROM_PV {
        Biome::Mountains
    } else if h < PLAINS_BELOW_H {
        Biome::Plains
    } else if t >= FOREST_FROM_T {
        Biome::Forest
    } else {
        Biome::ConiferForest
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    fn climate(c: f64, e: f64, pv: f64, t: f64, h: f64) -> Climate {
        Climate { c, e, pv, t, h }
    }

    // game-mechanics/BIOMES.md, Check table: sample places and the biome
    // the table gives each of them.
    #[test]
    fn the_check_table_places_get_their_biomes() {
        let rows = [
            (climate(-0.8, 0.0, 0.2, 0.3, 0.0), Biome::Ocean),
            (climate(-0.25, 0.2, 0.2, 0.3, 0.0), Biome::Ocean),
            (climate(-0.17, 0.3, 0.2, 0.0, -0.5), Biome::Plains),
            (climate(-0.12, 0.3, 0.2, 0.0, 0.0), Biome::Forest),
            (climate(0.2, 0.5, 0.2, 0.0, -0.5), Biome::Plains),
            (climate(0.2, 0.3, 0.2, -0.6, -0.5), Biome::Plains),
            (climate(0.2, 0.3, -0.1, 0.3, 0.2), Biome::Forest),
            (climate(0.5, -0.3, 0.3, 0.0, 0.5), Biome::Forest),
            (climate(0.3, 0.2, 0.2, -0.6, 0.4), Biome::ConiferForest),
            (climate(1.0, -0.375, 1.0, -0.6, 0.4), Biome::ConiferForest),
            (climate(1.0, -1.0, 0.15, -0.3, 0.4), Biome::ConiferForest),
            (climate(0.3, 0.5, 0.2, 0.8, -0.5), Biome::Desert),
            (climate(0.3, -0.5, 0.45, 0.0, 0.0), Biome::Mountains),
            (climate(1.0, -0.78, 0.8, 0.0, 0.0), Biome::Mountains),
            (climate(0.5, -0.9, 0.65, -0.5, 0.0), Biome::Mountains),
            (climate(0.2, 0.5, -1.0, 0.0, -0.5), Biome::Plains),
            (climate(0.6, -0.9, -0.97, 0.0, 0.0), Biome::Forest),
        ];
        for (place, biome) in rows {
            assert_eq!(choose(place), biome, "{place:?}");
        }
    }

    // game-mechanics/BIOMES.md, Biome choice: the hot band is always desert,
    // even where the other values would shape mountains.
    #[test]
    fn the_hot_band_is_desert_even_where_mountains_would_stand() {
        assert_eq!(choose(climate(1.0, -1.0, 1.0, 0.9, 0.0)), Biome::Desert);
    }

    // Every place has exactly one biome: a sweep over the whole range of the
    // five values gives a biome everywhere, and all six occur.
    #[test]
    fn every_combination_of_values_gives_a_biome_and_all_six_occur() {
        let steps: Vec<f64> = (-10..=10).map(|i| f64::from(i) / 10.0).collect();
        let mut seen = std::collections::BTreeSet::new();
        for &c in &steps {
            for &e in &steps {
                for &pv in &steps {
                    for &t in &steps {
                        for &h in &steps {
                            seen.insert(choose(climate(c, e, pv, t, h)));
                        }
                    }
                }
            }
        }
        assert_eq!(seen.len(), Biome::ALL.len());
    }
}

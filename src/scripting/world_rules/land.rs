//! What `land.lua` says: the shape of the land, its biomes and the blocks of its surface.

use super::super::Script;
use super::super::content::bad;
use super::biome_named;
use super::read::Part;
use crate::blocks::def::GRASS_BLOCK_ID;
use crate::worldgen::Biome;
use crate::worldgen::biome::Climate;

/// The highest level land may reach, so that there is room over it.
const HIGHEST_LEVEL: i32 = 255;
/// The most blocks a noise value may take from low to high and back.
pub(super) const MOST_CYCLE: i32 = 1_000_000;
/// The bounds of a noise value, and those of a condition on it.
pub(super) const NOISE: (f64, f64) = (-1.0, 1.0);
/// The bounds of a factor.
pub(super) const FACTOR: (f64, f64) = (0.0, 100.0);
pub(super) const SHARE: (f64, f64) = (0.0, 1.0);

/// What lies on top of the land and in the blocks under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Surface {
    pub top: &'static str,
    pub under: &'static str,
}

/// The surface of a biome's land.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BiomeSurface {
    pub surface: Surface,
    /// Whether it is bare high up.
    pub high: bool,
    /// Whether its lakes have sandy shores, in places.
    pub sandy_lakes: bool,
}

/// The bare high ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HighGround {
    pub from: i32,
    pub ragged: f64,
    pub cycle: u32,
    pub surface: Surface,
    pub patch_cycle: u32,
    pub patch_above: f64,
    pub patch: Surface,
}

/// The bed of the sea and of lakes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeaFloor {
    pub cycle: u32,
    pub above: f64,
    pub block_above: &'static str,
    pub below: f64,
    pub block_below: &'static str,
    pub block_between: &'static str,
}

/// One row of the choice of biomes: what each of the five noise values has to be, from the first
/// number up to, but not at, the second.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Row {
    biome: Biome,
    continentalness: (f64, f64),
    erosion: (f64, f64),
    peaks: (f64, f64),
    temperature: (f64, f64),
    humidity: (f64, f64),
}

/// Any value.
const ANY: (f64, f64) = (f64::NEG_INFINITY, f64::INFINITY);

impl Row {
    fn read(part: &Part) -> mlua::Result<Row> {
        let within = |key: &str| {
            let Some(condition) = part.optional_part(key)? else {
                return Ok::<_, mlua::Error>(ANY);
            };
            Ok((
                condition.number_or("from", ANY.0, NOISE)?,
                condition.number_or("below", ANY.1, NOISE)?,
            ))
        };
        Ok(Row {
            biome: biome_named(&part.text("biome")?)?,
            continentalness: within("continentalness")?,
            erosion: within("erosion")?,
            peaks: within("peaks")?,
            temperature: within("temperature")?,
            humidity: within("humidity")?,
        })
    }

    fn conditions(&self) -> [(f64, f64); 5] {
        [
            self.continentalness,
            self.erosion,
            self.peaks,
            self.temperature,
            self.humidity,
        ]
    }

    fn holds(&self, climate: Climate) -> bool {
        let Climate { c, e, pv, t, h } = climate;
        let values = [c, e, pv, t, h];
        (self.conditions().iter().zip(values))
            .all(|(&(from, below), value)| from <= value && value < below)
    }
}

/// The height of the land.
#[derive(Debug, Clone, PartialEq)]
pub struct Height {
    /// The base height by continentalness, and the relief by erosion.
    pub base: Vec<(f64, f64)>,
    pub relief: Vec<(f64, f64)>,
    pub relief_inland: (f64, f64),
    pub relief_peaks: (f64, f64),
    /// The highest surface of each biome, by its place in [`Biome::ALL`].
    highest: [i32; Biome::ALL.len()],
}

/// How many blocks each noise value takes from low to high and back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cycles {
    pub continentalness: u32,
    pub erosion: u32,
    pub ridges: u32,
    pub spurs: u32,
    pub ranges: u32,
    pub range_gaps: u32,
    pub temperature: u32,
    pub humidity: u32,
}

/// The mountain ranges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ranges {
    pub reach: f64,
    pub whole: f64,
    pub broken: f64,
}

/// How erosion follows from its noise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Erosion {
    pub share: f64,
    pub added: f64,
    pub in_range: f64,
}

/// How weirdness follows from the ridges and ranges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crests {
    pub lowest: f64,
    pub peak: f64,
    pub narrow: f64,
    pub of_range: f64,
    pub of_ridge: f64,
    pub of_spur: f64,
}

/// The land.
#[derive(Debug, Clone, PartialEq)]
pub struct LandRules {
    pub sea_level: i32,
    pub beside_sea: i32,
    pub sea_below: f64,
    pub inland_from: f64,
    /// Tried from the top; the last one always holds.
    rows: Vec<Row>,
    pub height: Height,
    pub cycles: Cycles,
    pub ranges: Ranges,
    pub erosion: Erosion,
    pub crests: Crests,
    pub under_depth: i32,
    /// By the biome's place in [`Biome::ALL`].
    surfaces: [BiomeSurface; Biome::ALL.len()],
    pub high_ground: HighGround,
    pub sea_floor: SeaFloor,
    pub shore_up_to: i32,
    pub shore: Surface,
    pub river_bed: Surface,
    pub lake_shore: Surface,
    pub oasis: Surface,
}

fn surface(part: &Part) -> mlua::Result<Surface> {
    Ok(Surface {
        top: part.block("top")?,
        under: part.block("under")?,
    })
}

impl LandRules {
    pub(super) fn read(_: &Script, given: &Part) -> mlua::Result<LandRules> {
        let levels = (1, HIGHEST_LEVEL);
        let cycle = |part: &Part, key: &str| part.count(key, (1, MOST_CYCLE));
        let mut rows = Vec::new();
        for row in given.list("biomes", (1, 64))? {
            rows.push(Row::read(&row)?);
        }
        if rows.last().map(Row::conditions) != Some([ANY; 5]) {
            return Err(bad("the last of the biomes must have no condition"));
        }
        let (height, cycles) = (given.part("height")?, given.part("cycles")?);
        let highest = height.count("highest", levels)?;
        let highest_of = height.part("highest_of")?;
        for name in highest_of.keys()? {
            biome_named(&name)?;
        }
        let mut highest = [highest; Biome::ALL.len()];
        let surfaces = given.part("surfaces")?;
        let mut of_biomes = [BiomeSurface::GRASS; Biome::ALL.len()];
        for ((biome, highest), own) in Biome::ALL.into_iter().zip(&mut highest).zip(&mut of_biomes)
        {
            let name = biome.label().replace(' ', "_");
            if let Some(lower) = highest_of.optional_count(&name, levels)? {
                *highest = lower;
            }
            let part = surfaces.part(&name)?;
            *own = BiomeSurface {
                surface: surface(&part)?,
                high: part.flag("high")?,
                sandy_lakes: part.flag("sandy_lakes")?,
            };
        }
        let level = (0.0, f64::from(HIGHEST_LEVEL));
        let (ranges, erosion) = (given.part("ranges")?, given.part("erosion")?);
        let (crests, high_ground) = (given.part("crests")?, given.part("high_ground")?);
        let (patches, sea_floor) = (high_ground.part("patches")?, given.part("sea_floor")?);
        let shore = given.part("shore")?;
        Ok(LandRules {
            sea_level: given.count("sea_level", levels)?,
            beside_sea: given.count("beside_sea", (0, 64))?,
            sea_below: given.number("sea_below", NOISE)?,
            inland_from: given.number("inland_from", NOISE)?,
            rows,
            height: Height {
                base: height.rows("base", NOISE, level)?,
                relief: height.rows("relief", NOISE, level)?,
                relief_inland: height.rise("relief_inland", NOISE)?,
                relief_peaks: height.rise("relief_peaks", NOISE)?,
                highest,
            },
            cycles: Cycles {
                continentalness: cycle(&cycles, "continentalness")?,
                erosion: cycle(&cycles, "erosion")?,
                ridges: cycle(&cycles, "ridges")?,
                spurs: cycle(&cycles, "spurs")?,
                ranges: cycle(&cycles, "ranges")?,
                range_gaps: cycle(&cycles, "range_gaps")?,
                temperature: cycle(&cycles, "temperature")?,
                humidity: cycle(&cycles, "humidity")?,
            },
            ranges: Ranges {
                reach: ranges.number("reach", (0.001, 10.0))?,
                whole: ranges.number("whole", FACTOR)?,
                broken: ranges.number("broken", FACTOR)?,
            },
            erosion: Erosion {
                share: erosion.number("share", FACTOR)?,
                added: erosion.number("added", NOISE)?,
                in_range: erosion.number("in_range", FACTOR)?,
            },
            crests: Crests {
                lowest: crests.number("lowest", SHARE)?,
                peak: crests.number("peak", SHARE)?,
                narrow: crests.number("narrow", FACTOR)?,
                of_range: crests.number("of_range", SHARE)?,
                of_ridge: crests.number("of_ridge", SHARE)?,
                of_spur: crests.number("of_spur", SHARE)?,
            },
            under_depth: given.count("under_depth", (0, HIGHEST_LEVEL))?,
            surfaces: of_biomes,
            high_ground: HighGround {
                from: high_ground.count("from", levels)?,
                ragged: high_ground.number("ragged", level)?,
                cycle: cycle(&high_ground, "cycle")?,
                surface: surface(&high_ground)?,
                patch_cycle: cycle(&patches, "cycle")?,
                patch_above: patches.number("above", NOISE)?,
                patch: surface(&patches)?,
            },
            sea_floor: SeaFloor {
                cycle: cycle(&sea_floor, "cycle")?,
                above: sea_floor.number("above", NOISE)?,
                block_above: sea_floor.block("block_above")?,
                below: sea_floor.number("below", NOISE)?,
                block_below: sea_floor.block("block_below")?,
                block_between: sea_floor.block("block_between")?,
            },
            shore_up_to: shore.count("up_to", levels)?,
            shore: surface(&shore)?,
            river_bed: surface(&given.part("river_bed")?)?,
            lake_shore: surface(&given.part("lake_shore")?)?,
            oasis: surface(&given.part("oasis")?)?,
        })
    }

    /// The land where the script of the land failed: flat grass, two blocks above the water that a
    /// world has anyway. No spec says what it should be.
    pub(super) fn flat() -> LandRules {
        const SEA_LEVEL: i32 = 62;
        let grass = BiomeSurface::GRASS.surface;
        LandRules {
            sea_level: SEA_LEVEL,
            beside_sea: 1,
            // No place is below or above these: all of it is inland.
            sea_below: -2.0,
            inland_from: -2.0,
            rows: vec![Row {
                biome: Biome::Plains,
                continentalness: ANY,
                erosion: ANY,
                peaks: ANY,
                temperature: ANY,
                humidity: ANY,
            }],
            height: Height {
                base: vec![(0.0, f64::from(SEA_LEVEL + 2))],
                relief: vec![(0.0, 0.0)],
                relief_inland: NOISE,
                relief_peaks: NOISE,
                highest: [SEA_LEVEL + 2; Biome::ALL.len()],
            },
            cycles: Cycles {
                continentalness: 1,
                erosion: 1,
                ridges: 1,
                spurs: 1,
                ranges: 1,
                range_gaps: 1,
                temperature: 1,
                humidity: 1,
            },
            ranges: Ranges {
                reach: 1.0,
                whole: 0.0,
                broken: 0.0,
            },
            erosion: Erosion {
                share: 0.0,
                added: 0.0,
                in_range: 0.0,
            },
            crests: Crests {
                lowest: 0.0,
                peak: 0.0,
                narrow: 0.0,
                of_range: 0.0,
                of_ridge: 0.0,
                of_spur: 0.0,
            },
            under_depth: 3,
            surfaces: [BiomeSurface::GRASS; Biome::ALL.len()],
            high_ground: HighGround {
                from: HIGHEST_LEVEL,
                ragged: 0.0,
                cycle: 1,
                surface: grass,
                patch_cycle: 1,
                patch_above: 1.0,
                patch: grass,
            },
            sea_floor: SeaFloor {
                cycle: 1,
                above: 1.0,
                block_above: grass.under,
                below: -1.0,
                block_below: grass.under,
                block_between: grass.under,
            },
            shore_up_to: 0,
            shore: grass,
            river_bed: grass,
            lake_shore: grass,
            oasis: grass,
        }
    }

    /// The biome of a place with the noise values `climate`: that of the first row whose
    /// conditions hold.
    pub fn choose(&self, climate: Climate) -> Biome {
        let row = self.rows.iter().find(|row| row.holds(climate));
        // The last row always holds.
        row.map_or(Biome::Plains, |row| row.biome)
    }

    /// The surface of the land of `biome`.
    pub fn surface_of(&self, biome: Biome) -> BiomeSurface {
        self.surfaces[biome as usize]
    }
}

impl Height {
    /// The highest surface of `biome`.
    pub fn highest_of(&self, biome: Biome) -> i32 {
        self.highest[biome as usize]
    }
}

impl BiomeSurface {
    /// Grass block over dirt.
    const GRASS: BiomeSurface = BiomeSurface {
        surface: Surface {
            top: GRASS_BLOCK_ID,
            under: "wanderlands:block:dirt",
        },
        high: false,
        sandy_lakes: false,
    };
}

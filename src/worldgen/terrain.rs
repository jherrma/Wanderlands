//! The land: its height at each column, the sea and rivers that fill it up
//! to sea level, and the blocks of its surface (`specification/WORLD.md`,
//! Terrain; `game-mechanics/WORLD.md`, Land shape, Terrain height, Rivers,
//! Noise scales; `game-mechanics/BIOMES.md`, Terrain parameters).
//!
//! The land is a height map: each column has one surface level, solid
//! below and open above, so it has no overhangs. Each column also gets its
//! biome here, from the same noise values (`biome.rs`), because the biome
//! decides the surface blocks and caps the desert's height. Caves, ravines,
//! ore and plants are steps of their own and are not made here.

use std::cell::RefCell;
use std::collections::HashMap;

use bevy::math::{IVec2, IVec3};

use crate::blocks::breaking::WATER_ID;
use crate::blocks::def::GRASS_BLOCK_ID;
use crate::blocks::kinds::stone::STONE_ID;

use super::biome::{self, Biome, Climate};
use super::noise::{Noise, smooth};
use super::pools::{Ground, Part, PoolKind, Pools};
use super::rivers::{Lie, Near, Rivers};
use super::seed::WorldSeed;
use super::tuning::Tuning;

/// The dirt id (`game-mechanics/BLOCKS.md`, Ids).
const DIRT_ID: &str = "wanderlands:block:dirt";
/// The sand id (`game-mechanics/BLOCKS.md`, Ids).
const SAND_ID: &str = "wanderlands:block:sand";
/// The gravel id (`game-mechanics/BLOCKS.md`, Ids).
const GRAVEL_ID: &str = "wanderlands:block:gravel";

/// Sea level: the topmost water block of the sea lies at level 62
/// (`game-mechanics/WORLD.md`, World height).
pub const SEA_LEVEL: i32 = 62;

/// The highest surface the land can have (`game-mechanics/WORLD.md`,
/// Terrain height).
pub const HIGHEST_LAND: i32 = 192;

/// The highest surface of the land outside the mountains, and so the
/// highest surface of the desert (`game-mechanics/WORLD.md`, Terrain height:
/// Desert).
pub const HIGHEST_OUTSIDE_MOUNTAINS: i32 = 116;

/// In the mountains, the level from which the surface is bare stone instead
/// of grass block, before its jitter. Default chosen: the game spec leaves
/// it open and only says the tree line of level 112 assumes grass below it
/// (`game-mechanics/BIOMES.md`, Open questions), so the grass reaches up to
/// the tree line and the stone starts there.
pub const MOUNTAIN_STONE_LINE: i32 = 112;
/// How far the stone line moves up or down from place to place, so its
/// edge is ragged, not flat. Default chosen.
const STONE_LINE_JITTER: f64 = 6.0;
/// Blocks per cycle of the noise that moves the stone line. Default chosen.
const STONE_LINE_CYCLE: u32 = 64;
/// Blocks per cycle of the noise that puts gravel on the bare stone of the
/// mountains ("gravel in places"), and the value above which it does.
/// Defaults chosen.
const MOUNTAIN_GRAVEL_CYCLE: u32 = 16;
const MOUNTAIN_GRAVEL: f64 = 0.45;

/// The coast band's inland edge: in the coast band a column whose surface
/// lies at this level or lower is sand (`game-mechanics/WORLD.md`, Terrain
/// height: Shore).
const SHORE_TOP: i32 = 64;

/// How many blocks of the surface's filler (dirt under grass, sand under
/// sand) lie under the top block before the stone. Default chosen for the
/// first terrain generator: the spec says only "grass over dirt".
const FILLER_DEPTH: i32 = 3;

/// How close to a river a column counts as beside the water, in blocks.
/// Default chosen.
const BY_WATER: f64 = 4.0;
/// How deep the middle of a river lies under its water: the bed is at level
/// 58 (`game-mechanics/WORLD.md`, Rivers).
const RIVER_DEPTH: f64 = 4.0;
/// How far above the water's level the land starts beside water, as a share
/// of a block, so that the ground at the water's edge lies level with it.
const EDGE_ABOVE_WATER: f64 = 0.4;
/// Over how many blocks the ground rises from a river's edge to the height
/// it would have without the river: at least 24 (`game-mechanics/WORLD.md`,
/// Rivers). Default chosen within that.
const RIVER_RISE: f64 = 48.0;
/// Over how many blocks the weirdness value rises from a river to its own
/// value, so hills and mountains stand back from the river. Default chosen;
/// less than the reach of [`Rivers::near`].
const VALLEY_WIDTH: f64 = 160.0;
/// |W| at the edge of a river: PV is below -0.85 in the river and nowhere
/// else (`game-mechanics/WORLD.md`, Rivers).
const RIVER_W: f64 = 0.05;
/// |W| at the peaks (`game-mechanics/BIOMES.md`, Noise values).
const PEAK_W: f64 = 2.0 / 3.0;
/// The least |W| of land away from the rivers: low land, but no valley cut by
/// a river. Default chosen.
const LEAST_W: f64 = 0.15;

/// Blocks per cycle of each noise value (`game-mechanics/WORLD.md`, Noise
/// scales).
const CONTINENTALNESS_CYCLE: u32 = 2048;
const EROSION_CYCLE: u32 = 1024;
const WEIRDNESS_CYCLE: u32 = 1024;
/// Blocks per cycle of the noise whose zero line the mountain ranges follow,
/// and of the noise that ends them here and there. Defaults chosen.
const RANGE_CYCLE: u32 = 2048;
const RANGE_GAP_CYCLE: u32 = 1536;
/// Blocks per cycle of the spurs and side valleys of a range. Default chosen.
const SPUR_CYCLE: u32 = 224;
/// How far from its zero line the range noise still raises the land.
/// Default chosen.
const RANGE_REACH: f64 = 0.45;
/// How the erosion value away from the ranges follows from its noise, as
/// (share of the noise, added), and how far a range lowers it. Defaults
/// chosen, so that mountains stand in the ranges and hardly elsewhere.
const EROSION_AWAY: (f64, f64) = (0.6, 0.25);
const EROSION_IN_RANGE: f64 = 1.15;
const TEMPERATURE_CYCLE: u32 = 2048;
const HUMIDITY_CYCLE: u32 = 1024;
/// Blocks per cycle of the noise that picks gravel, dirt or sand on the sea
/// floor. Default chosen for the first terrain generator: the spec says only
/// "sand and gravel, dirt in places".
const SEA_FLOOR_CYCLE: u32 = 32;
/// The sea floor is gravel where its noise is above this, dirt where it is
/// below the negative of [`SEA_FLOOR_DIRT`], sand elsewhere. Defaults chosen
/// for the first terrain generator.
const SEA_FLOOR_GRAVEL: f64 = 0.3;
const SEA_FLOOR_DIRT: f64 = 0.6;

/// Continentalness below which a place is sea (`game-mechanics/BIOMES.md`,
/// Bands: the ocean is where C is below -0.19).
const SEA_EDGE: f64 = biome::OCEAN_BELOW_C;
/// Continentalness at which the coast band ends inland.
const COAST_EDGE: f64 = biome::MOUNTAINS_FROM_C;

/// Base height from continentalness (`game-mechanics/WORLD.md`, Terrain
/// height), as (C, level).
const BASE_HEIGHT: [(f64, f64); 7] = [
    (-1.0, 24.0),
    (-0.455, 40.0),
    (-0.19, 60.0),
    (-0.11, 64.0),
    (0.03, 66.0),
    (0.3, 70.0),
    (1.0, 72.0),
];

/// Relief from erosion (`game-mechanics/WORLD.md`, Terrain height), as (E,
/// blocks).
const RELIEF: [(f64, f64); 7] = [
    (-1.0, 120.0),
    (-0.78, 64.0),
    (-0.375, 44.0),
    (-0.2225, 24.0),
    (0.05, 12.0),
    (0.45, 4.0),
    (1.0, 2.0),
];

/// Where the land is, as the sea, the coast and the inland
/// (`game-mechanics/BIOMES.md`, Bands: Continentalness).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Band {
    /// C below -0.19: the ocean.
    Sea,
    /// C from -0.19 to -0.11.
    Coast,
    /// C -0.11 or more.
    Inland,
}

/// One column of the land.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Column {
    /// The level of the topmost block of land.
    pub surface: i32,
    /// Where the column lies.
    pub band: Band,
    /// The column's biome.
    pub biome: Biome,
    /// The sea level of the world the column belongs to.
    pub sea_level: i32,
    /// The level of the topmost water over the column, if its surface lies
    /// lower: sea level, or the level of the lake it lies in.
    pub water_level: i32,
    /// Whether the column lies under water or so close to it that a cave
    /// opened here could let the water out.
    pub by_water: bool,
    /// What covers the column instead of its biome's own surface.
    pub cover: Cover,
}

/// What covers a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cover {
    /// The surface of its biome, or of the sea and the shore.
    Biome,
    /// The bed of a lake.
    LakeBed,
    /// The shore of a lake.
    LakeShore,
    /// The green ring of an oasis.
    Oasis,
}

impl Column {
    /// Whether the column's top is dry land: not sea, and not under water.
    pub fn is_dry(&self) -> bool {
        self.band != Band::Sea && self.surface >= self.water_level
    }
}

/// The noise values that shape the land of one world.
#[derive(Debug, Clone, Copy)]
struct Fields {
    continentalness: Noise,
    erosion: Noise,
    ridges: Noise,
    spurs: Noise,
    ranges: Noise,
    range_gaps: Noise,
    temperature: Noise,
    humidity: Noise,
    sea_floor: Noise,
    stone_line: Noise,
    mountain_gravel: Noise,
}

/// The land of one world. What was worked out about a column is kept, so
/// asking for it again is cheap.
#[derive(Debug)]
pub struct Terrain {
    seed: WorldSeed,
    fields: Fields,
    rivers: Rivers,
    pools: Pools,
    tuning: Tuning,
    columns: RefCell<HashMap<IVec2, Box<KnownColumns>>>,
}

/// The side of the squares of columns that are kept together.
const KEPT: i32 = 16;
/// The most squares kept at once, so that a look over a wide area does not
/// fill the memory.
const MOST_KEPT: usize = 1024;

/// The columns of one square that are known.
type KnownColumns = [Option<Column>; (KEPT * KEPT) as usize];

impl Fields {
    /// How near a column lies to the middle line of a mountain range: 1 on
    /// it, 0 away from the ranges.
    fn range(&self, column: IVec2) -> f64 {
        let off = self.ranges.broad(column, 2).abs() / RANGE_REACH;
        let gap = (0.9 + 1.5 * self.range_gaps.broad(column, 1)).clamp(0.0, 1.0);
        smooth((1.0 - off).max(0.0)) * gap
    }

    /// The lie of the land the rivers follow: down towards the sea, away
    /// from the mountain ranges and out of the hot land, where no lake may
    /// lie (`specification/WORLD.md`, Terrain).
    fn lie(&self, column: IVec2) -> Lie {
        let heat = self.temperature.at(column);
        Lie {
            height: self.continentalness.broad(column, 1)
                + 0.3 * self.range(column)
                + (heat - DRY_FROM_T).max(0.0),
            sea: self.continentalness.at(column) < SEA_EDGE,
            lake: heat < DRY_FROM_T,
        }
    }
}

/// Temperature from which no lake lies: a little below the desert's, so that
/// no part of a lake reaches into the desert (`specification/WORLD.md`,
/// Terrain).
const DRY_FROM_T: f64 = biome::DESERT_FROM_T - 0.1;

impl Terrain {
    /// The land of the world with seed `seed`, as the game spec makes it.
    pub fn new(seed: WorldSeed) -> Self {
        Self::tuned(seed, Tuning::default())
    }

    /// The land of the world with seed `seed`, made with `tuning`. The
    /// biome size scales the broad noise values; the fine ones of the
    /// surface blocks keep their own size.
    pub fn tuned(seed: WorldSeed, tuning: Tuning) -> Self {
        let broad = |name: &str, cycle: u32| Noise::new(seed, name, tuning.cycle(cycle));
        Self {
            seed,
            fields: Fields {
                continentalness: broad("terrain/continentalness", CONTINENTALNESS_CYCLE),
                erosion: broad("terrain/erosion", EROSION_CYCLE),
                ridges: broad("terrain/ridges", WEIRDNESS_CYCLE),
                spurs: broad("terrain/spurs", SPUR_CYCLE),
                ranges: broad("terrain/ranges", RANGE_CYCLE),
                range_gaps: broad("terrain/range_gaps", RANGE_GAP_CYCLE),
                temperature: broad("biomes/temperature", TEMPERATURE_CYCLE),
                humidity: broad("biomes/humidity", HUMIDITY_CYCLE),
                sea_floor: Noise::new(seed, "terrain/sea_floor", SEA_FLOOR_CYCLE),
                stone_line: Noise::new(seed, "terrain/stone_line", STONE_LINE_CYCLE),
                mountain_gravel: Noise::new(seed, "terrain/mountain_gravel", MOUNTAIN_GRAVEL_CYCLE),
            },
            rivers: Rivers::new(seed, tuning),
            pools: Pools::new(seed, tuning.sea_level),
            tuning,
            columns: RefCell::default(),
        }
    }

    /// The seed of the world the land belongs to.
    pub fn seed(&self) -> WorldSeed {
        self.seed
    }

    /// The tuning the land is made with.
    pub fn tuning(&self) -> Tuning {
        self.tuning
    }

    /// The sea level of the land.
    pub fn sea_level(&self) -> i32 {
        self.tuning.sea_level
    }

    /// How a column lies to the nearest river.
    fn near_river(&self, column: IVec2) -> Near {
        self.rivers.near(column, &|at| self.fields.lie(at))
    }

    /// The rivers of the land and the lie of the land they follow.
    #[cfg(test)]
    pub fn rivers(&self) -> (&Rivers, impl Fn(IVec2) -> Lie) {
        (&self.rivers, |at| self.fields.lie(at))
    }

    /// The five noise values of a column (`game-mechanics/BIOMES.md`, Noise
    /// values).
    pub fn climate(&self, column: IVec2) -> Climate {
        self.climate_near(column, self.near_river(column))
    }

    /// The noise values of a column that lies to the rivers as `river` says.
    ///
    /// Erosion falls along the ranges, so mountains stand in long lines with
    /// foothills on both sides. Weirdness is 0 in the middle of each river
    /// and rises away from it up to 2/3, the peaks, along the crests of the
    /// ridges and of the ranges: so the valleys band is where the rivers are.
    fn climate_near(&self, column: IVec2, river: Near) -> Climate {
        let fields = &self.fields;
        let range = fields.range(column);
        let crest_of = |noise: Noise| 1.0 - (1.4 * noise.at(column).abs()).min(1.0);
        let ridge = crest_of(fields.ridges);
        // In a range the crest runs along its middle, and spurs with valleys
        // between them stand out from it.
        let crest = if range > 0.0 {
            0.45 * range + 0.2 * ridge + 0.35 * crest_of(fields.spurs)
        } else {
            ridge
        };
        let own = LEAST_W + (PEAK_W - LEAST_W) * (ridge + (crest - ridge) * range);
        let w = if river.is_water() {
            RIVER_W * river.across
        } else {
            RIVER_W + (own - RIVER_W) * smooth((river.edge / VALLEY_WIDTH).clamp(0.0, 1.0))
        };
        Climate {
            c: fields.continentalness.at(column),
            e: (EROSION_AWAY.0 * fields.erosion.at(column) + EROSION_AWAY.1
                - EROSION_IN_RANGE * range)
                .clamp(-1.0, 1.0),
            // game-mechanics/BIOMES.md, Noise values: peaks and valleys.
            pv: 1.0 - (3.0 * w - 2.0).abs(),
            t: fields.temperature.at(column),
            h: fields.humidity.at(column),
        }
    }

    /// The biome of a column.
    pub fn biome(&self, column: IVec2) -> Biome {
        self.column(column).biome
    }

    /// The land at a column (x, z).
    pub fn column(&self, column: IVec2) -> Column {
        let square = column.div_euclid(IVec2::splat(KEPT));
        let place = column.rem_euclid(IVec2::splat(KEPT));
        let place = (place.y * KEPT + place.x) as usize;
        let known = self.columns.borrow().get(&square).and_then(|k| k[place]);
        if let Some(known) = known {
            return known;
        }
        let made = self.make_column(column);
        let mut columns = self.columns.borrow_mut();
        if columns.len() >= MOST_KEPT {
            columns.clear();
        }
        columns
            .entry(square)
            .or_insert_with(|| Box::new([None; (KEPT * KEPT) as usize]))[place] = Some(made);
        made
    }

    /// Whether this is the land of the world with this seed and tuning.
    pub fn is_of(&self, seed: WorldSeed, tuning: Tuning) -> bool {
        self.seed == seed && self.tuning == tuning
    }

    /// The land at a column with its rivers, before the lakes and oases.
    fn ground(&self, column: IVec2) -> (Ground, Column) {
        let river = self.near_river(column);
        let climate = self.climate_near(column, river);
        let Climate { c, e, pv, .. } = climate;
        let biome = biome::choose(climate);
        let inland_share = ((c - SEA_EDGE) / (0.03 - SEA_EDGE)).clamp(0.0, 1.0);
        let peak_share = ((pv + 0.2) / 1.2).clamp(0.0, 1.0);
        let tuning = &self.tuning;
        let mut relief = along(&RELIEF, e);
        if tuning.hills != super::tuning::AS_SPEC {
            relief *= tuning.hills_factor();
        }
        let mut height = along(&BASE_HEIGHT, c) + inland_share * relief * peak_share;
        if tuning.land_height != 0 {
            height += f64::from(tuning.land_height);
        }
        let highest = if biome == Biome::Desert {
            HIGHEST_OUTSIDE_MOUNTAINS
        } else {
            HIGHEST_LAND
        };
        let band = if c < SEA_EDGE {
            Band::Sea
        } else if c < COAST_EDGE {
            Band::Coast
        } else {
            Band::Inland
        };
        let mut height = height.min(f64::from(highest) + 0.5);
        // game-mechanics/WORLD.md, Rivers: cut in the valleys, outside the
        // sea, and only ever lowering the land. Beside the water the ground
        // lies level with it and rises gently from there.
        if band != Band::Sea {
            let water = f64::from(tuning.sea_level);
            height = height.min(if river.is_water() {
                water - ((1.0 - river.across) * 2.0).min(1.0) * RIVER_DEPTH.min(river.half_width)
            } else {
                let edge = water + EDGE_ABOVE_WATER;
                edge + (height - edge).max(0.0) * smooth((river.edge / RIVER_RISE).min(1.0))
            });
        }
        let surface = (height.floor() as i32).max(1);
        let ground = Ground {
            height,
            inland: band == Band::Inland,
            desert: biome == Biome::Desert,
            cool: climate.t < DRY_FROM_T,
            from_river: river.edge,
        };
        let land = Column {
            surface,
            band,
            biome,
            sea_level: tuning.sea_level,
            water_level: tuning.sea_level,
            // The flat land beside the sea lies little above it.
            by_water: river.edge < BY_WATER || surface <= tuning.sea_level + 1,
            cover: Cover::Biome,
        };
        (ground, land)
    }

    /// Works out the land at a column.
    fn make_column(&self, column: IVec2) -> Column {
        let (ground, mut land) = self.ground(column);
        if !ground.inland {
            return land;
        }
        let shaped = self.pools.shape(column, ground, &|at| self.ground(at).0);
        land.surface = (shaped.height.floor() as i32).max(1);
        if let Some((pool, part)) = shaped.at {
            land.by_water |= part != Part::Ring;
            if part == Part::Water {
                land.water_level = pool.level;
            }
            land.cover = match (pool.kind, part) {
                (_, Part::Water) => Cover::LakeBed,
                (PoolKind::Oasis, _) => Cover::Oasis,
                (PoolKind::Lake, _) => Cover::LakeShore,
            };
        }
        land
    }

    /// The level from which the surface of a mountain column is bare stone.
    fn stone_line(&self, column: IVec2) -> i32 {
        let jitter = (self.fields.stone_line.at(column) * STONE_LINE_JITTER).floor() as i32;
        MOUNTAIN_STONE_LINE + jitter
    }

    /// The blocks of a column, from level 1 up, each as its level and id: the
    /// land, then the water above it. Level 0 is the floor's.
    fn write_column(&self, column: IVec2, mut put: impl FnMut(IVec3, &'static str)) {
        let land = self.column(column);
        let (top, filler) = self.surface_blocks(column, land);
        let at = |y: i32| IVec3::new(column.x, y, column.y);
        for y in 1..=land.surface {
            let id = if y == land.surface {
                top
            } else if y >= land.surface - FILLER_DEPTH {
                filler
            } else {
                STONE_ID
            };
            put(at(y), id);
        }
        for y in land.surface + 1..=land.water_level {
            put(at(y), WATER_ID);
        }
    }

    /// The top block of a column and the filler under it, for the land
    /// `land` of that column: the surface blocks of its biome.
    pub fn surface_blocks(&self, column: IVec2, land: Column) -> (&'static str, &'static str) {
        match land.cover {
            Cover::Oasis => return (GRASS_BLOCK_ID, DIRT_ID),
            // specification/BIOMES.md, Ocean: lakes have the look of the sea,
            // with sand at the shore. In places only, and not up in the
            // mountains: a default chosen.
            Cover::LakeShore if land.biome != Biome::Mountains && self.pools.sandy(column) => {
                return (SAND_ID, SAND_ID);
            }
            _ => {}
        }
        match land.band {
            _ if land.band == Band::Sea || land.cover == Cover::LakeBed => {
                let pick = self.fields.sea_floor.at(column);
                let id = if pick > SEA_FLOOR_GRAVEL {
                    GRAVEL_ID
                } else if pick < -SEA_FLOOR_DIRT {
                    DIRT_ID
                } else {
                    SAND_ID
                };
                (id, id)
            }
            Band::Coast if land.surface <= SHORE_TOP + land.sea_level - SEA_LEVEL => {
                (SAND_ID, SAND_ID)
            }
            // A river bed under water: sand. Default chosen; the spec names
            // no block for it.
            _ if land.surface < land.sea_level => (SAND_ID, SAND_ID),
            // specification/BIOMES.md: the desert is sand over more sand.
            _ if land.biome == Biome::Desert => (SAND_ID, SAND_ID),
            // The upper land of the mountains is bare stone, gravel in places.
            _ if land.biome == Biome::Mountains && land.surface >= self.stone_line(column) => {
                if self.fields.mountain_gravel.at(column) > MOUNTAIN_GRAVEL {
                    (GRAVEL_ID, STONE_ID)
                } else {
                    (STONE_ID, STONE_ID)
                }
            }
            _ => (GRASS_BLOCK_ID, DIRT_ID),
        }
    }
}

/// The value of a table of (input, output) rows at `input`, in a straight
/// line between two rows, and the end row's output beyond the ends.
fn along(rows: &[(f64, f64)], input: f64) -> f64 {
    let mut previous: Option<(f64, f64)> = None;
    for &(x, y) in rows {
        if input <= x {
            return match previous {
                Some((x0, y0)) => y0 + (y - y0) * (input - x0) / (x - x0),
                None => y,
            };
        }
        previous = Some((x, y));
    }
    previous.map_or(0.0, |(_, y)| y)
}

/// Writes the land of the given columns: the blocks from level 1 up to the
/// surface and the water above it. Places above are left as air.
pub fn write_terrain(
    terrain: &Terrain,
    columns: &[IVec2],
    mut put: impl FnMut(IVec3, &'static str),
) {
    for &column in columns {
        terrain.write_column(column, &mut put);
    }
}

/// Where a new world's player first stands (`specification/PLAYER.md`, Spawn
/// point): in the land made with `tuning`, the
/// middle column of the chunk nearest the origin whose middle is
/// dry grass land in the plains, searched ring by ring out to
/// [`SPAWN_SEARCH_CHUNKS`] chunks. Only where the player starts is chosen;
/// the biomes of the world stay as the noise values give them. Should no
/// such chunk lie within the search, the nearest chunk whose middle is dry
/// land of any biome is taken, and the origin when there is none either.
pub fn spawn_column_tuned(seed: WorldSeed, tuning: Tuning) -> (IVec2, Column) {
    let terrain = Terrain::tuned(seed, tuning);
    let middle = |chunk: IVec2| chunk * 16 + IVec2::splat(8);
    let mut first_dry = None;
    for ring in 0..=SPAWN_SEARCH_CHUNKS {
        for chunk in ring_of(ring) {
            let column = middle(chunk);
            let land = terrain.column(column);
            if !land.is_dry() {
                continue;
            }
            if land.biome == Biome::Plains
                && terrain.surface_blocks(column, land).0 == GRASS_BLOCK_ID
            {
                return (column, land);
            }
            first_dry.get_or_insert((column, land));
        }
    }
    first_dry.unwrap_or_else(|| {
        let column = middle(IVec2::ZERO);
        (column, terrain.column(column))
    })
}

/// How many chunks out from the origin the start of a new world is searched.
/// Default chosen: far enough to leave the widest sea.
const SPAWN_SEARCH_CHUNKS: i32 = 256;

/// The chunks at distance `ring` from the origin chunk, measured along the
/// longer axis, in a fixed order.
fn ring_of(ring: i32) -> Vec<IVec2> {
    if ring == 0 {
        return vec![IVec2::ZERO];
    }
    let mut chunks = Vec::new();
    for i in -ring..ring {
        chunks.push(IVec2::new(i, -ring));
        chunks.push(IVec2::new(ring, i));
        chunks.push(IVec2::new(-i, ring));
        chunks.push(IVec2::new(-ring, -i));
    }
    chunks
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    /// The highest level (`game-mechanics/WORLD.md`, World height).
    const HIGHEST_LEVEL: i32 = 255;

    /// A strip of columns long enough to cross sea, coast and inland for
    /// most seeds, at a coarse step.
    fn wide_columns() -> Vec<IVec2> {
        (-20..20)
            .flat_map(|x| (-20..20).map(move |z| IVec2::new(x * 97, z * 89)))
            .collect()
    }

    fn blocks(seed: u64, columns: &[IVec2]) -> HashMap<IVec3, &'static str> {
        let mut blocks = HashMap::new();
        let terrain = Terrain::new(WorldSeed::chosen(seed));
        write_terrain(&terrain, columns, |pos, id| {
            blocks.insert(pos, id);
        });
        blocks
    }

    fn chunk_columns(chunk: IVec2) -> Vec<IVec2> {
        (0..16)
            .flat_map(|x| (0..16).map(move |z| chunk * 16 + IVec2::new(x, z)))
            .collect()
    }

    // Issue #70 and specification/WORLD.md, Seeds and generation: the same
    // seed gives the same terrain.
    #[test]
    fn the_same_seed_gives_the_same_terrain() {
        let columns = chunk_columns(IVec2::new(-3, 5));
        assert_eq!(blocks(77, &columns), blocks(77, &columns));
    }

    // specification/WORLD.md, Seeds and generation: generation depends on
    // the seed.
    #[test]
    fn different_seeds_give_different_terrain() {
        let columns = wide_columns();
        assert!(blocks(1, &columns) != blocks(2, &columns));
    }

    // game-mechanics/WORLD.md, Terrain height: land never rises above level
    // 192, so no block lies above the top of the world.
    #[test]
    fn no_land_lies_above_level_192() {
        for seed in [0, 3, u64::MAX] {
            let terrain = Terrain::new(WorldSeed::chosen(seed));
            for column in wide_columns() {
                let surface = terrain.column(column).surface;
                assert!(surface <= HIGHEST_LAND, "{column}: {surface}");
                assert!(surface < HIGHEST_LEVEL);
            }
        }
    }

    // specification/WORLD.md, Terrain and game-mechanics/WORLD.md, Land
    // shape: each column has one surface height, solid below it, open
    // above it apart from water. Water stands up to sea level over land
    // below it, and in a lake up to the lake's own level.
    #[test]
    fn each_column_is_solid_up_to_its_surface_and_water_up_to_its_level() {
        let seed = 11;
        let columns = wide_columns();
        let blocks = blocks(seed, &columns);
        let terrain = Terrain::new(WorldSeed::chosen(seed));
        for column in columns {
            let land = terrain.column(column);
            let surface = land.surface;
            if land.cover == Cover::Biome {
                assert_eq!(land.water_level, SEA_LEVEL, "{column}: no lake here");
            }
            for y in 1..=HIGHEST_LEVEL {
                let id = blocks.get(&IVec3::new(column.x, y, column.y)).copied();
                if y <= surface {
                    assert!(id.is_some_and(|id| id != WATER_ID), "{column} {y}");
                } else if y <= land.water_level {
                    assert_eq!(id, Some(WATER_ID), "{column} {y}: water up to its level");
                } else {
                    assert_eq!(id, None, "{column} {y}: open sky");
                }
            }
        }
    }

    // specification/WORLD.md, Terrain: the world has seas and the land has
    // plains, hills and mountains: over a wide area some columns are sea,
    // some dry land, and the land rises well above the usual surface.
    #[test]
    fn the_land_has_sea_dry_land_and_high_ground() {
        let terrain = Terrain::new(WorldSeed::chosen(2024));
        let columns: Vec<Column> = (-150..150)
            .flat_map(|x| (-150..150).map(move |z| IVec2::new(x * 61, z * 67)))
            .map(|c| terrain.column(c))
            .collect();
        assert!(columns.iter().any(|c| c.band == Band::Sea), "some sea");
        assert!(columns.iter().any(Column::is_dry), "some dry land");
        assert!(
            columns.iter().any(|c| c.surface >= 100),
            "some land well above the usual surface height 64"
        );
    }

    // specification/WORLD.md, Terrain, and game-mechanics/WORLD.md, Rivers:
    // along most of a river the ground beside it is level with its water and
    // rises gently, over at least 24 blocks: a quarter of that away from the
    // water, most of the land is at most one block above it.
    #[test]
    fn the_land_beside_most_of_a_river_is_level_with_its_water() {
        let (mut level, mut all) = (0, 0);
        for seed in 1..=4 {
            let terrain = Terrain::new(WorldSeed::chosen(seed));
            for z in (-1000..1000).step_by(125) {
                let line: Vec<Column> = (-1000..1000)
                    .map(|x| terrain.column(IVec2::new(x, z)))
                    .collect();
                // Water, and six blocks on in either direction dry land.
                for pair in line.windows(7) {
                    for (water, bank) in [(0, 6), (6, 0)] {
                        let next = if water == 0 { 1 } else { 5 };
                        let river = pair[water];
                        if river.band == Band::Inland
                            && river.surface < SEA_LEVEL
                            && pair[next].is_dry()
                            && pair[bank].is_dry()
                        {
                            all += 1;
                            level += usize::from(pair[bank].surface <= SEA_LEVEL + 1);
                        }
                    }
                }
            }
        }
        assert!(all >= 10, "rivers cross the sample: {all}");
        assert!(level * 4 >= all * 3, "{level} of {all} banks lie level");
    }

    // specification/WORLD.md, Terrain: mountains form connected ranges, not
    // single lumps: most mountain land belongs to areas that stretch over 400
    // blocks or more. The look is coarse, every 32 blocks over two worlds.
    #[test]
    fn most_mountains_belong_to_long_connected_ranges() {
        const STEP: i32 = 32;
        let (mut long, mut all) = (0, 0);
        for seed in 1..=2 {
            let terrain = Terrain::new(WorldSeed::chosen(seed));
            let mut left: std::collections::HashSet<IVec2> = (-80..80)
                .flat_map(|x| (-80..80).map(move |z| IVec2::new(x, z)))
                .filter(|&at| terrain.biome(at * STEP) == Biome::Mountains)
                .collect();
            while let Some(&start) = left.iter().next() {
                left.remove(&start);
                let mut area = vec![start];
                let mut next = 0;
                while let Some(&at) = area.get(next) {
                    next += 1;
                    for step in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
                        if left.remove(&(at + step)) {
                            area.push(at + step);
                        }
                    }
                }
                let min = area.iter().copied().fold(start, IVec2::min);
                let max = area.iter().copied().fold(start, IVec2::max);
                all += area.len();
                if ((max - min) * STEP).as_vec2().length() >= 400.0 {
                    long += area.len();
                }
            }
        }
        assert!(all > 200, "enough mountains: {all}");
        assert!(long * 3 >= all * 2, "{long} of {all} in long ranges");
    }

    // specification/WORLD.md, Terrain: below the surface the world is
    // mostly stone.
    #[test]
    fn below_the_surface_is_mostly_stone() {
        let columns = wide_columns();
        let blocks = blocks(5, &columns);
        let land: Vec<&str> = blocks
            .values()
            .copied()
            .filter(|&id| id != WATER_ID)
            .collect();
        let stone = land.iter().filter(|&&id| id == STONE_ID).count();
        assert!(stone * 2 > land.len(), "{stone} of {}", land.len());
    }

    // game-mechanics/WORLD.md, Terrain height: the dry land is covered with
    // grass over dirt, the shore with sand.
    #[test]
    fn dry_inland_ground_is_grass_and_the_shore_is_sand() {
        let seed = WorldSeed::chosen(9);
        let terrain = Terrain::new(seed);
        let columns = wide_columns();
        let blocks = blocks(9, &columns);
        let mut seen_grass = false;
        for column in columns {
            let land = terrain.column(column);
            let top = blocks
                .get(&IVec3::new(column.x, land.surface, column.y))
                .copied();
            match land.band {
                Band::Coast if land.surface <= SHORE_TOP => {
                    assert_eq!(top, Some(SAND_ID), "{column}: shore");
                }
                // Lakes have a shore and a bed of their own.
                Band::Inland if land.cover == Cover::Biome && land.is_dry() => match land.biome {
                    // specification/BIOMES.md: the desert is sand over sand.
                    Biome::Desert => assert_eq!(top, Some(SAND_ID), "{column}: desert"),
                    // The upper land of the mountains is bare stone or gravel.
                    Biome::Mountains if land.surface >= MOUNTAIN_STONE_LINE + 6 => {
                        assert!(
                            matches!(top, Some(STONE_ID | GRAVEL_ID)),
                            "{column}: high mountain {top:?}"
                        );
                    }
                    Biome::Mountains => {}
                    _ => {
                        assert_eq!(top, Some(GRASS_BLOCK_ID), "{column}: inland");
                        seen_grass = true;
                    }
                },
                _ => {}
            }
        }
        assert!(seen_grass, "some inland dry land among the columns");
    }

    // game-mechanics/WORLD.md, Terrain height: Desert. The desert has no
    // mountains: its ground never rises above level 116.
    #[test]
    fn desert_ground_never_rises_above_level_116() {
        let mut deserts = 0;
        for seed in [1, 7, 2024] {
            let terrain = Terrain::new(WorldSeed::chosen(seed));
            for column in wide_columns() {
                let land = terrain.column(column);
                if land.biome == Biome::Desert {
                    deserts += 1;
                    assert!(land.surface <= HIGHEST_OUTSIDE_MOUNTAINS, "{column}");
                }
            }
        }
        assert!(deserts > 0, "some desert among the sample columns");
    }

    // specification/BIOMES.md, How biomes are placed: every place has
    // exactly one biome, the one the noise values give it, and the same
    // seed gives the same biome at the same place.
    #[test]
    fn a_column_has_the_biome_its_noise_values_give() {
        let terrain = Terrain::new(WorldSeed::chosen(31));
        for column in wide_columns() {
            let land = terrain.column(column);
            assert_eq!(land.biome, biome::choose(terrain.climate(column)));
            assert_eq!(
                Terrain::new(WorldSeed::chosen(31)).biome(column),
                land.biome
            );
        }
    }

    // The table lookup against a plain reference (rule 53): at each row the
    // value of the row, halfway between two rows the middle value.
    #[test]
    fn a_table_is_read_in_straight_lines_between_its_rows() {
        for &(x, y) in &BASE_HEIGHT {
            assert_eq!(along(&BASE_HEIGHT, x), y);
        }
        for pair in RELIEF.windows(2) {
            let (x0, y0) = pair[0];
            let (x1, y1) = pair[1];
            let middle = along(&RELIEF, (x0 + x1) / 2.0);
            assert!((middle - (y0 + y1) / 2.0).abs() < 1e-9);
        }
    }

    // specification/PLAYER.md, Spawn point: a new world places the player
    // on dry grass land in the plains. The last seed started on a beach of
    // another biome before (seen in a real window).
    #[test]
    fn a_new_world_starts_on_dry_grass_in_the_plains() {
        for seed in [
            0,
            1,
            2,
            3,
            7,
            42,
            1234,
            15_801_663_922_195_724_746,
            u64::MAX,
        ] {
            let world = WorldSeed::chosen(seed);
            let (column, land) = spawn_column_tuned(world, Tuning::default());
            assert_eq!(land.biome, Biome::Plains, "seed {seed}: {column} {land:?}");
            assert!(land.is_dry(), "seed {seed}: {column} {land:?}");
            let terrain = Terrain::new(world);
            assert_eq!(terrain.column(column), land, "seed {seed}");
            assert_eq!(
                terrain.surface_blocks(column, land).0,
                GRASS_BLOCK_ID,
                "seed {seed}: the start is on grass"
            );
        }
    }

    // Each ring of chunks is every chunk at that distance, once.
    #[test]
    fn a_ring_holds_every_chunk_at_its_distance_once() {
        for ring in 0..5 {
            let mut chunks = ring_of(ring);
            let expected: Vec<IVec2> = (-ring..=ring)
                .flat_map(|x| (-ring..=ring).map(move |z| IVec2::new(x, z)))
                .filter(|c| c.x.abs().max(c.y.abs()) == ring)
                .collect();
            chunks.sort_by_key(|c| (c.x, c.y));
            let mut sorted = expected.clone();
            sorted.sort_by_key(|c| (c.x, c.y));
            assert_eq!(chunks, sorted, "ring {ring}");
        }
    }
}

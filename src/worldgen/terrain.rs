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

use bevy::math::{IVec2, IVec3};

use crate::blocks::breaking::WATER_ID;
use crate::blocks::def::GRASS_BLOCK_ID;
use crate::blocks::kinds::stone::STONE_ID;

use super::biome::{self, Biome, Climate};
use super::noise::Noise;
use super::seed::WorldSeed;
use super::tuning::Tuning;

/// The dirt id (`game-mechanics/BLOCKS.md`, Ids).
const DIRT_ID: &str = "wanderlands:dirt";
/// The sand id (`game-mechanics/BLOCKS.md`, Ids).
const SAND_ID: &str = "wanderlands:sand";
/// The gravel id (`game-mechanics/BLOCKS.md`, Ids).
const GRAVEL_ID: &str = "wanderlands:gravel";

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

/// The level of a river bed (`game-mechanics/WORLD.md`, Rivers).
const RIVER_BED: i32 = 58;

/// Blocks per cycle of each noise value (`game-mechanics/WORLD.md`, Noise
/// scales).
const CONTINENTALNESS_CYCLE: u32 = 2048;
const EROSION_CYCLE: u32 = 1024;
const WEIRDNESS_CYCLE: u32 = 1024;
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
}

impl Column {
    /// Whether the column's top is dry land: not sea, and not under water.
    pub fn is_dry(&self) -> bool {
        self.band != Band::Sea && self.surface >= self.sea_level
    }
}

/// The noise values that shape the land of one world.
#[derive(Debug, Clone, Copy)]
pub struct Terrain {
    continentalness: Noise,
    erosion: Noise,
    weirdness: Noise,
    temperature: Noise,
    humidity: Noise,
    sea_floor: Noise,
    stone_line: Noise,
    mountain_gravel: Noise,
    tuning: Tuning,
}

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
            continentalness: broad("terrain/continentalness", CONTINENTALNESS_CYCLE),
            erosion: broad("terrain/erosion", EROSION_CYCLE),
            weirdness: broad("terrain/weirdness", WEIRDNESS_CYCLE),
            temperature: broad("biomes/temperature", TEMPERATURE_CYCLE),
            humidity: broad("biomes/humidity", HUMIDITY_CYCLE),
            sea_floor: Noise::new(seed, "terrain/sea_floor", SEA_FLOOR_CYCLE),
            stone_line: Noise::new(seed, "terrain/stone_line", STONE_LINE_CYCLE),
            mountain_gravel: Noise::new(seed, "terrain/mountain_gravel", MOUNTAIN_GRAVEL_CYCLE),
            tuning,
        }
    }

    /// The tuning the land is made with.
    pub fn tuning(&self) -> Tuning {
        self.tuning
    }

    /// The sea level of the land.
    pub fn sea_level(&self) -> i32 {
        self.tuning.sea_level
    }

    /// The five noise values of a column (`game-mechanics/BIOMES.md`, Noise
    /// values).
    pub fn climate(&self, column: IVec2) -> Climate {
        let w = self.weirdness.at(column);
        Climate {
            c: self.continentalness.at(column),
            e: self.erosion.at(column),
            // game-mechanics/BIOMES.md, Noise values: peaks and valleys.
            pv: 1.0 - (3.0 * w.abs() - 2.0).abs(),
            t: self.temperature.at(column),
            h: self.humidity.at(column),
        }
    }

    /// The biome of a column.
    pub fn biome(&self, column: IVec2) -> Biome {
        biome::choose(self.climate(column))
    }

    /// The land at a column (x, z).
    pub fn column(&self, column: IVec2) -> Column {
        let climate = self.climate(column);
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
        let mut surface = (height.floor() as i32).min(highest).max(1);
        let band = if c < SEA_EDGE {
            Band::Sea
        } else if c < COAST_EDGE {
            Band::Coast
        } else {
            Band::Inland
        };
        // game-mechanics/WORLD.md, Rivers: cut in the valleys, outside the
        // sea, and only ever lowering the land.
        let river_bed = RIVER_BED + tuning.sea_shift();
        if band != Band::Sea && pv < -0.85 && surface > river_bed {
            let bank = ((pv + 0.925) / 0.075).clamp(0.0, 1.0);
            let river = f64::from(river_bed) + bank * f64::from(surface - river_bed);
            surface = surface.min(river.floor() as i32);
        }
        Column {
            surface,
            band,
            biome,
            sea_level: tuning.sea_level,
        }
    }

    /// The level from which the surface of a mountain column is bare stone.
    fn stone_line(&self, column: IVec2) -> i32 {
        let jitter = (self.stone_line.at(column) * STONE_LINE_JITTER).floor() as i32;
        MOUNTAIN_STONE_LINE + jitter
    }

    /// The blocks of a column, from level 1 up, each as its level and id: the
    /// land, then the water above it up to sea level. Level 0 is the floor's.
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
        for y in land.surface + 1..=land.sea_level {
            put(at(y), WATER_ID);
        }
    }

    /// The top block of a column and the filler under it, for the land
    /// `land` of that column: the surface blocks of its biome.
    pub fn surface_blocks(&self, column: IVec2, land: Column) -> (&'static str, &'static str) {
        match land.band {
            Band::Sea => {
                let pick = self.sea_floor.at(column);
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
                if self.mountain_gravel.at(column) > MOUNTAIN_GRAVEL {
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

/// Writes the land of the given columns of a world: the blocks from level 1
/// up to the surface and the water above it up to sea level. Places above
/// are left as air.
pub fn write_terrain(seed: WorldSeed, columns: &[IVec2], put: impl FnMut(IVec3, &'static str)) {
    write_terrain_tuned(seed, Tuning::default(), columns, put);
}

/// Writes the land as [`write_terrain`] does, made with `tuning`.
pub fn write_terrain_tuned(
    seed: WorldSeed,
    tuning: Tuning,
    columns: &[IVec2],
    mut put: impl FnMut(IVec3, &'static str),
) {
    let terrain = Terrain::tuned(seed, tuning);
    for &column in columns {
        terrain.write_column(column, &mut put);
    }
}

/// Where a new world's player first stands (`specification/PLAYER.md`, Spawn
/// point): the middle column of the chunk nearest the origin whose middle is
/// dry grass land in the plains, searched ring by ring out to
/// [`SPAWN_SEARCH_CHUNKS`] chunks. Only where the player starts is chosen;
/// the biomes of the world stay as the noise values give them. Should no
/// such chunk lie within the search, the nearest chunk whose middle is dry
/// land of any biome is taken, and the origin when there is none either.
pub fn spawn_column(seed: WorldSeed) -> (IVec2, Column) {
    spawn_column_tuned(seed, Tuning::default())
}

/// Where a new player first stands, as [`spawn_column`] finds it, in the
/// land made with `tuning`.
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
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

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
        write_terrain(WorldSeed::chosen(seed), columns, |pos, id| {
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
    // above it apart from water up to sea level, which lies only over land
    // below sea level.
    #[test]
    fn each_column_is_solid_up_to_its_surface_and_water_up_to_sea_level() {
        let seed = 11;
        let columns = wide_columns();
        let blocks = blocks(seed, &columns);
        let terrain = Terrain::new(WorldSeed::chosen(seed));
        for column in columns {
            let surface = terrain.column(column).surface;
            for y in 1..=HIGHEST_LEVEL {
                let id = blocks.get(&IVec3::new(column.x, y, column.y)).copied();
                if y <= surface {
                    assert!(id.is_some_and(|id| id != WATER_ID), "{column} {y}");
                } else if y <= SEA_LEVEL {
                    assert_eq!(id, Some(WATER_ID), "{column} {y}: water to sea level");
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
                Band::Inland if land.surface >= SEA_LEVEL => match land.biome {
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

    // A new world's player starts on dry land.
    #[test]
    fn a_new_world_starts_on_dry_land() {
        for seed in [0, 1, 42, u64::MAX] {
            let (column, land) = spawn_column(WorldSeed::chosen(seed));
            assert!(land.is_dry(), "seed {seed}: {column} {land:?}");
            assert_eq!(
                Terrain::new(WorldSeed::chosen(seed)).column(column),
                land,
                "seed {seed}: the start is that column's land"
            );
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
            let (column, land) = spawn_column(world);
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

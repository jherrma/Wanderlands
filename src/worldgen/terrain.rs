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
//!
//! The numbers and tables of all this are in `data/scripts/core/land.lua` and
//! `data/scripts/core/waters.lua` ([`WorldRules`]).

use std::cell::RefCell;
use std::collections::HashMap;

use bevy::math::{IVec2, IVec3};

use crate::blocks::breaking::WATER_ID;
use crate::blocks::def::GRASS_BLOCK_ID;
use crate::blocks::kinds::stone::STONE_ID;
use crate::scripting::content::world_rules;
use crate::scripting::world_rules::WorldRules;
use crate::scripting::world_rules::land::Surface;
use crate::scripting::world_rules::waters::WaterRules;

use super::biome::{Biome, Climate};
use super::noise::{Noise, smooth};
use super::pools::{Ground, Part, PoolKind, Pools};
use super::rivers::{Lie, Near, Rivers};
use super::seed::WorldSeed;
use super::tuning::Tuning;

/// The sand id (`game-mechanics/BLOCKS.md`, Ids).
pub const SAND_ID: &str = "wanderlands:block:sand";

/// Sea level: the topmost water block of the sea lies at level 62
/// (`game-mechanics/WORLD.md`, World height).
#[cfg(test)]
pub const SEA_LEVEL: i32 = 62;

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
    rules: &'static WorldRules,
    fields: Fields,
    /// `None` where the script of the waters failed.
    waters: Option<Waters>,
    tuning: Tuning,
    columns: RefCell<HashMap<IVec2, Box<KnownColumns>>>,
}

/// The rivers, lakes and oases of one world.
#[derive(Debug)]
struct Waters {
    rules: &'static WaterRules,
    rivers: Rivers,
    pools: Pools,
}

/// The side of the squares of columns that are kept together.
const KEPT: i32 = 16;
/// The most squares kept at once, so that a look over a wide area does not
/// fill the memory.
const MOST_KEPT: usize = 1024;

/// The columns of one square that are known.
type KnownColumns = [Option<Column>; (KEPT * KEPT) as usize];

impl Terrain {
    /// The land of the world with seed `seed`, as the game spec makes it.
    pub fn new(seed: WorldSeed) -> Self {
        Self::tuned(seed, Tuning::default())
    }

    /// The land of the world with seed `seed`, made with `tuning`. The
    /// biome size scales the broad noise values; the fine ones of the
    /// surface blocks keep their own size.
    pub fn tuned(seed: WorldSeed, tuning: Tuning) -> Self {
        Self::made_by(world_rules(), seed, tuning)
    }

    /// Like [`Terrain::tuned`], by the rules `rules`.
    pub fn made_by(rules: &'static WorldRules, seed: WorldSeed, tuning: Tuning) -> Self {
        let (cycles, land) = (&rules.land.cycles, &rules.land);
        let broad = |name: &str, cycle: u32| Noise::new(seed, name, tuning.cycle(cycle));
        Self {
            seed,
            rules,
            fields: Fields {
                continentalness: broad("terrain/continentalness", cycles.continentalness),
                erosion: broad("terrain/erosion", cycles.erosion),
                ridges: broad("terrain/ridges", cycles.ridges),
                spurs: broad("terrain/spurs", cycles.spurs),
                ranges: broad("terrain/ranges", cycles.ranges),
                range_gaps: broad("terrain/range_gaps", cycles.range_gaps),
                temperature: broad("biomes/temperature", cycles.temperature),
                humidity: broad("biomes/humidity", cycles.humidity),
                sea_floor: Noise::new(seed, "terrain/sea_floor", land.sea_floor.cycle),
                stone_line: Noise::new(seed, "terrain/stone_line", land.high_ground.cycle),
                mountain_gravel: Noise::new(
                    seed,
                    "terrain/mountain_gravel",
                    land.high_ground.patch_cycle,
                ),
            },
            waters: rules.waters.as_ref().map(|rules| Waters {
                rules,
                rivers: Rivers::new(&rules.rivers, seed, tuning),
                pools: Pools::new(rules, seed, tuning.sea_level),
            }),
            tuning,
            columns: RefCell::default(),
        }
    }

    /// The seed of the world the land belongs to.
    pub fn seed(&self) -> WorldSeed {
        self.seed
    }

    /// The rules the land is made by.
    pub fn rules(&self) -> &'static WorldRules {
        self.rules
    }

    /// The tuning the land is made with.
    pub fn tuning(&self) -> Tuning {
        self.tuning
    }

    /// How near a column lies to the middle line of a mountain range: 1 on
    /// it, 0 away from the ranges.
    fn range(&self, column: IVec2) -> f64 {
        let (fields, ranges) = (&self.fields, &self.rules.land.ranges);
        let off = fields.ranges.broad(column, 2).abs() / ranges.reach;
        let gap =
            (ranges.whole + ranges.broken * fields.range_gaps.broad(column, 1)).clamp(0.0, 1.0);
        smooth((1.0 - off).max(0.0)) * gap
    }

    /// The lie of the land the rivers of `waters` follow: down towards the
    /// sea, away from the mountain ranges and out of the hot land, where no
    /// lake may lie (`specification/WORLD.md`, Terrain).
    fn lie(&self, waters: &WaterRules, column: IVec2) -> Lie {
        let fields = &self.fields;
        let heat = fields.temperature.at(column);
        let dry_from = waters.lakes_below_temperature;
        Lie {
            height: fields.continentalness.broad(column, 1)
                + waters.rivers.away_from_ranges * self.range(column)
                + (heat - dry_from).max(0.0),
            sea: fields.continentalness.at(column) < self.rules.land.sea_below,
            lake: heat < dry_from,
        }
    }

    /// How a column lies to the nearest river.
    fn near_river(&self, column: IVec2) -> Near {
        self.waters.as_ref().map_or(Near::FAR, |waters| {
            (waters.rivers).near(column, &|at| self.lie(waters.rules, at))
        })
    }

    /// The rivers of the land and the lie of the land they follow.
    #[cfg(test)]
    #[expect(
        clippy::expect_used,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    pub fn rivers(&self) -> (&Rivers, impl Fn(IVec2) -> Lie) {
        let waters = self.waters.as_ref().expect("the script of the waters");
        (&waters.rivers, |at| self.lie(waters.rules, at))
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
        let (fields, land) = (&self.fields, &self.rules.land);
        let (crests, erosion) = (&land.crests, &land.erosion);
        let range = self.range(column);
        let crest_of = |noise: Noise| 1.0 - (crests.narrow * noise.at(column).abs()).min(1.0);
        let ridge = crest_of(fields.ridges);
        // In a range the crest runs along its middle, and spurs with valleys
        // between them stand out from it.
        let crest = if range > 0.0 {
            crests.of_range * range
                + crests.of_ridge * ridge
                + crests.of_spur * crest_of(fields.spurs)
        } else {
            ridge
        };
        let own = crests.lowest + (crests.peak - crests.lowest) * (ridge + (crest - ridge) * range);
        let w = match &self.waters {
            Some(waters) => {
                let rules = &waters.rules.rivers;
                if river.is_water() {
                    rules.weirdness * river.across
                } else {
                    rules.weirdness
                        + (own - rules.weirdness)
                            * smooth((river.edge / rules.valley).clamp(0.0, 1.0))
                }
            }
            None => own,
        };
        Climate {
            c: fields.continentalness.at(column),
            e: (erosion.share * fields.erosion.at(column) + erosion.added
                - erosion.in_range * range)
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
        let rules = &self.rules.land;
        let biome = rules.choose(climate);
        let share = |value: f64, (from, whole): (f64, f64)| {
            ((value - from) / (whole - from)).clamp(0.0, 1.0)
        };
        let inland_share = share(c, rules.height.relief_inland);
        let peak_share = share(pv, rules.height.relief_peaks);
        let tuning = &self.tuning;
        let mut relief = along(&rules.height.relief, e);
        if tuning.hills != super::tuning::AS_SPEC {
            relief *= tuning.hills_factor();
        }
        let mut height = along(&rules.height.base, c) + inland_share * relief * peak_share;
        if tuning.land_height != 0 {
            height += f64::from(tuning.land_height);
        }
        let highest = rules.height.highest_of(biome);
        let band = if c < rules.sea_below {
            Band::Sea
        } else if c < rules.inland_from {
            Band::Coast
        } else {
            Band::Inland
        };
        let mut height = height.min(f64::from(highest) + 0.5);
        // game-mechanics/WORLD.md, Rivers: cut in the valleys, outside the
        // sea, and only ever lowering the land. Beside the water the ground
        // lies level with it and rises gently from there.
        let mut by_river = false;
        let mut cool = false;
        if let Some(waters) = &self.waters {
            let rules = &waters.rules.rivers;
            by_river = river.edge < rules.beside;
            cool = climate.t < waters.rules.lakes_below_temperature;
            if band != Band::Sea {
                let water = f64::from(tuning.sea_level);
                height = height.min(if river.is_water() {
                    water
                        - ((1.0 - river.across) * 2.0).min(1.0) * rules.depth.min(river.half_width)
                } else {
                    let edge = water + rules.above_water;
                    edge + (height - edge).max(0.0) * smooth((river.edge / rules.rise).min(1.0))
                });
            }
        }
        let surface = (height.floor() as i32).max(1);
        let ground = Ground {
            height,
            inland: band == Band::Inland,
            desert: biome == Biome::Desert,
            cool,
            from_river: river.edge,
        };
        let land = Column {
            surface,
            band,
            biome,
            sea_level: tuning.sea_level,
            water_level: tuning.sea_level,
            // The flat land beside the sea lies little above it.
            by_water: by_river || surface <= tuning.sea_level + rules.beside_sea,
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
        let Some(waters) = &self.waters else {
            return land;
        };
        let shaped = (waters.pools).shape(column, ground, &|at| self.ground(at).0);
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

    /// The level from which a column is bare high ground, if its biome has any.
    fn stone_line(&self, column: IVec2) -> i32 {
        let rules = &self.rules.land.high_ground;
        let jitter = (self.fields.stone_line.at(column) * rules.ragged).floor() as i32;
        rules.from + jitter
    }

    /// The blocks of a column, from level 1 up, each as its level and id: the
    /// land, then the water above it. Level 0 is the floor's.
    fn write_column(&self, column: IVec2, mut put: impl FnMut(IVec3, &'static str)) {
        let land = self.column(column);
        let (top, filler) = self.surface_blocks(column, land);
        let at = |y: i32| IVec3::new(column.x, y, column.y);
        for y in 1..=land.surface {
            put(at(y), self.ground_block(land.surface - y, top, filler));
        }
        for y in land.surface + 1..=land.water_level {
            put(at(y), WATER_ID);
        }
    }

    /// Whether the land has stone at `pos`, before the caves are carved.
    pub fn is_stone(&self, pos: IVec3) -> bool {
        let column = IVec2::new(pos.x, pos.z);
        let land = self.column(column);
        let depth = land.surface - pos.y;
        // Level 0 is the floor's.
        if pos.y < 1 || depth < 0 {
            return false;
        }
        if depth > self.rules.land.under_depth {
            return true;
        }
        let (top, filler) = self.surface_blocks(column, land);
        self.ground_block(depth, top, filler) == STONE_ID
    }

    /// The top block of a column and the filler under it, for the land
    /// `land` of that column: the surface blocks of its biome.
    pub fn surface_blocks(&self, column: IVec2, land: Column) -> (&'static str, &'static str) {
        let Surface { top, under } = self.surface(column, land);
        (top, under)
    }

    fn surface(&self, column: IVec2, land: Column) -> Surface {
        let rules = &self.rules.land;
        let of_biome = rules.surface_of(land.biome);
        let sandy = || (self.waters.as_ref()).is_some_and(|waters| waters.pools.sandy(column));
        match land.cover {
            Cover::Oasis => return rules.oasis,
            // specification/BIOMES.md, Ocean: lakes have the look of the sea,
            // with sand at the shore.
            Cover::LakeShore if of_biome.sandy_lakes && sandy() => return rules.lake_shore,
            _ => {}
        }
        if land.band == Band::Sea || land.cover == Cover::LakeBed {
            let floor = &rules.sea_floor;
            let pick = self.fields.sea_floor.at(column);
            let id = if pick > floor.above {
                floor.block_above
            } else if pick < floor.below {
                floor.block_below
            } else {
                floor.block_between
            };
            return Surface { top: id, under: id };
        }
        let shore_up_to = rules.shore_up_to + land.sea_level - rules.sea_level;
        if land.band == Band::Coast && land.surface <= shore_up_to {
            rules.shore
        } else if land.surface < land.sea_level {
            rules.river_bed
        } else if of_biome.high && land.surface >= self.stone_line(column) {
            let high = &rules.high_ground;
            if self.fields.mountain_gravel.at(column) > high.patch_above {
                high.patch
            } else {
                high.surface
            }
        } else {
            of_biome.surface
        }
    }

    /// The block of the land `depth` blocks under the surface, where `top` is
    /// the surface's block and `filler` the one under it.
    fn ground_block(&self, depth: i32, top: &'static str, filler: &'static str) -> &'static str {
        if depth == 0 {
            top
        } else if depth <= self.rules.land.under_depth {
            filler
        } else {
            STONE_ID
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

/// Whether the dry column `column` is grass land in the plains, where a new
/// world's player starts (`specification/PLAYER.md`, Spawn point).
pub fn is_plains_grass(terrain: &Terrain, column: IVec2) -> bool {
    let land = terrain.column(column);
    land.biome == Biome::Plains && terrain.surface_blocks(column, land).0 == GRASS_BLOCK_ID
}

/// The columns a new world's player may start near, the nearest to the origin
/// first: the middle of every chunk whose middle is dry land, ring by ring out
/// to [`SPAWN_SEARCH_CHUNKS`] chunks. Only where the player starts is chosen;
/// the biomes of the world stay as the noise values give them.
pub fn dry_columns(terrain: &Terrain) -> impl Iterator<Item = IVec2> + '_ {
    (0..=SPAWN_SEARCH_CHUNKS)
        .flat_map(ring_of)
        .map(|chunk| chunk * 16 + IVec2::splat(8))
        .filter(|&column| terrain.column(column).is_dry())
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
    /// The highest surface of the land, of the land outside the mountains, and
    /// of the sandy shore (`game-mechanics/WORLD.md`, Terrain height).
    const HIGHEST_LAND: i32 = 192;
    const HIGHEST_OUTSIDE_MOUNTAINS: i32 = 116;
    const SHORE_TOP: i32 = 64;
    /// The level above which no grass is left in the mountains, with what the
    /// line moves up and down: it starts at the tree line
    /// (`game-mechanics/BIOMES.md`, Trees per biome).
    const MOUNTAIN_STONE_LINE: i32 = 112;
    /// The gravel id (`game-mechanics/BLOCKS.md`, Ids).
    const GRAVEL_ID: &str = "wanderlands:block:gravel";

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
        let columns: Vec<Column> = (-30..30)
            .flat_map(|x| (-30..30).map(move |z| IVec2::new(x * 305, z * 335)))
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
        let again = Terrain::new(WorldSeed::chosen(31));
        for column in wide_columns() {
            let land = terrain.column(column);
            assert_eq!(
                land.biome,
                world_rules().land.choose(terrain.climate(column))
            );
            assert_eq!(again.biome(column), land.biome);
        }
    }

    // The table lookup against a plain reference (rule 53): at each row the
    // value of the row, halfway between two rows the middle value.
    #[test]
    fn a_table_is_read_in_straight_lines_between_its_rows() {
        let height = &world_rules().land.height;
        for &(x, y) in &height.base {
            assert_eq!(along(&height.base, x), y);
        }
        for pair in height.relief.windows(2) {
            let (x0, y0) = pair[0];
            let (x1, y1) = pair[1];
            let middle = along(&height.relief, (x0 + x1) / 2.0);
            assert!((middle - (y0 + y1) / 2.0).abs() < 1e-9);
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

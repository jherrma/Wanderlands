//! Lakes in hollows of the land, high in the mountains too, and the pools of
//! desert oases (`specification/WORLD.md`, Terrain; `specification/BIOMES.md`,
//! Desert; `game-mechanics/WORLD.md`, Lakes; `game-mechanics/BIOMES.md`,
//! Oases). The lakes at the ends of rivers belong to the rivers
//! (`rivers.rs`).
//!
//! The land is split into squares, and a few places in each square, some in
//! one and none in another, are drawn from a stream of the seed named for the
//! square. A place that suits becomes a pool, unless a stronger one lies so
//! near that the two would touch. So the pools lie freely, with no pattern of
//! the squares in them. The water stands level with the lowest ground on the
//! shore. The land around is bent towards the water's level, so the shore
//! lies level with the water and no water stands open to the side.
//!
//! A pool depends only on the seed and on the land around it, so every
//! chunk works out the same pools.
//!
//! The numbers are in `data/scripts/core/waters.lua` ([`WaterRules`]).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use bevy::math::{DVec2, IVec2};

use crate::scripting::world_rules::waters::{PoolRules, WaterRules};

use super::caves::heading;
use super::noise::{Noise, smooth};
use super::seed::{SeedStream, WorldSeed};

/// The side of the tiles for which the pools nearby are kept, in blocks.
const TILE: i32 = 16;
/// The most tiles and squares kept at once.
const MOST_KEPT: usize = 1024;

/// What the pools ask of the land at a place, before any pool.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ground {
    /// The height of the surface.
    pub height: f64,
    /// Whether the place lies inland, behind the coast.
    pub inland: bool,
    /// Whether the place is desert.
    pub desert: bool,
    /// Whether the climate is cool enough for a lake.
    pub cool: bool,
    /// The blocks to the nearest river's water.
    pub from_river: f64,
}

/// What a pool is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PoolKind {
    Lake,
    Oasis,
}

/// One pool.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pool {
    pub kind: PoolKind,
    pub middle: DVec2,
    radius: f64,
    /// The direction the pool is long in, and how much shorter it is across.
    along: DVec2,
    stretch: f64,
    /// The level of its topmost water.
    pub level: i32,
    depth: f64,
    /// Of two pools too close to each other the one with the lower order
    /// stays.
    order: u64,
}

/// How a pool shapes a column.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shaped {
    pub height: f64,
    /// The pool whose water, shore or green ring the column belongs to.
    pub at: Option<(Pool, Part)>,
}

/// The part of a pool a column belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Water,
    /// Beside the water.
    Shore,
    /// The green ring of an oasis, outside the shore.
    Ring,
}

/// The squares the places of one kind of pool are drawn in.
type Square = (PoolKind, IVec2);

/// The lakes and oases of one world. What was worked out is kept.
#[derive(Debug)]
pub struct Pools {
    rules: &'static WaterRules,
    seed: WorldSeed,
    sea_level: i32,
    outline: Noise,
    ring: Noise,
    /// The places drawn in a square, each with whether it suits once asked.
    places: RefCell<HashMap<Square, Rc<[Pool]>>>,
    suits: RefCell<HashMap<(Square, usize), Option<Pool>>>,
    tiles: RefCell<HashMap<IVec2, Rc<[Pool]>>>,
}

/// A number between the two ends of `range`, for one draw.
fn draw(stream: &mut SeedStream, range: (f64, f64)) -> f64 {
    let unit = (stream.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
    range.0 + (range.1 - range.0) * unit
}

fn column_at(place: DVec2) -> IVec2 {
    IVec2::new(place.x.floor() as i32, place.y.floor() as i32)
}

impl Pools {
    /// The pools of the world with seed `seed` and the sea at `sea_level`, by
    /// the rules `rules`.
    pub fn new(rules: &'static WaterRules, seed: WorldSeed, sea_level: i32) -> Self {
        Self {
            rules,
            seed,
            sea_level,
            outline: Noise::new(seed, "pools/outline", rules.outline_cycle),
            ring: Noise::new(seed, "pools/ring", rules.ring_cycle),
            places: RefCell::default(),
            suits: RefCell::default(),
            tiles: RefCell::default(),
        }
    }

    /// The numbers of one kind of pool.
    fn rules_of(&self, kind: PoolKind) -> &'static PoolRules {
        match kind {
            PoolKind::Lake => &self.rules.lakes,
            PoolKind::Oasis => &self.rules.oases,
        }
    }

    /// The places drawn in a square, their water levels not yet known.
    fn places(&self, kind: PoolKind, square: IVec2) -> Rc<[Pool]> {
        if let Some(known) = self.places.borrow().get(&(kind, square)) {
            return Rc::clone(known);
        }
        let name = match kind {
            PoolKind::Lake => "pools/lakes",
            PoolKind::Oasis => "pools/oases",
        };
        let mut stream = self.seed.stream_at(name, square.x, square.y);
        let count = stream.next_u64() % (self.rules_of(kind).places + 1);
        let places: Rc<[Pool]> = (0..count)
            .map(|_| self.draw_place(&mut stream, kind, square))
            .collect();
        let mut kept = self.places.borrow_mut();
        if kept.len() >= MOST_KEPT {
            kept.clear();
            self.suits.borrow_mut().clear();
        }
        kept.insert((kind, square), Rc::clone(&places));
        places
    }

    /// The pool at a place, if the land there suits it.
    fn suited(
        &self,
        key: (Square, usize),
        place: Pool,
        ground: &dyn Fn(IVec2) -> Ground,
    ) -> Option<Pool> {
        if let Some(&known) = self.suits.borrow().get(&key) {
            return known;
        }
        let level = match place.kind {
            PoolKind::Lake => self.lake_level(&place, ground),
            PoolKind::Oasis => self.oasis_level(&place, ground),
        };
        let pool = level
            .filter(|&level| level > self.sea_level)
            .map(|level| Pool { level, ..place });
        self.suits.borrow_mut().insert(key, pool);
        pool
    }

    /// The pools with their middle within `reach` blocks, beyond their own
    /// size, of the box of places from `low` to `high`.
    pub fn within(
        &self,
        kind: PoolKind,
        (low, high): (DVec2, DVec2),
        reach: f64,
        ground: &dyn Fn(IVec2) -> Ground,
    ) -> Vec<Pool> {
        self.places_within(kind, (low, high), reach)
            .into_iter()
            .filter_map(|(key, place)| {
                let pool = self.suited(key, place, ground)?;
                let at = (pool.middle, pool.middle);
                let gives_way = self
                    .places_within(kind, at, pool.radius + self.rules.apart)
                    .into_iter()
                    .any(|(key, other)| {
                        other.order < pool.order && self.suited(key, other, ground).is_some()
                    });
                (!gives_way).then_some(pool)
            })
            .collect()
    }

    /// The places drawn within `reach` blocks, beyond their own size, of a
    /// box, each with its square and its number in it.
    fn places_within(
        &self,
        kind: PoolKind,
        (low, high): (DVec2, DVec2),
        reach: f64,
    ) -> Vec<((Square, usize), Pool)> {
        let rules = self.rules_of(kind);
        let (side, radius) = (rules.square, rules.radius.1);
        let square = |at: DVec2| (at / f64::from(side)).floor().as_ivec2();
        let first = square(low - reach - radius);
        let last = square(high + reach + radius);
        let mut found = Vec::new();
        for z in first.y..=last.y {
            for x in first.x..=last.x {
                let square = IVec2::new(x, z);
                for (index, &place) in self.places(kind, square).iter().enumerate() {
                    let away = place.middle.distance(place.middle.clamp(low, high));
                    if away < place.radius + reach {
                        found.push((((kind, square), index), place));
                    }
                }
            }
        }
        found
    }

    /// The pools that shape the columns of a tile.
    fn tile(&self, tile: IVec2, ground: &dyn Fn(IVec2) -> Ground) -> Rc<[Pool]> {
        if let Some(known) = self.tiles.borrow().get(&tile) {
            return Rc::clone(known);
        }
        let low = tile.as_dvec2() * f64::from(TILE);
        let high = low + f64::from(TILE);
        let reach = self.rules.bend_most;
        let mut near = self.within(PoolKind::Lake, (low, high), reach, ground);
        near.extend(self.within(PoolKind::Oasis, (low, high), reach, ground));
        let near: Rc<[Pool]> = near.into();
        let mut tiles = self.tiles.borrow_mut();
        if tiles.len() >= MOST_KEPT {
            tiles.clear();
        }
        tiles.insert(tile, Rc::clone(&near));
        near
    }

    /// The land of a column with its pools, from the land without them:
    /// `own` for the column itself, `ground` for any other. `ground` must
    /// always give the same answer for the same column.
    pub fn shape(&self, column: IVec2, own: Ground, ground: &dyn Fn(IVec2) -> Ground) -> Shaped {
        let rules = self.rules;
        let pools = self.tile(column.div_euclid(IVec2::splat(TILE)), ground);
        let mut shaped = Shaped {
            height: own.height,
            at: None,
        };
        if pools.is_empty() {
            return shaped;
        }
        // Each pool pulls the land to its own level, all of the way at its
        // shore and ever less away from it, and none at the shore of another
        // pool or of a river.
        let edges: Vec<(Pool, f64, f64)> = pools
            .iter()
            .map(|&pool| {
                let edge = self.edge(&pool, column);
                let level = f64::from(pool.level);
                let rise = (rules.bend_least + rules.bend_each * (own.height - level).abs())
                    .min(rules.bend_most);
                (pool, edge, smooth(((edge - 1.0) / rise).clamp(0.0, 1.0)))
            })
            .collect();
        let river = smooth(((own.from_river - 2.0) / rules.from_river).clamp(0.0, 1.0));
        let mut free: f64 = edges.iter().map(|(_, _, own)| own).product();
        let mut height = own.height * free;
        for (i, (pool, _, share)) in edges.iter().enumerate() {
            let others: f64 = edges
                .iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .map(|(_, (_, _, other))| other)
                .product();
            let pull = (1.0 - share) * others;
            height += (f64::from(pool.level) + rules.above_water) * pull;
            free += pull;
        }
        if free > 0.0 {
            shaped.height += (height / free - own.height) * river;
        }
        for (pool, edge, _) in edges {
            let level = f64::from(pool.level);
            if edge < 0.0 {
                let depth = (1.0 - edge / rules.deeper_every).min(pool.depth.floor());
                shaped.height = level - depth.floor();
                shaped.at = Some((pool, Part::Water));
            } else if edge < rules.shore {
                shaped.height = shaped.height.max(level);
                shaped.at = Some((pool, Part::Shore));
            } else if pool.kind == PoolKind::Oasis && edge < rules.ring.1 {
                shaped.at = Some((pool, Part::Ring));
            } else {
                continue;
            }
            break;
        }
        if let Some((pool, Part::Shore | Part::Ring)) = shaped.at
            && pool.kind == PoolKind::Oasis
        {
            // The ring is ragged at its edge.
            let share = (0.5 + 0.5 * self.ring.at(column)).clamp(0.0, 1.0);
            let wide = rules.ring.0 + (rules.ring.1 - rules.ring.0) * share;
            if self.edge(&pool, column) >= wide {
                shaped.at = None;
            }
        }
        shaped
    }

    /// Whether the shore of a lake is sand at a column.
    pub fn sandy(&self, column: IVec2) -> bool {
        self.outline.at(column) > self.rules.sandy_above
    }

    /// Draws one place of a square: where a pool lies and its shape.
    fn draw_place(&self, stream: &mut SeedStream, kind: PoolKind, square: IVec2) -> Pool {
        let rules = self.rules_of(kind);
        let (side, radius) = (rules.square, rules.radius);
        // Small pools are more common than large ones.
        let share = draw(stream, (0.0, 1.0));
        let radius = radius.0 + (radius.1 - radius.0) * share * share.sqrt();
        let depth = match kind {
            PoolKind::Lake => {
                (rules.depth.0 + radius / self.rules.lake_deeper_every).min(rules.depth.1)
            }
            PoolKind::Oasis => draw(stream, rules.depth),
        };
        let unit = (0.0, 1.0);
        let offset = DVec2::new(draw(stream, unit), draw(stream, unit));
        let (x, z) = heading(stream.next_u64() % 16);
        Pool {
            kind,
            middle: (square.as_dvec2() + offset) * f64::from(side),
            radius,
            along: DVec2::new(x, z),
            stretch: draw(stream, (1.0, rules.stretch)),
            level: 0,
            depth,
            order: stream.next_u64(),
        }
    }

    /// The level of the water of a lake at a place, if one can lie there: in a
    /// hollow or on level land, not on a hilltop and not on a steep slope. A
    /// small lake high up may lean against a slope.
    fn lake_level(&self, place: &Pool, ground: &dyn Fn(IVec2) -> Ground) -> Option<i32> {
        let middle = ground(column_at(place.middle));
        if !middle.inland || !middle.cool {
            return None;
        }
        let (mut low, mut high, mut sum) = (f64::INFINITY, f64::NEG_INFINITY, 0.0);
        for at in place.around(place.radius) {
            let shore = ground(at);
            if !shore.inland || !shore.cool || shore.from_river < self.rules.from_river {
                return None;
            }
            low = low.min(shore.height);
            high = high.max(shore.height);
            sum += shore.height;
        }
        let rules = self.rules;
        let slope = if low > rules.lake_high {
            rules.lake_slope_high
        } else {
            rules.lake_slope
        };
        let steepest = rules.lakes.uneven + place.radius * slope;
        let suits = high - low <= steepest && middle.height <= sum / 16.0;
        suits.then_some(low.floor() as i32)
    }

    /// The level of the water of an oasis at a place, if one can lie there: on
    /// level ground, with desert all around.
    fn oasis_level(&self, place: &Pool, ground: &dyn Fn(IVec2) -> Ground) -> Option<i32> {
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut around = place
            .around(place.radius + self.rules.ring.1 + self.rules.shore)
            .chain(place.around(place.radius))
            .map(ground);
        let suits = around.all(|at| {
            low = low.min(at.height);
            high = high.max(at.height);
            at.inland && at.desert && at.from_river >= self.rules.from_river
        });
        (suits && high - low <= self.rules.oases.uneven).then_some(low.floor() as i32)
    }

    /// The blocks from a column to the water of `pool`: negative in the water.
    fn edge(&self, pool: &Pool, column: IVec2) -> f64 {
        let away = column.as_dvec2() + 0.5 - pool.middle;
        let along = away.dot(pool.along);
        let across = away.perp_dot(pool.along) * pool.stretch;
        let away = DVec2::new(along, across).length();
        let share = self.rules.outline_share;
        away - pool.radius * ((1.0 - share) + share * self.outline.broad(column, 2))
    }
}

impl Pool {
    /// Sixteen columns around the pool, `radius` blocks along it and as much
    /// less across it as the pool is narrower.
    fn around(&self, radius: f64) -> impl Iterator<Item = IVec2> + use<> {
        let pool = *self;
        (0..16).map(move |i| {
            let (x, z) = heading(i);
            let across = DVec2::new(-pool.along.y, pool.along.x);
            column_at(pool.middle + (pool.along * x + across * (z / pool.stretch)) * radius)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};

    use bevy::math::{IVec2, IVec3};

    use crate::blocks::def::GRASS_BLOCK_ID;
    use crate::worldgen::biome::Biome;
    use crate::worldgen::generate::generate_blocks;
    use crate::worldgen::seed::WorldSeed;
    use crate::worldgen::terrain::{Column, Cover, Terrain};

    // game-mechanics/BLOCKS.md, Ids.
    const DIRT_ID: &str = "wanderlands:block:dirt";

    /// Half the side of the area looked at in each world, in blocks.
    const HALF: i32 = 1024;

    const NEXT_TO: [IVec2; 4] = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y];

    /// Water standing at a level of its own, column by column, each pool
    /// alone: found by looking at the land every `step` blocks.
    fn pools(terrain: &Terrain, step: usize) -> Vec<HashMap<IVec2, Column>> {
        let mut seen = HashSet::new();
        let mut pools = Vec::new();
        for x in (-HALF..HALF).step_by(step) {
            for z in (-HALF..HALF).step_by(step) {
                let mut pool = HashMap::new();
                let mut next = vec![IVec2::new(x, z)];
                while let Some(at) = next.pop() {
                    let land = terrain.column(at);
                    if land.cover == Cover::LakeBed && seen.insert(at) {
                        pool.insert(at, land);
                        next.extend(NEXT_TO.map(|side| at + side));
                    }
                }
                if !pool.is_empty() {
                    pools.push(pool);
                }
            }
        }
        pools
    }

    fn width(pool: &HashMap<IVec2, Column>) -> i32 {
        let min = pool.keys().copied().reduce(IVec2::min).unwrap_or_default();
        let max = pool.keys().copied().reduce(IVec2::max).unwrap_or_default();
        (max - min).max_element() + 1
    }

    // specification/WORLD.md, Terrain: the water of a lake lies level with
    // its lowest shore: the ground beside the water is nowhere lower than it,
    // and somewhere level with it. The water has one level.
    #[test]
    fn a_lake_lies_level_with_its_lowest_shore() {
        let terrain = Terrain::new(WorldSeed::chosen(1));
        let pools = pools(&terrain, 24);
        assert!(pools.len() > 20, "enough pools: {}", pools.len());
        for pool in pools {
            let levels: HashSet<i32> = pool.values().map(|land| land.water_level).collect();
            assert_eq!(levels.len(), 1, "one level");
            let shore = pool
                .keys()
                .flat_map(|&at| NEXT_TO.map(|side| at + side))
                .filter(|at| !pool.contains_key(at))
                .map(|at| terrain.column(at).surface)
                .min();
            assert_eq!(shore, levels.into_iter().next(), "{:?}", pool.keys().next());
        }
    }

    // specification/WORLD.md, Terrain: lakes have varied sizes, mountains
    // hold some high up, and none lie in deserts but the pools of oases.
    #[test]
    fn lakes_vary_in_size_lie_high_up_too_and_leave_the_desert_dry() {
        let (mut small, mut large, mut high) = (0, 0, 0);
        for seed in 1..=3 {
            let terrain = Terrain::new(WorldSeed::chosen(seed));
            for pool in pools(&terrain, 24) {
                let width = width(&pool);
                let desert = pool.values().any(|land| land.biome == Biome::Desert);
                if desert {
                    // game-mechanics/BIOMES.md, Oases: 6 to 16 blocks.
                    assert!(width <= 16, "{width} wide in the desert");
                    continue;
                }
                // game-mechanics/WORLD.md, Lakes: at most 96 blocks wide.
                assert!(width <= 96, "{width}");
                small += i32::from(width < 24);
                large += i32::from(width > 48);
                high += i32::from(
                    pool.values()
                        .any(|land| land.biome == Biome::Mountains && land.water_level >= 90),
                );
            }
        }
        assert!(small > 5, "{small} small lakes");
        assert!(large > 5, "{large} large lakes");
        assert!(high > 0, "a lake high in the mountains");
    }

    // specification/BIOMES.md, Desert: an oasis is a small pool ringed by
    // grass blocks with grass on some of them, and has no trees.
    // game-mechanics/BIOMES.md, Oases: the pool is 1 to 3 blocks deep and
    // the ring 3 to 8 blocks wide.
    #[test]
    fn an_oasis_is_a_shallow_pool_in_a_ring_of_grass() {
        let mut oases = 0;
        for seed in [WorldSeed::chosen(1)] {
            let terrain = Terrain::new(seed);
            for pool in pools(&terrain, 5) {
                if pool.values().any(|land| land.biome != Biome::Desert) {
                    continue;
                }
                oases += 1;
                let depth = |land: &Column| land.water_level - land.surface;
                assert!(pool.values().all(|land| (1..=3).contains(&depth(land))));
                let around: HashSet<IVec2> = pool
                    .keys()
                    .flat_map(|&at| {
                        (-10..=10).flat_map(move |x| (-10..=10).map(move |z| at + IVec2::new(x, z)))
                    })
                    .filter(|at| !pool.contains_key(at))
                    .collect();
                let columns: Vec<IVec2> = around.iter().copied().collect();
                let mut blocks = HashMap::new();
                generate_blocks(seed, &columns, 0, |pos, block| {
                    blocks.insert(pos, block);
                });
                let (mut ring, mut grass) = (0, 0);
                for at in columns {
                    let level = terrain.column(at).surface;
                    let id = |y: i32| blocks.get(&IVec3::new(at.x, y, at.y)).map(|b| b.id);
                    let away = pool
                        .keys()
                        .map(|&water| (at - water).as_vec2().length())
                        .fold(f32::INFINITY, f32::min);
                    let green = id(level) == Some(GRASS_BLOCK_ID);
                    if away <= 2.0 {
                        assert!(green, "{at}: {:?} by the water", id(level));
                        assert_eq!(id(level - 1), Some(DIRT_ID), "{at}");
                    } else if away >= 10.0 && terrain.column(at).biome == Biome::Desert {
                        assert!(!green, "{at}: green beyond the ring");
                    }
                    if green {
                        ring += 1;
                        grass += i32::from(id(level + 1).is_some());
                        assert!(id(level + 2).is_none(), "{at}: a tree on the ring");
                    }
                }
                // A quarter of the places on the ring.
                assert!((ring / 8..=ring / 2).contains(&grass), "{grass} of {ring}");
            }
        }
        assert!(oases > 3, "enough oases: {oases}");
    }
}

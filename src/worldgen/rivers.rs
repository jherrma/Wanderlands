//! The rivers of a world: where they run, how wide they are and where they
//! end (`specification/WORLD.md`, Terrain; `game-mechanics/WORLD.md`,
//! Rivers).
//!
//! The land is split into squares with one point in each. From every point
//! the water runs to the lowest of the eight points around it, as long as
//! that one lies lower, so every course goes down and ends: in the sea, or
//! at a point with no lower one around it, which holds a lake. No course can
//! come back to where it was, so no river closes into a ring, and two courses
//! that meet run on as one. Points with only a short course above them carry
//! no river, so rivers lie some hundred blocks apart; below the first point
//! that carries one, every point does, so no river breaks off.
//!
//! A river is drawn as a curve through the middles of the lines between its
//! points, on a map that is bent a little here and there, so it winds. It
//! grows wider with the length of the course above it.
//!
//! Everything about a point follows from the seed and the points around it,
//! so every chunk works out the same rivers.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use bevy::math::{DVec2, IVec2};

use super::noise::Noise;
use super::seed::WorldSeed;
use super::tuning::Tuning;

/// The side of the squares that hold one point each, in blocks. Default
/// chosen: it gives about one river every 500 blocks
/// (`game-mechanics/WORLD.md`, Noise scales: Weirdness).
const SQUARE: u32 = 192;
/// How far a point lies from the middle of its square at most, as a share of
/// the square's side. Default chosen.
const POINT_SPREAD: f64 = 0.3;
/// A point carries a river when the longest course above it has at least
/// this many points. Default chosen.
const RIVER_FROM: u32 = 1;
/// ... and the river is at its widest from this many points on. Default
/// chosen.
const WIDEST_FROM: u32 = 4;
/// Half the width of a river's water where it starts and where it is widest,
/// in blocks: 8 to 16 blocks of water (`game-mechanics/WORLD.md`, Rivers).
const HALF_WIDTH: (f64, f64) = (4.5, 8.0);
/// Half the width of the spring a river starts from, and the share of the
/// river's first stretch over which it widens. Defaults chosen.
const SPRING_HALF_WIDTH: f64 = 2.0;
const SPRING_SHARE: f64 = 0.4;
/// The radius of the lake at a river's end, in blocks
/// (`game-mechanics/WORLD.md`, Lakes: 16 to 96 blocks wide).
const END_LAKE_RADIUS: (u64, u64) = (14, 40);
/// How far the map is bent, in blocks, and the blocks per cycle of the bends.
/// Defaults chosen: strong enough to wind, too weak to fold the map.
const BEND: f64 = 40.0;
const BEND_CYCLE: u32 = 384;
const BEND_DETAIL: u32 = 2;
/// The small bends on top of the wide ones.
const SMALL_BEND: f64 = 9.0;
const SMALL_BEND_CYCLE: u32 = 128;
/// Into how many straight pieces a curve is cut.
const PIECES: u32 = 10;
/// How far from a river's edge its place is still asked for, in blocks.
pub const REACH: f64 = 200.0;
/// The side of the tiles for which the pieces nearby are kept, in blocks.
const TILE: i32 = 64;

/// What the rivers ask of the land at a place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lie {
    /// How high the place lies on the broad run of the land: water runs
    /// towards lower values.
    pub height: f64,
    /// Whether the place is sea.
    pub sea: bool,
    /// Whether a lake may lie there.
    pub lake: bool,
}

/// How a place lies to the nearest river.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Near {
    /// The blocks from the water's edge: negative in the water.
    pub edge: f64,
    /// From 0 in the middle of the river to 1 at the water's edge.
    pub across: f64,
    /// Half the width of the river there.
    pub half_width: f64,
}

impl Near {
    /// A place with no river near it.
    const FAR: Near = Near {
        edge: f64::INFINITY,
        across: f64::INFINITY,
        half_width: 0.0,
    };

    /// Whether the place is under the river's water.
    pub fn is_water(&self) -> bool {
        self.across < 1.0
    }

    fn nearer(self, other: Near) -> Near {
        if other.edge < self.edge { other } else { self }
    }
}

/// One point of the river map.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Point {
    at: DVec2,
    lie: Lie,
}

/// Where the water of a point runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Next {
    /// The point is in the sea: the course ends.
    Sea,
    /// To this square's point.
    Down(IVec2),
    /// No point around lies lower: the course ends in a lake.
    Lake,
}

/// A straight piece of a river, with half its width at both ends.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Piece {
    from: DVec2,
    to: DVec2,
    half_widths: (f64, f64),
}

impl Piece {
    /// The place on the piece closest to `at`, and half the width there.
    fn closest(&self, at: DVec2) -> (DVec2, f64) {
        let along = self.to - self.from;
        let length = along.length_squared().max(1e-9);
        let t = ((at - self.from).dot(along) / length).clamp(0.0, 1.0);
        let (start, end) = self.half_widths;
        (self.from + along * t, start + (end - start) * t)
    }
}

/// What lies near a tile of the map: pieces of rivers and lakes at their
/// ends, each lake as its middle and radius.
#[derive(Debug, Default)]
struct Tile {
    pieces: Vec<Piece>,
    lakes: Vec<(DVec2, f64)>,
}

/// The rivers of one world. What was worked out is kept, so places close
/// together are cheap to ask for one after another.
#[derive(Debug)]
pub struct Rivers {
    seed: WorldSeed,
    square: f64,
    bend: [Noise; 2],
    small_bend: [Noise; 2],
    shore: Noise,
    points: RefCell<HashMap<IVec2, Point>>,
    next: RefCell<HashMap<IVec2, Next>>,
    above: RefCell<HashMap<(IVec2, u32), u32>>,
    ends_well: RefCell<HashMap<IVec2, bool>>,
    tiles: RefCell<HashMap<IVec2, Rc<Tile>>>,
}

/// The eight squares around one, in a fixed order.
const AROUND: [IVec2; 8] = [
    IVec2::new(-1, -1),
    IVec2::new(0, -1),
    IVec2::new(1, -1),
    IVec2::new(-1, 0),
    IVec2::new(1, 0),
    IVec2::new(-1, 1),
    IVec2::new(0, 1),
    IVec2::new(1, 1),
];

/// The most tiles kept at once, so that a look over a wide area does not
/// fill the memory.
const MOST_TILES: usize = 4096;

fn round(at: DVec2) -> IVec2 {
    IVec2::new(at.x.round() as i32, at.y.round() as i32)
}

impl Rivers {
    /// The rivers of the world with seed `seed`; the biome size of `tuning`
    /// scales how far apart they lie.
    pub fn new(seed: WorldSeed, tuning: Tuning) -> Self {
        Self {
            seed,
            square: f64::from(tuning.cycle(SQUARE)),
            bend: ["rivers/bend_x", "rivers/bend_z"]
                .map(|name| Noise::new(seed, name, tuning.cycle(BEND_CYCLE))),
            small_bend: ["rivers/small_bend_x", "rivers/small_bend_z"]
                .map(|name| Noise::new(seed, name, SMALL_BEND_CYCLE)),
            shore: Noise::new(seed, "rivers/lake_shore", 48),
            points: RefCell::default(),
            next: RefCell::default(),
            above: RefCell::default(),
            ends_well: RefCell::default(),
            tiles: RefCell::default(),
        }
    }

    /// How far the bent map is moved at a column.
    fn moved(&self, column: IVec2) -> DVec2 {
        let [x, z] = self.bend.map(|noise| noise.broad(column, BEND_DETAIL));
        let [small_x, small_z] = self.small_bend.map(|noise| noise.broad(column, 0));
        DVec2::new(x, z) * BEND + DVec2::new(small_x, small_z) * SMALL_BEND
    }

    /// The place on the bent map that belongs to a column.
    fn on_map(&self, column: IVec2) -> DVec2 {
        column.as_dvec2() + self.moved(column)
    }

    /// The column that belongs to a place on the bent map, to within a block
    /// or two.
    fn column_at(&self, place: DVec2) -> IVec2 {
        // Half of what is missing at each step, so that it settles also
        // where the map is bent most.
        let mut at = place;
        for _ in 0..16 {
            at -= (self.on_map(round(at)) - place) * 0.5;
        }
        round(at)
    }

    fn point(&self, square: IVec2, lie: &dyn Fn(IVec2) -> Lie) -> Point {
        if let Some(&known) = self.points.borrow().get(&square) {
            return known;
        }
        let mut stream = self.seed.stream_at("rivers/points", square.x, square.y);
        let mut spread = || {
            let unit = (stream.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
            0.5 + (2.0 * unit - 1.0) * POINT_SPREAD
        };
        let at = (square.as_dvec2() + DVec2::new(spread(), spread())) * self.square;
        let point = Point {
            at,
            lie: lie(self.column_at(at)),
        };
        self.points.borrow_mut().insert(square, point);
        point
    }

    fn next(&self, square: IVec2, lie: &dyn Fn(IVec2) -> Lie) -> Next {
        if let Some(&known) = self.next.borrow().get(&square) {
            return known;
        }
        let own = self.point(square, lie).lie;
        let next = if own.sea {
            Next::Sea
        } else {
            let mut lowest = (own.height, Next::Lake);
            for step in AROUND {
                let height = self.point(square + step, lie).lie.height;
                if height < lowest.0 {
                    lowest = (height, Next::Down(square + step));
                }
            }
            lowest.1
        };
        self.next.borrow_mut().insert(square, next);
        next
    }

    /// The number of points on the longest course above a point, counted up
    /// to `most`.
    fn above(&self, square: IVec2, most: u32, lie: &dyn Fn(IVec2) -> Lie) -> u32 {
        if most == 0 {
            return 0;
        }
        if let Some(&known) = self.above.borrow().get(&(square, most)) {
            return known;
        }
        let above = AROUND
            .iter()
            .map(|&step| square + step)
            .filter(|&up| self.next(up, lie) == Next::Down(square))
            .map(|up| 1 + self.above(up, most - 1, lie))
            .max()
            .unwrap_or(0);
        self.above.borrow_mut().insert((square, most), above);
        above
    }

    /// Whether the course below a point ends in the sea or where a lake may
    /// lie. The heights fall from point to point, so the course ends.
    fn ends_well(&self, square: IVec2, lie: &dyn Fn(IVec2) -> Lie) -> bool {
        let mut course = vec![square];
        let mut at = square;
        let good = loop {
            if let Some(&known) = self.ends_well.borrow().get(&at) {
                break known;
            }
            match self.next(at, lie) {
                Next::Sea => break true,
                Next::Lake => break self.point(at, lie).lie.lake,
                Next::Down(next) => {
                    course.push(next);
                    at = next;
                }
            }
        };
        let mut known = self.ends_well.borrow_mut();
        for square in course {
            known.insert(square, good);
        }
        good
    }

    /// Half the width of the river at a point, if it carries one.
    fn river(&self, square: IVec2, lie: &dyn Fn(IVec2) -> Lie) -> Option<f64> {
        let above = self.above(square, WIDEST_FROM, lie);
        if above < RIVER_FROM || !self.ends_well(square, lie) {
            return None;
        }
        let share = f64::from(above - RIVER_FROM) / f64::from(WIDEST_FROM - RIVER_FROM);
        Some(HALF_WIDTH.0 + (HALF_WIDTH.1 - HALF_WIDTH.0) * share)
    }

    /// Adds the river around a point: from the middle of the line to each
    /// point above it to the middle of the line to the point below it.
    fn draw(&self, square: IVec2, lie: &dyn Fn(IVec2) -> Lie, into: &mut Tile) {
        let Some(wide) = self.river(square, lie) else {
            return;
        };
        let point = self.point(square, lie).at;
        let end = match self.next(square, lie) {
            Next::Sea => point,
            Next::Lake => {
                let mut stream = self.seed.stream_at("rivers/end_lakes", square.x, square.y);
                let (least, most) = END_LAKE_RADIUS;
                let radius = (least + stream.next_u64() % (most - least + 1)) as f64;
                into.lakes.push((point, radius));
                point
            }
            Next::Down(next) => point.midpoint(self.point(next, lie).at),
        };
        // The points above that carry a river, the one with the longest
        // course first: its river runs on in a curve, and the others join it
        // where they come closest to it, so no land is cut off between them.
        let mut above: Vec<(u32, IVec2, f64)> = AROUND
            .iter()
            .map(|&step| square + step)
            .filter(|&up| self.next(up, lie) == Next::Down(square))
            .filter_map(|up| {
                let narrow = self.river(up, lie)?;
                Some((self.above(up, WIDEST_FROM, lie), up, narrow))
            })
            .collect();
        above.sort_by_key(|&(long, up, _)| (std::cmp::Reverse(long), up.x, up.y));
        let mut above = above.into_iter();
        let first = into.pieces.len();
        let Some((_, up, narrow)) = above.next() else {
            let widened = point.lerp(end, SPRING_SHARE);
            into.pieces.push(Piece {
                from: point,
                to: widened,
                half_widths: (SPRING_HALF_WIDTH, wide),
            });
            into.pieces.push(Piece {
                from: widened,
                to: end,
                half_widths: (wide, wide),
            });
            return;
        };
        let start = self.point(up, lie).at.midpoint(point);
        let on_curve = |t: f64| start.lerp(point, t).lerp(point.lerp(end, t), t);
        for piece in 0..PIECES {
            let [t0, t1] = [piece, piece + 1].map(|i| f64::from(i) / f64::from(PIECES));
            into.pieces.push(Piece {
                from: on_curve(t0),
                to: on_curve(t1),
                half_widths: (narrow + (wide - narrow) * t0, narrow + (wide - narrow) * t1),
            });
        }
        let last = into.pieces.len();
        for (_, up, narrow) in above {
            let start = self.point(up, lie).at.midpoint(point);
            let joins = into.pieces[first..last]
                .iter()
                .map(|piece| piece.closest(start).0)
                .min_by(|a, b| a.distance(start).total_cmp(&b.distance(start)))
                .unwrap_or(point);
            into.pieces.push(Piece {
                from: start,
                to: joins,
                half_widths: (narrow, narrow),
            });
        }
    }

    /// The rivers within [`REACH`] of a tile of the map.
    fn tile(&self, tile: IVec2, lie: &dyn Fn(IVec2) -> Lie) -> Rc<Tile> {
        if let Some(known) = self.tiles.borrow().get(&tile) {
            return Rc::clone(known);
        }
        let low = tile.as_dvec2() * f64::from(TILE);
        let high = low + f64::from(TILE);
        // A river around a point stays within the squares around the point's.
        let square = |at: DVec2| (at / self.square).floor().as_ivec2();
        let first = square(low - REACH) - 1;
        let last = square(high + REACH) + 1;
        let mut all = Tile::default();
        for z in first.y..=last.y {
            for x in first.x..=last.x {
                self.draw(IVec2::new(x, z), lie, &mut all);
            }
        }
        let close = |a: DVec2, b: DVec2, wide: f64| {
            let reach = REACH + wide;
            a.max(b).cmpge(low - reach).all() && a.min(b).cmple(high + reach).all()
        };
        all.pieces.retain(|p| close(p.from, p.to, HALF_WIDTH.1));
        all.lakes.retain(|&(at, radius)| close(at, at, radius));
        let made = Rc::new(all);
        let mut tiles = self.tiles.borrow_mut();
        if tiles.len() >= MOST_TILES {
            tiles.clear();
        }
        tiles.insert(tile, Rc::clone(&made));
        made
    }

    /// How a column lies to the nearest river or lake at a river's end,
    /// within [`REACH`]. `lie` tells the lie of the land and must always give
    /// the same answer for the same column.
    pub fn near(&self, column: IVec2, lie: &dyn Fn(IVec2) -> Lie) -> Near {
        let at = self.on_map(column);
        let tile = self.tile((at / f64::from(TILE)).floor().as_ivec2(), lie);
        let mut near = Near::FAR;
        for piece in &tile.pieces {
            let (closest, half_width) = piece.closest(at);
            let away = at.distance(closest);
            near = near.nearer(Near {
                edge: away - half_width,
                across: away / half_width,
                half_width,
            });
        }
        for &(middle, radius) in &tile.lakes {
            let away = at.distance(middle);
            if away > radius + REACH {
                continue;
            }
            // The shore runs in and out by a quarter of the radius.
            let radius = radius * (0.85 + 0.25 * self.shore.at(column));
            near = near.nearer(Near {
                edge: away - radius,
                across: away / radius,
                half_width: radius,
            });
        }
        near
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worldgen::terrain::Terrain;

    /// The squares around the origin the tests look at.
    fn squares() -> impl Iterator<Item = IVec2> {
        (-10..10).flat_map(|x| (-10..10).map(move |z| IVec2::new(x, z)))
    }

    // specification/WORLD.md, Terrain: a river leads to the sea or to a lake
    // and does not break into puddles; its width changes gradually. So below
    // every point of a river the river runs on, no narrower and not suddenly
    // wider, down to the sea or a lake, and no point comes twice.
    #[test]
    fn every_river_runs_on_to_the_sea_or_a_lake() {
        let mut ends = [0, 0];
        for seed in 1..=4 {
            let terrain = Terrain::new(WorldSeed::chosen(seed));
            let (rivers, lie) = terrain.rivers();
            for start in squares() {
                let mut at = start;
                let Some(mut wide) = rivers.river(at, &lie) else {
                    continue;
                };
                let mut passed = vec![at];
                loop {
                    match rivers.next(at, &lie) {
                        Next::Sea => {
                            ends[0] += 1;
                            break;
                        }
                        Next::Lake => {
                            assert!(rivers.point(at, &lie).lie.lake, "a lake at {at}");
                            ends[1] += 1;
                            break;
                        }
                        Next::Down(next) => at = next,
                    }
                    assert!(!passed.contains(&at), "seed {seed}: a ring at {at}");
                    passed.push(at);
                    let below = rivers.river(at, &lie).unwrap_or(0.0);
                    assert!(below >= wide, "seed {seed}: {at} is narrower or dry");
                    assert!(below <= wide * 2.0, "seed {seed}: {at} is suddenly wide");
                    wide = below;
                }
            }
        }
        assert!(ends[0] > 0 && ends[1] > 0, "sea and lake ends: {ends:?}");
    }

    // specification/WORLD.md, Terrain: water fills the rivers along their
    // whole course.
    #[test]
    fn a_river_is_under_water_along_its_course() {
        let mut seen = 0;
        for seed in 1..=2 {
            let terrain = Terrain::new(WorldSeed::chosen(seed));
            let (rivers, lie) = terrain.rivers();
            let mut all = Tile::default();
            for square in squares() {
                rivers.draw(square, &lie, &mut all);
            }
            for piece in all.pieces.iter().step_by(3) {
                let column = rivers.column_at(piece.from.midpoint(piece.to));
                let land = terrain.column(column);
                assert!(
                    land.surface < land.sea_level,
                    "seed {seed}: {column} is dry"
                );
                seen += 1;
            }
        }
        assert!(seen > 0, "some rivers near the origin");
    }
}

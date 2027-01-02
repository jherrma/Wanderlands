//! Caves and ravines, carved out of the land after it has been shaped
//! (`specification/WORLD.md`, Caves, Ravines; `game-mechanics/WORLD.md`,
//! Caves and ravines, Reference heights).
//!
//! Four kinds of open space are carved:
//!
//! - Carved tunnels: a winding tunnel that starts in one chunk in 256 and
//!   runs 85 to 112 blocks, across several chunks; one in four widens into a
//!   main room at its start.
//! - Ravines: a long, deep, narrow cut that starts in one chunk in 256 and
//!   runs 85 to 127 blocks.
//! - Large open caverns, where one three-dimensional noise value is high.
//! - Long thin winding caves, where two three-dimensional noise values are
//!   both near zero.
//!
//! Whether a place is carved is a pure function of the seed and the place:
//! a tunnel or ravine is worked out from the seed and the chunk it starts in,
//! and every chunk within its reach works it out the same way. So a cave
//! that crosses a chunk border is the same from both chunks, and the order in
//! which chunks are made changes nothing.
//!
//! All of these keep a roof under the surface and under water, so none breaks
//! the ground by chance. The surface is opened on purpose, in two ways, away
//! from water:
//!
//! - A mouth: a sloping, winding tunnel that starts at the surface and leads down
//!   into a cave large enough to walk around in. Where there is no such cave
//!   there is no mouth.
//! - A ravine whose middle comes close to the surface is cut open there from
//!   its floor up to the sky.
//!
//! Air that a cave leaves at level 10 and below is lava. Level 0, the
//! bedrock floor, is never carved.
//!
//! The paths use only additions and multiplications of `f64` and fixed
//! directions from a table, never sine or cosine, so they are the same on
//! every target.
//!
//! The numbers are in `data/scripts/core/caves.lua` ([`CaveRules`]).

use std::collections::{HashMap, HashSet};
use std::f64::consts::FRAC_1_SQRT_2;
use std::rc::Rc;

use bevy::math::{IVec2, IVec3};

use crate::blocks::breaking::LAVA_ID;
use crate::blocks::kinds::air::AIR_ID;

use crate::scripting::world_rules::caves::{Bends, CaveRules, RavineRules, TunnelRules, Winding};

use super::noise::Noise3;
use super::seed::{SeedStream, WorldSeed};
use super::terrain::Terrain;
use super::tuning::{AS_SPEC, Tuning};

/// The width of a chunk in blocks (`game-mechanics/WORLD.md`, Chunks).
const CHUNK: i32 = 16;

/// How far a tunnel or ravine can reach from the chunk it starts in, in
/// chunks: its greatest length and width, rounded up.
const REACH_CHUNKS: i32 = 10;
/// The most blocks its length and half its width may be together, a little less
/// than that.
pub const MOST_PATH: i32 = REACH_CHUNKS * CHUNK - 4;
/// The highest level at which anything may be carved: the highest land.
pub const MOST_LEVEL: i32 = 192;

/// The most steps a tunnel or a mouth goes on for before it turns by a sixteenth.
/// With more, stretches of it would be straight for too long
/// (`game-mechanics/WORLD.md`, Caves and ravines).
pub const MOST_STEPS_A_TURN: i32 = 12;
/// The most sixteenths of a full turn in one bend.
pub const MOST_TURNS: i32 = 16;

/// The ravine's surroundings are looked at every so many steps.
const RAVINE_LOOK: usize = 4;

/// The columns around one whose surface its roof is measured from too, so
/// that no cave opens at the side of a slope or a river bed.
const ROOF_OVER: [IVec2; 13] = [
    IVec2::new(0, 0),
    IVec2::new(1, 0),
    IVec2::new(-1, 0),
    IVec2::new(0, 1),
    IVec2::new(0, -1),
    IVec2::new(1, 1),
    IVec2::new(-1, 1),
    IVec2::new(1, -1),
    IVec2::new(-1, -1),
    IVec2::new(2, 0),
    IVec2::new(-2, 0),
    IVec2::new(0, 2),
    IVec2::new(0, -2),
];

/// How much farther than its most steps a mouth is looked for, for its width.
const MOUTH_MARGIN: i32 = 4;

/// The most chunks, squares and lattice columns kept at once, each.
const MOST_KEPT: usize = 4096;

/// The noise is worked out at every fourth block and blended in between,
/// which gives the same value whichever chunk asks, at a fraction of the
/// work.
const LATTICE: i32 = 4;
/// The lattice reaches up to this level, above the highest land.
const LATTICE_TOP: i32 = 196;

/// The 16 directions a tunnel or ravine can head in, a sixteenth of a turn
/// apart, as (x, z) steps of one block.
pub fn heading(index: u64) -> (f64, f64) {
    const QUARTER: [(f64, f64); 4] = [
        (1.0, 0.0),
        (0.923_879_532_511_286_7, 0.382_683_432_365_089_8),
        (FRAC_1_SQRT_2, FRAC_1_SQRT_2),
        (0.382_683_432_365_089_8, 0.923_879_532_511_286_7),
    ];
    let (mut x, mut z) = QUARTER[(index % 4) as usize];
    for _ in 0..(index / 4) % 4 {
        (x, z) = (-z, x);
    }
    (x, z)
}

/// A whole number from `range.0` to `range.1`, both included.
pub(super) fn draw_in(stream: &mut SeedStream, range: (u64, u64)) -> u64 {
    range.0 + stream.next_u64() % (range.1 - range.0 + 1)
}

/// One carved ellipsoid: a centre, a radius across and a radius up.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Blob {
    centre: [f64; 3],
    across: f64,
    up: f64,
    over: Over,
}

/// What lies over a blob.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Over {
    /// The usual roof: whatever would come closer to the surface is left.
    Roof,
    /// A thin roof of so many blocks, for the tunnel of a mouth just behind its
    /// entrance.
    ThinRoof(i32),
    /// The sky: everything up to the surface is carved.
    Sky,
}

impl Blob {
    /// The levels of the column (x, z) that lie inside, measured at the
    /// middle of each block, for a column whose surface lies at `surface`
    /// and whose caves stay at or below `roof`: from the first to the last.
    fn levels(&self, column: IVec2, surface: i32, roof: i32) -> Option<(i32, i32)> {
        let dx = (f64::from(column.x) + 0.5 - self.centre[0]) / self.across;
        let dz = (f64::from(column.y) + 0.5 - self.centre[2]) / self.across;
        let inside = 1.0 - dx * dx - dz * dz;
        if inside < 0.0 {
            return None;
        }
        let high = self.up * inside.sqrt();
        let first = (self.centre[1] - high - 0.5).ceil() as i32;
        let last = (self.centre[1] + high - 0.5).floor() as i32;
        let last = match self.over {
            Over::Roof => last.min(roof),
            Over::ThinRoof(blocks) => last.min(surface - blocks),
            Over::Sky => surface,
        };
        (first <= last).then_some((first, last))
    }

    /// Whether the blob reaches the column (x, z) at all.
    fn reaches_column(&self, column: IVec2) -> bool {
        let dx = (f64::from(column.x) + 0.5 - self.centre[0]).abs();
        let dz = (f64::from(column.y) + 0.5 - self.centre[2]).abs();
        dx <= self.across && dz <= self.across
    }

    /// Whether the blob reaches the box of columns from `min` to `max`.
    fn reaches_box(&self, min: IVec2, max: IVec2) -> bool {
        let r = self.across + 1.0;
        self.centre[0] + r >= f64::from(min.x)
            && self.centre[0] - r <= f64::from(max.x) + 1.0
            && self.centre[2] + r >= f64::from(min.y)
            && self.centre[2] - r <= f64::from(max.y) + 1.0
    }
}

/// A thinner end: 0 at the ends of a path and 1 at its middle, in straight
/// lines.
fn taper(step: u64, length: u64) -> f64 {
    let t = step as f64 / length.max(1) as f64;
    1.0 - (2.0 * t - 1.0).abs()
}

/// Whether a tunnel or ravine starts, for one draw: one chunk in `one_in`,
/// times `quarters` quarters. The spec's share is exactly a draw that is a
/// multiple of `one_in`.
fn starts(draw: u64, one_in: u64, quarters: u32) -> bool {
    if quarters == AS_SPEC {
        return draw.is_multiple_of(one_in);
    }
    u128::from(draw % one_in) * u128::from(AS_SPEC) < u128::from(quarters)
}

/// The blobs of the tunnel that starts in `chunk`, if one does. The middle of
/// its path stays between the levels `within`.
fn tunnel(
    (rules, within): (&TunnelRules, (f64, f64)),
    seed: WorldSeed,
    chunk: IVec2,
    quarters: u32,
) -> Vec<Blob> {
    let mut stream = seed.stream_at("caves/tunnel", chunk.x, chunk.y);
    if !starts(stream.next_u64(), rules.one_in_chunks, quarters) {
        return Vec::new();
    }
    let x = f64::from(chunk.x) * f64::from(CHUNK) + (stream.next_u64() % 16) as f64 + 0.5;
    let z = f64::from(chunk.y) * f64::from(CHUNK) + (stream.next_u64() % 16) as f64 + 0.5;
    let levels = if !stream.next_u64().is_multiple_of(rules.other_one_in) {
        rules.levels
    } else {
        rules.other_levels
    };
    let y = draw_in(&mut stream, levels) as f64 + 0.5;
    let length = draw_in(&mut stream, rules.length);
    let half_width = if stream.next_u64().is_multiple_of(rules.wide_one_in) {
        draw_in(&mut stream, rules.wide_half_width)
    } else {
        draw_in(&mut stream, rules.half_width)
    } as f64;
    let quarters_high = draw_in(&mut stream, rules.height_quarters) as f64;
    let half_height = (half_width * quarters_high / 4.0).clamp(1.0, rules.most_half_height);
    let mut blobs = Vec::with_capacity(length as usize + 1);
    if stream.next_u64().is_multiple_of(rules.room_one_in) {
        let across = draw_in(&mut stream, rules.room_across) as f64 / 2.0;
        let high = draw_in(&mut stream, rules.room_high) as f64 / 2.0;
        blobs.push(Blob {
            centre: [x, y, z],
            across,
            up: high,
            over: Over::Roof,
        });
    }
    let widest = rules.half_width.1.max(rules.wide_half_width.1) as f64;
    let mut winder = Winder::new(&rules.bends, half_width, &mut stream);
    let mut rises = stream.next_u64().is_multiple_of(2);
    let mut grows = [(); 2].map(|()| stream.next_u64().is_multiple_of(2));
    let (mut slope, mut swell, mut to, mut left) = (0.0, [1.0; 2], [1.0; 2], 0);
    let mut at = [x, y, z];
    for step in 0..=length {
        if left == 0 {
            left = draw_in(&mut stream, rules.changes_after);
            // It turns back where the levels it may reach end.
            rises = (!rises || at[1] <= within.0) && at[1] < within.1;
            let steep = draw_in(&mut stream, (1, rules.steepest)) as f64 * 0.125;
            slope = if rises { steep } else { -steep };
            grows = grows.map(|grows| !grows);
            let (least, most) = rules.swells;
            to = grows.map(|grows| {
                let sizes = if grows { (1.0, most) } else { (least, 1.0) };
                share_in(&mut stream, sizes)
            });
        }
        for (swell, to) in swell.iter_mut().zip(to) {
            *swell += (to - *swell) / left as f64;
        }
        left -= 1;
        let shape = rules.ends + (1.0 - rules.ends) * taper(step, length);
        blobs.push(Blob {
            centre: at,
            across: ((half_width * shape).max(1.0) * swell[0]).clamp(1.0, widest),
            up: ((half_height * shape).max(1.0) * swell[1]).clamp(1.0, rules.most_half_height),
            over: Over::Roof,
        });
        let (dx, dz) = winder.step(&mut stream);
        at = [
            at[0] + dx,
            (at[1] + slope).clamp(within.0, within.1),
            at[2] + dz,
        ];
    }
    blobs
}

/// A number from `range.0` to `range.1`.
fn share_in(stream: &mut SeedStream, range: (f64, f64)) -> f64 {
    let share = (stream.next_u64() % 1024) as f64 / 1023.0;
    range.0 + (range.1 - range.0) * share
}

/// The way of a tunnel or a mouth: one bend after the other, each the other way round
/// than the one before.
struct Winder {
    bends: Bends,
    /// The least turns in a bend, and the least steps from one to the next.
    least_turns: u64,
    least_steps: u64,
    direction: u64,
    to_the_left: bool,
    /// The turns still to come in this bend, the steps between them, and the steps up
    /// to the next one.
    turns: u64,
    apart: u64,
    next: u64,
    /// Whether the next turn is the first of a bend.
    first: bool,
}

impl Winder {
    fn new(bends: &Bends, half_width: f64, stream: &mut SeedStream) -> Self {
        let least = |each: f64, most: i32| ((half_width * each).ceil() as u64).min(most as u64);
        let mut winder = Self {
            bends: *bends,
            least_turns: least(bends.turns_for_half_width, MOST_TURNS),
            least_steps: least(bends.steps_for_half_width, MOST_STEPS_A_TURN),
            direction: stream.next_u64() % 16,
            to_the_left: stream.next_u64().is_multiple_of(2),
            turns: 0,
            apart: 1,
            next: 1,
            first: true,
        };
        winder.bend(stream);
        winder
    }

    /// Begins the next bend.
    fn bend(&mut self, stream: &mut SeedStream) {
        self.to_the_left = !self.to_the_left;
        self.turns = draw_in(stream, self.bends.turns).max(self.least_turns);
        self.apart = draw_in(stream, self.bends.steps).max(self.least_steps);
        self.next = self.apart;
        self.first = true;
    }

    /// The next step across the land.
    fn step(&mut self, stream: &mut SeedStream) -> (f64, f64) {
        let ahead = heading(self.direction);
        self.next -= 1;
        if self.next == 0 {
            // The first turn of a bend is a double one. Where the way turns from one side
            // to the other it would be all but straight for too long otherwise.
            let turn = if self.first { 2 } else { 1 };
            self.first = false;
            self.direction =
                (self.direction + if self.to_the_left { 16 - turn } else { turn }) % 16;
            self.turns -= 1;
            self.next = self.apart;
            if self.turns == 0 {
                self.bend(stream);
            }
        }
        ahead
    }
}

/// The blobs of the ravine that starts in `chunk`, if one does. The middle of
/// its path stays between the levels `within`.
fn ravine(
    (rules, within): (&RavineRules, (f64, f64)),
    seed: WorldSeed,
    chunk: IVec2,
    quarters: u32,
) -> Vec<Blob> {
    let mut stream = seed.stream_at("caves/ravine", chunk.x, chunk.y);
    if !starts(stream.next_u64(), rules.one_in_chunks, quarters) {
        return Vec::new();
    }
    let x = f64::from(chunk.x) * f64::from(CHUNK) + (stream.next_u64() % 16) as f64 + 0.5;
    let z = f64::from(chunk.y) * f64::from(CHUNK) + (stream.next_u64() % 16) as f64 + 0.5;
    let y = draw_in(&mut stream, rules.levels) as f64 + 0.5;
    let length = draw_in(&mut stream, rules.length);
    let half_width = draw_in(&mut stream, rules.half_width) as f64;
    let half_depth = draw_in(&mut stream, rules.half_depth) as f64;
    let path = Path {
        start: [x, y, z],
        length,
        winding: rules.winding,
        within,
    };
    path.walk(&mut stream)
        .map(|(step, centre)| {
            let shape = taper(step, length);
            let share = |ends: f64| ends + (1.0 - ends) * shape;
            Blob {
                centre,
                across: (half_width * share(rules.ends_width)).max(1.0),
                up: (half_depth * share(rules.ends_depth)).max(1.0),
                over: Over::Roof,
            }
        })
        .collect()
}

/// The path of a ravine, of one block per step.
struct Path {
    start: [f64; 3],
    length: u64,
    winding: Winding,
    /// The levels between which it stays.
    within: (f64, f64),
}

impl Path {
    /// Each step and the centre of the path at it.
    fn walk<'a>(&self, stream: &'a mut SeedStream) -> impl Iterator<Item = (u64, [f64; 3])> + 'a {
        let mut direction = stream.next_u64() % 16;
        let mut climb: i64 = 0;
        let mut at = self.start;
        let (length, (lowest, highest)) = (self.length, self.within);
        let Winding {
            turns_one_in: turn,
            climbs_one_in: change,
            steepest,
        } = self.winding;
        (0..=length).map(move |step| {
            let here = at;
            let (dx, dz) = heading(direction);
            at[0] += dx;
            at[2] += dz;
            at[1] = (at[1] + climb as f64 * 0.125).clamp(lowest, highest);
            if stream.next_u64().is_multiple_of(turn) {
                direction = if stream.next_u64().is_multiple_of(2) {
                    (direction + 1) % 16
                } else {
                    (direction + 15) % 16
                };
            }
            if stream.next_u64().is_multiple_of(change) {
                climb = (climb + (stream.next_u64() % 3) as i64 - 1).clamp(-steepest, steepest);
            }
            (step, here)
        })
    }
}

/// The three cave noise values at one place: caverns and the two values of
/// the thin winding caves.
type CaveNoise = [f64; 3];

/// The caves of one world, worked out where they are asked for. There are none
/// where the script of the caves failed.
#[derive(Debug)]
pub struct Caves(Option<Carver>);

impl Caves {
    /// The caves in the land `terrain`. Later calls have to give the same
    /// land.
    pub fn new(terrain: &Terrain) -> Self {
        let rules = terrain.rules().caves.as_ref();
        Self(rules.map(|rules| Carver::new(rules, terrain)))
    }

    /// The levels of a column that are carved, from the lowest up.
    pub fn carved_levels(&mut self, terrain: &Terrain, column: IVec2) -> Vec<i32> {
        let carver = self.0.as_mut();
        carver.map_or_else(Vec::new, |carver| carver.carved_levels(terrain, column))
    }

    /// Whether the surface of a column is carved away.
    pub fn opens(&mut self, terrain: &Terrain, column: IVec2) -> bool {
        let carver = self.0.as_mut();
        carver.is_some_and(|carver| carver.opens(terrain, column))
    }
}

/// Carves the caves by the numbers of the script. What was worked out is kept.
#[derive(Debug)]
struct Carver {
    rules: &'static CaveRules,
    seed: WorldSeed,
    tuning: Tuning,
    /// For each chunk, the blobs that reach into it.
    by_chunk: HashMap<IVec2, Rc<[Blob]>>,
    cavern: Noise3,
    thin_a: Noise3,
    thin_b: Noise3,
    /// The noise at every [`LATTICE`]-th level of a lattice column, by the
    /// column's (x, z), each worked out once it is asked for.
    lattice: HashMap<IVec2, Vec<Option<CaveNoise>>>,
    /// The tunnel that starts in a chunk, and the ravine.
    paths: HashMap<IVec2, [Rc<[Blob]>; 2]>,
    /// The ravine that starts in a chunk, opened where it comes close to the
    /// surface.
    opened: HashMap<IVec2, Rc<[Blob]>>,
    /// The mouth that starts in a square.
    mouths: HashMap<IVec2, Rc<[Blob]>>,
    /// The cavern noise above which a cavern opens.
    cavern_from: f64,
    /// How far from zero both thin noise values may be in a thin cave.
    thin_width: f64,
}

impl Carver {
    fn new(rules: &'static CaveRules, terrain: &Terrain) -> Self {
        let (seed, tuning) = (terrain.seed(), terrain.tuning());
        let (cavern, thin) = (&rules.caverns, &rules.thin);
        Self {
            rules,
            seed,
            tuning,
            by_chunk: HashMap::new(),
            cavern: Noise3::new(seed, "caves/caverns", cavern.cell.0, cavern.cell.1),
            thin_a: Noise3::new(seed, "caves/thin_a", thin.cell.0, thin.cell.1),
            thin_b: Noise3::new(seed, "caves/thin_b", thin.cell.0, thin.cell.1),
            lattice: HashMap::new(),
            paths: HashMap::new(),
            opened: HashMap::new(),
            mouths: HashMap::new(),
            // At the spec's share both are the spec's own values; fewer
            // caves raise the cavern threshold towards the top of the noise
            // and narrow the thin caves, and none leave no cave at all.
            cavern_from: if tuning.caves == AS_SPEC {
                cavern.above
            } else {
                cavern.above + (1.0 - cavern.above) * (1.0 - tuning.caves_factor())
            },
            thin_width: if tuning.caves == AS_SPEC {
                thin.near
            } else {
                thin.near * tuning.caves_factor()
            },
        }
    }

    /// The blobs that reach into a chunk.
    fn blobs_in(&mut self, terrain: &Terrain, chunk: IVec2) -> Rc<[Blob]> {
        if let Some(known) = self.by_chunk.get(&chunk) {
            return Rc::clone(known);
        }
        let min = chunk * CHUNK;
        let max = min + (CHUNK - 1);
        let mut blobs = Vec::new();
        for z in -REACH_CHUNKS..=REACH_CHUNKS {
            for x in -REACH_CHUNKS..=REACH_CHUNKS {
                let start = chunk + IVec2::new(x, z);
                let [tunnel, ravine] = self.paths_from(start);
                blobs.extend(tunnel.iter().filter(|blob| blob.reaches_box(min, max)));
                if ravine.iter().any(|blob| blob.reaches_box(min, max)) {
                    let ravine = self.opened(terrain, start, &ravine);
                    blobs.extend(ravine.iter().filter(|blob| blob.reaches_box(min, max)));
                }
            }
        }
        let mouths = &self.rules.mouths;
        let (reach, square) = (
            IVec2::splat(mouths.most_steps + MOUTH_MARGIN),
            IVec2::splat(mouths.square),
        );
        let first = min.saturating_sub(reach).div_euclid(square);
        let last = max.saturating_add(reach).div_euclid(square);
        for z in first.y..=last.y {
            for x in first.x..=last.x {
                let near = self.mouth_in(terrain, IVec2::new(x, z));
                blobs.extend(near.iter().filter(|blob| blob.reaches_box(min, max)));
            }
        }
        let blobs: Rc<[Blob]> = blobs.into();
        make_room(&mut self.by_chunk);
        self.by_chunk.insert(chunk, Rc::clone(&blobs));
        blobs
    }

    /// The tunnel and the ravine that start in a chunk.
    fn paths_from(&mut self, chunk: IVec2) -> [Rc<[Blob]>; 2] {
        make_room(&mut self.paths);
        let (seed, share, rules) = (self.seed, self.tuning.caves, self.rules);
        let within = rules.path_levels;
        self.paths
            .entry(chunk)
            .or_insert_with(|| {
                [
                    tunnel((&rules.tunnels, within), seed, chunk, share).into(),
                    ravine((&rules.ravines, within), seed, chunk, share).into(),
                ]
            })
            .clone()
    }

    /// The ravine that starts in a chunk, opened where it comes close to the
    /// surface.
    fn opened(&mut self, terrain: &Terrain, chunk: IVec2, ravine: &[Blob]) -> Rc<[Blob]> {
        make_room(&mut self.opened);
        let rules = &self.rules.ravines;
        let opened = self.opened.entry(chunk).or_insert_with(|| {
            let mut ravine = ravine.to_vec();
            open_ravine(rules, terrain, &mut ravine);
            ravine.into()
        });
        Rc::clone(opened)
    }

    /// The mouth that starts in a square, if one does.
    fn mouth_in(&mut self, terrain: &Terrain, square: IVec2) -> Rc<[Blob]> {
        if let Some(known) = self.mouths.get(&square) {
            return Rc::clone(known);
        }
        let mut stream = self.seed.stream_at("caves/mouth", square.x, square.y);
        let mut blobs = Vec::new();
        let rules = &self.rules.mouths;
        for _ in 0..rules.tries {
            let side = rules.square as u64;
            let offset = IVec2::new(
                (stream.next_u64() % side) as i32,
                (stream.next_u64() % side) as i32,
            );
            let start = square * rules.square + offset;
            let steps = (rules.most_steps + 1) as usize;
            let mut winder = Winder::new(&rules.bends, rules.radius, &mut stream);
            let way: Vec<_> = (0..steps).map(|_| winder.step(&mut stream)).collect();
            if self.tuning.caves > 0
                && let Some(found) = self.mouth_at(terrain, start, &way)
            {
                blobs = found;
                break;
            }
        }
        let blobs: Rc<[Blob]> = blobs.into();
        make_room(&mut self.mouths);
        self.mouths.insert(square, Rc::clone(&blobs));
        blobs
    }

    /// The mouth that starts at a column and goes by the steps of `way`: it
    /// slopes down under the ground until it meets a large cave. None if it
    /// meets none, or if water is near or the ground falls away over it.
    fn mouth_at(
        &mut self,
        terrain: &Terrain,
        start: IVec2,
        way: &[(f64, f64)],
    ) -> Option<Vec<Blob>> {
        let land = terrain.column(start);
        if land.by_water || !land.is_dry() {
            return None;
        }
        let rules = &self.rules.mouths;
        let mut next = [
            f64::from(start.x) + 0.5,
            f64::from(land.surface) + 1.0,
            f64::from(start.y) + 0.5,
        ];
        let centres: Vec<[f64; 3]> = way
            .iter()
            .map(|(dx, dz)| {
                let here = next;
                next = [here[0] + dx, here[1] - rules.falls, here[2] + dz];
                here
            })
            .collect();
        // The tunnel ends at the first cave it meets. That has to be one to
        // walk on in, with its floor near: not a pocket, and not the roof of
        // a high cavern, where the player would fall.
        // Looked for at every second step: a block further down each.
        let mut steps = centres.iter().enumerate().step_by(2);
        let (last, at) = steps.find_map(|(step, centre)| {
            let at = IVec3::from(centre.map(|c| c.floor() as i32));
            let meets = [at, at - IVec3::Y * 3].map(|at| self.noise_carves(at, land.surface));
            (meets != [false; 2]).then_some((step, at))
        })?;
        let feet = at - IVec3::Y * 2;
        let floor = self
            .cave_floor(terrain, at)
            .or_else(|| self.cave_floor(terrain, feet))?;
        // A step up from the floor of the tunnel, or a short drop.
        if !(feet.y - 3..=feet.y + 1).contains(&floor.y) {
            return None;
        }
        let mut blobs = Vec::new();
        let mut roofed = false;
        for (step, (&centre, &(dx, dz))) in centres.iter().zip(way).enumerate().take(last + 1) {
            let wide = rules.radius + 2.0;
            let mut lowest = i32::MAX;
            for side in [-wide, 0.0, wide] {
                let land = terrain.column(IVec2::new(
                    (centre[0] - dz * side).floor() as i32,
                    (centre[2] + dx * side).floor() as i32,
                ));
                if land.by_water || !land.is_dry() {
                    return None;
                }
                lowest = lowest.min(land.surface);
            }
            let covered = centre[1] + rules.radius + f64::from(rules.roof) <= f64::from(lowest);
            if roofed && !covered || !covered && step > rules.open_steps as usize {
                return None;
            }
            roofed |= covered;
            blobs.push(Blob {
                centre,
                across: rules.radius,
                up: rules.radius,
                over: if covered {
                    Over::ThinRoof(rules.roof)
                } else {
                    Over::Sky
                },
            });
        }
        (roofed && self.is_large_cave(terrain, floor)).then_some(blobs)
    }

    /// Whether a player who stands at `floor` walks on from there through a
    /// cavern or thin cave with enough places to stand:
    /// a step up of one block at most, a drop of three.
    fn is_large_cave(&mut self, terrain: &Terrain, floor: IVec3) -> bool {
        let mut seen = HashSet::from([floor]);
        let mut next = vec![floor];
        while let Some(at) = next.pop() {
            let surface = terrain.column(IVec2::new(at.x, at.z)).surface;
            for side in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
                if let Some(floor) = self.cave_floor(terrain, at.saturating_add(side) + IVec3::Y)
                    && at.y - floor.y <= 3
                    && (floor.y <= at.y || self.noise_carves(at + IVec3::Y * 2, surface))
                    && seen.insert(floor)
                {
                    next.push(floor);
                }
            }
            if seen.len() >= self.rules.mouths.cave_size {
                return true;
            }
        }
        false
    }

    /// The place to stand under `at`, at most four blocks below it, if the
    /// noise carves room for a player there.
    fn cave_floor(&mut self, terrain: &Terrain, at: IVec3) -> Option<IVec3> {
        let column = IVec2::new(at.x, at.z);
        let surface = terrain.column(column).surface;
        let roof = roof_of(self.rules, terrain, column);
        let lava_up_to = self.rules.lava_up_to;
        let mut open = (at.y - 5..=at.y + 1)
            .map(|y| y > lava_up_to && y <= roof && self.noise_carves(at.with_y(y), surface))
            .collect::<Vec<_>>();
        // From the top down: the lowest of a run of open places that starts
        // at `at` or one below it.
        let above = open.pop()?;
        let mut free = i32::from(above);
        for (down, open) in (0..).zip(open.into_iter().rev()) {
            if open {
                free += 1;
            } else if free >= 2 {
                return Some(at - IVec3::Y * (down - 1));
            } else if down > 1 {
                return None;
            } else {
                free = 0;
            }
        }
        None
    }

    /// Whether the noise carves a place under a surface at `surface`.
    fn noise_carves(&mut self, at: IVec3, surface: i32) -> bool {
        let first = at.y.div_euclid(LATTICE);
        let noise = self.column_noise(IVec2::new(at.x, at.z), first, first + 1);
        self.is_cave(noise_at(&noise, first, at.y), at.y, surface)
    }

    /// Whether a place with these noise values at level `y` is carved.
    fn is_cave(&self, [cavern, thin_a, thin_b]: CaveNoise, y: i32, surface: i32) -> bool {
        let (cavern_rules, thin) = (&self.rules.caverns, &self.rules.thin);
        let in_cavern = (cavern_rules.levels.0..=cavern_rules.levels.1).contains(&y)
            && y <= surface - cavern_rules.roof
            && cavern > self.cavern_from;
        let in_thin = (thin.levels.0..=thin.levels.1).contains(&y)
            && thin_a.abs() < self.thin_width
            && thin_b.abs() < self.thin_width;
        in_cavern || in_thin
    }

    /// The noise of the lattice column at (x, z), at the lattice levels
    /// `first` to `last`.
    fn lattice_column(&mut self, at: IVec2, first: usize, last: usize) -> Vec<CaveNoise> {
        let (cavern, thin_a, thin_b) = (self.cavern, self.thin_a, self.thin_b);
        make_room(&mut self.lattice);
        let column = self.lattice.entry(at).or_default();
        if column.len() <= last {
            column.resize(last + 1, None);
        }
        let levels = column.iter_mut().enumerate().take(last + 1).skip(first);
        levels
            .map(|(i, kept)| {
                *kept.get_or_insert_with(|| {
                    let pos = IVec3::new(at.x, i as i32 * LATTICE, at.y);
                    [cavern.at(pos), thin_a.at(pos), thin_b.at(pos)]
                })
            })
            .collect()
    }

    /// The cave noise of a column at the lattice levels `first` to `last`,
    /// blended from the four lattice columns around it.
    fn column_noise(&mut self, column: IVec2, first: i32, last: i32) -> Vec<CaveNoise> {
        let most = (LATTICE_TOP / LATTICE) as usize;
        let first = (first.max(0) as usize).min(most);
        let last = (last.max(0) as usize).clamp(first, most);
        let x0 = column.x.div_euclid(LATTICE) * LATTICE;
        let z0 = column.y.div_euclid(LATTICE) * LATTICE;
        let tx = f64::from(column.x - x0) / f64::from(LATTICE);
        let tz = f64::from(column.y - z0) / f64::from(LATTICE);
        // At the far end of the coordinates the next lattice column is cut
        // to the last one, so nothing runs over.
        let (x1, z1) = (x0.saturating_add(LATTICE), z0.saturating_add(LATTICE));
        let a = self.lattice_column(IVec2::new(x0, z0), first, last);
        let b = self.lattice_column(IVec2::new(x1, z0), first, last);
        let c = self.lattice_column(IVec2::new(x0, z1), first, last);
        let d = self.lattice_column(IVec2::new(x1, z1), first, last);
        (0..=last - first)
            .map(|i| {
                let mut out = [0.0; 3];
                for (k, value) in out.iter_mut().enumerate() {
                    let get = |v: &[CaveNoise]| v.get(i).map_or(0.0, |n| n[k]);
                    let top = get(&a) + (get(&b) - get(&a)) * tx;
                    let bottom = get(&c) + (get(&d) - get(&c)) * tx;
                    *value = top + (bottom - top) * tz;
                }
                out
            })
            .collect()
    }

    /// The levels of a column the tunnels, ravines and mouths carve, each
    /// from its first to its last.
    fn path_levels(&mut self, terrain: &Terrain, column: IVec2, roof: i32) -> Vec<(i32, i32)> {
        let land = terrain.column(column);
        let chunk = column.div_euclid(IVec2::splat(CHUNK));
        self.blobs_in(terrain, chunk)
            .iter()
            .filter(|blob| blob.reaches_column(column))
            .filter_map(|blob| {
                let closed = Blob {
                    over: Over::Roof,
                    ..*blob
                };
                // No water is let into a cave.
                let blob = if land.by_water { &closed } else { blob };
                blob.levels(column, land.surface, roof)
            })
            .collect()
    }

    /// See [`Caves::carved_levels`].
    fn carved_levels(&mut self, terrain: &Terrain, column: IVec2) -> Vec<i32> {
        let surface = terrain.column(column).surface;
        let roof = roof_of(self.rules, terrain, column);
        let paths = self.path_levels(terrain, column, roof);
        let top = paths.iter().map(|(_, last)| *last).fold(roof, i32::max);
        if top < 1 {
            return Vec::new();
        }
        let noise = self.column_noise(column, 0, roof.max(0) / LATTICE + 1);
        (1..=top)
            .filter(|&y| {
                paths
                    .iter()
                    .any(|(first, last)| (*first..=*last).contains(&y))
                    || y <= roof && self.is_cave(noise_at(&noise, 0, y), y, surface)
            })
            .collect()
    }

    /// See [`Caves::opens`].
    fn opens(&mut self, terrain: &Terrain, column: IVec2) -> bool {
        let surface = terrain.column(column).surface;
        let roof = roof_of(self.rules, terrain, column);
        self.path_levels(terrain, column, roof)
            .iter()
            .any(|(_, last)| *last >= surface)
    }
}

/// Empties a store of what was worked out before it takes too much memory.
fn make_room<T>(kept: &mut HashMap<IVec2, T>) {
    if kept.len() >= MOST_KEPT {
        kept.clear();
    }
}

/// The highest level a cave that does not open may reach in a column.
fn roof_of(rules: &CaveRules, terrain: &Terrain, column: IVec2) -> i32 {
    ROOF_OVER
        .iter()
        .map(|over| terrain.column(column.saturating_add(*over)).surface)
        .min()
        .unwrap_or(0)
        - rules.roof
}

/// The noise at level `y`, blended between two lattice levels of `noise`,
/// which begins at the lattice level `first`.
fn noise_at(noise: &[CaveNoise], first: i32, y: i32) -> CaveNoise {
    let i = (y.div_euclid(LATTICE) - first).max(0) as usize;
    let t = f64::from(y.rem_euclid(LATTICE)) / f64::from(LATTICE);
    let low = noise.get(i).copied().unwrap_or_default();
    let high = noise.get(i + 1).copied().unwrap_or(low);
    [
        low[0] + (high[0] - low[0]) * t,
        low[1] + (high[1] - low[1]) * t,
        low[2] + (high[2] - low[2]) * t,
    ]
}

/// Opens a ravine to the sky along its longest stretch where it comes close
/// to the surface, reaches deep and has no water near. Elsewhere it stays
/// under the ground, so it opens in one clear cut or not at all.
fn open_ravine(rules: &RavineRules, terrain: &Terrain, ravine: &mut [Blob]) {
    let suits = |blob: &Blob| {
        let [x, y, z] = blob.centre;
        let away = blob.across + rules.opens_from_water;
        [
            (0.0, 0.0),
            (away, 0.0),
            (-away, 0.0),
            (0.0, away),
            (0.0, -away),
        ]
        .iter()
        .all(|(dx, dz)| {
            let at = IVec2::new((x + dx).floor() as i32, (z + dz).floor() as i32);
            let land = terrain.column(at);
            let surface = f64::from(land.surface);
            !land.by_water
                && land.is_dry()
                && y <= surface - rules.opens_least_depth
                && y + blob.up >= surface - rules.opens_within - rules.opens_from_water
        }) && y + blob.up
            >= f64::from(
                terrain
                    .column(IVec2::new(x.floor() as i32, z.floor() as i32))
                    .surface,
            ) - rules.opens_within
            && blob.across >= rules.opens_least_half_width
    };
    let looked: Vec<bool> = ravine.iter().step_by(RAVINE_LOOK).map(suits).collect();
    let (mut best, mut run) = (0..0, 0..0);
    for (i, suits) in looked.into_iter().enumerate() {
        run = if suits {
            run.start..i + 1
        } else {
            i + 1..i + 1
        };
        if run.len() > best.len() {
            best = run.clone();
        }
    }
    let steps = best.start * RAVINE_LOOK..(best.end * RAVINE_LOOK).min(ravine.len());
    if steps.len() < rules.opens_least_steps {
        return;
    }
    for blob in ravine.get_mut(steps).into_iter().flatten() {
        blob.over = Over::Sky;
    }
}

/// The block a cave leaves at level `y`: lava up to a level of the script, air
/// above.
fn cave_block(rules: &CaveRules, y: i32) -> &'static str {
    if y <= rules.lava_up_to {
        LAVA_ID
    } else {
        AIR_ID
    }
}

/// Carves the caves and ravines of the given columns out of the land:
/// hands `put` every carved place with air, or lava low down.
pub fn write_caves(
    terrain: &Terrain,
    caves: &mut Caves,
    columns: &[IVec2],
    mut put: impl FnMut(IVec3, &'static str),
) {
    let Some(rules) = &terrain.rules().caves else {
        return;
    };
    for &column in columns {
        for y in caves.carved_levels(terrain, column) {
            put(IVec3::new(column.x, y, column.y), cave_block(rules, y));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use bevy::math::DVec3;

    use super::*;
    use crate::scripting::content::world_rules;

    /// The game's rules of caves.
    #[expect(
        clippy::expect_used,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn rules() -> &'static CaveRules {
        let rules = world_rules().caves.as_ref();
        rules.expect("the script of the caves loads")
    }

    fn tunnel(seed: WorldSeed, chunk: IVec2, quarters: u32) -> Vec<Blob> {
        let rules = rules();
        super::tunnel((&rules.tunnels, rules.path_levels), seed, chunk, quarters)
    }

    fn cave_block(y: i32) -> &'static str {
        super::cave_block(rules(), y)
    }

    /// The level up to which cave air is lava (`game-mechanics/WORLD.md`,
    /// Reference heights).
    const LAVA_UP_TO: i32 = 10;

    fn chunk_columns(chunk: IVec2) -> Vec<IVec2> {
        (0..CHUNK)
            .flat_map(|z| (0..CHUNK).map(move |x| chunk * CHUNK + IVec2::new(x, z)))
            .collect()
    }

    fn carved(seed: u64, columns: &[IVec2]) -> HashSet<(IVec3, &'static str)> {
        let mut out = HashSet::new();
        let seed = WorldSeed::chosen(seed);
        let terrain = Terrain::new(seed);
        let mut caves = Caves::new(&terrain);
        write_caves(&terrain, &mut caves, columns, |pos, id| {
            out.insert((pos, id));
        });
        out
    }

    /// The first chunk, searching outwards from the origin, in which a
    /// tunnel starts for `seed`.
    fn tunnel_chunk(seed: WorldSeed) -> Option<IVec2> {
        (0..64).find_map(|r| {
            (-r..=r)
                .flat_map(|x| (-r..=r).map(move |z| IVec2::new(x, z)))
                .find(|&chunk| !tunnel(seed, chunk, AS_SPEC).is_empty())
        })
    }

    // specification/WORLD.md, Caves: the same seed gives the same caves.
    #[test]
    fn the_same_seed_gives_the_same_caves() {
        let columns = chunk_columns(IVec2::new(2, -3));
        assert_eq!(carved(5, &columns), carved(5, &columns));
    }

    // game-mechanics/WORLD.md, Caves and ravines: a cave is not limited to
    // one chunk. A tunnel crossing a chunk border is carved the same whether
    // its chunks are made one by one or together.
    #[test]
    fn a_cave_is_the_same_whichever_chunk_carves_it() {
        let seed = WorldSeed::chosen(77);
        let start = tunnel_chunk(seed);
        assert!(
            start.is_some(),
            "a tunnel starts within 64 chunks of the origin"
        );
        let Some(start) = start else {
            return;
        };
        let chunks: Vec<IVec2> = (-2..=2)
            .flat_map(|x| (-2..=2).map(move |z| start + IVec2::new(x, z)))
            .collect();
        let mut alone = HashSet::new();
        for &chunk in &chunks {
            alone.extend(carved(77, &chunk_columns(chunk)));
        }
        let all: Vec<IVec2> = chunks.iter().flat_map(|&c| chunk_columns(c)).collect();
        assert_eq!(alone, carved(77, &all));
        let reached: HashSet<IVec2> = alone
            .iter()
            .map(|(pos, _)| IVec2::new(pos.x, pos.z).div_euclid(IVec2::splat(CHUNK)))
            .collect();
        assert!(reached.len() > 1, "the caves cross chunk borders");
    }

    // Lava fills cave air at level 10 and below; above it caves are air;
    // the bedrock floor at level 0 is never carved.
    #[test]
    fn caves_hold_lava_only_at_level_10_and_below_and_never_reach_level_0() {
        let columns: Vec<IVec2> = (0..4)
            .flat_map(|c| chunk_columns(IVec2::new(c, 1)))
            .collect();
        for (pos, id) in carved(12, &columns) {
            assert!(pos.y >= 1, "{pos}");
            assert_eq!(id, cave_block(pos.y), "{pos}");
        }
        assert_eq!(cave_block(LAVA_UP_TO), LAVA_ID);
        assert_eq!(cave_block(LAVA_UP_TO + 1), AIR_ID);
    }

    // specification/WORLD.md, Caves: caves are carved under the land; they
    // never take a block above the surface, and under water they keep the
    // top blocks so the water does not drain into them.
    #[test]
    fn caves_stay_under_the_surface_and_keep_a_roof_under_water() {
        let terrain = Terrain::new(WorldSeed::chosen(21));
        let columns: Vec<IVec2> = (0..6)
            .flat_map(|c| chunk_columns(IVec2::new(c * 7, -c * 5)))
            .collect();
        for (pos, _) in carved(21, &columns) {
            let land = terrain.column(IVec2::new(pos.x, pos.z));
            assert!(pos.y <= land.surface, "{pos} above {}", land.surface);
            if land.surface < land.water_level {
                assert!(pos.y <= land.surface - rules().roof, "{pos} under water");
            }
        }
    }

    /// One opening at the surface: its columns, and the levels carved in and
    /// around it.
    struct Opening {
        columns: HashSet<IVec2>,
        carved: HashMap<IVec2, HashSet<i32>>,
    }

    impl Opening {
        /// Whether a square of 3 by 3 columns lies open.
        fn is_wide(&self) -> bool {
            self.columns.iter().any(|&at| {
                (0..3).all(|x| (0..3).all(|z| self.columns.contains(&(at + IVec2::new(x, z)))))
            })
        }

        /// How deep it is cut, straight down from the surface.
        fn depth(&self, terrain: &Terrain) -> i32 {
            let deep = |at: &IVec2| {
                let surface = terrain.column(*at).surface;
                let open = |y: &i32| self.carved.get(at).is_some_and(|c| c.contains(y));
                (0..surface)
                    .map(|down| surface - down)
                    .take_while(open)
                    .count() as i32
            };
            self.columns.iter().map(deep).max().unwrap_or(0)
        }

        /// How many places under a roof a player reaches from it on foot: a
        /// step up of one block at most, a drop of three.
        fn walk(&self, terrain: &Terrain) -> usize {
            let open = |at: IVec3| {
                let column = IVec2::new(at.x, at.z);
                at.y > terrain.column(column).surface
                    || self.carved.get(&column).is_some_and(|c| c.contains(&at.y))
            };
            let mut seen: HashSet<IVec3> = HashSet::new();
            let mut next: Vec<IVec3> = Vec::new();
            for &at in &self.columns {
                let mut floor = IVec3::new(at.x, terrain.column(at).surface, at.y);
                while open(floor - IVec3::Y) {
                    floor.y -= 1;
                }
                next.push(floor);
            }
            while let Some(at) = next.pop() {
                if !seen.insert(at) {
                    continue;
                }
                for side in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
                    let floor = (at.y - 3..=at.y + 1).rev().find_map(|y| {
                        let to = (at + side).with_y(y);
                        (open(to) && open(to + IVec3::Y) && !open(to - IVec3::Y)).then_some(to)
                    });
                    if let Some(to) = floor
                        && self.carved.contains_key(&IVec2::new(to.x, to.z))
                        && (to.y <= at.y || open(at + IVec3::Y * 2))
                    {
                        next.push(to);
                    }
                }
            }
            seen.iter()
                .filter(|at| !self.columns.contains(&IVec2::new(at.x, at.z)))
                .filter(|at| at.y + 2 < terrain.column(IVec2::new(at.x, at.z)).surface)
                .count()
        }
    }

    /// The openings that start in an area of `chunks` by `chunks` chunks from
    /// the origin, and how many columns of it are dry land.
    fn openings(terrain: &Terrain, chunks: i32) -> (Vec<Opening>, usize) {
        let mut dry = 0;
        let mut open = Vec::new();
        let mut caves = Caves::new(terrain);
        for x in 0..chunks {
            for z in 0..chunks {
                let columns = chunk_columns(IVec2::new(x, z));
                for at in columns {
                    dry += usize::from(terrain.column(at).is_dry());
                    if caves.opens(terrain, at) {
                        open.push(at);
                    }
                }
            }
        }
        let side = chunks * CHUNK;
        let mut left: HashSet<IVec2> = open.iter().copied().collect();
        let mut openings = Vec::new();
        for at in open {
            let mut columns = HashSet::new();
            let mut next = vec![at];
            while let Some(at) = next.pop() {
                if left.remove(&at) {
                    columns.insert(at);
                    let around = (-1..=1).flat_map(|x| (-1..=1).map(move |z| IVec2::new(x, z)));
                    next.extend(around.map(|step| at + step));
                }
            }
            // An opening cut off at the edge of the area is left out.
            let edge = |at: &IVec2| at.min_element() == 0 || at.max_element() == side - 1;
            if columns.is_empty() || columns.iter().any(edge) {
                continue;
            }
            let around: Vec<IVec2> = (-48..=48)
                .flat_map(|x| (-48..=48).map(move |z| at + IVec2::new(x, z)))
                .collect();
            let carved = around
                .into_iter()
                .map(|at| (at, caves.carved_levels(terrain, at).into_iter().collect()))
                .collect();
            openings.push(Opening { columns, carved });
        }
        (openings, dry)
    }

    // specification/WORLD.md, Caves: openings are rare and each leads into a
    // cave the player can walk into; there are no shallow scratches and no
    // single-block holes, and an open ravine is a deep cut.
    // game-mechanics/WORLD.md, Caves and ravines: at most about 4 in 256
    // chunks of dry land, each at least 3 blocks wide and 3 high.
    #[test]
    fn openings_are_rare_and_lead_into_caves() {
        let (mut found, mut dry) = (0, 0);
        for seed in [1, 4] {
            let terrain = Terrain::new(WorldSeed::chosen(seed));
            let (openings, columns) = openings(&terrain, 24);
            dry += columns;
            found += openings.len();
            for opening in openings {
                let at = opening.columns.iter().next();
                assert!(opening.is_wide(), "{at:?}: 3 by 3 blocks open");
                let depth = opening.depth(&terrain);
                assert!(depth >= 3, "{at:?}: {depth} deep");
                // A cut of this depth is a ravine; a mouth is shallower.
                if depth < 16 {
                    let walk = opening.walk(&terrain);
                    assert!(walk >= 40, "{at:?}: {walk} places to walk to");
                }
            }
        }
        let per_area = found as f64 * (256 * 256) as f64 / dry as f64;
        assert!(
            (0.5..=4.5).contains(&per_area),
            "{per_area}: {found} in {dry}"
        );
    }

    // specification/WORLD.md, Caves: the world has caves; below the surface
    // the world is mostly stone, so they are a small share of the ground.
    #[test]
    fn caves_are_found_but_leave_most_of_the_ground_solid() {
        let seed = WorldSeed::chosen(8);
        let terrain = Terrain::new(seed);
        let columns: Vec<IVec2> = (0..4)
            .flat_map(|x| (0..4).map(move |z| IVec2::new(x * 5, z * 5)))
            .flat_map(chunk_columns)
            .collect();
        let ground: i64 = columns
            .iter()
            .map(|&c| i64::from(terrain.column(c).surface))
            .sum();
        let open = carved(8, &columns).len() as i64;
        assert!(open > 0, "some caves");
        assert!(open * 10 < ground, "{open} carved of {ground}");
    }

    /// The tunnels that start in a wide area of some seeds, without the room at the start.
    fn tunnels() -> Vec<Vec<Blob>> {
        let starts = (0..4).flat_map(|seed| {
            (-48..48).flat_map(move |x| (-48..48).map(move |z| (seed, IVec2::new(x, z))))
        });
        let mut all: Vec<_> = starts
            .map(|(seed, chunk)| tunnel(WorldSeed::chosen(seed), chunk, AS_SPEC))
            .filter(|blobs| !blobs.is_empty())
            .collect();
        for blobs in &mut all {
            if blobs[0].centre == blobs[1].centre {
                blobs.remove(0);
            }
        }
        assert!(all.len() > 100, "{} tunnels", all.len());
        all
    }

    /// The steps of the longest stretch of a path that stays within a block of a straight
    /// line. The spec does not say how straight is straight: a block is our choice.
    fn longest_straight(path: &[Blob]) -> usize {
        let straight = |from: usize, to: usize| {
            let [a, b] = [from, to].map(|i| DVec3::from(path[i].centre));
            let along = (b - a).normalize_or_zero();
            path[from..=to].iter().all(|blob| {
                let way = DVec3::from(blob.centre) - a;
                (way - along * way.dot(along)).length() <= 1.0
            })
        };
        let mut longest = 0;
        for from in 0..path.len() {
            for to in from + 1..path.len() {
                if to - from > longest && straight(from, to) {
                    longest = to - from;
                }
            }
        }
        longest
    }

    // game-mechanics/WORLD.md, Caves and ravines: no stretch of a tunnel longer than 16
    // blocks runs straight.
    #[test]
    fn no_long_stretch_of_a_tunnel_runs_straight() {
        for path in tunnels() {
            let longest = longest_straight(&path);
            assert!(longest <= 16, "{longest} blocks at {:?}", path[0]);
        }
    }

    // The same of the tunnel that leads down from an opening at the surface.
    #[test]
    fn no_long_stretch_of_a_mouth_runs_straight() {
        let terrain = Terrain::new(WorldSeed::chosen(1));
        let mut carver = Carver::new(rules(), &terrain);
        let squares = (-6..6).flat_map(|x| (-6..6).map(move |z| IVec2::new(x, z)));
        let mouths: Vec<_> = squares
            .map(|square| carver.mouth_in(&terrain, square))
            .filter(|mouth| mouth.len() > 16)
            .collect();
        assert!(mouths.len() > 10, "{} mouths", mouths.len());
        for mouth in mouths {
            let longest = longest_straight(&mouth);
            assert!(longest <= 16, "{longest} blocks at {:?}", mouth[0]);
        }
    }

    // game-mechanics/WORLD.md, Caves and ravines: a tunnel turns, rises and falls, and
    // changes in width and height along its way.
    #[test]
    fn every_tunnel_turns_rises_falls_and_changes_in_size() {
        for path in tunnels() {
            let steps = || path.windows(2).map(|two| [two[0].centre, two[1].centre]);
            assert!(steps().any(|[a, b]| b[1] > a[1]), "{:?} rises", path[0]);
            assert!(steps().any(|[a, b]| b[1] < a[1]), "{:?} falls", path[0]);
            // It heads back against the way it started in, or nearly so.
            let ways: Vec<_> = steps().map(|[a, b]| (b[0] - a[0], b[2] - a[2])).collect();
            let most = ways.iter().map(|way| way.0 * ways[0].0 + way.1 * ways[0].1);
            assert!(most.fold(1.0, f64::min) < 0.1, "{:?} turns", path[0]);
            let differ = |size: fn(&Blob) -> f64| {
                let least = path.iter().map(size).fold(f64::MAX, f64::min);
                path.iter().map(size).fold(0.0, f64::max) > least
            };
            assert!(differ(|blob| blob.across), "{:?} in width", path[0]);
            assert!(differ(|blob| blob.up), "{:?} in height", path[0]);
        }
    }

    // game-mechanics/WORLD.md, Caves and ravines: no one sees through a whole tunnel from one
    // end to the other. Looked along lines between places all over both ends.
    #[test]
    fn nobody_sees_through_a_whole_tunnel() {
        let places = |blob: &Blob| {
            let (across, up) = (blob.across * 0.6, blob.up * 0.6);
            let [x, y, z] = blob.centre;
            [
                [x, y, z],
                [x + across, y, z],
                [x - across, y, z],
                [x, y + up, z],
                [x, y - up, z],
                [x, y, z + across],
                [x, y, z - across],
            ]
            .map(DVec3::from)
        };
        for path in tunnels() {
            let open = |at: DVec3| {
                path.iter().any(|blob| {
                    let away = at - DVec3::from(blob.centre);
                    let size = DVec3::new(blob.across, blob.up, blob.across);
                    (away / size).length_squared() <= 1.0
                })
            };
            let sees = |from: DVec3, to: DVec3| {
                let steps = from.distance(to).ceil().max(1.0) as i32;
                (0..=steps).all(|i| open(from.lerp(to, f64::from(i) / f64::from(steps))))
            };
            let (start, end) = (places(&path[0]), places(&path[path.len() - 1]));
            let through = (start.iter()).any(|&from| end.iter().any(|&to| sees(from, to)));
            assert!(!through, "the tunnel at {:?}", path[0]);
        }
    }
}

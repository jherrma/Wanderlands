//! Where a player who returns after death comes back at the world's original
//! spawn point (`specification/PLAYER.md`, Spawn point): at that point itself
//! when it is a good place, and otherwise at the good place nearest to it.
//!
//! A place shows only on land that is made, and the nearest good one can lie
//! beyond the chunks around the spawn point. So the [`Search`] goes from chunk
//! to chunk, the nearest first, and the player who returns goes with it
//! (`super::death`), which makes the land there.
//!
//! How much safe ground a good place has, how near, how deep a step down to it
//! is, and how far the search goes is in the script `data/scripts/core/returning.lua`
//! ([`crate::scripting::returning`]). The search itself is here, as it asks
//! after thousands of blocks.

use std::collections::{HashMap, HashSet, VecDeque};

use bevy::prelude::*;

use super::ground::Ground;
use super::movement::{Body, JUMP_HEIGHT, in_fire, in_lava};
use super::return_place::{Arrival, fits, ground_under, in_the_way};
use crate::world::block_world::{BlockWorld, CHUNK_WIDTH, HIGHEST_LEVEL, LOWEST_LEVEL};

/// What makes a place good to return at besides room and ground
/// (`game-mechanics/PLAYER.md`, Player: death and return).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GoodPlace {
    /// How many blocks of safe ground there are at least around it.
    pub ground: u32,
    /// How many blocks from it to each side they lie at most.
    pub reach: u32,
    /// How many chunks from the one of the spawn point to each side it lies
    /// at most.
    pub chunks: u32,
    /// How deep a step down on the way to safe ground is at most, in blocks.
    pub fall: f32,
}

/// The farthest that safe ground may count, in blocks. Farther away the land
/// may not be made: a place anywhere in the middle one of nine chunks has
/// this many blocks of made land around it.
pub const FARTHEST_REACH: u32 = CHUNK_WIDTH as u32;

/// The most chunks to each side that a search may go. No rule of the game: it
/// bounds what a script asks for.
pub const MOST_CHUNKS: u32 = 32;

/// The deepest step down that a script may allow, in blocks. No rule of the
/// game: it bounds the squares looked at.
pub const DEEPEST_FALL: f32 = 16.0;

/// The four ways to walk out of a square.
const SIDES: [IVec3; 4] = [IVec3::X, IVec3::Z, IVec3::NEG_X, IVec3::NEG_Z];

/// The search for the good place nearest to the spawn point. The player is in
/// the chunk that is looked at next.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Search {
    start: Vec3,
    /// What it looks for.
    good: GoodPlace,
    /// The chunks still to look at, the nearest last, each with how far the
    /// middle of its nearest column is from the spawn point, squared.
    ahead: Vec<(f32, IVec2)>,
    /// The nearest good place so far, and its distance, squared.
    best: Option<(f32, Body)>,
}

/// How the [`Search`] goes on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Found {
    /// The player returns here.
    Place(Arrival),
    /// The player has to go here, so that the land is made, and the search
    /// goes on once it is.
    NextChunk(Body),
}

impl Search {
    /// The search for a `good` place around the spawn point `start`, where the
    /// player has to be for the first [`Search::look`]. Without `good` nothing
    /// is looked for, and the player returns at the spawn point itself.
    pub(super) fn from(start: Vec3, good: Option<GoodPlace>) -> Self {
        let Some(good) = good else {
            let good = GoodPlace {
                ground: 0,
                reach: 0,
                chunks: 0,
                fall: 0.0,
            };
            return Self {
                start,
                good,
                ahead: Vec::new(),
                best: None,
            };
        };
        let middle = BlockWorld::chunk_of(start.floor().as_ivec3());
        let farthest = good.chunks.min(MOST_CHUNKS) as i32;
        let mut ahead: Vec<(f32, IVec2)> = (-farthest..=farthest)
            .flat_map(|z| (-farthest..=farthest).map(move |x| middle + IVec2::new(x, z)))
            .filter_map(|chunk| {
                let first = BlockWorld::chunk_corner(chunk)?.as_vec2() + 0.5;
                let last = first + (CHUNK_WIDTH - 1) as f32;
                let from = Vec2::new(start.x, start.z);
                Some((from.clamp(first, last).distance_squared(from), chunk))
            })
            .collect();
        ahead.sort_by(|(a, _), (b, _)| b.total_cmp(a));
        Self {
            start,
            good,
            ahead,
            best: None,
        }
    }

    /// Looks at the chunk the player is in, whose land and the land of the
    /// eight chunks around it are made. Without any good place in reach the
    /// player returns at the spawn point itself. A player who returns in
    /// another chunk goes there first, as its land may not be made any more.
    pub(super) fn look(&mut self, world: &impl Ground) -> Found {
        let looked = self.ahead.pop().map(|(_, chunk)| {
            self.best = self.nearest_in(world, chunk).or(self.best);
            chunk
        });
        let nearest = self.best.map_or(f32::INFINITY, |(distance, _)| distance);
        if let Some(&(distance, chunk)) = self.ahead.last()
            && distance < nearest
            && let Some(corner) = BlockWorld::chunk_corner(chunk)
        {
            let middle = corner.as_vec2() + CHUNK_WIDTH as f32 / 2.0;
            return Found::NextChunk(Body::at(Vec3::new(middle.x, self.start.y, middle.y), 0.0));
        }
        let start = Body::at(self.start, 0.0);
        let body = self.best.map_or(start, |(_, body)| body);
        let there = BlockWorld::chunk_of(body.feet.floor().as_ivec3());
        if looked.is_some_and(|chunk| chunk != there) {
            self.ahead.clear();
            return Found::NextChunk(body);
        }
        Found::Place(Arrival {
            body,
            inside: !fits(world, &body),
        })
    }

    /// The good place in `chunk` nearest to the spawn point, with its
    /// distance, squared; `None` when there is none nearer than the best so
    /// far.
    fn nearest_in(&self, world: &impl Ground, chunk: IVec2) -> Option<(f32, Body)> {
        let nearest = self.best.map_or(f32::INFINITY, |(distance, _)| distance);
        let mut places: Vec<(f32, IVec3, Body)> = BlockWorld::chunk_columns(chunk)?
            .into_iter()
            .flat_map(|column| {
                (LOWEST_LEVEL + 1..=HIGHEST_LEVEL + 1)
                    .map(move |y| IVec3::new(column.x, y, column.y))
            })
            .filter_map(|square| {
                let body = standing_in(world, square)?;
                Some((body.feet.distance_squared(self.start), square, body))
            })
            .filter(|&(distance, ..)| distance < nearest)
            .collect();
        places.sort_by(|(a, ..), (b, ..)| a.total_cmp(b));
        let mut walks = Walks::default();
        places
            .into_iter()
            .find(|(_, square, _)| walks.has_safe_ground(world, self.good, *square))
            .map(|(distance, _, body)| (distance, body))
    }
}

/// The body of a player who stands in the middle of `square`; `None` where no
/// ground is right under it, a block is in the way, or lava or fire is.
fn standing_in(world: &impl Ground, square: IVec3) -> Option<Body> {
    let body = Body::at(ground_under(world, square)?, 0.0);
    (fits(world, &body) && !is_hot(world, &body)).then_some(body)
}

/// Whether lava or fire is where `body` is.
fn is_hot(world: &impl Ground, body: &Body) -> bool {
    in_lava(body, |pos| world.lava_level(pos)) || in_fire(body, |pos| world.is_fire(pos))
}

/// What is known of the ways on foot in a part of the world.
#[derive(Default)]
struct Walks {
    /// Where the player gets to from a square in one step or jump.
    next: HashMap<IVec3, Vec<IVec3>>,
    /// Squares from which the player gets to too little safe ground.
    too_little: HashSet<IVec3>,
}

impl Walks {
    /// Whether the player who stands in `place` can walk to enough blocks of
    /// safe ground near enough to be a `good` place, without going farther
    /// away on the way. The block under the place itself does not count.
    fn has_safe_ground(&mut self, world: &impl Ground, good: GoodPlace, place: IVec3) -> bool {
        if self.too_little.contains(&place) {
            return false;
        }
        if good.ground == 0 {
            return true;
        }
        let is_safe = |square: IVec3| u32::from(world.drops_by_hand(square - IVec3::Y));
        let mut seen = HashSet::from([place]);
        let mut ahead = VecDeque::from([place]);
        let mut safe = 0;
        let mut goes_on = false;
        while let Some(square) = ahead.pop_front() {
            let next = self.next.entry(square);
            for &next in &*next.or_insert_with(|| walked_to(world, square, good.fall)) {
                let away = (next - place).with_y(0).abs().max_element() as u32;
                if away > good.reach {
                    goes_on = true;
                    continue;
                }
                if !seen.insert(next) {
                    continue;
                }
                safe += is_safe(next);
                if safe >= good.ground {
                    return true;
                }
                ahead.push_back(next);
            }
        }
        // Nobody gets farther from the squares walked to than from the place,
        // unless the way goes on past the reach. For them the place itself is
        // safe ground too.
        if !goes_on && safe + is_safe(place) < good.ground {
            self.too_little.extend(seen);
        }
        false
    }
}

/// The squares that a player who stands in `square` gets to on foot, beside
/// it or one farther across a gap: on the same level, up a jump, or down a
/// fall of no more than `fall` blocks. Doors and fence gates are open to them.
fn walked_to(world: &impl Ground, square: IVec3, fall: f32) -> Vec<IVec3> {
    let is_free = |body: &Body| {
        !is_hot(world, body) && in_the_way(world, body).all(|pos| world.lets_through(pos))
    };
    let standing_in = |square| {
        let body = Body::at(ground_under(world, square)?, 0.0);
        is_free(&body).then_some(body)
    };
    let Some(from) = standing_in(square) else {
        return Vec::new();
    };
    let at = |feet: Vec3, y: f32| Body::at(feet.with_y(y), 0.0);
    let lowest = -(fall.ceil() as i32);
    let highest = JUMP_HEIGHT.ceil() as i32;
    SIDES
        .into_iter()
        .flat_map(|side| [side, side * 2])
        .flat_map(|step| (lowest..=highest).map(move |up| square + step + IVec3::Y * up))
        .filter(|&next| {
            let Some(to) = standing_in(next) else {
                return false;
            };
            let rise = to.feet.y - from.feet.y;
            // The room over what lies between, also over a gap.
            let between = (from.feet + to.feet) / 2.0;
            if !is_free(&at(between, from.feet.y.max(to.feet.y))) {
                return false;
            }
            if rise > 0.0 {
                // Up over where they stand, then across.
                rise <= JUMP_HEIGHT && is_free(&at(from.feet, to.feet.y))
            } else {
                // Across, then down past every block on the way.
                let levels = (-rise).ceil() as i32;
                -rise <= fall
                    && (0..levels).all(|down| is_free(&at(to.feet, from.feet.y - down as f32)))
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::player::ground::Collision;
    use crate::scripting::falls::FallsScript;
    use crate::scripting::returning::ReturningScript;

    /// The square of the spawn point in these tests, and its feet.
    const START: IVec3 = IVec3::new(0, 65, 8);

    /// What a good place is (`game-mechanics/PLAYER.md`, Player: death and
    /// return).
    const GOOD: GoodPlace = GoodPlace {
        ground: 10,
        reach: 16,
        chunks: 8,
        fall: 3.0,
    };

    /// Whether the spawn point has enough safe ground around it in `land`.
    fn has_safe_ground(land: &Land) -> bool {
        Walks::default().has_safe_ground(land, GOOD, START)
    }

    fn start() -> Vec3 {
        feet_in(START)
    }

    /// The feet of a player in the middle of `square`, on its bottom.
    fn feet_in(square: IVec3) -> Vec3 {
        square.as_vec3() + Vec3::new(0.5, 0.0, 0.5)
    }

    /// A test world: full blocks, all with a drop by hand, up to a level in
    /// each column, and what a test puts there.
    #[derive(Resource)]
    struct Land {
        /// The highest block of a column, `None` for a column without any.
        top: fn(IVec2) -> Option<i32>,
        put: HashMap<IVec3, Collision>,
        stone: Vec<IVec3>,
        lava: Vec<IVec3>,
        fire: Vec<IVec3>,
        doors: Vec<IVec3>,
    }

    impl Land {
        fn with(top: fn(IVec2) -> Option<i32>) -> Self {
            Self {
                top,
                put: HashMap::new(),
                stone: Vec::new(),
                lava: Vec::new(),
                fire: Vec::new(),
                doors: Vec::new(),
            }
        }

        /// Flat ground, on which the spawn point is.
        fn flat() -> Self {
            Self::with(|_| Some(64))
        }

        /// Nothing but these blocks.
        fn only(blocks: impl IntoIterator<Item = IVec3>) -> Self {
            let mut land = Self::with(|_| None);
            for block in blocks {
                land.put.insert(block, Collision::FULL);
            }
            land
        }

        /// Puts a closed door on `square`. It stands for a closed fence gate too:
        /// both stop the player and count as a way through.
        fn close(&mut self, square: IVec3) {
            for half in [square, square + IVec3::Y] {
                self.put.insert(half, Collision::FULL);
                self.doors.push(half);
            }
        }
    }

    impl Ground for Land {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.collision(pos) != Collision::Passable
        }

        fn collision(&self, pos: IVec3) -> Collision {
            if let Some(&put) = self.put.get(&pos) {
                put
            } else if (self.top)(IVec2::new(pos.x, pos.z)).is_some_and(|top| pos.y <= top) {
                Collision::FULL
            } else {
                Collision::Passable
            }
        }

        fn lava_level(&self, pos: IVec3) -> Option<u8> {
            self.lava.contains(&pos).then_some(0)
        }

        fn is_fire(&self, pos: IVec3) -> bool {
            self.fire.contains(&pos)
        }

        fn drops_by_hand(&self, pos: IVec3) -> bool {
            !self.stone.contains(&pos)
        }

        fn lets_through(&self, pos: IVec3) -> bool {
            self.doors.contains(&pos)
        }

        fn start_feet(&self) -> Vec3 {
            start()
        }
    }

    /// Where the player returns in `land`, whose chunks are all made. The game
    /// makes only those around the player, so they must arrive beside theirs.
    fn returned(land: &Land) -> Arrival {
        let chunk_of = |body: Body| BlockWorld::chunk_of(body.feet.floor().as_ivec3());
        let mut search = Search::from(start(), Some(GOOD));
        let mut player = Body::at(start(), 0.0);
        loop {
            match search.look(land) {
                Found::NextChunk(body) => player = body,
                Found::Place(arrival) => {
                    let away = (chunk_of(arrival.body) - chunk_of(player)).abs();
                    assert!(away.max_element() <= 1, "arrives {away} chunks away");
                    return arrival;
                }
            }
        }
    }

    /// The blocks right under a row of `count` squares from the spawn point
    /// on, `up` blocks higher than its ground.
    fn row(from: i32, count: i32, up: i32) -> impl Iterator<Item = IVec3> {
        (from..from + count).map(move |x| START + IVec3::new(x, up - 1, 0))
    }

    /// Whether the spawn point is a good place in `land`.
    fn is_good(land: &Land) -> bool {
        returned(land).body.feet == start()
            && standing_in(land, START).is_some()
            && has_safe_ground(land)
    }

    // specification/PLAYER.md, Spawn point: the player returns at the world's
    // original spawn point itself when it is a good place.
    #[test]
    fn at_the_spawn_point_itself_when_it_is_good() {
        let place = Arrival {
            body: Body::at(start(), 0.0),
            inside: false,
        };
        assert_eq!(returned(&Land::flat()), place);
    }

    // The same rule: otherwise at the good place nearest to it, for example
    // when it is built over or dug away.
    #[test]
    fn beside_a_spawn_point_built_over_or_dug_away() {
        let mut built_over = Land::flat();
        let mut dug_away = Land::flat();
        for up in 0..3 {
            built_over
                .put
                .insert(START + IVec3::Y * up, Collision::FULL);
            dug_away
                .put
                .insert(START - IVec3::Y * (up + 1), Collision::Passable);
        }
        for (name, land) in [("built over", built_over), ("dug away", dug_away)] {
            let arrival = returned(&land);
            assert_eq!(arrival.body.feet.y, 65.0, "{name}");
            assert_eq!(arrival.body.feet.distance(start()), 1.0, "{name}");
            assert!(!arrival.inside, "{name}");
        }
    }

    // The same rule: a good place has no lava or fire in it, at the feet or
    // at the head.
    #[test]
    fn beside_lava_or_fire_on_the_spawn_point() {
        for up in [IVec3::ZERO, IVec3::Y] {
            let mut lava = Land::flat();
            lava.lava.push(START + up);
            let mut fire = Land::flat();
            fire.fire.push(START + up);
            for (name, land) in [("lava", lava), ("fire", fire)] {
                let feet = returned(&land).body.feet;
                assert_eq!(feet.distance(start()), 1.0, "{name} {up}");
            }
        }
    }

    // The same rule: it has room for the player's size, which is that of the
    // standing player.
    #[test]
    fn beside_a_spawn_point_with_only_room_to_duck() {
        let mut land = Land::flat();
        let hanging = Collision::Part {
            low: Vec3::new(0.0, 0.6, 0.0),
            high: Vec3::ONE,
        };
        land.put.insert(START + IVec3::Y, hanging);
        let body = returned(&land).body;
        assert_eq!(body.feet.distance(start()), 1.0);
        assert!(!body.ducking);
    }

    // game-mechanics/PLAYER.md, Player: death and return: at least 10 blocks
    // of safe ground around it.
    #[test]
    fn ten_blocks_of_safe_ground_are_enough_and_nine_are_not() {
        assert!(is_good(&Land::only(row(0, 11, 0))), "ten around it");
        let land = Land::only(row(0, 10, 0));
        assert!(!has_safe_ground(&land), "nine");
    }

    // specification/PLAYER.md, Spawn point: only blocks that give their drop
    // when broken by hand are safe ground. The player walks over the others.
    #[test]
    fn stone_is_no_safe_ground_but_leads_to_it() {
        let stone = START + IVec3::new(1, -1, 0);
        let mut land = Land::only(row(0, 11, 0));
        land.stone.push(stone);
        assert!(!has_safe_ground(&land));
        let mut land = Land::only(row(0, 12, 0));
        land.stone.push(stone);
        assert!(is_good(&land));
    }

    // specification/PLAYER.md, Spawn point, and game-mechanics/PLAYER.md,
    // Player: death and return: safe ground counts within 16 blocks to each
    // side.
    #[test]
    fn safe_ground_counts_up_to_sixteen_blocks_away() {
        for (stones, reached) in [(6, true), (7, false)] {
            let mut land = Land::only(row(0, stones + 11, 0));
            land.stone.extend(row(1, stones, 0));
            assert_eq!(has_safe_ground(&land), reached, "to {}", stones + 10);
        }
    }

    // The same rule: at any height.
    #[test]
    fn safe_ground_counts_far_above() {
        let turn = [IVec3::ZERO, IVec3::X, IVec3::new(1, 0, 1), IVec3::Z];
        let stairs: Vec<IVec3> = (0..28)
            .zip(turn.into_iter().cycle())
            .map(|(up, side)| START + side + IVec3::Y * (up - 1))
            .collect();
        let mut land = Land::only(stairs.clone());
        land.stone.extend(&stairs[..18]);
        assert!(has_safe_ground(&land));
    }

    // The same rule: the way stays within that distance too.
    #[test]
    fn a_way_that_goes_farther_away_does_not_count() {
        for (turn, reached) in [(16, true), (17, false)] {
            let across = (1..3).map(|z| START + IVec3::new(turn, -1, z));
            let there: Vec<IVec3> = row(0, turn + 1, 0).chain(across).collect();
            let back = row(turn - 10, 11, 0).map(|block| block + IVec3::Z * 3);
            let mut land = Land::only(there.iter().copied().chain(back));
            land.stone = there;
            assert_eq!(has_safe_ground(&land), reached, "turns at {turn}");
        }
    }

    // The same rule: one block farther on, one more block of the safe ground
    // is near enough.
    #[test]
    fn a_place_too_far_from_the_ground_does_not_spoil_the_one_beside_it() {
        let mut land = Land::only(row(0, 18, 0));
        land.stone.extend(row(0, 8, 0));
        assert_eq!(returned(&land).body.feet, start() + Vec3::X);
    }

    // The same rule: from the stone at the end there are ten blocks around
    // the player, from every other block one less. So the nearest good place
    // is the far end.
    #[test]
    fn a_place_with_too_little_ground_does_not_spoil_the_one_beside_it() {
        let mut land = Land::only(row(0, 11, 0));
        land.stone.push(START + IVec3::new(10, -1, 0));
        assert_eq!(returned(&land).body.feet, start() + Vec3::X * 10.0);
    }

    // The same rule: steps and jumps are included. A jump is 1.25 blocks
    // high, and a fall of up to 3 blocks does not hurt
    // (game-mechanics/PLAYER.md, Player: movement; Player: falls, air and
    // drowning).
    #[test]
    fn up_a_jump_and_down_a_fall_that_does_not_hurt() {
        for (up, reached) in [(2, false), (1, true), (-1, true), (-3, true), (-4, false)] {
            let land = Land::only(row(0, 1, 0).chain(row(1, 10, up)));
            let found = has_safe_ground(&land);
            assert_eq!(found, reached, "{up} up");
        }
    }

    // The same rule: a jump takes room over the player's head, and a step
    // down takes room to walk out over it.
    #[test]
    fn a_low_roof_stops_a_jump_and_a_step_down() {
        for (up, roof) in [(1, IVec3::new(0, 2, 0)), (-1, IVec3::new(1, 1, 0))] {
            let mut land = Land::only(row(0, 1, 0).chain(row(1, 10, up)));
            land.put.insert(START + roof, Collision::FULL);
            let found = has_safe_ground(&land);
            assert!(!found, "{up} up");
        }
    }

    // The same rule: jumps are part of the way, here over a gap of one block,
    // also with lava down in it.
    #[test]
    fn a_jump_crosses_a_gap_of_one_block() {
        let mut land = Land::only(row(0, 1, 0).chain(row(2, 10, 0)));
        land.lava.push(START + IVec3::new(1, -1, 0));
        assert!(has_safe_ground(&land));
    }

    // A mod may ask for no safe ground at all: then a place with no way out
    // of it is good too.
    #[test]
    fn a_place_with_no_way_out_is_good_when_no_safe_ground_is_asked_for() {
        let land = Land::only(row(0, 1, 0));
        let none = GoodPlace { ground: 0, ..GOOD };
        assert!(Walks::default().has_safe_ground(&land, none, START));
        assert!(!has_safe_ground(&land), "with ten asked for");
    }

    // The same rule, and specification/CONTROLS.md: the player cannot jump
    // over a fence (one and a half blocks high in game-mechanics/BLOCKS.md),
    // so there is no way over it, also not onto higher ground behind it.
    #[test]
    fn no_jump_crosses_a_fence_onto_higher_ground() {
        let mut land = Land::only(row(0, 2, 0).chain(row(2, 10, 1)));
        assert!(has_safe_ground(&land), "without the fence");
        land.put
            .insert(START + IVec3::X, Collision::Box { height: 1.5 });
        assert!(!has_safe_ground(&land), "over the fence");
    }

    // The same rule: wider gaps and diagonal jumps do not count.
    #[test]
    fn no_jump_crosses_a_wider_gap_or_goes_diagonally() {
        for (name, to) in [
            ("two blocks", IVec3::X * 3),
            ("diagonal", IVec3::new(1, 0, 1)),
            ("diagonal over a gap", IVec3::new(2, 0, 2)),
        ] {
            let beyond = row(0, 10, 0).map(|block| block + to);
            let land = Land::only(row(0, 1, 0).chain(beyond));
            assert!(!has_safe_ground(&land), "{name}");
        }
    }

    // The same rule: a closed wooden door and a closed fence gate count as a
    // way through.
    #[test]
    fn a_closed_door_is_a_way_through_and_a_wall_is_not() {
        let mut land = Land::only(row(0, 11, 0));
        land.close(START + IVec3::X);
        assert!(has_safe_ground(&land), "door");
        land.doors.clear();
        assert!(!has_safe_ground(&land), "wall");
    }

    // The same rule: no block in a good place would stop the player, and a
    // closed fence gate does, although it counts as a way through.
    #[test]
    fn beside_a_closed_fence_gate_on_the_spawn_point() {
        let mut land = Land::flat();
        land.close(START);
        let arrival = returned(&land);
        assert_eq!(arrival.body.feet.distance(start()), 1.0);
        assert!(!arrival.inside);
    }

    // The same rule: without going through lava or fire, also on the way
    // down.
    #[test]
    fn lava_and_fire_stop_the_way() {
        for up in [0, -2] {
            for hot in [START + IVec3::X, START + IVec3::new(1, up, 0)] {
                let blocks = || row(0, 1, 0).chain(row(1, 10, up));
                // Two squares of it, as a jump crosses one.
                let mut lava = Land::only(blocks());
                lava.lava.extend([hot, hot + IVec3::X]);
                let mut fire = Land::only(blocks());
                fire.fire.extend([hot, hot + IVec3::X]);
                for (name, land) in [("lava", lava), ("fire", fire)] {
                    let found = has_safe_ground(&land);
                    assert!(!found, "{name} at {hot}, {up} up");
                }
            }
        }
    }

    // The same rule: the nearest place counts, also where the chunk of the
    // spawn point has one that is farther away.
    #[test]
    fn the_nearest_place_can_lie_in_the_next_chunk() {
        // Rock up to the world's top around the spawn point, from one block
        // west of its chunk to four blocks east of it.
        let land = Land::with(|column| {
            Some(if (-1..=4).contains(&column.x) {
                HIGHEST_LEVEL
            } else {
                64
            })
        });
        assert_eq!(returned(&land).body.feet, start() - Vec3::X * 2.0);
    }

    // The same rule: also when it is chunks away.
    #[test]
    fn the_nearest_place_can_be_far_away() {
        let land = Land::with(|column| {
            let in_rock = column.x.abs() < 40 && column.y.abs() < 40;
            Some(if in_rock { HIGHEST_LEVEL } else { 64 })
        });
        assert_eq!(returned(&land).body.feet, start() + Vec3::Z * 32.0);
    }

    // The same rule, and game-mechanics/PLAYER.md, Player: death and return:
    // the search goes at most 8 chunks to each side.
    #[test]
    fn a_place_eight_chunks_away_is_found_and_one_farther_away_is_not() {
        const EIGHT: i32 = 8 * CHUNK_WIDTH;
        const NINE: i32 = 9 * CHUNK_WIDTH;
        let near = Land::with(|column| (column.x >= EIGHT).then_some(64));
        assert_eq!(returned(&near).body.feet, start() + Vec3::X * EIGHT as f32);
        let far = Land::with(|column| (column.x >= NINE).then_some(64));
        assert_eq!(returned(&far).body.feet, start());
    }

    // The same rule: with no good place in reach, the player returns at the
    // spawn point itself, inside a block when one is there.
    #[test]
    fn at_the_spawn_point_when_there_is_no_good_place_at_all() {
        let body = Body::at(start(), 0.0);
        let empty = Land::only([]);
        let inside = false;
        assert_eq!(returned(&empty), Arrival { body, inside });
        let blocked = Land::only([START]);
        let inside = true;
        assert_eq!(returned(&blocked), Arrival { body, inside });
    }

    // AGENTS.md rule 35: when the script fails, nothing is looked for.
    #[test]
    fn at_the_spawn_point_when_the_script_failed() {
        let mut land = Land::flat();
        land.put.insert(START, Collision::FULL);
        let place = Arrival {
            body: Body::at(start(), 0.0),
            inside: true,
        };
        let mut search = Search::from(start(), None);
        assert_eq!(search.look(&land), Found::Place(place));
    }

    // The good place of these tests is the one of the script.
    #[test]
    fn the_script_says_what_a_good_place_is() {
        let good = ReturningScript::default().good_place();
        assert_eq!(good, Ok(Some(GOOD)));
    }

    // The safe fall here is the one of the script that hurts the player.
    #[test]
    fn the_safe_fall_is_the_highest_that_does_not_hurt() {
        let mut script = FallsScript::default();
        let mut damage = |blocks| script.fall(blocks).ok().flatten();
        assert_eq!(damage(GOOD.fall), Some(0.0));
        assert_eq!(damage(GOOD.fall + 1.0), Some(1.0));
    }
}

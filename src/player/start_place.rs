//! Where a player who returns after death comes back at the world's original
//! spawn point (`specification/PLAYER.md`, Spawn point): at that point itself
//! when it is a good place, and otherwise at the good place nearest to it.
//!
//! A place shows only on land that is made, and the nearest good one can lie
//! beyond the chunks around the spawn point. So the [`Search`] goes from chunk
//! to chunk, the nearest first, and the player who returns goes with it
//! (`super::death`), which makes the land there.

use std::collections::{HashSet, VecDeque};

use bevy::prelude::*;

use super::ground::Ground;
use super::movement::{Body, JUMP_HEIGHT, in_fire, in_lava};
use super::return_place::{Arrival, fits, ground_under};
use crate::world::block_world::{BlockWorld, CHUNK_WIDTH, HIGHEST_LEVEL, LOWEST_LEVEL};

/// How many blocks of safe ground there are at least around a good place
/// (`game-mechanics/PLAYER.md`, Player: death and return).
const SAFE_GROUND: usize = 10;

/// The highest fall that does no damage, in blocks (`game-mechanics/PLAYER.md`,
/// Player: falls, air and drowning). What a fall does is in the script
/// `data/scripts/core/falls.lua`.
const SAFE_FALL: f32 = 3.0;

/// How many chunks from the one of the spawn point the search goes at most,
/// to each side. The spec gives no limit; without one, a world without any
/// good place would never let the player return.
const FARTHEST: i32 = 8;

/// The four ways to walk out of a square.
const SIDES: [IVec3; 4] = [IVec3::X, IVec3::Z, IVec3::NEG_X, IVec3::NEG_Z];

/// The search for the good place nearest to the spawn point. The player is in
/// the chunk that is looked at next.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Search {
    start: Vec3,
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
    /// The search around the spawn point `start`, where the player has to be
    /// for the first [`Search::look`].
    pub fn from(start: Vec3) -> Self {
        let middle = BlockWorld::chunk_of(start.floor().as_ivec3());
        let mut ahead: Vec<(f32, IVec2)> = (-FARTHEST..=FARTHEST)
            .flat_map(|z| (-FARTHEST..=FARTHEST).map(move |x| middle + IVec2::new(x, z)))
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
            ahead,
            best: None,
        }
    }

    /// Looks at the chunk the player is in, whose land and the land of the
    /// eight chunks around it are made. Without any good place in reach the
    /// player returns at the spawn point itself. A player who returns in
    /// another chunk goes there first, as its land may not be made any more.
    pub fn look(&mut self, world: &impl Ground) -> Found {
        let looked = self.ahead.pop().map(|(_, chunk)| {
            self.best = nearest_in(world, chunk, self.start, self.best).or(self.best);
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
}

/// The good place in `chunk` nearest to `start`, with its distance, squared;
/// `None` when there is none nearer than `best`.
fn nearest_in(
    world: &impl Ground,
    chunk: IVec2,
    start: Vec3,
    best: Option<(f32, Body)>,
) -> Option<(f32, Body)> {
    let nearest = best.map_or(f32::INFINITY, |(distance, _)| distance);
    let mut places: Vec<(f32, IVec3, Body)> = BlockWorld::chunk_columns(chunk)?
        .into_iter()
        .flat_map(|column| {
            (LOWEST_LEVEL + 1..=HIGHEST_LEVEL + 1).map(move |y| IVec3::new(column.x, y, column.y))
        })
        .filter_map(|square| {
            let body = standing_in(world, square)?;
            Some((body.feet.distance_squared(start), square, body))
        })
        .filter(|&(distance, ..)| distance < nearest)
        .collect();
    places.sort_by(|(a, ..), (b, ..)| a.total_cmp(b));
    let mut too_little = HashSet::new();
    places
        .into_iter()
        .find(|(_, square, _)| has_safe_ground(world, *square, &mut too_little))
        .map(|(distance, _, body)| (distance, body))
}

/// The body of a player who stands in the middle of `square`; `None` where no
/// ground is right under it, a block is in the way, or lava or fire is.
fn standing_in(world: &impl Ground, square: IVec3) -> Option<Body> {
    let body = Body::at(ground_under(world, square)?, 0.0);
    is_free(world, &body).then_some(body)
}

/// Whether neither a block nor lava nor fire is where `body` is.
fn is_free(world: &impl Ground, body: &Body) -> bool {
    fits(world, body)
        && !in_lava(body, |pos| world.lava_level(pos))
        && !in_fire(body, |pos| world.is_fire(pos))
}

/// Whether the player who stands in `place` can walk to enough blocks of safe
/// ground around it. The block under the place itself does not count.
///
/// The squares in `too_little` are known to have too little, and so are, once
/// this place turns out to, all that can be walked to from it: nobody gets
/// farther from there. So a large floor of stone is walked over only once.
fn has_safe_ground(world: &impl Ground, place: IVec3, too_little: &mut HashSet<IVec3>) -> bool {
    if too_little.contains(&place) {
        return false;
    }
    let is_safe = |square: IVec3| world.drops_by_hand(square - IVec3::Y);
    let mut seen = HashSet::from([place]);
    let mut ahead = VecDeque::from([place]);
    let mut safe = 0;
    while let Some(square) = ahead.pop_front() {
        for next in walked_to(world, square) {
            if !seen.insert(next) {
                continue;
            }
            safe += usize::from(is_safe(next));
            if safe >= SAFE_GROUND {
                return true;
            }
            ahead.push_back(next);
        }
    }
    // For the squares around it the place itself is safe ground too.
    if safe + usize::from(is_safe(place)) < SAFE_GROUND {
        too_little.extend(seen);
    }
    false
}

/// The squares that a player who stands in `square` gets to on foot, beside
/// it or one farther across a gap: on the same level, up a jump, or down a
/// fall that does not hurt.
fn walked_to(world: &impl Ground, square: IVec3) -> Vec<IVec3> {
    let Some(from) = standing_in(world, square) else {
        return Vec::new();
    };
    let at = |feet: Vec3, y: f32| Body::at(feet.with_y(y), 0.0);
    let lowest = -SAFE_FALL.ceil() as i32;
    let highest = JUMP_HEIGHT.ceil() as i32;
    SIDES
        .into_iter()
        .flat_map(|side| [side, side * 2])
        .flat_map(|step| (lowest..=highest).map(move |up| square + step + IVec3::Y * up))
        .filter(|&next| {
            let Some(to) = standing_in(world, next) else {
                return false;
            };
            let rise = to.feet.y - from.feet.y;
            // The room over what lies between, also over a gap.
            let between = (from.feet + to.feet) / 2.0;
            if !is_free(world, &at(between, from.feet.y.max(to.feet.y))) {
                return false;
            }
            if rise > 0.0 {
                // Up over where they stand, then across.
                rise <= JUMP_HEIGHT && is_free(world, &at(from.feet, to.feet.y))
            } else {
                // Across, then down past every block on the way.
                let levels = (-rise).ceil() as i32;
                -rise <= SAFE_FALL
                    && (0..levels)
                        .all(|down| is_free(world, &at(to.feet, from.feet.y - down as f32)))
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

    /// The square of the spawn point in these tests, and its feet.
    const START: IVec3 = IVec3::new(0, 65, 8);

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
    }

    impl Land {
        fn with(top: fn(IVec2) -> Option<i32>) -> Self {
            Self {
                top,
                put: HashMap::new(),
                stone: Vec::new(),
                lava: Vec::new(),
                fire: Vec::new(),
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

        fn start_feet(&self) -> Vec3 {
            start()
        }
    }

    /// Where the player returns in `land`, whose chunks are all made. The game
    /// makes only those around the player, so they must arrive beside theirs.
    fn returned(land: &Land) -> Arrival {
        let chunk_of = |body: Body| BlockWorld::chunk_of(body.feet.floor().as_ivec3());
        let mut search = Search::from(start());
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
            && has_safe_ground(land, START, &mut HashSet::new())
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
        assert!(!has_safe_ground(&land, START, &mut HashSet::new()), "nine");
    }

    // specification/PLAYER.md, Spawn point: only blocks that give their drop
    // when broken by hand are safe ground. The player walks over the others.
    #[test]
    fn stone_is_no_safe_ground_but_leads_to_it() {
        let stone = START + IVec3::new(1, -1, 0);
        let mut land = Land::only(row(0, 11, 0));
        land.stone.push(stone);
        assert!(!has_safe_ground(&land, START, &mut HashSet::new()));
        let mut land = Land::only(row(0, 12, 0));
        land.stone.push(stone);
        assert!(is_good(&land));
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
            let found = has_safe_ground(&land, START, &mut HashSet::new());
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
            let found = has_safe_ground(&land, START, &mut HashSet::new());
            assert!(!found, "{up} up");
        }
    }

    // The same rule: jumps are part of the way, here over a gap of one block,
    // also with lava down in it.
    #[test]
    fn a_jump_crosses_a_gap_of_one_block() {
        let mut land = Land::only(row(0, 1, 0).chain(row(2, 10, 0)));
        land.lava.push(START + IVec3::new(1, -1, 0));
        assert!(has_safe_ground(&land, START, &mut HashSet::new()));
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
                    let found = has_safe_ground(&land, START, &mut HashSet::new());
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

    // Our choice where the spec says nothing: with no good place far and
    // wide, the player returns at the spawn point itself, inside a block when
    // one is there.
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

    // The safe fall here is the one of the script that hurts the player.
    #[test]
    fn the_safe_fall_is_the_highest_that_does_not_hurt() {
        let mut script = FallsScript::default();
        let mut damage = |blocks| script.fall(blocks).ok().flatten();
        assert_eq!(damage(SAFE_FALL), Some(0.0));
        assert_eq!(damage(SAFE_FALL + 1.0), Some(1.0));
    }
}

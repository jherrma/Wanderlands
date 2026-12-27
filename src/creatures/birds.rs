//! The birds that live in the trees (`specification/BIRDS.md`,
//! `game-mechanics/BIRDS.md`). Day birds appear at dawn, and at the start of a new
//! world, on the leaves of trees near a player and leave at dusk; now and then an owl appears at dusk and
//! leaves at dawn. A bird sits for a while and then flies to
//! another seat; it flies off when a player comes close, when it is hurt and
//! when its seat is gone. One that finds no other seat flies away.
//!
//! Birds move by the rules here alone: they do not walk, fall or look for ways,
//! until they die. They sit in the middle of the top of a block of leaves and
//! fly in straight lines through free air.
//!
//! When they are heard is in [`super::calling`].

use bevy::math::ops;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::appearing::Appearing;
use super::body::{CreatureBody, has_room, squares_in, yaw_along};
use super::draws::{CreatureDraws, Draws};
use super::gait::Stride;
use super::ground::CreatureWorld;
use super::health::{Dying, Vitals};
use super::kinds::{CreatureKind, Flier, Form, all, kind};
use super::spawning::{Spawning, spawning};
use super::{Asleep, Creature, CreatureBundle, Number, creature};
use crate::blocks::breaking::{LAVA_ID, WATER_ID};
use crate::blocks::kinds::leaves;
use crate::combat::damage::Health;
use crate::day_night::{PlayTime, day};
use crate::fire::FIRE_ID;
use crate::player::movement::Body;
use crate::tick::TICKS_PER_SECOND;

const SECOND: u32 = TICKS_PER_SECOND as u32;

/// The least and the most ticks a bird sits: 5 to 20 seconds.
const SITS: (u32, u32) = (5 * SECOND, 20 * SECOND);
/// How far away the next seat may be, in blocks.
const NEXT_SEAT: f32 = 16.0;
/// How far a bird flies in a tick: 6 blocks per second.
const SPEED: f32 = 6.0 / TICKS_PER_SECOND as f32;
/// It flies off from a player who is this near, in blocks.
const SHY: f32 = 4.0;
/// A bird that leaves is gone this far from every player, in blocks.
const GONE: f32 = 32.0;

/// How often a day bird is due at dawn while there are too few: every second
/// on average, so that they come one after another. No spec gives it.
const DUE_ONE_IN: u32 = SECOND;
/// How many random columns are tried for a bird that is due. No rule of the
/// game: it ends the search where there are hardly any trees.
const COLUMNS_TRIED: u32 = 64;
/// How high above the higher of two seats a bird flies where the straight way
/// is not free, in blocks, tried in this order. No rule of the game.
const OVER: [f32; 3] = [2.0, 4.0, 8.0];
/// How many seats a bird looks for a way to before it counts as having found
/// none. No rule of the game: it ends the search where all ways are blocked.
const WAYS_TRIED: usize = 48;
/// The distance between the places looked at on a way, in blocks. A bird is
/// smaller than that, so no block fits between two of them unseen that it
/// would meet for more than a corner.
const LOOKS_EVERY: f32 = 0.125;

/// What a bird does now.
#[derive(Debug, Clone, PartialEq)]
enum Doing {
    /// It sits, for so many ticks more.
    Sits(u32),
    /// It flies to the last of these places, the next one first.
    Flies(Vec<Vec3>),
    /// It flies away for good, in this direction (its turn, in radians).
    Leaves(f32),
}

/// A bird.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Bird {
    doing: Doing,
    /// The ticks until it leaves, once the time of day has come for that.
    leaves_in: Option<u32>,
}

impl Bird {
    fn new(draws: &mut Draws) -> Self {
        Self {
            doing: Doing::Sits(draws.between(SITS)),
            leaves_in: None,
        }
    }

    /// Whether it sits.
    pub fn sits(&self) -> bool {
        matches!(self.doing, Doing::Sits(_))
    }
}

/// What the time of day means for a bird.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Time {
    /// It is about. At the beginning of that time birds of its kind appear.
    Active { appears: bool },
    /// It leaves within this many ticks.
    Leaving(u32),
    /// It is gone, or leaves at once.
    Over,
}

/// What the tick of the day `tick` means for birds like `flier`: those of the
/// day come at dawn and leave at dusk, those of the night the other way round
/// (`game-mechanics/LIGHT.md`, Sky light and time of day).
fn time_for(flier: Flier, tick: u32) -> Time {
    let day = day();
    let (comes, goes) = if flier.by_night {
        (day.dusk_at, day.dawn_at())
    } else {
        (day.dawn_at(), day.dusk_at)
    };
    let since = |start: u32| (tick % day.lasts + day.lasts - start) % day.lasts;
    let (coming, going) = (since(comes), since(goes));
    if going < day.twilight_lasts {
        Time::Leaving(day.twilight_lasts - going)
    } else if coming < going {
        Time::Active {
            appears: coming < day.twilight_lasts,
        }
    } else {
        Time::Over
    }
}

/// Whether a bird of the sizes `form` can be at `feet`: in free air.
fn is_free<W: CreatureWorld>(world: &W, form: Form, feet: Vec3) -> bool {
    let area = CreatureBody::at(form, feet, 0.0).creature_box();
    has_room(area, |pos| world.collision(pos))
        && squares_in(area).all(|pos| {
            world.is_loaded(pos)
                && !matches!(world.block_id(pos), Some(WATER_ID | LAVA_ID | FIRE_ID))
        })
}

/// Whether a bird can fly straight from `from` to `to`.
fn is_way_free<W: CreatureWorld>(world: &W, form: Form, from: Vec3, to: Vec3) -> bool {
    let looks = (from.distance(to) / LOOKS_EVERY).ceil().max(1.0) as u32;
    (1..=looks).all(|look| is_free(world, form, from.lerp(to, look as f32 / looks as f32)))
}

/// The way from `from` to `to`: straight, or over what stands between.
fn way_to<W: CreatureWorld>(world: &W, form: Form, from: Vec3, to: Vec3) -> Option<Vec<Vec3>> {
    if is_way_free(world, form, from, to) {
        return Some(vec![to]);
    }
    OVER.into_iter().find_map(|over| {
        let top = from.midpoint(to).with_y(from.y.max(to.y) + over);
        let free = is_way_free(world, form, from, top) && is_way_free(world, form, top, to);
        free.then(|| vec![top, to])
    })
}

/// The seat on the highest block of `column`, if that is a block of leaves
/// with room above it for a bird of the sizes `form`.
fn seat_in<W: CreatureWorld>(world: &W, form: Form, column: IVec2) -> Option<Vec3> {
    let at = |y: i32| IVec3::new(column.x, y, column.y);
    if !world.is_loaded(at(world.lowest())) {
        return None;
    }
    let top = (world.lowest()..=world.highest_in(column))
        .rev()
        .find(|&y| world.block_id(at(y)).is_some())?;
    let seat = at(top).as_vec3() + Vec3::new(0.5, 1.0, 0.5);
    (world.block_id(at(top)) == Some(leaves::ID) && is_free(world, form, seat)).then_some(seat)
}

/// Whether a bird with its feet at `feet` sits on leaves.
fn is_on_leaves<W: CreatureWorld>(world: &W, feet: Vec3) -> bool {
    let below = (feet - Vec3::Y * 0.01).floor().as_ivec3();
    world.block_id(below) == Some(leaves::ID)
}

/// Whether one of `players` is within `far` blocks of `place`.
fn is_near(players: &[Vec3], place: Vec3, far: f32) -> bool {
    let mut apart = players.iter().map(|player| player.distance_squared(place));
    apart.any(|apart| apart <= far * far)
}

/// The way to another seat within [`NEXT_SEAT`] of `from`, a random one, away
/// from `players`; `None` where there is none that the bird can fly to.
fn next_seat<W: CreatureWorld>(
    world: &W,
    form: Form,
    from: Vec3,
    players: &[Vec3],
    draws: &mut Draws,
) -> Option<Vec<Vec3>> {
    // Every column around, from a random one on, in an order that jumps about:
    // the step and the number of columns have no common divisor.
    const REACH: i32 = NEXT_SEAT as i32;
    const ACROSS: u32 = 2 * NEXT_SEAT as u32 + 1;
    const STEP: u32 = 577;
    let first = draws.below(ACROSS * ACROSS);
    let own = from.floor().as_ivec3().xz();
    let seats = (0..ACROSS * ACROSS).filter_map(|n| {
        let at = (first + n * STEP) % (ACROSS * ACROSS);
        let column = own + IVec2::new((at % ACROSS) as i32 - REACH, (at / ACROSS) as i32 - REACH);
        if column == own {
            return None;
        }
        let seat = seat_in(world, form, column)?;
        let good = seat.distance(from) <= NEXT_SEAT && !is_near(players, seat, SHY);
        good.then_some(seat)
    });
    let mut ways = seats.take(WAYS_TRIED);
    ways.find_map(|seat| way_to(world, form, from, seat))
}

/// What a tick of a bird reads and changes.
type Flying = (
    Entity,
    &'static Number,
    &'static Creature,
    &'static mut CreatureBody,
    &'static mut Stride,
    &'static Vitals,
    Option<&'static mut Bird>,
    Has<Asleep>,
);

/// One tick of every living bird.
pub(super) fn live_as_birds<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    time: Option<Res<PlayTime>>,
    draws: Option<Res<CreatureDraws>>,
    players: Query<(&Body, Option<&Health>)>,
    mut birds: Query<Flying, Without<Dying>>,
) {
    let Some(draws) = draws else { return };
    let tick = time.map_or(0, |time| time.time_of_day());
    let players = places_of(&players);
    for (entity, &number, creature, mut body, mut stride, vitals, bird, asleep) in &mut birds {
        let Some((kind, flier)) = kind(creature.kind).and_then(|it| Some((it, it.flies?))) else {
            continue;
        };
        let draws = &mut draws.of_its_own("creatures/flying", number);
        let time = time_for(flier, tick);
        if asleep {
            // Nobody sees it fly off.
            if time == Time::Over && !is_near(&players, body.feet, GONE) {
                commands.entity(entity).despawn();
            }
            continue;
        }
        let Some(mut bird) = bird else {
            commands.entity(entity).insert(Bird::new(draws));
            continue;
        };
        body.before = body.feet;
        body.yaw_before = body.yaw;
        body.vertical_speed = 0.0;
        body.on_ground = false;

        let leaves = is_due_to_leave(&mut bird, time, draws);
        if leaves && !matches!(bird.doing, Doing::Leaves(_)) {
            bird.doing = leave(body.feet, &players, draws);
        }
        if let Doing::Sits(ticks) = &mut bird.doing {
            *ticks = ticks.saturating_sub(1);
            let restless = *ticks == 0;
            let driven_off = vitals.is_hurt()
                || !is_on_leaves(&*world, body.feet)
                || is_near(&players, body.feet, SHY);
            if restless || driven_off {
                let way = next_seat(&*world, kind.grown, body.feet, &players, draws);
                bird.doing = match way {
                    Some(way) => Doing::Flies(way),
                    None if driven_off => leave(body.feet, &players, draws),
                    None => Doing::Sits(draws.between(SITS)),
                };
            }
        }
        let next = match &mut bird.doing {
            Doing::Sits(_) => None,
            Doing::Flies(way) => match way.first().copied() {
                Some(place) => {
                    let to = body.feet.move_towards(place, SPEED);
                    if to == place {
                        way.remove(0);
                    }
                    Some(to).filter(|&to| is_free(&*world, kind.grown, to))
                }
                None => None,
            },
            Doing::Leaves(turn) => {
                if !is_near(&players, body.feet, GONE) {
                    commands.entity(entity).despawn();
                    continue;
                }
                away(&*world, kind.grown, body.feet, turn, draws)
            }
        };
        if let Some(to) = next {
            let by = to - body.feet;
            body.feet = to;
            if let Some(ahead) = by.xz().try_normalize() {
                body.yaw = yaw_along(ahead);
            }
            stride.tick(by.length());
        } else {
            stride.tick(0.0);
        }
        // It has arrived, or a block is in its way.
        let landed = matches!(&bird.doing, Doing::Flies(way) if way.is_empty());
        if landed && is_on_leaves(&*world, body.feet) {
            bird.doing = Doing::Sits(draws.between(SITS));
        } else if landed || (next.is_none() && matches!(bird.doing, Doing::Flies(_))) {
            let way = next_seat(&*world, kind.grown, body.feet, &players, draws);
            bird.doing = match way {
                Some(way) => Doing::Flies(way),
                None => leave(body.feet, &players, draws),
            };
        }
        let form = if bird.sits() {
            kind.grown
        } else {
            flier.flying
        };
        if body.form != form {
            body.form = form;
        }
    }
}

/// Where the players who are alive stand.
fn places_of(players: &Query<(&Body, Option<&Health>)>) -> Vec<Vec3> {
    players
        .iter()
        .filter(|(_, health)| !health.is_some_and(Health::is_gone))
        .map(|(body, _)| body.feet)
        .collect()
}

/// Whether `bird` leaves in this tick, at the time of day `time`: at a random
/// moment of the time it has for that.
fn is_due_to_leave(bird: &mut Bird, time: Time, draws: &mut Draws) -> bool {
    match time {
        Time::Active { .. } => {
            bird.leaves_in = None;
            false
        }
        Time::Leaving(within) => {
            let ticks = bird.leaves_in.get_or_insert_with(|| draws.below(within));
            let due = *ticks == 0;
            *ticks = ticks.saturating_sub(1);
            due
        }
        Time::Over => true,
    }
}

/// A bird at `feet` starts to fly away, from the nearest of `players`.
fn leave(feet: Vec3, players: &[Vec3], draws: &mut Draws) -> Doing {
    let nearest = players.iter().min_by(|a, b| {
        let apart = |player: &Vec3| player.distance_squared(feet);
        apart(a).total_cmp(&apart(b))
    });
    let from = nearest.and_then(|player| (feet - player).xz().try_normalize());
    Doing::Leaves(from.map_or_else(|| draws.yaw(), yaw_along))
}

/// Where a bird that flies away in the direction `turn` gets to from `feet` in
/// a tick: on and a little up, straight up over what is in its way, or, where
/// that is not free either, nowhere, and it takes another direction.
fn away<W: CreatureWorld>(
    world: &W,
    form: Form,
    feet: Vec3,
    turn: &mut f32,
    draws: &mut Draws,
) -> Option<Vec3> {
    let (sin, cos) = ops::sin_cos(*turn);
    let on = Vec3::new(-sin, 0.35, -cos).normalize_or_zero() * SPEED;
    let free = [on, Vec3::Y * SPEED]
        .into_iter()
        .map(|by| feet + by)
        .find(|&to| is_free(world, form, to));
    if free.is_none() {
        *turn = draws.yaw();
    }
    free
}

/// How many birds that are about by night, or by day, are around `player`.
fn birds_near(
    birds: &Query<(&Creature, &CreatureBody)>,
    by_night: bool,
    (player, rules): (Vec3, &Spawning),
) -> usize {
    let near = birds.iter().filter(|(creature, body)| {
        let flier = kind(creature.kind).and_then(|kind| kind.flies);
        flier.is_some_and(|flier| flier.by_night == by_night)
            && body.feet.distance(player) <= rules.birds_appear.1 as f32
    });
    near.count()
}

/// The kinds that appear at the tick of the day `tick` and are about by night,
/// or by day. While `world_starts` those that are about then appear at any time.
fn kinds_that_appear(by_night: bool, tick: u32, world_starts: bool) -> Vec<&'static CreatureKind> {
    let appears = |kind: &&CreatureKind| {
        kind.flies.is_some_and(|flier| {
            let time = time_for(flier, tick);
            flier.by_night == by_night
                && matches!(time, Time::Active { appears } if appears || world_starts)
        })
    };
    all().iter().copied().filter(appears).collect()
}

/// A bird of one of `kinds` on a seat around `player`; `None` where a search
/// finds none.
fn newcomer<W: CreatureWorld>(
    world: &W,
    kinds: &[&'static CreatureKind],
    (player, rules): (Vec3, &Spawning),
    draws: &mut Draws,
) -> Option<(CreatureBundle, Bird)> {
    let kind = draws.pick(kinds)?;
    let (nearest, farthest) = rules.birds_appear;
    let across = 2 * farthest + 1;
    let seat = (0..COLUMNS_TRIED).find_map(|_| {
        let away = IVec2::new(draws.below(across) as i32, draws.below(across) as i32);
        let column = player.floor().as_ivec3().xz() + away - IVec2::splat(farthest as i32);
        let seat = seat_in(world, kind.grown, column)?;
        let apart = seat.distance(player);
        (nearest as f32..=farthest as f32)
            .contains(&apart)
            .then_some(seat)
    })?;
    Some((creature(kind, false, seat, draws.yaw()), Bird::new(draws)))
}

/// Day birds appear at dawn, one after another, in the trees around each player
/// who has too few of them near. In a new world they appear in the same way
/// from its start, for as long as a dawn lasts.
pub(super) fn day_birds_appear<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    time: Option<Res<PlayTime>>,
    draws: Option<ResMut<CreatureDraws>>,
    appearing: Res<Appearing>,
    players: Query<(&Body, Option<&Health>)>,
    birds: Query<(&Creature, &CreatureBody)>,
) {
    let (Some(mut draws), Some(rules)) = (draws, spawning()) else {
        return;
    };
    let draws = &mut draws.birds;
    let (tick, played) = time.map_or((0, 0), |time| (time.time_of_day(), time.ticks));
    let world_starts = appearing.in_new_world && played < u64::from(day().twilight_lasts);
    let kinds = kinds_that_appear(false, tick, world_starts);
    if kinds.is_empty() {
        return;
    }
    for player in places_of(&players) {
        if birds_near(&birds, false, (player, rules)) >= rules.day_birds as usize
            || !draws.one_in(DUE_ONE_IN)
        {
            continue;
        }
        if let Some(bird) = newcomer(&*world, &kinds, (player, rules), draws) {
            commands.spawn(bird);
        }
    }
}

/// How many ticks are left of the dusk that `tick` is in, `None` at any other
/// time.
fn left_of_dusk(tick: u32) -> Option<u32> {
    let day = day();
    let since = (tick % day.lasts).checked_sub(day.dusk_at)?;
    day.twilight_lasts
        .checked_sub(since)
        .filter(|&left| left > 0)
}

/// For each player whether an owl comes for them in this dusk, and in how many
/// ticks: decided once, at a random moment of the dusk.
#[derive(Debug, Default)]
pub(super) struct OwlsDue(HashMap<Entity, Option<u32>>);

/// At dusk an owl may appear in a tree around each player who has none near.
/// Where a dusk is not whole, as after a load, the chance is that share of it, so
/// that leaving and entering the world again gives no more owls.
pub(super) fn owls_appear<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    time: Option<Res<PlayTime>>,
    draws: Option<ResMut<CreatureDraws>>,
    mut due: Local<OwlsDue>,
    players: Query<(Entity, &Body, Option<&Health>)>,
    birds: Query<(&Creature, &CreatureBody)>,
) {
    let (Some(mut draws), Some(rules)) = (draws, spawning()) else {
        return;
    };
    let draws = &mut draws.owls;
    let tick = time.map_or(0, |time| time.time_of_day());
    let Some(left) = left_of_dusk(tick) else {
        due.0.clear();
        return;
    };
    let kinds = kinds_that_appear(true, tick, false);
    let owl_one_in = rules.owl_one_in.saturating_mul(day().twilight_lasts);
    for (entity, body, health) in &players {
        let due = due.0.entry(entity).or_insert_with(|| {
            let comes = draws.below(owl_one_in) < left;
            comes.then(|| draws.below(left))
        });
        match due {
            Some(ticks) if *ticks > 0 => *ticks -= 1,
            Some(_) if birds_near(&birds, true, (body.feet, rules)) > 0 => *due = None,
            Some(_) if !health.is_some_and(Health::is_gone) => {
                // It looks for a tree until the dusk is over.
                if let Some(owl) = newcomer(&*world, &kinds, (body.feet, rules), draws) {
                    commands.spawn(owl);
                    *due = None;
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;

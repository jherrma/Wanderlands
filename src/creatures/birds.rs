//! The birds that live in the trees (`specification/BIRDS.md`,
//! `game-mechanics/BIRDS.md`). How they live is said by the script
//! `data/scripts/core/birds.lua` ([`crate::scripting::birds`]): when they come
//! and leave, how long they sit, what drives them off and where they go then.
//! It is asked only when something is to be decided. Here is found out what it
//! asks, the ticks are counted, seats and ways are looked for, and the birds are
//! moved.
//!
//! They do not walk, fall or look for ways as other creatures do, until they
//! die. They sit in the middle of the top of a block and fly in straight lines
//! through free air.
//!
//! When they are heard is in [`super::calling`].

use bevy::math::ops;
use bevy::platform::collections::HashMap;
use bevy::platform::collections::hash_map::Entry;
use bevy::prelude::*;

use super::appearing::Appearing;
use super::body::{CreatureBody, has_room, squares_in, yaw_along};
use super::draws::{CreatureDraws, Draws};
use super::gait::Stride;
use super::ground::CreatureWorld;
use super::health::{Dying, Vitals};
use super::kinds::{CreatureKind, Form, all, in_a_tick, kind};
use super::{Asleep, Creature, CreatureBundle, Number, creature};
use crate::blocks::breaking::{LAVA_ID, WATER_ID};
use crate::combat::damage::Health;
use crate::day_night::{PlayTime, day};
use crate::fire::FIRE_ID;
use crate::messages::MessageLog;
use crate::player::movement::Body;
use crate::scripting::birds::{AroundBird, BirdRules, BirdScript, Drawing, Next, Trees, Why};
use crate::scripting::stopped::answer;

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
    /// One that begins to sit for `ticks` ticks.
    fn sitting(ticks: u32) -> Self {
        Self {
            doing: Doing::Sits(ticks),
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
    /// It is about. Birds of its kind appear for so many ticks more.
    Active { comes_for: u32 },
    /// It leaves within this many ticks.
    Leaving(u32),
    /// It is gone, or leaves at once.
    Over,
}

/// What the tick of the day `tick` means for the birds of the night, or for
/// those of the day.
fn time_for(rules: &BirdRules, by_night: bool, tick: u32) -> Time {
    let lasts = day().lasts;
    let times = if by_night {
        rules.by_night
    } else {
        rules.by_day
    };
    let since = |start: u32| (tick % lasts + lasts - start) % lasts;
    let (coming, going) = (since(times.comes_at), since(times.goes_at));
    if going < times.goes_for {
        Time::Leaving(times.goes_for - going)
    } else if coming < going {
        Time::Active {
            comes_for: times.comes_for.saturating_sub(coming),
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

/// The seat on the highest block of `column`, if that is a block `on` which birds
/// sit, with room above it for one of the sizes `form`.
fn seat_in<W: CreatureWorld>(world: &W, on: &str, form: Form, column: IVec2) -> Option<Vec3> {
    let at = |y: i32| IVec3::new(column.x, y, column.y);
    if !world.is_loaded(at(world.lowest())) {
        return None;
    }
    let top = (world.lowest()..=world.highest_in(column))
        .rev()
        .find(|&y| world.block_id(at(y)).is_some())?;
    let seat = at(top).as_vec3() + Vec3::new(0.5, 1.0, 0.5);
    (world.block_id(at(top)) == Some(on) && is_free(world, form, seat)).then_some(seat)
}

/// Whether a bird with its feet at `feet` sits `on` a block of that id.
fn is_seat<W: CreatureWorld>(world: &W, on: &str, feet: Vec3) -> bool {
    let below = (feet - Vec3::Y * 0.01).floor().as_ivec3();
    world.block_id(below) == Some(on)
}

/// Whether one of `players` is within `far` blocks of `place`.
fn is_near(players: &[Vec3], place: Vec3, far: f32) -> bool {
    let mut apart = players.iter().map(|player| player.distance_squared(place));
    apart.any(|apart| apart <= far * far)
}

/// What the script of the birds asks about one of them and wants of it.
struct Around<'a, W> {
    world: &'a W,
    seats_on: &'a str,
    form: Form,
    feet: Vec3,
    /// Where the players who are alive stand.
    players: &'a [Vec3],
    draws: &'a mut Draws,
    /// The way to the seat found last.
    way: Vec<Vec3>,
}

impl<W> Drawing for Around<'_, W> {
    fn whole(&mut self, least: u32, most: u32) -> u32 {
        self.draws.between((least, most))
    }

    fn direction(&mut self) -> f32 {
        self.draws.yaw()
    }
}

impl<W: CreatureWorld> AroundBird for Around<'_, W> {
    fn away(&self) -> Option<f32> {
        let nearest = self.players.iter().min_by(|a, b| {
            let apart = |player: &Vec3| player.distance_squared(self.feet);
            apart(a).total_cmp(&apart(b))
        });
        let from = nearest.and_then(|player| (self.feet - player).xz().try_normalize());
        from.map(yaw_along)
    }

    fn seat(&mut self, within: u32, apart: f32) -> bool {
        // Every column around, from a random one on, in an order that jumps
        // about: the step is a prime number, greater than any distance across.
        const STEP: u32 = 577;
        let (world, form, from) = (self.world, self.form, self.feet);
        let (reach, across) = (within as i32, 2 * within + 1);
        let first = self.draws.below(across * across);
        let own = from.floor().as_ivec3().xz();
        let seats = (0..across * across).filter_map(|n| {
            let at = (first + n * STEP) % (across * across);
            let column =
                own + IVec2::new((at % across) as i32 - reach, (at / across) as i32 - reach);
            if column == own {
                return None;
            }
            let seat = seat_in(world, self.seats_on, form, column)?;
            let good = seat.distance(from) <= within as f32 && !is_near(self.players, seat, apart);
            good.then_some(seat)
        });
        let mut ways = seats.take(WAYS_TRIED);
        let way = ways.find_map(|seat| way_to(world, form, from, seat));
        let found = way.is_some();
        self.way = way.unwrap_or_default();
        found
    }
}

/// The script of the birds, and where its error is told.
struct Asked<'a, 'w> {
    script: &'a mut BirdScript,
    messages: &'a mut Option<ResMut<'w, MessageLog>>,
}

impl Asked<'_, '_> {
    /// What the bird that `around` tells of does next, which has to move on.
    fn moves_on<W: CreatureWorld>(&mut self, around: &mut Around<W>, why: Why) -> Option<Doing> {
        Some(
            match answer(self.script.moves_on(around, why), self.messages)? {
                Next::Sits(ticks) => Doing::Sits(ticks),
                Next::Flies => Doing::Flies(std::mem::take(&mut around.way)),
                Next::Leaves => Doing::Leaves(self.leaves_to(around, false)?),
            },
        )
    }

    fn sits<W: CreatureWorld>(&mut self, around: &mut Around<W>) -> Option<u32> {
        answer(self.script.sits(around), self.messages)
    }

    fn leaves_to<W: CreatureWorld>(
        &mut self,
        around: &mut Around<W>,
        blocked: bool,
    ) -> Option<f32> {
        answer(self.script.leaves_to(around, blocked), self.messages)
    }

    /// Whether `bird`, which `around` tells of, leaves in this tick, at the time
    /// of day `time`: at the moment the script chose of the time it has for
    /// that.
    fn is_due_to_leave<W: CreatureWorld>(
        &mut self,
        bird: &mut Bird,
        time: Time,
        around: &mut Around<W>,
    ) -> Option<bool> {
        match time {
            Time::Active { .. } => {
                bird.leaves_in = None;
                Some(false)
            }
            Time::Leaving(within) => {
                let ticks = match bird.leaves_in {
                    Some(ticks) => ticks,
                    None => answer(self.script.leaves_in(around, within), self.messages)?,
                };
                bird.leaves_in = Some(ticks.saturating_sub(1));
                Some(ticks == 0)
            }
            Time::Over => Some(true),
        }
    }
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

/// One tick of every living bird. Once the script failed they stay where they
/// are.
#[allow(
    clippy::too_many_arguments,
    reason = "a system takes each resource it reads as its own argument"
)]
pub(super) fn live_as_birds<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    time: Option<Res<PlayTime>>,
    draws: Option<Res<CreatureDraws>>,
    mut script: NonSendMut<BirdScript>,
    mut messages: Option<ResMut<MessageLog>>,
    players: Query<(&Body, Option<&Health>)>,
    mut birds: Query<Flying, Without<Dying>>,
) {
    let Some(draws) = draws else { return };
    let rules = answer(script.rules(&day()), &mut messages);
    let mut asked = Asked {
        script: &mut script,
        messages: &mut messages,
    };
    let tick = time.map_or(0, |time| time.time_of_day());
    let players = places_of(&players);
    for (entity, &number, creature, mut body, mut stride, vitals, bird, asleep) in &mut birds {
        let Some((kind, flier)) = kind(creature.kind).and_then(|it| Some((it, it.flies?))) else {
            continue;
        };
        let Some(rules) = &rules else {
            rest(&mut body);
            stride.tick(0.0);
            continue;
        };
        let time = time_for(rules, flier.by_night, tick);
        if asleep {
            // Nobody sees it fly off.
            if time == Time::Over && !is_near(&players, body.feet, rules.gone) {
                commands.entity(entity).despawn();
            }
            continue;
        }
        let mut around = Around {
            world: &*world,
            seats_on: rules.seats_on,
            form: kind.grown,
            feet: body.feet,
            players: &players,
            draws: &mut draws.of_its_own("creatures/flying", number),
            way: Vec::new(),
        };
        let Some(mut bird) = bird else {
            let Some(ticks) = asked.sits(&mut around) else {
                return;
            };
            commands.entity(entity).insert(Bird::sitting(ticks));
            continue;
        };
        rest(&mut body);

        let Some(leaves) = asked.is_due_to_leave(&mut bird, time, &mut around) else {
            return;
        };
        if leaves && !matches!(bird.doing, Doing::Leaves(_)) {
            let Some(turn) = asked.leaves_to(&mut around, false) else {
                return;
            };
            bird.doing = Doing::Leaves(turn);
        }
        if let Doing::Sits(ticks) = &mut bird.doing {
            *ticks = ticks.saturating_sub(1);
            let why = if vitals.is_hurt() {
                Some(Why::Hurt)
            } else if !is_seat(&*world, rules.seats_on, body.feet) {
                Some(Why::SeatGone)
            } else if is_near(&players, body.feet, rules.shy) {
                Some(Why::Near)
            } else {
                (*ticks == 0).then_some(Why::Restless)
            };
            if let Some(why) = why {
                let Some(next) = asked.moves_on(&mut around, why) else {
                    return;
                };
                bird.doing = next;
            }
        }
        let speed = in_a_tick(rules.speed);
        let next = match &mut bird.doing {
            Doing::Sits(_) => None,
            Doing::Flies(way) => match way.first().copied() {
                Some(place) => {
                    let to = body.feet.move_towards(place, speed);
                    if to == place {
                        way.remove(0);
                    }
                    Some(to).filter(|&to| is_free(&*world, kind.grown, to))
                }
                None => None,
            },
            Doing::Leaves(turn) => {
                if !is_near(&players, body.feet, rules.gone) {
                    commands.entity(entity).despawn();
                    continue;
                }
                let to = away(&around, *turn, rules.climbs, speed);
                if to.is_none() {
                    let Some(other) = asked.leaves_to(&mut around, true) else {
                        return;
                    };
                    *turn = other;
                }
                to
            }
        };
        if let Some(to) = next {
            let by = to - body.feet;
            body.feet = to;
            around.feet = to;
            if let Some(ahead) = by.xz().try_normalize() {
                body.yaw = yaw_along(ahead);
            }
            stride.tick(by.length());
        } else {
            stride.tick(0.0);
        }
        // It has arrived, or a block is in its way.
        let landed = matches!(&bird.doing, Doing::Flies(way) if way.is_empty());
        let goes_on = if landed && is_seat(&*world, rules.seats_on, body.feet) {
            asked.sits(&mut around).map(Doing::Sits)
        } else if landed || (next.is_none() && matches!(bird.doing, Doing::Flies(_))) {
            asked.moves_on(&mut around, Why::Lost)
        } else {
            None
        };
        if let Some(doing) = goes_on {
            bird.doing = doing;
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

/// The bird with this body stays where it is, unless it is moved after this.
fn rest(body: &mut CreatureBody) {
    body.before = body.feet;
    body.yaw_before = body.yaw;
    body.vertical_speed = 0.0;
    body.on_ground = false;
}

/// Where the players who are alive stand.
fn places_of(players: &Query<(&Body, Option<&Health>)>) -> Vec<Vec3> {
    players
        .iter()
        .filter(|(_, health)| !health.is_some_and(Health::is_gone))
        .map(|(body, _)| body.feet)
        .collect()
}

/// Where a bird that flies away in the direction `turn` gets to in a tick at
/// `speed`: on, and up by `climbs` for each block, or straight up over what is in
/// its way; `None` where that is not free either.
fn away<W: CreatureWorld>(around: &Around<W>, turn: f32, climbs: f32, speed: f32) -> Option<Vec3> {
    let (sin, cos) = ops::sin_cos(turn);
    let on = Vec3::new(-sin, climbs, -cos).normalize_or_zero() * speed;
    [on, Vec3::Y * speed]
        .into_iter()
        .map(|by| around.feet + by)
        .find(|&to| is_free(around.world, around.form, to))
}

/// The creatures among which the birds are.
type There<'w, 's> = Query<'w, 's, (&'static Creature, &'static CreatureBody)>;

/// How many birds that are about by night, or by day, are within `within` blocks
/// of `player`.
fn birds_near(birds: &There, by_night: bool, player: Vec3, within: f32) -> usize {
    let near = birds.iter().filter(|(creature, body)| {
        let flier = kind(creature.kind).and_then(|kind| kind.flies);
        flier.is_some_and(|flier| flier.by_night == by_night)
            && body.feet.distance(player) <= within
    });
    near.count()
}

/// The kinds of birds that are about by night, or by day.
fn kinds_about(by_night: bool) -> Vec<&'static CreatureKind> {
    let about = |kind: &&CreatureKind| kind.flies.is_some_and(|flier| flier.by_night == by_night);
    all().iter().copied().filter(about).collect()
}

/// What the script of the birds asks about the trees around a player and wants
/// there.
struct Wood<'a, 'w, 's, W> {
    world: &'a W,
    seats_on: &'a str,
    player: Vec3,
    /// The kinds that may appear.
    kinds: &'a [&'static CreatureKind],
    birds: &'a There<'w, 's>,
    draws: &'a mut Draws,
    /// The seats found, until a bird appears there.
    found: Vec<Option<(&'static CreatureKind, Vec3)>>,
    /// Those that appear.
    came: Vec<(CreatureBundle, Bird)>,
}

impl<W> Drawing for Wood<'_, '_, '_, W> {
    fn whole(&mut self, least: u32, most: u32) -> u32 {
        self.draws.between((least, most))
    }

    fn direction(&mut self) -> f32 {
        self.draws.yaw()
    }
}

impl<W: CreatureWorld> Trees for Wood<'_, '_, '_, W> {
    fn count(&self, by_night: bool, within: f32) -> usize {
        birds_near(self.birds, by_night, self.player, within)
    }

    fn seat(&mut self, kind: usize, (nearest, farthest): (u32, u32)) -> Option<usize> {
        let across = 2 * farthest + 1;
        let (x, z) = (self.draws.below(across), self.draws.below(across));
        let kind = *self.kinds.get(kind)?;
        let away = IVec2::new(x as i32, z as i32) - IVec2::splat(farthest as i32);
        let column = self.player.floor().as_ivec3().xz() + away;
        let seat = seat_in(self.world, self.seats_on, kind.grown, column)?;
        let apart = seat.distance(self.player);
        if !(nearest as f32..=farthest as f32).contains(&apart) {
            return None;
        }
        self.found.push(Some((kind, seat)));
        Some(self.found.len() - 1)
    }

    fn appears(&mut self, seat: usize, direction: f32, ticks: u32) -> bool {
        let found = self.found.get_mut(seat).and_then(Option::take);
        let bird = found.map(|(kind, seat)| {
            let bird = creature(kind, false, seat, direction);
            (bird, Bird::sitting(ticks))
        });
        let is_there = bird.is_some();
        self.came.extend(bird);
        is_there
    }
}

/// Day birds appear at dawn, one after another, in the trees around each player
/// who has too few of them near, and in the same way at the start of a new
/// world.
#[allow(
    clippy::too_many_arguments,
    reason = "a system takes each resource it reads as its own argument"
)]
pub(super) fn day_birds_appear<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    time: Option<Res<PlayTime>>,
    draws: Option<ResMut<CreatureDraws>>,
    mut script: NonSendMut<BirdScript>,
    mut messages: Option<ResMut<MessageLog>>,
    appearing: Res<Appearing>,
    players: Query<(&Body, Option<&Health>)>,
    birds: There,
) {
    let Some(mut draws) = draws else { return };
    let Some(rules) = answer(script.rules(&day()), &mut messages) else {
        return;
    };
    let (tick, played) = time.map_or((0, 0), |time| (time.time_of_day(), time.ticks));
    let starts = appearing.in_new_world && played < u64::from(rules.new_world_for);
    let come = match time_for(&rules, false, tick) {
        Time::Active { comes_for } => comes_for > 0 || starts,
        _ => false,
    };
    let kinds = kinds_about(false);
    if !come || kinds.is_empty() {
        return;
    }
    for player in places_of(&players) {
        if birds_near(&birds, false, player, rules.around) >= rules.day_birds as usize
            || !draws.birds.one_in(rules.day_bird_one_in)
        {
            continue;
        }
        let mut wood = Wood {
            world: &*world,
            seats_on: rules.seats_on,
            player,
            kinds: &kinds,
            birds: &birds,
            draws: &mut draws.birds,
            found: Vec::new(),
            came: Vec::new(),
        };
        if answer(script.day_bird(&mut wood, kinds.len()), &mut messages).is_none() {
            return;
        }
        for bird in wood.came {
            commands.spawn(bird);
        }
    }
}

/// For each player whether an owl comes for them in this dusk, and in how many
/// ticks: decided once, by the script.
#[derive(Debug, Default)]
pub(super) struct OwlsDue(HashMap<Entity, Option<u32>>);

/// At dusk an owl may appear in a tree around each player.
#[allow(
    clippy::too_many_arguments,
    reason = "a system takes each resource it reads as its own argument"
)]
pub(super) fn owls_appear<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    time: Option<Res<PlayTime>>,
    draws: Option<ResMut<CreatureDraws>>,
    mut script: NonSendMut<BirdScript>,
    mut messages: Option<ResMut<MessageLog>>,
    mut due: Local<OwlsDue>,
    players: Query<(Entity, &Body, Option<&Health>)>,
    birds: There,
) {
    let Some(mut draws) = draws else { return };
    let Some(rules) = answer(script.rules(&day()), &mut messages) else {
        return;
    };
    let tick = time.map_or(0, |time| time.time_of_day());
    let left = match time_for(&rules, true, tick) {
        Time::Active { comes_for } => comes_for,
        _ => 0,
    };
    let kinds = kinds_about(true);
    if left == 0 || kinds.is_empty() {
        due.0.clear();
        return;
    }
    for (entity, body, health) in &players {
        let mut wood = Wood {
            world: &*world,
            seats_on: rules.seats_on,
            player: body.feet,
            kinds: &kinds,
            birds: &birds,
            draws: &mut draws.owls,
            found: Vec::new(),
            came: Vec::new(),
        };
        let due = match due.0.entry(entity) {
            Entry::Occupied(due) => due.into_mut(),
            Entry::Vacant(due) => {
                let comes = script.owl_in(&mut wood, (left, rules.by_night.comes_for));
                let Some(comes) = answer(comes, &mut messages) else {
                    return;
                };
                due.insert(comes)
            }
        };
        match due {
            None => {}
            Some(ticks) if *ticks > 0 => *ticks -= 1,
            Some(_) => {
                let dead = health.is_some_and(Health::is_gone);
                let settled = script.owl(&mut wood, kinds.len(), dead);
                match answer(settled, &mut messages) {
                    Some(true) => *due = None,
                    Some(false) => {}
                    None => return,
                }
                for bird in wood.came {
                    commands.spawn(bird);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;

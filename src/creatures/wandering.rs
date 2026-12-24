//! Creatures that nothing keeps busy wander (`specification/MOBS.md`, Sight;
//! `game-mechanics/CREATURES.md`, Creatures: wandering): they stand for a
//! while, walk a little way in some direction, and stand again.
//!
//! Every kind that says how fast it wanders does so
//! ([`super::kinds::CreatureKind::wanders`]). Friendly creatures and wolves keep
//! to the area around their [`Home`], measured across the ground; one outside
//! it, as after it fled, walks only where it gets nearer to its home. A tamed
//! wolf does not wander: it sits, or is to follow its player (issue #251).

use bevy::math::ops;
use bevy::prelude::*;

use super::body::CreatureBody;
use super::draws::{CreatureDraws, Draws};
use super::fleeing::Flight;
use super::ground::CreatureWorld;
use super::health::Living;
use super::hunting::Hunt;
use super::kinds::{CreatureKind, kind};
use super::steps::Squares;
use super::ways::{Goal, Progress, Way};
use super::wolves::{Fight, Tamed};
use super::{Creature, Number};
use crate::tick::TICKS_PER_SECOND;

/// The least and the most ticks between two walks: 2 to 8 seconds.
const STANDS: (u32, u32) = (2 * TICKS_PER_SECOND as u32, 8 * TICKS_PER_SECOND as u32);
/// The least and the most blocks of one walk.
const WALKS: (f32, f32) = (2.0, 8.0);
/// How many directions are tried for one walk. No rule of the game: it ends the
/// choice where there is hardly any room.
const TRIES: u32 = 8;

/// Where a creature appeared or was born (x and z): the middle of its area.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Home(pub Vec2);

impl Home {
    /// Whether a creature of `kind` that is at `from` may go to `to`: into its
    /// area, or nearer to it.
    fn lets(self, kind: &CreatureKind, from: Vec3, to: Vec3) -> bool {
        let far = |place: Vec3| place.xz().distance(self.0);
        kind.area
            .is_none_or(|area| far(to) <= area || far(to) < far(from))
    }
}

/// What a creature that wanders does now.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub enum Wandering {
    /// It stands, for so many ticks more.
    Stands(u32),
    /// It walks, so many blocks more.
    Walks(f32),
}

impl Wandering {
    fn stands(draws: &mut Draws) -> Self {
        Self::Stands(draws.between(STANDS))
    }
}

/// Where a walk of `length` blocks in a random direction from `body` leads.
/// `None` where it finds no place to stand, or none that its `home` lets it go
/// to.
fn somewhere<W: CreatureWorld>(
    squares: &Squares<W>,
    (kind, body, home): (&CreatureKind, &CreatureBody, Home),
    length: f32,
    draws: &mut Draws,
) -> Option<Vec3> {
    (0..TRIES).find_map(|_| {
        let (sin, cos) = ops::sin_cos(draws.yaw());
        let along = Vec3::new(sin, 0.0, cos);
        if !home.lets(kind, body.feet, body.feet + along * length) {
            return None;
        }
        // A block farther than it walks: it stops for the length of the walk,
        // not for having come near its end.
        let place = body.feet + along * (length + 1.0);
        squares.standing_near(body.form, kind.swims, place)
    })
}

/// What wandering reads and changes of a creature.
type Idle = (
    Entity,
    &'static Number,
    &'static Creature,
    &'static CreatureBody,
    &'static Home,
    Option<&'static mut Wandering>,
    Option<&'static Way>,
    (Has<Hunt>, Has<Flight>, Has<Fight>, Has<Tamed>),
);

/// One tick of wandering. A creature that hunts, flees or fights does not; once it gives
/// up or calms down, it stands for a while and wanders again.
pub(super) fn wander<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    draws: Option<Res<CreatureDraws>>,
    mut creatures: Query<Idle, Living>,
) {
    let Some(draws) = draws else { return };
    let squares = Squares::of(&*world);
    for (entity, &number, creature, body, &home, wandering, way, busy) in &mut creatures {
        let (hunts, flees, fights, tamed) = busy;
        let Some(kind) = kind(creature.kind) else {
            continue;
        };
        let Some(speed) = kind.wanders else {
            continue;
        };
        if hunts || flees || fights {
            if wandering.is_some() {
                commands.entity(entity).remove::<Wandering>();
            }
            continue;
        }
        if tamed {
            // It was on a walk as it was tamed.
            if wandering.is_some() {
                commands.entity(entity).remove::<(Wandering, Goal)>();
            }
            continue;
        }
        let draws = &mut draws.of_its_own("creatures/wandering", number);
        let Some(mut wandering) = wandering else {
            commands.entity(entity).insert(Wandering::stands(draws));
            continue;
        };
        *wandering = match *wandering {
            Wandering::Stands(ticks) if ticks > 1 => Wandering::Stands(ticks - 1),
            Wandering::Stands(_) => {
                let length = draws.within(WALKS);
                match somewhere(&squares, (kind, body, home), length, draws) {
                    Some(place) => {
                        commands.entity(entity).insert(Goal {
                            place,
                            speed,
                            within: 0.0,
                        });
                        Wandering::Walks(length)
                    }
                    None => Wandering::stands(draws),
                }
            }
            Wandering::Walks(left) => {
                let left = left - (body.feet - body.before).xz().length();
                let ended = way.is_some_and(|way| way.progress() != Progress::OnTheWay);
                // The way around a block may lead out of its area.
                let next = body.feet + (body.feet - body.before);
                let leaves = !home.lets(kind, body.feet, next);
                if left > 0.0 && !ended && !leaves {
                    Wandering::Walks(left)
                } else {
                    commands.entity(entity).remove::<Goal>();
                    Wandering::stands(draws)
                }
            }
        };
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::blocks::breaking::WATER_ID;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::creatures::appearing::Appearing;
    use crate::creatures::body::Steering;
    use crate::creatures::kinds::{COW, CreatureKind, FISH, GLOOMER, Nature, WOLF, all};
    use crate::creatures::tests::{Meadow, app_in_the_meadow, put};
    use crate::creatures::wolves::tame;
    use crate::difficulty::Difficulty;
    use crate::light::place::PlaceLight;
    use crate::player::movement::Body;
    use crate::save::OpenWorld;
    use crate::worldgen::WorldSeed;

    pub(crate) const START: Vec3 = Vec3::new(0.5, 65.0, 0.5);

    /// A test app in a meadow with a `kind` at [`START`] and the draws of
    /// `seed` for its wandering, in water if it swims.
    pub(crate) fn app_with(kind: &CreatureKind, seed: u64) -> (App, Entity) {
        let mut app = app_in_the_meadow();
        app.world_mut().resource_mut::<OpenWorld>().difficulty = Difficulty::Easy;
        app.insert_resource(CreatureDraws::of(WorldSeed::chosen(seed)));
        app.world_mut()
            .resource_mut::<crate::day_night::PlayTime>()
            .start = 18_000;
        // Nothing else appears: the land had its groups of friendly creatures,
        // and in the faint light no hostile one does.
        let land = app.world().resource::<Meadow>().settled_chunks();
        app.world_mut().resource_mut::<Appearing>().settle(land);
        let mut meadow = app.world_mut().resource_mut::<Meadow>();
        meadow.light = PlaceLight {
            sky_by_day: 0,
            blocks: 1,
        };
        for (x, z) in (-30..=30).flat_map(|x| (-30..=30).map(move |z| (x, z))) {
            if kind.swims {
                meadow.put(IVec3::new(x, 65, z), WATER_ID);
            }
        }
        let creature = put(&mut app, kind, START);
        (app, creature)
    }

    fn feet(app: &App, creature: Entity) -> Vec3 {
        let body = app.world().get::<CreatureBody>(creature);
        body.map_or(Vec3::NAN, |body| body.feet)
    }

    /// Where `creature` is before the first and after each of `ticks` ticks.
    pub(crate) fn watch(app: &mut App, creature: Entity, ticks: u32) -> Vec<Vec3> {
        let mut places = vec![feet(app, creature)];
        for _ in 0..ticks {
            app.update();
            places.push(feet(app, creature));
        }
        places
    }

    /// The runs of ticks in which it walked and in which it stood, in turn:
    /// whether it walked, for how many ticks and how far.
    fn runs(places: &[Vec3]) -> Vec<(bool, usize, f32)> {
        let mut runs: Vec<(bool, usize, f32)> = Vec::new();
        for two in places.windows(2) {
            let far = two[0].distance(two[1]);
            let walks = far > 0.0;
            match runs.last_mut() {
                Some((before, ticks, sum)) if *before == walks => {
                    *ticks += 1;
                    *sum += far;
                }
                _ => runs.push((walks, 1, far)),
            }
        }
        runs
    }

    #[test]
    fn where_a_creature_wanders_does_not_change_with_the_others() {
        // Issue #1253.
        let (mut alone, cow) = app_with(&COW, 5);
        let by_itself = watch(&mut alone, cow, 1500);
        let (mut app, cow) = app_with(&COW, 5);
        for x in [-24.0, 20.0, 26.0] {
            put(&mut app, &COW, START + Vec3::X * x);
        }
        let hurt = put(&mut app, &WOLF, START + Vec3::Z * 25.0);
        let mut among_others = watch(&mut app, cow, 700);
        // One of them goes as well.
        app.world_mut().despawn(hurt);
        among_others.extend(watch(&mut app, cow, 800).into_iter().skip(1));
        assert!(by_itself.last() != by_itself.first(), "it walked");
        assert_eq!(by_itself, among_others);
    }

    #[test]
    fn creatures_wander_each_in_a_way_of_its_own() {
        // Issue #1253: what a creature does follows from its own number.
        let (mut app, first) = app_with(&COW, 5);
        let second = put(&mut app, &COW, START + Vec3::X * 20.0);
        let (mut one, mut other) = (Vec::new(), Vec::new());
        for _ in 0..600 {
            app.update();
            one.push(feet(&app, first) - START);
            other.push(feet(&app, second) - START - Vec3::X * 20.0);
        }
        let apart = one.iter().zip(&other).any(|(a, b)| a.distance(*b) > 1.0);
        assert!(apart, "the two went the same way");
    }

    #[test]
    fn every_hostile_kind_walks_about_now_and_then_at_its_wandering_speed() {
        // game-mechanics/CREATURES.md, Creatures: wandering, and Hostile
        // creatures: speeds and sight. There is no player anywhere.
        let speeds = [
            ("gloomer", 1.5),
            ("archer", 1.0),
            ("murkling", 1.5),
            ("cackler", 1.5),
        ];
        let hostile = all().iter().filter(|kind| kind.nature == Nature::Hostile);
        for (seed, kind) in hostile.enumerate() {
            let speed = speeds.iter().find(|(name, _)| kind.id.ends_with(name));
            let speed = speed.map_or(0.0, |(_, speed)| speed / TICKS_PER_SECOND as f32);
            let (mut app, creature) = app_with(kind, seed as u64);
            let places = watch(&mut app, creature, 3000);
            let runs = runs(&places);
            assert!(runs.len() > 12, "{}: {runs:?}", kind.id);
            // The last one is cut off.
            for &(walks, ticks, far) in &runs[..runs.len() - 1] {
                if walks {
                    assert!((1.9..=8.1).contains(&far), "{}: {far} blocks", kind.id);
                    let fastest = far / ticks as f32;
                    assert!((fastest - speed).abs() < speed * 0.2, "{}", kind.id);
                } else {
                    assert!((39..=163).contains(&ticks), "{}: {ticks} ticks", kind.id);
                }
            }
            let to_every_side = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z]
                .iter()
                .all(|side| {
                    let mut steps = places.windows(2).map(|two| two[1] - two[0]);
                    steps.any(|step| step.dot(*side) > 0.0)
                });
            assert!(to_every_side, "{} goes every way", kind.id);
        }
    }

    #[test]
    fn a_friendly_creature_wanders_slowly_within_its_area() {
        // game-mechanics/CREATURES.md, Creatures: wandering: within 16 blocks;
        // Friendly creatures and wolves, Moving: the speeds. A cow and a fish
        // stand for all: one on land, one in water.
        for (kind, speed, seed) in [(&COW, 1.0, 1), (&COW, 1.0, 2), (&FISH, 2.0, 3)] {
            let (mut app, creature) = app_with(kind, seed);
            let places = watch(&mut app, creature, 6000);
            let far = |place: &Vec3| place.xz().distance(START.xz());
            let farthest = places.iter().map(far).fold(0.0, f32::max);
            assert!(farthest <= 16.0, "{}: {farthest} blocks away", kind.id);
            assert!(farthest > 8.0, "{}: it goes about", kind.id);
            let fastest = runs(&places)
                .iter()
                .map(|&(_, ticks, far)| far / ticks as f32 * TICKS_PER_SECOND as f32)
                .fold(0.0, f32::max);
            assert!((fastest - speed).abs() < 0.05, "{}: {fastest}", kind.id);
        }
    }

    #[test]
    fn a_wolf_roams_over_a_wider_area_than_a_friendly_creature() {
        // game-mechanics/CREATURES.md, Creatures: wandering: within 32 blocks,
        // a friendly creature within 16; Moving: 1.5 blocks per second.
        for seed in [1, 2] {
            let (mut app, wolf) = app_with(&WOLF, seed);
            let places = watch(&mut app, wolf, 8000);
            let far = |place: &Vec3| place.xz().distance(START.xz());
            let farthest = places.iter().map(far).fold(0.0, f32::max);
            assert!(
                farthest > 20.0 && farthest <= 32.0,
                "{farthest} blocks away"
            );
            let fastest = places
                .windows(2)
                .map(|two| two[0].distance(two[1]) * TICKS_PER_SECOND as f32)
                .fold(0.0, f32::max);
            assert!((fastest - 1.5).abs() < 0.05, "at {fastest}");
        }
    }

    #[test]
    fn a_wolf_tamed_on_a_walk_stops_and_wanders_no_more() {
        // specification/MOBS.md, Taming: a sitting wolf stays where it is, and
        // one that stands follows its player.
        let (mut app, wolf) = app_with(&WOLF, 1);
        let mut ticks = 0;
        while feet(&app, wolf) == START && ticks < 400 {
            app.update();
            ticks += 1;
        }
        assert!(feet(&app, wolf) != START, "it walks");
        tame(app.world_mut().entity_mut(wolf));
        app.update();
        let places = watch(&mut app, wolf, 400);
        assert!(places.iter().all(|place| *place == places[0]));
    }

    #[test]
    fn a_creature_outside_its_area_wanders_back_into_it() {
        // It fled out of it, for example.
        for seed in 0..3 {
            let (mut app, cow) = app_with(&COW, seed);
            let home = Vec2::new(24.0, 0.0);
            app.world_mut().entity_mut(cow).insert(Home(home));
            let places = watch(&mut app, cow, 4000);
            let far = |place: &Vec3| place.xz().distance(home);
            let farthest = places.iter().map(far).fold(0.0, f32::max);
            assert!(farthest < 24.5, "never away from it: {farthest}");
            let back = places.iter().position(|place| far(place) <= 16.0);
            assert!(back.is_some(), "seed {seed}: it comes back");
        }
    }

    #[test]
    fn a_wandering_creature_goes_around_blocks_and_does_not_push_against_them() {
        for seed in 0..4 {
            let (mut app, gloomer) = app_with(&GLOOMER, seed);
            // Pillars all around, one block of room between them.
            for (x, z) in (-10..=10).flat_map(|x| (-10..=10).map(move |z| (2 * x + 1, 2 * z + 1))) {
                for y in 65..=66 {
                    let pillar = IVec3::new(x, y, z);
                    app.world_mut()
                        .resource_mut::<Meadow>()
                        .put(pillar, STONE_ID);
                }
            }
            let (mut walked, mut against) = (0, 0);
            for _ in 0..1500 {
                let before = feet(&app, gloomer);
                app.update();
                let steering = app.world().get::<Steering>(gloomer);
                let speed = steering.map_or(0.0, |steering| steering.speed);
                if speed > 0.0 {
                    walked += 1;
                    // A block that takes away half of its step holds it up.
                    let step = speed / TICKS_PER_SECOND as f32;
                    against += u32::from(feet(&app, gloomer).distance(before) < step / 2.0);
                }
            }
            assert!(walked > 200, "it walks about: {walked}");
            assert!(against < 10, "against a block for {against} ticks");
        }
    }

    #[test]
    fn a_creature_that_gives_up_a_search_wanders_again() {
        let (mut app, gloomer) = app_with(&GLOOMER, 1);
        let player = app
            .world_mut()
            .spawn(Body::at(START + Vec3::NEG_Z * 8.0, 0.0))
            .id();
        app.update();
        app.update();
        let hunts = |app: &App| app.world().get::<Hunt>(gloomer).is_some();
        assert!(hunts(&app), "it sees the player");
        // Out of sight, and near enough that it does not vanish.
        app.world_mut()
            .entity_mut(player)
            .insert(Body::at(START + Vec3::Z * 30.0, 0.0));
        let mut ticks = 0;
        while hunts(&app) && ticks < 400 {
            app.update();
            ticks += 1;
        }
        assert!(!hunts(&app), "it gave up");
        let places = watch(&mut app, gloomer, 400);
        let walked = runs(&places).iter().filter(|(walks, ..)| *walks).count();
        assert!(walked > 0 || hunts(&app), "{places:?}");
        let fastest = places
            .windows(2)
            .map(|two| two[0].distance(two[1]))
            .fold(0.0, f32::max);
        assert!(fastest < 0.1, "slowly: {fastest} blocks in a tick");
    }
}

//! Creatures that nothing keeps busy wander (`specification/MOBS.md`, Sight;
//! `game-mechanics/CREATURES.md`, Creatures: wandering): they stand for a
//! while, walk a little way in some direction, and stand again.
//!
//! Every kind that says how fast it wanders does so
//! ([`super::kinds::CreatureKind::wanders`]). Not here yet: friendly creatures
//! (issue #240) and wolves (issue #250), which also keep to an area of their
//! own.

use bevy::math::ops;
use bevy::prelude::*;

use super::Creature;
use super::body::CreatureBody;
use super::draws::{CreatureDraws, Draws};
use super::ground::CreatureWorld;
use super::health::Living;
use super::hunting::Hunt;
use super::kinds::kind;
use super::steps::Squares;
use super::ways::{Goal, Progress, Way};
use crate::tick::TICKS_PER_SECOND;

/// The least and the most ticks between two walks: 2 to 8 seconds.
const STANDS: (u32, u32) = (2 * TICKS_PER_SECOND as u32, 8 * TICKS_PER_SECOND as u32);
/// The least and the most blocks of one walk.
const WALKS: (f32, f32) = (2.0, 8.0);
/// How many directions are tried for one walk. No rule of the game: it ends the
/// choice where there is hardly any room.
const TRIES: u32 = 8;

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
/// `None` where it finds no place to stand.
fn somewhere<W: CreatureWorld>(
    squares: &Squares<W>,
    body: &CreatureBody,
    length: f32,
    draws: &mut Draws,
) -> Option<Vec3> {
    (0..TRIES).find_map(|_| {
        let (sin, cos) = ops::sin_cos(draws.yaw());
        // A block farther than it walks: it stops for the length of the walk,
        // not for having come near its end.
        let along = Vec3::new(sin, 0.0, cos) * (length + 1.0);
        squares.standing_near(body.form, body.feet + along)
    })
}

/// What wandering reads and changes of a creature.
type Idle = (
    Entity,
    &'static Creature,
    &'static CreatureBody,
    Option<&'static mut Wandering>,
    Option<&'static Way>,
    Has<Hunt>,
);

/// One tick of wandering. A creature that hunts does not; once it gives up, it
/// stands for a while and wanders again.
pub(super) fn wander<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    draws: Option<ResMut<CreatureDraws>>,
    mut creatures: Query<Idle, Living>,
) {
    let Some(mut draws) = draws else { return };
    let draws = &mut draws.wandering;
    let squares = Squares::of(&*world);
    for (entity, creature, body, wandering, way, hunts) in &mut creatures {
        let Some(speed) = kind(creature.kind).and_then(|kind| kind.wanders) else {
            continue;
        };
        if hunts {
            if wandering.is_some() {
                commands.entity(entity).remove::<Wandering>();
            }
            continue;
        }
        let Some(mut wandering) = wandering else {
            commands.entity(entity).insert(Wandering::stands(draws));
            continue;
        };
        *wandering = match *wandering {
            Wandering::Stands(ticks) if ticks > 1 => Wandering::Stands(ticks - 1),
            Wandering::Stands(_) => {
                let length = draws.within(WALKS);
                match somewhere(&squares, body, length, draws) {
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
                if left > 0.0 && !ended {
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
mod tests {
    use super::*;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::creatures::body::Steering;
    use crate::creatures::kinds::{CreatureKind, GLOOMER, KINDS, Nature};
    use crate::creatures::tests::{Meadow, app_in_the_meadow, put};
    use crate::difficulty::Difficulty;
    use crate::light::place::PlaceLight;
    use crate::player::movement::Body;
    use crate::save::OpenWorld;
    use crate::worldgen::WorldSeed;

    const START: Vec3 = Vec3::new(0.5, 65.0, 0.5);

    /// A test app in a meadow with a `kind` at [`START`] and the draws of
    /// `seed` for its wandering.
    fn app_with(kind: &CreatureKind, seed: u64) -> (App, Entity) {
        let mut app = app_in_the_meadow();
        app.world_mut().resource_mut::<OpenWorld>().difficulty = Difficulty::Easy;
        app.insert_resource(CreatureDraws::of(WorldSeed::chosen(seed)));
        app.world_mut()
            .resource_mut::<crate::day_night::PlayTime>()
            .start = 18_000;
        // Nothing else appears: the meadow is too small for a group of friendly
        // creatures, and in the faint light no hostile one does.
        let mut meadow = app.world_mut().resource_mut::<Meadow>();
        meadow.loaded = 31;
        meadow.light = PlaceLight {
            sky_by_day: 0,
            blocks: 1,
        };
        let creature = put(&mut app, kind, START);
        (app, creature)
    }

    fn feet(app: &App, creature: Entity) -> Vec3 {
        let body = app.world().get::<CreatureBody>(creature);
        body.map_or(Vec3::NAN, |body| body.feet)
    }

    /// Where `creature` is after each of `ticks` ticks.
    fn watch(app: &mut App, creature: Entity, ticks: u32) -> Vec<Vec3> {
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
    fn every_hostile_kind_walks_about_now_and_then_at_its_wandering_speed() {
        // game-mechanics/CREATURES.md, Creatures: wandering, and Hostile
        // creatures: speeds and sight. There is no player anywhere.
        let speeds = [
            ("gloomer", 1.5),
            ("archer", 1.0),
            ("murkling", 1.5),
            ("cackler", 1.5),
        ];
        let hostile = KINDS.iter().filter(|kind| kind.nature == Nature::Hostile);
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

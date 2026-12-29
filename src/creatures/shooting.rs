//! Creatures that shoot, as the archer does, shoot at the player from a distance
//! (`specification/MOBS.md`, Attacking, Arrows; `game-mechanics/CREATURES.md`,
//! The archer's shot, Arrows), and by the same rules at a creature they fight
//! back against ([`super::fighting_back`]). One that has a clear line of flight
//! stands, draws its bow and lets the arrow go. It aims at where its target is
//! as the arrow leaves, high enough to make up for the fall. If it loses its
//! line while it draws, it lowers the bow and starts over once it has one again.
//! When it does which is said by the script `data/scripts/core/shooting.lua`;
//! here is how it aims.
//!
//! What an arrow does after it left the bow is in [`super::arrows`]. Not here
//! yet: the sound of an arrow that hits.

use bevy::prelude::*;

use super::arrows::{Flight, arrow, body_box, creature_met, first_block};
use super::body::CreatureBody;
use super::events::{CreatureDid, CreatureEvent};
use super::health::Living;
use super::hunting::Hunt;
use super::kinds::{Shooter, kind};
use super::wolves::{AttacksPlayer, Fight, Foe};
use super::{Creature, Number};
use crate::combat::damage::Health;
use crate::messages::MessageLog;
use crate::player::ground::Collision;
use crate::player::movement::Body;
use crate::player::pointing::entry_distance;
use crate::scripting::attacks::{BowDoes, ShootingScript};
use crate::scripting::stopped::answer;
use crate::tick::TICKS_PER_SECOND;

/// No arrow is aimed at anything that it takes longer to reach than this, in
/// ticks. No rule of the game: it ends the look along a way.
const LONGEST_FLIGHT: u32 = 2 * TICKS_PER_SECOND as u32;

/// An archer that draws its bow or has just shot, until it may draw again.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Shooting {
    /// The ticks since it began to draw.
    ticks: u32,
}

impl Shooting {
    pub(super) fn tick(&mut self) {
        self.ticks += 1;
    }

    /// Whether it still goes on in the next tick, if the next shot begins `every` ticks
    /// after this one.
    pub(super) fn goes_on_after(&self, every: u32) -> bool {
        self.ticks + 1 < every
    }

    /// The ticks since it began to draw, `fraction` of the way from the last
    /// tick to this one.
    pub fn since(&self, fraction: f32) -> f32 {
        (self.ticks as f32 - 1.0 + fraction).max(0.0)
    }

    /// One that began to draw `ticks` ticks ago.
    #[cfg(test)]
    pub(crate) fn begun(ticks: u32) -> Self {
        Self { ticks }
    }
}

/// The direction in which an arrow leaves `from` to come to `target`.
fn towards(from: Vec3, target: Vec3, flight: Flight) -> Option<Vec3> {
    let mut direction = None;
    // How far it falls depends on how long it flies, and that on how high it is
    // aimed; a few rounds settle it.
    let mut fall = 0.0;
    for _ in 0..6 {
        let way = target + Vec3::Y * fall - from;
        direction = way.try_normalize();
        let ticks = way.length() / flight.speed;
        fall = flight.drop * ticks * (ticks - 1.0).max(0.0) / 2.0;
    }
    direction
}

/// Where the arrow of the creature of `body` leaves, which shoots as `shooter`.
fn bow_of(body: &CreatureBody, shooter: &Shooter) -> Vec3 {
    body.feet + Vec3::Y * shooter.height
}

/// What an archer shoots at.
#[derive(Clone, Copy)]
pub(super) enum Mark<'a> {
    Player(&'a Body),
    Creature(&'a CreatureBody),
}

impl Mark<'_> {
    /// The places to aim at: the middle first, then the head.
    fn places(self) -> [Vec3; 2] {
        let (feet, middle, head) = match self {
            Mark::Player(body) => (body.feet, body.height() / 2.0, body.eye_height()),
            Mark::Creature(body) => {
                let height = body.form.height;
                (body.feet, height / 2.0, height * 0.9)
            }
        };
        [middle, head].map(|height| feet + Vec3::Y * height)
    }

    /// Where the way from `from` by `way` enters it, as the share of the way
    /// before it.
    fn met(self, from: Vec3, way: Vec3) -> Option<f32> {
        match self {
            Mark::Player(body) => entry_distance(from, way, body_box(body)),
            Mark::Creature(body) => creature_met(body, from, way),
        }
    }
}

/// The direction in which the creature of `body`, which shoots as `shooter`,
/// has to shoot to hit `mark`: in the middle or, where a block is in the way of
/// that, in the head. `None` where it has no clear line of flight.
pub(super) fn aim(
    (body, shooter): (&CreatureBody, &Shooter),
    mark: Mark,
    collision: impl Fn(IVec3) -> Collision,
) -> Option<Vec3> {
    let from = bow_of(body, shooter);
    mark.places()
        .into_iter()
        .filter_map(|place| towards(from, place, shooter.flight))
        .find(|&direction| arrives((from, direction, shooter.flight), mark, &collision))
}

/// Whether an arrow that leaves `from` along `direction` and flies as `flight` comes to `mark`
/// before it comes to a block.
fn arrives(
    (from, direction, flight): (Vec3, Vec3, Flight),
    mark: Mark,
    collision: impl Fn(IVec3) -> Collision,
) -> bool {
    let (mut place, mut velocity) = (from, direction * flight.speed);
    for _ in 0..LONGEST_FLIGHT {
        let block = first_block(place, velocity, &collision).map_or(1.0, |(share, _)| share);
        if mark
            .met(place, velocity)
            .is_some_and(|share| share <= block)
        {
            return true;
        }
        if block < 1.0 {
            return false;
        }
        place += velocity;
        velocity.y -= flight.drop;
    }
    false
}

/// What shooting reads and changes of a creature.
type Archer = (
    Entity,
    &'static Number,
    &'static Creature,
    &'static CreatureBody,
    &'static Health,
    Option<&'static Hunt>,
    Option<&'static Fight>,
    Option<&'static mut Shooting>,
);

/// One tick of every archer that draws or may draw its bow.
pub(super) fn shoot(
    mut commands: Commands,
    mut script: NonSendMut<ShootingScript>,
    mut messages: Option<ResMut<MessageLog>>,
    mut creatures: Query<Archer, Living>,
    mut attacks: MessageWriter<AttacksPlayer>,
    mut events: MessageWriter<CreatureDid>,
) {
    let creatures = creatures.iter_mut().sort::<&Number>();
    for (entity, _, creature, body, health, hunt, fight, shooting) in creatures {
        let shooter = kind(creature.kind).and_then(|kind| kind.shoots.as_ref());
        let Some(shooter) = shooter.filter(|_| !health.is_gone()) else {
            continue;
        };
        let bow = bow_of(body, shooter);
        let aim = match fight {
            Some(fight) => fight.aim(),
            None => hunt.and_then(Hunt::aim),
        };
        let foe = match fight.map(Fight::foe) {
            Some(Foe::Creature(foe)) => Some(foe),
            _ => None,
        };
        let ticks = shooting.map(|mut shooting| {
            shooting.tick();
            shooting.ticks
        });
        if ticks.is_none() && aim.is_none() {
            continue;
        }
        let times = (shooter.draws, shooter.every);
        // Once the script failed it lowers its bow.
        let does = answer(script.shoot(ticks, times, aim.is_some()), &mut messages)
            .unwrap_or(ticks.map(|_| BowDoes::Lowers));
        match (does, aim) {
            (Some(BowDoes::Shoots), Some(direction)) => {
                let shot = arrow(bow, direction, shooter.flight);
                commands.spawn_batch(shot.map(|(arrow, end)| {
                    let arrow = arrow.dealing(shooter.damages);
                    match foe {
                        Some(foe) => (arrow.aimed_at(foe, entity), end),
                        None => (arrow, end),
                    }
                }));
                events.write(CreatureDid {
                    kind: creature.kind,
                    event: CreatureEvent::Shoot,
                    at: bow,
                });
            }
            (Some(BowDoes::Draws), Some(_)) => {
                commands.entity(entity).insert(Shooting::default());
                if foe.is_none() {
                    attacks.write(AttacksPlayer { creature: entity });
                }
            }
            // Without a line of flight there is nothing to shoot at.
            (Some(_), _) => {
                commands.entity(entity).remove::<Shooting>();
            }
            (None, _) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::creatures::arrows::Arrow;
    use crate::creatures::kinds::{ARCHER, CreatureKind, GLOOMER};
    use crate::creatures::tests::{Meadow, app_in_the_meadow, put};
    use crate::difficulty::Difficulty;
    use crate::modes::GameMode;
    use crate::player::testing::OwnPlayer;

    const START: Vec3 = Vec3::new(0.5, 65.0, 0.5);

    /// A test app in a meadow with a `kind` at [`START`], which faces -Z, and a
    /// player with much health at `player` from there.
    fn app_with(kind: &CreatureKind, player: Vec3) -> (App, Entity) {
        let mut app = app_in_the_meadow();
        app.insert_resource(Difficulty::Hard);
        app.world_mut()
            .spawn((Body::at(START + player, 0.0), Health::of(1000.0)));
        let creature = put(&mut app, kind, START);
        (app, creature)
    }

    fn with_player<T>(app: &mut App, act: impl FnOnce(&mut Body, &Health) -> T) -> Option<T> {
        let mut players = app.world_mut().query::<(&mut Body, &Health)>();
        let (mut body, health) = players.iter_mut(app.world_mut()).next()?;
        Some(act(&mut body, health))
    }

    fn put_wall(app: &mut App, z: i32, id: Option<&'static str>) {
        let mut meadow = app.world_mut().resource_mut::<Meadow>();
        for (x, y) in (-12..=12).flat_map(|x| (65..70).map(move |y| (x, y))) {
            match id {
                Some(id) => meadow.put(IVec3::new(x, y, z), id),
                None => meadow.take(IVec3::new(x, y, z)),
            }
        }
    }

    /// The ticks of `ticks` in which `archer` began to draw, those in which an
    /// arrow was heard to leave, and how many times the player was hit.
    fn watch(app: &mut App, archer: Entity, ticks: u32) -> (Vec<u32>, Vec<u32>, u32) {
        let (mut drawn, mut shot, mut hits) = (Vec::new(), Vec::new(), 0);
        let points = |app: &mut App| with_player(app, |_, health| health.points).unwrap_or(0.0);
        let mut before = points(app);
        for tick in 0..ticks {
            app.world_mut()
                .resource_mut::<Messages<CreatureDid>>()
                .clear();
            app.update();
            if app.world().get::<Shooting>(archer) == Some(&Shooting::default()) {
                drawn.push(tick);
            }
            let mut sounds = app.world_mut().resource_mut::<Messages<CreatureDid>>();
            let shots = sounds.drain().filter(|it| it.event == CreatureEvent::Shoot);
            shot.extend(shots.map(|_| tick));
            let now = points(app);
            hits += u32::from(now < before);
            before = now;
        }
        (drawn, shot, hits)
    }

    fn feet(app: &App, creature: Entity) -> Vec3 {
        let body = app.world().get::<CreatureBody>(creature);
        body.map_or(Vec3::NAN, |body| body.feet)
    }

    fn arrows(app: &mut App) -> usize {
        let mut arrows = app.world_mut().query::<&Arrow>();
        arrows.iter(app.world()).count()
    }

    #[test]
    fn an_archer_draws_for_a_second_and_shoots_every_two_from_where_it_stands() {
        // game-mechanics/CREATURES.md, The archer's shot; Hostile creatures:
        // damage.
        let (mut app, archer) = app_with(&ARCHER, Vec3::NEG_Z * 10.0);
        let (drawn, shot, hits) = watch(&mut app, archer, 120);
        assert!(drawn.len() >= 3, "{drawn:?}");
        for two in drawn.windows(2) {
            assert_eq!(two[1] - two[0], 40, "{drawn:?}");
        }
        for (draw, shot) in drawn.iter().zip(&shot) {
            assert_eq!(shot - draw, 20, "{drawn:?} {shot}");
        }
        assert!(hits >= 2, "a player who stands is hit: {hits}");
        assert_eq!(feet(&app, archer), START, "it comes no nearer");
    }

    #[test]
    fn an_arrow_flies_to_where_it_is_aimed_at_despite_its_fall() {
        // game-mechanics/CREATURES.md, Arrows. Against the flight tick by tick.
        let shooter = ARCHER.shoots;
        assert!(shooter.is_some(), "the archer shoots");
        let Some(Shooter { flight, .. }) = shooter else {
            return;
        };
        for target in [
            Vec3::new(3.0, 0.0, 1.0),
            Vec3::new(-9.0, 4.0, 2.0),
            Vec3::new(2.0, -6.0, 13.0),
            Vec3::new(0.0, 1.0, -16.0),
        ] {
            let direction = towards(Vec3::ZERO, target, flight).unwrap_or(Vec3::NAN);
            let (mut place, mut velocity) = (Vec3::ZERO, direction * flight.speed);
            let mut nearest = f32::INFINITY;
            for _ in 0..30 {
                for part in 0..=100 {
                    let there = place + velocity * part as f32 / 100.0;
                    nearest = nearest.min(there.distance(target));
                }
                place += velocity;
                velocity.y -= flight.drop;
            }
            assert!(nearest < 0.05, "{nearest} blocks past {target}");
        }
    }

    #[test]
    fn a_player_who_stands_is_hit_near_and_far_above_and_below() {
        for (away, up) in [
            (2.0, 0.0),
            (8.0, 4.0),
            (15.0, 0.0),
            (14.0, 5.0),
            (9.0, -4.0),
        ] {
            let (mut app, archer) = app_with(&ARCHER, Vec3::ZERO);
            let height = 65.0 + up;
            let place = Vec3::new(0.5, height, 0.5 - away);
            with_player(&mut app, |body, _| body.feet = place);
            // Below: the archer stands on the edge of a pit.
            let mut meadow = app.world_mut().resource_mut::<Meadow>();
            if up < 0.0 {
                for (x, z) in (-6..=6).flat_map(|x| (-14..=-1).map(move |z| (x, z))) {
                    for y in 61..=64 {
                        meadow.take(IVec3::new(x, y, z));
                    }
                }
            }
            let (_, shot, hits) = watch(&mut app, archer, 38);
            assert_eq!((shot.len(), hits), (1, 1), "{away} away and {up} up");
        }
    }

    #[test]
    fn a_player_who_keeps_moving_aside_is_missed() {
        // The same section: it does not aim ahead.
        let (mut app, archer) = app_with(&ARCHER, Vec3::new(-6.0, 0.0, -14.0));
        let mut hits = 0;
        let mut shots = 0;
        for _ in 0..50 {
            // At a walk.
            with_player(&mut app, |body, _| body.feet.x += 4.317 / 20.0);
            let (_, shot, hit) = watch(&mut app, archer, 1);
            hits += hit;
            shots += shot.len();
        }
        assert!(shots > 0, "it shoots");
        assert_eq!(hits, 0);
    }

    #[test]
    fn a_player_who_takes_cover_while_it_draws_is_not_shot_at() {
        // The same section: it lowers the bow, and starts over.
        let (mut app, archer) = app_with(&ARCHER, Vec3::NEG_Z * 10.0);
        let (drawn, shot, _) = watch(&mut app, archer, 15);
        assert_eq!((drawn.len(), shot.len()), (1, 0));
        put_wall(&mut app, -6, Some(STONE_ID));
        watch(&mut app, archer, 1);
        assert!(app.world().get::<Shooting>(archer).is_none(), "bow down");
        let (drawn, shot, _) = watch(&mut app, archer, 15);
        assert!(drawn.is_empty() && shot.is_empty(), "behind a wall");
        put_wall(&mut app, -6, None);
        // It was on its way around the wall and has to turn to the player first.
        let (drawn, shot, _) = watch(&mut app, archer, 100);
        assert!(!drawn.is_empty() && !shot.is_empty(), "it draws anew");
        assert_eq!(shot[0], drawn[0] + 20);

        // Out of range.
        let (mut app, archer) = app_with(&ARCHER, Vec3::NEG_Z * 15.0);
        assert_eq!(watch(&mut app, archer, 15).0.len(), 1);
        with_player(&mut app, |body, _| body.feet.z -= 4.0);
        let (_, shot, _) = watch(&mut app, archer, 6);
        assert!(shot.is_empty() && arrows(&mut app) == 0);
    }

    #[test]
    fn an_archer_without_a_clear_line_comes_nearer_until_it_has_one() {
        // The same section. The player lies in wait behind a wall it knows of.
        let (mut app, archer) = app_with(&ARCHER, Vec3::NEG_Z * 12.0);
        watch(&mut app, archer, 5);
        assert_eq!(feet(&app, archer), START, "it stands while it has one");
        let mut meadow = app.world_mut().resource_mut::<Meadow>();
        for (x, y) in (-3..=3).flat_map(|x| (65..70).map(move |y| (x, y))) {
            meadow.put(IVec3::new(x, y, -6), STONE_ID);
        }
        let (_, shot, _) = watch(&mut app, archer, 120);
        let there = feet(&app, archer);
        assert!(!shot.is_empty(), "it shoots again, from {there}");
        assert!(there.distance(START) > 3.0, "from another place: {there}");
        let player = START + Vec3::NEG_Z * 12.0;
        assert!(there.distance(player) > 2.0, "no nearer than it needs");
    }

    #[test]
    fn nothing_but_an_archer_shoots_and_not_at_a_player_in_creative_mode() {
        for (kind, mode) in [
            (&GLOOMER, GameMode::Survival),
            (&ARCHER, GameMode::Creative),
        ] {
            let (mut app, creature) = app_with(kind, Vec3::NEG_Z * 10.0);
            app.play_in(mode);
            let (drawn, shot, _) = watch(&mut app, creature, 60);
            assert!(drawn.is_empty() && shot.is_empty(), "{} {mode:?}", kind.id);
        }
    }

    #[test]
    fn an_archer_lowers_its_bow_when_its_script_fails() {
        // AGENTS.md rules 28 and 35.
        let (mut app, archer) = app_with(&ARCHER, Vec3::NEG_Z * 10.0);
        app.insert_non_send(ShootingScript::test(
            "function shoot(since)
                 if since == 5 then error('oh no') end
                 return not since and 'draws' or nil
             end",
        ));
        assert_eq!(watch(&mut app, archer, 4).0.len(), 1);
        assert!(app.world().get::<Shooting>(archer).is_some());
        let (drawn, shot, _) = watch(&mut app, archer, 60);
        assert!(drawn.is_empty() && shot.is_empty(), "{drawn:?} {shot:?}");
        assert!(app.world().get::<Shooting>(archer).is_none());
    }
}

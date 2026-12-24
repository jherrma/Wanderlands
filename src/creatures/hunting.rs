//! Hostile creatures hunt the player (`specification/MOBS.md`, Attacking,
//! Sight). One that sees a player follows them. When it loses sight of them it
//! goes to where it last saw them, looks around there, and gives up if it does
//! not see them again. One that is hurt by a player it does not see turns
//! towards the hit and looks for them there. In creative mode the player is
//! ignored.
//!
//! A creature with a [`Hunt`] is busy with a player, and only this module gives
//! it a [`Goal`]. One without is free and wanders ([`super::wandering`]); a hunt
//! that starts takes the place of its walk.
//!
//! How it strikes once it is near enough is in [`super::strikes`], how the
//! archer shoots in [`super::shooting`], how the cackler blows itself up in
//! [`super::cackling`], how a hostile creature fights back against another
//! creature in [`super::fighting_back`], and how a wolf fights in
//! [`super::wolves`]. How the murkling climbs on its way is in [`super::ways`], and
//! how it leaps at the player in [`super::leaping`].

use std::f32::consts::TAU;

use bevy::prelude::*;

use super::apart::Room;
use super::body::{CreatureBody, Steering, yaw_along};
use super::cackling::Laughing;
use super::ground::CreatureWorld;
use super::health::Living;
use super::kinds::{Hunter, kind};
use super::leaping::Leaping;
use super::shooting::{Mark, aim};
use super::sight::sees;
use super::steps::Squares;
use super::ways::{Goal, Progress, Way};
use super::wolves::Fight;
use super::{Asleep, Creature};
use crate::combat::damage::Health;
use crate::modes::GameMode;
use crate::player::movement::{Body, WIDTH};
use crate::tick::TICKS_PER_SECOND;

/// How long it looks around before it gives up: 8 seconds
/// (`game-mechanics/CREATURES.md`, Hostile creatures: speeds and sight).
const LOOK_TICKS: u32 = 8 * TICKS_PER_SECOND as u32;

/// A player has hurt a creature with a hit.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct HurtByPlayer {
    pub creature: Entity,
    /// Where the player stood.
    pub from: Vec3,
}

/// A hostile creature that is after a player.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Hunt {
    /// The place on the ground where it last knew the player to be.
    last_seen: Vec3,
    /// Whether it sees the player now.
    sees: bool,
    /// The ticks it has looked around there; `None` while it sees the player
    /// or is on its way.
    looked: Option<u32>,
    /// The way it turns to at the end of this tick, unless it walks.
    face: Option<f32>,
    /// The direction in which an archer has to shoot to hit the player it
    /// sees, if it has a clear line of flight.
    aim: Option<Vec3>,
    /// Whether it turns that way even if it walks: it was just hit.
    at_once: bool,
}

/// The turn that faces from `from` towards `to`; `None` straight above or
/// below.
pub(super) fn towards(from: Vec3, to: Vec3) -> Option<f32> {
    (to - from).xz().try_normalize().map(yaw_along)
}

/// How near the middle of `other` the creature of `body` goes to get at it, in
/// blocks. Once the two touch it goes no farther, so that it does not push the
/// other away.
pub(super) fn near_enough(body: &CreatureBody, other: &Room) -> f32 {
    if Room::of_creature(body).touches(other) {
        f32::INFINITY
    } else {
        (body.form.width + other.width) / 2.0
    }
}

/// What hunting reads and changes of a creature.
type Hunting = (
    Entity,
    &'static Creature,
    &'static CreatureBody,
    Option<&'static mut Hunt>,
    Option<&'static Way>,
);

/// One tick of what every hostile creature sees, knows and wants.
pub(super) fn hunt<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    mode: Option<Res<GameMode>>,
    mut hits: MessageReader<HurtByPlayer>,
    players: Query<(&Body, Option<&Health>)>,
    mut creatures: Query<Hunting, (Living, Without<Laughing>, Without<Fight>)>,
) {
    let hits: Vec<HurtByPlayer> = hits.read().copied().collect();
    let ignored = mode.is_some_and(|mode| *mode == GameMode::Creative);
    // A dead player waits on the death screen.
    let players: Vec<&Body> = players
        .iter()
        .filter(|(_, health)| !ignored && !health.is_some_and(Health::is_gone))
        .map(|(body, _)| body)
        .collect();
    let squares = Squares::of(&*world);
    for (entity, creature, body, hunt, way) in &mut creatures {
        let Some((kind, hunter)) = kind(creature.kind).and_then(|kind| Some((kind, kind.hunts?)))
        else {
            continue;
        };
        if ignored {
            if hunt.is_some() {
                commands.entity(entity).remove::<(Hunt, Goal)>();
            }
            continue;
        }
        let seen = players
            .iter()
            .filter(|player| sees(body, hunter.sees, player, |pos| world.collision(pos)))
            .min_by(|a, b| {
                let apart = |player: &Body| player.feet.distance_squared(body.feet);
                apart(a).total_cmp(&apart(b))
            });
        if let Some(player) = seen {
            // One in the air is followed on the ground below.
            let place = squares.ground_under(player.feet, WIDTH);
            let aim = kind.shoots.as_ref().and_then(|shooter| {
                aim((body, shooter), Mark::Player(player), |pos| {
                    world.collision(pos)
                })
            });
            let next = Hunt {
                last_seen: place.unwrap_or(player.feet),
                sees: true,
                looked: None,
                face: towards(body.feet, player.feet),
                aim,
                at_once: false,
            };
            // An archer comes no nearer than it needs to shoot.
            let within = if aim.is_some() {
                f32::INFINITY
            } else {
                near_enough(body, &Room::of_player(player))
            };
            let goal = next.goal(hunter, within);
            commands.entity(entity).insert((next, goal));
        } else if let Some(hit) = hits.iter().find(|hit| hit.creature == entity) {
            let place = squares.ground_under(hit.from, WIDTH);
            let next = Hunt {
                last_seen: place.unwrap_or(hit.from),
                sees: false,
                looked: None,
                face: towards(body.feet, hit.from),
                aim: None,
                at_once: true,
            };
            let goal = next.goal(hunter, 0.0);
            commands.entity(entity).insert((next, goal));
            search_anew(&mut commands, entity, body);
        } else if let Some(mut hunt) = hunt {
            hunt.face = None;
            hunt.aim = None;
            if std::mem::take(&mut hunt.sees) {
                // It has just lost them, maybe from afar: now it goes there.
                commands.entity(entity).insert(hunt.goal(hunter, 0.0));
                search_anew(&mut commands, entity, body);
            } else if let Some(looked) = hunt.looked.as_mut() {
                *looked += 1;
                if *looked > LOOK_TICKS {
                    commands.entity(entity).remove::<Hunt>();
                } else {
                    // Once around in that time.
                    hunt.face = Some(body.yaw + TAU / LOOK_TICKS as f32);
                }
            } else if way.is_some_and(|way| way.progress() != Progress::OnTheWay) {
                hunt.looked = Some(0);
                commands.entity(entity).remove::<Goal>();
            } else {
                commands.entity(entity).insert(hunt.goal(hunter, 0.0));
            }
        }
    }
}

/// The creature `entity` drops the way it is on, but not in the middle of a wall,
/// where it would fall: there it goes on, and searches anew at the top if it wants to
/// go elsewhere by then.
fn search_anew(commands: &mut Commands, entity: Entity, body: &CreatureBody) {
    if !body.climbing {
        commands.entity(entity).insert(Way::default());
    }
}

impl Hunt {
    /// Whether it sees the player now.
    pub fn sees(&self) -> bool {
        self.sees
    }

    /// The direction in which an archer has to shoot to hit the player, if it
    /// has a clear line of flight.
    pub fn aim(&self) -> Option<Vec3> {
        self.aim
    }

    /// The goal to go where it last knew the player to be, or `within` so many
    /// blocks of there.
    fn goal(&self, hunter: Hunter, within: f32) -> Goal {
        Goal {
            place: self.last_seen,
            speed: hunter.speed,
            within,
        }
    }
}

/// A creature that can turn: not one in the air on a leap.
type Turns = (Without<Asleep>, Without<Leaping>);

/// Creatures that hunt turn at the end of the tick, after their bodies moved:
/// one that stands faces the player or looks around, and one that was just hit
/// turns towards the hit.
pub(super) fn turn(mut creatures: Query<(&Hunt, &Steering, &mut CreatureBody), Turns>) {
    for (hunt, steering, mut body) in &mut creatures {
        if let Some(yaw) = hunt.face
            && (hunt.at_once || *steering == Steering::default())
        {
            body.yaw = yaw;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::kinds::fence::FENCE;
    use crate::blocks::kinds::glass;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::creatures::kinds::{ARCHER, CACKLER, COW, CreatureKind, GLOOMER, Nature, WOLF, all};
    use crate::creatures::tests::{Meadow, app_in_the_meadow, put};
    use crate::difficulty::Difficulty;
    use crate::save::OpenWorld;

    /// Where the creature of each test stands, facing -Z.
    const START: Vec3 = Vec3::new(0.5, 65.0, 0.5);

    /// A test app in a meadow with a `kind` at [`START`] and a player at
    /// `player` from there.
    fn app_with(kind: &CreatureKind, player: Vec3) -> (App, Entity) {
        let mut app = app_in_the_meadow();
        app.world_mut().resource_mut::<OpenWorld>().difficulty = Difficulty::Easy;
        app.world_mut().spawn(Body::at(START + player, 0.0));
        let creature = put(&mut app, kind, START);
        (app, creature)
    }

    fn wait(app: &mut App, ticks: u32) {
        for _ in 0..ticks {
            app.update();
        }
    }

    fn move_player(app: &mut App, to: Vec3) {
        let mut players = app.world_mut().query::<&mut Body>();
        for mut body in players.iter_mut(app.world_mut()) {
            body.feet = START + to;
        }
    }

    fn body(app: &App, creature: Entity) -> CreatureBody {
        let body = app.world().get::<CreatureBody>(creature).copied();
        body.unwrap_or_else(|| CreatureBody::at(GLOOMER.grown, Vec3::NAN, 0.0))
    }

    /// How far `creature` is from the place `at` from [`START`].
    fn apart(app: &App, creature: Entity, at: Vec3) -> f32 {
        body(app, creature).feet.distance(START + at)
    }

    fn hunts(app: &App, creature: Entity) -> bool {
        app.world().get::<Hunt>(creature).is_some()
    }

    /// A wall three blocks high across the way at `z` from [`START`], from `x`
    /// to the side as far as `x` to the other.
    fn wall(app: &mut App, z: i32, x: i32, id: &'static str) {
        for x in -x..=x {
            for y in 65..68 {
                app.world_mut()
                    .resource_mut::<Meadow>()
                    .put(IVec3::new(x, y, z), id);
            }
        }
    }

    #[test]
    fn every_hostile_kind_follows_a_player_it_sees_and_no_other_kind_does() {
        // The cackler and the archer stop farther away: each has tests of its
        // own.
        let walkers = all()
            .iter()
            .filter(|kind| !kind.swims && kind.flies.is_none())
            .filter(|kind| ![CACKLER.id, ARCHER.id].contains(&kind.id));
        for kind in walkers {
            let player = Vec3::new(0.0, 0.0, -10.0);
            let (mut app, creature) = app_with(kind, player);
            wait(&mut app, 60);
            if kind.nature == Nature::Hostile {
                // It stands before the player and faces them.
                let apart = apart(&app, creature, player);
                assert!((0.3..1.0).contains(&apart), "{}: {apart}", kind.id);
                assert!(body(&app, creature).yaw.abs() < 0.1, "{}", kind.id);
            } else {
                assert_eq!(body(&app, creature).feet, START, "{}", kind.id);
            }
        }
    }

    #[test]
    fn a_player_is_seen_in_front_near_enough_and_with_no_block_between() {
        // game-mechanics/CREATURES.md: 102 degrees from side to side, 70 from
        // bottom to top, 16 blocks.
        let at = |angle: f32, distance: f32| {
            let (sin, cos) = angle.to_radians().sin_cos();
            Vec3::new(-sin * distance, 0.0, -cos * distance)
        };
        for (player, seen) in [
            (at(0.0, 15.5), true),
            (at(0.0, 16.9), false),
            (at(49.0, 8.0), true),
            (at(-49.0, 8.0), true),
            (at(53.0, 8.0), false),
            (at(-53.0, 8.0), false),
            (at(180.0, 1.5), false),
            (at(0.0, 8.0) + Vec3::Y * 6.0, true),
            (at(0.0, 8.0) + Vec3::Y * 8.0, false),
        ] {
            let (mut app, gloomer) = app_with(&GLOOMER, player);
            wait(&mut app, 2);
            assert_eq!(hunts(&app, gloomer), seen, "a player at {player}");
        }
        for (id, seen) in [
            (STONE_ID, false),
            (glass::ID, false),
            (crate::blocks::breaking::WATER_ID, true),
        ] {
            let (mut app, gloomer) = app_with(&GLOOMER, at(0.0, 6.0));
            wall(&mut app, -3, 4, id);
            wait(&mut app, 2);
            assert_eq!(hunts(&app, gloomer), seen, "behind {id}");
        }
    }

    #[test]
    fn a_creature_follows_the_player_around_blocks() {
        // It sees over a fence and cannot get over it.
        let player = Vec3::new(0.0, 0.0, -6.0);
        let (mut app, gloomer) = app_with(&GLOOMER, player);
        for x in -4..=4 {
            app.world_mut()
                .resource_mut::<Meadow>()
                .put(IVec3::new(x, 65, -3), FENCE.id);
        }
        wait(&mut app, 120);
        let apart = apart(&app, gloomer, player);
        assert!(apart < 1.0, "{apart} blocks from the player");
    }

    #[test]
    fn a_player_who_walks_away_is_caught_and_one_who_runs_is_not() {
        // game-mechanics/PLAYER.md, Player: movement: 4.317 and 7 blocks per
        // second.
        for (speed, caught) in [(4.317, true), (7.0, false)] {
            let from = Vec3::new(0.0, 0.0, -4.0);
            let (mut app, gloomer) = app_with(&GLOOMER, from);
            let mut nearest = f32::INFINITY;
            for tick in 0..120 {
                let player = from - Vec3::Z * (speed * tick as f32 / 20.0);
                move_player(&mut app, player);
                app.update();
                nearest = nearest.min(apart(&app, gloomer, player));
            }
            assert_eq!(nearest < 1.0, caught, "at {speed}: {nearest}");
        }
    }

    #[test]
    fn a_creature_that_loses_the_player_looks_where_it_last_saw_them() {
        let player = Vec3::new(0.0, 0.0, -10.0);
        for comes_back in [false, true] {
            let (mut app, gloomer) = app_with(&GLOOMER, player);
            wait(&mut app, 5);
            move_player(&mut app, Vec3::new(0.0, 0.0, 40.0));
            wait(&mut app, 45);
            assert!(apart(&app, gloomer, player) < 1.0, "it went there");
            assert!(hunts(&app, gloomer), "it looks around");
            if comes_back {
                // From behind: it sees them as it looks around.
                let behind = player + Vec3::Z * 8.0;
                move_player(&mut app, behind);
                wait(&mut app, 180);
                assert!(apart(&app, gloomer, behind) < 1.0, "it follows again");
                continue;
            }
            let mut faced = [false; 4];
            let mut looked = 0;
            while hunts(&app, gloomer) && looked < 400 {
                app.update();
                looked += 1;
                let yaw = body(&app, gloomer).yaw.rem_euclid(TAU);
                faced[(yaw / TAU * 4.0) as usize % 4] = true;
            }
            // It got there within the 45 ticks of the wait.
            assert!((115..=165).contains(&looked), "8 seconds: {looked}");
            assert_eq!(faced, [true; 4], "to every side");
            let there = body(&app, gloomer).feet;
            wait(&mut app, 20);
            assert_eq!(body(&app, gloomer).feet, there, "it gave up");
        }
    }

    #[test]
    fn a_creature_hit_by_a_player_it_does_not_see_turns_and_looks_there() {
        let from = Vec3::new(0.0, 0.0, 2.0);
        for stays in [true, false] {
            let (mut app, gloomer) = app_with(&GLOOMER, from);
            // Its way there leads around a fence, so it starts to the side.
            for x in -3..=3 {
                app.world_mut()
                    .resource_mut::<Meadow>()
                    .put(IVec3::new(x, 65, 1), FENCE.id);
            }
            wait(&mut app, 5);
            assert!(!hunts(&app, gloomer), "the player is behind it");
            app.world_mut().write_message(HurtByPlayer {
                creature: gloomer,
                from: START + from,
            });
            if !stays {
                move_player(&mut app, Vec3::new(0.0, 0.0, 40.0));
            }
            app.update();
            let yaw = body(&app, gloomer).yaw;
            assert!((yaw.abs() - TAU / 2.0).abs() < 0.01, "it turned: {yaw}");
            wait(&mut app, 80);
            let apart = apart(&app, gloomer, from);
            assert!(apart < 1.0, "{apart} from there, the player there: {stays}");
        }
    }

    #[test]
    fn a_player_in_creative_mode_or_dead_is_left_alone() {
        let player = Vec3::new(0.0, 0.0, -10.0);
        for creative in [true, false] {
            let (mut app, gloomer) = app_with(&GLOOMER, player);
            wait(&mut app, 5);
            assert!(hunts(&app, gloomer));
            if creative {
                app.insert_resource(GameMode::Creative);
                app.world_mut().write_message(HurtByPlayer {
                    creature: gloomer,
                    from: START + player,
                });
            } else {
                let mut players = app.world_mut().query_filtered::<Entity, With<Body>>();
                let dead: Vec<Entity> = players.iter(app.world()).collect();
                for player in dead {
                    app.world_mut().entity_mut(player).insert(Health::of(0.0));
                }
            }
            wait(&mut app, 2);
            let seen = app.world().get::<Hunt>(gloomer);
            assert!(
                seen.is_none_or(|hunt| !creative && hunt.face.is_none()),
                "creative: {creative}"
            );
        }
    }

    #[test]
    fn friendly_creatures_and_wolves_do_not_hunt_a_player_who_hits_them() {
        // specification/MOBS.md, Sight, is for hostile creatures only.
        for kind in [&COW, &WOLF] {
            let (mut app, creature) = app_with(kind, Vec3::new(0.0, 0.0, -2.0));
            app.world_mut().write_message(HurtByPlayer {
                creature,
                from: START,
            });
            wait(&mut app, 5);
            assert!(!hunts(&app, creature), "{}", kind.id);
        }
    }
}

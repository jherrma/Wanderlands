//! The murkling leaps at its target (`specification/MOBS.md`, Leaping;
//! `game-mechanics/CREATURES.md`, Hostile creatures: speeds and sight): at the
//! player it hunts and sees, or at the tamed wolf it fights. It jumps when the
//! target is near, but not yet so near that it can bite, and the way there is
//! clear: when a flight from where it stands, which no block, water, lava or fire
//! gets in the way of, ends where it can bite.
//!
//! When and how high it leaps is in the script `data/scripts/core/murkling.lua`; this
//! module asks it, looks whether the way is clear and carries the leap out.
//!
//! In the air it does not steer: it flies to where its target stood as it jumped,
//! up to where the two would touch. Whatever moved away in the meantime is
//! missed. A leap is a strike, whose bite is in [`super::strikes`].

use bevy::prelude::*;

use super::Creature;
use super::apart::Room;
use super::body::{CreatureBody, CreatureBox, Steering};
use super::ground::CreatureWorld;
use super::health::Living;
use super::hunting::Hunt;
use super::kinds::kind;
use super::sight::is_room_behind_a_block;
use super::steps::Squares;
use super::strikes::{REACH, Striking};
use super::ways::Way;
use super::wolves::{Fight, Foe};
use crate::combat::damage::Health;
use crate::messages::MessageLog;
use crate::player::movement::{Body, CONTACT, GRAVITY, jump_speed};
use crate::scripting::creatures::{BeforeLeap, Leap, MurklingScript};
use crate::scripting::mods::stopped_message;
use crate::tick::TICKS_PER_SECOND;

/// A flight that takes more ticks than this is no leap. No rule of the game: it ends
/// the look along the way.
const LONGEST: u32 = TICKS_PER_SECOND as u32;
/// How far a flight that nothing stops may be off its line, in blocks, for the
/// rounding of places far out in the world. No rule of the game.
const OFF: f32 = 0.05;

/// A murkling in the air on a leap: it goes on as it jumped.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Leaping;

/// A murkling that has leapt.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Leapt {
    /// The ticks since it jumped.
    ticks: u32,
}

/// What leaping reads and changes of a creature.
type Leaper = (
    Entity,
    &'static Creature,
    &'static mut CreatureBody,
    &'static mut Steering,
    Option<&'static Hunt>,
    Option<&'static Fight>,
    Has<Striking>,
    Has<Leaping>,
    Option<&'static mut Leapt>,
);

/// One tick of every murkling that may leap or is on a leap.
pub(super) fn leap<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    mut script: NonSendMut<MurklingScript>,
    mut messages: Option<ResMut<MessageLog>>,
    players: Query<(&Body, Option<&Health>), Without<Creature>>,
    mut creatures: Query<Leaper, Living>,
) {
    let squares = Squares::of(&*world);
    for (entity, _, body, _, _, _, _, leaping, leapt) in &mut creatures {
        if leaping && (body.on_ground || !squares.is_harmless(body.creature_box())) {
            // It has landed: it finds its way anew from here.
            commands
                .entity(entity)
                .insert(Way::default())
                .remove::<Leaping>();
        }
        if let Some(mut leapt) = leapt {
            leapt.ticks = leapt.ticks.saturating_add(1);
        }
    }
    let mut jumps = Vec::new();
    for (entity, creature, body, _, hunt, fight, striking, leaping, leapt) in &creatures {
        let leaps = kind(creature.kind).is_some_and(|kind| kind.leaps);
        if !leaps || !body.on_ground || striking || leaping {
            continue;
        }
        let target = match fight.map(Fight::foe) {
            Some(Some(Foe::Creature(foe))) => {
                let foe = creatures.get(foe).ok();
                foe.map(|(_, _, other, ..)| Room::of_creature(other))
            }
            Some(_) => None,
            None if hunt.is_some_and(Hunt::sees) => players
                .iter()
                .filter(|(_, health)| !health.is_some_and(Health::is_gone))
                .map(|(player, _)| Room::of_player(player))
                .min_by(|a, b| {
                    let apart = |room: &Room| room.feet.distance_squared(body.feet);
                    apart(a).total_cmp(&apart(b))
                }),
            None => None,
        };
        let Some(target) = target else { continue };
        let can_bite = can_bite(body, &target);
        // At one in the air it leaps where they come down.
        let place = squares.ground_under(target.feet, target.width);
        let target = Room {
            feet: place.unwrap_or(target.feet),
            ..target
        };
        let way = target.feet - body.feet;
        let answer = script.leap(BeforeLeap {
            apart: way.length(),
            rise: way.y,
            can_bite,
            since: leapt.map(|leapt| leapt.ticks as f32 / TICKS_PER_SECOND as f32),
        });
        match answer {
            Ok(leap) => {
                let flight = leap.and_then(|leap| flight(&squares, body, target, leap));
                jumps.extend(flight.map(|flight| (entity, flight)));
            }
            Err(error) => {
                error!("{error}");
                if let Some(messages) = &mut messages {
                    messages.post(stopped_message(&error));
                }
            }
        }
    }
    for (entity, (speed, along)) in jumps {
        if let Ok((_, _, mut body, mut steering, ..)) = creatures.get_mut(entity) {
            body.vertical_speed = speed;
            *steering = along;
            commands.entity(entity).insert((Leaping, Leapt::default()));
        }
    }
}

/// The upward speed, in blocks per tick, with which the creature of `body` begins
/// `leap` at `target`, and the way it then flies; `None` where the way is not clear.
fn flight<W: CreatureWorld>(
    squares: &Squares<W>,
    body: &CreatureBody,
    target: Room,
    leap: Leap,
) -> Option<(f32, Steering)> {
    let speed = jump_speed(leap.height);
    let way = target.feet - body.feet;
    let along = way.xz().try_normalize()?;
    let far = way.xz().length() - (body.form.width + target.width) / 2.0;
    if far <= 0.0 || !squares.is_harmless(body.creature_box()) {
        return None;
    }
    let in_a_tick = far / ticks_to(speed, way.y)? as f32;
    let steering = Steering::walk(along, in_a_tick * TICKS_PER_SECOND as f32);
    let mut flies = CreatureBody {
        vertical_speed: speed,
        ..*body
    };
    let landed = (1..=LONGEST).find_map(|tick| {
        let landed = flies.tick(steering, false, false, |pos| squares.collision(pos));
        let line = body.feet.xz() + along * in_a_tick * tick as f32;
        let is_free =
            flies.feet.xz().distance(line) <= OFF && squares.is_harmless(flies.creature_box());
        // The end of the look: at the ground, or at what is in the way.
        (landed || !is_free).then_some(landed && is_free)
    });
    let arrives = landed == Some(true)
        && (flies.feet.y - body.feet.y).abs() <= leap.most_rise + CONTACT
        && can_bite(&flies, &target)
        && !is_room_behind_a_block(&flies, (target.feet, target.height), |pos| {
            squares.collision(pos)
        });
    arrives.then_some((speed, steering))
}

/// Whether the creature of `body` is near enough to `target` to bite it.
fn can_bite(body: &CreatureBody, target: &Room) -> bool {
    let half = Vec3::new(target.width / 2.0, 0.0, target.width / 2.0);
    let area = CreatureBox {
        min: target.feet - half,
        max: target.feet + half + Vec3::Y * target.height,
    };
    body.hit_box().distance_to(area) <= REACH
}

/// The ticks a leap that begins with the upward `speed` takes until it comes down to
/// the level `rise` above its start.
fn ticks_to(mut speed: f32, rise: f32) -> Option<u32> {
    let mut level = 0.0;
    (1..=LONGEST).find(|_| {
        speed -= GRAVITY;
        level += speed;
        speed < 0.0 && level <= rise
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::breaking::WATER_ID;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::creatures::health::Vitals;
    use crate::creatures::kinds::{CreatureKind, GLOOMER, MURKLING, WOLF};
    use crate::creatures::tests::{Meadow, app_in_the_meadow, put};
    use crate::creatures::wolves::{AttacksPlayer, tame};
    use crate::difficulty::Difficulty;
    use crate::modes::GameMode;
    use crate::save::OpenWorld;

    /// Where the creature of each test stands, facing -Z.
    const START: Vec3 = Vec3::new(0.5, 65.0, 0.5);
    /// Enough health to be bitten many times.
    const MUCH: f32 = 1000.0;
    /// On easy a bite takes 2 points (game-mechanics/CREATURES.md, Hostile
    /// creatures: damage).
    const BITE: f32 = 2.0;

    /// A test app in a meadow on easy with a `kind` at [`START`] and a player `at`
    /// from there.
    fn app_with(kind: &CreatureKind, at: Vec3) -> (App, Entity, Entity) {
        let mut app = app_in_the_meadow();
        app.world_mut().resource_mut::<OpenWorld>().difficulty = Difficulty::Easy;
        let player = (Body::at(START + at, 0.0), Health::of(MUCH));
        let player = app.world_mut().spawn(player).id();
        let creature = put(&mut app, kind, START);
        (app, creature, player)
    }

    fn put_block(app: &mut App, pos: IVec3, id: &'static str) {
        app.world_mut().resource_mut::<Meadow>().put(pos, id);
    }

    fn move_to(app: &mut App, player: Entity, at: Vec3) {
        if let Some(mut body) = app.world_mut().get_mut::<Body>(player) {
            body.feet = START + at;
        }
    }

    fn body(app: &App, creature: Entity) -> CreatureBody {
        let body = app.world().get::<CreatureBody>(creature).copied();
        body.unwrap_or_else(|| CreatureBody::at(MURKLING.grown, Vec3::NAN, 0.0))
    }

    fn points(app: &App, being: Entity) -> f32 {
        let health = app.world().get::<Health>(being);
        health.map_or(0.0, |health| health.points)
    }

    fn is_in_the_air(app: &App, creature: Entity) -> bool {
        !body(app, creature).on_ground
    }

    /// Lets `creature` go on until it is in the air, for at most `ticks` ticks,
    /// and gives where it jumped from.
    fn wait_for_a_leap(app: &mut App, creature: Entity, ticks: u32) -> Option<Vec3> {
        // It is put down on the ground in its first tick.
        app.update();
        (0..ticks).find_map(|_| {
            let before = body(app, creature).feet;
            app.update();
            is_in_the_air(app, creature).then_some(before)
        })
    }

    /// Lets `creature` fly until it lands, and gives its feet in each tick, the
    /// last on the ground.
    fn fly(app: &mut App, creature: Entity) -> Vec<Vec3> {
        let mut places = vec![body(app, creature).feet];
        for _ in 0..40 {
            app.update();
            places.push(body(app, creature).feet);
            if !is_in_the_air(app, creature) {
                break;
            }
        }
        places
    }

    #[test]
    fn a_murkling_leaps_at_a_player_within_three_blocks_and_bites_as_it_lands() {
        let far = Vec3::NEG_Z * 8.0;
        let (mut app, murkling, player) = app_with(&MURKLING, far);
        let from = wait_for_a_leap(&mut app, murkling, 60).unwrap_or(Vec3::NAN);
        let apart = from.distance(START + far);
        assert!((2.6..=3.0).contains(&apart), "from {apart} blocks away");
        let mut highest: f32 = 0.0;
        while is_in_the_air(&app, murkling) && highest < 2.0 {
            assert_eq!(points(&app, player), MUCH, "no bite in the air");
            highest = highest.max(body(&app, murkling).feet.y - from.y);
            app.update();
        }
        assert!((0.9..=1.2).contains(&highest), "{highest} blocks high");
        assert_eq!(points(&app, player), MUCH - BITE, "it bites as it lands");
        for _ in 0..9 {
            app.update();
        }
        assert_eq!(points(&app, player), MUCH - BITE, "and only once");
    }

    #[test]
    fn a_player_who_steps_aside_is_not_bitten_and_the_murkling_does_not_follow_in_the_air() {
        let (mut app, murkling, player) = app_with(&MURKLING, Vec3::NEG_Z * 2.8);
        assert!(wait_for_a_leap(&mut app, murkling, 5).is_some());
        // At the speed at which the player walks (game-mechanics/PLAYER.md,
        // Player: movement).
        for tick in 1..=20 {
            let aside = Vec3::X * (4.317 / 20.0) * tick as f32;
            move_to(&mut app, player, Vec3::NEG_Z * 2.8 + aside);
            app.update();
            assert_eq!(body(&app, murkling).feet.x, START.x, "straight on");
            if !is_in_the_air(&app, murkling) {
                break;
            }
        }
        assert!(!is_in_the_air(&app, murkling), "it landed");
        assert!(body(&app, murkling).feet.z < START.z - 1.5, "it flew there");
        assert_eq!(points(&app, player), MUCH);
    }

    #[test]
    fn it_leaps_again_after_three_seconds_and_only_runs_up_and_bites_between() {
        let (mut app, murkling, player) = app_with(&MURKLING, Vec3::NEG_Z * 2.8);
        let (mut leaps, mut bites) = (Vec::new(), Vec::new());
        let mut flew = false;
        for tick in 0..200 {
            // The player gets away from it again and again, still in its sight, and
            // far enough that it may strike again once it has caught up.
            let feet = body(&app, murkling).feet;
            if tick > 0 && tick % 50 == 0 {
                move_to(&mut app, player, feet - START + Vec3::NEG_Z * 9.0);
            }
            let before = points(&app, player);
            app.update();
            let flies = tick > 0 && is_in_the_air(&app, murkling);
            if flies && !flew {
                leaps.push(tick);
            }
            flew = flies;
            if points(&app, player) < before {
                bites.push(tick);
            }
        }
        assert!(leaps.len() >= 2, "{leaps:?}");
        for two in leaps.windows(2) {
            assert!(two[1] - two[0] >= 60, "{leaps:?}");
        }
        assert!(bites.len() > leaps.len(), "{bites:?}, leaps {leaps:?}");
    }

    #[test]
    fn it_leaps_up_and_down_one_block_and_no_more() {
        for (rise, leaps) in [(1, true), (-1, true), (2, false), (-2, false)] {
            let (mut app, murkling, _) = app_with(&MURKLING, Vec3::new(0.0, rise as f32, -2.2));
            // The ground from one or two blocks before the murkling on: it lands
            // clear of the edge.
            let edge = if rise < 0 { -1 } else { -2 };
            for (x, z) in (-4..=4).flat_map(|x| (-8..=edge).map(move |z| (x, z))) {
                for y in 65..65 + rise {
                    put_block(&mut app, IVec3::new(x, y, z), STONE_ID);
                }
                for y in 65 + rise..65 {
                    app.world_mut()
                        .resource_mut::<Meadow>()
                        .take(IVec3::new(x, y, z));
                }
            }
            let jumped = wait_for_a_leap(&mut app, murkling, 3).is_some();
            assert_eq!(jumped, leaps, "{rise} blocks");
            if leaps {
                let end = fly(&mut app, murkling).last().map(|feet| feet.y);
                assert_eq!(end, Some(START.y + rise as f32));
            }
        }
    }

    #[test]
    fn it_leaps_only_where_the_way_is_clear() {
        // A low roof; water on the way; a block whose corner is in the way of its
        // body and not of its sight.
        let ahead = Vec3::NEG_Z * 2.8;
        let aside = Vec3::new(-1.7, 0.0, -2.3);
        let (wide, corner) = (-6..=6, -1..=-1);
        for (at, xs, blocks, leaps) in [
            (ahead, &wide, vec![], true),
            (
                ahead,
                &wide,
                vec![(66, 0, STONE_ID), (66, -1, STONE_ID)],
                false,
            ),
            (ahead, &wide, vec![(65, -1, WATER_ID)], false),
            (aside, &corner, vec![], true),
            (aside, &corner, vec![(65, 0, STONE_ID)], false),
        ] {
            let (mut app, murkling, _) = app_with(&MURKLING, at);
            for x in xs.clone() {
                for &(y, z, id) in &blocks {
                    put_block(&mut app, IVec3::new(x, y, z), id);
                }
            }
            // In its first tick it is put down on the ground; in the next it may leap.
            app.update();
            let hunts = app.world().get::<Hunt>(murkling).is_some_and(Hunt::sees);
            assert!(hunts, "it sees the player: {blocks:?}");
            app.update();
            assert_eq!(is_in_the_air(&app, murkling), leaps, "{blocks:?}");
        }
    }

    #[test]
    fn it_leaps_at_a_tamed_wolf_it_fights_and_bites_it() {
        // In creative mode the player is ignored, so only the wolf is left.
        let (mut app, murkling, _) = app_with(&MURKLING, Vec3::new(6.0, 0.0, 12.0));
        app.insert_resource(GameMode::Creative);
        let wolf = put(&mut app, &WOLF, START + Vec3::Z * 3.0);
        tame(app.world_mut().entity_mut(wolf));
        for (being, kind) in [(murkling, &MURKLING), (wolf, &WOLF)] {
            app.world_mut()
                .entity_mut(being)
                .insert((Health::of(MUCH), Vitals::hurt_before(kind, MUCH)));
        }
        app.world_mut()
            .write_message(AttacksPlayer { creature: murkling });
        // The wolf bites it, and is then thrown far back, again and again.
        let mut bitten = false;
        for tick in 0..400 {
            if app.world().get::<Fight>(murkling).is_some() && tick % 80 == 0 {
                let away = body(&app, murkling).feet + Vec3::Z * 15.0;
                if let Some(mut wolf) = app.world_mut().get_mut::<CreatureBody>(wolf) {
                    wolf.feet = away;
                }
            }
            let (before, flew) = (points(&app, wolf), app.world().get::<Leaping>(murkling));
            let flew = flew.is_some();
            app.update();
            let landed = flew && !is_in_the_air(&app, murkling);
            bitten |= landed && points(&app, wolf) == before - BITE;
        }
        assert!(bitten, "a leap ended with a bite");
    }

    #[test]
    fn no_other_creature_leaps_and_no_murkling_at_a_player_it_does_not_hunt() {
        for (kind, at, mode) in [
            (&GLOOMER, Vec3::NEG_Z * 2.8, GameMode::Survival),
            (&MURKLING, Vec3::NEG_Z * 2.8, GameMode::Creative),
            // Behind it, where it does not see them.
            (&MURKLING, Vec3::Z * 2.8, GameMode::Survival),
        ] {
            let (mut app, creature, _) = app_with(kind, at);
            app.insert_resource(mode);
            let leap = wait_for_a_leap(&mut app, creature, 40);
            assert_eq!(leap, None, "{} {mode:?} {at}", kind.id);
        }
    }
}

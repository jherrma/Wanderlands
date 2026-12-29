//! Everyone sees the same creatures, arrows and falling blocks in the same places.

use super::land::{content, flat_land, world_state};
use super::slots::{frames, set_block};
use super::*;
use crate::creatures::arrows::{Arrow, Flight, arrow};
use crate::creatures::body::CreatureBody;
use crate::creatures::draws::CreatureDraws;
use crate::creatures::health::{Dying, Vitals};
use crate::creatures::kinds::{ARCHER, COW, CreatureKind, GLOOMER, MURKLING, OWL};
use crate::creatures::minds::AtEase;
use crate::creatures::shooting::Shooting;
use crate::creatures::strikes::Striking;
use crate::creatures::vanishing::Fading;
use crate::creatures::{Creature, creature};
use crate::difficulty::Difficulty;
use crate::falling::FallingBlocks;
use crate::multiplayer::land::content_digest;
use crate::player::testing::OwnPlayer;
use crate::protocol::{
    Appear, Bearing, Change, EntityLook, FullId, Kind, KindAdded, Moved, Point, Positions,
};

const SAND_BLOCK: &str = "wanderlands:block:sand";

/// A world with a guest and a `kind` that stands `far` blocks from both, in which
/// nothing is left to chance and no other creature appears.
pub(super) fn with(kind: &'static CreatureKind, far: Vec3) -> (Party, Entity) {
    let (mut party, _) = Party::walking();
    party.app.insert_resource(Difficulty::Easy);
    let start = party.app.own::<Body>().feet;
    let world = party.app.world_mut();
    world.remove_resource::<CreatureDraws>();
    // Night, in which no creature fades.
    world.resource_mut::<PlayTime>().start = 18_000;
    let its = world.spawn(creature(kind, false, start + far, 1.0)).id();
    frames(&mut party, 4);
    (party, its)
}

/// The one creature a guest sees, with what they see it do.
type Sight = (
    &'static Creature,
    &'static CreatureBody,
    &'static Vitals,
    (Has<Dying>, Has<Fading>, Has<AtEase>),
    (Has<Striking>, Has<Shooting>),
);

fn seen<T>(
    party: &mut Party,
    see: impl FnOnce(<Sight as bevy::ecs::query::QueryData>::Item<'_, '_>) -> T,
) -> Option<T> {
    let world = party.visitor.world_mut();
    let mut creatures = world.query::<Sight>();
    creatures.single(world).ok().map(see)
}

// specification/MOBS.md, Saving and loading: every player sees the same creatures in
// the same places. Health and death: one that is hurt shows it, and one that dies falls
// and fades away.
#[test]
fn a_guest_sees_a_creature_walk_get_hurt_and_die() {
    let (mut party, cow) = with(&COW, Vec3::new(3.0, 0.0, 3.0));
    let at_host = |party: &Party| party.app.world().get::<CreatureBody>(cow).copied();
    let looks = seen(&mut party, |(creature, body, vitals, ..)| {
        (*creature, body.yaw, vitals.is_hurt())
    });
    let is = party.app.world().get::<Creature>(cow).copied();
    assert_eq!(looks.map(|(creature, ..)| creature), is);
    assert_eq!(looks.map(|(.., hurt)| hurt), Some(false));

    if let Some(mut body) = party.app.world_mut().get_mut::<CreatureBody>(cow) {
        body.feet.x += 2.0;
        body.yaw = -2.0;
    }
    frames(&mut party, 12);
    let (Some(is), Some(sees)) = (at_host(&party), seen(&mut party, |(_, body, ..)| *body)) else {
        unreachable!("the cow is there");
    };
    assert!(
        sees.feet.distance(is.feet) < 0.5,
        "{} {}",
        sees.feet,
        is.feet
    );
    assert!((sees.yaw - is.yaw).abs() < 0.2, "{} {}", sees.yaw, is.yaw);

    let hurt = |party: &mut Party, points| {
        let mut entity = party.app.world_mut().entity_mut(cow);
        entity.insert(crate::combat::damage::Health::of(points));
        frames(party, 3);
    };
    hurt(&mut party, 3.0);
    let is_hurt = |party: &mut Party| seen(party, |(_, _, vitals, ..)| vitals.is_hurt());
    assert_eq!(is_hurt(&mut party), Some(true));
    frames(&mut party, 12);
    assert_eq!(is_hurt(&mut party), Some(false));

    hurt(&mut party, 0.0);
    assert_eq!(seen(&mut party, |(.., (dies, ..), _)| dies), Some(true));
    frames(&mut party, 45);
    assert_eq!(seen(&mut party, |_| ()), None, "it is gone");
}

// PROTOCOL.md, Playing: also after a connection that has brought nothing for a while.
#[test]
fn a_guest_who_missed_where_a_creature_went_sees_it_there_later() {
    let (mut party, cow) = with(&COW, Vec3::new(3.0, 0.0, 3.0));
    if let Some(mut body) = party.app.world_mut().get_mut::<CreatureBody>(cow) {
        body.feet.x += 2.0;
    }
    (0..40).for_each(|_| party.frame_that_loses_places(true));
    let is = party.app.world().get::<CreatureBody>(cow).map(|it| it.feet);
    let sees = |party: &mut Party| {
        let feet = seen(party, |(_, body, ..)| body.feet);
        feet.zip(is).map(|(sees, is)| sees.distance(is))
    };
    assert!(sees(&mut party) > Some(1.5), "it is not told of yet");
    frames(&mut party, 110);
    assert!(sees(&mut party).is_some_and(|apart| apart < 0.1));
}

// specification/MOBS.md, Attacking, Kinds of creature: the player can see the archer
// draw; a strike is seen.
#[test]
fn a_guest_sees_every_strike_and_every_shot() {
    for (kind, far) in [(&GLOOMER, 1.0), (&ARCHER, 6.0)] {
        let (mut party, its) = with(kind, Vec3::Z * -far);
        party.app.own_mut::<crate::combat::damage::Health>().points = 1000.0;
        let mut begun = 0;
        let mut before = false;
        for _ in 0..100 {
            if let Some(mut body) = party.app.world_mut().get_mut::<CreatureBody>(its) {
                // It looks at the players.
                body.yaw = std::f32::consts::PI;
            }
            party.frame();
            let attacks = seen(&mut party, |(.., (strikes, shoots))| strikes || shoots);
            let attacks = attacks.unwrap_or_default();
            begun += u32::from(attacks && !before);
            before = attacks;
        }
        assert!(begun >= 2, "{}: {begun}", kind.id);
    }
}

// specification/MOBS.md, Where creatures vanish; specification/BIRDS.md.
#[test]
fn a_guest_sees_a_creature_fade_and_a_bird_in_the_air() {
    let (mut party, gloomer) = with(&GLOOMER, Vec3::Z * 12.0);
    let fades = |party: &mut Party| seen(party, |(.., (_, fades, _), _)| fades);
    assert_eq!(fades(&mut party), Some(false));
    let half = Fading::half_gone();
    party.app.world_mut().entity_mut(gloomer).insert(half);
    party.app.world_mut().resource_mut::<PlayTime>().start = 6_000;
    frames(&mut party, 3);
    assert_eq!(fades(&mut party), Some(true));

    let (mut party, owl) = with(&OWL, Vec3::Y * 3.0);
    let flies = |party: &mut Party| {
        let form = seen(party, |(_, body, ..)| body.form);
        form == OWL.flies.map(|flier| flier.flying)
    };
    assert!(!flies(&mut party));
    if let (Some(mut body), Some(flier)) = (
        party.app.world_mut().get_mut::<CreatureBody>(owl),
        OWL.flies,
    ) {
        body.form = flier.flying;
    }
    frames(&mut party, 3);
    assert!(flies(&mut party));
}

// specification/MOBS.md, How creatures move, Climbing.
#[test]
fn a_guest_sees_a_creature_upright_against_the_wall_it_climbs() {
    let (mut party, murkling) = with(&MURKLING, Vec3::Z * 9.0);
    let start = party.app.own::<Body>().feet;
    for y in 0..4 {
        let place = start.floor().as_ivec3() + IVec3::Y * y;
        set_block(&mut party.app, place, STONE_ID);
    }
    // It sees the players and climbs up to them.
    let world = party.app.world_mut();
    if let Some(mut body) = world.get_mut::<CreatureBody>(murkling) {
        body.yaw = 0.0;
    }
    for mut body in world.query::<&mut Body>().iter_mut(world) {
        *body = Body::at(start + Vec3::Y * 4.0, 0.0);
    }
    let mut climbs = 0;
    let mut upright = 0;
    for _ in 0..100 {
        party.frame();
        let is = party.app.world().get::<CreatureBody>(murkling);
        climbs += u32::from(is.is_some_and(|body| body.raised == (1.0, 1.0)));
        let sees = seen(&mut party, |(_, body, ..)| body.raised);
        upright += u32::from(sees == Some((1.0, 1.0)));
    }
    assert!(climbs > 20, "it climbs: {climbs}");
    assert!(upright.abs_diff(climbs) < 5, "{upright} of {climbs}");
    let sees = seen(&mut party, |(_, body, ..)| body.raised);
    assert_eq!(sees, Some((0.0, 0.0)), "it is on top");
}

// specification/MOBS.md, Arrows: the player can see the arrow fly.
#[test]
fn a_guest_sees_where_an_arrow_flies_and_points() {
    let (mut party, _) = Party::walking();
    let start = party.app.own::<Body>().feet + Vec3::new(0.0, 3.0, 5.0);
    let direction = Vec3::new(1.0, 0.4, -0.7).normalize();
    let flight = Flight {
        speed: 0.5,
        drop: 0.0,
    };
    let Some(shot) = arrow(start, direction, flight) else {
        unreachable!("it can fly");
    };
    party.app.world_mut().spawn(shot);
    frames(&mut party, 12);
    let arrow = |app: &mut App| {
        let world = app.world_mut();
        world.query::<&Arrow>().single(world).ok().cloned()
    };
    let (Some(is), Some(sees)) = (arrow(&mut party.app), arrow(&mut party.visitor)) else {
        unreachable!("it still flies");
    };
    assert!(is.place.distance(start) > 4.0);
    assert!(sees.place.distance(is.place) < 2.0, "{}", sees.place);
    assert!(sees.direction.distance(direction) < 0.001);
}

// specification/FALLING-BLOCKS.md, When a block falls: it is seen to fall.
#[test]
fn a_guest_sees_a_block_fall_and_land() {
    let (mut party, _) = Party::walking();
    let ground = party.app.own::<Body>().feet.floor().as_ivec3() + IVec3::new(4, 0, 0);
    set_block(&mut party.app, ground + IVec3::Y * 6, SAND_BLOCK);
    let falling = |app: &App| {
        let blocks = &app.world().resource::<FallingBlocks>().blocks;
        blocks.iter().map(|it| (it.id.clone(), it.bottom)).next()
    };
    let mut seen = Vec::new();
    for _ in 0..30 {
        party.frame();
        seen.extend(falling(&party.visitor));
    }
    assert!(seen.len() > 5, "{seen:?}");
    assert!(seen.iter().all(|(id, _)| id == SAND_BLOCK));
    assert!(seen.windows(2).all(|two| two[1].1 <= two[0].1), "{seen:?}");
    assert_eq!(falling(&party.visitor), None);
    let world = party.visitor.world().resource::<MadeWorld>();
    assert_eq!(world.block_id(ground), Some(SAND_BLOCK));
}

// AGENTS.md rules 28 and 35: a bad server must not crash a game.
#[test]
fn impossible_creatures_end_the_visit_and_no_other_crashes_it() {
    let (Some(position), Some(turn)) = (
        Point::new(Vec3::splat(-2_147_483_648.0)),
        crate::protocol::Turn::new(0.0, 0.0),
    ) else {
        unreachable!("they are in range");
    };
    let bearing = |hurt| Bearing {
        hurt,
        dying: hurt,
        ducking: true,
        swimming: true,
        keeps_footing: true,
    };
    let creature = |kind, all| EntityLook::Creature {
        kind: Kind(kind),
        young: all,
        fading: all,
        attacking: all,
        upright: all,
        flying: all,
        at_ease: all,
    };
    let falling = |kind| EntityLook::FallingBlock(super::land::look(kind));
    let appear = |entity, look| {
        ServerMessage::Appear(Appear {
            entity: EntityId(entity),
            look,
            bearing: bearing(false),
            position,
            turn,
        })
    };
    let change = |look| {
        ServerMessage::Change(Change {
            entity: EntityId(1),
            look,
            bearing: bearing(true),
        })
    };
    let moved = Moved {
        entity: EntityId(1),
        position,
        turn,
    };
    let moved = ServerMessage::Positions(Positions {
        tick: 9,
        moved: List::new(vec![moved]).unwrap_or_default(),
    });
    // `content` has the kinds 0 and 1.
    let (cow, gloomer) = (2, 3);
    let peaceful = ServerMessage::World(crate::protocol::World {
        time_of_day: 0,
        difficulty: Difficulty::Peaceful,
        game_mode: default(),
    });
    for (case, says, stays) in [
        (
            "a hostile creature on peaceful",
            vec![
                appear(1, creature(gloomer, false)),
                peaceful,
                change(creature(gloomer, true)),
                moved.clone(),
                change(creature(gloomer, false)),
            ],
            true,
        ),
        ("a falling block", vec![appear(1, falling(1)), moved], true),
        (
            "a creature that is a block",
            vec![appear(1, creature(1, true))],
            false,
        ),
        (
            "an unknown kind",
            vec![appear(1, creature(999, true))],
            false,
        ),
        (
            "one that turns into another",
            vec![
                appear(1, creature(cow, true)),
                change(creature(gloomer, true)),
            ],
            false,
        ),
        (
            "one that turns into an arrow",
            vec![appear(1, creature(cow, true)), change(EntityLook::Arrow)],
            false,
        ),
    ] {
        let mut party = Party::start();
        super::sounds::make_heard(&mut party);
        let mut start = vec![content(content_digest()), world_state(vec![])];
        start.extend(flat_land());
        let host = party.server_says(start);
        for (kind, id) in [(cow, COW.id), (gloomer, GLOOMER.id)] {
            let id = FullId::new(id).unwrap_or_else(|| unreachable!("it is an id"));
            let kind = Kind(kind);
            host.send(&ServerMessage::KindAdded(KindAdded { kind, id }));
        }
        frames(&mut party, 20);
        for message in says {
            host.send(&message);
            frames(&mut party, 3);
        }
        assert_eq!(party.visit_state().is_some(), stays, "{case}");
        party.end_visit();
        frames(&mut party, 3);
    }
}

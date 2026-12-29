//! Guests fight as the host does, and players do not hurt each other.

use super::deeds::{hold_for, look_at, start};
use super::moving::with;
use super::slots::{answer, frames, give, set_block};
use super::*;
use crate::combat::damage::Health;
use crate::controls::Action;
use crate::creatures::body::CreatureBody;
use crate::creatures::creature;
use crate::creatures::kinds::COW;
use crate::player::health::MAX_HEALTH;
use crate::player::testing::OwnPlayer;
use crate::protocol::{DenyCode, Hit, ScreenClose, ScreenOpen};

fn health(app: &App, being: Entity) -> Option<f32> {
    let health = app.world().get::<Health>(being);
    health.map(|health| health.points)
}

// specification/PLAYER.md, Hitting creatures; game-mechanics/TOOLS-AND-WEAPONS.md,
// Hitting creatures: a stone sword takes 5 points.
#[test]
fn a_guest_hits_the_creature_they_look_at_with_what_they_hold() {
    let (mut party, cow) = with(&COW, Vec3::new(0.0, 0.0, -2.0));
    let anna = party.players()[0].1;
    let sword = ItemStack::new("wanderlands:item:stone_sword", 1);
    give(&mut party, anna, sword.clone());
    frames(&mut party, 3);
    let feet = |party: &Party| {
        let body = party.app.world().get::<CreatureBody>(cow);
        body.map_or(Vec3::NAN, |body| body.feet)
    };
    let before = feet(&party);
    look_at(&mut party.visitor, before + Vec3::Y * 0.7);
    hold_for(&mut party, Action::Break, 2);
    assert_eq!(health(&party.app, cow), Some(COW.health - 5.0));
    assert!(before.distance(feet(&party)) > 0.5, "it is pushed back");
    let held = party.visitor.own::<Inventory>().item_in_hand();
    assert_eq!(held, Some(&sword.with_wear(1)));
}

// PROTOCOL.md, Playing: the server checks the entity, reach and sight. AGENTS.md rule 35.
#[test]
fn the_host_checks_what_a_guest_hits() {
    let (mut party, mut guest, ben) = Party::with_guest_by_hand();
    let at = start(&party.app).as_vec3() + Vec3::new(0.5, 0.0, 0.5);
    let mut put = |place: Vec3| {
        let cow = creature(&COW, false, at + place, 0.0);
        party.app.world_mut().spawn(cow).id()
    };
    let (near, far) = (put(Vec3::X * 2.0), put(Vec3::X * 6.0));
    let (hidden, dead) = (put(Vec3::Z * 2.6), put(Vec3::NEG_X * 2.0));
    for level in 0..3 {
        let wall = start(&party.app) + IVec3::new(0, level, 1);
        set_block(&mut party.app, wall, STONE_ID);
    }
    let mut entity = party.app.world_mut().entity_mut(dead);
    entity.insert(Health::of(0.0));
    let host = party.app.own_entity();
    frames(&mut party, 2);
    let mut sequence = 0;
    let mut hit = |party: &mut Party, entity: u64| {
        sequence += 1;
        let entity = EntityId(entity);
        guest.send(&ClientMessage::Hit(Hit { sequence, entity }));
        frames(party, 2);
        answer(&mut guest, sequence)
    };
    for (case, entity, expected) in [
        ("near", near.to_bits(), Ok(())),
        ("far", far.to_bits(), Err(DenyCode::Reach)),
        ("behind a wall", hidden.to_bits(), Err(DenyCode::Reach)),
        ("dead", dead.to_bits(), Err(DenyCode::Gone)),
        ("the host", host.to_bits(), Err(DenyCode::Permission)),
        ("themselves", ben.to_bits(), Err(DenyCode::Permission)),
        ("nothing", 0, Err(DenyCode::Gone)),
        ("anything", u64::MAX, Err(DenyCode::Gone)),
    ] {
        assert_eq!(hit(&mut party, entity), Some(expected), "{case}");
    }
    for unhurt in [far, hidden] {
        assert_eq!(health(&party.app, unhurt), Some(COW.health));
    }
    for player in [host, ben] {
        assert_eq!(health(&party.app, player), Some(MAX_HEALTH));
    }
    assert!(health(&party.app, near) < Some(COW.health));

    guest.send(&ClientMessage::ScreenOpen(ScreenOpen { sequence: 90 }));
    let entity = EntityId(near.to_bits());
    guest.send(&ClientMessage::Hit(Hit {
        sequence: 91,
        entity,
    }));
    guest.send(&ClientMessage::ScreenClose(ScreenClose { sequence: 92 }));
    frames(&mut party, 2);
    assert_eq!(answer(&mut guest, 91), Some(Err(DenyCode::NotNow)));
}

// specification/MULTIPLAYER.md, Playing together: players pass through each other, and
// at first they cannot hurt each other.
#[test]
fn players_stand_in_each_other_and_a_click_on_another_does_nothing() {
    let (mut party, anna) = Party::walking();
    let feet = party.app.own::<Body>().feet;
    let mut entity = party.app.world_mut().entity_mut(anna);
    entity.insert(Body::at(feet, 0.0));
    frames(&mut party, 10);
    let is = party.app.world().get::<Body>(anna).map(|body| body.feet);
    assert_eq!(is, Some(feet), "nobody is pushed");

    let mut entity = party.app.world_mut().entity_mut(anna);
    entity.insert(Body::at(feet + Vec3::Z * 1.5, 0.0));
    frames(&mut party, 4);
    look_at(&mut party.visitor, feet + Vec3::Y);
    hold_for(&mut party, Action::Break, 2);
    let host = party.app.own_entity();
    assert_eq!(health(&party.app, host), Some(MAX_HEALTH));
}

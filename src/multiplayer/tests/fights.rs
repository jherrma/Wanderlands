//! Guests fight as the host does, creatures and other players.

use super::deeds::{hold_for, look_at, start};
use super::moving::with;
use super::slots::{answer, frames, give, overlay, set_block};
use super::*;
use crate::app_state::InGameOverlay;
use crate::combat::damage::Health;
use crate::controls::Action;
use crate::creatures::body::CreatureBody;
use crate::creatures::creature;
use crate::creatures::kinds::COW;
use crate::modes::GameMode;
use crate::player::health::MAX_HEALTH;
use crate::player::input::PlayerInput;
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
    *party.app.own_mut::<Body>() = Body::at(at + Vec3::X * 7.0, 0.0);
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
        ("a player far away", host.to_bits(), Err(DenyCode::Reach)),
        ("themselves", ben.to_bits(), Err(DenyCode::Gone)),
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

// specification/MULTIPLAYER.md, Playing together.
#[test]
fn players_stand_in_each_other() {
    let (mut party, anna) = Party::walking();
    let feet = party.app.own::<Body>().feet;
    put(&mut party, anna, feet);
    frames(&mut party, 10);
    assert_eq!(party.body_of(anna).feet, feet, "nobody is pushed");
}

fn put(party: &mut Party, player: Entity, feet: Vec3) {
    let mut entity = party.app.world_mut().entity_mut(player);
    entity.insert(Body::at(feet, 0.0));
}

/// The host and a guest a step apart, the one who hits first. That is the host if
/// `host_hits`.
fn duel(host_hits: bool) -> (Party, [Entity; 2]) {
    let (mut party, anna) = Party::walking();
    let host = party.app.own_entity();
    let feet = party.app.own::<Body>().feet;
    put(&mut party, anna, feet + Vec3::X * 1.5);
    frames(&mut party, 4);
    let both = if host_hits {
        [host, anna]
    } else {
        [anna, host]
    };
    (party, both)
}

/// The host or the guest clicks on `hit`. Gives where the host has `hit` in each of
/// the 20 ticks after it, and the least health they have then: they heal.
fn click_on(party: &mut Party, host_hits: bool, hit: Entity) -> (Vec<Vec3>, f32) {
    let middle = party.body_of(hit).feet + Vec3::Y;
    let mut input = PlayerInput::default();
    input.trigger(Action::Break, 1);
    for input in [input, PlayerInput::default()] {
        let app = if host_hits {
            &mut party.app
        } else {
            &mut party.visitor
        };
        look_at(app, middle);
        *app.own_mut::<PlayerInput>() = input;
        party.frame();
    }
    let (mut feet, mut least) = (Vec::new(), f32::INFINITY);
    for _ in 0..20 {
        feet.push(party.body_of(hit).feet);
        least = least.min(health(&party.app, hit).unwrap_or(f32::NAN));
        party.frame();
    }
    (feet, least)
}

// specification/TOOLS-AND-WEAPONS.md, Hitting another player; game-mechanics/
// TOOLS-AND-WEAPONS.md: a stone sword takes 5 points, and a hit pushes back 1 block.
#[test]
fn players_hurt_each_other_only_when_both_are_in_survival_mode() {
    use GameMode::{Creative, Survival};
    for host_hits in [true, false] {
        for modes in [
            [Survival, Survival],
            [Survival, Creative],
            [Creative, Survival],
        ] {
            let case = format!("{modes:?}, the host hits: {host_hits}");
            let (mut party, both) = duel(host_hits);
            let sword = ItemStack::new("wanderlands:item:stone_sword", 1);
            give(&mut party, both[0], sword.clone());
            for (player, mode) in both.into_iter().zip(modes) {
                party.app.world_mut().entity_mut(player).insert(mode);
            }
            frames(&mut party, 4);
            let before = party.body_of(both[1]).feet;
            let (feet, least) = click_on(&mut party, host_hits, both[1]);
            let pushed = before.distance(feet[19]);
            let hurts = modes == [Survival; 2];
            let (lost, far, wear) = if hurts { (5.0, 1.0, 1) } else { (0.0, 0.0, 0) };
            assert_eq!(least, MAX_HEALTH - lost, "{case}");
            assert!((pushed - far).abs() < 1.0e-3, "{case}: by {pushed}");
            let inventory = party.app.world().get::<Inventory>(both[0]);
            let held = inventory.and_then(Inventory::item_in_hand);
            assert_eq!(held, Some(&sword.with_wear(wear)), "{case}");
        }
    }
}

// specification/TOOLS-AND-WEAPONS.md, The damage rule: a hit deals the damage of the item
// in hand, also when it has just come into the hand. A stone sword takes 5 points.
#[test]
fn a_guest_hits_with_what_they_have_just_taken_in_hand() {
    let (mut party, [anna, host]) = duel(false);
    for id in ["wanderlands:item:sand", "wanderlands:item:stone_sword"] {
        give(&mut party, anna, ItemStack::new(id, 1));
    }
    frames(&mut party, 4);
    party.visitor.own_mut::<Inventory>().select(1);
    let (_, least) = click_on(&mut party, false, host);
    assert_eq!(least, MAX_HEALTH - 5.0);
}

// specification/TOOLS-AND-WEAPONS.md, Fighting: a hit player leaves the ground;
// game-mechanics/TOOLS-AND-WEAPONS.md: by 0.4 blocks.
#[test]
fn a_player_hit_by_another_makes_a_small_hop() {
    for host_hits in [true, false] {
        let (mut party, [_, hit]) = duel(host_hits);
        let ground = party.body_of(hit).feet.y;
        let (feet, _) = click_on(&mut party, host_hits, hit);
        let highest = feet.iter().map(|feet| feet.y - ground).fold(0.0, f32::max);
        assert!((highest - 0.4).abs() < 1.0e-3, "{highest}");
        assert_eq!(feet[19].y, ground, "they land again");
    }
}

// game-mechanics/TOOLS-AND-WEAPONS.md: the hop is off the ground, so there is none in the
// air. No spec says more of who falls.
#[test]
fn a_player_hit_in_the_air_falls_on() {
    let (mut party, [_, hit]) = duel(true);
    let ground = party.body_of(hit).feet;
    put(&mut party, hit, ground + Vec3::Y * 2.0);
    let (feet, least) = click_on(&mut party, true, hit);
    assert!(least < MAX_HEALTH, "they are hit");
    let rises = feet.windows(2).any(|two| two[1].y > two[0].y);
    assert!(!rises, "{feet:?}");
}

// specification/TOOLS-AND-WEAPONS.md, Fighting: neither ducking nor the key that keeps
// from walking off an edge holds a hit player back.
#[test]
fn a_hit_carries_a_player_over_the_edge_they_stand_at() {
    for (host_hits, held) in [
        (true, Action::Duck),
        (true, Action::KeepFooting),
        (false, Action::Duck),
        (false, Action::KeepFooting),
    ] {
        let (mut party, [_, hit]) = duel(host_hits);
        let towards = if host_hits { 1 } else { -1 };
        let ground = party.body_of(hit).feet;
        let block = ground.floor().as_ivec3();
        set_block(&mut party.app, block, STONE_ID);
        // The middle of the block, a little nearer to the edge behind them.
        let at = block.as_vec3() + Vec3::new(0.5 + 0.2 * towards as f32, 1.0, 0.5);
        put(&mut party, hit, at);
        let app = if host_hits {
            &mut party.visitor
        } else {
            &mut party.app
        };
        app.own_mut::<PlayerInput>().hold(held);
        frames(&mut party, 4);
        assert_eq!(party.body_of(hit).feet, at, "they stand on it");
        let (feet, _) = click_on(&mut party, host_hits, hit);
        assert_eq!(feet[19].y, ground.y, "{held:?}, the host hits: {host_hits}");
        if host_hits {
            assert_eq!(party.visitor.own::<Body>().feet, feet[19], "they see it");
        }
    }
}

// Issue #1378: a player hit by another can die.
#[test]
fn a_player_dies_of_the_hit_of_another() {
    let (mut party, [_, hit]) = duel(true);
    party
        .app
        .world_mut()
        .entity_mut(hit)
        .insert(Health::of(1.0));
    click_on(&mut party, true, hit);
    assert_eq!(overlay(&party.visitor), InGameOverlay::Death);
}

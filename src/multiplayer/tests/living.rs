//! A guest dies and returns, and the world is for them what it is for the host.

use super::slots::{all_sand, answer, frames, give, overlay, sand};
use super::*;
use crate::app_state::InGameOverlay;
use crate::blocks::kinds::bed::{BED, Bed, Half};
use crate::blocks::kinds::stairs::Facing;
use crate::combat::damage::Health;
use crate::creatures::health::Dying;
use crate::day_night::day;
use crate::difficulty::Difficulty;
use crate::modes::GameMode;
use crate::player::death::{ReturnTo, Returning};
use crate::player::health::{MAX_HEALTH, ShowsHurt};
use crate::player::local::LocalPlayer;
use crate::player::movement::Body;
use crate::player::spawn::BedSpawn;
use crate::player::testing::OwnPlayer;
use crate::player::view::PreviousFeet;
use crate::protocol::{DenyCode, Return, ReturnPlace, World};

fn kill(party: &mut Party, player: Entity) {
    let mut entity = party.app.world_mut().entity_mut(player);
    entity.insert(Health::of(0.0));
}

/// A bed near the start of the world that holds the spawn point of `player`.
fn give_bed(party: &mut Party, player: Entity) -> Vec3 {
    let mut world = party.app.world_mut().resource_mut::<MadeWorld>();
    let place = world.start_feet().floor().as_ivec3() + IVec3::new(4, 0, 4);
    let facing = Facing::North;
    for (half, at) in [(Half::Near, place), (Half::Far, place + facing.normal())] {
        let states = Bed { facing, half }.states();
        let put = world.set_block_with_states(at, BED.id, &states);
        assert_eq!(put, Ok(()));
    }
    let mut entity = party.app.world_mut().entity_mut(player);
    entity.insert(BedSpawn::At(place));
    place.as_vec3()
}

// specification/PLAYER.md, Death and return; specification/MULTIPLAYER.md, Playing
// together: death affects only the player who died.
#[test]
fn a_guest_who_dies_drops_their_items_and_returns() {
    let (mut party, anna) = Party::walking();
    give(&mut party, anna, sand(5));
    let start = party.app.world().resource::<MadeWorld>().start_feet();
    let away = start + Vec3::X * 40.0;
    lay_floor(&mut party.app.world_mut().resource_mut(), away);
    let bed = give_bed(&mut party, anna);
    let mut entity = party.app.world_mut().entity_mut(anna);
    entity.insert(Body::at(away, 0.0));
    frames(&mut party, 10);
    kill(&mut party, anna);
    frames(&mut party, 5);
    assert_eq!(overlay(&party.visitor), InGameOverlay::Death);
    assert_eq!(overlay(&party.app), InGameOverlay::None);
    let own_bed = party.visitor.own::<BedSpawn>().bed();
    assert!(own_bed.is_some(), "they can choose where to return");
    assert_eq!(party.visitor.own::<Inventory>(), &Inventory::default());
    assert_eq!(all_sand(&mut party.app), 5);

    party.visitor.ask_to_return(ReturnTo::AtSpawnPoint);
    for _ in 0..10 {
        party.frame();
        let glides = party.visitor.own::<PreviousFeet>().0;
        let feet = party.visitor.own::<Body>().feet;
        assert!(glides.distance(feet) < 5.0, "they do not fly there");
    }
    assert_eq!(overlay(&party.visitor), InGameOverlay::None);
    assert_eq!(party.visitor.own::<Health>().points, MAX_HEALTH);
    let returning = party.visitor.own_if_any::<Returning>();
    assert_eq!(returning, None, "only the host brings them back");
    let body = party.visitor.own::<Body>();
    assert!(body.feet.distance(bed) < 3.0, "{}", body.feet);
    assert_eq!(party.app.world().get::<Body>(anna), Some(body));
    assert_eq!(party.visitor.own::<Inventory>(), &Inventory::default());
}

// specification/MULTIPLAYER.md, Joining: a player who leaves can join again.
#[test]
fn a_guest_who_leaves_dead_comes_back_dead_and_can_return() {
    let (mut party, anna) = Party::walking();
    give(&mut party, anna, sand(5));
    give_bed(&mut party, anna);
    kill(&mut party, anna);
    party.end_visit();
    party.visit("Anna");
    frames(&mut party, 5);
    assert_eq!(overlay(&party.visitor), InGameOverlay::Death);
    assert_eq!(all_sand(&mut party.app), 5);
    party.visitor.ask_to_return(ReturnTo::AtSpawnPoint);
    frames(&mut party, 10);
    assert_eq!(overlay(&party.visitor), InGameOverlay::None);
}

// PROTOCOL.md, Playing: only who is dead returns. AGENTS.md rule 35.
#[test]
fn a_guest_who_lives_cannot_return() {
    let (mut party, mut guest, ben) = Party::with_guest_by_hand();
    let start = party.app.world().resource::<MadeWorld>().start_feet();
    let away = Body::at(start + Vec3::X * 3.0, 0.0);
    let hurt = Health::of(3.0);
    party.app.world_mut().entity_mut(ben).insert((away, hurt));
    guest.send(&ClientMessage::Return(Return {
        sequence: 1,
        to: ReturnPlace::WorldStart,
    }));
    frames(&mut party, 3);
    assert_eq!(answer(&mut guest, 1), Some(Err(DenyCode::NotNow)));
    let world = party.app.world();
    assert_eq!(world.get::<Health>(ben).map(|it| it.points), Some(3.0));
    assert_eq!(world.get::<Body>(ben).map(|it| it.feet), Some(away.feet));
}

fn time_of(app: &App) -> i64 {
    app.world().resource::<PlayTime>().time_of_day().into()
}

// specification/MULTIPLAYER.md, Playing together: one difficulty holds for the whole
// world, and the server decides the game modes.
#[test]
fn the_time_the_difficulty_and_the_mode_reach_a_guest() {
    let (mut party, anna) = Party::walking();
    let world = party.app.world_mut();
    world.insert_resource(Difficulty::Hard);
    world.entity_mut(anna).insert(GameMode::Creative);
    frames(&mut party, 4);
    let visitor = party.visitor.world();
    assert_eq!(visitor.resource::<Difficulty>(), &Difficulty::Hard);
    assert_eq!(party.visitor.own::<GameMode>(), &GameMode::Creative);
    party.app.world_mut().resource_mut::<PlayTime>().start += day().lasts / 2;
    frames(&mut party, 4);
    let apart = |party: &Party| (time_of(&party.app) - time_of(&party.visitor)).abs();
    assert!(apart(&party) <= 20, "{}", apart(&party));

    // A guest's game that stood still catches up.
    (0..60).for_each(|_| party.app.update());
    frames(&mut party, 110);
    assert!(apart(&party) <= 20, "{}", apart(&party));
}

// AGENTS.md rule 28.
#[test]
fn any_time_a_server_tells_is_a_time_of_day() {
    let mut party = Party::start();
    let mut start = vec![super::land::content(
        crate::multiplayer::land::content_digest(),
    )];
    start.push(super::land::world_state(vec![]));
    start.extend(super::land::flat_land());
    let host = party.server_says(start);
    frames(&mut party, 20);
    for time_of_day in [0, u32::MAX] {
        host.send(&ServerMessage::World(World {
            time_of_day,
            difficulty: Difficulty::Hard,
            game_mode: GameMode::Creative,
        }));
        frames(&mut party, 2);
        let wanted = i64::from(time_of_day % day().lasts);
        assert!((time_of(&party.visitor) - wanted).abs() <= 20);
    }
}

// specification/MULTIPLAYER.md, Playing together: players see signs of others dying.
#[test]
fn each_player_sees_that_another_died_until_they_are_back() {
    fn other_lies(app: &mut App) -> bool {
        let world = app.world_mut();
        let mut others = world.query_filtered::<&Dying, Without<LocalPlayer>>();
        others.single(world).is_ok_and(|it| it.fallen(1.0) == 1.0)
    }
    let (mut party, anna) = Party::walking();
    frames(&mut party, 3);
    let host = party.app.own_entity();
    for dead in [host, anna] {
        give_bed(&mut party, dead);
        kill(&mut party, dead);
        frames(&mut party, 26);
        let seen = (other_lies(&mut party.visitor), other_lies(&mut party.app));
        assert_eq!(seen, (dead == host, dead == anna));
        let game = if dead == host {
            &mut party.app
        } else {
            &mut party.visitor
        };
        game.ask_to_return(ReturnTo::AtSpawnPoint);
        frames(&mut party, 10);
        let seen = (other_lies(&mut party.visitor), other_lies(&mut party.app));
        assert_eq!(seen, (false, false));
    }
}

// specification/MULTIPLAYER.md, Playing together: players see signs of others being
// hurt.
#[test]
fn each_player_sees_for_a_while_that_another_was_hurt() {
    fn other_is_hurt(app: &mut App) -> bool {
        let world = app.world_mut();
        let mut others = world.query_filtered::<&ShowsHurt, Without<LocalPlayer>>();
        others.single(world).is_ok_and(ShowsHurt::is_hurt)
    }
    let (mut party, anna) = Party::walking();
    frames(&mut party, 3);
    let host = party.app.own_entity();
    for hurt in [host, anna] {
        let mut entity = party.app.world_mut().entity_mut(hurt);
        entity.insert(Health::of(9.0));
        frames(&mut party, 4);
        let seen = (
            other_is_hurt(&mut party.visitor),
            other_is_hurt(&mut party.app),
        );
        assert_eq!(seen, (hurt == host, hurt == anna));
        frames(&mut party, 20);
        let seen = (
            other_is_hurt(&mut party.visitor),
            other_is_hurt(&mut party.app),
        );
        assert_eq!(seen, (false, false));
    }
}

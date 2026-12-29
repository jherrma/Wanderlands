//! A guest dies and returns, and the world is for them what it is for the host.

use super::slots::{all_sand, answer, frames, give, overlay, sand};
use super::*;
use crate::app_state::InGameOverlay;
use crate::blocks::contents::BlockContents;
use crate::blocks::kinds::bed::{BED, Bed, Half};
use crate::blocks::kinds::chest::ChestPlaces;
use crate::blocks::kinds::stairs::Facing;
use crate::combat::damage::Health;
use crate::controls::Action;
use crate::creatures::health::Dying;
use crate::day_night::day;
use crate::difficulty::Difficulty;
use crate::messages::MessageLog;
use crate::modes::GameMode;
use crate::player::death::{ReturnTo, Returning};
use crate::player::health::{MAX_HEALTH, ShowsHurt};
use crate::player::input::PlayerInput;
use crate::player::local::LocalPlayer;
use crate::player::movement::Body;
use crate::player::spawn::BedSpawn;
use crate::player::testing::OwnPlayer;
use crate::player::view::PreviousFeet;
use crate::protocol::{
    BlockPlace, DenyCode, Kind, Return, ReturnPlace, Screen, ScreenKind, SlotContent, SlotPlace,
    Slots, Stack, World,
};

pub(super) fn kill(party: &mut Party, player: Entity) {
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
    lay_floor(&mut party.app.world_mut().resource_mut(), away, 9);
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

// specification/PLAYER.md, Spawn point: also where nobody has been for a while, so that
// the land there is not loaded.
#[test]
fn a_guest_returns_to_land_that_nobody_is_near() {
    let (mut party, anna) = Party::walking();
    let start = party.app.world().resource::<MadeWorld>().start_feet();
    let away = start + Vec3::X * 600.0;
    lay_floor(&mut party.app.world_mut().resource_mut(), away, 9);
    *party.app.own_mut::<Body>() = Body::at(away, 0.0);
    let mut entity = party.app.world_mut().entity_mut(anna);
    entity.insert(Body::at(away + Vec3::X * 3.0, 0.0));
    frames(&mut party, 10);
    let holds = |party: &Party| {
        let world = party.app.world().resource::<MadeWorld>();
        world.holds(start.floor().as_ivec3())
    };
    assert!(!holds(&party), "nobody is near");
    kill(&mut party, anna);
    frames(&mut party, 5);
    party.visitor.ask_to_return(ReturnTo::AtWorldStart);
    frames(&mut party, 40);
    assert!(holds(&party));
    assert_eq!(overlay(&party.visitor), InGameOverlay::None);
    let body = *party.visitor.own::<Body>();
    let apart = (body.feet - start).with_y(0.0).length();
    assert!(apart < 40.0, "{} is not near {start}", body.feet);
    assert_eq!(party.app.world().get::<Body>(anna), Some(&body));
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

/// The messages the player at `app`'s computer has got.
fn read(app: &App) -> Vec<String> {
    let log = app.world().resource::<MessageLog>().messages();
    log.map(|message| message.text.clone()).collect()
}

// specification/PLAYER.md, Spawn point: a short message says that a bed holds it now, and
// one that it is gone. They are for the player whose bed it is.
#[test]
fn a_guest_reads_what_becomes_of_their_bed() {
    let (mut party, anna) = Party::walking();
    party.app.init_resource::<MessageLog>();
    party.visitor.init_resource::<MessageLog>();
    let bed = give_bed(&mut party, anna).as_ivec3();
    let mut entity = party.app.world_mut().entity_mut(anna);
    entity.insert(BedSpawn::None);
    let beside = Body::at(bed.as_vec3() + Vec3::new(0.5, 0.0, 2.5), 0.0);
    entity.insert(beside);
    frames(&mut party, 10);
    party.visitor.own_mut::<Body>().pitch = -0.6;
    let mut input = PlayerInput::default();
    input.trigger(Action::Use, 1);
    *party.visitor.own_mut::<PlayerInput>() = input;
    party.frame();
    *party.visitor.own_mut::<PlayerInput>() = PlayerInput::default();
    frames(&mut party, 5);
    let spawn = party.app.world().get::<BedSpawn>(anna);
    let Some(used) = spawn.and_then(|spawn| spawn.bed()) else {
        unreachable!("they have used the bed");
    };
    assert_eq!(read(&party.visitor), ["Spawn point set"]);

    let mut world = party.app.world_mut().resource_mut::<MadeWorld>();
    assert_eq!(world.set_block(used, STONE_ID), Ok(()));
    kill(&mut party, anna);
    frames(&mut party, 5);
    party.visitor.ask_to_return(ReturnTo::AtSpawnPoint);
    // The search for a good place at the world's start takes a while.
    frames(&mut party, 40);
    assert_eq!(
        read(&party.visitor),
        ["Spawn point set", "Your bed is gone"]
    );
    assert_eq!(read(&party.app), [""; 0], "it is not the host's bed");
}

// PROTOCOL.md, Messages: the server may tell of the world and of the player's screen
// while they still join.
#[test]
fn what_comes_while_a_guest_joins_holds_once_they_are_in() {
    let mut party = Party::start();
    let slot = |at: u32, count| SlotContent {
        slot: SlotPlace::Chest(Within::new(at).unwrap_or_else(|| unreachable!("a chest has it"))),
        holds: Some(Stack {
            kind: Kind(1),
            count: Within::new(count).unwrap_or_else(|| unreachable!("a stack is as large")),
            states: default(),
            wear: 0,
        }),
    };
    let slots = |slots| List::new(slots).unwrap_or_default();
    let place = IVec3::new(1, 2, 3);
    let mut says = vec![
        super::land::content(crate::multiplayer::land::content_digest()),
        super::land::world_state(vec![]),
        ServerMessage::World(World {
            time_of_day: 6_000,
            difficulty: Difficulty::Hard,
            game_mode: GameMode::Creative,
        }),
        ServerMessage::Screen(Screen {
            screen: 1,
            revision: 1,
            kind: ScreenKind::Chest,
            block: BlockPlace::new(place),
            slots: slots(vec![slot(0, 5), slot(1, 6)]),
            held: None,
            progress: None,
        }),
        ServerMessage::Slots(Slots {
            screen: 1,
            revision: 2,
            slots: slots(vec![slot(1, 7)]),
            held: None,
            progress: None,
        }),
    ];
    says.extend(super::land::flat_land());
    let mut host = party.server_says(says);
    frames(&mut party, 30);
    assert_eq!(party.visit_state(), Some(State::Playing));
    assert_eq!(party.visitor.own::<GameMode>(), &GameMode::Creative);
    assert!((time_of(&party.visitor) - 6_000).abs() <= 40);
    assert_eq!(overlay(&party.visitor), InGameOverlay::Chest);
    let contents = party.visitor.world().resource::<BlockContents>();
    let holds = |at| contents.chest_slot(ChestPlaces::single(place), at);
    let counts = [0, 1].map(|at| holds(at).map(|stack| stack.count));
    assert_eq!(counts, [Some(5), Some(7)]);
    while let Some(message) = host.receive(State::Playing) {
        let closes = matches!(message, Ok(ClientMessage::ScreenClose(_)));
        assert!(!closes, "their game does not take it for closed");
    }
}

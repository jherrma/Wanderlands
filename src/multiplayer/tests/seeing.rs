//! The players of a shared world see each other.

use super::land::{content, look, world_state};
use super::*;
use crate::blocks::state::tree_states;
use crate::controls::Action;
use crate::inventory::Slot;
use crate::multiplayer::land::content_digest;
use crate::player::KeepsFooting;
use crate::player::input::PlayerInput;
use crate::player::local::LocalPlayer;
use crate::player::testing::OwnPlayer;
use crate::protocol::{Appear, Bearing, Change, EntityLook, Point, Vanish};
use crate::save::players::tests::some_player;

const SAND: &str = "wanderlands:item:sand";
const PLANKS: &str = "wanderlands:item:planks";

/// The one other player in the world of `app`: their name, their body and what
/// they have in hand.
fn other(app: &mut App) -> Option<(String, Body, Option<ItemStack>)> {
    let world = app.world_mut();
    let mut others = world.query_filtered::<(&Username, &Body, &Inventory), Without<LocalPlayer>>();
    let (name, body, inventory) = others.single(world).ok()?;
    let holds = inventory.item_in_hand().cloned();
    Some((name.as_str().to_owned(), *body, holds))
}

fn hold(app: &mut App, actions: &[Action]) {
    let mut input = PlayerInput::default();
    actions.iter().for_each(|action| input.hold(*action));
    *app.own_mut::<PlayerInput>() = input;
}

/// Two kinds of items in the first two slots of the hotbar.
fn two_items() -> Inventory {
    let states = tree_states("birch");
    let mut inventory = Inventory::default();
    inventory.add(&ItemStack::new(SAND, 5));
    inventory.add(&ItemStack::new(PLANKS, 1).with_states(states));
    inventory
}

// Issue #1235: each player sees the other's username, movement and held item.
#[test]
fn a_guest_sees_the_host_move_and_what_they_hold() {
    let (mut party, _) = Party::walking();
    *party.app.own_mut::<Inventory>() = two_items();
    hold(&mut party.app, &[Action::Back, Action::Duck]);
    (0..20).for_each(|_| party.frame());
    let (name, body, holds) = other(&mut party.visitor).unwrap_or_else(|| unreachable!("seen"));
    assert_eq!(
        (name.as_str(), holds),
        ("Host", Some(ItemStack::new(SAND, 1)))
    );
    assert!(body.ducking);
    let is = party.app.own::<Body>().feet;
    let start = party.app.world().resource::<MadeWorld>().start_feet();
    assert!(is.z > start.z + 1.0, "the host has walked");
    // What the guest sees is a few ticks behind.
    assert!(body.feet.distance(is) < 0.5, "{} but is at {is}", body.feet);

    hold(&mut party.app, &[]);
    party.app.own_mut::<Inventory>().select(1);
    (0..20).for_each(|_| party.frame());
    let (_, body, holds) = other(&mut party.visitor).unwrap_or_else(|| unreachable!("seen"));
    let planks = two_items().get(Slot::Hotbar(1)).cloned();
    assert_eq!(holds, planks);
    assert!(!body.ducking);
    let is = party.app.own::<Body>().feet;
    assert!(
        body.feet.distance(is) < 0.01,
        "{} but is at {is}",
        body.feet
    );
}

#[test]
fn the_host_sees_what_a_guest_takes_in_hand() {
    let mut party = Party::start_with(RulesPlugins::<ChunkStore>::default());
    let mut anna = some_player(Vec3::ZERO, 7);
    anna.place = None;
    anna.inventory = two_items();
    let mut players = party.app.world_mut().resource_mut::<SavedPlayers>();
    players.0.insert("anna".to_owned(), anna);
    party.visit("Anna");
    let seen = other(&mut party.app).map(|(name, _, holds)| (name, holds.map(|it| it.id)));
    assert_eq!(seen, Some(("Anna".to_owned(), Some(SAND.to_owned()))));

    let mut input = PlayerInput::default();
    input.trigger(Action::NextSlot, 1);
    *party.visitor.own_mut::<PlayerInput>() = input;
    party.frame();
    party.visitor.own_mut::<PlayerInput>().end_frame();
    (0..3).for_each(|_| party.frame());
    let holds = other(&mut party.app).and_then(|(.., holds)| holds);
    assert_eq!(holds.map(|it| it.id).as_deref(), Some(PLANKS));
}

// PROTOCOL.md, Limits: a wheel turned fast passes more slots than a guest may tell
// of. It must not get them sent away.
#[test]
fn a_guest_who_turns_the_wheel_fast_stays_and_ends_with_the_right_slot() {
    let (mut party, anna) = Party::walking();
    let mut input = PlayerInput::default();
    input.trigger(Action::NextSlot, 1);
    *party.visitor.own_mut::<PlayerInput>() = input;
    party.each_frame_takes(Duration::from_millis(1));
    (0..400).for_each(|_| party.frame());
    assert_eq!(party.visit_state(), Some(State::Playing), "they stay");
    party.visitor.own_mut::<PlayerInput>().end_frame();
    party.each_frame_takes(FRAME);
    (0..5).for_each(|_| party.frame());
    let selected = party.visitor.own::<Inventory>().selected();
    assert_eq!(selected, 400 % 9);
    let at_host = party.app.world().get::<Inventory>(anna);
    assert_eq!(at_host.map(Inventory::selected), Some(selected));
}

// specification/MULTIPLAYER.md, Playing together: a username is hidden while its
// player holds the key that keeps them from walking off an edge, so each game knows.
#[test]
fn each_player_knows_when_the_other_keeps_from_walking_off_an_edge() {
    fn other_keeps(app: &mut App) -> bool {
        let world = app.world_mut();
        let mut others = world.query_filtered::<&KeepsFooting, Without<LocalPlayer>>();
        others.single(world).is_ok_and(|keeps| keeps.0)
    }
    let (mut party, _) = Party::walking();
    let mut each_knows = |by_host: &[Action], by_guest: &[Action]| {
        hold(&mut party.app, by_host);
        hold(&mut party.visitor, by_guest);
        (0..5).for_each(|_| party.frame());
        (other_keeps(&mut party.visitor), other_keeps(&mut party.app))
    };
    let shift = &[Action::KeepFooting][..];
    assert_eq!(each_knows(shift, &[]), (true, false));
    assert_eq!(each_knows(&[Action::Duck], shift), (false, true));
    assert_eq!(each_knows(&[], &[]), (false, false));
}

// PROTOCOL.md, Playing: a client is not told of what lies outside its distance.
#[test]
fn a_player_far_away_is_not_seen() {
    let (mut party, _) = Party::walking();
    assert!(other(&mut party.visitor).is_some());
    party.app.own_mut::<Body>().feet.x += 100.0;
    (0..3).for_each(|_| party.frame());
    assert!(other(&mut party.visitor).is_none());
}

#[test]
fn other_players_walk_evenly_although_the_messages_come_unevenly() {
    let (mut party, _) = Party::walking();
    hold(&mut party.app, &[Action::Back]);
    (0..10).for_each(|_| party.frame());
    let mut seen = Vec::new();
    for tick in 0..18 {
        party.visitor.update();
        party.app.update();
        if tick % 2 == 0 {
            party.wires.iter_mut().for_each(Wire::carry);
        }
        seen.extend(other(&mut party.visitor).map(|(_, body, _)| body.feet.z));
    }
    // game-mechanics/PLAYER.md, Player: movement: walking, 4.317 blocks a second.
    let a_tick = 4.317 / 20.0;
    for steps in seen.windows(2) {
        let step = steps[1] - steps[0];
        assert!((0.3 * a_tick..2.0 * a_tick).contains(&step), "{seen:?}");
    }
}

/// Whether the visitor stays with a server that `says` this once they are let in.
fn stays_after(says: Vec<ServerMessage>) -> bool {
    let mut party = Party::start();
    let own = [content(content_digest()), world_state(vec![])];
    let _host = party.server_says(own.into_iter().chain(says).collect());
    // A frame takes only so many messages.
    (0..20).for_each(|_| party.frame());
    let stays = party.visit_state().is_some();
    if !stays {
        let world = party.visitor.world_mut();
        let mut others = world.query_filtered::<(), (With<Body>, Without<LocalPlayer>)>();
        assert_eq!(others.iter(world).count(), 0, "nobody is left");
    }
    stays
}

// AGENTS.md rules 28 and 35: a bad server must not crash a game.
#[test]
fn impossible_players_end_the_visit() {
    let entity = EntityId(7);
    let bearing = Bearing {
        hurt: true,
        dying: true,
        ducking: true,
        swimming: true,
        keeps_footing: true,
    };
    let looks = |name: &str, holds: Option<u16>| EntityLook::Player {
        username: text(name),
        holds: holds.map(look),
    };
    let (Some(position), Some(turn)) = (
        Point::new(Vec3::splat(-2_147_483_648.0)),
        Turn::new(-6.0, 1.5),
    ) else {
        unreachable!("both are in range");
    };
    let appear = |entity: u64, look| {
        ServerMessage::Appear(Appear {
            entity: EntityId(entity),
            look,
            bearing: bearing.clone(),
            position,
            turn,
        })
    };
    let change = |look| {
        let bearing = bearing.clone();
        ServerMessage::Change(Change {
            entity,
            look,
            bearing,
        })
    };
    let many = |count| (0..count).map(|at| appear(at, looks("Ben", None)));
    let vanish = ServerMessage::Vanish(Vanish { entity });
    for (case, says, stays) in [
        ("a player", vec![appear(7, looks("Ben", Some(1)))], true),
        (
            "nobody known",
            vec![change(looks("Ben", None)), vanish],
            true,
        ),
        ("as many as there may be", many(1024).collect(), true),
        ("too many", many(1025).collect(), false),
        ("twice", vec![appear(7, looks("Ben", None)); 2], false),
        ("no username", vec![appear(7, looks("../ben", None))], false),
        (
            "an unknown item",
            vec![appear(7, looks("Ben", Some(9)))],
            false,
        ),
        (
            "a player who turns into an arrow",
            vec![appear(7, looks("Ben", None)), change(EntityLook::Arrow)],
            false,
        ),
    ] {
        assert_eq!(stays_after(says), stays, "{case}");
    }
}

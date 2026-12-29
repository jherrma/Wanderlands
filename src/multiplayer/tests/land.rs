//! A guest gets the land around them, and what changes in it.

use std::collections::{HashMap, HashSet};

use super::*;
use crate::app_state::{PauseState, SharedWorld};
use crate::blocks::kinds::air::AIR_ID;
use crate::blocks::state::{BlockStates, MAX_STATES, NO_STATES, ORIENTATION};
use crate::combat::damage::Health;
use crate::difficulty::Difficulty;
use crate::modes::GameMode;
use crate::multiplayer::land::{Arrivals, content_digest};
use crate::player::testing::OwnPlayer;
use crate::protocol::sample::Dice;
use crate::protocol::{
    BlockChange, Blocks, ChestSlot, Chunk, ChunkGone, ChunkPlace, Content, FullId, Kind, KindAdded,
    Land, Look, PackedLand, SlotContent, SlotPlace, States, WorldState,
};
use crate::save::players::tests::some_player;

const LOG: &str = "wanderlands:block:log";
const SAND: &str = "wanderlands:block:sand";
const WATER: &str = "wanderlands:fluid:water";
/// A block of a mod that is gone, which a save still holds.
const UNKNOWN: &str = "some_mod:block:thing";

fn made(app: &App) -> &MadeWorld {
    app.world().resource::<MadeWorld>()
}

/// What each place around the level of the floor holds in `chunk`.
fn places(
    world: &MadeWorld,
    chunk: IVec2,
    floor: i32,
) -> Vec<(Option<&str>, &BlockStates, Option<u8>)> {
    let corner = chunk * 16;
    let place = |at: i32| {
        IVec3::new(
            corner.x + at % 16,
            floor + at / 256,
            corner.y + at / 16 % 16,
        )
    };
    let places = (0..8 * 256).map(place);
    places
        .map(|at| {
            (
                world.block_id(at),
                world.block_states(at),
                world.fluid_level(at),
            )
        })
        .collect()
}

/// Whether the visitor has the land of the host in all of `chunks` and no other.
fn assert_same_land(party: &Party, mut chunks: Vec<IVec2>) {
    let (host, guest) = (made(&party.app), made(&party.visitor));
    let mut there: Vec<IVec2> = guest.made_chunks().collect();
    let order = |chunk: &IVec2| (chunk.x, chunk.y);
    there.sort_by_key(order);
    chunks.sort_by_key(order);
    assert_eq!(there, chunks);
    let floor = host.start_feet().y as i32 - 1;
    for chunk in chunks {
        assert!(
            places(host, chunk, floor) == places(guest, chunk, floor),
            "chunk {chunk}"
        );
    }
}

fn around(feet: Vec3) -> Vec<IVec2> {
    chunks_around(chunk_of_feet(feet), DistanceSettings::of_view(9))
}

// Issue #1235: a guest receives the land around them. PROTOCOL.md, Playing.
#[test]
fn a_guest_has_the_land_of_the_host_and_every_change_of_it() {
    let mut party = Party::start();
    let start = made(&party.app).start_feet();
    let at = start.floor().as_ivec3();
    let Ok(upright) = BlockStates::new().with(ORIENTATION, "x") else {
        unreachable!("the state is valid");
    };
    let set = |party: &mut Party, place: IVec3, id: &str, states: &BlockStates, level| {
        let mut world = party.app.world_mut().resource_mut::<MadeWorld>();
        assert_eq!(world.load_block(at + place, id, states, level), Ok(()));
    };
    set(&mut party, IVec3::X, LOG, &upright, None);
    set(&mut party, IVec3::Z, WATER, &NO_STATES, Some(3));
    set(&mut party, IVec3::Y, UNKNOWN, &NO_STATES, None);
    party.visit("Anna");
    assert_eq!(party.visit_state(), Some(State::Playing));
    assert_same_land(&party, around(start));

    set(&mut party, IVec3::X, AIR_ID, &NO_STATES, None);
    set(&mut party, IVec3::Z, WATER, &NO_STATES, Some(4));
    set(&mut party, -IVec3::X * 20, LOG, &upright, None);
    set(
        &mut party,
        -IVec3::Z,
        "some_mod:block:other",
        &NO_STATES,
        None,
    );
    (0..2).for_each(|_| party.frame());
    assert_same_land(&party, around(start));
}

// PROTOCOL.md, Playing: a client receives chunks only within its distance.
#[test]
fn the_land_follows_the_guest() {
    let mut party = Party::start();
    party.visit("Anna");
    let away = made(&party.app).start_feet() + Vec3::X * 48.0;
    lay_floor(&mut party.app.world_mut().resource_mut(), away, 9);
    let anna = party.players()[0].1;
    let mut entity = party.app.world_mut().entity_mut(anna);
    entity.insert(Body::at(away, 0.0));
    (0..40).for_each(|_| party.frame());
    assert_same_land(&party, around(away));
}

// specification/MULTIPLAYER.md, Opening a world and Playing together: a guest gets the
// smaller of the two view distances, and a change of either takes effect at once.
#[test]
fn a_guest_sees_as_far_as_they_wish_and_the_host_allows() {
    let mut party = Party::start();
    let feet = made(&party.app).start_feet();
    lay_floor(&mut party.app.world_mut().resource_mut(), feet, 25);
    party.visit("Anna");
    for (wished, allowed, chunks) in [
        (25, 9, 9),
        (25, 25, 25),
        (9, 25, 9),
        (25, 25, 25),
        (25, 9, 9),
    ] {
        let view = DistanceSettings::of_view;
        party.visitor.insert_resource(view(wished));
        party.app.insert_resource(view(allowed));
        (0..30).for_each(|_| party.frame());
        assert_eq!(party.ends(), []);
        let there: HashSet<_> = made(&party.visitor).made_chunks().collect();
        let expected = chunks_around(chunk_of_feet(feet), view(chunks));
        assert_eq!(
            there,
            expected.into_iter().collect(),
            "{wished} and {allowed}"
        );
    }
}

// specification/MULTIPLAYER.md, Opening a world: the world no longer stops while
// the host has the in-game menu open. So land is made for somebody who comes to a
// place far from the host, who is alone.
#[test]
fn a_guest_can_join_while_the_host_has_the_menu_open() {
    let mut party = Party::start_with(RulesPlugins::<ChunkStore>::default());
    let far = made(&party.app).start_feet() + Vec3::X * 1000.0;
    let world = party.app.world_mut();
    let mut players = world.resource_mut::<SavedPlayers>();
    players.0.insert("anna".to_owned(), some_player(far, 7));
    let mut menu = world.resource_mut::<NextState<PauseState>>();
    menu.set(PauseState::Paused);
    party.frame();
    let link = party.come_from(None);
    (party.visitor).insert_resource(Visit::over(link, username("Anna"), 25));
    // The land is made on other cores meanwhile, so no time limit passes.
    party.each_frame_takes(Duration::from_millis(1));
    wait_until(|| {
        party.frame();
        assert_eq!(party.ends(), []);
        (party.visit_state() == Some(State::Playing)).then_some(())
    });
}

// Packing a chunk takes milliseconds, so many guests cost the host no more than
// one, and all of them get their land.
#[test]
fn the_guests_share_the_chunks_of_a_tick() {
    let in_a_tick = |names: &[&str]| {
        let mut party = Party::start();
        let mut guests: Vec<GuestLink> = (names.iter())
            .map(|name| party.guest_in(State::Joining, name))
            .collect();
        let mut chunks = |party: &mut Party| -> Vec<usize> {
            party.frame();
            let count = |guest: &mut GuestLink| {
                std::iter::from_fn(|| guest.incoming.bulk.try_recv().ok()).count()
            };
            guests.iter_mut().map(count).collect()
        };
        chunks(&mut party);
        (0..6).map(|_| chunks(&mut party)).collect::<Vec<_>>()
    };
    let alone = in_a_tick(&["Anna"])[0][0];
    assert!(alone > 0);
    let ticks = in_a_tick(&["Anna", "Ben", "Cleo"]);
    for tick in &ticks {
        assert_eq!(tick.iter().sum::<usize>(), alone, "{ticks:?}");
    }
    for guest in 0..3 {
        let got: usize = ticks.iter().map(|tick| tick[guest]).sum();
        assert_eq!(got, 2 * alone, "{ticks:?}");
    }
}

// specification/MULTIPLAYER.md, Playing together: the server decides the state of
// the world.
#[test]
fn a_guests_game_leaves_the_rules_to_the_host() {
    let mut party = Party::start();
    let hangs = made(&party.app).start_feet().floor().as_ivec3() + IVec3::new(3, 4, 3);
    party.visit("Anna");
    let mut world = party.app.world_mut().resource_mut::<MadeWorld>();
    assert_eq!(world.set_block(hangs, SAND), Ok(()));
    // The host of these tests has no rules, so nothing falls there.
    (0..40).for_each(|_| party.frame());
    assert_eq!(made(&party.visitor).block_id(hangs), Some(SAND));
}

// specification/MULTIPLAYER.md, Opening a world: a guest who returns finds their
// character as they left it.
#[test]
fn a_guest_enters_the_world_as_the_host_has_them() {
    let mut party = Party::start();
    let feet = made(&party.app).start_feet() + Vec3::X;
    let anna = some_player(feet, 7);
    let world = party.app.world_mut();
    let mut players = world.resource_mut::<SavedPlayers>();
    players.0.insert("anna".to_owned(), anna.clone());
    world.insert_resource(WorldMode(GameMode::Creative));
    world.insert_resource(Difficulty::Hard);
    world.insert_resource(PlayTime {
        start: 5000,
        ticks: 0,
        ..default()
    });
    party.visit("Anna");
    let game = &party.visitor;
    assert_eq!(game.own::<Body>().feet, feet);
    assert_eq!(*game.own::<Inventory>(), anna.inventory);
    assert_eq!(*game.own::<Health>(), Health::of(7.0));
    assert_eq!(*game.own::<GameMode>(), GameMode::Creative);
    assert_eq!(*game.world().resource::<Difficulty>(), Difficulty::Hard);
    let time = game.world().resource::<PlayTime>().time_of_day();
    assert!((5000..5100).contains(&time), "{time}");
}

// specification/MULTIPLAYER.md, Joining: when the connection breaks, the player
// returns to the menu.
#[test]
fn a_game_whose_visit_is_over_is_back_in_the_menu_and_plays_its_own_worlds() {
    let mut party = Party::start();
    party.visit("Anna");
    let state = |party: &Party| *party.visitor.world().resource::<State_>().get();
    assert_eq!(state(&party), AppState::InGame);
    party.app.world_mut().remove_resource::<Host>();
    (0..3).for_each(|_| party.frame());
    assert_eq!(state(&party), AppState::MainMenu);
    // Nobody can come any more, so the menu of the host stops their world again.
    assert!(!party.app.world().contains_resource::<SharedWorld>());
    let world = party.visitor.world_mut();
    assert!(!world.contains_resource::<MadeWorld>());
    assert!(!world.contains_resource::<SharedWorld>());
}

type State_ = bevy::prelude::State<AppState>;

fn full_id(id: &str) -> FullId {
    FullId::new(id).unwrap_or_else(|| unreachable!("{id} is an id"))
}

pub(super) fn content(digest: [u8; 32]) -> ServerMessage {
    let kinds = List::new(vec![full_id(AIR_ID), full_id(STONE_ID)]).unwrap_or_default();
    ServerMessage::Content(Content { kinds, digest })
}

pub(super) fn look(kind: u16) -> Look {
    Look {
        kind: Kind(kind),
        states: default(),
    }
}

/// A chunk of the block `kind` alone.
pub(super) fn land(kind: u16) -> PackedLand {
    let land = Land::new(vec![look(kind)], vec![0; CHUNK_PLACES], vec![]);
    let packed = land.and_then(|land| land.pack().ok());
    packed.unwrap_or_else(|| unreachable!("the land is whole"))
}

/// The land around a player who enters at the middle of the world.
pub(super) fn flat_land() -> impl Iterator<Item = ServerMessage> {
    let chunks = around(Vec3::Y).into_iter().filter_map(ChunkPlace::new);
    chunks.map(|chunk| {
        ServerMessage::Chunk(Chunk {
            chunk,
            revision: 1,
            land: land(1),
        })
    })
}

fn chunk_at(x: i32) -> ChunkPlace {
    ChunkPlace::new(IVec2::new(x, 0)).unwrap_or_else(|| unreachable!("it is near"))
}

fn chunk(x: i32, revision: u32, land: PackedLand) -> Chunk {
    let chunk = chunk_at(x);
    Chunk {
        chunk,
        revision,
        land,
    }
}

/// A look of the block 0 with as many states as there can be, all with the value of
/// `number`.
fn full_look(number: usize) -> Look {
    let mut states = BlockStates::new();
    for name in 0..MAX_STATES {
        let set = states.set(&format!("s{name}"), &number.to_string());
        assert_eq!(set, Ok(()));
    }
    let states = States(states);
    Look { states, ..look(1) }
}

/// A chunk of these different blocks, the last of them everywhere but at the first
/// places.
fn land_of(palette: Vec<Look>) -> PackedLand {
    let last = palette.len() - 1;
    let places = (0..CHUNK_PLACES).map(|place| place.min(last) as u16);
    let land = Land::new(palette, places.collect(), vec![]);
    let packed = land.and_then(|land| land.pack().ok());
    packed.unwrap_or_else(|| unreachable!("the land is whole"))
}

/// The first `count` places of a chunk become the block `kind`.
fn blocks(x: i32, revision: u32, kind: u16, count: u16) -> Blocks {
    let change = |place| BlockChange {
        place,
        block: look(kind),
        fluid_level: None,
    };
    let changes = List::new((0..count).map(change).collect());
    Blocks {
        chunk: chunk_at(x),
        revision,
        changes: changes.unwrap_or_default(),
    }
}

pub(super) fn world_state(slots: Vec<SlotContent>) -> ServerMessage {
    let body = crate::multiplayer::forms::body_state(&Body::at(Vec3::Y, 0.0));
    let (Some(body), Some(selected)) = (body, Within::new(0)) else {
        unreachable!("both are in range");
    };
    ServerMessage::WorldState(WorldState {
        tick: u64::MAX,
        time_of_day: 0,
        difficulty: Difficulty::Easy,
        game_mode: GameMode::Survival,
        body,
        health: crate::protocol::HealthPoints::new(f32::MAX)
            .unwrap_or_else(|| unreachable!("it is finite")),
        hunger: u32::MAX,
        air: u32::MAX,
        slots: List::new(slots).unwrap_or_default(),
        selected,
        waypoints: default(),
        players: default(),
    })
}

impl Party {
    /// The visitor is let in by a server that then `says` this. Gives its end of the
    /// connection.
    pub(super) fn server_says(&mut self, says: Vec<ServerMessage>) -> HostLink {
        let (host, guest, wire) = Wire::new();
        self.wires.push(wire);
        (self.visitor)
            .insert_resource(DistanceSettings::of_view(9))
            .insert_resource(Visit::over(guest, username("Anna"), 9));
        let packs = ServerMessage::PackList(PackList { packs: default() });
        let joining = [info(Identity::Username), admitted(), packs];
        joining.iter().chain(&says).for_each(|it| host.send(it));
        host
    }
}

/// Why the visitor leaves a server that lets them in and then `says` this.
fn end_after(says: Vec<ServerMessage>) -> Option<VisitEnd> {
    let mut party = Party::start();
    let _host = party.server_says(says);
    // Large land takes some frames.
    let mut ends = (0..30).map(|_| {
        party.frame();
        party.ends().pop()
    });
    let end = ends.find_map(|end| end);
    party.frame();
    let left = party.visit_state().is_none();
    let world = party.visitor.world();
    assert_eq!(world.contains_resource::<MadeWorld>(), !left, "{end:?}");
    assert_eq!(end.is_some(), left);
    end
}

// AGENTS.md rules 28 and 35; PROTOCOL.md, Limits: a bad server must not crash a
// game.
#[test]
fn a_server_that_sends_impossible_land_is_left() {
    let own = || vec![content(content_digest()), world_state(vec![])];
    let bad = Some(VisitEnd::Told(ErrorCode::BadMessage, String::new()));
    let damaged = PackedLand::of(vec![7; 100]);
    let chest = SlotPlace::Chest(ChestSlot::new(0).unwrap_or_else(|| unreachable!("the first")));
    let in_chest = SlotContent {
        slot: chest,
        holds: None,
    };
    let added = KindAdded {
        kind: Kind(7),
        id: full_id(LOG),
    };
    let states = |looks| {
        let palette = (0..looks).map(full_look).collect();
        ServerMessage::Chunk(chunk(0, 1, land_of(palette)))
    };
    // Within 9 chunks a guest needs 25, and may have twice as many.
    let many = |count| (0..count).map(|x| ServerMessage::Chunk(chunk(x, 1, land(0))));
    let early = |count| (0..count).map(|_| ServerMessage::Blocks(blocks(0, 1, 0, 4096)));
    let with = |more: Vec<ServerMessage>| own().into_iter().chain(more).collect::<Vec<_>>();
    for (case, says, end) in [
        ("nothing wrong", with(many(50).collect()), None),
        ("changes wait", with(early(16).collect()), None),
        (
            "damaged",
            with(vec![ServerMessage::Chunk(chunk(0, 1, damaged))]),
            bad.clone(),
        ),
        (
            "as many states as there may be",
            with(vec![states(16_384 / MAX_STATES)]),
            None,
        ),
        (
            "too many states",
            with(vec![states(16_384 / MAX_STATES + 1)]),
            bad.clone(),
        ),
        ("too many", with(many(51).collect()), bad.clone()),
        ("too many changes", with(early(17).collect()), bad.clone()),
        (
            "a number given twice",
            with(vec![ServerMessage::KindAdded(added)]),
            bad.clone(),
        ),
        ("told twice", with(own()), bad.clone()),
        (
            "a change of nothing",
            vec![ServerMessage::Blocks(blocks(0, 1, 0, 1))],
            bad.clone(),
        ),
        (
            "a kind nobody named",
            with(vec![
                ServerMessage::Chunk(chunk(0, 1, land(0))),
                ServerMessage::Blocks(blocks(0, 2, 9, 1)),
            ]),
            bad.clone(),
        ),
        (
            "a chest in the inventory",
            vec![content(content_digest()), world_state(vec![in_chest])],
            bad,
        ),
        (
            "other content",
            vec![content([7; 32])],
            Some(VisitEnd::Told(ErrorCode::ContentDiffers, String::new())),
        ),
    ] {
        assert_eq!(end_after(says), end, "{case}");
    }
}

// AGENTS.md rule 28: a small message must not take much memory. The states of one
// block that is everywhere in a chunk are kept once.
#[test]
fn the_same_block_in_many_places_costs_its_states_once() {
    let mut world = MadeWorld::new(WorldSeed::chosen(1));
    let mut arrivals = Arrivals::default();
    arrivals.names = vec![full_id(AIR_ID), full_id(STONE_ID)];
    arrivals.most = 1;
    let everywhere = land_of(vec![full_look(1)]);
    assert_eq!(arrivals.chunk(chunk(0, 1, everywhere)), Ok(()));
    assert_eq!(arrivals.take(&mut world, 1), Ok(()));
    let states = |y| world.block_states(IVec3::new(3, y, 5));
    assert_eq!(states(200).len(), MAX_STATES);
    assert!(states(200).shares_with(states(7)));
}

// PROTOCOL.md, Connection: chunks and all else keep no order between them. In
// whatever order they come, the guest ends with what the host has.
#[test]
fn land_that_comes_out_of_order_ends_as_it_was_sent() {
    let mut dice = Dice::new(1235);
    let lands = [land(0), land(1), land(2)];
    for case in 0..12 {
        // What the host has done: the kind of the first place of each chunk.
        let mut sent: HashMap<i32, u16> = HashMap::new();
        let (mut bulk, mut control) = (Vec::new(), Vec::new());
        // The third kind is named only later.
        control.push(None);
        for revision in 1..=20 {
            let (x, kind) = (dice.below(2) as i32, dice.below(3) as u16);
            let there = sent.insert(x, kind).is_some();
            if !there {
                bulk.push(chunk(x, revision, lands[usize::from(kind)].clone()));
            } else if dice.below(2) == 0 {
                let chunk = chunk_at(x);
                control.push(Some(ServerMessage::ChunkGone(ChunkGone {
                    chunk,
                    revision,
                })));
                sent.remove(&x);
            } else {
                control.push(Some(ServerMessage::Blocks(blocks(x, revision, kind, 1))));
            }
        }

        let mut world = MadeWorld::new(WorldSeed::chosen(1));
        let mut arrivals = Arrivals::default();
        arrivals.names = vec![full_id(AIR_ID), full_id(STONE_ID)];
        arrivals.most = 100;
        let (mut bulk, mut control) = (bulk.into_iter(), control.into_iter());
        while bulk.len() + control.len() > 0 {
            // In each case the one or the other is behind.
            let came = if dice.below(13) <= case {
                (bulk.next()).map_or(Ok(()), |chunk| arrivals.chunk(chunk))
            } else {
                match control.next() {
                    Some(Some(ServerMessage::Blocks(it))) => arrivals.blocks(&mut world, it),
                    Some(Some(ServerMessage::ChunkGone(it))) => arrivals.gone(&mut world, &it),
                    Some(_) => {
                        arrivals.names.push(full_id(SAND));
                        Ok(())
                    }
                    None => Ok(()),
                }
            };
            assert_eq!(came, Ok(()), "case {case}");
            let taken = arrivals.take(&mut world, dice.below(3) as usize);
            assert_eq!(taken, Ok(()), "case {case}");
        }
        assert_eq!(arrivals.take(&mut world, 100), Ok(()), "case {case}");
        let first = |x: i32| world.block_id(IVec3::new(x * 16, 0, 0));
        for x in 0..2 {
            let expected = sent.get(&x);
            assert_eq!(
                world.is_made(IVec2::new(x, 0)),
                expected.is_some(),
                "case {case}"
            );
            let id =
                expected.and_then(|kind| [None, Some(STONE_ID), Some(SAND)][usize::from(*kind)]);
            assert_eq!(first(x), id, "case {case}");
        }
    }
}

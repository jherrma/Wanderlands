//! Joining and leaving, with an app for each side. What the network would do is
//! done in memory between two frames, so nothing here waits.

mod deeds;
mod fights;
mod items;
mod land;
mod living;
mod moving;
mod own;
mod seeing;
mod signing_in;
mod sleeping;
mod slots;
mod sounds;
mod talking;
mod walking;

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};

use bevy::app::Plugins;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use tokio::sync::mpsc::error::TryRecvError;

use super::MultiplayerPlugin;
use super::certificate::{Certificate, KnownServers};
use super::entry::Entry;
use super::host::{Host, MOST_PLAYERS, own_versions, remove_player};
use super::link::{Carrier, GuestLink, HostLink, Over};
use super::network::{WAITING_PER_ADDRESS, connect};
use super::query::Query;
use super::visit::{Visit, VisitEnd};
use crate::app_state::AppState;
use crate::blocks::kinds::stone::STONE_ID;
use crate::day_night::PlayTime;
use crate::inventory::pointer::HeldStack;
use crate::inventory::{Inventory, STACK_LIMIT};
use crate::items::stack::ItemStack;
use crate::modes::WorldMode;
use crate::mods::{Here, ModsPlugin, ServerPack};
use crate::player::movement::Body;
use crate::player::username::Username;
use crate::protocol::{
    Admitted, ClientMessage, Closing, Details, Enter, EntityId, ErrorCode, Hello, Identity, Input,
    Leave, LeaveReason, List, Moves, PROTOCOL_VERSION, Pack, PackList, PacksReady, Ready, Refused,
    Secret, SelectSlot, ServerInfo, ServerMessage, State, Stick, Text, Turn, Versions, Within,
};
use crate::rules::RulesPlugins;
use crate::save::{ChunkStore, Rest, SavePlugin, SavedPlayers};
use crate::storage::DataFolder;
use crate::tick::TICKS_PER_SECOND;
use crate::world::block_world::{CHUNK_AREA, CHUNK_PLACES};
use crate::world::registry::AIR;
use crate::world::simulation::DistanceSettings;
use crate::world::streaming::{MadeWorld, chunk_of_feet, chunks_around};
use crate::worldgen::WorldSeed;

/// How much time passes in a frame: a tick.
const FRAME: Duration = Duration::from_millis(50);

fn username(name: &str) -> Username {
    Username::new(name).unwrap_or_else(|| unreachable!("{name} is a username"))
}

fn text<const MAX: usize>(text: &str) -> Text<MAX> {
    Text::new(text).unwrap_or_default()
}

/// Looks until there is something. What comes within one computer comes in
/// milliseconds; the limit only ends a test for which nothing ever will.
pub(super) fn wait_until<T>(mut look: impl FnMut() -> Option<T>) -> T {
    let began = Instant::now();
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(began.elapsed() < Duration::from_secs(60), "it never came");
        std::thread::yield_now();
    }
}

/// Two links joined in memory.
struct Wire(Option<Carrier>, Option<Carrier>);

impl Wire {
    fn new() -> (HostLink, GuestLink, Self) {
        let (host, of_host) = HostLink::new();
        let (guest, of_guest) = GuestLink::new();
        (host, guest, Self(Some(of_host), Some(of_guest)))
    }

    /// Carries what was sent, and tells an end that the other one is gone.
    fn carry(&mut self) {
        Self::carry_from(&mut self.0, &mut self.1);
        Self::carry_from(&mut self.1, &mut self.0);
    }

    fn carry_from(from: &mut Option<Carrier>, to: &mut Option<Carrier>) {
        let Some(sender) = from else { return };
        let mut closed = false;
        let taken = to.as_ref().map(|to| &to.incoming);
        for (sent, taken) in [
            (&mut sender.outgoing.control, taken.map(|to| &to.control)),
            (&mut sender.outgoing.bulk, taken.map(|to| &to.bulk)),
            (&mut sender.outgoing.motion, taken.map(|to| &to.motion)),
        ] {
            // What the other end has no room for waits, as on the network.
            while taken.is_none_or(|to| to.capacity() > 0) {
                match sent.try_recv() {
                    Ok(frame) => {
                        sender.unsent.sent(&frame);
                        if let Some(to) = taken {
                            _ = to.try_send(frame);
                        }
                    }
                    Err(error) => {
                        closed |= error == TryRecvError::Disconnected;
                        break;
                    }
                }
            }
        }
        if closed {
            *to = None;
        }
    }
}

/// A world whose host is called Host, and the game of somebody who may visit it.
struct Party {
    app: App,
    visitor: App,
    wires: Vec<Wire>,
}

/// The game of a guest, on its main menu.
fn visitor() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
        .add_plugins((RulesPlugins::<ChunkStore>::default(), SavePlugin))
        .add_plugins((ModsPlugin, MultiplayerPlugin));
    app.update();
    app
}

/// The states and the clock of the game alone.
struct PlayStates;

impl Plugin for PlayStates {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>()
            .init_resource::<PlayTime>()
            .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND));
    }
}

/// Puts a floor of stone under `feet`, as far as somebody sees who sees `view` chunks.
fn lay_floor(world: &mut MadeWorld, feet: Vec3, view: u32) {
    let Ok(stone) = world.kind_of(STONE_ID) else {
        unreachable!("stone is a block");
    };
    let floor = (feet.y as usize - 1) * CHUNK_AREA;
    for chunk in chunks_around(chunk_of_feet(feet), DistanceSettings::of_view(view)) {
        let mut kinds = vec![AIR; CHUNK_PLACES].into_boxed_slice();
        kinds[floor..floor + CHUNK_AREA].fill(stone);
        let laid = world.load_chunk(chunk, kinds, default(), &[]);
        assert_eq!(laid, Ok(()), "{chunk}");
    }
}

impl Party {
    fn start() -> Self {
        // It has no rules, so nothing but the guests changes.
        Self::start_with(PlayStates)
    }

    /// A world with the rules `rules`.
    fn start_with<Marker>(rules: impl Plugins<Marker>) -> Self {
        let mut app = App::new();
        let mut world = MadeWorld::new(WorldSeed::chosen(1234));
        let start = world.start_feet();
        lay_floor(&mut world, start, 9);
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
            .add_plugins(rules)
            .add_plugins((SavePlugin, MultiplayerPlugin))
            .init_resource::<WorldMode>()
            .insert_resource(DistanceSettings::of_view(9))
            .insert_resource(world)
            .insert_resource(Host::closed(username("Host")));
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        Self {
            app,
            visitor: visitor(),
            wires: Vec::new(),
        }
    }

    /// Opens the host to this computer, and says where it is. However many frames
    /// the network takes, hardly any time passes for the limits.
    fn open(&mut self) -> SocketAddr {
        let any = (Ipv4Addr::LOCALHOST, 0).into();
        let host = Certificate::new().and_then(|own| Host::open(username("Host"), any, &own));
        let host = host.unwrap_or_else(|error| unreachable!("{error}"));
        let address = host.address();
        self.app.insert_resource(host);
        self.each_frame_takes(Duration::from_millis(1));
        address.unwrap_or_else(|| unreachable!("it is open"))
    }

    /// One frame, before and after which everything sent arrives.
    fn frame(&mut self) {
        for app in [&mut self.visitor, &mut self.app] {
            self.wires.iter_mut().for_each(Wire::carry);
            app.update();
        }
        self.wires.iter_mut().for_each(Wire::carry);
    }

    fn each_frame_takes(&mut self, long: Duration) {
        for app in [&mut self.app, &mut self.visitor] {
            app.insert_resource(TimeUpdateStrategy::ManualDuration(long));
        }
    }

    /// One frame that takes this many `seconds`.
    fn pass(&mut self, seconds: f32) {
        let long = Duration::from_secs_f32(seconds);
        self.each_frame_takes(long);
        self.frame();
        self.each_frame_takes(FRAME);
    }

    /// The end of somebody who has just come from `address`.
    fn come_from(&mut self, address: Option<IpAddr>) -> GuestLink {
        let (mut host, guest, wire) = Wire::new();
        host.address = address;
        self.wires.push(wire);
        let now = self.app.world().resource::<Time<Real>>().elapsed();
        self.app
            .world_mut()
            .resource_mut::<Host>()
            .welcome(host, now);
        guest
    }

    /// Somebody who has come and is in `state`, which their messages so far have
    /// led to.
    fn guest_in(&mut self, state: State, name: &str) -> GuestLink {
        let mut guest = self.come_from(None);
        let steps = State::ALL.iter().filter(|step| **step != State::SignIn);
        for (_, message) in steps.take_while(|step| **step != state).zip(joining(name)) {
            guest.send(&message);
        }
        self.frame();
        // What the host has said to that is not looked at.
        while guest.incoming.control.try_recv().is_ok() {}
        guest
    }

    /// Lets the visitor join the host as `name`.
    fn visit(&mut self, name: &str) {
        let link = self.come_from(None);
        self.visitor
            .insert_resource(Visit::over(link, username(name), 25));
        // Each step of joining may take a frame, and each chunk does.
        for _ in 0..40 {
            self.frame();
        }
    }

    /// How far the visit has got.
    fn visit_state(&self) -> Option<State> {
        let visit = self.visitor.world().get_resource::<Visit>();
        visit.map(Visit::state)
    }

    fn end_visit(&mut self) {
        self.visitor.world_mut().remove_resource::<Visit>();
        self.frame();
    }

    /// Why visits have ended since the last look.
    fn ends(&mut self) -> Vec<VisitEnd> {
        let world = self.visitor.world_mut();
        world.resource_mut::<Messages<VisitEnd>>().drain().collect()
    }

    /// The players in the world, by name.
    fn players(&mut self) -> Vec<(String, Entity)> {
        let world = self.app.world_mut();
        let mut players = world.query_filtered::<(&Username, Entity), With<Body>>();
        let named = players.iter(world);
        named
            .map(|(name, player)| (name.as_str().to_owned(), player))
            .collect()
    }

    fn names(&mut self) -> Vec<String> {
        self.players().into_iter().map(|(name, _)| name).collect()
    }
}

fn hello() -> ClientMessage {
    let Versions { protocol, game } = own_versions();
    ClientMessage::Hello(Hello { protocol, game })
}

/// All a guest says to get into the world, in the order of the states.
fn joining(name: &str) -> [ClientMessage; 4] {
    [
        hello(),
        enter(name),
        ClientMessage::PacksReady(PacksReady {}),
        ClientMessage::Ready(Ready {}),
    ]
}

fn enter(name: &str) -> ClientMessage {
    ClientMessage::Enter(Enter {
        username: text(name),
        password: None,
        view_distance: 25,
    })
}

/// Why the host sent `guest` away, if it said so and closed the connection. What
/// else it has said is passed over.
fn sent_away(guest: &mut GuestLink) -> Option<ErrorCode> {
    let mut told = None;
    loop {
        match guest.receive(State::Playing)? {
            Ok(ServerMessage::Closing(closing)) => told = Some(closing.code),
            Err(Over::Gone) => return told,
            _ => {}
        }
    }
}

// Issue #1234: a player joins a host under their username, and can leave.
#[test]
fn a_player_joins_under_their_username_and_leaves() {
    let mut party = Party::start();
    party.visit("Anna");
    assert_eq!(party.visit_state(), Some(State::Playing));
    assert_eq!(party.names(), ["Anna"]);
    party.end_visit();
    assert_eq!(party.names(), [""; 0]);
}

// Issue #1234, its comment: after leaving and coming back, a player has all
// their items, those on the pointer among them.
#[test]
fn a_player_who_comes_back_is_where_they_were_with_all_their_items() {
    let mut party = Party::start();
    party.visit("Anna");
    let feet = Vec3::new(8.5, 90.0, -3.5);
    let dirt = || Some(ItemStack::new("wanderlands:item:dirt", STACK_LIMIT));
    let full = Inventory::from_slots(
        std::array::from_fn(|_| dirt()),
        std::array::from_fn(|_| dirt()),
        2,
    );
    let sand = ItemStack::new("wanderlands:item:sand", 5);
    let anna = party.players()[0].1;
    party.app.world_mut().entity_mut(anna).insert((
        Body::at(feet, 0.5),
        full.clone(),
        HeldStack(Some(sand.clone())),
    ));
    party.end_visit();
    lay_floor(&mut party.app.world_mut().resource_mut(), feet, 9);

    party.visit("ANNA");
    let anna = party.players()[0].1;
    let world = party.app.world_mut();
    assert_eq!(world.get::<Body>(anna).map(|body| body.feet), Some(feet));
    assert_eq!(world.get::<Inventory>(anna), Some(&full));
    // It is dropped at their feet, as their land is there (`crate::save::players`).
    assert_eq!(world.get::<Rest>(anna), Some(&Rest(vec![])));
    let items = world.resource::<MadeWorld>().items();
    let lying: Vec<_> = items.iter().map(|item| &item.stack).collect();
    assert_eq!(lying, [&sand]);
}

// specification/MULTIPLAYER.md, Playing together: no item is ever doubled. The
// whole of joining comes in the same frame as the leaving.
#[test]
fn a_player_who_comes_back_at_once_has_what_they_left_with() {
    let mut party = Party::start();
    let left = party.guest_in(State::Playing, "Anna");
    let anna = party.players()[0].1;
    let mut inventory = Inventory::default();
    inventory.add(&ItemStack::new("wanderlands:item:sand", 5));
    party
        .app
        .world_mut()
        .entity_mut(anna)
        .insert(inventory.clone());
    left.send(&ClientMessage::Leave(Leave { reason: None }));
    let _back = party.guest_in(State::Playing, "Anna");
    let anna = party.players()[0].1;
    assert_eq!(party.app.world().get::<Inventory>(anna), Some(&inventory));
}

// specification/MULTIPLAYER.md, Joining: nothing they had in the world is lost.
#[test]
fn a_player_who_joins_and_leaves_in_one_frame_keeps_what_had_no_room() {
    let mut party = Party::start();
    let left = party.guest_in(State::Playing, "Anna");
    let anna = party.players()[0].1;
    let rest = vec![ItemStack::new("wanderlands:item:sand", 5)];
    let mut entity = party.app.world_mut().entity_mut(anna);
    // Where no land is, so that nothing can be dropped there.
    entity.insert((Body::at(Vec3::X * 500.0, 0.0), Rest(rest.clone())));
    drop(left);
    party.frame();

    let guest = party.come_from(None);
    joining("Anna")
        .iter()
        .for_each(|message| guest.send(message));
    guest.send(&ClientMessage::Leave(Leave { reason: None }));
    party.frame();
    assert_eq!(party.names(), [""; 0]);
    let saved = &party.app.world().resource::<SavedPlayers>().0["anna"];
    assert_eq!(saved.rest, rest);
}

// specification/MULTIPLAYER.md, Joining: the player can cancel.
#[test]
fn a_player_who_gives_up_joining_leaves_no_trace() {
    let mut party = Party::start();
    for state in [State::Connected, State::Hello, State::Packs, State::Joining] {
        let guest = party.guest_in(state, "Anna");
        drop(guest);
        party.frame();
        assert_eq!(party.names(), [""; 0], "given up in {state:?}");
    }
    party.visit("Anna");
    assert_eq!(party.names(), ["Anna"], "the name is free");
}

/// Why the host refuses a guest whose last message in `state` is `message`.
fn refusal(party: &mut Party, state: State, message: &ClientMessage) -> Option<Refused> {
    let mut guest = party.guest_in(state, "");
    guest.send(message);
    party.frame();
    match guest.receive(State::Hello) {
        Some(Ok(ServerMessage::Refused(refused))) => Some(refused),
        _ => None,
    }
}

// specification/MULTIPLAYER.md, Joining and Username; PROTOCOL.md, Versions.
#[test]
fn a_player_who_cannot_join_is_told_why() {
    let mut party = Party::start();
    let own = own_versions();
    for (protocol, game) in [
        (own.protocol + 1, own.game.clone()),
        (own.protocol, text("9.9.9")),
    ] {
        let hello = ClientMessage::Hello(Hello { protocol, game });
        let expected = Refused::new(ErrorCode::Version, Details::Versions(own_versions()));
        assert_eq!(refusal(&mut party, State::Connected, &hello), expected);
    }

    let _anna = party.guest_in(State::Packs, "Anna");
    let mut code = |name| refusal(&mut party, State::Hello, &enter(name)).map(|it| it.code());
    for (name, expected) in [
        ("host", ErrorCode::NameInUse),
        ("anna", ErrorCode::NameInUse),
        ("a", ErrorCode::NameInvalid),
        ("../anna", ErrorCode::NameInvalid),
    ] {
        assert_eq!(code(name), Some(expected), "{name}");
    }

    let guests = (2..MOST_PLAYERS).map(|at| party.guest_in(State::Playing, &format!("guest-{at}")));
    let _guests: Vec<_> = guests.collect();
    let refused = refusal(&mut party, State::Hello, &enter("Ben"));
    assert_eq!(refused.map(|it| it.code()), Some(ErrorCode::Full));
}

// PROTOCOL.md, States: the time limit of each state.
#[test]
fn a_guest_who_takes_too_long_to_join_is_sent_away() {
    let mut party = Party::start();
    for (state, seconds) in [
        (State::Connected, 5),
        (State::Hello, 5 * 60),
        (State::Packs, 30),
        (State::Joining, 60),
    ] {
        let mut guest = party.guest_in(state, "Anna");
        party.pass(seconds as f32 - 1.0);
        assert_eq!(sent_away(&mut guest), None, "still in time in {state:?}");
        assert!(
            !guest.incoming.control.is_closed(),
            "still in time in {state:?}"
        );
        party.pass(2.0);
        assert_eq!(sent_away(&mut guest), Some(ErrorCode::Timeout), "{state:?}");
    }
}

// PROTOCOL.md, Format; AGENTS.md rule 28.
#[test]
fn a_guest_who_sends_what_they_may_not_is_sent_away_and_nobody_else() {
    let mut party = Party::start();
    let mut anna = party.guest_in(State::Playing, "Anna");
    let damaged = |bytes: &[u8]| [&(bytes.len() as u32).to_le_bytes(), bytes].concat();
    let frames = |message: &ClientMessage| crate::protocol::frame(message).unwrap_or_default();
    for (state, bytes) in [
        (State::Connected, vec![]),
        (State::Connected, vec![0xff; 6]),
        (State::Connected, damaged(&[1, 0, 0xff])),
        (State::Connected, frames(&enter("Ben"))),
        (State::Hello, frames(&ClientMessage::Ready(Ready {}))),
        (
            State::Hello,
            damaged(&[3, 0].into_iter().chain([7; 32]).collect::<Vec<u8>>()),
        ),
        (State::Packs, frames(&enter("Ben"))),
        (State::Joining, frames(&hello())),
        (State::Playing, damaged(&[0xff, 0xff])),
    ] {
        let mut guest = party.guest_in(state, "Ben");
        if let Some(Wire(Some(host), _)) = party.wires.last() {
            assert!(host.incoming.control.try_send(bytes.clone()).is_ok());
        }
        party.frame();
        let code = sent_away(&mut guest);
        assert_eq!(code, Some(ErrorCode::BadMessage), "{bytes:?} in {state:?}");
        assert_eq!(party.names(), ["Anna"]);
    }
    assert_eq!(sent_away(&mut anna), None, "Anna notices nothing");
}

fn select(sequence: u32) -> ClientMessage {
    let Some(slot) = Within::new(0) else {
        unreachable!("there is a first slot");
    };
    ClientMessage::SelectSlot(SelectSlot { sequence, slot })
}

fn input(tick: u64) -> ClientMessage {
    let (Some(stick), Some(turn)) = (Stick::new(Vec2::ZERO), Turn::new(0.0, 0.0)) else {
        unreachable!("both are in range");
    };
    let now = Moves {
        forward: true,
        back: false,
        left: false,
        right: false,
        stick,
        keep_footing: false,
        jump: false,
        duck: false,
        run: false,
        fly: false,
        turn,
    };
    let before = default();
    ClientMessage::Input(Input { tick, now, before })
}

// PROTOCOL.md, Limits: 64 reliable messages and 32 of input a second, twice as
// many at once; a guest over it is first ignored, then sent away.
#[test]
fn a_guest_who_sends_too_much_is_ignored_and_then_sent_away() {
    let mut party = Party::start();
    for (message, rate) in [(select(1), 64), (input(1), 32)] {
        let mut guest = party.guest_in(State::Playing, "Anna");
        let mut sends = |party: &mut Party, count| {
            for _ in 0..count {
                guest.send(&message);
                party.pass(0.0);
            }
            sent_away(&mut guest)
        };
        party.pass(4.0);
        assert_eq!(sends(&mut party, 4 * rate), None, "only ignored");
        party.pass(1.0);
        assert_eq!(sends(&mut party, rate), None, "after a second");
        let ended = sends(&mut party, 1);
        assert_eq!(ended, Some(ErrorCode::TooFast), "{message:?}");
    }

    // Leaving is ignored too, once there were too many before.
    for (before, stays) in [(100, false), (128, true)] {
        let guest = party.guest_in(State::Playing, "Ben");
        party.pass(4.0);
        (0..before).for_each(|at| guest.send(&select(at)));
        guest.send(&ClientMessage::Leave(Leave { reason: None }));
        (0..3).for_each(|_| party.pass(0.0));
        assert_eq!(party.names().contains(&"Ben".to_owned()), stays);
        drop(guest);
        party.frame();
    }
}

// PROTOCOL.md, States: 15 s without any message.
#[test]
fn a_guest_in_the_world_who_says_nothing_for_15_seconds_is_sent_away() {
    let mut party = Party::start();
    let mut guest = party.guest_in(State::Playing, "Anna");
    party.pass(14.0);
    guest.send(&input(1));
    party.pass(14.0);
    party.pass(14.0);
    assert_eq!(sent_away(&mut guest), None, "still in time");
    party.pass(2.0);
    assert_eq!(sent_away(&mut guest), Some(ErrorCode::Timeout));
}

// PROTOCOL.md, Format: a datagram can overtake the message that starts its state.
#[test]
fn input_that_comes_before_the_guest_is_in_the_world_is_passed_over() {
    let mut party = Party::start();
    let mut guest = party.guest_in(State::Joining, "Anna");
    guest.send(&input(1));
    party.frame();
    assert_eq!(sent_away(&mut guest), None);
    guest.send(&ClientMessage::Ready(Ready {}));
    party.frame();
    assert_eq!(party.names(), ["Anna"]);
}

// PROTOCOL.md, Limits: 16 MiB of unsent data.
#[test]
fn a_guest_whose_connection_takes_too_little_is_sent_away() {
    let mut party = Party::start();
    let mut guest = party.guest_in(State::Playing, "Anna");
    let waits = |party: &Party, bytes| {
        if let Some(Wire(Some(host), _)) = party.wires.last() {
            host.unsent.add(bytes);
        }
    };
    // A little is left for what the host says in one frame.
    waits(&party, 16 * 1024 * 1024 - 100_000);
    party.frame();
    assert_eq!(sent_away(&mut guest), None);
    waits(&party, 100_001);
    party.frame();
    assert_eq!(sent_away(&mut guest), Some(ErrorCode::TooSlow));
}

// PROTOCOL.md, Limits: 8 failed joins a minute for each address.
#[test]
fn an_address_that_fails_to_join_too_often_has_to_wait() {
    let mut party = Party::start();
    let address = |last| Some(IpAddr::from(Ipv4Addr::new(192, 168, 0, last)));
    let mut guests = Vec::new();
    let mut guest = party.come_from(address(1));
    guest.send(&hello());
    for _ in 0..9 {
        guest.send(&enter("host"));
    }
    party.frame();
    let heard: Vec<_> = std::iter::from_fn(|| guest.receive(State::Hello))
        .take(11)
        .collect();
    let refused = |it: &&_| matches!(it, Ok(ServerMessage::Refused(_)));
    assert_eq!(heard.iter().filter(refused).count(), 8);
    let too_fast = ServerMessage::Closing(Closing {
        code: ErrorCode::TooFast,
        text: text(""),
    });
    assert_eq!(heard[9..], [Ok(too_fast), Err(Over::Gone)]);

    let mut joins = |party: &mut Party, last, name: &str| {
        let guest = party.come_from(address(last));
        joining(name).iter().for_each(|message| guest.send(message));
        party.frame();
        guests.push(guest);
        party.names().contains(&name.to_owned())
    };
    assert!(!joins(&mut party, 1, "Anna"), "the same address");
    assert!(joins(&mut party, 2, "Ben"), "another address");
    party.pass(60.0);
    assert!(joins(&mut party, 1, "Anna"), "a minute later");
}

// PROTOCOL.md, Limits: every end before `joining` but that of a query.
#[test]
fn every_way_to_not_join_counts_as_a_failure() {
    let other_version = ClientMessage::Hello(Hello {
        protocol: PROTOCOL_VERSION + 1,
        game: text("1"),
    });
    let damaged = ClientMessage::Ready(Ready {});
    for (says, counts) in [
        (vec![], true),
        (vec![other_version], true),
        (vec![damaged], true),
        (vec![hello()], false),
        (vec![hello(), enter("Anna")], true),
        (joining("Anna")[..3].to_vec(), false),
    ] {
        let mut party = Party::start();
        let address = Some(IpAddr::from(Ipv4Addr::LOCALHOST));
        for _ in 0..8 {
            let guest = party.come_from(address);
            says.iter().for_each(|message| guest.send(message));
            party.frame();
            drop(guest);
            party.frame();
        }
        let mut guest = party.come_from(address);
        party.frame();
        let refused = sent_away(&mut guest) == Some(ErrorCode::TooFast);
        assert_eq!(refused, counts, "after {says:?}");
    }
}

// specification/MULTIPLAYER.md, Opening a world: guests are told why.
#[test]
fn everybody_is_told_and_leaves_when_there_is_no_host_any_more() {
    type Ending = fn(&mut World);
    let endings: [(Ending, ErrorCode); 4] = [
        (
            |world| {
                let mut next = world.resource_mut::<NextState<AppState>>();
                next.set(AppState::MainMenu);
            },
            ErrorCode::HostLeft,
        ),
        (
            |world| _ = world.write_message(AppExit::Success),
            ErrorCode::HostLeft,
        ),
        (
            |world| _ = world.remove_resource::<Host>(),
            ErrorCode::Closed,
        ),
        (
            |world| world.insert_resource(Host::closed(username("Host"))),
            ErrorCode::Closed,
        ),
    ];
    for (at, (ending, code)) in endings.into_iter().enumerate() {
        let mut party = Party::start();
        party.visit("Anna");
        ending(party.app.world_mut());
        for _ in 0..2 {
            party.frame();
        }
        let told = VisitEnd::Told(code, String::new());
        assert_eq!(party.ends(), [told], "ending {at}");
        assert_eq!(party.names(), [""; 0], "ending {at}");
    }
}

#[test]
fn a_player_let_in_as_the_host_ends_does_not_enter() {
    let mut party = Party::start();
    // Before the host hears the guest, whose player is put in by a command.
    let end = |mut commands: Commands| commands.remove_resource::<Host>();
    let hears = |host: Option<Res<Host>>| host.is_some();
    party.app.add_systems(Update, end.run_if(hears));
    let guest = party.come_from(None);
    joining("Anna")
        .iter()
        .for_each(|message| guest.send(message));
    party.frame();
    assert_eq!(party.names(), [""; 0]);
}

/// What a server says of itself.
fn info(identity: Identity) -> ServerMessage {
    let Versions { protocol, game } = own_versions();
    ServerMessage::ServerInfo(ServerInfo {
        protocol,
        game,
        server: [0; 16],
        server_name: text("Server"),
        world_name: text("World"),
        players: 0,
        most_players: 1,
        password_needed: false,
        identity,
        methods: default(),
    })
}

fn admitted() -> ServerMessage {
    ServerMessage::Admitted(Admitted {
        player: EntityId(1),
        username: text("Anna"),
        view_distance: 9,
        ticks_per_second: Within::new(20).unwrap_or_else(|| unreachable!("in range")),
    })
}

// specification/MULTIPLAYER.md, Joining: the game says why in plain words.
#[test]
fn a_visit_that_fails_says_why() {
    let mut party = Party::start();
    let details = Details::Versions(Versions {
        protocol: 0,
        game: text("9.9.9"),
    });
    let refused = Refused::new(ErrorCode::Version, details).map(ServerMessage::Refused);
    let kicked = ServerMessage::Closing(Closing {
        code: ErrorCode::Kicked,
        text: text("Bye"),
    });
    let told = |code, details: &str| VisitEnd::Told(code, details.to_owned());
    for (says, expected, words) in [
        (vec![], VisitEnd::Unreachable, "cannot be reached"),
        (vec![info(Identity::Username)], VisitEnd::Broken, "broke"),
        (
            refused.into_iter().collect(),
            told(ErrorCode::Version, "9.9.9"),
            "9.9.9",
        ),
        (
            vec![info(Identity::SignIn)],
            told(ErrorCode::SignInRequired, ""),
            "signing in",
        ),
        (
            vec![kicked],
            told(ErrorCode::Kicked, "Bye"),
            "says: \"Bye\"",
        ),
        // Not allowed before the player is let in.
        (
            vec![ServerMessage::PackList(PackList { packs: default() })],
            told(ErrorCode::BadMessage, ""),
            "understand",
        ),
        // It says what it is once, and before it lets anybody in.
        (
            vec![info(Identity::Username), info(Identity::Username)],
            told(ErrorCode::BadMessage, ""),
            "understand",
        ),
        (
            vec![admitted()],
            told(ErrorCode::BadMessage, ""),
            "understand",
        ),
    ] {
        let (host, guest, wire) = Wire::new();
        party.wires.push(wire);
        party
            .visitor
            .insert_resource(Visit::over(guest, username("Anna"), 25));
        says.iter().for_each(|message| host.send(message));
        drop(host);
        for _ in 0..2 {
            party.frame();
        }
        assert_eq!(party.ends(), std::slice::from_ref(&expected));
        assert!(expected.words().contains(words), "{}", expected.words());
        assert_eq!(party.visit_state(), None);
    }
}

// PROTOCOL.md, States: a game gives up when it is not in the world after 60 s.
#[test]
fn a_player_does_not_wait_for_ever_for_a_server() {
    let mut party = Party::start();
    for says in [vec![], vec![info(Identity::Username), admitted()]] {
        let (host, guest, wire) = Wire::new();
        party.wires.push(wire);
        (party.visitor).insert_resource(Visit::over(guest, username("Anna"), 25));
        says.iter().for_each(|message| host.send(message));
        party.pass(59.0);
        assert_eq!(party.ends(), []);
        party.pass(2.0);
        assert_eq!(party.ends(), [VisitEnd::TooSlow]);
    }
    party.visit("Anna");
    party.pass(61.0);
    assert_eq!(party.ends(), [], "a player in the world stays");
}

// specification/MULTIPLAYER.md, Packs of the server; PROTOCOL.md, Packs.
#[test]
fn a_guest_without_a_pack_of_the_server_does_not_join() {
    let mut party = Party::start();
    // A name that leads out of the folder of mods finds nothing.
    let folder = std::env::temp_dir().join(format!("wanderlands-packs-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&folder);
    let made = std::fs::create_dir_all(folder.join("mods"));
    let made = made.and_then(|()| std::fs::write(folder.join("birds.lua"), ""));
    assert!(made.is_ok(), "{made:?}");
    let data = DataFolder::open_folder(folder.clone());
    party.visitor.insert_resource(data);
    let (mut host, guest, wire) = Wire::new();
    party.wires.push(wire);
    party
        .visitor
        .insert_resource(Visit::over(guest, username("Anna"), 25));
    let pack = Pack {
        id: text("../birds"),
        version: text("1"),
        name: text("More\nbirds"),
        author: text("Ben"),
        licence: text("MIT"),
        has_scripts: true,
        digest: [0; 32],
    };
    let packs = List::new(vec![pack]).unwrap_or_default();
    host.send(&info(Identity::Username));
    host.send(&admitted());
    host.send(&ServerMessage::PackList(PackList { packs }));
    party.frame();
    _ = std::fs::remove_dir_all(folder);
    let marked = ServerPack {
        name: "More birds".to_owned(),
        version: "1".to_owned(),
        author: "Ben".to_owned(),
        licence: "MIT".to_owned(),
        has_scripts: true,
        here: Here::Missing,
    };
    assert_eq!(party.ends(), [VisitEnd::Packs(vec![marked])]);
    for state in [State::Connected, State::Hello] {
        assert!(matches!(host.receive(state), Some(Ok(_))), "{state:?}");
    }
    let reason = Some(LeaveReason {
        code: ErrorCode::PackMissing,
        pack: Some(text("../birds")),
    });
    let leave = ClientMessage::Leave(Leave { reason });
    assert_eq!(host.receive(State::Packs), Some(Ok(leave)));
    assert_eq!(host.receive(State::Packs), Some(Err(Over::Gone)));
}

// specification/PACKS.md, Every pack: no two packs count under the same id. AGENTS.md
// rule 35.
#[test]
fn a_server_that_names_a_pack_twice_is_not_joined() {
    let mut party = Party::start();
    let (host, guest, wire) = Wire::new();
    party.wires.push(wire);
    let visit = Visit::over(guest, username("Anna"), 25);
    party.visitor.insert_resource(visit);
    let pack = |digest| Pack {
        id: text("birds"),
        version: text("1"),
        name: text("Birds"),
        author: text(""),
        licence: text(""),
        has_scripts: true,
        digest,
    };
    let packs = List::new(vec![pack([0; 32]), pack([1; 32])]).unwrap_or_default();
    host.send(&info(Identity::Username));
    host.send(&admitted());
    host.send(&ServerMessage::PackList(PackList { packs }));
    party.frame();
    let end = VisitEnd::Told(ErrorCode::BadMessage, String::new());
    assert_eq!(party.ends(), [end]);
}

// Issue #1234 over a real connection within this computer, and
// specification/MULTIPLAYER.md, Joining: a server that is not the one the player
// used before is joined only if they agree.
#[test]
fn a_player_joins_over_the_network_and_is_warned_of_another_server() {
    let mut party = Party::start();
    let folder = std::env::temp_dir().join(format!("wanderlands-visit-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&folder);
    let address = party.open();
    let mut visit = |name: &str| {
        match Visit::to(&address.into(), username(name), 25, Some(&folder)) {
            Ok(visit) => party.visitor.insert_resource(visit),
            Err(error) => unreachable!("{error}"),
        };
        loop {
            party.frame();
            let end = party.ends().pop();
            if end.is_some() || party.visit_state() == Some(State::Playing) {
                party.visitor.world_mut().remove_resource::<Visit>();
                return end;
            }
            std::thread::yield_now();
        }
    };
    assert_eq!(visit("Anna"), None);
    assert_eq!(visit("Ben"), None, "it is known now");
    let mut known = KnownServers::kept_in(Some(&folder));
    assert!(known.fingerprint(&address.to_string()).is_some());
    let joined = known.joined().map(|(at, _)| at.to_owned());
    assert_eq!(joined.collect::<Vec<_>>(), [address.to_string()]);
    known.remember(&address.to_string(), [7; 32], None);
    assert_eq!(visit("Cleo"), Some(VisitEnd::OtherServer));
    known.forget(&address.to_string());
    assert_eq!(visit("Cleo"), None);
    _ = std::fs::remove_dir_all(folder);
}

// specification/MULTIPLAYER.md, Opening a world and Joining: the player sees what the
// world is before they join, and with a password only those who enter it can.
#[test]
fn a_world_says_what_it_is_and_lets_in_who_has_its_password() {
    let mut party = Party::start();
    let address = party.open().into();
    let password = |typed| Some(Secret(text(typed)));
    let host = party.app.world_mut().remove_resource::<Host>();
    let host = host.map(|host| host.asking_for(password("open sesame")));
    party
        .app
        .insert_resource(host.unwrap_or_else(|| unreachable!("it is open")));

    let mut query = Query::to(&address, None).unwrap_or_else(|error| unreachable!("{error}"));
    let info = wait_until(|| {
        party.frame();
        query.answer()
    });
    let seen = info.map(|it| (it.server_name, it.players, it.password_needed));
    assert_eq!(seen, Ok((text("Host"), 1, true)));
    drop(query);

    for (given, end) in [
        (None, Some(ErrorCode::Password)),
        (password("open sesamE"), Some(ErrorCode::Password)),
        (password("open sesame"), None),
    ] {
        let visit = Visit::to(&address, username("Anna"), 25, None);
        let visit = visit.map(|visit| visit.with_password(given));
        party
            .visitor
            .insert_resource(visit.unwrap_or_else(|error| unreachable!("{error}")));
        let ended = wait_until(|| {
            party.frame();
            let end = party.ends().pop();
            let plays = party.visit_state() == Some(State::Playing);
            (end.is_some() || plays).then_some(end)
        });
        assert_eq!(ended, end.map(|code| VisitEnd::Told(code, String::new())));
    }
}

// specification/SERVER.md: its owner can let in only players on a list, and sets how many.
#[test]
fn a_server_lets_in_only_those_on_its_list_and_no_more_than_it_has_room_for() {
    let mut party = Party::start();
    let entry = Entry {
        listed: ["anna", "ben"].map(str::to_owned).into(),
        ..Entry::of_most(1)
    };
    party
        .app
        .insert_resource(Host::new("Server".to_owned(), None, entry));
    let refused = |party: &mut Party, name| {
        let refused = refusal(party, State::Hello, &enter(name));
        refused.map(|refused| refused.code())
    };
    assert_eq!(refused(&mut party, "Carl"), Some(ErrorCode::NotAllowed));
    party.visit("ANNA");
    assert_eq!(party.visit_state(), Some(State::Playing));
    assert_eq!(refused(&mut party, "Ben"), Some(ErrorCode::Full));
}

// specification/MULTIPLAYER.md, Opening a world: the host sees who is in the world
// and can remove a player.
#[test]
fn a_player_the_host_removes_is_told_and_leaves_and_can_come_back() {
    let mut party = Party::start();
    party.visit("Anna");
    let players = |party: &Party| -> Vec<(String, Option<Entity>)> {
        let host = party.app.world().resource::<Host>();
        let players = host.players();
        players
            .map(|(name, it)| (name.as_str().to_owned(), it))
            .collect()
    };
    let listed = players(&party);
    let anna = party.players()[0].1;
    let host = || ("Host".to_owned(), None);
    assert_eq!(listed, [host(), ("Anna".to_owned(), Some(anna))]);
    remove_player(party.app.world_mut(), anna);
    party.frame();
    party.frame();
    assert_eq!(party.names(), [""; 0]);
    assert_eq!(players(&party), [host()]);
    let kicked = VisitEnd::Told(ErrorCode::Kicked, String::new());
    assert_eq!(party.ends(), [kicked]);
    party.visit("Anna");
    assert_eq!(party.names(), ["Anna"]);
}

// PROTOCOL.md, Limits: only connections that have not joined are counted.
#[test]
fn more_players_than_may_wait_can_join_from_one_address() {
    let mut party = Party::start();
    let address = party.open();
    let mut guests = Vec::new();
    for at in 0..=WAITING_PER_ADDRESS {
        let Ok((guest, _)) = connect(address.into(), None) else {
            unreachable!("the address is one to connect to");
        };
        for message in joining(&format!("guest-{at}")) {
            guest.send(&message);
        }
        while party.names().len() == at {
            party.app.update();
            let gone = guest.incoming.control.is_closed() && guest.incoming.control.is_empty();
            assert!(!gone, "guest {at} is refused");
            std::thread::yield_now();
        }
        guests.push(guest);
    }
}

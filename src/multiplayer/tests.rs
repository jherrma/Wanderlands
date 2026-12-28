//! Joining and leaving, with both sides in one app. What the network would do
//! is done in memory between two frames, so nothing here waits.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use tokio::sync::mpsc::error::TryRecvError;

use super::MultiplayerPlugin;
use super::certificate::{Certificate, KnownServers};
use super::host::{Host, MOST_PLAYERS, own_versions};
use super::link::{Carrier, GuestLink, HostLink, Over};
use super::network::{WAITING_PER_ADDRESS, connect};
use super::visit::{Visit, VisitEnd};
use crate::app_state::AppState;
use crate::inventory::drops::DropAtFeet;
use crate::inventory::pointer::HeldStack;
use crate::inventory::{Inventory, STACK_LIMIT};
use crate::items::stack::ItemStack;
use crate::modes::WorldMode;
use crate::player::movement::Body;
use crate::player::username::Username;
use crate::protocol::{
    Admitted, ClientMessage, Closing, Details, Enter, EntityId, ErrorCode, Hello, Identity, Leave,
    LeaveReason, List, Pack, PackList, PacksReady, Ready, Refused, ServerInfo, ServerMessage,
    State, Text, Versions, Within,
};
use crate::save::SavePlugin;
use crate::world::simulation::DistanceSettings;
use crate::world::streaming::MadeWorld;
use crate::worldgen::WorldSeed;

/// How much time passes in a frame.
const FRAME: Duration = Duration::from_millis(50);

fn username(name: &str) -> Username {
    Username::new(name).unwrap_or_else(|| unreachable!("{name} is a username"))
}

fn text<const MAX: usize>(text: &str) -> Text<MAX> {
    Text::new(text).unwrap_or_default()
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
        while let Some(sender) = from {
            match (sender.outgoing.try_recv(), &to) {
                (Ok(frame), Some(to)) => _ = to.incoming.try_send(frame),
                (Ok(_), None) => {}
                (Err(TryRecvError::Empty), _) => return,
                (Err(TryRecvError::Disconnected), _) => return *to = None,
            }
        }
    }
}

/// A world whose host is called Host, and which a [`Visit`] in the same app may
/// come to.
struct Party {
    app: App,
    wires: Vec<Wire>,
}

impl Party {
    fn start() -> Self {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
            .add_plugins((SavePlugin, MultiplayerPlugin))
            .init_resource::<WorldMode>()
            .insert_resource(DistanceSettings::of_view(9))
            .insert_resource(MadeWorld::new(WorldSeed::chosen(1234)))
            .insert_resource(Host::closed(username("Host")));
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        let wires = Vec::new();
        Self { app, wires }
    }

    /// Opens the host to this computer, and says where it is. However many frames
    /// the network takes, no time limit passes.
    fn open(&mut self) -> SocketAddr {
        let any = (Ipv4Addr::LOCALHOST, 0).into();
        let host = Certificate::new().and_then(|own| Host::open(username("Host"), any, &own));
        let host = host.unwrap_or_else(|error| unreachable!("{error}"));
        let address = host.address();
        self.app.insert_resource(host);
        let still = TimeUpdateStrategy::ManualDuration(Duration::ZERO);
        self.app.insert_resource(still);
        address.unwrap_or_else(|| unreachable!("it is open"))
    }

    /// One frame, before and after which everything sent arrives.
    fn frame(&mut self) {
        self.wires.iter_mut().for_each(Wire::carry);
        self.app.update();
        self.wires.iter_mut().for_each(Wire::carry);
    }

    /// One frame that takes this many `seconds`.
    fn pass(&mut self, seconds: f32) {
        let long = Duration::from_secs_f32(seconds);
        self.app
            .insert_resource(TimeUpdateStrategy::ManualDuration(long));
        self.frame();
        self.app
            .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME));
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
        let steps = [
            (State::Hello, hello()),
            (State::Packs, enter(name)),
            (State::Joining, ClientMessage::PacksReady(PacksReady {})),
            (State::Playing, ClientMessage::Ready(Ready {})),
        ];
        let mut now = State::Connected;
        for (next, message) in steps {
            if now == state {
                break;
            }
            guest.send(&message);
            now = next;
        }
        self.frame();
        // What the host has said to that is not looked at.
        while guest.incoming.try_recv().is_ok() {}
        guest
    }

    /// Lets the player of this app visit the host as `name`.
    fn visit(&mut self, name: &str) {
        let link = self.come_from(None);
        self.app
            .insert_resource(Visit::over(link, username(name), 25));
        // Each step of joining may take a frame.
        for _ in 0..6 {
            self.frame();
        }
    }

    /// How far the visit has got.
    fn visit_state(&self) -> Option<State> {
        self.app.world().get_resource::<Visit>().map(Visit::state)
    }

    fn end_visit(&mut self) {
        self.app.world_mut().remove_resource::<Visit>();
        self.frame();
    }

    /// Why visits have ended since the last look.
    fn ends(&mut self) -> Vec<VisitEnd> {
        let world = self.app.world_mut();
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

fn enter(name: &str) -> ClientMessage {
    ClientMessage::Enter(Enter {
        username: text(name),
        password: None,
        view_distance: 25,
    })
}

/// Why the host sent `guest` away, if it said so and closed the connection.
fn sent_away(guest: &mut GuestLink) -> Option<ErrorCode> {
    let told = guest.receive(State::Playing);
    let gone = guest.receive(State::Playing);
    match (told, gone) {
        (Some(Ok(ServerMessage::Closing(closing))), Some(Err(Over::Gone))) => Some(closing.code),
        _ => None,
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

    party.visit("ANNA");
    let anna = party.players()[0].1;
    let world = party.app.world_mut();
    assert_eq!(world.get::<Body>(anna).map(|body| body.feet), Some(feet));
    assert_eq!(world.get::<Inventory>(anna), Some(&full));
    let dropped: Vec<_> = world
        .resource_mut::<Messages<DropAtFeet>>()
        .drain()
        .collect();
    let expected = DropAtFeet {
        player: anna,
        stack: sand,
    };
    assert_eq!(dropped, [expected]);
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
        assert_eq!(
            guest.receive(State::Playing),
            None,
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
            assert!(host.incoming.try_send(bytes.clone()).is_ok());
        }
        party.frame();
        let code = sent_away(&mut guest);
        assert_eq!(code, Some(ErrorCode::BadMessage), "{bytes:?} in {state:?}");
        assert_eq!(party.names(), ["Anna"]);
    }
    assert_eq!(anna.receive(State::Playing), None, "Anna notices nothing");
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
        guest.send(&hello());
        guest.send(&enter(name));
        guest.send(&ClientMessage::PacksReady(PacksReady {}));
        guest.send(&ClientMessage::Ready(Ready {}));
        party.frame();
        guests.push(guest);
        party.names().contains(&name.to_owned())
    };
    assert!(!joins(&mut party, 1, "Anna"), "the same address");
    assert!(joins(&mut party, 2, "Ben"), "another address");
    party.pass(60.0);
    assert!(joins(&mut party, 1, "Anna"), "a minute later");
}

// specification/MULTIPLAYER.md, Opening a world: guests are told why.
#[test]
fn everybody_is_told_when_the_host_leaves_the_world() {
    let mut party = Party::start();
    party.visit("Anna");
    let state = AppState::MainMenu;
    let world = party.app.world_mut();
    world.resource_mut::<NextState<AppState>>().set(state);
    for _ in 0..2 {
        party.frame();
    }
    assert_eq!(
        party.ends(),
        [VisitEnd::Told(ErrorCode::HostLeft, String::new())]
    );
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
    ] {
        let (host, guest, wire) = Wire::new();
        party.wires.push(wire);
        party
            .app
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

// specification/MULTIPLAYER.md, Packs of the server; PROTOCOL.md, Packs.
#[test]
fn a_guest_without_a_pack_of_the_server_does_not_join() {
    let mut party = Party::start();
    let (mut host, guest, wire) = Wire::new();
    party.wires.push(wire);
    party
        .app
        .insert_resource(Visit::over(guest, username("Anna"), 25));
    let pack = Pack {
        id: text("birds"),
        version: text("1"),
        name: text("More birds"),
        author: text(""),
        licence: text(""),
        has_scripts: true,
        digest: [0; 32],
    };
    let packs = List::new(vec![pack]).unwrap_or_default();
    host.send(&info(Identity::Username));
    host.send(&ServerMessage::Admitted(Admitted {
        player: EntityId(1),
        username: text("Anna"),
        view_distance: 9,
        ticks_per_second: Within::new(20).unwrap_or_else(|| unreachable!("in range")),
    }));
    host.send(&ServerMessage::PackList(PackList { packs }));
    party.frame();
    let name = "More birds".to_owned();
    assert_eq!(party.ends(), [VisitEnd::Told(ErrorCode::PackMissing, name)]);
    for state in [State::Connected, State::Hello] {
        assert!(matches!(host.receive(state), Some(Ok(_))), "{state:?}");
    }
    let reason = Some(LeaveReason {
        code: ErrorCode::PackMissing,
        pack: Some(text("birds")),
    });
    let leave = ClientMessage::Leave(Leave { reason });
    assert_eq!(host.receive(State::Packs), Some(Ok(leave)));
    assert_eq!(host.receive(State::Packs), Some(Err(Over::Gone)));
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
        match Visit::to(address, username(name), 25, Some(&folder)) {
            Ok(visit) => party.app.insert_resource(visit),
            Err(error) => unreachable!("{error}"),
        };
        loop {
            party.app.update();
            let end = party.ends().pop();
            if end.is_some() || party.visit_state() == Some(State::Playing) {
                party.app.world_mut().remove_resource::<Visit>();
                return end;
            }
            std::thread::yield_now();
        }
    };
    assert_eq!(visit("Anna"), None);
    assert_eq!(visit("Ben"), None, "it is known now");
    let mut known = KnownServers::kept_in(Some(&folder));
    assert!(known.fingerprint(&address.to_string()).is_some());
    known.remember(&address.to_string(), [7; 32]);
    assert_eq!(visit("Cleo"), Some(VisitEnd::OtherServer));
    known.forget(&address.to_string());
    assert_eq!(visit("Cleo"), None);
    _ = std::fs::remove_dir_all(folder);
}

// PROTOCOL.md, Limits: only connections that have not joined are counted.
#[test]
fn more_players_than_may_wait_can_join_from_one_address() {
    let mut party = Party::start();
    let address = party.open();
    let mut guests = Vec::new();
    for at in 0..=WAITING_PER_ADDRESS {
        let Ok((guest, _)) = connect(address, None) else {
            unreachable!("the address is one to connect to");
        };
        for message in [
            hello(),
            enter(&format!("guest-{at}")),
            ClientMessage::PacksReady(PacksReady {}),
            ClientMessage::Ready(Ready {}),
        ] {
            guest.send(&message);
        }
        while party.names().len() == at {
            party.app.update();
            let gone = guest.incoming.is_closed() && guest.incoming.is_empty();
            assert!(!gone, "guest {at} is refused");
            std::thread::yield_now();
        }
        guests.push(guest);
    }
}

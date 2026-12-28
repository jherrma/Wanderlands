//! The side of a connection that has the world (`PROTOCOL.md`, States and
//! Joining): it answers each guest who comes, lets them in or says why not, and
//! puts them into the world as they last left it.
//!
//! There is a host while the resource [`Host`] is there. What the world holds
//! is not sent yet: a guest is in it, and does not see it.

use std::collections::VecDeque;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::certificate::Certificate;
use super::link::{HostLink, MOST_WAITING, Over};
use super::network::Door;
use crate::app_state::AppState;
use crate::inventory::drops::DropAtFeet;
use crate::modes::WorldMode;
use crate::player::enter_world;
use crate::player::movement::Body;
use crate::player::username::Username;
use crate::protocol::{
    Admitted, ClientMessage, Closing, Details, Enter, EntityId, ErrorCode, Identity,
    PROTOCOL_VERSION, PackList, Refused, ServerInfo, ServerMessage, State, Text, Versions, Within,
};
use crate::save::{OpenWorld, PlayerPlace, SavedPlayers, game_version};
use crate::tick::TICKS_PER_SECOND;
use crate::world::simulation::DistanceSettings;
use crate::world::streaming::MadeWorld;

/// The most players in a world opened to the local network, its host among them
/// (`game-mechanics/MULTIPLAYER.md`).
pub const MOST_PLAYERS: usize = 8;
/// How many times a minute an address may fail to join.
const FAILURES: usize = 8;
const MINUTE: Duration = Duration::from_secs(60);

/// How long a guest may stay in `state`; `None` where the connection itself
/// tells when nothing comes any more.
fn time_limit(state: State) -> Option<Duration> {
    let seconds = match state {
        State::Connected => 5,
        State::Hello | State::SignIn => 5 * 60,
        State::Packs => 30,
        State::Joining => 60,
        State::Playing => return None,
    };
    Some(Duration::from_secs(seconds))
}

/// The versions of this game.
pub(super) fn own_versions() -> Versions {
    Versions {
        protocol: PROTOCOL_VERSION,
        game: short(&game_version().to_string()),
    }
}

/// As much of `text` as fits.
fn short<const MAX: usize>(text: &str) -> Text<MAX> {
    Text::new(&text.chars().take(MAX).collect::<String>()).unwrap_or_default()
}

/// Lets others into the world that is played.
#[derive(Resource, Debug)]
pub struct Host {
    /// The name the player whose world it is plays under.
    username: Username,
    id: [u8; 16],
    door: Option<Door>,
    guests: VecDeque<Guest>,
    /// Which addresses failed to join, and when.
    failed: Vec<(IpAddr, Duration)>,
}

/// Somebody who has come to the host.
#[derive(Debug)]
struct Guest {
    link: HostLink,
    state: State,
    /// When that state began.
    since: Duration,
    /// Who they are, once they are let in, and the entity that is theirs.
    player: Option<(Username, Entity)>,
}

impl Host {
    /// Lets others into the world of `username` at `address`, who know it again by
    /// `certificate`.
    pub fn open(
        username: Username,
        address: SocketAddr,
        certificate: &Certificate,
    ) -> io::Result<Self> {
        let mut host = Self::closed(username);
        host.id.copy_from_slice(&certificate.fingerprint()[..16]);
        host.door = Some(Door::open(address, certificate)?);
        Ok(host)
    }

    /// A host nobody can come to over the network.
    pub(super) fn closed(username: Username) -> Self {
        Self {
            username,
            id: [0; 16],
            door: None,
            guests: VecDeque::new(),
            failed: Vec::new(),
        }
    }

    /// Where others can come to it, if they can.
    pub fn address(&self) -> Option<SocketAddr> {
        self.door.as_ref()?.address().ok()
    }

    /// Takes in the connection `link`.
    pub(super) fn welcome(&mut self, link: HostLink, now: Duration) {
        self.guests.push_back(Guest {
            link,
            state: State::Connected,
            since: now,
            player: None,
        });
    }

    /// The names nobody else can have now.
    fn names(&self) -> impl Iterator<Item = &Username> {
        let guests = self.guests.iter().filter_map(|guest| guest.player.as_ref());
        guests.map(|(name, _)| name).chain([&self.username])
    }

    fn info(&self, world_name: &str) -> ServerInfo {
        let Versions { protocol, game } = own_versions();
        ServerInfo {
            protocol,
            game,
            server: self.id,
            server_name: short(self.username.as_str()),
            world_name: short(world_name),
            players: self.names().count() as u16,
            most_players: MOST_PLAYERS as u16,
            password_needed: false,
            identity: Identity::Username,
            methods: default(),
        }
    }

    /// The name a guest who asks for `enter` gets, or why they are not let in.
    fn admit(&self, enter: &Enter) -> Result<Username, ErrorCode> {
        let name = Username::new(enter.username.as_str()).ok_or(ErrorCode::NameInvalid)?;
        if self.names().any(|other| other.key() == name.key()) {
            return Err(ErrorCode::NameInUse);
        }
        if self.names().count() >= MOST_PLAYERS {
            return Err(ErrorCode::Full);
        }
        Ok(name)
    }

    /// Whether `address` has failed to join too often of late.
    fn fails_too_often(&mut self, address: IpAddr, now: Duration) -> bool {
        self.failed
            .retain(|(_, at)| now.saturating_sub(*at) < MINUTE);
        self.failed
            .iter()
            .filter(|(who, _)| *who == address)
            .count()
            >= FAILURES
    }
}

impl Guest {
    fn go_on_to(&mut self, state: State, now: Duration) {
        self.state = state;
        self.since = now;
    }

    fn refuse(&self, code: ErrorCode, details: Details) {
        if let Some(refused) = Refused::new(code, details) {
            self.link.send(&ServerMessage::Refused(refused));
        }
    }

    fn tell_the_end(&self, code: ErrorCode) {
        let text = default();
        self.link
            .send(&ServerMessage::Closing(Closing { code, text }));
    }
}

/// How a guest goes.
enum Going {
    /// They left, or have been told why.
    Quietly,
    /// They are told why.
    Told(ErrorCode),
}

/// What a guest is told of the world, and what lets them into it.
#[derive(SystemParam)]
struct Game<'w, 's> {
    commands: Commands<'w, 's>,
    open: Option<Res<'w, OpenWorld>>,
    distances: Res<'w, DistanceSettings>,
}

/// Puts `player`, called `name`, into the world, as they last left it. It is a
/// command, so that whoever left in the same frame has been kept by then.
fn enter(world: &mut World, player: Entity, name: Username) {
    let start = Body::at(world.resource::<MadeWorld>().start_feet(), 0.0);
    let mode = world.resource::<WorldMode>().0;
    let saved = world.resource::<SavedPlayers>().0.get(&name.key()).cloned();
    let place = saved.as_ref().and_then(|saved| saved.place);
    let body = place.map_or(start, PlayerPlace::body);
    let (inventory, vitals, rest) =
        saved.map_or_else(default, |saved| (saved.inventory, saved.vitals, saved.rest));
    let mut commands = world.commands();
    let mut entity = commands.entity(player);
    enter_world(&mut entity, body, vitals, mode);
    entity.insert((name, inventory));
    for stack in rest {
        commands.write_message(DropAtFeet { player, stack });
    }
}

impl Host {
    /// Answers what `guest`, who is not among the guests meanwhile, has sent.
    fn answer(&mut self, guest: &mut Guest, now: Duration, game: &mut Game) -> Result<(), Going> {
        for _ in 0..MOST_WAITING {
            let Some(message) = guest.link.receive(guest.state) else {
                break;
            };
            let message = message.map_err(|over| match over {
                Over::Gone => Going::Quietly,
                Over::Bad(bad) => {
                    debug!("a guest is sent away: {bad}");
                    Going::Told(ErrorCode::BadMessage)
                }
            })?;
            match message {
                ClientMessage::Hello(hello) => {
                    // Only the same build can join until the protocol has a
                    // version (`PROTOCOL.md`, Versions).
                    let own = own_versions();
                    if (hello.protocol, &hello.game) != (own.protocol, &own.game) {
                        guest.refuse(ErrorCode::Version, Details::Versions(own));
                        return Err(Going::Quietly);
                    }
                    let world_name = game.open.as_ref().map_or("", |open| &open.name);
                    let info = ServerMessage::ServerInfo(self.info(world_name));
                    guest.link.send(&info);
                    guest.go_on_to(State::Hello, now);
                }
                ClientMessage::Enter(enter) => {
                    let address = guest.link.address;
                    if address.is_some_and(|address| self.fails_too_often(address, now)) {
                        return Err(Going::Told(ErrorCode::TooFast));
                    }
                    match self.admit(&enter) {
                        Ok(name) => {
                            let world = DespawnOnExit(AppState::InGame);
                            let player = game.commands.spawn(world).id();
                            let farthest = game.distances.view.chunks() as u16;
                            guest.link.send(&ServerMessage::Admitted(Admitted {
                                player: EntityId(player.to_bits()),
                                username: enter.username,
                                view_distance: enter.view_distance.min(farthest),
                                ticks_per_second: Within::new(TICKS_PER_SECOND as u32)
                                    .ok_or(Going::Told(ErrorCode::Internal))?,
                            }));
                            let packs = default();
                            guest
                                .link
                                .send(&ServerMessage::PackList(PackList { packs }));
                            guest.player = Some((name, player));
                            guest.go_on_to(State::Packs, now);
                        }
                        Err(code) => {
                            self.failed.extend(address.map(|address| (address, now)));
                            guest.refuse(code, Details::Nothing);
                        }
                    }
                }
                ClientMessage::PacksReady(_) => {
                    guest.link.place = None;
                    guest.go_on_to(State::Joining, now);
                }
                ClientMessage::Ready(_) => {
                    if let Some((name, player)) = guest.player.clone() {
                        (game.commands).queue(move |world: &mut World| enter(world, player, name));
                    }
                    guest.go_on_to(State::Playing, now);
                }
                ClientMessage::Leave(_) => return Err(Going::Quietly),
                // Nobody signs in here.
                ClientMessage::Resume(_) | ClientMessage::SignInStart(_) => {
                    return Err(Going::Told(ErrorCode::BadMessage));
                }
                // What a guest does in the world comes later (#1235, #1236).
                _ => {}
            }
        }
        let late = |limit| now.saturating_sub(guest.since) > limit;
        if time_limit(guest.state).is_some_and(late) {
            return Err(Going::Told(ErrorCode::Timeout));
        }
        Ok(())
    }
}

/// Lets in who has come, and answers everybody who is there.
fn serve(mut host: ResMut<Host>, mut game: Game, time: Res<Time<Real>>) {
    let now = time.elapsed();
    while let Some(link) = host.door.as_mut().and_then(Door::accept) {
        host.welcome(link, now);
    }
    for _ in 0..host.guests.len() {
        let Some(mut guest) = host.guests.pop_front() else {
            break;
        };
        match host.answer(&mut guest, now, &mut game) {
            Ok(()) => host.guests.push_back(guest),
            Err(going) => {
                if let Going::Told(code) = going {
                    guest.tell_the_end(code);
                }
                // The save keeps them as they are now (`crate::save::players`).
                if let Some((_, player)) = guest.player {
                    game.commands.entity(player).despawn();
                }
            }
        }
    }
}

/// The host leaves the world, so everybody has to.
fn close(mut commands: Commands, host: Res<Host>) {
    for guest in &host.guests {
        guest.tell_the_end(ErrorCode::HostLeft);
    }
    commands.remove_resource::<Host>();
}

/// Answers the guests of the [`Host`], if there is one.
pub struct HostPlugin;

impl Plugin for HostPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<DropAtFeet>()
            .add_systems(Update, serve.run_if(resource_exists::<Host>))
            .add_systems(
                OnExit(AppState::InGame),
                close.run_if(resource_exists::<Host>),
            );
    }
}

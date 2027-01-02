//! The side of a connection that has the world (`PROTOCOL.md`, States and
//! Joining): it answers each guest who comes, lets them in or says why not, and
//! puts them into the world as they last left it.
//!
//! There is a host while the resource [`Host`] is there, a player's game or a server. It sends each guest the
//! land around them and the other players there.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;
use std::time::Duration;

use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::system::SystemParam;
use bevy::ecs::world::DeferredWorld;
use bevy::prelude::*;

use super::address::DEFAULT_PORT;
use super::certificate::Certificate;
use super::deeds;
use super::entry::{Check, Entry, Lock};
use super::forms::{self, body_state, slots};
use super::items;
use super::land::{Kinds, changes, content_digest, pack};
use super::link::{HostLink, MOST_WAITING, Over};
use super::network::Door;
use super::others::{self, Movers};
use super::sign_in::service::{AccountId, Failed};
use super::sign_in::{SignIn, Signing, Step, way_back};
use super::slots::{Told, tell_slots};
use super::sounds;
use crate::app_state::{AppState, SharedWorld, playing};
use crate::blocks::contents::BlockContents;
use crate::combat::burning::Burning;
use crate::combat::damage::Health;
use crate::creatures::events::CreatureDid;
use crate::day_night::{PlayTime, day};
use crate::difficulty::Difficulty;
use crate::messages::{MessageLog, Said, ToldAway};
use crate::modes::{GameMode, WorldMode};
use crate::mods::PacksInUse;
use crate::player::air::PlayerAir;
use crate::player::breaking::break_pointed;
use crate::player::eating::Eating;
use crate::player::events::PlayerDid;
use crate::player::hunger::PlayerHunger;
use crate::player::local::LocalPlayer;
use crate::player::movement::Body;
use crate::player::poisoning::Poisoning;
use crate::player::sleeping::Sleeping;
use crate::player::spawn::BedSpawn;
use crate::player::username::Username;
use crate::player::{Moves, PlayerMoves, SentMoves, enter_world};
use crate::protocol::{
    self, Admitted, Ailment, AilmentKind, Blocks, Channel, Chat, ChatText, Chunk, ChunkGone,
    ChunkPlace, ClientMessage, Closing, Content, Denied, DenyCode, Details, Digest, Done, Enter,
    EntityId, ErrorCode, HealthPoints, Identity, Input, Kind, KindAdded, List, Methods, OwnBody,
    PROTOCOL_VERSION, PackList, Password, Players, Present, Refused, Resume, ResumeToken, Secret,
    ServerInfo, ServerMessage, SignInFinish, SignInPage, SignInStart, SignOut, SignedIn, State,
    Text, Versions, Vitals, Wire, Within, Words, WorldState,
};
use crate::save::{OpenWorld, PlayerPlace, Rest, SavedAs, SavedPlayer, SavedPlayers, game_version};
use crate::sound::play::{BlockSound, UseSoundAt};
use crate::tick::TICKS_PER_SECOND;
use crate::world::block_world::BlockWorld;
use crate::world::simulation::DistanceSettings;
use crate::world::streaming::{MadeWorld, NeedsLand, chunk_of_feet, chunks_around, nearness};

/// The most players in a world opened to the local network, its host among them
/// (`game-mechanics/MULTIPLAYER.md`).
pub const MOST_PLAYERS: usize = 8;
/// How many times a minute an address may fail to join.
const FAILURES: usize = 8;
const MINUTE: Duration = Duration::from_secs(60);

/// How many reliable messages a guest may send in a second, and how many of
/// their input (`PROTOCOL.md`, Limits).
const RELIABLE_RATE: f32 = 64.0;
const INPUT_RATE: f32 = 32.0;
/// How many messages of chat they may write in a second, and how many at once.
const CHAT_RATE: f32 = 1.0;
const CHAT_BURST: f32 = 4.0;
/// The most bytes that may wait for a guest's connection to take them.
const MOST_UNSENT: usize = 16 * 1024 * 1024;
/// How many chunks are sent in a tick to all guests together, as packing one takes
/// milliseconds.
const CHUNKS_A_TICK: usize = 2;
/// While as many bytes wait, no more chunks are sent, so that they do not pile up
/// for a slow connection.
const ENOUGH_UNSENT: usize = 256 * 1024;
/// The most changes of blocks in one message, so that it is never too large.
const MOST_CHANGES: usize = 1024;

/// How many inputs of a guest are kept for the ticks to come, and how many ticks
/// their body waits for one that is late.
const MOST_INPUTS: u32 = 8;
/// How many ticks there are at most from one time a guest is told the time of day to
/// the next.
const WORLD_EVERY: u32 = 100;
/// For how many ticks with an input a body may wait one tick.
const STEADY: u32 = 20;

/// How long a guest may stay in `state`, or in [`State::Playing`] send nothing.
fn time_limit(state: State) -> Duration {
    let seconds = match state {
        State::Connected => 5,
        State::Hello | State::SignIn => 5 * 60,
        State::Packs => 30,
        State::Joining => 60,
        State::Playing => 15,
    };
    Duration::from_secs(seconds)
}

/// How fast messages of one sort come.
#[derive(Debug, Default)]
struct Pace {
    /// How many came of late, less those that `rate` has allowed since.
    count: f32,
    last: Duration,
}

impl Pace {
    /// Notes a message, of which `rate` may come in a second and `burst` at once. Says
    /// whether to listen to it; the error is that it is far too many, as many again
    /// beyond those.
    fn note(&mut self, rate: f32, burst: f32, now: Duration) -> Result<bool, ErrorCode> {
        let passed = now.saturating_sub(self.last).as_secs_f32();
        self.count = (self.count - rate * passed).max(0.0) + 1.0;
        self.last = now;
        if self.count > 2.0 * burst {
            return Err(ErrorCode::TooFast);
        }
        Ok(self.count <= burst)
    }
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

/// Lets others into the world that is played. When it is removed or another takes
/// its place, its guests are told and leave the world.
#[derive(Resource, Debug)]
#[component(on_insert = open_world, on_discard = send_everybody_away)]
pub struct Host {
    /// What it is called.
    name: String,
    /// The name the player whose world it is plays under. A server has none.
    username: Option<Username>,
    pub entry: Entry,
    id: [u8; 16],
    door: Option<Door>,
    pub(super) guests: VecDeque<Guest>,
    pub(super) kinds: Kinds,
    /// What tells its content from that of another game.
    digest: Digest,
    /// How often a guest was sent chunks.
    turn: u64,
    /// The guests the others were told of, by name.
    there: Vec<(Username, Entity)>,
    /// Which addresses failed to join, and when.
    failed: Vec<(IpAddr, Duration)>,
    /// What its guests are told when it is no more.
    ends_by: ErrorCode,
}

/// Somebody who has come to the host.
#[derive(Debug)]
pub(super) struct Guest {
    pub(super) link: HostLink,
    state: State,
    /// When that state began, or in [`State::Playing`] when they last sent
    /// something.
    since: Duration,
    reliable: Pace,
    input: Pace,
    chat: Pace,
    /// What they ask to enter with, while their password is checked.
    entering: Option<(Enter, Check)>,
    /// Their sign-in while it goes on, and what came of it: the account, and the token that
    /// keeps them signed in.
    signing: Option<Signing>,
    account: Option<(AccountId, Option<Secret<Digest>>)>,
    /// Who they are, once they are let in, and the entity that is theirs.
    player: Option<(Username, Entity)>,
    /// What their character is kept under.
    saved_as: String,
    /// The view distance they wish for, in chunks.
    pub(super) view_distance: u16,
    /// How many of the host's kinds they know.
    known_kinds: usize,
    /// The chunks they were sent.
    land: HashSet<IVec2>,
    /// The revision of the land they were sent last.
    revision: u32,
    /// The input for the ticks to come, by their numbers.
    inputs: BTreeMap<u64, Moves>,
    /// The tick of the last input their body was moved by.
    handled: u64,
    /// How long their body may wait for input, [`STEADY`] for each tick.
    patience: u32,
    /// How they were told they are.
    vitals: Option<Vitals>,
    /// What they were told holds for the world and for them in it.
    world: Option<(Difficulty, GameMode)>,
    /// The others and what moves, as far as they were told of it.
    others: HashMap<EntityId, others::Known>,
    /// The lying items they were told of.
    items: HashMap<EntityId, items::Told>,
    /// What they were told of their slots.
    pub(super) slots: Told,
    /// The turn in which they were last sent chunks.
    served: u64,
}

/// A player who is let in and not in the world yet, as they will enter it.
#[derive(Component)]
struct Newcomer {
    body: Body,
    mode: GameMode,
    saved: SavedPlayer,
}

impl Host {
    /// Lets others on the local network into the world of `username`, who have to
    /// enter `password` if there is one. The game's certificate is kept in the data
    /// folder `folder`.
    pub fn open_to_network(
        username: Username,
        password: Option<Password>,
        folder: Option<&Path>,
    ) -> io::Result<Self> {
        let kept = folder.map(Certificate::kept_in).and_then(Result::ok);
        let certificate = kept.map_or_else(Certificate::new, Ok)?;
        let at = |port| {
            let any = (Ipv4Addr::UNSPECIFIED, port).into();
            Self::open(username.clone(), any, &certificate)
        };
        // Another game on this computer may have taken the port.
        let host = at(DEFAULT_PORT).or_else(|_| at(0))?;
        Ok(host.asking_for(password))
    }

    /// The same host, who lets in only those who enter `password`, if there is one.
    pub(super) fn asking_for(mut self, password: Option<Password>) -> Self {
        self.entry.lock = password.map(Lock::Password);
        self
    }

    /// A server called `name` at `port`, whom everybody can reach. It lets in whom
    /// `entry` says and has no player of its own.
    pub fn serve(
        name: String,
        port: u16,
        entry: Entry,
        certificate: &Certificate,
    ) -> io::Result<Self> {
        let any = (Ipv4Addr::UNSPECIFIED, port).into();
        Self::new(name, None, entry).behind(any, certificate, false)
    }

    /// Lets others into the world of `username` at `address`, who know it again by
    /// `certificate`.
    pub fn open(
        username: Username,
        address: SocketAddr,
        certificate: &Certificate,
    ) -> io::Result<Self> {
        Self::closed(username).behind(address, certificate, true)
    }

    fn behind(mut self, at: SocketAddr, certificate: &Certificate, near: bool) -> io::Result<Self> {
        self.id.copy_from_slice(&certificate.fingerprint()[..16]);
        self.door = Some(Door::open(at, certificate, near)?);
        Ok(self)
    }

    /// A host nobody can come to over the network.
    pub(super) fn closed(username: Username) -> Self {
        let name = username.as_str().to_owned();
        Self::new(name, Some(username), Entry::of_most(MOST_PLAYERS))
    }

    pub(super) fn new(name: String, username: Option<Username>, entry: Entry) -> Self {
        Self {
            name,
            username,
            entry,
            id: [0; 16],
            door: None,
            guests: VecDeque::new(),
            kinds: Kinds::of_content(),
            digest: content_digest(),
            turn: 0,
            there: Vec::new(),
            failed: Vec::new(),
            ends_by: ErrorCode::Closed,
        }
    }

    /// Where others can come to it, if they can.
    pub fn address(&self) -> Option<SocketAddr> {
        self.door.as_ref()?.address().ok()
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn has_password(&self) -> bool {
        self.entry.lock.is_some()
    }

    /// Takes in the connection `link`, unless its address has failed too often.
    pub(super) fn welcome(&mut self, link: HostLink, now: Duration) {
        let guest = Guest {
            link,
            state: State::Connected,
            since: now,
            reliable: default(),
            input: default(),
            chat: default(),
            entering: None,
            signing: None,
            account: None,
            player: None,
            saved_as: String::new(),
            view_distance: 0,
            known_kinds: 0,
            land: default(),
            revision: 0,
            inputs: default(),
            handled: 0,
            patience: MOST_INPUTS * STEADY,
            vitals: None,
            world: None,
            others: default(),
            items: default(),
            slots: default(),
            served: 0,
        };
        if self.fails_too_often(guest.link.address, now) {
            guest.tell_the_end(ErrorCode::TooFast);
        } else {
            self.guests.push_back(guest);
        }
    }

    /// The guest who is `player`.
    pub(super) fn guest_mut(&mut self, player: Entity) -> Option<&mut Guest> {
        self.guests.iter_mut().find(|guest| guest.is(player))
    }

    /// The players who are in the world or on their way into it: the host, if one plays,
    /// who has no entity here, and then each guest.
    pub fn players(&self) -> impl Iterator<Item = (&Username, Option<Entity>)> {
        let guests = self.guests.iter().filter_map(|guest| guest.player.as_ref());
        let guests = guests.map(|(name, player)| (name, Some(*player)));
        let own = self.username.iter().map(|name| (name, None));
        own.chain(guests)
    }

    /// How its world is shared now.
    fn shared(&self) -> SharedWorld {
        match self.names().next() {
            Some(_) => SharedWorld::Hosted,
            None => SharedWorld::Empty,
        }
    }

    /// The guests who are in the world.
    fn playing(&self) -> impl Iterator<Item = &Guest> {
        (self.guests.iter()).filter(|guest| guest.state == State::Playing)
    }

    /// The names nobody else can have now.
    fn names(&self) -> impl Iterator<Item = &Username> {
        self.players().map(|(name, _)| name)
    }

    /// What it says of its world, which is called `world_name`.
    pub(super) fn info(&self, world_name: &str) -> ServerInfo {
        let Versions { protocol, game } = own_versions();
        ServerInfo {
            protocol,
            game,
            server: self.id,
            server_name: short(&self.name),
            world_name: short(world_name),
            players: self.names().count() as u16,
            most_players: self.entry.most_players as u16,
            password_needed: self.has_password(),
            identity: match self.entry.sign_in {
                Some(_) => Identity::SignIn,
                None => Identity::Username,
            },
            methods: self.methods(),
        }
    }

    fn methods(&self) -> Methods {
        let sign_in = self.entry.sign_in.as_ref();
        sign_in.map_or_else(default, SignIn::methods)
    }

    /// Where a sign-in service has to send the browser of a player back to, whose game most
    /// often listens at this port.
    pub fn way_back(&self) -> String {
        way_back(DEFAULT_PORT, &self.id)
    }

    /// Which guest has come from `account` before.
    fn guest_of(&self, account: Option<AccountId>) -> Option<usize> {
        let account = account?;
        let is_of = |guest: &Guest| guest.player.is_some() && guest.account_id() == Some(account);
        self.guests.iter().position(is_of)
    }

    /// The name a guest who asks for `enter` gets, or why they are not let in. Their
    /// password may be the `right` one.
    fn admit(
        &self,
        enter: &Enter,
        right: bool,
        account: Option<AccountId>,
    ) -> Result<Username, ErrorCode> {
        let name = Username::new(enter.username.as_str()).ok_or(ErrorCode::NameInvalid)?;
        if !right {
            return Err(ErrorCode::Password);
        }
        self.entry.admits(&name, account)?;
        // Whoever has signed in takes the place they have from another computer.
        let before = self.guest_of(account);
        if before.is_none() && self.names().any(|other| other.key() == name.key()) {
            return Err(ErrorCode::NameInUse);
        }
        if self.names().count() - usize::from(before.is_some()) >= self.entry.most_players {
            return Err(ErrorCode::Full);
        }
        Ok(name)
    }

    /// Whether `address` has failed to join too often of late.
    fn fails_too_often(&mut self, address: Option<IpAddr>, now: Duration) -> bool {
        (self.failed).retain(|(_, at)| now.saturating_sub(*at) < MINUTE);
        let of_address = self.failed.iter().filter(|(who, _)| Some(*who) == address);
        of_address.count() >= FAILURES
    }
}

impl Guest {
    fn is(&self, player: Entity) -> bool {
        self.entity() == Some(player)
    }

    /// The entity that is theirs, once they are let in.
    pub(super) fn entity(&self) -> Option<Entity> {
        self.player.as_ref().map(|(_, player)| *player)
    }

    fn account_id(&self) -> Option<AccountId> {
        self.account.as_ref().map(|(id, _)| *id)
    }

    fn go_on_to(&mut self, state: State, now: Duration) {
        self.state = state;
        self.since = now;
    }

    /// Sends `message`, after the names of those of the `kinds` they do not know
    /// yet.
    pub(super) fn tell(&mut self, kinds: &Kinds, message: &ServerMessage) {
        for (number, id) in kinds.ids().iter().enumerate().skip(self.known_kinds) {
            self.link.send(&ServerMessage::KindAdded(KindAdded {
                kind: Kind(number as u16),
                id: id.clone(),
            }));
        }
        self.known_kinds = kinds.ids().len();
        self.link.send(message);
    }

    /// The revision of the next land they are sent.
    fn next_revision(&mut self) -> u32 {
        self.revision += 1;
        self.revision
    }

    /// Keeps the input for the ticks to come.
    fn note_input(&mut self, input: &Input) {
        let before = (1..).zip(input.before.iter());
        let before = before.filter_map(|(ago, moves)| Some((input.tick.checked_sub(ago)?, moves)));
        for (tick, moves) in before.chain([(input.tick, &input.now)]) {
            if tick > self.handled {
                self.inputs.insert(tick, forms::moves(moves));
            }
        }
        while self.inputs.len() > MOST_INPUTS as usize {
            self.inputs.pop_first();
        }
    }

    /// How `body`, which is theirs, moves in this tick. `None` while it waits for
    /// input that may only be late. It never moves faster than the ticks pass.
    fn next_moves(&mut self, body: &Body) -> Option<Moves> {
        if let Some((tick, moves)) = self.inputs.pop_first() {
            self.handled = tick;
            self.patience = (self.patience + 1).min(MOST_INPUTS * STEADY);
            return Some(moves);
        }
        if let Some(patience) = self.patience.checked_sub(STEADY) {
            self.patience = patience;
            return None;
        }
        Some(Moves {
            yaw: body.yaw,
            pitch: body.pitch,
            ..default()
        })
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

/// What a guest is told of the world, and what lets them into it.
#[derive(SystemParam)]
struct Game<'w, 's> {
    commands: Commands<'w, 's>,
    open: Option<Res<'w, OpenWorld>>,
    distances: Res<'w, DistanceSettings>,
    packs: Option<Res<'w, PacksInUse>>,
    log: Option<ResMut<'w, MessageLog>>,
}

/// Whether `player` is still a guest: they may have left in the same frame, or
/// the host ended. One who is not is taken away.
fn is_guest(world: &mut World, player: Entity) -> bool {
    let has_them = |host: &Host| host.guests.iter().any(|guest| guest.is(player));
    let is_guest = world.get_resource::<Host>().is_some_and(has_them);
    if !is_guest {
        world.commands().entity(player).try_despawn();
    }
    is_guest
}

/// Tells `player`, who is kept as `saved_as`, of the world and how they will be in it: as
/// they last left it. It is a command, so that whoever left in the same frame has
/// been kept by then.
fn prepare(world: &mut World, player: Entity, saved_as: &str) {
    if !is_guest(world, player) {
        return;
    }
    let saved = world.resource::<SavedPlayers>().0.get(saved_as);
    let saved = saved.cloned().unwrap_or_default();
    let start = || Body::at(world.resource::<MadeWorld>().start_feet(), 0.0);
    let body = saved.place.map_or_else(start, PlayerPlace::body);
    let mode = world.resource::<WorldMode>().0;
    let state = world_state(world, &saved, &body, mode);
    let mut host = world.resource_mut::<Host>();
    let digest = host.digest;
    let kinds = List::new(host.kinds.ids().to_vec()).unwrap_or_default();
    let Some(guest) = host.guest_mut(player) else {
        return;
    };
    let Some(state) = state else {
        guest.tell_the_end(ErrorCode::Internal);
        return;
    };
    guest.known_kinds = kinds.len();
    let content = Content { kinds, digest };
    guest.link.send(&ServerMessage::Content(content));
    guest.link.send(&ServerMessage::WorldState(state));
    let coming = (NeedsLand(body.feet), Newcomer { body, mode, saved });
    world.commands().entity(player).insert(coming);
}

/// The world as somebody enters it who is like `saved`, has the body `body` and
/// plays in `mode`; `None` if no message can tell of them.
fn world_state(
    world: &mut World,
    saved: &SavedPlayer,
    body: &Body,
    mode: GameMode,
) -> Option<WorldState> {
    let time = world.get_resource::<PlayTime>().copied();
    let time = time.unwrap_or_default();
    let difficulty = world.get_resource::<Difficulty>().copied();
    let mut own = world.query_filtered::<Entity, With<LocalPlayer>>();
    let own = own.iter(world).next();

    let mut host = world.resource_mut::<Host>();
    let own = host.username.as_ref().zip(own);
    let entered = host.playing().filter_map(|guest| guest.player.as_ref());
    let players = entered.map(|(name, player)| (name, *player)).chain(own);
    let players = players.map(|(name, player)| Present {
        player: EntityId(player.to_bits()),
        username: short(name.as_str()),
    });
    let players = List::new(players.collect())?;
    Some(WorldState {
        tick: time.now(),
        time_of_day: time.time_of_day(),
        difficulty: difficulty.unwrap_or_default(),
        game_mode: mode,
        body: body_state(body)?,
        health: HealthPoints::new(saved.vitals.health.points)?,
        hunger: saved.vitals.hunger.points,
        air: saved.vitals.air.units,
        slots: slots(&saved.inventory, &mut host.kinds),
        selected: Within::new(saved.inventory.selected() as u32)?,
        waypoints: default(),
        players,
    })
}

/// Puts `player`, called `name` and kept as `saved_as`, into the world. It comes after [`prepare`].
fn enter(world: &mut World, player: Entity, name: Username, saved_as: String) {
    if !is_guest(world, player) {
        return;
    }
    let Some(Newcomer { body, mode, saved }) = world.entity_mut(player).take() else {
        return;
    };
    let mut commands = world.commands();
    let mut entity = commands.entity(player);
    enter_world(&mut entity, body, saved.vitals, mode);
    entity.insert((
        (name, SavedAs(saved_as)),
        saved.inventory,
        Rest(saved.rest),
        SentMoves::default(),
    ));
    entity.remove::<NeedsLand>();
}

/// The bodies of the guests move as their games say.
fn steer(mut host: ResMut<Host>, mut bodies: Query<(&Body, &mut SentMoves)>) {
    for guest in &mut host.guests {
        let player = guest.entity().map(|player| bodies.get_mut(player));
        if let Some(Ok((body, mut moves))) = player {
            moves.0 = guest.next_moves(body);
        }
    }
}

/// Tells each guest of who and what moves and lies on the land they have.
fn tell_others(
    mut host: ResMut<Host>,
    time: Res<PlayTime>,
    movers: Movers,
    bodies: Query<&Body>,
    world: Option<Res<MadeWorld>>,
) {
    let lying = world.as_ref().map_or(&[][..], |world| world.items());
    let Host {
        guests,
        kinds,
        username,
        ..
    } = &mut *host;
    let movers = movers.describe(username.as_ref(), kinds);
    for guest in guests {
        // Whoever is still on the way into the world sees nobody yet.
        let Some((own, body)) = guest
            .entity()
            .and_then(|own| Some((own, bodies.get(own).ok()?)))
        else {
            continue;
        };
        let own = EntityId(own.to_bits());
        let near = movers.iter().filter(|(_, moved)| {
            let chunk = chunk_of_feet(moved.position.get());
            own != moved.entity && guest.land.contains(&chunk)
        });
        let near = near.collect();
        let mut says = others::tell(&mut guest.others, near, body.feet, time.now());
        let sees = |chunk| guest.land.contains(&chunk);
        let items = items::tell(&mut guest.items, lying, sees, kinds, time.now());
        says.extend(items);
        for message in says {
            guest.tell(kinds, &message);
        }
    }
}

type Feeling = (
    &'static Body,
    &'static Health,
    &'static PlayerHunger,
    &'static PlayerAir,
    &'static Burning,
    &'static Poisoning,
    (Option<&'static Eating>, Option<&'static Sleeping>),
    Option<&'static BedSpawn>,
);

/// Tells each guest where they are after the tick, and how they are when that has
/// changed.
fn tell_own(mut host: ResMut<Host>, players: Query<Feeling>) {
    for guest in &mut host.guests {
        let player = guest.entity().map(|player| players.get(player));
        let Some(Ok((body, health, hunger, air, burning, poisoning, (eating, sleeping), bed))) =
            player
        else {
            continue;
        };
        if let Some(body) = body_state(body) {
            let last_input = guest.handled;
            let body = OwnBody { last_input, body };
            guest.link.send(&ServerMessage::OwnBody(body));
        }
        let effects = [
            (AilmentKind::Burning, burning.left),
            (AilmentKind::Poisoned, poisoning.left),
            (AilmentKind::Eating, eating.map_or(0, Eating::left)),
            (AilmentKind::Sleeping, sleeping.map_or(0, Sleeping::left)),
        ];
        let effects = effects.into_iter().filter(|(_, left)| *left > 0);
        let effects = effects.map(|(what, ticks_left)| Ailment { what, ticks_left });
        let vitals = HealthPoints::new(health.points).map(|health| Vitals {
            health,
            hunger: hunger.points,
            saturation: hunger.saturation,
            air: air.units,
            has_bed: bed.is_some_and(|bed| bed.bed().is_some()),
            effects: List::new(effects.collect()).unwrap_or_default(),
        });
        if vitals != guest.vitals {
            if let Some(vitals) = &vitals {
                guest.link.send(&ServerMessage::Vitals(vitals.clone()));
            }
            guest.vitals = vitals;
        }
    }
}

/// The message with what the player called `name` has written.
fn said(name: &Username, text: &ChatText) -> ServerMessage {
    ServerMessage::Message(protocol::Message {
        from: Some(short(name.as_str())),
        words: Words::Plain(short(text.as_str())),
    })
}

/// The host writes to the guests, and reads it too.
fn talk(host: Res<Host>, mut says: MessageReader<Said>, log: Option<ResMut<MessageLog>>) {
    let (Some(mut log), Some(own)) = (log, &host.username) else {
        return;
    };
    for Said(text) in says.read() {
        if let Some(text) = ChatText::new(text) {
            let said = said(own, &text);
            host.playing().for_each(|guest| guest.link.send(&said));
            log.post_from(own.as_str(), text.as_str());
        }
    }
}

/// Tells everybody who has come into the world and who has left it.
fn tell_who_is_there(mut host: ResMut<Host>, log: Option<ResMut<MessageLog>>) {
    let now = host.playing().filter_map(|guest| guest.player.clone());
    let now: Vec<_> = now.collect();
    if now == host.there {
        return;
    }
    let before = std::mem::replace(&mut host.there, now.clone());
    let left = before.iter().filter(|it| !now.contains(it));
    let came = now.iter().filter(|it| !before.contains(it));
    let left = left.map(|it| (it, Players::Left as fn(Present) -> Players));
    let came = came.map(|it| (it, Players::Joined as fn(Present) -> Players));
    let mut log = log;
    for ((name, player), what) in left.chain(came) {
        let players = what(Present {
            player: EntityId(player.to_bits()),
            username: short(name.as_str()),
        });
        if let Some(log) = &mut log {
            log.post(news_of(&players));
        }
        let others = host.playing().filter(|guest| !guest.is(*player));
        let message = ServerMessage::Players(players);
        others.for_each(|guest| guest.link.send(&message));
    }
}

/// What a player reads when another one comes or goes.
pub(super) fn news_of(players: &Players) -> String {
    match players {
        Players::Joined(it) => format!("{} joined the world.", it.username.as_str()),
        Players::Left(it) => format!("{} left the world.", it.username.as_str()),
    }
}

/// Passes the messages of the game to the guests they are for.
fn tell_messages(
    host: Option<ResMut<Host>>,
    mut told: MessageReader<ToldAway>,
    log: Option<Res<MessageLog>>,
    mut passed: Local<u64>,
) {
    let from = *passed;
    let messages = log.iter().flat_map(|log| log.messages());
    let new = messages.filter(|message| message.id >= from);
    let new: Vec<_> = new.collect();
    *passed = new.last().map_or(from, |message| message.id + 1);
    let Some(mut host) = host else { return };
    for message in new.iter().filter(|message| message.for_everyone) {
        let words = Words::Plain(short(&message.text));
        let message = ServerMessage::Message(protocol::Message { from: None, words });
        host.playing().for_each(|guest| guest.link.send(&message));
    }
    for ToldAway { player, text } in told.read() {
        if let Some(guest) = host.guest_mut(*player) {
            let words = Words::Plain(short(text));
            let message = protocol::Message { from: None, words };
            guest.link.send(&ServerMessage::Message(message));
        }
    }
}

/// Tells the guests the time of day, the difficulty and their game mode when they
/// change, and now and then in any case, as a guest's game may lose ticks.
fn tell_world(
    mut host: ResMut<Host>,
    time: Res<PlayTime>,
    difficulty: Option<Res<Difficulty>>,
    modes: Query<&GameMode>,
    mut before: Local<u32>,
) {
    let now = time.time_of_day();
    let jumped = now != (*before + 1) % day().lasts;
    *before = now;
    let due = jumped || now.is_multiple_of(WORLD_EVERY);
    let difficulty = difficulty.map_or_else(default, |difficulty| *difficulty);
    for guest in &mut host.guests {
        let mode = guest.entity().and_then(|player| modes.get(player).ok());
        let Some(&game_mode) = mode.filter(|_| guest.state == State::Playing) else {
            continue;
        };
        let world = Some((difficulty, game_mode));
        if due || guest.world != world {
            guest.world = world;
            guest.link.send(&ServerMessage::World(protocol::World {
                time_of_day: now,
                difficulty,
                game_mode,
            }));
        }
    }
}

/// Sends the guests what has changed in the land they have.
fn send_changes(mut host: ResMut<Host>, world: Option<ResMut<MadeWorld>>) {
    let Some(mut world) = world else { return };
    let mut changed: HashMap<IVec2, Vec<IVec3>> = HashMap::new();
    // To note what changed changes nothing that is drawn.
    for place in world.bypass_change_detection().take_changes() {
        let place = place.into();
        (changed.entry(BlockWorld::chunk_of(place)).or_default()).push(place);
    }
    let Host { guests, kinds, .. } = &mut *host;
    for guest in guests {
        guest.send_changes(&world, &changed, kinds);
    }
}

/// Sends the guests the land around them as it is made.
fn send_land(
    mut host: ResMut<Host>,
    world: Option<Res<MadeWorld>>,
    distances: Res<DistanceSettings>,
    places: Query<AnyOf<(&Body, &NeedsLand)>>,
) {
    let Some(world) = world else { return };
    let Host {
        guests,
        kinds,
        turn,
        ..
    } = &mut *host;
    let mut left = CHUNKS_A_TICK;
    // Whoever has waited longest for a chunk comes first.
    let mut guests: Vec<&mut Guest> = guests.iter_mut().collect();
    guests.sort_by_key(|guest| guest.served);
    for guest in guests {
        // Land is made for them once they were told of the world.
        let place = guest.entity().and_then(|player| places.get(player).ok());
        let feet = place.and_then(|(body, coming)| {
            body.map(|body| body.feet).or(coming.map(|coming| coming.0))
        });
        let Some(feet) = feet else { continue };
        let view = u32::from(guest.view_distance).min(distances.view.chunks() as u32);
        let before = left;
        guest.send_land(&world, (chunk_of_feet(feet), view), kinds, &mut left);
        if left < before {
            *turn += 1;
            guest.served = *turn;
        }
    }
}

impl Guest {
    /// Sends them the places that `changed`, by their chunk, in the land they have.
    fn send_changes(
        &mut self,
        world: &MadeWorld,
        changed: &HashMap<IVec2, Vec<IVec3>>,
        kinds: &mut Kinds,
    ) {
        for (&at, places) in changed {
            let Some(chunk) = ChunkPlace::new(at).filter(|_| self.land.contains(&at)) else {
                continue;
            };
            for places in places.chunks(MOST_CHANGES) {
                let changes = List::new(changes(world, places, kinds)).unwrap_or_default();
                let revision = self.next_revision();
                let blocks = Blocks {
                    chunk,
                    revision,
                    changes,
                };
                self.tell(kinds, &ServerMessage::Blocks(blocks));
            }
        }
    }

    /// Sends them the land within `view` chunks around the chunk `centre`: which of
    /// it is out of reach, and at most as many new chunks as are `left`, the nearest
    /// first.
    fn send_land(
        &mut self,
        world: &MadeWorld,
        (centre, view): (IVec2, u32),
        kinds: &mut Kinds,
        left: &mut usize,
    ) {
        let mut wanted = chunks_around(centre, DistanceSettings::of_view(view));
        let around: HashSet<IVec2> = wanted.iter().copied().collect();
        let gone: Vec<IVec2> = self.land.difference(&around).copied().collect();
        for chunk in gone {
            self.land.remove(&chunk);
            if let Some(chunk) = ChunkPlace::new(chunk) {
                let revision = self.next_revision();
                let gone = ChunkGone { chunk, revision };
                self.link.send(&ServerMessage::ChunkGone(gone));
            }
        }
        wanted.retain(|chunk| world.is_made(*chunk) && !self.land.contains(chunk));
        wanted.sort_by_key(|chunk| nearness(*chunk, &[centre]));
        for at in wanted.into_iter().take(*left) {
            if self.link.unsent() >= ENOUGH_UNSENT {
                break;
            }
            if let Some(chunk) = ChunkPlace::new(at)
                && let Some(land) = pack(world, at, kinds)
            {
                *left -= 1;
                self.land.insert(at);
                let revision = self.next_revision();
                let chunk = Chunk {
                    chunk,
                    revision,
                    land,
                };
                self.tell(kinds, &ServerMessage::Chunk(chunk));
            }
        }
    }
}

impl Host {
    /// Lets `guest`, whose password may be the `right` one, in or tells them why not.
    fn let_in(
        &mut self,
        guest: &mut Guest,
        right: bool,
        now: Duration,
        game: &mut Game,
    ) -> Result<(), Option<ErrorCode>> {
        let Some((enter, _)) = guest.entering.take() else {
            return Ok(());
        };
        let account = guest.account_id();
        let admitted = self.admit(&enter, right, account).and_then(|name| {
            let accounts = self.entry.sign_in.as_mut().map(|it| &mut it.accounts);
            let saved_as = match accounts.zip(account) {
                Some((accounts, id)) => accounts.give(id, &name).map_err(|error| {
                    error!("the accounts cannot be kept: {error}");
                    ErrorCode::Internal
                })?,
                None => name.key(),
            };
            Ok((name, saved_as))
        });
        let name = match admitted {
            Ok((name, saved_as)) => {
                guest.saved_as = saved_as;
                name
            }
            Err(code) => {
                let address = guest.link.address;
                self.failed.extend(address.map(|address| (address, now)));
                guest.refuse(code, Details::Nothing);
                return Ok(());
            }
        };
        if let Some(before) = self.guest_of(account)
            && let Some(before) = self.guests.remove(before)
        {
            let text = short("You have joined from elsewhere.");
            let code = ErrorCode::Kicked;
            let closing = ServerMessage::Closing(Closing { code, text });
            before.link.send(&closing);
            // They are kept as they are now before they come in again.
            if let Some(player) = before.entity() {
                game.commands.entity(player).try_despawn();
            }
        }
        let ticks_per_second =
            Within::new(TICKS_PER_SECOND as u32).ok_or(Some(ErrorCode::Internal))?;
        let world = DespawnOnExit(AppState::InGame);
        let player = game.commands.spawn(world).id();
        let farthest = game.distances.view.chunks() as u16;
        guest.link.send(&ServerMessage::Admitted(Admitted {
            player: EntityId(player.to_bits()),
            username: enter.username,
            view_distance: enter.view_distance.min(farthest),
            ticks_per_second,
        }));
        let packs = game.packs.as_ref();
        let packs = packs.map_or_else(default, |packs| packs.0.clone());
        guest
            .link
            .send(&ServerMessage::PackList(PackList { packs }));
        guest.player = Some((name, player));
        guest.view_distance = enter.view_distance;
        guest.go_on_to(State::Packs, now);
        Ok(())
    }

    /// The sign-in of `guest` has gone on by `step`.
    fn sign_in(&mut self, guest: &mut Guest, step: Result<Step, Failed>, now: Duration) {
        match step {
            Ok(Step::Page(address)) => {
                let seconds = time_limit(State::SignIn).as_secs() as u32;
                let page = SignInPage { address, seconds };
                guest.link.send(&ServerMessage::SignInPage(page));
                guest.go_on_to(State::SignIn, now);
            }
            Ok(Step::Known(account)) => {
                guest.signing = None;
                guest.account = Some((account, None));
                guest.link.send(&ServerMessage::SignedIn(SignedIn {}));
                guest.go_on_to(State::Hello, now);
            }
            Err(failed) => {
                warn!("somebody could not sign in: {failed}");
                guest.signing = None;
                let address = guest.link.address;
                self.failed.extend(address.map(|address| (address, now)));
                guest.refuse(ErrorCode::SignInFailed, Details::Methods(self.methods()));
                guest.go_on_to(State::Hello, now);
            }
        }
    }

    /// Answers what `guest`, who is not among the guests meanwhile, has sent. The
    /// error is that they go, with what they are still to be told.
    fn answer(
        &mut self,
        guest: &mut Guest,
        now: Duration,
        game: &mut Game,
    ) -> Result<(), Option<ErrorCode>> {
        for _ in 0..MOST_WAITING {
            if let Some((_, check)) = &mut guest.entering {
                let Some(right) = check.answer() else { break };
                self.let_in(guest, right, now, game)?;
            }
            if let Some(signing) = &mut guest.signing {
                match signing.go_on() {
                    Some(step) => self.sign_in(guest, step, now),
                    None if signing.is_asking() => break,
                    None => {}
                }
            }
            let Some(message) = guest.link.receive(guest.state) else {
                break;
            };
            let message = message.map_err(|over| match over {
                Over::Gone => None,
                Over::Bad(bad) => {
                    debug!("a guest is sent away: {bad}");
                    Some(ErrorCode::BadMessage)
                }
            })?;
            if guest.state == State::Playing {
                guest.since = now;
            }
            let heard = match message.rule().channel {
                Channel::Motion => guest.input.note(INPUT_RATE, 2.0 * INPUT_RATE, now),
                Channel::Control | Channel::Bulk => {
                    guest.reliable.note(RELIABLE_RATE, 2.0 * RELIABLE_RATE, now)
                }
            };
            if !heard? {
                continue;
            }
            match message {
                ClientMessage::Hello(hello) => {
                    // Only the same build can join until the protocol has a
                    // version (`PROTOCOL.md`, Versions).
                    let own = own_versions();
                    if (hello.protocol, &hello.game) != (own.protocol, &own.game) {
                        guest.refuse(ErrorCode::Version, Details::Versions(own));
                        return Err(None);
                    }
                    let world_name = game.open.as_ref().map_or("", |open| &open.name);
                    let info = ServerMessage::ServerInfo(self.info(world_name));
                    guest.link.send(&info);
                    guest.go_on_to(State::Hello, now);
                }
                ClientMessage::Enter(enter) => {
                    let address = guest.link.address;
                    if self.fails_too_often(address, now) {
                        return Err(Some(ErrorCode::TooFast));
                    }
                    if self.entry.sign_in.is_some() && guest.account.is_none() {
                        let methods = Details::Methods(self.methods());
                        guest.refuse(ErrorCode::SignInRequired, methods);
                        continue;
                    }
                    let check = self.entry.check(enter.password.as_ref());
                    guest.entering = Some((enter, check));
                }
                ClientMessage::PacksReady(_) => {
                    if let Some(place) = &guest.link.place {
                        place.free();
                    }
                    if let Some(player) = guest.entity() {
                        let saved_as = guest.saved_as.clone();
                        (game.commands)
                            .queue(move |world: &mut World| prepare(world, player, &saved_as));
                    }
                    guest.go_on_to(State::Joining, now);
                }
                ClientMessage::Ready(_) => {
                    if let Some((name, player)) = guest.player.clone() {
                        let saved_as = guest.saved_as.clone();
                        (game.commands)
                            .queue(move |world: &mut World| enter(world, player, name, saved_as));
                    }
                    guest.go_on_to(State::Playing, now);
                    if let (Some(sign_in), Some((id, token))) =
                        (&mut self.entry.sign_in, &mut guest.account)
                    {
                        match sign_in.accounts.renew(*id, token.as_ref()) {
                            Ok(new) => {
                                let token = token.insert(new).clone();
                                let told = ServerMessage::ResumeToken(ResumeToken { token });
                                guest.link.send(&told);
                            }
                            Err(error) => error!("the accounts cannot be kept: {error}"),
                        }
                    }
                }
                ClientMessage::Input(input) => guest.note_input(&input),
                ClientMessage::Chat(Chat { sequence, text }) => {
                    let heard = guest.chat.note(CHAT_RATE, CHAT_BURST, now)?;
                    let from = guest.player.as_ref().filter(|_| heard);
                    guest.link.send(&match from {
                        Some((name, _)) => {
                            let said = said(name, &text);
                            self.playing().for_each(|other| other.link.send(&said));
                            guest.link.send(&said);
                            if let Some(log) = &mut game.log {
                                log.post_from(name.as_str(), text.as_str());
                            }
                            ServerMessage::Done(Done { sequence })
                        }
                        None => {
                            let code = DenyCode::NotNow;
                            ServerMessage::Denied(Denied { sequence, code })
                        }
                    });
                }
                ClientMessage::Leave(_) => return Err(None),
                ClientMessage::Resume(Resume { token }) => {
                    let sign_in = self.entry.sign_in.as_ref();
                    let accounts = &sign_in.ok_or(Some(ErrorCode::BadMessage))?.accounts;
                    match accounts.signed_in(&token) {
                        Some(id) => {
                            guest.account = Some((id, Some(token)));
                            guest.link.send(&ServerMessage::SignedIn(SignedIn {}));
                        }
                        None => {
                            let methods = Details::Methods(self.methods());
                            guest.refuse(ErrorCode::SignInExpired, methods);
                        }
                    }
                }
                ClientMessage::SignInStart(SignInStart { method, port }) => {
                    if self.fails_too_often(guest.link.address, now) {
                        return Err(Some(ErrorCode::TooFast));
                    }
                    let sign_in = self.entry.sign_in.as_ref();
                    let sign_in = sign_in.ok_or(Some(ErrorCode::BadMessage))?;
                    match sign_in.service(method.as_str()) {
                        Some(service) => {
                            let signing = Signing::begin(service, port.get() as u16, self.id);
                            guest.signing = Some(signing.ok_or(Some(ErrorCode::Internal))?);
                        }
                        None => {
                            let methods = Details::Methods(self.methods());
                            guest.refuse(ErrorCode::SignInFailed, methods);
                        }
                    }
                }
                ClientMessage::SignInFinish(SignInFinish { code }) => {
                    let signing = guest.signing.take().and_then(|it| it.finish(code));
                    guest.signing = Some(signing.ok_or(Some(ErrorCode::BadMessage))?);
                }
                ClientMessage::SignOut(SignOut { sequence }) => {
                    let token = guest.account.as_mut().and_then(|(_, token)| token.take());
                    let sign_in = self.entry.sign_in.as_mut();
                    let signed_out = match sign_in.zip(token) {
                        Some((sign_in, token)) => sign_in.accounts.sign_out(&token),
                        None => Ok(()),
                    };
                    guest.link.send(&match signed_out {
                        Ok(()) => ServerMessage::Done(Done { sequence }),
                        Err(error) => {
                            error!("the accounts cannot be kept: {error}");
                            let code = DenyCode::NotNow;
                            ServerMessage::Denied(Denied { sequence, code })
                        }
                    });
                }
                // A wish. It is a command, as they enter the world by one.
                wish => {
                    if let Some(player) = guest.entity() {
                        (game.commands)
                            .queue(move |world: &mut World| deeds::answer(world, player, wish));
                    }
                }
            }
        }
        if now.saturating_sub(guest.since) > time_limit(guest.state) {
            return Err(Some(ErrorCode::Timeout));
        }
        if guest.link.unsent() > MOST_UNSENT {
            return Err(Some(ErrorCode::TooSlow));
        }
        Ok(())
    }
}

/// Lets in who has come, and answers everybody who is there.
fn serve(mut host: ResMut<Host>, mut game: Game, time: Res<Time<Real>>) {
    let now = time.elapsed();
    while let Some(arrival) = host.door.as_mut().and_then(Door::accept) {
        match arrival {
            Ok(link) => host.welcome(link, now),
            Err(address) => host.failed.push((address, now)),
        }
    }
    for _ in 0..host.guests.len() {
        let Some(mut guest) = host.guests.pop_front() else {
            break;
        };
        let Err(told) = host.answer(&mut guest, now, &mut game) else {
            host.guests.push_back(guest);
            continue;
        };
        // Whoever ends before joining has failed to join. Who only asks what the
        // server is has not, and who is too fast is counted already.
        let failed = match guest.state {
            State::Hello => told.is_some_and(|code| code != ErrorCode::TooFast),
            State::Connected | State::SignIn | State::Packs => true,
            _ => false,
        };
        (host.failed).extend(guest.link.address.filter(|_| failed).map(|who| (who, now)));
        if let Some(code) = told {
            guest.tell_the_end(code);
        }
        // The save keeps them as they are now (`crate::save::players`).
        if let Some((_, player)) = guest.player {
            game.commands.entity(player).try_despawn();
        }
    }
}

/// From now on others can come to the world.
fn open_world(mut world: DeferredWorld, at: HookContext) {
    let shared = world.get::<Host>(at.entity).map(Host::shared);
    if let Some(shared) = shared {
        world.commands().insert_resource(shared);
    }
}

/// The world of a server moves on only while somebody is there or on the way into it.
fn rest_while_empty(host: Res<Host>, shared: Option<ResMut<SharedWorld>>) {
    if let Some(mut shared) = shared {
        shared.set_if_neq(host.shared());
    }
}

/// Tells the guests of a [`Host`] that is no more, and takes them out of the
/// world.
fn send_everybody_away(mut world: DeferredWorld, at: HookContext) {
    let Some(mut host) = world.get_mut::<Host>(at.entity) else {
        return;
    };
    let ends_by = host.ends_by;
    let guests = std::mem::take(&mut host.guests);
    if let Some(mut made) = world.get_resource_mut::<MadeWorld>() {
        made.bypass_change_detection().ignore_changes();
    }
    world.commands().remove_resource::<SharedWorld>();
    for guest in guests {
        guest.tell_the_end(ends_by);
        if let Some((_, player)) = guest.player {
            world.commands().entity(player).try_despawn();
        }
    }
}

/// Sends the guest who is `player` away. They can come again.
pub fn remove_player(world: &mut World, player: Entity) {
    send_away(world, player, ErrorCode::Kicked);
}

/// Ends the visit of `player`, if they are a guest, and tells them `why`.
pub fn send_away(world: &mut World, player: Entity, why: ErrorCode) {
    let Some(mut host) = world.get_resource_mut::<Host>() else {
        return;
    };
    if let Some(at) = host.guests.iter().position(|guest| guest.is(player))
        && let Some(guest) = host.guests.remove(at)
    {
        guest.tell_the_end(why);
        world.commands().entity(player).try_despawn();
    }
}

/// The host leaves the world or the server stops, so everybody has to leave.
fn leave(world: &mut World) -> Option<Host> {
    let mut host = world.get_resource_mut::<Host>()?;
    host.ends_by = match host.username {
        Some(_) => ErrorCode::HostLeft,
        None => ErrorCode::Stopping,
    };
    world.remove_resource()
}

/// The game ends: it waits for its guests to be told.
pub(crate) fn end(world: &mut World) {
    if let Some(door) = leave(world).and_then(|host| host.door) {
        door.finish();
    }
}

/// Answers the guests of the [`Host`], if there is one.
pub struct HostPlugin;

impl Plugin for HostPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<ToldAway>()
            .add_message::<Said>()
            .add_message::<BlockSound>()
            .add_message::<UseSoundAt>()
            .add_message::<CreatureDid>()
            .add_message::<PlayerDid>()
            .add_systems(
                Update,
                (
                    (
                        (serve, rest_while_empty).chain(),
                        sounds::tell,
                        talk,
                        tell_who_is_there.after(serve),
                    )
                        .distributive_run_if(resource_exists::<Host>),
                    tell_messages,
                ),
            )
            .add_systems(
                FixedUpdate,
                (
                    steer.before(PlayerMoves),
                    deeds::let_go.after(break_pointed::<MadeWorld>),
                    (tell_own, tell_world, tell_others, send_land).after(PlayerMoves),
                )
                    .distributive_run_if(resource_exists::<Host>)
                    .distributive_run_if(playing),
            )
            // In every frame, so that guests do not wait for a tick to see what they did.
            .add_systems(
                PostUpdate,
                (
                    send_changes,
                    (|| None)
                        .pipe(tell_slots)
                        .run_if(resource_exists::<BlockContents>),
                )
                    .distributive_run_if(resource_exists::<Host>)
                    .distributive_run_if(playing),
            )
            .add_systems(OnExit(AppState::InGame), |world: &mut World| {
                leave(world);
            })
            .add_systems(Last, end.run_if(on_message::<AppExit>));
    }
}

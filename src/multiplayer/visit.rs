//! The side of a connection that comes to somebody else's world (`PROTOCOL.md`,
//! States and Joining): it asks to be let in, goes through the steps of joining
//! and tells the player in plain words why it ended.
//!
//! The visit goes on while the resource [`Visit`] is there. Removing it cancels
//! joining, or leaves: a player who is in the world then returns to the main menu.
//! It starts there. Once the land around the player has come, the game enters the
//! world, which is [`SharedWorld::Visited`] then.

use std::collections::HashSet;
use std::io;
use std::path::Path;
use std::time::Duration;

use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::prelude::*;

use super::address::ServerAddress;
use super::asks::{self, Asks};
use super::certificate::KnownServers;
use super::forms;
use super::host::{news_of, own_versions};
use super::items;
use super::land::{Arrivals, content_digest};
use super::link::{GuestLink, MOST_WAITING, Over};
use super::network::{Met, connect};
use super::others::{Bodies, LEAP, Others};
use super::slots::{News, Shown, block_screen, show};
use super::sounds;
use super::walk::Walk;
use crate::app_state::{AppState, InGameOverlay, SharedWorld, moves_on};
use crate::combat::burning::Burning;
use crate::combat::damage::Health;
use crate::creatures::ToldCreatures;
use crate::day_night::{PlayTime, StartsAt};
use crate::inventory::Inventory;
use crate::messages::{MessageLog, Said};
use crate::modes::{GameMode, WorldMode};
use crate::mods::{Here, Mods, ServerPack};
use crate::player::air::PlayerAir;
use crate::player::breaking::seem_to_break;
use crate::player::death::Returned;
use crate::player::eating::Eating;
use crate::player::events::PlayerDid;
use crate::player::hitting::note_hit;
use crate::player::hunger::PlayerHunger;
use crate::player::input::{KeyPresses, PlayerInput};
use crate::player::local::{LocalPlayer, Own, OwnMut};
use crate::player::movement::Body;
use crate::player::pointing::update_pointed;
use crate::player::poisoning::Poisoning;
use crate::player::screens::{OpenScreen, Screens};
use crate::player::sleeping::Sleeping;
use crate::player::spawn::BedSpawn;
use crate::player::username::Username;
use crate::player::using::note_use;
use crate::player::view::PreviousFeet;
use crate::player::{EnterAt, EnterCarrying, EnterWith, Moves, PlayerMoves, Vitals};
use crate::protocol::{
    self, AilmentKind, BadMessage, ClientMessage, Details, Enter, EntityLook, ErrorCode, Hello,
    Identity, Leave, LeaveReason, PackId, PacksReady, Password, Ready, Refused, ScreenKind,
    ServerMessage, State, Text, Versions, Words, WorldState,
};
use crate::save::OpenWorld;
use crate::save::open_world::UnsavedWorld;
use crate::scripting::ScriptError;
use crate::scripting::content;
use crate::scripting::stopped::{mod_of, stopped_message};
use crate::sound::play::ToldSound;
use crate::world::simulation::DistanceSettings;
use crate::world::streaming::{MadeWorld, chunk_of_feet, chunks_around};
use crate::worldgen::WorldSeed;

/// How long joining may take.
const JOIN_LIMIT: Duration = Duration::from_secs(60);
/// The most chunks put into the world in a frame, as that takes a while.
const CHUNKS_A_FRAME: usize = 4;

/// A visit to a server, from the wish to join on.
#[derive(Resource, Debug)]
#[component(on_discard = go_back)]
pub struct Visit {
    pub(super) link: GuestLink,
    state: State,
    username: Username,
    password: Option<Password>,
    /// Whether the server has said what it is.
    informed: bool,
    /// How long joining has taken.
    waited: Duration,
    server: Option<Server>,
    /// The packs of the server that failed here.
    failed: Vec<ScriptError>,
    world_name: String,
    /// The world as the player enters it, until they do.
    entering: Option<(WorldState, Inventory)>,
    pub(super) land: Arrivals,
    walk: Walk,
    /// How the player is now, until their game has noted it.
    vitals: Option<protocol::Vitals>,
    /// The time and what holds in the world, until the player is in it.
    world: Option<protocol::World>,
    pub(super) others: Others,
    pub(super) asks: Asks,
    /// The screen of the player.
    pub(super) shown: Shown,
}

/// Which server it is, if it is on the network.
#[derive(Debug)]
pub(super) struct Server {
    address: String,
    known: KnownServers,
    /// The fingerprint of the one that is there.
    met: Met,
}

impl Server {
    /// Connects to the server at `address`. The servers the game knows are kept in
    /// the data folder `folder`.
    pub fn connect(
        address: &ServerAddress,
        folder: Option<&Path>,
    ) -> io::Result<(GuestLink, Self)> {
        let known = KnownServers::kept_in(folder);
        let name = address.to_string();
        let (link, met) = connect(address.clone(), known.fingerprint(&name))?;
        let server = Self {
            address: name,
            known,
            met,
        };
        Ok((link, server))
    }

    /// Remembers it, and `world` once the player has joined it.
    fn remember(&mut self, world: Option<&str>) {
        if let Some(met) = self.met.get() {
            self.known.remember(&self.address, met, world);
        }
    }

    /// Whether the one that is there is not the one the game knows.
    pub fn is_another(&self) -> bool {
        let known = self.known.fingerprint(&self.address);
        known.is_some_and(|known| self.met.get().is_some_and(|met| met != known))
    }
}

impl Visit {
    /// Asks the server at `address` to let the player in as `username`. The
    /// servers the game knows are kept in the data folder `folder`.
    pub fn to(
        address: &ServerAddress,
        username: Username,
        view_distance: u16,
        folder: Option<&Path>,
    ) -> io::Result<Self> {
        let (link, server) = Server::connect(address, folder)?;
        let mut visit = Self::over(link, username, view_distance);
        visit.server = Some(server);
        Ok(visit)
    }

    /// The same with the password of the world.
    pub fn with_password(mut self, password: Option<Password>) -> Self {
        self.password = password;
        self
    }

    /// Asks the server at the other end of `link`.
    pub(super) fn over(link: GuestLink, username: Username, view_distance: u16) -> Self {
        let Versions { protocol, game } = own_versions();
        link.send(&ClientMessage::Hello(Hello { protocol, game }));
        Self {
            link,
            state: State::Hello,
            username,
            password: None,
            informed: false,
            waited: Duration::ZERO,
            server: None,
            failed: default(),
            world_name: String::new(),
            entering: None,
            land: default(),
            walk: default(),
            vitals: None,
            world: None,
            others: default(),
            asks: Asks::with_view_distance(view_distance),
            shown: default(),
        }
    }

    /// How far joining has got; the player is in the world when it is
    /// [`State::Playing`].
    pub fn state(&self) -> State {
        self.state
    }

    /// Goes on with what the server has sent in the `time` since the last look, up
    /// to the end of the visit. The land goes into `world`, which is there once the
    /// server has told of the world; what is about the player waits until they are
    /// `in_world`.
    fn go_on(
        &mut self,
        time: Duration,
        mut world: Option<ResMut<MadeWorld>>,
        in_world: bool,
        mods: &mut Mods,
        commands: &mut Commands,
    ) -> Result<(), VisitEnd> {
        if in_world && let Some(early) = self.shown.take_early() {
            self.hear_slots(early, true, commands);
        }
        let bad_message = || VisitEnd::Told(ErrorCode::BadMessage, String::new());
        let bad = |_: BadMessage| bad_message();
        let mut heard = 0;
        for _ in 0..MOST_WAITING {
            let Some(message) = self.link.receive(self.state) else {
                break;
            };
            let message = message.map_err(|over| self.end_by(over))?;
            match message {
                // It says what it is once, and first.
                ServerMessage::ServerInfo(_) if self.informed => return Err(bad_message()),
                ServerMessage::Admitted(_) if !self.informed => return Err(bad_message()),
                ServerMessage::ServerInfo(info) => {
                    self.informed = true;
                    self.world_name = info.world_name.as_str().replace(char::is_control, " ");
                    if info.identity == Identity::SignIn {
                        return Err(VisitEnd::Told(ErrorCode::SignInRequired, String::new()));
                    }
                    if let Some(server) = &mut self.server {
                        server.remember(None);
                    }
                    self.link.send(&ClientMessage::Enter(Enter {
                        username: Text::new(self.username.as_str()).unwrap_or_default(),
                        password: self.password.take(),
                        view_distance: self.asks.view_distance,
                    }));
                }
                ServerMessage::Refused(refused) => {
                    return Err(VisitEnd::refused(&refused));
                }
                ServerMessage::Closing(closing) => {
                    return Err(VisitEnd::Told(
                        closing.code,
                        closing.text.as_str().to_owned(),
                    ));
                }
                ServerMessage::Admitted(_) => {
                    // The server may give more than now later, but never more than the
                    // player wishes for.
                    self.land.expect(self.asks.view_distance);
                    if let Some(server) = &mut self.server {
                        server.remember(Some(&self.world_name));
                    }
                    self.state = State::Packs;
                }
                ServerMessage::PackList(list) => {
                    let mut ids = HashSet::new();
                    if !list.packs.iter().all(|pack| ids.insert(pack.id.as_str())) {
                        return Err(bad_message());
                    }
                    if !list.packs.is_empty() {
                        self.failed = mods.use_packs(&list.packs).map_err(|marked| {
                            let not_here = marked.iter().position(|it| it.here != Here::Same);
                            let pack = not_here.map(|at| list.packs[at].id.clone());
                            self.leave_for(ErrorCode::PackMissing, pack);
                            VisitEnd::Packs(marked)
                        })?;
                    }
                    self.link.send(&ClientMessage::PacksReady(PacksReady {}));
                    self.state = State::Joining;
                }
                ServerMessage::Content(content) if self.land.names.is_empty() => {
                    if content.digest != content_digest() {
                        // The script memory and the time to load are not the same everywhere:
                        // what failed for another reason failed on the server as well.
                        let failed = self.failed.iter().filter(|it| mod_of(&it.script).is_some());
                        let failed = failed.min_by_key(|it| it.stop as u8);
                        let failed = failed.and_then(|it| mod_of(&it.script)).map(str::to_owned);
                        let code = match failed {
                            Some(_) => ErrorCode::PackFailed,
                            None => ErrorCode::ContentDiffers,
                        };
                        self.leave_for(code, failed.as_deref().and_then(Text::new));
                        return Err(VisitEnd::Told(code, failed.unwrap_or_default()));
                    }
                    // They failed on the server as well.
                    for failed in &self.failed {
                        commands.run_system_cached_with(post, (None, stopped_message(failed)));
                    }
                    self.land.names = content.kinds.to_vec();
                }
                ServerMessage::WorldState(state) if self.entering.is_none() => {
                    let selected = state.selected.get() as usize;
                    let inventory = forms::inventory(&state.slots, selected, &self.land);
                    self.entering = Some((state, inventory.map_err(bad)?));
                    self.asks.selected = selected;
                    // No land is ever made from this seed.
                    commands.insert_resource(MadeWorld::new(WorldSeed::chosen(0)));
                    // The world is there from the next frame on.
                    break;
                }
                ServerMessage::Content(_) | ServerMessage::WorldState(_) => {
                    return Err(bad_message());
                }
                ServerMessage::KindAdded(added) => {
                    // The numbers are given one after another.
                    if usize::from(added.kind.0) != self.land.names.len() {
                        return Err(bad_message());
                    }
                    self.land.names.push(added.id);
                }
                ServerMessage::Chunk(chunk) => self.land.chunk(chunk).map_err(bad)?,
                ServerMessage::Blocks(blocks) => {
                    let world = world.as_deref_mut().ok_or_else(bad_message)?;
                    self.land.blocks(world, blocks).map_err(bad)?;
                }
                ServerMessage::ChunkGone(gone) => {
                    let world = world.as_deref_mut().ok_or_else(bad_message)?;
                    // What lies there is gone only when the server says so: it may have
                    // moved on to land that stays.
                    let lie = std::mem::take(world.items_mut());
                    let gone = self.land.gone(world, &gone);
                    *world.items_mut() = lie;
                    gone.map_err(bad)?;
                }
                ServerMessage::OwnBody(body) => self.walk.hear(body),
                ServerMessage::Vitals(vitals) => self.vitals = Some(vitals),
                ServerMessage::World(world) => self.world = Some(world),
                ServerMessage::Appear(appear) => match appear.look {
                    EntityLook::LyingItem(_) => {
                        let world = lying(&mut world).ok_or_else(bad_message)?;
                        items::appear(world, &appear, &self.land).map_err(bad)?;
                    }
                    _ => {
                        let appears = self.others.appear(commands, &appear, &self.land);
                        appears.map_err(bad)?;
                    }
                },
                ServerMessage::Change(change) => {
                    let changes = self.others.change(commands, &change, &self.land);
                    changes.map_err(bad)?;
                    if let Some(world) = lying(&mut world) {
                        items::change(world, &change, &self.land).map_err(bad)?;
                    }
                }
                ServerMessage::Vanish(vanish) => {
                    self.others.vanish(commands, &vanish);
                    if let Some(world) = lying(&mut world) {
                        items::vanish(world, &vanish);
                    }
                }
                ServerMessage::Positions(positions) => {
                    if self.others.moved(&positions)
                        && let Some(world) = lying(&mut world)
                    {
                        items::moved(world, &positions);
                    }
                }
                ServerMessage::Screen(screen) => {
                    let news = self.shown.screen(screen, &self.land).map_err(bad)?;
                    self.hear_slots(news, in_world, commands);
                }
                ServerMessage::Slots(slots) => {
                    let news = self.shown.slots(slots, &self.land).map_err(bad)?;
                    self.hear_slots(news, in_world, commands);
                }
                ServerMessage::Message(protocol::Message {
                    from,
                    words: Words::Plain(text),
                }) => {
                    let text = text.as_str().replace(char::is_control, " ");
                    let from = from.map(|name| name.as_str().replace(char::is_control, " "));
                    commands.run_system_cached_with(post, (from, text));
                }
                ServerMessage::Players(players) => {
                    let news = news_of(&players).replace(char::is_control, " ");
                    commands.run_system_cached_with(post, (None, news));
                }
                ServerMessage::Denied(denied) => self.asks.denied(denied.sequence),
                ServerMessage::Sound(sound) => {
                    heard += 1;
                    if heard <= sounds::A_FRAME {
                        sounds::hear(commands, &sound);
                    }
                }
                _ => {}
            }
        }
        if in_world && let Some(told) = self.world.take() {
            commands.run_system_cached_with(hear_world, told);
        }
        if let Some(world) = world.as_mut().filter(|_| self.land.waits()) {
            self.land.take(world, CHUNKS_A_FRAME).map_err(bad)?;
        }
        if self.state == State::Joining
            && let Some((state, _)) = &self.entering
        {
            // The chunk of the player and those that are needed to draw the ones
            // beside it.
            let near = DistanceSettings::of_view(0);
            let near = chunks_around(chunk_of_feet(state.body.feet.get()), near);
            if near.into_iter().all(|chunk| self.land.has(chunk)) {
                self.link.send(&ClientMessage::Ready(Ready {}));
                self.state = State::Playing;
                commands.set_state(AppState::InGame);
            }
        }
        self.waited += time;
        if self.state != State::Playing && self.waited > JOIN_LIMIT {
            return Err(VisitEnd::TooSlow);
        }
        Ok(())
    }

    /// Tells the server that the player cannot stay for the reason of `code`, which
    /// `pack` is about.
    fn leave_for(&mut self, code: ErrorCode, pack: Option<PackId>) {
        let reason = Some(LeaveReason { code, pack });
        self.link.send(&ClientMessage::Leave(Leave { reason }));
        // There is nothing to leave any more.
        self.state = State::Hello;
    }

    /// Shows the player what is new in their slots, once they are `in_world`.
    fn hear_slots(&mut self, news: News, in_world: bool, commands: &mut Commands) {
        if !in_world {
            self.shown.keep(news);
            return;
        }
        match (block_screen(news.kind), news.kind) {
            _ if !news.turned => {}
            (Some(of_block), _) => self.asks.open = of_block,
            (None, ScreenKind::Nothing) if self.asks.open != InGameOverlay::Inventory => {
                self.asks.open = InGameOverlay::None;
            }
            _ => {}
        }
        commands.run_system_cached_with(show, news);
    }

    /// Why nothing more comes, when the connection says only `over`.
    fn end_by(&self, over: Over) -> VisitEnd {
        match over {
            Over::Bad(_) => VisitEnd::Told(ErrorCode::BadMessage, String::new()),
            Over::Gone if self.server.as_ref().is_some_and(Server::is_another) => {
                VisitEnd::OtherServer
            }
            Over::Gone if self.informed => VisitEnd::Broken,
            Over::Gone => VisitEnd::Unreachable,
        }
    }
}

impl Drop for Visit {
    fn drop(&mut self) {
        if matches!(self.state, State::Packs | State::Joining | State::Playing) {
            self.link
                .send(&ClientMessage::Leave(Leave { reason: None }));
        }
    }
}

/// The visit is over: the game goes back to the main menu, or stays there.
fn go_back(mut world: DeferredWorld, at: HookContext) {
    let visit = world.get_mut::<Visit>(at.entity);
    let mut others = visit.map(|mut visit| std::mem::take(&mut visit.others));
    if let Some(others) = &mut others {
        others.clear(&mut world.commands());
    }
    let state = world.get_resource::<bevy::prelude::State<AppState>>();
    let in_game = state.is_some_and(|state| *state.get() == AppState::InGame);
    let next = if in_game {
        NextState::Pending(AppState::MainMenu)
    } else {
        // The land that has come belongs to no world, nor do the server's packs.
        world.commands().remove_resource::<MadeWorld>();
        content::install(content::core());
        NextState::Unchanged
    };
    if let Some(mut state) = world.get_resource_mut::<NextState<AppState>>() {
        *state = next;
    }
}

/// The game leaves the main menu for the world of the visit: whoever enters it is
/// as the server says.
fn enter(visit: Option<ResMut<Visit>>, mut commands: Commands) {
    let Some(mut visit) = visit else { return };
    let Some((state, inventory)) = visit.entering.take() else {
        return;
    };
    let (health, hunger, air) = forms::vitals(state.health, state.hunger, 0, state.air);
    let vitals = Vitals {
        health,
        hunger,
        air,
        ..default()
    };
    visit.walk.tick = state.tick;
    commands.insert_resource(SharedWorld::Visited);
    commands.insert_resource(EnterAt(forms::body(&state.body)));
    commands.insert_resource(EnterWith(vitals));
    commands.insert_resource(EnterCarrying(inventory));
    commands.insert_resource(WorldMode(state.game_mode));
    commands.insert_resource(state.difficulty);
    commands.insert_resource(StartsAt(state.time_of_day));
    // The server saves the world.
    commands.insert_resource(UnsavedWorld);
    commands.insert_resource(OpenWorld {
        id: None,
        name: visit.world_name.clone(),
    });
}

type Feeling = (
    &'static mut Health,
    &'static mut PlayerHunger,
    &'static mut PlayerAir,
    &'static mut Burning,
    &'static mut Poisoning,
    (Entity, &'static Inventory),
    (Option<&'static Eating>, Option<&'static Sleeping>),
);

/// The player reads `text`, which the player called `from` or the game says.
fn post(In((from, text)): In<(Option<String>, String)>, log: Option<ResMut<MessageLog>>) {
    match (log, from) {
        (Some(mut log), Some(from)) => log.post_from(from, text),
        (Some(mut log), None) => log.post(text),
        (None, _) => {}
    }
}

/// The time of day, the difficulty and the player's game mode are as the server says.
fn hear_world(
    In(world): In<protocol::World>,
    mut commands: Commands,
    mut time: ResMut<PlayTime>,
    own: Option<OwnMut<GameMode>>,
) {
    commands.insert_resource(world.difficulty);
    time.bypass_change_detection().put_right(world.time_of_day);
    if let Some(mut own) = own {
        own.set_if_neq(world.game_mode);
    }
}

/// The player is as the server says. Who was dead and has health again is back in the
/// world.
fn feel(
    mut visit: ResMut<Visit>,
    mut commands: Commands,
    mut screens: Screens,
    mut returned: MessageWriter<Returned>,
    own: Option<Single<Feeling, With<LocalPlayer>>>,
) {
    let Some(own) = own else { return };
    let Some(vitals) = visit.vitals.take() else {
        return;
    };
    let protocol::Vitals {
        health,
        hunger,
        saturation,
        air,
        has_bed,
        effects,
    } = vitals;
    let left = |what| {
        let mut effects = effects.iter();
        effects
            .find(|it| it.what == what)
            .map_or(0, |it| it.ticks_left)
    };
    let (mut own_health, mut own_hunger, mut own_air, mut burning, mut poisoning, own, does) =
        own.into_inner();
    let ((player, inventory), (eats, sleeps)) = (own, does);
    match left(AilmentKind::Eating) {
        0 => _ = commands.entity(player).remove::<Eating>(),
        left => {
            let eating = Eating::told(left, inventory, eats);
            if let Some(eating) = eating {
                commands.entity(player).insert(eating);
            }
        }
    }
    match left(AilmentKind::Sleeping) {
        0 if sleeps.is_some() => {
            commands.entity(player).remove::<Sleeping>();
            screens.open(player, InGameOverlay::None);
        }
        0 => {}
        left => {
            commands.entity(player).insert(Sleeping::told(left, sleeps));
            if screens.screen(player) != InGameOverlay::Sleep {
                screens.open(player, InGameOverlay::Sleep);
            }
        }
    }
    (*own_health, *own_hunger, *own_air) = forms::vitals(health, hunger, saturation, air);
    if !own_health.is_gone() && screens.screen(player) == InGameOverlay::Death {
        screens.open(player, InGameOverlay::None);
        returned.write(Returned(player));
    }
    // Where it is only the server knows.
    commands.entity(player).insert(if has_bed {
        BedSpawn::At(IVec3::ZERO)
    } else {
        BedSpawn::None
    });
    *burning = Burning::saved(left(AilmentKind::Burning));
    poisoning.left = left(AilmentKind::Poisoned);
    *poisoning = poisoning.within_limits();
}

/// What a guest's game reads and changes as it moves them.
type Walking = (
    &'static PlayerInput,
    &'static OpenScreen,
    &'static GameMode,
    Option<&'static PlayerHunger>,
    &'static mut KeyPresses,
    &'static mut Body,
    &'static mut PreviousFeet,
);

/// Moves the player by a tick and tells the server how they want to move.
fn walk(
    mut visit: ResMut<Visit>,
    world: Res<MadeWorld>,
    own: Option<Single<Walking, With<LocalPlayer>>>,
) {
    let Some(own) = own else { return };
    let (input, open, mode, hunger, mut presses, mut body, mut previous) = own.into_inner();
    let wants = Moves::of(&body, (input, open, *mode, &mut presses, false));
    // Where the server puts them right, they glide there within the tick.
    previous.0 = body.feet;
    if let Some(input) = (visit.walk).step(&mut body, &wants, *mode, hunger, &*world) {
        visit.link.send(&ClientMessage::Input(input));
    }
    if previous.0.distance(body.feet) > LEAP {
        previous.0 = body.feet;
    }
}

/// Whoever else is there moves to where the server has them.
fn walk_others(visit: Res<Visit>, mut bodies: Bodies) {
    visit.others.walk(&mut bodies);
}

fn leave(mut commands: Commands) {
    commands.remove_resource::<Visit>();
    commands.remove_resource::<SharedWorld>();
}

/// The world to change what lies in it. Lying items are no blocks, so the land is not
/// marked changed.
fn lying<'a>(world: &'a mut Option<ResMut<MadeWorld>>) -> Option<&'a mut MadeWorld> {
    world.as_mut().map(ResMut::bypass_change_detection)
}

/// Why a visit ended that the player did not end.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub enum VisitEnd {
    /// No server answered.
    Unreachable,
    /// The server that answered is not the one the player knows at that address.
    /// They may agree to it ([`KnownServers::forget`]) and join again.
    OtherServer,
    /// The connection broke.
    Broken,
    /// The server did not let the player in or say no in time.
    TooSlow,
    /// The player does not have all packs of the server as it has them. These are
    /// its packs.
    Packs(Vec<ServerPack>),
    /// For the reason of this code, with what the server says besides.
    Told(ErrorCode, String),
}

impl VisitEnd {
    pub(super) fn refused(refused: &Refused) -> Self {
        let details = match refused.details() {
            Details::Versions(versions) => versions.game.as_str(),
            Details::Reason(reason) => reason.as_str(),
            _ => "",
        };
        Self::Told(refused.code(), details.to_owned())
    }

    /// What the player reads.
    pub fn words(&self) -> String {
        use ErrorCode::*;
        let shown;
        let (code, details) = match self {
            Self::Unreachable => return "The server cannot be reached.".to_owned(),
            Self::OtherServer => {
                return "This is not the server you joined before at this address. Someone may be \
                        posing as it."
                    .to_owned();
            }
            Self::Broken => return "The connection to the server broke.".to_owned(),
            Self::TooSlow => return "The server took too long to answer.".to_owned(),
            Self::Packs(packs) => {
                let lacking = |here, what| {
                    let names = packs.iter().filter(move |pack| pack.here == here);
                    names.map(move |pack| format!("{} ({what})", pack.name))
                };
                let missing = lacking(Here::Missing, "missing");
                let packs: Vec<_> = missing.chain(lacking(Here::Differs, "differs")).collect();
                return format!(
                    "The server uses packs that you have to install first: {}.",
                    packs.join(", ")
                );
            }
            Self::Told(code, details) => {
                shown = details.replace(char::is_control, " ");
                (code, &shown)
            }
        };
        let reason = match code {
            Version => {
                let own = own_versions().game;
                return format!(
                    "The server runs another version of the game: {details}. Yours is {}.",
                    own.as_str()
                );
            }
            PackFailed if !details.is_empty() => {
                return format!("The pack \"{details}\" of the server failed in your game.");
            }
            PackMissing => "You do not have a pack of the server.",
            Password => "The password is wrong.",
            SignInRequired => "The server requires signing in, which the game cannot do yet.",
            SignInFailed => "Signing in failed.",
            SignInExpired => "Signing in took too long, or was too long ago.",
            NameInvalid => "The server does not accept your username.",
            NameInUse => "Somebody with your username is in this world already.",
            NameTaken => "Your username belongs to somebody else on this server.",
            Full => "The world is full.",
            NotAllowed => "You are not allowed to join this server.",
            Banned => "You are banned from this server.",
            Kicked => "You were removed from the world.",
            PackFailed => "A pack of the server failed.",
            ContentDiffers => "Your game's content differs from the server's.",
            BadMessage => "The game and the server did not understand each other.",
            TooFast => "Your game asked the server too often. Try again in a minute.",
            TooSlow => "Your connection is too slow for this server.",
            Timeout => "Your game took too long to answer.",
            Stopping => "The server is stopping.",
            HostLeft => "The host left the world.",
            Closed => "The world was closed to the network.",
            Internal => "The server had a problem.",
        };
        if details.is_empty() {
            reason.to_owned()
        } else {
            format!("{reason} The server says: \"{details}\"")
        }
    }
}

/// Goes on with the visit until it ends.
fn follow(
    mut commands: Commands,
    mut visit: ResMut<Visit>,
    time: Res<Time<Real>>,
    mut world: Option<ResMut<MadeWorld>>,
    mut mods: Mods,
    body: Option<Own<Body>>,
    mut ended: MessageWriter<VisitEnd>,
) {
    let in_world = body.is_some();
    if let (Some(world), Some(body)) = (&mut world, body) {
        let focus = [chunk_of_feet(body.feet)];
        if world.focus() != focus {
            world.set_focus(focus.to_vec());
        }
    }
    if let Err(end) = visit.go_on(time.delta(), world, in_world, &mut mods, &mut commands) {
        commands.remove_resource::<Visit>();
        ended.write(end);
    }
}

/// Goes on with the [`Visit`], if there is one, and tells how it ended.
pub struct VisitPlugin;

impl Plugin for VisitPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<VisitEnd>()
            .add_message::<PlayerDid>()
            .add_message::<Said>()
            .add_message::<ToldSound>()
            .add_systems(
                Update,
                (
                    (follow, feel).chain(),
                    (asks::note, asks::send)
                        .chain()
                        .after(note_use)
                        .after(note_hit)
                        .after(update_pointed::<MadeWorld>)
                        // A screen that the server opens turns in the next frame. Asked
                        // in between, it would seem closed by the player.
                        .before(follow),
                )
                    .distributive_run_if(resource_exists::<Visit>),
            )
            .add_systems(
                FixedUpdate,
                (
                    walk.in_set(PlayerMoves),
                    walk_others.before(ToldCreatures),
                    seem_to_break::<MadeWorld>.after(PlayerMoves),
                )
                    .run_if(resource_exists::<Visit>)
                    .run_if(moves_on),
            )
            .add_systems(OnExit(AppState::MainMenu), enter)
            .add_systems(OnExit(AppState::InGame), leave);
    }
}

//! A dedicated server (`specification/SERVER.md`), started as its program starts it, with
//! games that join it over the network of this computer.

#![expect(
    clippy::expect_used,
    reason = "a test fails by panicking; rule 28 covers non-test code"
)]

use std::fs;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;

use wanderlands::app::ServerPlugins;
use wanderlands::app_state::AppState;
use wanderlands::day_night::PlayTime;
use wanderlands::difficulty::Difficulty;
use wanderlands::messages::{Message, MessageLog};
use wanderlands::multiplayer::visit::{Visit, VisitEnd};
use wanderlands::player::local::LocalPlayer;
use wanderlands::player::movement::Body;
use wanderlands::player::username::Username;
use wanderlands::protocol::{ErrorCode, Secret, State, Text};
use wanderlands::save::{SavedPlayers, WorldSaver, WorldSettings, open_saved_world};
use wanderlands::server;
use wanderlands::storage::DataFolder;
use wanderlands::world::new_world::NewWorldSettings;
use wanderlands::world::simulation::DistanceSettings;
use wanderlands::worldgen::WorldSeed;

/// The smallest distances, so that little land is made.
const NEAR: &str = "largest_view_distance = 9\nsimulation_distance = 9\n";
const OPEN: &str = "open_to_everyone = true\n";
/// How long a test waits for what never comes. It only ends one that fails: how long a
/// frame takes depends on what the test does in it.
const LONGEST_WAIT: Duration = Duration::from_secs(60);
const TICK: Duration = Duration::from_millis(50);

/// A data folder that is removed at the end.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("wanderlands-server-of-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("the folder can be made");
        Self(folder)
    }

    fn data(&self) -> DataFolder {
        DataFolder::open_folder(self.0.clone())
    }

    /// The only saved world.
    fn saved(&self) -> WorldSettings {
        let data = self.data();
        let ids = data.saved_world_ids().expect("the worlds can be listed");
        let [id] = ids[..] else {
            unreachable!("one world is saved, not {}", ids.len());
        };
        let world = open_saved_world(&data, id).expect("the world can be read");
        world.metadata().settings.clone()
    }
}

/// What a server and a game without a window have in common.
fn app(folder: &Path) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        // However many frames the network takes, hardly any time passes.
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(1)))
        .insert_resource(DataFolder::open_folder(folder.to_owned()))
        .insert_resource(DistanceSettings::of_view(9))
        .add_plugins(ServerPlugins);
    app
}

/// Starts a server with `settings` in `folder`, and gives where it is.
fn start(folder: &Folder, settings: &str) -> Result<(App, SocketAddr), String> {
    let any = (Ipv4Addr::LOCALHOST, 0);
    let free = UdpSocket::bind(any).and_then(|socket| socket.local_addr());
    let address = free.expect("a port is free");
    let port = address.port();
    let file = folder.0.join(server::settings::SETTINGS_FILE);
    fs::write(file, format!("port = {port}\n{NEAR}{settings}")).expect("it can be written");
    let mut app = app(&folder.0);
    server::start(&mut app)?;
    (0..3).for_each(|_| app.update());
    Ok((app, address))
}

/// Runs frames until `done` gives something.
#[track_caller]
fn until<T>(apps: [&mut App; 2], mut done: impl FnMut([&mut App; 2]) -> Option<T>) -> T {
    let [one, other] = apps;
    let began = Instant::now();
    while began.elapsed() < LONGEST_WAIT {
        one.update();
        other.update();
        if let Some(found) = done([one, other]) {
            return found;
        }
        std::thread::yield_now();
    }
    unreachable!("it never came")
}

/// Anna comes to the server with `password`. Gives why she could not join, if so.
#[track_caller]
fn visit(
    guest: &mut App,
    server: &mut App,
    address: SocketAddr,
    password: &str,
) -> Option<VisitEnd> {
    let anna = Username::new("Anna").expect("it is a username");
    let visit = Visit::to(&address.into(), anna, 9, None).expect("it can be asked");
    let password = Text::new(password).map(Secret);
    guest.insert_resource(visit.with_password(password));
    until([guest, server], |[guest, _]| {
        let mut ends = guest.world_mut().resource_mut::<Messages<VisitEnd>>();
        let end = ends.drain().next();
        let visit = guest.world().get_resource::<Visit>();
        let plays = visit.is_some_and(|visit| visit.state() == State::Playing);
        (end.is_some() || plays).then_some(end)
    })
}

fn time(app: &App) -> u64 {
    app.world().resource::<PlayTime>().now()
}

/// Lets a second pass and says how many ticks the world moved on.
fn ticks_of_a_second(app: &mut App) -> u64 {
    let before = time(app);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(TICK));
    (0..20).for_each(|_| app.update());
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(1)));
    time(app) - before
}

fn stop(app: &mut App) {
    app.world_mut().write_message(AppExit::Success);
    app.update();
}

// specification/SERVER.md: who may join, the world rests while nobody is there, and
// stopping saves it and tells the players.
#[test]
fn a_player_joins_a_server_that_rests_without_them_and_is_told_when_it_stops() {
    let _alone = crate::content_to_itself();
    let folder = Folder::new("anna");
    let settings = "password = 'sesame'\nseed = '1240'\n";
    let (mut server, address) = start(&folder, settings).expect("it starts");
    let mut players = server.world_mut().query::<&Body>();
    assert_eq!(players.iter(server.world()).count(), 0, "it has no player");
    assert_eq!(ticks_of_a_second(&mut server), 0);

    let own = Folder::new("guest");
    let mut guest = app(&own.0);
    guest.update();
    let end = visit(&mut guest, &mut server, address, "Sesame");
    let wrong = VisitEnd::Told(ErrorCode::Password, String::new());
    assert_eq!(end, Some(wrong));
    assert_eq!(visit(&mut guest, &mut server, address, "sesame"), None);
    assert!(ticks_of_a_second(&mut server) >= 19);

    stop(&mut server);
    let end = until([&mut guest, &mut server], |[guest, _]| {
        let mut ends = guest.world_mut().resource_mut::<Messages<VisitEnd>>();
        ends.drain().next()
    });
    assert_eq!(end, VisitEnd::Told(ErrorCode::Stopping, String::new()));
    assert_eq!(folder.saved().seed, WorldSeed::chosen(1240));

    // She is in the save, so a server that starts again has her.
    let (server, _) = start(&folder, settings).expect("it starts again");
    let known = &server.world().resource::<SavedPlayers>().0;
    assert!(known.contains_key("anna"), "{:?}", known.keys());
}

fn order(server: &mut App, line: &str) -> String {
    server::console::obey(server.world_mut(), line)
}

// specification/SERVER.md: the owner sees who is there, sends a message, removes, bans and
// unbans a player, and stops the server.
#[test]
fn the_owner_of_a_server_gives_orders() {
    let _alone = crate::content_to_itself();
    let folder = Folder::new("orders");
    let (mut server, address) = start(&folder, OPEN).expect("it starts");
    let own = Folder::new("orders-guest");
    let mut guest = app(&own.0);
    guest.update();
    let told = |code| Some(VisitEnd::Told(code, String::new()));
    let end = |guest: &mut App, server: &mut App| {
        let end = until([guest, server], |[guest, _]| {
            let mut ends = guest.world_mut().resource_mut::<Messages<VisitEnd>>();
            ends.drain().next()
        });
        // Her game goes back to the main menu, from where she can come again.
        (0..2).for_each(|_| guest.update());
        end
    };

    assert_eq!(visit(&mut guest, &mut server, address, ""), None);
    assert_eq!(order(&mut server, "players\n"), "1 here: Anna");
    let reads = |app: &App, text: &str| {
        let log = app.world().resource::<MessageLog>();
        let says = |it: &Message| it.text.ends_with(text) && it.from.is_none();
        log.messages().any(says).then_some(())
    };
    // Her game is in the world a moment before the server has heard of it.
    until([&mut guest, &mut server], |[_, server]| {
        reads(server, "Anna joined the world.")
    });
    order(&mut server, "say  Hello, all ");
    until([&mut guest, &mut server], |[guest, _]| {
        reads(guest, "Hello, all")
    });
    order(&mut server, "remove anna");
    assert_eq!(Some(end(&mut guest, &mut server)), told(ErrorCode::Kicked));
    assert_eq!(visit(&mut guest, &mut server, address, ""), None);
    order(&mut server, "ban ANNA");
    assert_eq!(Some(end(&mut guest, &mut server)), told(ErrorCode::Banned));

    // A ban outlasts the server.
    order(&mut server, "stop");
    server.update();
    assert_eq!(server.should_exit(), Some(AppExit::Success));
    drop(server);
    let (mut server, address) = start(&folder, OPEN).expect("it starts again");
    let banned = visit(&mut guest, &mut server, address, "");
    assert_eq!(banned, told(ErrorCode::Banned));
    order(&mut server, "unban Anna");
    assert_eq!(visit(&mut guest, &mut server, address, ""), None);

    for nonsense in [
        "",
        "ban",
        "ban \u{7}",
        "remove Ben",
        "unban Ben",
        "say",
        "fly",
        "stop it",
    ] {
        assert!(!order(&mut server, nonsense).is_empty(), "{nonsense}");
    }
    server.update();
    assert_eq!(server.should_exit(), None);
}

// AGENTS.md rule 28: nobody who is banned comes in because the list is damaged.
#[test]
fn a_server_with_a_damaged_list_of_bans_does_not_start() {
    let folder = Folder::new("bans");
    let file = folder.0.join("banned_players.json");
    for damaged in ["[\"anna\"", "7", "[\"a\"]"] {
        fs::write(&file, damaged).expect("it can be written");
        let problem = start(&folder, OPEN).err().unwrap_or_default();
        assert!(
            problem.contains("banned_players.json"),
            "{damaged}: {problem}"
        );
    }
}

// specification/SERVER.md: a crash loses at most what happened since the last save.
#[test]
fn a_server_saves_by_itself_after_the_interval() {
    let _alone = crate::content_to_itself();
    let folder = Folder::new("interval");
    let settings = format!("{OPEN}save_interval = 1\n");
    let (mut server, address) = start(&folder, &settings).expect("it starts");
    let own = Folder::new("interval-guest");
    let mut guest = app(&own.0);
    guest.update();
    assert_eq!(visit(&mut guest, &mut server, address, ""), None);

    server.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1)));
    let is_saved = || {
        let (server, _) = start(&folder, &settings).expect("it starts again");
        let known = &server.world().resource::<SavedPlayers>().0;
        known.contains_key("anna")
    };
    (0..50).for_each(|_| server.update());
    assert!(!is_saved(), "the minute is not over");
    (0..15).for_each(|_| server.update());
    // It is written beside the game.
    until([&mut guest, &mut server], |_| is_saved().then_some(()));
}

// specification/SERVER.md: a world from single player can be used on a server, and the
// other way round; a difficulty in the file holds for the world.
#[test]
fn a_world_played_alone_keeps_its_player_while_it_is_on_a_server() {
    let _alone = crate::content_to_itself();
    let folder = Folder::new("alone");
    let mut game = app(&folder.0);
    game.update();
    game.insert_resource(NewWorldSettings {
        name: Some("Home".to_owned()),
        seed: Some(WorldSeed::chosen(7)),
        ..default()
    });
    game.insert_resource(NextState::Pending(AppState::InGame));
    game.update();
    let mut own = game
        .world_mut()
        .query_filtered::<&mut Body, With<LocalPlayer>>();
    let mut body = own.single_mut(game.world_mut()).expect("they play");
    body.yaw = 1.25;
    let saved = (game.world_mut()).run_system_once(|mut saver: WorldSaver| saver.save().is_ok());
    assert_eq!(saved.ok(), Some(true));
    let before = folder.saved();
    assert_eq!(before.player.map(|place| place.yaw), Some(1.25));

    let settings = format!("{OPEN}world = 'Home'\ndifficulty = 'hard'\nseed = '8'\n");
    let (mut server, _) = start(&folder, &settings).expect("it starts");
    stop(&mut server);
    let expected = WorldSettings {
        difficulty: Difficulty::Hard,
        ..before
    };
    assert_eq!(folder.saved(), expected);
}

// specification/SERVER.md: a wrong setting is reported by name, and the server does not
// start with it.
#[test]
fn a_server_without_a_named_mod_does_not_start_and_makes_no_world() {
    let folder = Folder::new("mods");
    let problem = start(&folder, &format!("{OPEN}packs = ['ruby']\n")).err();
    assert!(problem.is_some_and(|it| it.starts_with("packs: ") && it.contains("ruby")));
    let worlds = folder.data().saved_world_ids();
    assert_eq!(worlds.map(|worlds| worlds.len()).ok(), Some(0));
}

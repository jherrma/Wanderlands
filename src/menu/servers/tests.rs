//! The Multiplayer screen, with a game of its own for the host. Each test waits for what
//! comes from this computer, never for a time.

use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::Instant;

use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;

use super::look::{NO_SERVERS, ServersScreen};
use super::*;
use crate::glass::{Glass, GlassKind};
use crate::menu::main_menu::MainMenuPlugin;
use crate::menu::text_field::TextField;
use crate::menu::{inside, laid_out_menu, place_of};
use crate::mods::{Here, ModsPlugin, ServerPack};
use crate::multiplayer::MultiplayerPlugin;
use crate::multiplayer::host::Host;
use crate::protocol::ErrorCode;
use crate::rules::RulesPlugins;
use crate::save::{ChunkStore, SavePlugin};
use crate::scripting::{ScriptMemory, ScriptMemoryInUse};

/// A game with a data folder of its own, which is removed at the end.
struct Game {
    app: App,
    folder: PathBuf,
}

impl Drop for Game {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Game {
    fn start(name: &str) -> Self {
        let folder = format!("wanderlands-servers-{}-{name}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        _ = std::fs::remove_dir_all(&folder);
        assert!(std::fs::create_dir_all(&folder).is_ok());
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            // However many frames the network takes, hardly any time passes.
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(1)))
            .insert_resource(DataFolder::open_folder(folder.clone()))
            .insert_resource(DistanceSettings::of_view(9))
            .init_resource::<Settings>()
            // The settings would hold the scripts of all tests in this process to the memory
            // of one game.
            .insert_resource(ScriptMemoryInUse(ScriptMemory::new(usize::MAX)))
            .init_resource::<ButtonInput<KeyCode>>()
            .add_plugins((ModsPlugin, RulesPlugins::<ChunkStore>::default()))
            .add_plugins((SavePlugin, MultiplayerPlugin))
            .add_plugins((MainMenuPlugin, ServersPlugin));
        app.update();
        Self { app, folder }
    }

    /// A game whose world is open to others who know the password `sesame`.
    fn host(name: &str) -> (Self, SocketAddr) {
        let mut game = Self::start(name);
        game.app
            .insert_resource(NextState::Pending(AppState::InGame));
        game.app.update();
        let host = Username::new("Host").and_then(|own| {
            Host::open_to_network(own, password("sesame"), Some(&game.folder)).ok()
        });
        let Some(host) = host else {
            unreachable!("a port of this computer is free");
        };
        let port = host.address().map_or(0, |address| address.port());
        game.app.insert_resource(host);
        (game, (Ipv4Addr::LOCALHOST, port).into())
    }

    /// The screen of a player called Anna.
    fn on_the_screen(name: &str) -> Self {
        let mut game = Self::start(name);
        game.app.world_mut().resource_mut::<Settings>().username = Username::new("Anna");
        game.open_screen();
        game
    }

    fn open_screen(&mut self) {
        self.app
            .insert_resource(NextState::Pending(MenuScreen::Multiplayer));
        (0..2).for_each(|_| self.app.update());
    }

    fn press(&mut self, wanted: ServerAction) {
        let mut buttons = self.app.world_mut().query::<(Entity, &ServerAction)>();
        let mut found = buttons.iter(self.app.world());
        let button = found.find(|(_, action)| **action == wanted);
        let Some((entity, _)) = button else {
            unreachable!("{wanted:?} is shown");
        };
        self.app.world_mut().trigger(Activate { entity });
        (0..2).for_each(|_| self.app.update());
    }

    fn type_in(&mut self, text: &str) {
        let typed = Keystroke::Add(text.to_owned());
        self.app.world_mut().write_message(typed);
        self.app.update();
    }

    /// Types `address` and joins the server there.
    fn join(&mut self, address: SocketAddr) {
        self.press(ServerAction::Address);
        self.type_in(&address.to_string());
        self.press(ServerAction::Join);
    }

    fn shows(&mut self, wanted: &str) -> bool {
        let mut texts = self.app.world_mut().query::<&Text>();
        let mut texts = texts.iter(self.app.world());
        texts.any(|text| text.0.contains(wanted))
    }

    fn plays(&self) -> bool {
        *self.app.world().resource::<State<AppState>>().get() == AppState::InGame
    }

    /// Lets both games go on until it `is` so in this one.
    fn wait(&mut self, host: &mut Self, is: impl Fn(&mut Self) -> bool) {
        let began = Instant::now();
        while !is(self) {
            assert!(began.elapsed() < Duration::from_secs(60), "it never came");
            self.app.update();
            host.app.update();
            std::thread::yield_now();
        }
    }
}

// Issues #1234 and #1239; specification/MENUS.md, Multiplayer; specification/MULTIPLAYER.md,
// Joining: the player sees what the world is, gives its password and joins; when it ends
// they read why and can join again, as the server is remembered.
#[test]
fn a_player_joins_by_address_and_reads_why_they_are_back() {
    let (mut host, address) = Game::host("host");
    let mut game = Game::on_the_screen("guest");
    game.join(address);
    game.wait(&mut host, |game| game.shows("World of Host"));
    assert!(game.shows("1 of 8 players") && game.shows("Needs a password"));
    assert_eq!(selected(&game), ServerAction::Password);
    game.type_in("sesame");
    let mut fields = game.app.world_mut().query::<&TextField>();
    let mut typed = fields.iter(game.app.world()).map(|field| &*field.typed);
    assert!(typed.all(|typed| typed != "sesame"), "nobody can read it");
    game.press(ServerAction::Confirm);
    game.wait(&mut host, |game| game.plays());

    host.app.world_mut().remove_resource::<Host>();
    let closed = VisitEnd::Told(ErrorCode::Closed, String::new()).words();
    game.wait(&mut host, |game| game.shows(&closed));
    assert!(!game.plays());
    game.press(ServerAction::Cancel);
    let row = game.app.world().resource::<Servers>().shown().next();
    let row = row.map(|listed| (listed.number, listed.address.clone()));
    let Some((number, remembered)) = row else {
        unreachable!("the server is remembered");
    };
    assert_eq!(remembered, address.into());
    game.press(ServerAction::Forget(number));
    assert_eq!(servers_shown(&game), 0);
    let known = KnownServers::kept_in(Some(&game.folder));
    assert_eq!(known.joined().count(), 0);
}

fn selected(game: &Game) -> ServerAction {
    game.app.world().resource::<Servers>().selected
}

// specification/MULTIPLAYER.md, Joining: when a server is not the one the player used
// before, the game connects only if they agree.
#[test]
fn another_server_is_joined_only_if_the_player_agrees() {
    let (mut host, address) = Game::host("other-host");
    let mut game = Game::on_the_screen("other-guest");
    let mut known = KnownServers::kept_in(Some(&game.folder));
    known.remember(&address.to_string(), [7; 32], None);
    game.join(address);
    let warning = VisitEnd::OtherServer.words();
    game.wait(&mut host, |game| game.shows(&warning));
    assert_eq!(
        selected(&game),
        ServerAction::Cancel,
        "a key held down agrees to nothing"
    );
    assert!(!game.shows("World of Host"));
    game.press(ServerAction::Confirm);
    game.wait(&mut host, |game| game.shows("World of Host"));
    game.press(ServerAction::Cancel);
    let known = |game: &Game| {
        let known = KnownServers::kept_in(Some(&game.folder));
        known.fingerprint(&address.to_string())
    };
    assert_eq!(
        known(&game),
        Some([7; 32]),
        "who does not join is warned again"
    );

    game.press(ServerAction::Join);
    game.wait(&mut host, |game| game.shows(&warning));
    game.press(ServerAction::Confirm);
    game.wait(&mut host, |game| game.shows("World of Host"));
    game.type_in("sesame");
    game.press(ServerAction::Confirm);
    game.wait(&mut host, |game| game.plays());
    assert_ne!(known(&game), Some([7; 32]));
}

// specification/MULTIPLAYER.md, Joining: the player can cancel.
#[test]
fn a_player_gives_up_a_server_that_does_not_answer() {
    let mut game = Game::on_the_screen("patient");
    let silent = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).and_then(|socket| {
        let address = socket.local_addr()?;
        Ok((socket, address))
    });
    let Ok((_silent, address)) = silent else {
        unreachable!("a port of this computer is free");
    };
    game.join(address);
    assert!(game.shows("Asking the server"));
    game.press(ServerAction::Cancel);
    assert!(!game.shows("Asking the server"));
    assert_eq!(selected(&game), ServerAction::Join, "Enter tries again");

    // One that has said what it is, and then nothing more.
    let mut servers = game.app.world_mut().resource_mut::<Servers>();
    servers.add(address.into(), "Hills".to_owned(), true);
    let number = servers.count;
    if let Some(listed) = servers.list.last_mut() {
        listed.answer = Some(Ok(Seen {
            world: "Hills".to_owned(),
            host: "Host".to_owned(),
            players: 1,
            most: 8,
            password: false,
        }));
    }
    game.app.update();
    game.press(ServerAction::Choose(number));
    assert!(game.shows("Joining"));
    assert!(game.app.world().contains_resource::<Visit>());
    game.press(ServerAction::Cancel);
    assert!(!game.app.world().contains_resource::<Visit>());
    assert!(!game.shows("Joining"));
}

// specification/MULTIPLAYER.md, Username: it is asked for when the player joins.
#[test]
fn nobody_joins_without_a_username_or_an_address() {
    let mut game = Game::start("nameless");
    game.open_screen();
    game.press(ServerAction::Join);
    assert!(game.shows(NO_ADDRESS));
    game.type_in("192.168.1.20");
    game.press(ServerAction::Join);
    assert!(game.shows(USERNAME_FORM));
    assert_eq!(selected(&game), ServerAction::Username);
    game.type_in("Ben");
    let username = game.app.world().resource::<Settings>().username.clone();
    assert_eq!(username, Username::new("Ben"));
}

fn pack(at: usize) -> ServerPack {
    ServerPack {
        name: format!("Bells {at}"),
        version: "1.2.3".to_owned(),
        author: "Ben".to_owned(),
        licence: "MIT".to_owned(),
        has_scripts: true,
        here: [Here::Missing, Here::Differs, Here::Same][at % 3],
    }
}

// Issue #1239; specification/MULTIPLAYER.md, Packs of the server.
#[test]
fn a_player_who_lacks_packs_sees_the_packs_of_the_server() {
    let mut game = Game::start("packs");
    let packs = (0..3).map(pack).collect();
    game.app.world_mut().write_message(VisitEnd::Packs(packs));
    (0..4).for_each(|_| game.app.update());
    for wanted in [
        "Bells 0 1.2.3",
        "Ben",
        "MIT",
        "Holds scripts",
        "Missing",
        "Differs",
        "Installed",
    ] {
        assert!(game.shows(wanted), "{wanted}");
    }
}

// specification/INTERFACE.md, The look: no panel is ever cut off.
#[test]
fn the_screen_and_its_longest_dialogs_fit_the_smallest_window() {
    let size = crate::app::SMALLEST_WINDOW;
    let folder = std::env::temp_dir().join("wanderlands-no-servers");
    let mut app = laid_out_menu(1.0, size, DataFolder::Ready(folder));
    app.insert_resource(NextState::Pending(MenuScreen::Multiplayer));
    let fits = |app: &mut App| {
        (0..4).for_each(|_| app.update());
        let mut screens = app.world_mut().query_filtered::<(), With<ServersScreen>>();
        assert_eq!(screens.iter(app.world()).count(), 1);
        let mut panels = app.world_mut().query::<(&Glass, Entity)>();
        let panels: Vec<_> = (panels.iter(app.world()))
            .filter(|(glass, _)| glass.kind == GlassKind::Panel)
            .map(|(_, panel)| panel)
            .collect();
        let window = Rect::from_corners(Vec2::ZERO, size);
        for panel in &panels {
            let panel = app.world().entity(*panel);
            let laid_out = panel.get_components::<(&ComputedNode, &UiGlobalTransform)>();
            let place = laid_out.map(|(node, at)| {
                Rect::from_center_size(at.translation, at.transform_vector2(node.size))
            });
            assert!(place.is_ok_and(|place| inside(place, window)), "{place:?}");
        }
        panels.len()
    };
    let without_dialog = fits(&mut app);
    let button = place_of::<ServerAction>(&mut app, |it| *it == ServerAction::Join);
    assert!(button.is_some(), "it is laid out");
    let packs = VisitEnd::Packs((0..64).map(pack).collect());
    // As long as a server's own words can be (`PROTOCOL.md`, Wire format).
    let told = VisitEnd::Told(ErrorCode::Kicked, "W".repeat(1024));
    for end in [packs, told] {
        app.world_mut().write_message(end);
        assert_eq!(fits(&mut app), without_dialog + 1);
    }
    let wide = "W".repeat(64);
    app.world_mut()
        .resource_mut::<Servers>()
        .open_dialog(Dialog::Ask {
            address: SocketAddr::from((Ipv4Addr::LOCALHOST, 7)).into(),
            name: wide.clone(),
            seen: Some(Seen {
                world: wide.clone(),
                host: wide,
                players: 1,
                most: 8,
                password: true,
            }),
            question: None,
            password: String::new(),
            anyway: false,
        });
    assert_eq!(fits(&mut app), without_dialog + 1);
}

// Issue #1239; specification/MENUS.md, Multiplayer: the list fills and changes by itself;
// PROTOCOL.md, Discovery on the local network: only a server that answers is shown.
#[test]
fn a_world_on_the_network_is_listed_while_it_is_open() {
    let (mut host, address) = Game::host("near-host");
    let mut game = Game::on_the_screen("near-guest");
    let found = |port| Found {
        address: (Ipv4Addr::LOCALHOST, port).into(),
        name: "Hills".to_owned(),
    };
    let meet = |game: &mut Game, worlds: &[Found]| {
        let mut servers = game.app.world_mut().resource_mut::<Servers>();
        servers.meet(worlds.iter());
        game.app.update();
        servers_shown(game)
    };
    // Somebody may tell of a world more than once, and nobody listens at the last.
    let worlds = [found(address.port()), found(address.port()), found(1)];
    assert_eq!(meet(&mut game, &worlds), 0, "it has not answered yet");
    game.wait(&mut host, |game| game.shows("World of Host"));
    assert_eq!(meet(&mut game, &worlds), 1);
    assert!(game.shows("On your network") && !game.shows(NO_SERVERS));
    let mut servers = game.app.world_mut().resource_mut::<Servers>();
    servers.add(
        SocketAddr::from((Ipv4Addr::LOCALHOST, 2)).into(),
        "Joined".to_owned(),
        true,
    );
    assert_eq!(meet(&mut game, &[]), 1, "it was closed");
    assert!(game.shows("Joined") && game.shows(NO_SERVERS));
}

fn servers_shown(game: &Game) -> usize {
    game.app.world().resource::<Servers>().shown().count()
}

// The player sees what they type, also in a text longer than its field.
#[test]
fn a_text_longer_than_its_field_shows_its_end() {
    use crate::menu::text_field::FieldCaret;
    let folder = std::env::temp_dir().join("wanderlands-no-servers");
    let mut app = laid_out_menu(1.0, Vec2::new(1280.0, 720.0), DataFolder::Ready(folder));
    app.add_plugins((crate::menu::ControlsPlugin, crate::theme::ThemePlugin));
    app.insert_resource(NextState::Pending(MenuScreen::Multiplayer));
    for length in [5, 250] {
        (0..2).for_each(|_| app.update());
        let mut servers = app.world_mut().resource_mut::<Servers>();
        servers.selected = ServerAction::Address;
        servers.address = "w".repeat(length);
        (0..4).for_each(|_| app.update());
        let field = place_of::<ServerAction>(&mut app, |it| *it == ServerAction::Address);
        let mut carets = app.world_mut().query_filtered::<Entity, With<FieldCaret>>();
        let carets: Vec<_> = carets.iter(app.world()).collect();
        let shown = carets.into_iter().any(|caret| {
            let caret = app.world().entity(caret);
            let laid_out = caret.get_components::<(&ComputedNode, &UiGlobalTransform)>();
            laid_out.is_ok_and(|(node, at)| {
                let place = Rect::from_center_size(at.translation, node.size);
                node.size.x > 0.0 && field.is_some_and(|(field, _)| inside(place, field))
            })
        });
        assert!(shown, "{length} letters");
    }
}

//! A guest's game uses the packs of the server, and only those
//! (`specification/MULTIPLAYER.md`, Packs of the server). Until packs have a
//! format, the files in the mods folder stand for them (`PROTOCOL.md`, Packs
//! and scripts).

#![expect(
    clippy::expect_used,
    reason = "a test fails by panicking; rule 28 covers non-test code"
)]

use std::fs;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::time::Duration;

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;

use wanderlands::app_state::AppState;
use wanderlands::difficulty::Difficulty;
use wanderlands::messages::MessageLog;
use wanderlands::mods::{Here, ModsPlugin};
use wanderlands::multiplayer::MultiplayerPlugin;
use wanderlands::multiplayer::certificate::Certificate;
use wanderlands::multiplayer::host::Host;
use wanderlands::multiplayer::visit::{Visit, VisitEnd};
use wanderlands::player::username::Username;
use wanderlands::protocol::{ErrorCode, State};
use wanderlands::rules::RulesPlugins;
use wanderlands::save::{ChunkStore, SavePlugin};
use wanderlands::scripting::content::{active, core, install};
use wanderlands::scripting::{MIB, ScriptMemory, ScriptMemoryInUse};
use wanderlands::storage::DataFolder;
use wanderlands::world::new_world::NewWorldSettings;
use wanderlands::world::simulation::DistanceSettings;
use wanderlands::worldgen::WorldSeed;

const BELL: &str = r#"item { id = "bells:item:bell" }"#;
const LAMP: &str = r#"item { id = "lamps:item:lamp" }"#;
const OTHER_LAMP: &str = r#"item { id = "lamps:item:lantern" }"#;
const BROKEN: &str = "item {";
/// Needs about 20 MiB.
const LARGE: &str = r#"local much = string.rep("wide", 5 * 1024 * 1024)
    item { id = "large:item:thing" }"#;

type Files<'a> = &'a [(&'a str, &'a str)];

/// A game without a window, with a data folder of its own that is removed at
/// the end.
struct Game {
    app: App,
    folder: PathBuf,
}

impl Drop for Game {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

impl Game {
    fn start(name: &str, mods: Files) -> Self {
        let folder = std::env::temp_dir().join(format!(
            "wanderlands-packs-of-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("mods")).expect("the mods folder can be made");
        for (name, source) in mods {
            let file = folder.join("mods").join(format!("{name}.lua"));
            fs::write(file, source).expect("the mod can be written");
        }
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            // However many frames the network takes, hardly any time passes.
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(1)))
            .insert_resource(DataFolder::open_folder(folder.clone()))
            .insert_resource(DistanceSettings::of_view(9))
            .add_plugins((ModsPlugin, RulesPlugins::<ChunkStore>::default()))
            .add_plugins((SavePlugin, MultiplayerPlugin));
        app.update();
        Self { app, folder }
    }

    fn told(&self) -> Vec<String> {
        let log = self.app.world().resource::<MessageLog>();
        log.messages().map(|message| message.text.clone()).collect()
    }
}

/// A guest who has the mods `guest` and comes to a world with the mods `host`,
/// and why they could not join.
fn visit(host: Files, guest: Files, memory: Option<u64>) -> (Game, Game, Option<VisitEnd>) {
    let name = |name| Username::new(name).expect("it is a username");
    let mut host = Game::start("host", host);
    host.app.insert_resource(NewWorldSettings {
        seed: Some(WorldSeed::chosen(1238)),
        difficulty: Difficulty::Peaceful,
        ..default()
    });
    (host.app.world_mut())
        .resource_mut::<NextState<AppState>>()
        .set(AppState::InGame);
    host.app.update();
    let own = Certificate::new().expect("a certificate can be made");
    let any = (Ipv4Addr::LOCALHOST, 0).into();
    let open = Host::open(name("Host"), any, &own).expect("the world can be opened");
    let address = open.address().expect("it is open");
    host.app.insert_resource(open);

    let mut guest = Game::start("guest", guest);
    if let Some(mib) = memory {
        let memory = ScriptMemory::new((mib * MIB) as usize);
        guest.app.insert_resource(ScriptMemoryInUse(memory));
    }
    // Both games are in this program, which has one content. The host has its
    // own already; the guest has to bring theirs.
    install(core());
    let visit = Visit::to(address, name("Anna"), 9, None).expect("the address can be asked");
    guest.app.insert_resource(visit);
    loop {
        host.app.update();
        guest.app.update();
        let mut ends = guest.app.world_mut().resource_mut::<Messages<VisitEnd>>();
        let end = ends.drain().next();
        if end.is_some() {
            return (host, guest, end);
        }
        let visit = guest.app.world().get_resource::<Visit>();
        if visit.is_some_and(|visit| visit.state() == State::Playing) {
            guest.app.update();
            return (host, guest, None);
        }
        std::thread::yield_now();
    }
}

fn knows(item: &str) -> bool {
    active().item(item).is_some()
}

#[test]
fn a_guest_plays_with_the_packs_of_the_server_and_no_others_until_they_leave() {
    let _alone = crate::content_to_itself();
    let (_host, mut guest, end) = visit(
        &[("lamps", LAMP)],
        &[("bells", BELL), ("lamps", LAMP)],
        None,
    );
    assert_eq!(end, None, "nothing is asked");
    assert!(knows("lamps:item:lamp"));
    assert!(!knows("bells:item:bell"), "the guest's own mod is not used");
    guest.app.world_mut().remove_resource::<Visit>();
    guest.app.update();
    guest.app.update();
    assert!(!knows("lamps:item:lamp"), "nothing is left of the server");
}

#[test]
fn a_guest_who_lacks_packs_of_the_server_is_told_which_and_does_not_join() {
    let _alone = crate::content_to_itself();
    let (_host, _guest, end) = visit(
        &[("bells", BELL), ("lamps", LAMP), ("thing", LAMP)],
        &[("bells", BELL), ("lamps", OTHER_LAMP)],
        None,
    );
    let end = end.expect("they do not join");
    let VisitEnd::Packs(packs) = &end else {
        unreachable!("{end:?}");
    };
    let marked: Vec<_> = packs.iter().map(|it| (it.name.as_str(), it.here)).collect();
    let expected = [
        ("bells", Here::Same),
        ("lamps", Here::Differs),
        ("thing", Here::Missing),
    ];
    assert_eq!(marked, expected);
    assert!(packs.iter().all(|pack| pack.has_scripts));
    let words = end.words();
    for part in ["lamps (differs)", "thing (missing)"] {
        assert!(words.contains(part), "{part:?} in {words:?}");
    }
    assert!(!words.contains("bells"), "{words}");
    assert!(!knows("bells:item:bell"), "nothing was loaded");
}

#[test]
fn a_pack_of_the_server_that_cannot_be_read_here_differs() {
    let _alone = crate::content_to_itself();
    let too_large = "-".repeat(300 * 1024);
    let (_host, _guest, end) = visit(&[("lamps", LAMP)], &[("lamps", &too_large)], None);
    let Some(VisitEnd::Packs(packs)) = &end else {
        unreachable!("{end:?}");
    };
    assert_eq!(packs[0].here, Here::Differs);
}

#[test]
fn a_pack_that_fails_never_stops_the_game_and_is_named() {
    let _alone = crate::content_to_itself();
    // It fails on both sides, so both have the same content.
    let packs = [("bells", BELL), ("cracked", BROKEN)];
    let (host, guest, end) = visit(&packs, &packs, None);
    assert_eq!(end, None);
    assert!(knows("bells:item:bell"), "the others are there");
    for game in [&host, &guest] {
        let told = game.told();
        assert!(told.iter().any(|it| it.contains("\"cracked\"")), "{told:?}");
    }
    drop((host, guest));

    // This one fails only here, unlike the other.
    let packs = [("bells", BELL), ("cracked", BROKEN), ("large", LARGE)];
    let (_host, _guest, end) = visit(&packs, &packs, Some(16));
    let failed = VisitEnd::Told(ErrorCode::PackFailed, "large".to_owned());
    assert_eq!(end, Some(failed.clone()));
    assert!(failed.words().contains("\"large\""));
    assert!(!knows("bells:item:bell"), "nothing is left of the server");
}

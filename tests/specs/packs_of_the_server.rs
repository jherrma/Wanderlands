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

use wanderlands::app_state::{AppState, InGameOverlay};
use wanderlands::controls::Action;
use wanderlands::difficulty::Difficulty;
use wanderlands::inventory::clicks::{Click, ScreenSlot, SlotClicked};
use wanderlands::inventory::pointer::HeldStack;
use wanderlands::inventory::{Inventory, Slot};
use wanderlands::items::stack::ItemStack;
use wanderlands::messages::MessageLog;
use wanderlands::mods::{Here, ModsPlugin};
use wanderlands::multiplayer::MultiplayerPlugin;
use wanderlands::multiplayer::certificate::Certificate;
use wanderlands::multiplayer::host::Host;
use wanderlands::multiplayer::visit::{Visit, VisitEnd};
use wanderlands::player::input::PlayerInput;
use wanderlands::player::local::LocalPlayer;
use wanderlands::player::screens::OpenScreen;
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
const LAMP_FROM_STRING: &str = r#"item { id = "lamps:item:lamp" }
    recipe { pattern = { "S" }, keys = { S = "wanderlands:item:string" },
             output = "lamps:item:lamp" }"#;
/// Needs about 20 MiB.
const LARGE: &str = r#"local much = string.rep("wide", 5 * 1024 * 1024)
    item { id = "large:item:thing" }"#;

/// A test waits for the other game for no more frames than this: a minute of its time.
const MOST_FRAMES: u32 = 60_000;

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

    /// Enters a new world, alone.
    fn enter_new_world(&mut self) {
        self.app.insert_resource(NewWorldSettings {
            seed: Some(WorldSeed::chosen(1238)),
            difficulty: Difficulty::Peaceful,
            ..default()
        });
        (self.app.world_mut())
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        self.app.update();
    }

    /// The player at this computer.
    fn own(&mut self) -> Entity {
        let world = self.app.world_mut();
        let mut own = world.query_filtered::<Entity, With<LocalPlayer>>();
        own.single(world).expect("they are in the world")
    }

    /// What `player` has on the pointer.
    fn held(&self, player: Entity) -> Option<ItemStack> {
        let held = self.app.world().get::<HeldStack>(player);
        held.and_then(|held| held.0.clone())
    }

    fn open_inventory(&mut self) {
        let player = self.own();
        let world = self.app.world_mut();
        let mut input = world.get_mut::<PlayerInput>(player).expect("they play");
        input.trigger(Action::Inventory, 1);
        self.app.update();
        let world = self.app.world_mut();
        let mut input = world.get_mut::<PlayerInput>(player).expect("they play");
        input.end_frame();
    }

    /// The player puts the stack of the first slot into the grid and takes what is
    /// made of it.
    fn craft_from_the_first_slot(&mut self) {
        let player = self.own();
        for slot in [Slot::Hotbar(0), Slot::Craft(0), Slot::Output] {
            self.app.world_mut().write_message(SlotClicked {
                player,
                slot: ScreenSlot::Own(slot),
                click: Click::Left,
            });
        }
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
    host.enter_new_world();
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
    let visit =
        Visit::to(&address.into(), name("Anna"), 9, None).expect("the address can be asked");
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

// specification/MULTIPLAYER.md, Ways to play and Untrusted input: the same rules hold
// alone and together, and the server's result always counts.
#[test]
fn a_recipe_of_a_script_works_alone_and_for_a_guest_and_the_server_decides_what_it_makes() {
    let _alone = crate::content_to_itself();
    let packs = [("lamps", LAMP_FROM_STRING)];
    let string = ItemStack::new("wanderlands:item:string", 1);
    let lamp = Some(ItemStack::new("lamps:item:lamp", 1));
    let give = |game: &mut Game, player| {
        let inventory = game.app.world_mut().get_mut::<Inventory>(player);
        assert_eq!(inventory.map(|mut it| it.add(&string)), Some(1));
    };

    let mut alone = Game::start("alone", &packs);
    alone.enter_new_world();
    let player = alone.own();
    give(&mut alone, player);
    alone.open_inventory();
    alone.craft_from_the_first_slot();
    alone.app.update();
    assert_eq!(alone.held(player), lamp);
    drop(alone);

    let (mut host, mut guest, end) = visit(&packs, &packs, None);
    assert_eq!(end, None);
    // Once they have joined, the guest changes the recipe in their game.
    let of_server = active();
    let script = LAMP_FROM_STRING.replace("output", "count = 9, output");
    let (changed, errors) = core().extended(&[("mods/lamps.lua".to_owned(), script)]);
    assert_eq!(errors, []);
    let changed = Box::leak(Box::new(changed));
    let mut left = MOST_FRAMES;
    let mut frame = |host: &mut Game, guest: &mut Game| {
        left -= 1;
        assert!(left > 0, "what the test waits for never comes");
        install(of_server);
        host.app.update();
        install(changed);
        guest.app.update();
        std::thread::yield_now();
    };

    let own = guest.own();
    let world = host.app.world_mut();
    let mut others = world.query_filtered::<Entity, (With<OpenScreen>, Without<LocalPlayer>)>();
    let anna = loop {
        if let Ok(anna) = others.single(host.app.world()) {
            break anna;
        }
        frame(&mut host, &mut guest);
    };
    give(&mut host, anna);
    guest.open_inventory();
    let has_string = |game: &Game, player| {
        let inventory = game.app.world().get::<Inventory>(player);
        inventory.is_some_and(|it| it.get(Slot::Hotbar(0)) == Some(&string))
    };
    let is_open = |game: &Game, player| {
        let open = game.app.world().get::<OpenScreen>(player);
        open.is_some_and(|it| it.screen() == InGameOverlay::Inventory)
    };
    while !(has_string(&guest, own) && is_open(&host, anna)) {
        frame(&mut host, &mut guest);
    }
    guest.craft_from_the_first_slot();
    while guest.held(own).is_none_or(|held| held == string) {
        frame(&mut host, &mut guest);
    }
    assert_eq!(guest.held(own), lamp, "not what their own game would make");
    assert_eq!(host.held(anna), lamp);
}

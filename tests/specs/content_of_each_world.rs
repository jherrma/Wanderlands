//! What the mods of a world add belongs to that world
//! (`specification/PACKS.md`, Worlds; `specification/MULTIPLAYER.md`, The same
//! world plays by the same rules). A new world takes the mods that lie in the
//! mods folder.

#![expect(
    clippy::expect_used,
    reason = "a test fails by panicking; rule 28 covers non-test code"
)]

use std::fs;
use std::path::PathBuf;

use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;

use wanderlands::app_state::AppState;
use wanderlands::creatures::kinds;
use wanderlands::difficulty::Difficulty;
use wanderlands::messages::MessageLog;
use wanderlands::mods::{Here, ModsPlugin, lacking};
use wanderlands::rules::RulesPlugins;
use wanderlands::save::{
    ChunkStore, OpenWorld, SavePlugin, SaveWorldError, Saved, WorldPacks, WorldSaver,
    open_saved_world,
};
use wanderlands::scripting::content::{active, core};
use wanderlands::storage::{DataFolder, WorldId};
use wanderlands::world::new_world::NewWorldSettings;
use wanderlands::world::simulation::DistanceSettings;
use wanderlands::world::streaming::{MadeWorld, WorldOpens};
use wanderlands::worldgen::WorldSeed;

const LAMP: &str = "lamps:block:lamp";
const LAMPS: &str = r#"
    item { id = "lamps:item:oil" }
    block { id = "lamps:block:lamp", texture = "wanderlands:block/dirt", hardness = 1,
            tool = "pickaxe" }
    recipe { pattern = { "OO" }, keys = { O = "lamps:item:oil" }, output = "lamps:item:lamp" }
    creature {
      id = "lamps:creature:moth", nature = "friendly", health = 2,
      grown = { model = "lamps:model/creature/moth", width = 0.4, height = 0.4, hit = { 1, 1, 1 } },
    }
"#;
const BELLS: &str = r#"item { id = "bells:item:bell" }"#;

/// The game without a window, on the main menu, with a data folder of its own
/// that is removed at the end.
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
    fn start(test: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("wanderlands-content-{}-{test}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(DataFolder::open_folder(folder.clone()))
            .insert_resource(DistanceSettings::of_view(9))
            .add_plugins((
                ModsPlugin,
                RulesPlugins::<ChunkStore>::default(),
                SavePlugin,
            ));
        app.update();
        fs::create_dir_all(folder.join("mods")).expect("the mods folder can be made");
        Self { app, folder }
    }

    fn put_mod(&self, name: &str, source: &str) {
        fs::write(self.folder.join("mods").join(name), source).expect("the mod can be written");
    }

    fn take_mod(&self, name: &str) {
        fs::remove_file(self.folder.join("mods").join(name)).expect("the mod can be removed");
    }

    fn go_to(&mut self, state: AppState) {
        self.app
            .world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(state);
        self.app.update();
    }

    fn open_new_world(&mut self) {
        self.app.insert_resource(NewWorldSettings {
            seed: Some(WorldSeed::chosen(1231)),
            difficulty: Difficulty::Peaceful,
            ..default()
        });
        self.go_to(AppState::InGame);
        assert!(self.app.world().contains_resource::<MadeWorld>());
    }

    fn open_saved(&mut self, id: WorldId) {
        let folder = self.app.world().resource::<DataFolder>();
        let opening = open_saved_world(folder, id).expect("the save opens");
        opening.enter(self.app.world_mut());
        self.app.update();
    }

    fn leave(&mut self) {
        self.go_to(AppState::MainMenu);
        assert!(!self.app.world().contains_resource::<MadeWorld>());
    }

    fn save(&mut self) -> WorldId {
        let saved: Result<Saved, SaveWorldError> = self
            .app
            .world_mut()
            .run_system_once(|mut saver: WorldSaver| saver.save())
            .expect("the save runs");
        saved.expect("the world is saved");
        let open = self.app.world().resource::<OpenWorld>();
        open.id.expect("the world has an id")
    }

    /// The mods of the saved world `id` that are not here as it was saved with them.
    fn lacks(&self, id: WorldId) -> Vec<(String, Here)> {
        let folder = self.app.world().resource::<DataFolder>();
        let saved = open_saved_world(folder, id).expect("the save opens");
        let packs = saved.metadata().settings.packs.as_ref();
        let lacks = lacking(folder, packs.expect("the save lists its mods"));
        lacks
            .into_iter()
            .map(|(pack, here)| (pack.id, here))
            .collect()
    }

    /// How many messages name the mod `name`.
    fn told_of(&self, name: &str) -> usize {
        let log = self.app.world().resource::<MessageLog>();
        log.messages().filter(|m| m.text.contains(name)).count()
    }
}

/// Which of the kinds of the lamps the game knows: the item, the block, the
/// creature and the recipe.
fn lamps_known() -> [bool; 4] {
    [
        active().item("lamps:item:oil").is_some(),
        active().block(LAMP).is_some(),
        kinds::kind("lamps:creature:moth").is_some(),
        active().takes("lamps:item:oil").is_some(),
    ]
}

fn knows_bells() -> bool {
    active().item("bells:item:bell").is_some()
}

#[test]
fn nothing_of_the_mods_of_a_world_is_left_after_leaving_it() {
    let _alone = crate::content_to_itself();
    let mut game = Game::start("left");
    game.put_mod("lamps.lua", LAMPS);
    game.open_new_world();
    assert_eq!(lamps_known(), [true; 4], "the world has its mods");

    game.leave();
    assert_eq!(lamps_known(), [false; 4], "no world is open");
    assert_eq!(active().items().len(), core().items().len());

    game.take_mod("lamps.lua");
    game.open_new_world();
    assert_eq!(lamps_known(), [false; 4], "a world without mods is open");
}

#[test]
fn two_worlds_opened_one_after_the_other_each_have_their_own_content() {
    let _alone = crate::content_to_itself();
    let mut game = Game::start("two");
    game.put_mod("lamps.lua", LAMPS);
    game.open_new_world();
    assert_eq!((lamps_known(), knows_bells()), ([true; 4], false));
    game.leave();

    game.take_mod("lamps.lua");
    game.put_mod("bells.lua", BELLS);
    game.open_new_world();
    assert_eq!((lamps_known(), knows_bells()), ([false; 4], true));
}

#[test]
fn a_saved_world_opened_without_its_mod_keeps_the_blocks_of_it_until_the_mod_is_back() {
    // specification/PACKS.md, Worlds: what the pack added comes back when the
    // pack is back.
    let _alone = crate::content_to_itself();
    let mut game = Game::start("back");
    game.put_mod("lamps.lua", LAMPS);
    game.open_new_world();
    let mut world = game.app.world_mut().resource_mut::<MadeWorld>();
    let place = world.start_feet().floor().as_ivec3() + IVec3::Y * 20;
    assert_eq!(world.set_block(place, LAMP), Ok(()));
    let id = game.save();
    game.leave();

    let lamp_in = |game: &Game| {
        let world = game.app.world().resource::<MadeWorld>();
        world.block_id(place) == Some(LAMP)
    };
    game.take_mod("lamps.lua");
    game.open_saved(id);
    assert!(lamp_in(&game), "the block is kept");
    assert_eq!(lamps_known(), [false; 4], "the game does not know it");
    game.save();
    game.leave();

    game.put_mod("lamps.lua", LAMPS);
    game.open_saved(id);
    assert!(lamp_in(&game), "the block came through the save");
    assert_eq!(lamps_known(), [true; 4], "the saved world has its mods");
}

#[test]
fn a_world_has_its_content_before_anything_of_it_is_there() {
    #[derive(Resource, Default)]
    struct Told(Vec<bool>);
    let _alone = crate::content_to_itself();
    let mut game = Game::start("before");
    game.app.init_resource::<Told>().add_observer(
        |_: On<WorldOpens>, land: Option<Res<MadeWorld>>, mut told: ResMut<Told>| {
            told.0.push(land.is_some());
        },
    );
    game.open_new_world();
    let id = game.save();
    game.leave();
    game.open_saved(id);
    let told = &game.app.world().resource::<Told>().0;
    assert_eq!(
        *told,
        [false, false],
        "once for each opening, before its land"
    );
}

#[test]
fn opening_worlds_with_the_same_mods_again_keeps_no_second_copy_of_their_content() {
    // What a script defines is never given back, so a copy for each opening
    // would fill the memory.
    let _alone = crate::content_to_itself();
    let mut game = Game::start("again");
    game.put_mod("bells.lua", BELLS);
    game.open_new_world();
    let first = active();
    game.leave();
    game.open_new_world();
    assert!(knows_bells());
    assert!(std::ptr::eq(first, active()));
}

#[test]
fn the_player_is_told_of_a_broken_mod_when_a_world_opens_with_it() {
    // specification/MENUS.md, Messages: a message names the mod that failed.
    let _alone = crate::content_to_itself();
    let mut game = Game::start("broken");
    game.put_mod("cracked.lua", "item {");
    game.put_mod("bells.lua", BELLS);
    assert_eq!(game.told_of("cracked"), 0, "no world has used it");
    for times in 1..=2 {
        game.open_new_world();
        assert_eq!(game.told_of("cracked"), times);
        assert!(knows_bells(), "the other mod is there");
        game.leave();
    }
    game.take_mod("cracked.lua");
    game.open_new_world();
    assert_eq!(game.told_of("cracked"), 2, "this world does not use it");
}

#[test]
fn a_saved_world_has_the_mods_it_was_made_with_and_no_others() {
    let _alone = crate::content_to_itself();
    let mut game = Game::start("listed");
    let mods = game.folder.join("mods");
    fs::remove_dir(&mods).expect("there is no mods folder yet");
    game.open_new_world();
    let without = game.save();
    game.leave();
    fs::create_dir(&mods).expect("the mods folder can be made");
    game.put_mod("lamps.lua", LAMPS);
    game.open_new_world();
    let with_lamps = game.save();
    game.leave();
    game.put_mod("bells.lua", BELLS);

    // Each is saved again in between: it lists the same then.
    for _ in 0..2 {
        for (id, lamps) in [(without, false), (with_lamps, true)] {
            assert_eq!(game.lacks(id), []);
            game.open_saved(id);
            assert_eq!((lamps_known(), knows_bells()), ([lamps; 4], false));
            game.save();
            game.leave();
        }
    }
}

#[test]
fn a_saved_world_names_the_mods_that_are_missing_or_changed_since() {
    let _alone = crate::content_to_itself();
    let mut game = Game::start("lacking");
    game.put_mod("bells.lua", BELLS);
    game.put_mod("lamps.lua", LAMPS);
    game.open_new_world();
    let id = game.save();
    game.leave();
    assert_eq!(game.lacks(id), []);

    game.take_mod("lamps.lua");
    game.put_mod("bells.lua", &format!("{BELLS} -- louder"));
    let lamps = ("lamps".to_owned(), Here::Missing);
    assert_eq!(
        game.lacks(id),
        [("bells".to_owned(), Here::Differs), lamps.clone()]
    );
    // Opened all the same and saved, it has the new bells and still wants its lamps.
    game.open_saved(id);
    game.save();
    game.leave();
    assert_eq!(game.lacks(id), [lamps]);
}

#[test]
fn a_save_that_lists_no_mods_takes_those_that_are_there() {
    // No spec says what a save from before worlds listed their mods uses. It keeps
    // what it had until then: all that lie in the folder.
    let _alone = crate::content_to_itself();
    let mut game = Game::start("unlisted");
    game.open_new_world();
    game.app.world_mut().remove_resource::<WorldPacks>();
    let id = game.save();
    game.leave();
    game.put_mod("bells.lua", BELLS);
    game.open_saved(id);
    assert!(knows_bells());
    game.save();
    assert_eq!(game.lacks(id), [], "from now on it lists them");
}

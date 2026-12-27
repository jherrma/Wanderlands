//! The rules of the game run without a window, a graphics chip, a sound device
//! and without any picture or sound loaded (`specification/SERVER.md`, The
//! server). Each test plays a world as a server would run it: the rules
//! ([`RulesPlugins`]), the ones the game itself starts with, and saving, beside
//! nothing but the engine's time, tasks and states. The numbers are those of
//! `game-mechanics/`.

use std::time::Duration;

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use wanderlands::app_state::AppState;
use wanderlands::assets::lookup::AssetLookup;
use wanderlands::blocks::contents::BlockContents;
use wanderlands::blocks::kinds::crops::{Crop, TILLED_DIRT_ID, is_wet, stage};
use wanderlands::blocks::kinds::furnace::{FURNACE_ID, is_lit};
use wanderlands::creatures::Creature;
use wanderlands::creatures::body::CreatureBody;
use wanderlands::creatures::summon::SummonCreature;
use wanderlands::difficulty::Difficulty;
use wanderlands::items::stack::ItemStack;
use wanderlands::rules::RulesPlugins;
use wanderlands::save::{ChunkStore, SavePlugin};
use wanderlands::world::new_world::NewWorldSettings;
use wanderlands::world::simulation::DistanceSettings;
use wanderlands::world::streaming::MadeWorld;
use wanderlands::worldgen::WorldSeed;

const STONE: &str = "wanderlands:block:stone";
const WATER: &str = "wanderlands:fluid:water";
const LAVA: &str = "wanderlands:fluid:lava";
const SAND: &str = "wanderlands:block:sand";
const LOG: &str = "wanderlands:block:log";
const LEAVES: &str = "wanderlands:block:leaves";
const TORCH: &str = "wanderlands:block:torch";
const COW: &str = "wanderlands:creature:cow";

/// How far the stone floor of a test reaches from its middle.
const FLOOR: i32 = 12;

/// A new world that is played without a window, and a stone floor high over the
/// place where its player starts, for the test to build on.
struct Server {
    app: App,
    /// The place above the middle of the floor.
    middle: IVec3,
}

impl Server {
    fn start() -> Self {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            // One game tick in each update, however long it takes.
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                50,
            )))
            .add_plugins((RulesPlugins::<ChunkStore>::default(), SavePlugin))
            .insert_resource(DistanceSettings::of_view(9))
            // On peaceful nothing explodes on the floor.
            .insert_resource(NewWorldSettings {
                seed: Some(WorldSeed::chosen(1229)),
                difficulty: Difficulty::Peaceful,
                ..default()
            });
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        let start = app.world().resource::<MadeWorld>().start_feet();
        let middle = start.floor().as_ivec3() + IVec3::Y * 20;
        let mut server = Self { app, middle };
        for x in -FLOOR..=FLOOR {
            for z in -FLOOR..=FLOOR {
                server.put(IVec3::new(x, -1, z), STONE);
            }
        }
        server
    }

    /// Puts the block `id` at `place`, seen from the middle of the floor.
    fn put(&mut self, place: IVec3, id: &str) {
        let place = self.middle + place;
        let mut world = self.app.world_mut().resource_mut::<MadeWorld>();
        assert_eq!(world.set_block(place, id), Ok(()), "{id} at {place}");
    }

    fn world(&self) -> &MadeWorld {
        self.app.world().resource::<MadeWorld>()
    }

    fn block(&self, place: IVec3) -> Option<&str> {
        self.world().block_id(self.middle + place)
    }

    fn run(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.app.update();
        }
    }

    /// Puts `fluid` at the end of a channel one block wide and gives the level
    /// it has at each block of it after `ticks` ticks.
    fn levels_in_a_channel(&mut self, fluid: &str, ticks: u32) -> Vec<Option<u8>> {
        let along = |x| IVec3::new(x, 0, 0);
        for x in -1..=10 {
            self.put(along(x) + IVec3::Z, STONE);
            self.put(along(x) - IVec3::Z, STONE);
        }
        self.put(along(-1), STONE);
        self.put(along(0), fluid);
        self.run(ticks);
        (1..=9)
            .map(|x| {
                (self.block(along(x)) == Some(fluid))
                    .then(|| self.world().fluid_level(self.middle + along(x)))
                    .flatten()
            })
            .collect()
    }
}

#[test]
fn the_rules_bring_no_window_and_load_no_picture_and_no_sound() {
    let mut server = Server::start();
    server.run(20);
    let app = &mut server.app;
    let mut windows = app.world_mut().query::<&Window>();
    assert_eq!(windows.iter(app.world()).count(), 0, "windows");
    let mut cameras = app.world_mut().query::<&Camera>();
    assert_eq!(cameras.iter(app.world()).count(), 0, "cameras");
    let world = app.world();
    assert!(!world.contains_resource::<AssetServer>(), "loads files");
    assert!(!world.contains_resource::<AssetLookup>(), "finds assets");
    assert!(!world.contains_resource::<Assets<Image>>(), "pictures");
    assert!(!world.contains_resource::<Assets<Mesh>>(), "shapes");
    assert!(!world.contains_resource::<Assets<AudioSource>>(), "sounds");
}

#[test]
fn water_and_lava_flow_without_a_window() {
    // game-mechanics/FLUIDS.md: water comes 7 blocks far, one every 5 ticks,
    // and its level is the blocks it travelled; lava comes 3 blocks far, one
    // every 30 ticks, and its level grows by 2 for each.
    let water = Server::start().levels_in_a_channel(WATER, 60);
    let mut far: Vec<Option<u8>> = (1..=7).map(Some).collect();
    far.resize(9, None);
    assert_eq!(water, far, "water");
    let lava = Server::start().levels_in_a_channel(LAVA, 150);
    let mut far = vec![Some(2), Some(4), Some(6)];
    far.resize(9, None);
    assert_eq!(lava, far, "lava");
}

#[test]
fn a_furnace_smelts_without_a_window() {
    // game-mechanics/FURNACE.md: smelting takes 200 ticks.
    let mut server = Server::start();
    server.put(IVec3::ZERO, FURNACE_ID);
    let place = server.middle;
    let mut contents = server.app.world_mut().resource_mut::<BlockContents>();
    let Some(furnace) = contents.furnace_mut(place) else {
        unreachable!("the place is inside the world's height");
    };
    furnace.slots.input = Some(ItemStack::new("wanderlands:item:raw_iron", 1));
    furnace.slots.fuel = Some(ItemStack::new("wanderlands:item:coal", 1));
    server.run(100);
    assert!(is_lit(server.world().block_states(place)), "it burns");
    server.run(105);
    let contents = server.app.world().resource::<BlockContents>();
    assert_eq!(
        contents
            .furnace(place)
            .and_then(|it| it.slots.output.clone()),
        Some(ItemStack::new("wanderlands:item:iron_ingot", 1))
    );
}

#[test]
fn sand_falls_without_a_window() {
    // specification/FALLING-BLOCKS.md: sand with nothing under it falls and
    // becomes a block again where it lands.
    let mut server = Server::start();
    let above = IVec3::Y * 8;
    server.put(above, SAND);
    server.run(60);
    assert_eq!(server.block(above), None, "where it was");
    assert_eq!(server.block(IVec3::ZERO), Some(SAND), "on the floor");
}

#[test]
fn leaves_without_a_log_decay_without_a_window_and_the_others_stay() {
    // game-mechanics/MISC.md, Decay: 3 in 4096 at every tick for a leaves block
    // connected to no log, so half of them are gone within about 940 ticks.
    let mut server = Server::start();
    let loose: Vec<IVec3> = (0..16).map(|i| IVec3::new(i % 4, 3, i / 4)).collect();
    let held: Vec<IVec3> = (1..=3).map(|x| IVec3::new(-8 + x, 0, 0)).collect();
    server.put(IVec3::new(-8, 0, 0), LOG);
    for &place in loose.iter().chain(&held) {
        server.put(place, LEAVES);
    }
    server.run(940);
    let left = |places: &[IVec3]| {
        let left = places.iter().filter(|&&at| server.block(at).is_some());
        left.count()
    };
    assert!(left(&loose) < loose.len(), "none decayed");
    assert_eq!(left(&held), held.len(), "those at the log");
}

#[test]
fn a_crop_grows_without_a_window() {
    // game-mechanics/CROPS.md: tilled dirt beside water is wet after 160 ticks,
    // and a crop on it takes at most 15 minutes for its 7 steps.
    let mut server = Server::start();
    let (dirt, water) = (IVec3::new(0, -1, 0), IVec3::new(1, -1, 0));
    server.put(water - IVec3::Y, STONE);
    server.put(water, WATER);
    server.put(dirt, TILLED_DIRT_ID);
    server.put(dirt + IVec3::Y, Crop::Wheat.id());
    server.put(IVec3::new(-1, 0, 0), TORCH);
    let growing = server.middle;
    let stage_now = |server: &Server| stage(server.world().block_states(growing));
    assert_eq!(stage_now(&server), 0, "just planted");
    server.run(200);
    let states = server.world().block_states(growing - IVec3::Y);
    assert!(is_wet(states), "the water wets the tilled dirt");
    server.run(15 * 60 * 20 / 7);
    assert_eq!(server.block(IVec3::ZERO), Some(Crop::Wheat.id()));
    assert!(stage_now(&server) > 0, "it has not grown");
}

#[test]
fn creatures_walk_about_without_a_window() {
    // specification/CREATURES.md: friendly creatures wander.
    let mut server = Server::start();
    let feet = server.middle.as_vec3() + Vec3::new(0.5, 0.0, 0.5);
    server.app.world_mut().write_message(SummonCreature {
        kind: COW.to_owned(),
        young: false,
        feet,
        yaw: 0.0,
    });
    server.run(2);
    let mut cows = server.app.world_mut().query::<(Entity, &CreatureBody)>();
    let found = cows
        .iter(server.app.world())
        .find(|(_, body)| body.feet.distance(feet) < 1.0);
    let Some((cow, _)) = found else {
        unreachable!("the cow was summoned onto the floor");
    };
    let mut furthest: f32 = 0.0;
    for _ in 0..1200 {
        server.run(1);
        let cow = server.app.world().entity(cow);
        assert!(cow.contains::<Creature>());
        if let Some(body) = cow.get::<CreatureBody>() {
            furthest = furthest.max(body.feet.xz().distance(feet.xz()));
        }
    }
    assert!(furthest > 1.0, "it only came {furthest} blocks far");
}

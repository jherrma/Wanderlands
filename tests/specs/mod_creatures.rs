//! A creature that a mod defines lives by its definition
//! (`proposals/MODDING.md`, Goals: a mod can add creatures). It is here and not
//! beside the code because it puts a mod into the game's content, which every
//! test of a program shares; no other test of this one looks at creatures.

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;

use wanderlands::app_state::{AppState, PauseState};
use wanderlands::combat::damage::{DamagePlugin, Health};
use wanderlands::creatures::draws::CreatureDraws;
use wanderlands::creatures::summon::SummonCreature;
use wanderlands::creatures::{Creature, CreatureLifePlugin, CreaturesPlugin};
use wanderlands::day_night::PlayTime;
use wanderlands::difficulty::Difficulty;
use wanderlands::inventory::drops::ItemWorld;
use wanderlands::modes::GameMode;
use wanderlands::player::health::{MAX_HEALTH, full_health};
use wanderlands::player::movement::Body;
use wanderlands::save::OpenWorld;
use wanderlands::scripting::content::{core, install};
use wanderlands::tick::{TICK, TICKS_PER_SECOND};
use wanderlands::world::streaming::MadeWorld;
use wanderlands::worldgen::WorldSeed;

const GOLEM: &str = "gem:creature:golem";
const MOD: &str = r#"
    item { id = "gem:item:ruby" }
    creature {
      id = "gem:creature:golem", nature = "hostile", health = 30,
      grown = { model = "gem:model/creature/golem", width = 0.9, height = 2, hit = { 1, 1, 2 } },
      hunts = { speed = 4, sees = 12 }, strikes = { damage = 7, every = 40 },
      drops = { { item = "gem:item:ruby", count = { 3, 3 } } },
    }
"#;

/// A game in play at midnight, one tick for each update, on a stone floor high
/// in the air on which a player stands at `player`.
fn app(player: Vec3) -> App {
    let mut world = MadeWorld::new(WorldSeed::chosen(1));
    for (x, z) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
        world.make_chunk(IVec2::new(x, z));
    }
    for (x, z) in (0..16).flat_map(|x| (0..16).map(move |z| (x, z))) {
        let floor = IVec3::new(x, 199, z);
        assert_eq!(world.set_block(floor, "wanderlands:block:stone"), Ok(()));
    }
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
        .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
        .init_state::<AppState>()
        .add_sub_state::<PauseState>()
        .insert_resource(world)
        .insert_resource(GameMode::Survival)
        .insert_resource(CreatureDraws::of(WorldSeed::chosen(7)))
        .insert_resource(PlayTime {
            start: 18_000,
            ticks: 0,
        })
        .insert_resource(OpenWorld {
            id: None,
            name: String::new(),
            difficulty: Difficulty::Easy,
            time_of_day: 18_000,
        })
        .add_plugins((
            DamagePlugin,
            CreaturesPlugin,
            CreatureLifePlugin::<MadeWorld>::default(),
        ));
    app.update();
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::InGame);
    app.update();
    app.world_mut()
        .spawn((Body::at(player, 0.0), full_health()));
    app
}

#[test]
fn a_creature_of_a_mod_strikes_and_drops_by_its_definition() {
    let (content, errors) = core().extended(&[("golem".to_owned(), MOD.to_owned())]);
    assert_eq!(errors, vec![]);
    install(content);

    let feet = Vec3::new(8.5, 200.0, 8.5);
    let mut app = app(feet + Vec3::NEG_Z * 3.0);
    app.world_mut().write_message(SummonCreature {
        kind: GOLEM.to_owned(),
        young: false,
        feet,
        yaw: 0.0,
    });
    let mut golems = app.world_mut().query::<(&Creature, &mut Health)>();
    let mut players = app.world_mut().query_filtered::<&Health, With<Body>>();
    let mut struck = None;
    for _ in 0..60 {
        app.update();
        let health = players.iter(app.world()).next().map(|health| health.points);
        struck = health.filter(|&points| points < MAX_HEALTH);
        if struck.is_some() {
            break;
        }
    }
    assert_eq!(struck, Some(MAX_HEALTH - 7.0), "it comes and strikes once");

    let mut killed = 0;
    for (creature, mut health) in golems.iter_mut(app.world_mut()) {
        if creature.kind == GOLEM {
            assert_eq!(health.points, 30.0);
            *health = Health::of(0.0);
            killed += 1;
        }
    }
    assert_eq!(killed, 1);
    for _ in 0..60 {
        app.update();
    }
    let world = app.world().resource::<MadeWorld>();
    let left: Vec<_> = (world.lying_items().iter())
        .map(|item| (item.stack.id.as_str(), item.stack.count))
        .collect();
    assert_eq!(left, [("gem:item:ruby", 3)]);
}

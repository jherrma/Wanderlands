//! Two players in one world, without a window: what belongs to one of them
//! does not belong to the other (`specification/MULTIPLAYER.md`, Playing
//! together). The world is played by the rules the game starts with
//! ([`RulesPlugins`]); a test says what each player does, as their game would.

use std::f32::consts::FRAC_PI_2;
use std::time::Duration;

use bevy::ecs::component::Mutable;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use wanderlands::app_state::{AppState, InGameOverlay, PauseState};
use wanderlands::blocks::kinds::bed::{BED, Bed, Half};
use wanderlands::blocks::kinds::stairs::Facing;
use wanderlands::combat::damage::Health;
use wanderlands::controls::Action;
use wanderlands::day_night::PlayTime;
use wanderlands::difficulty::Difficulty;
use wanderlands::inventory::Inventory;
use wanderlands::inventory::drops::ItemWorld;
use wanderlands::items::stack::ItemStack;
use wanderlands::messages::MessageLog;
use wanderlands::modes::GameMode;
use wanderlands::player::breaking::BreakProgress;
use wanderlands::player::death::{ReturnTo, ReturnToWorld};
use wanderlands::player::hunger::PlayerHunger;
use wanderlands::player::input::PlayerInput;
use wanderlands::player::local::LocalPlayer;
use wanderlands::player::movement::Body;
use wanderlands::player::screens::OpenScreen;
use wanderlands::player::spawn::BedSpawn;
use wanderlands::player::{Vitals, add_player};
use wanderlands::rules::RulesPlugins;
use wanderlands::save::{ChunkStore, SavePlugin};
use wanderlands::world::new_world::NewWorldSettings;
use wanderlands::world::simulation::DistanceSettings;
use wanderlands::world::streaming::MadeWorld;
use wanderlands::worldgen::WorldSeed;

const STONE: &str = "wanderlands:block:stone";
const WORKBENCH: &str = "wanderlands:block:workbench";
const DIRT: &str = "wanderlands:item:dirt";
const SAND: &str = "wanderlands:item:sand";
const STICK: &str = "wanderlands:item:stick";
const PICKAXE: &str = "wanderlands:item:diamond_pickaxe";

/// How far the stone floor of a test reaches from its middle.
const FLOOR: i32 = 8;

/// A world with two players who stand apart on a stone floor high over the
/// ground and look down at it.
struct Shared {
    app: App,
    /// The place above the middle of the floor.
    middle: IVec3,
    /// The player whose own game this is.
    host: Entity,
    guest: Entity,
}

impl Shared {
    /// Both players play in survival mode.
    fn start() -> Self {
        Self::start_with_guest_in(GameMode::Survival)
    }

    fn start_with_guest_in(mode: GameMode) -> Self {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            // One game tick in each update, however long it takes.
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                50,
            )))
            .add_plugins((RulesPlugins::<ChunkStore>::default(), SavePlugin))
            .insert_resource(DistanceSettings::of_view(9))
            .insert_resource(NewWorldSettings {
                seed: Some(WorldSeed::chosen(1230)),
                difficulty: Difficulty::Peaceful,
                ..default()
            });
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        let world = app.world_mut();
        let start = world.resource::<MadeWorld>().start_feet();
        let middle = start.floor().as_ivec3() + IVec3::Y * 20;
        let mut made = world.resource_mut::<MadeWorld>();
        for x in -FLOOR..=FLOOR {
            for z in -FLOOR..=FLOOR {
                let place = middle + IVec3::new(x, -1, z);
                assert_eq!(made.set_block(place, STONE), Ok(()), "at {place}");
            }
        }
        let mut hosts = world.query_filtered::<Entity, With<LocalPlayer>>();
        let Ok(host) = hosts.single(world) else {
            unreachable!("the game's own player entered the world");
        };
        let standing = |x: f32| {
            let feet = middle.as_vec3() + Vec3::new(x + 0.5, 0.0, 0.5);
            Body {
                pitch: -FRAC_PI_2,
                ..Body::at(feet, 0.0)
            }
        };
        world.entity_mut(host).insert(standing(-4.0));
        let mut commands = world.commands();
        let guest = add_player(&mut commands, standing(4.0), Vitals::default(), mode).id();
        app.update();
        Self {
            app,
            middle,
            host,
            guest,
        }
    }

    fn run(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.app.update();
            // What is pressed is pressed for one frame.
            for player in [self.host, self.guest] {
                self.change::<PlayerInput>(player).end_frame();
            }
        }
    }

    /// What `player` has of `T`.
    fn of<T: Component>(&self, player: Entity) -> &T {
        let Some(own) = self.app.world().get(player) else {
            unreachable!("every player has it");
        };
        own
    }

    fn change<T: Component<Mutability = Mutable>>(&mut self, player: Entity) -> Mut<'_, T> {
        let Some(own) = self.app.world_mut().get_mut(player) else {
            unreachable!("every player has it");
        };
        own
    }

    /// From now on `player` holds `actions` and nothing else.
    fn hold(&mut self, player: Entity, actions: &[Action]) {
        let mut input = PlayerInput::default();
        for &action in actions {
            input.hold(action);
        }
        *self.change(player) = input;
    }

    /// `player` presses for `action` in the next frame.
    fn trigger(&mut self, player: Entity, action: Action) {
        self.change::<PlayerInput>(player).trigger(action, 1);
    }

    fn block(&self, place: IVec3) -> Option<&str> {
        let world = self.app.world().resource::<MadeWorld>();
        world.block_id(self.middle + place)
    }
}

#[test]
fn each_player_breaks_the_block_they_point_at_in_their_own_time() {
    // game-mechanics/BREAKING-TIMES.md: by hand stone takes 7.5 seconds, 150
    // ticks. The guest starts 50 ticks after the host.
    let mut world = Shared::start();
    let (host, guest) = (world.host, world.guest);
    let digs = |world: &Shared, player| world.of::<BreakProgress>(player).digging();
    world.hold(host, &[Action::Break]);
    world.run(50);
    assert!(digs(&world, host).is_some(), "the host digs");
    assert_eq!(digs(&world, guest), None, "the guest does nothing");
    world.hold(guest, &[Action::Break]);
    world.run(99);
    assert_eq!(world.block(IVec3::new(-4, -1, 0)), Some(STONE), "not yet");
    world.run(2);
    assert_eq!(world.block(IVec3::new(-4, -1, 0)), None, "the host's block");
    assert_eq!(world.block(IVec3::new(4, -1, 0)), Some(STONE), "not yet");
    let (at, ticks) = digs(&world, guest).unwrap_or_default();
    assert_eq!(at, world.middle + IVec3::new(4, -1, 0), "the guest's block");
    assert!((90..=110).contains(&ticks), "{ticks} ticks in");
    world.run(50);
    assert_eq!(world.block(IVec3::new(4, -1, 0)), None, "the guest's block");
}

#[test]
fn each_player_walks_where_they_want_to() {
    let mut world = Shared::start();
    let (host, guest) = (world.host, world.guest);
    let feet = |world: &Shared, player| world.of::<Body>(player).feet;
    let before = [host, guest].map(|player| feet(&world, player));
    world.hold(host, &[Action::Forward]);
    world.hold(guest, &[Action::Back]);
    world.run(20);
    // A view along -Z: forwards is less of z.
    assert!(feet(&world, host).z < before[0].z - 1.0, "forwards");
    assert!(feet(&world, guest).z > before[1].z + 1.0, "backwards");
}

#[test]
fn each_player_has_their_own_inventory_and_item_in_hand() {
    let mut world = Shared::start();
    let (host, guest) = (world.host, world.guest);
    world
        .change::<Inventory>(host)
        .add(&ItemStack::new(DIRT, 5));
    let mut its = world.change::<Inventory>(guest);
    its.add(&ItemStack::new(STICK, 1));
    its.add(&ItemStack::new(SAND, 3));
    // The guest takes the second slot in hand.
    world.trigger(guest, Action::Slot(1));
    world.run(1);
    let in_hand = |world: &Shared, player| {
        let inventory = world.of::<Inventory>(player);
        inventory.item_in_hand().cloned()
    };
    assert_eq!(in_hand(&world, host), Some(ItemStack::new(DIRT, 5)));
    assert_eq!(in_hand(&world, guest), Some(ItemStack::new(SAND, 3)));
    // Each drops what they have in hand, at their own feet.
    world.hold(host, &[Action::WholeStack]);
    world.hold(guest, &[Action::WholeStack]);
    world.trigger(host, Action::Drop);
    world.trigger(guest, Action::Drop);
    world.run(1);
    assert_eq!(in_hand(&world, host), None);
    assert_eq!(in_hand(&world, guest), None);
    let near = |player, id: &str| {
        let feet = world.of::<Body>(player).feet;
        let items = world.app.world().resource::<MadeWorld>().lying_items();
        let mut near = items.iter().filter(|it| it.position.distance(feet) < 2.0);
        near.any(|item| item.stack.id == id)
    };
    assert!(near(host, DIRT) && !near(host, SAND), "the host's");
    assert!(near(guest, SAND) && !near(guest, DIRT), "the guest's");
}

#[test]
fn an_item_goes_to_the_player_who_reaches_it() {
    let mut world = Shared::start();
    let (host, guest) = (world.host, world.guest);
    let feet = world.of::<Body>(guest).feet;
    let mut made = world.app.world_mut().resource_mut::<MadeWorld>();
    made.put_item(feet, ItemStack::new(DIRT, 2), true);
    world.run(1);
    let has = |player| world.of::<Inventory>(player).item_in_hand().cloned();
    assert_eq!(has(guest), Some(ItemStack::new(DIRT, 2)));
    assert_eq!(has(host), None);
}

#[test]
fn each_player_wears_the_tool_in_their_own_hand() {
    // game-mechanics/BREAKING-TIMES.md: with a diamond pickaxe stone takes less
    // than half a second.
    let mut world = Shared::start();
    let (host, guest) = (world.host, world.guest);
    let new = ItemStack::new(PICKAXE, 1);
    for player in [host, guest] {
        world.change::<Inventory>(player).add(&new);
    }
    world.hold(guest, &[Action::Break]);
    world.run(12);
    assert_eq!(world.block(IVec3::new(4, -1, 0)), None, "broken");
    let tool = |player| world.of::<Inventory>(player).item_in_hand().cloned();
    assert_eq!(tool(host), Some(new.clone()), "unused");
    assert!(tool(guest).is_some_and(|tool| tool != new), "used once");
}

#[test]
fn each_player_plays_in_their_own_game_mode() {
    // specification/GAME-MODES.md: a mode belongs to a player. In creative mode a
    // block breaks at once.
    let mut world = Shared::start_with_guest_in(GameMode::Creative);
    let (host, guest) = (world.host, world.guest);
    assert_eq!(*world.of::<GameMode>(host), GameMode::Survival);
    for player in [host, guest] {
        world.hold(player, &[Action::Break]);
    }
    world.run(2);
    assert_eq!(world.block(IVec3::new(-4, -1, 0)), Some(STONE), "the host");
    assert_eq!(world.block(IVec3::new(4, -1, 0)), None, "the guest");
}

#[test]
fn an_empty_hunger_bar_hurts_only_the_player_who_is_not_in_creative_mode() {
    // specification/GAME-MODES.md, Creative: the player cannot lose health.
    let mut world = Shared::start_with_guest_in(GameMode::Creative);
    let mut difficulty = world.app.world_mut().resource_mut::<Difficulty>();
    *difficulty = Difficulty::Easy;
    let (host, guest) = (world.host, world.guest);
    for player in [host, guest] {
        world.change::<PlayerHunger>(player).points = 0;
    }
    let before = [host, guest].map(|player| world.of::<Health>(player).points);
    world.run(200);
    let after = [host, guest].map(|player| world.of::<Health>(player).points);
    assert!(after[0] < before[0], "the host starves");
    assert_eq!(after[1], before[1], "the guest does not");
}

#[test]
fn a_screen_belongs_to_the_player_who_opened_it() {
    let mut world = Shared::start();
    let (host, guest) = (world.host, world.guest);
    let screen = |world: &Shared, player| world.of::<OpenScreen>(player).screen();
    let before = world.of::<Body>(guest).feet;
    world.trigger(host, Action::Inventory);
    world.run(2);
    assert_eq!(screen(&world, host), InGameOverlay::Inventory);
    assert_eq!(screen(&world, guest), InGameOverlay::None);
    // The screen keeps the host from walking, and the guest walks on.
    let stood = world.of::<Body>(host).feet;
    for player in [host, guest] {
        world.hold(player, &[Action::Forward]);
    }
    world.run(20);
    assert_eq!(world.of::<Body>(host).feet, stood);
    assert!(world.of::<Body>(guest).feet.z < before.z - 1.0);
    // The guest looks into a block meanwhile, and closes only their own screen.
    let at = world.of::<Body>(guest).feet.floor().as_ivec3() - IVec3::Y;
    let mut made = world.app.world_mut().resource_mut::<MadeWorld>();
    assert!(made.set_block(at, WORKBENCH).is_ok());
    world.hold(guest, &[]);
    world.run(2);
    world.trigger(guest, Action::Use);
    world.run(2);
    assert_eq!(screen(&world, guest), InGameOverlay::Workbench);
    assert_eq!(screen(&world, host), InGameOverlay::Inventory);
    world.trigger(guest, Action::Inventory);
    world.run(2);
    assert_eq!(screen(&world, guest), InGameOverlay::None);
    assert_eq!(screen(&world, host), InGameOverlay::Inventory);
}

#[test]
fn the_menu_of_one_player_does_not_stop_the_world_for_another() {
    let mut world = Shared::start();
    let (host, guest) = (world.host, world.guest);
    let time = |world: &Shared| world.app.world().resource::<PlayTime>().ticks;
    let mut menu = world
        .app
        .world_mut()
        .resource_mut::<NextState<PauseState>>();
    menu.set(PauseState::Paused);
    world.run(1);
    let (began, stood) = (time(&world), world.of::<Body>(host).feet);
    let before = world.of::<Body>(guest).feet;
    for player in [host, guest] {
        world.hold(player, &[Action::Forward]);
    }
    world.run(20);
    assert_eq!(time(&world), began + 20, "the time goes on");
    assert_eq!(world.of::<Body>(host).feet, stood, "in the menu");
    assert!(world.of::<Body>(guest).feet.z < before.z - 1.0);
    // Once the guest has left, the menu stops the world of the host.
    world.app.world_mut().entity_mut(guest).despawn();
    let alone = time(&world);
    for _ in 0..20 {
        world.app.update();
    }
    assert_eq!(time(&world), alone, "the time stands still");
}

#[test]
fn death_and_return_are_those_of_one_player() {
    // specification/PLAYER.md, Death and return: the dead player drops their
    // items and picks nothing up until they return.
    let mut world = Shared::start();
    let (host, guest) = (world.host, world.guest);
    let screen = |world: &Shared, player| world.of::<OpenScreen>(player).screen();
    let carried = ItemStack::new(DIRT, 5);
    for player in [host, guest] {
        world.change::<Inventory>(player).add(&carried);
    }
    world.change::<Health>(guest).points = 0.0;
    world.run(3);
    assert_eq!(screen(&world, guest), InGameOverlay::Death);
    assert_eq!(screen(&world, host), InGameOverlay::None);
    let has = |world: &Shared, player| {
        let inventory = world.of::<Inventory>(player);
        inventory.item_in_hand().cloned()
    };
    assert_eq!(has(&world, guest), None, "dropped, and not picked up");
    assert_eq!(has(&world, host), Some(carried.clone()), "kept");
    // The host goes on, picks up, and asks in vain to return, being alive.
    let (stood, at) = (world.of::<Body>(host).feet, world.of::<Body>(guest).feet);
    let to = ReturnTo::AtSpawnPoint;
    world
        .app
        .world_mut()
        .write_message(ReturnToWorld { player: host, to });
    world.run(2);
    assert_eq!(world.of::<Body>(host).feet, stood);
    assert_eq!(screen(&world, guest), InGameOverlay::Death);
    world
        .app
        .world_mut()
        .write_message(ReturnToWorld { player: guest, to });
    world.run(5);
    assert_eq!(screen(&world, guest), InGameOverlay::None);
    assert!(!world.of::<Health>(guest).is_gone(), "alive again");
    assert!(world.of::<Body>(guest).feet.distance(at) > 2.0, "elsewhere");
    assert_eq!(world.of::<Body>(host).feet, stood);
    assert_eq!(has(&world, host), Some(carried));
}

#[test]
fn a_bed_is_the_spawn_point_of_the_player_who_used_it() {
    let mut world = Shared::start();
    let (host, guest) = (world.host, world.guest);
    let bed = world.middle + IVec3::new(4, -1, 0);
    let states = Bed {
        half: Half::Near,
        facing: Facing::North,
    };
    let mut made = world.app.world_mut().resource_mut::<MadeWorld>();
    assert!(
        made.set_block_with_states(bed, BED.id, &states.states())
            .is_ok()
    );
    // What the host is told in text.
    world.app.init_resource::<MessageLog>();
    world.run(1);
    world.trigger(guest, Action::Use);
    world.run(1);
    assert_eq!(*world.of::<BedSpawn>(guest), BedSpawn::At(bed));
    assert_eq!(*world.of::<BedSpawn>(host), BedSpawn::None);
    let told = world.app.world().resource::<MessageLog>();
    assert_eq!(told.messages().count(), 0, "it is not the host's bed");
}

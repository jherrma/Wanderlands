//! The world: its blocks, the block registry, the flat test world, the
//! simulation and view distances and the chunks made around the player. It is the top layer: it puts the other areas
//! together, and no other area uses it. Where another area needs the world,
//! that area states what it needs as a trait, and this area implements it
//! and adds that area's systems for the world it shows.

pub mod block_kinds;
pub mod block_world;
pub mod example;
pub mod flat;
pub mod played;
pub mod registry;
pub mod simulation;
pub mod streaming;

use bevy::prelude::*;

use crate::app_state::AppState;
use crate::creatures::creature;
use crate::creatures::kinds::PLACEHOLDER_CUBE;
use crate::falling::FallingPlugin;
use crate::fluids::FluidsPlugin;
use crate::hud::block_highlight::BlockHighlightPlugin;
use crate::inventory::drops::DroppedItemsPlugin;
use crate::player::{BlockEditingPlugin, GroundPlugin};
use crate::render::cracks::CracksPlugin;
use crate::render::dropped::DroppedLooksPlugin;
use crate::render::example_view::ExampleViewPlugin;
use crate::render::flat_world::FlatWorldPlugin;
use example::ExampleWorld;
use streaming::{ChunkStreamingPlugin, MadeWorld};

/// Where the test creature stands, from the player's start: a few blocks
/// ahead of the player, who first looks along -Z. Placeholder: no spec says
/// where creatures appear in the test world; 3 blocks puts it in view and
/// within the reach for hitting once the player looks down at it.
const TEST_CREATURE_FROM_START: Vec3 = Vec3::new(0.0, 0.0, -3.0);

/// The world the player plays in, the made world, and the systems of other
/// areas that read it: its chunks are made from the world's seed and
/// unloaded around the player, the player stands in it and breaks and
/// places its blocks, the highlight and the cracks of a break are drawn in
/// it, its blocks are drawn, its sand falls, its water and lava flow, items
/// lie in it, fall and are picked up, and one placeholder creature stands on
/// it. Also the example world behind the
/// main menu, which is only drawn and looked at.
pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ExampleWorld>()
            .add_plugins((
                FlatWorldPlugin::<ExampleWorld>::shown_in(AppState::MainMenu),
                ExampleViewPlugin::<ExampleWorld>::default(),
                FlatWorldPlugin::<MadeWorld>::default(),
                BlockHighlightPlugin::<MadeWorld>::default(),
                CracksPlugin::<MadeWorld>::default(),
                GroundPlugin::<MadeWorld>::default(),
                BlockEditingPlugin::<MadeWorld>::default(),
                FallingPlugin::<MadeWorld>::default(),
                FluidsPlugin::<MadeWorld>::default(),
                DroppedItemsPlugin::<MadeWorld>::default(),
                DroppedLooksPlugin::<MadeWorld>::default(),
                ChunkStreamingPlugin,
            ))
            .add_systems(OnEnter(AppState::InGame), spawn_test_creature);
    }
}

/// Puts one placeholder creature on the shown world, a few blocks from where
/// the player starts. It goes when the player leaves the world.
fn spawn_test_creature(mut commands: Commands, shown: Option<Res<MadeWorld>>) {
    let Some(shown) = shown else {
        return;
    };
    let feet = shown.on_top(shown.start_feet() + TEST_CREATURE_FROM_START);
    commands.spawn((
        DespawnOnExit(AppState::InGame),
        creature(&PLACEHOLDER_CUBE, feet),
    ));
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::input::mouse::AccumulatedMouseMotion;
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;
    use bevy::window::PrimaryWindow;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::blocks::breaking::{LAVA_ID, WATER_ID};
    use crate::creatures::Creature;
    use crate::creatures::body::CreatureBody;
    use crate::falling::{FallingBlocks, FallingWorld};
    use crate::modes::GameMode;
    use crate::player::PlayerPlugin;
    use crate::player::breaking::{BlockBroken, BreakProgress, InHand};
    use crate::player::movement::Body;
    use crate::player::pointing::{Pointed, PointedAt};
    use crate::tick::{TICK, TICKS_PER_SECOND};
    use crate::world::flat::ShownWorld;

    /// How much game time each update of a test app lets pass, so that no test
    /// depends on how long it takes to run.
    const UPDATE_STEP: Duration = Duration::from_millis(75);

    /// The player's body in a test app.
    fn bodies(app: &mut App) -> Vec<Body> {
        let mut bodies = app.world_mut().query::<&Body>();
        bodies.iter(app.world()).copied().collect()
    }

    #[test]
    fn on_the_main_menu_nobody_walks_builds_or_breaks() {
        // MENUS.md: the player cannot move, build or break anything in the
        // example world. On the main menu there is no player at all, however
        // the keys and buttons are held, and no world changes.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(UPDATE_STEP))
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_state::<AppState>()
            .init_resource::<ShownWorld>()
            .init_resource::<ExampleWorld>()
            .add_plugins((
                PlayerPlugin,
                GroundPlugin::<ShownWorld>::default(),
                BlockEditingPlugin::<ShownWorld>::default(),
            ));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        for _ in 0..5 {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyW);
            let mut buttons = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            buttons.press(MouseButton::Left);
            buttons.press(MouseButton::Right);
            app.update();
        }
        assert!(bodies(&mut app).is_empty(), "no player on the main menu");
        assert_eq!(
            *app.world().resource::<ShownWorld>(),
            ShownWorld::default(),
            "the player's world is unchanged"
        );
        assert_eq!(
            *app.world().resource::<ExampleWorld>(),
            ExampleWorld::default(),
            "the example world is unchanged"
        );
    }

    #[test]
    fn the_player_enters_standing_on_the_shown_world() {
        // The player starts where the shown world says, and its blocks hold
        // the player up: a few updates later the feet are still there.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            // Each update lets game time pass, so the player's ticks run.
            .insert_resource(TimeUpdateStrategy::ManualDuration(UPDATE_STEP))
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_state::<AppState>()
            .init_resource::<ShownWorld>()
            .add_plugins((PlayerPlugin, GroundPlugin::<ShownWorld>::default()));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        let start = ShownWorld::default().start_feet();
        let entered = bodies(&mut app);
        assert_eq!(entered.len(), 1, "one player in the world");
        assert_eq!(entered[0].feet, start, "the player starts on the surface");
        let before = app.world().resource::<Time<Fixed>>().elapsed();
        let updates: u32 = 5;
        for _ in 0..updates {
            app.update();
        }
        // Each update lets a fixed step of game time pass, less the part that
        // waits for the next tick. A game time that follows the real clock lets
        // almost none pass, and the check below would hold for a world that
        // holds nobody up.
        let passed = app.world().resource::<Time<Fixed>>().elapsed() - before;
        assert!(
            passed + TICK >= UPDATE_STEP * updates,
            "the game time that passed in {updates} updates was {passed:?}"
        );
        assert_eq!(
            bodies(&mut app)[0].feet,
            start,
            "the blocks hold the player up"
        );
    }

    // Issue #491, acceptance: a new world is played in the world that
    // world generation makes from the seed the world keeps, not in the flat
    // test world. Entering a new world from the main menu, the player stands
    // on the generated land at the world's start and is held up by it.
    #[test]
    #[expect(
        clippy::panic,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn a_new_world_is_played_on_the_land_made_from_its_seed() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(UPDATE_STEP))
            .insert_resource(crate::world::simulation::DistanceSettings {
                simulation: crate::world::simulation::ChunkDistance::Chunks9,
                view: crate::world::simulation::ChunkDistance::Chunks9,
            })
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_state::<AppState>()
            .add_plugins((
                PlayerPlugin,
                ChunkStreamingPlugin,
                GroundPlugin::<MadeWorld>::default(),
                BlockEditingPlugin::<MadeWorld>::default(),
            ));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        let Some(world) = app.world().get_resource::<MadeWorld>() else {
            panic!("a new world is made when play starts");
        };
        let start = world.start_feet();
        let below = (start - Vec3::Y).floor().as_ivec3();
        assert!(
            world.block_id(below).is_some_and(|id| id != WATER_ID),
            "the start stands on a generated block, not water"
        );
        let entered = bodies(&mut app);
        assert_eq!(entered.len(), 1, "one player in the world");
        assert_eq!(
            entered[0].feet, start,
            "the player starts at the world's start"
        );
        for _ in 0..5 {
            app.update();
        }
        assert_eq!(
            bodies(&mut app)[0].feet,
            start,
            "the generated land holds the player up"
        );
    }

    const SAND: &str = "wanderlands:sand";

    /// A test app in the shown world, in game in `mode`, where the player
    /// breaks the pointed block while the left button is held and sand and
    /// gravel fall. `shown` is the world as it was made: no place in it
    /// counts as changed.
    fn app_breaking_in(mode: GameMode, mut shown: ShownWorld) -> App {
        let _ = shown.take_changed();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            // One game tick per update.
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                50,
            )))
            .init_resource::<ButtonInput<MouseButton>>()
            .init_state::<AppState>()
            .insert_resource(mode)
            .insert_resource(shown)
            .init_resource::<InHand>()
            .init_resource::<BreakProgress>()
            .insert_resource(PointedAt(Pointed::Nothing))
            .add_message::<BlockBroken>()
            .add_plugins((
                BlockEditingPlugin::<ShownWorld>::default(),
                FallingPlugin::<ShownWorld>::default(),
            ));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    fn shown(app: &App) -> &ShownWorld {
        app.world().resource::<ShownWorld>()
    }

    fn falling_count(app: &App) -> usize {
        app.world().resource::<FallingBlocks>().blocks.len()
    }

    /// Holds the left button on `block` for one update.
    fn hold_break_on(app: &mut App, block: IVec3) {
        app.world_mut().resource_mut::<PointedAt>().0 = Pointed::Block(block);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
    }

    #[test]
    fn breaking_the_block_under_sand_makes_it_fall_in_survival_and_in_creative() {
        // specification/FALLING-BLOCKS.md, Rules: the same in both modes.
        for mode in [GameMode::Survival, GameMode::Creative] {
            let mut world = ShownWorld::default();
            let top = world.world.surface;
            let sand = IVec3::new(3, top + 1, 5);
            let under = sand - IVec3::Y;
            assert!(world.put_block(sand, SAND));
            let mut app = app_breaking_in(mode, world);
            let mut ticks = 0;
            while shown(&app).block_id(under).is_some() && ticks < 100 {
                hold_break_on(&mut app, under);
                ticks += 1;
            }
            assert_eq!(shown(&app).block_id(under), None, "{mode:?}: broken");
            app.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .release(MouseButton::Left);
            app.world_mut().resource_mut::<PointedAt>().0 = Pointed::Nothing;
            app.update();
            assert_eq!(shown(&app).block_id(sand), None, "{mode:?}: sand left air");
            assert_eq!(falling_count(&app), 1, "{mode:?}: the sand is falling");
            for _ in 0..40 {
                app.update();
            }
            assert_eq!(falling_count(&app), 0, "{mode:?}: landed");
            assert_eq!(
                shown(&app).block_id(under),
                Some(SAND),
                "{mode:?}: one lower"
            );
        }
    }

    #[test]
    fn a_landed_block_is_a_placed_block_again_and_can_be_broken() {
        // specification/FALLING-BLOCKS.md, How a block lands: it becomes a
        // placed block again; Breaking falling blocks: sand drops itself.
        let world = ShownWorld::default();
        let top = world.world.surface;
        let landed = IVec3::new(3, top + 1, 5);
        let mut app = app_breaking_in(GameMode::Creative, world);
        assert!(
            app.world_mut()
                .resource_mut::<ShownWorld>()
                .put_block(landed + IVec3::new(0, 12, 0), SAND)
        );
        for _ in 0..40 {
            app.update();
        }
        assert_eq!(shown(&app).block_id(landed), Some(SAND), "it landed");
        app.world_mut()
            .resource_mut::<Messages<BlockBroken>>()
            .clear();
        hold_break_on(&mut app, landed);
        let broken: Vec<BlockBroken> = app
            .world_mut()
            .resource_mut::<Messages<BlockBroken>>()
            .drain()
            .collect();
        assert_eq!(shown(&app).block_id(landed), None, "broken");
        assert_eq!(broken.len(), 1, "one block broke");
        assert_eq!(broken[0].drop, Some((SAND, 1)), "sand drops itself");
    }

    #[test]
    fn a_broken_block_leaves_its_drop_lying_in_the_world() {
        // specification/ITEMS.md, Inventory and stacking: breaking a block
        // makes its drop appear as an item in the world; GAME-MODES.md: by the
        // same rule in survival and creative. A grass block gives one dirt by
        // hand (game-mechanics/BLOCKS.md, Blocks: drops and tools).
        for mode in [GameMode::Survival, GameMode::Creative] {
            let world = ShownWorld::default();
            let grass = IVec3::new(3, world.world.surface, 5);
            let mut app = app_breaking_in(mode, world);
            let mut ticks = 0;
            while shown(&app).block_id(grass).is_some() && ticks < 100 {
                hold_break_on(&mut app, grass);
                ticks += 1;
            }
            assert_eq!(shown(&app).block_id(grass), None, "{mode:?}: broken");
            assert_eq!(
                shown(&app).items(),
                [(grass, "wanderlands:dirt".to_owned(), 1)],
                "{mode:?}: one dirt lies where the grass block was"
            );
        }
    }

    #[test]
    fn a_falling_block_cannot_be_broken() {
        // specification/FALLING-BLOCKS.md, Breaking falling blocks. In
        // creative mode a block breaks at once, so a falling block that could
        // be broken would be gone after one tick of holding the button on it.
        let mut world = ShownWorld::default();
        let top = world.world.surface;
        let high = IVec3::new(3, top + 30, 5);
        let mut app = app_breaking_in(GameMode::Creative, world.clone());
        assert!(
            app.world_mut()
                .resource_mut::<ShownWorld>()
                .put_block(high, SAND)
        );
        app.update();
        assert_eq!(falling_count(&app), 1, "the sand falls");
        let mut held = 0;
        loop {
            let bottom = app.world().resource::<FallingBlocks>().blocks[0].bottom;
            if bottom < (top + 8) as f32 {
                break;
            }
            // The upper of the two places the falling block reaches into;
            // on the first tick, the place it left.
            hold_break_on(&mut app, IVec3::new(3, bottom.floor() as i32 + 1, 5));
            held += 1;
            let broken: Vec<BlockBroken> = app
                .world_mut()
                .resource_mut::<Messages<BlockBroken>>()
                .drain()
                .collect();
            assert!(broken.is_empty(), "nothing broke: {broken:?}");
            assert_eq!(falling_count(&app), 1, "still falling");
        }
        assert!(held > 3, "the button was held on it for several ticks");
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
        app.world_mut().resource_mut::<PointedAt>().0 = Pointed::Nothing;
        for _ in 0..40 {
            app.update();
        }
        world = shown(&app).clone();
        assert_eq!(
            world.block_id(IVec3::new(3, top + 1, 5)),
            Some(SAND),
            "it landed"
        );
    }

    #[test]
    fn lava_flows_in_the_shown_world_while_the_game_is_played() {
        // specification/FLUIDS.md, How lava spreads; game-mechanics/FLUIDS.md,
        // Lava: one block every 30 ticks in the surface world.
        let mut world = ShownWorld::default();
        let source = IVec3::new(8, world.world.surface + 1, 8);
        assert!(world.replace(source, Some(LAVA_ID), Some(0)));
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            // One game tick per update, at the game's tick rate.
            .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
            .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .init_state::<AppState>()
            .insert_resource(world)
            .add_plugins(FluidsPlugin::<ShownWorld>::default());
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        let beside = source + IVec3::X;
        let mut updates = 0;
        while shown(&app).block_id(beside).is_none() && updates < 100 {
            app.update();
            updates += 1;
        }
        assert_eq!(shown(&app).block_id(beside), Some(LAVA_ID), "it spread");
        assert!(updates >= 30, "not before 30 ticks: {updates} updates");
        assert_eq!(shown(&app).fluid_level(beside), Some(2), "flowing lava");
    }

    #[test]
    fn water_flows_in_the_shown_world_while_the_game_is_played() {
        // specification/FLUIDS.md, How water spreads; game-mechanics/FLUIDS.md,
        // Water: one block every 5 ticks, level 1 next to its still water.
        let mut world = ShownWorld::default();
        let source = IVec3::new(8, world.world.surface + 1, 8);
        assert!(world.replace(source, Some(WATER_ID), Some(0)));
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            // One game tick per update, at the game's tick rate.
            .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
            .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .init_state::<AppState>()
            .insert_resource(world)
            .add_plugins(FluidsPlugin::<ShownWorld>::default());
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        let beside = source + IVec3::X;
        let mut updates = 0;
        while shown(&app).block_id(beside).is_none() && updates < 100 {
            app.update();
            updates += 1;
        }
        assert_eq!(shown(&app).block_id(beside), Some(WATER_ID), "it spread");
        assert!(updates >= 5, "not before 5 ticks: {updates} updates");
        assert_eq!(shown(&app).fluid_level(beside), Some(1), "flowing water");
    }

    #[test]
    fn one_creature_stands_on_the_played_world_a_few_blocks_from_the_start() {
        let mut app = App::new();
        let world = MadeWorld::new_world(crate::worldgen::WorldSeed::chosen(17));
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .insert_resource(world.clone())
            .add_systems(OnEnter(AppState::InGame), spawn_test_creature);
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        let mut creatures = app
            .world_mut()
            .query_filtered::<&CreatureBody, With<Creature>>();
        let found: Vec<CreatureBody> = creatures.iter(app.world()).copied().collect();
        assert_eq!(found.len(), 1, "exactly one creature");
        let start = world.start_feet();
        let feet = found[0].feet;
        let apart = Vec2::new(feet.x - start.x, feet.z - start.z).length();
        assert!(
            (2.0..=5.0).contains(&apart),
            "a few blocks from the start (no spec sets how far), got {apart}"
        );
        let at = IVec3::new(feet.x.floor() as i32, feet.y as i32, feet.z.floor() as i32);
        assert_eq!(feet.y.fract(), 0.0, "it stands on a block's top face");
        assert!(
            world.block_id(at - IVec3::Y).is_some(),
            "a block is under its feet"
        );
        assert_eq!(
            world.block_id(at),
            None,
            "nothing at its feet: it stands on the top"
        );
    }
}

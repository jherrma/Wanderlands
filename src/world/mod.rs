//! The world: its blocks, the block registry, the flat test world (built for
//! the tests only), the simulation and view distances and the chunks made
//! around the player. It is the top layer: it puts the other areas together, and no other area uses it. Where another area needs the world,
//! that area states what it needs as a trait, and this area implements it
//! and adds that area's systems for the world it shows.

pub mod block_kinds;
pub mod block_world;
pub mod example;
#[cfg(test)]
pub mod flat;
pub mod played;
pub mod registry;
pub mod simulation;
pub mod streaming;

use bevy::prelude::*;

use crate::app_state::AppState;
use crate::blocks::crop_growth::CropGrowthPlugin;
use crate::blocks::furnace_work::FurnaceWorkPlugin;
use crate::blocks::leaf_decay::LeafDecayPlugin;
use crate::falling::FallingPlugin;
use crate::fluids::FluidsPlugin;
use crate::hud::block_highlight::BlockHighlightPlugin;
use crate::inventory::drops::DroppedItemsPlugin;
use crate::player::{BlockEditingPlugin, GroundPlugin};
use crate::render::clouds::CloudsPlugin;
use crate::render::cracks::CracksPlugin;
use crate::render::dropped::DroppedLooksPlugin;
use crate::render::example_view::ExampleViewPlugin;
use crate::render::flat_world::FlatWorldPlugin;
use crate::sound::BlockSoundsPlugin;
use example::ExampleWorld;
use streaming::{ChunkStreamingPlugin, MadeWorld};

/// The world the player plays in, the made world, and the systems of other
/// areas that read it: its chunks are made from the world's seed and
/// unloaded around the player, the player stands in it and breaks and
/// places its blocks, which sound like their material, the highlight and the cracks of a break are drawn in
/// it, its blocks are drawn, its sand falls, its water and lava flow, items
/// lie in it, fall and are picked up, clouds drift over it, and one
/// placeholder creature stands on it. Also the example world behind the
/// main menu, which is only drawn and looked at.
pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ExampleWorld>()
            .add_plugins((
                // Drawn over several frames, so opening the main menu does
                // not freeze while it is drawn (issue #725).
                FlatWorldPlugin::<ExampleWorld>::shown_in(AppState::MainMenu).drawn_over_frames(),
                ExampleViewPlugin::<ExampleWorld>::default(),
                FlatWorldPlugin::<MadeWorld>::default(),
                BlockHighlightPlugin::<MadeWorld>::default(),
                CracksPlugin::<MadeWorld>::default(),
                GroundPlugin::<MadeWorld>::default(),
                BlockEditingPlugin::<MadeWorld>::default(),
                BlockSoundsPlugin::<MadeWorld>::default(),
                FallingPlugin::<MadeWorld>::default(),
                FluidsPlugin::<MadeWorld>::default(),
                LeafDecayPlugin::<MadeWorld>::default(),
                DroppedItemsPlugin::<MadeWorld>::default(),
                DroppedLooksPlugin::<MadeWorld>::default(),
                CloudsPlugin::<MadeWorld>::default(),
                ChunkStreamingPlugin,
            ))
            .add_plugins(FurnaceWorkPlugin::<MadeWorld>::default())
            .add_plugins(CropGrowthPlugin::<MadeWorld>::default());
    }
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
    use crate::blocks::access::BlockAccess;
    use crate::blocks::breaking::{LAVA_ID, WATER_ID};
    use crate::blocks::kinds::leaves;
    use crate::blocks::kinds::wood::WoodKind;
    use crate::falling::{FallingBlocks, FallingWorld};
    use crate::items::stack::ItemStack;
    use crate::modes::GameMode;
    use crate::player::PlayerPlugin;
    use crate::player::breaking::{BlockBroken, BreakProgress};
    use crate::player::movement::Body;
    use crate::player::pointing::{Pointed, PointedAt};
    use crate::tick::{TICK, TICKS_PER_SECOND};
    use crate::world::block_world::{BlockWorld, CHUNK_WIDTH};
    use crate::world::flat::ShownWorld;
    use crate::worldgen::WorldSeed;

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
                simulation: crate::world::simulation::ChunkDistance::of_chunks(9),
                view: crate::world::simulation::ChunkDistance::of_chunks(9),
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
        assert_eq!(
            broken[0].drops,
            vec![ItemStack::new(SAND, 1)],
            "sand drops itself"
        );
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

    const POPPY: &str = "wanderlands:poppy";

    #[test]
    fn a_flower_breaks_in_one_tick_of_survival_and_lies_as_its_own_item() {
        // game-mechanics/BREAKING-TIMES.md, row "High grass, flowers": at
        // once; specification/BLOCKS.md, Plants: a flower drops itself.
        let mut world = ShownWorld::default();
        let flower = IVec3::new(3, world.world.surface + 1, 5);
        assert!(world.put_block(flower, POPPY));
        let mut app = app_breaking_in(GameMode::Survival, world);
        hold_break_on(&mut app, flower);
        assert_eq!(shown(&app).block_id(flower), None, "broken in one tick");
        assert_eq!(
            shown(&app).items(),
            [(flower, POPPY.to_owned(), 1)],
            "the poppy lies where it stood"
        );
    }

    #[test]
    fn breaking_the_ground_under_a_plant_breaks_the_plant_too() {
        // game-mechanics/BLOCKS.md, Blocks: plants: a plant needs the block
        // under it; it breaks with it and gives its drop.
        for mode in [GameMode::Survival, GameMode::Creative] {
            let mut world = ShownWorld::default();
            let ground = IVec3::new(3, world.world.surface, 5);
            let flower = ground + IVec3::Y;
            assert!(world.put_block(flower, POPPY));
            let mut app = app_breaking_in(mode, world);
            let mut ticks = 0;
            while shown(&app).block_id(ground).is_some() && ticks < 100 {
                hold_break_on(&mut app, ground);
                ticks += 1;
            }
            assert_eq!(shown(&app).block_id(ground), None, "{mode:?}: broken");
            assert_eq!(
                shown(&app).block_id(flower),
                None,
                "{mode:?}: the flower broke with its ground"
            );
            let items = shown(&app).items();
            assert!(
                items.contains(&(flower, POPPY.to_owned(), 1)),
                "{mode:?}: the poppy lies where it stood: {items:?}"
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

    /// How many game ticks one update of a test app where leaves decay lets
    /// pass. Leaves decay with the chance of the game spec at each tick, so
    /// a crown takes thousands of ticks to go, and an update of the app
    /// costs far more than a tick: the ticks run one after another as in
    /// the running game, many of them in each update.
    const DECAY_TICKS_PER_UPDATE: u32 = 100;

    /// A test app in game in `world`, where leaves decay tick by tick,
    /// [`DECAY_TICKS_PER_UPDATE`] game ticks in each update.
    fn app_decaying_in(world: MadeWorld) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                TICK * DECAY_TICKS_PER_UPDATE,
            ))
            .insert_resource(Time::<Virtual>::from_max_delta(
                TICK * DECAY_TICKS_PER_UPDATE,
            ))
            .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .init_state::<AppState>()
            .insert_resource(world)
            .add_plugins(LeafDecayPlugin::<MadeWorld>::default());
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    /// The logs joined face to face to the log at `start`: the trunk of
    /// one tree.
    fn trunk_of(world: &MadeWorld, start: IVec3) -> Vec<IVec3> {
        let log = WoodKind::Log.id();
        let mut trunk = vec![start];
        let mut seen = std::collections::HashSet::from([start]);
        let mut next = 0;
        while let Some(&pos) = trunk.get(next) {
            next += 1;
            for face in crate::faces::FACES {
                let beside = pos + face;
                if world.block_id(beside) == Some(log) && seen.insert(beside) {
                    trunk.push(beside);
                }
            }
        }
        trunk
    }

    /// The leaves within the connection distance, through leaves, of the
    /// logs of `trunk`: the crown the trunk holds.
    fn crown_of(world: &MadeWorld, trunk: &[IVec3]) -> Vec<IVec3> {
        let mut crown = Vec::new();
        let mut seen: std::collections::HashSet<IVec3> = trunk.iter().copied().collect();
        let mut queue: std::collections::VecDeque<(IVec3, u32)> =
            trunk.iter().map(|&pos| (pos, 0)).collect();
        while let Some((pos, steps)) = queue.pop_front() {
            if steps >= leaves::CONNECTION_DISTANCE {
                continue;
            }
            for face in crate::faces::FACES {
                let beside = pos + face;
                if world.block_id(beside) == Some(leaves::ID) && seen.insert(beside) {
                    crown.push(beside);
                    queue.push_back((beside, steps + 1));
                }
            }
        }
        crown
    }

    /// Whether the leaves at `pos` are connected to a log in `world`, by
    /// the game spec's rule (`game-mechanics/MISC.md`, Connection distance).
    fn connected(world: &MadeWorld, pos: IVec3) -> bool {
        leaves::connected_to_log(pos, leaves::CONNECTION_DISTANCE, |at| {
            match world.block_id(at) {
                Some(id) if id == WoodKind::Log.id() => leaves::Holds::Log,
                Some(leaves::ID) => leaves::Holds::Leaves,
                _ => leaves::Holds::Other,
            }
        })
    }

    /// A world made from a seed, and the trunk of a tree world generation
    /// grew in it, far enough inside the made chunks that its crown and
    /// every leaves block near it are made, and holding leaves that no
    /// other tree's log holds.
    #[expect(
        clippy::panic,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn world_with_a_tree() -> (MadeWorld, Vec<IVec3>) {
        let log = WoodKind::Log.id();
        for seed in 0..64 {
            let world = MadeWorld::new_world(WorldSeed::chosen(seed));
            let made = world
                .made_chunks()
                .collect::<std::collections::HashSet<IVec2>>();
            let inside = |pos: IVec3| {
                (-16..=16).step_by(16).all(|dx| {
                    (-16..=16)
                        .step_by(16)
                        .all(|dz| made.contains(&BlockWorld::chunk_of(pos + IVec3::new(dx, 0, dz))))
                })
            };
            let mut chunks: Vec<IVec2> = made.iter().copied().collect();
            chunks.sort_by_key(|chunk| (chunk.x, chunk.y));
            // The logs of the trunks looked at, so each tree is tried once.
            let mut seen = std::collections::HashSet::new();
            for chunk in chunks {
                let corner = IVec3::new(chunk.x * CHUNK_WIDTH, 0, chunk.y * CHUNK_WIDTH);
                // Whether a place is inside depends on its chunk alone.
                if !inside(corner) {
                    continue;
                }
                for x in 0..CHUNK_WIDTH {
                    for z in 0..CHUNK_WIDTH {
                        for y in (0..=world.chunk_top(chunk)).rev() {
                            let pos = corner + IVec3::new(x, y, z);
                            if world.block_id(pos) != Some(log) || seen.contains(&pos) {
                                continue;
                            }
                            let trunk = trunk_of(&world, pos);
                            seen.extend(trunk.iter().copied());
                            let crown = crown_of(&world, &trunk);
                            if crown.len() < 8 || !crown.iter().all(|&p| inside(p)) {
                                continue;
                            }
                            // In a dense forest a crown may touch the
                            // crowns around it closely enough that every
                            // leaves block stays connected; such a tree
                            // shows nothing.
                            let mut cut = world.clone();
                            for &log in &trunk {
                                BlockAccess::remove_block(&mut cut, log);
                            }
                            if crown.iter().filter(|&&p| !connected(&cut, p)).count() >= 4 {
                                return (world, trunk);
                            }
                        }
                    }
                }
            }
        }
        panic!("no seed of the first 64 grew a tree inside its first chunks");
    }

    /// Breaks every log of `trunk` as the player does, and parts the
    /// leaves of its crown into those no log holds any more and those
    /// another tree's log still holds.
    fn break_trunk(world: &mut MadeWorld, trunk: &[IVec3]) -> (Vec<IVec3>, Vec<IVec3>) {
        let crown = crown_of(world, trunk);
        for &log in trunk {
            assert!(
                BlockAccess::remove_block(world, log),
                "the player breaks the log at {log}"
            );
        }
        let (unconnected, still): (Vec<IVec3>, Vec<IVec3>) =
            crown.iter().partition(|&&pos| !connected(world, pos));
        assert!(!unconnected.is_empty(), "the trunk held leaves of its own");
        (unconnected, still)
    }

    /// Lets leaves decay in `world` until none of `places` holds leaves, for
    /// at most 30 000 ticks: with a chance of 3 in 4096 at each tick, one
    /// leaves block outlives them with a chance of about e^-22. Returns the
    /// world and the ticks that passed.
    fn decay_until_gone(world: MadeWorld, places: &[IVec3]) -> (MadeWorld, u32) {
        let mut app = app_decaying_in(world);
        let holds_leaves = |app: &App, p: IVec3| {
            app.world().resource::<MadeWorld>().block_id(p) == Some(leaves::ID)
        };
        let mut ticks = 0;
        while ticks < 30_000 && places.iter().any(|&p| holds_leaves(&app, p)) {
            app.update();
            ticks += DECAY_TICKS_PER_UPDATE;
        }
        (app.world().resource::<MadeWorld>().clone(), ticks)
    }

    /// The places of `places` that still hold leaves in `world`.
    fn leaves_left(world: &MadeWorld, places: &[IVec3]) -> Vec<IVec3> {
        places
            .iter()
            .copied()
            .filter(|&p| world.block_id(p) == Some(leaves::ID))
            .collect()
    }

    // Issue #542: the player breaks every log of a tree that world
    // generation grew; the leaves it held decay one after another until none
    // is left, and leaves still connected to another tree's log stay
    // (game-mechanics/MISC.md, Trees: leaves and saplings).
    #[test]
    fn the_crown_of_a_generated_tree_decays_after_its_trunk_is_broken() {
        let (mut world, trunk) = world_with_a_tree();
        let (unconnected, still) = break_trunk(&mut world, &trunk);
        let (world, ticks) = decay_until_gone(world, &unconnected);
        let left = leaves_left(&world, &unconnected);
        assert!(left.is_empty(), "unconnected leaves left: {left:?}");
        assert!(ticks > 100, "they did not all go at once");
        assert_eq!(leaves_left(&world, &still), still, "connected leaves stay");
    }

    // Issue #542: a world saved after the trunk was broken, before its
    // leaves decayed, and loaded again: the leaves still decay.
    #[test]
    fn unconnected_leaves_of_a_loaded_save_decay() {
        let (mut world, trunk) = world_with_a_tree();
        let (unconnected, still) = break_trunk(&mut world, &trunk);
        let mut loaded = MadeWorld::new(world.seed());
        for chunk in world.made_chunks() {
            let saved = crate::save::made_world::capture_chunk(&world, chunk);
            if let Some(saved) = &saved {
                assert_eq!(
                    crate::save::made_world::restore_chunk(&mut loaded, saved),
                    Ok(()),
                    "chunk {chunk} loads"
                );
            }
        }
        assert_eq!(
            leaves_left(&loaded, &unconnected),
            unconnected,
            "the save held the unconnected leaves"
        );
        let (loaded, _) = decay_until_gone(loaded, &unconnected);
        let left = leaves_left(&loaded, &unconnected);
        assert!(left.is_empty(), "unconnected leaves left: {left:?}");
        assert_eq!(leaves_left(&loaded, &still), still, "connected leaves stay");
    }

    /// A tree of `tree` type put into `world` high above every block near
    /// the place the player starts, so no other tree touches it: a trunk
    /// and a block of leaves around its upper part, every leaves block
    /// within the connection distance of the trunk. Returns its logs and
    /// leaves.
    fn tree_in_the_air(
        world: &mut MadeWorld,
        tree: crate::blocks::tree_type::TreeType,
    ) -> (Vec<IVec3>, Vec<IVec3>) {
        use crate::blocks::state::{BlockStates, TREE_TYPE};
        let states = BlockStates::new()
            .with(TREE_TYPE, tree.state_value())
            .unwrap_or_default();
        let start = world.start_feet().floor().as_ivec3();
        let highest = (-4..=4)
            .flat_map(|dx| (-4..=4).map(move |dz| IVec3::new(dx, 0, dz)))
            .map(|d| world.on_top((start + d).as_vec3()).y as i32)
            .max()
            .unwrap_or(start.y);
        let foot = IVec3::new(start.x, highest + 8, start.z);
        let logs: Vec<IVec3> = (0..6).map(|y| foot + IVec3::Y * y).collect();
        let mut crown = Vec::new();
        for y in 2..7 {
            for x in -3..=3 {
                for z in -3..=3 {
                    let pos = foot + IVec3::new(x, y, z);
                    if !logs.contains(&pos) {
                        crown.push(pos);
                    }
                }
            }
        }
        for &log in &logs {
            assert_eq!(
                world.set_block_with_states(log, WoodKind::Log.id(), &states),
                Ok(())
            );
        }
        for &leaf in &crown {
            assert_eq!(
                world.set_block_with_states(leaf, leaves::ID, &states),
                Ok(())
            );
        }
        (logs, crown)
    }

    /// A test app in game in `world`, where leaves decay and items lie and
    /// fall tick by tick as in the running game,
    /// [`DECAY_TICKS_PER_UPDATE`] game ticks in each update.
    fn app_decaying_with_items_in(world: MadeWorld) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                TICK * DECAY_TICKS_PER_UPDATE,
            ))
            .insert_resource(Time::<Virtual>::from_max_delta(
                TICK * DECAY_TICKS_PER_UPDATE,
            ))
            .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .init_state::<AppState>()
            .add_sub_state::<crate::app_state::InGameOverlay>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(crate::inventory::pointer::HeldStack(None))
            .insert_resource(world)
            .add_plugins((
                LeafDecayPlugin::<MadeWorld>::default(),
                DroppedItemsPlugin::<MadeWorld>::default(),
            ));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    // Issue #559: the player breaks every log of a tree; its leaves decay
    // and leave the drops of decayed leaves lying on what lies below the
    // crown (game-mechanics/MISC.md, Drops of decayed leaves: a sapling of
    // their own tree type with a chance of 1 in 20, and 1 or 2 sticks with
    // a chance of 1 in 50).
    #[test]
    fn a_decayed_crown_leaves_its_drops_lying_on_the_ground_below() {
        use crate::blocks::kinds::sapling::SAPLING_ID;
        use crate::blocks::state::{BlockStates, TREE_TYPE};
        use crate::blocks::tree_type::TreeType;
        use crate::crafting::recipes::STICK_ID;

        let mut world = MadeWorld::new_world(WorldSeed::chosen(559));
        let tree = TreeType::Beech;
        let (logs, crown) = tree_in_the_air(&mut world, tree);
        for &log in &logs {
            assert!(BlockAccess::remove_block(&mut world, log), "log at {log}");
        }
        let mut app = app_decaying_with_items_in(world);
        let holds_leaves = |app: &App| {
            let world = app.world().resource::<MadeWorld>();
            crown.iter().any(|&p| world.block_id(p) == Some(leaves::ID))
        };
        // 3 in 4096 at each tick: one leaves block outlives 30 000 ticks
        // with a chance of about e^-22 (game-mechanics/MISC.md, Decay).
        let mut ticks = 0;
        // The crown may take longer to decay than an item lies on the ground
        // (game-mechanics/MISC.md, Items on the ground); this test is about
        // the drops, not their time, so the drops' time is set back to
        // nothing as the crown decays and the early drops stay.
        let keep_drops = |app: &mut App| {
            let mut world = app.world_mut().resource_mut::<MadeWorld>();
            for item in world.items_mut() {
                item.ticks_lying = 0;
            }
        };
        while ticks < 30_000 && holds_leaves(&app) {
            app.update();
            keep_drops(&mut app);
            ticks += DECAY_TICKS_PER_UPDATE;
        }
        assert!(!holds_leaves(&app), "the whole crown decayed");
        // Time for the last drops to fall to the ground: 200 ticks.
        for _ in 0..200 / DECAY_TICKS_PER_UPDATE {
            app.update();
        }
        let world = app.world().resource::<MadeWorld>();
        // Each leaves block drops something with a chance of more than 1
        // in 20, so a crown of this size leaves none with a chance below
        // one in a million.
        assert!(
            !world.items().is_empty(),
            "the {} decayed leaves left no drop",
            crown.len()
        );
        let sapling_states = BlockStates::new()
            .with(TREE_TYPE, tree.state_value())
            .unwrap_or_default();
        for item in world.items() {
            let stack = &item.stack;
            let sapling =
                stack.id == SAPLING_ID && stack.count == 1 && stack.states == sapling_states;
            let sticks = stack.id == STICK_ID && (1..=2).contains(&stack.count);
            assert!(sapling || sticks, "a drop of decayed leaves: {stack:?}");
            let ground = world.on_top(item.position);
            assert_eq!(
                item.position, ground,
                "{stack:?} lies on the highest block of its column, not in the air"
            );
        }
    }
}

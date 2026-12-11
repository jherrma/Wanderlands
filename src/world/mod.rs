//! The world: its blocks, the block registry, the flat test world, the
//! simulation and view distances and the chunks made around the player. It is the top layer: it puts the other areas
//! together, and no other area uses it. Where another area needs the world,
//! that area states what it needs as a trait, and this area implements it
//! and adds that area's systems for the world it shows.

pub mod block_kinds;
pub mod block_world;
pub mod example;
pub mod flat;
pub mod registry;
pub mod simulation;
pub mod streaming;

use bevy::prelude::*;

use crate::app_state::AppState;
use crate::creatures::creature;
use crate::creatures::kinds::PLACEHOLDER_CUBE;
use crate::hud::block_highlight::BlockHighlightPlugin;
use crate::player::{BlockEditingPlugin, GroundPlugin};
use crate::render::cracks::CracksPlugin;
use crate::render::example_view::ExampleViewPlugin;
use crate::render::flat_world::FlatWorldPlugin;
use example::ExampleWorld;
use flat::ShownWorld;
use streaming::ChunkStreamingPlugin;

/// Where the test creature stands, from the player's start: a few blocks
/// ahead of the player, who first looks along -Z. Placeholder: no spec says
/// where creatures appear in the test world; 3 blocks puts it in view and
/// within the reach for hitting once the player looks down at it.
const TEST_CREATURE_FROM_START: Vec3 = Vec3::new(0.0, 0.0, -3.0);

/// The shown test world, and the systems of other areas that read it: the
/// player stands in it and breaks and places its blocks, the highlight and
/// the cracks of a break are drawn in it, its blocks are drawn and one
/// placeholder creature stands on
/// it. Beside it, the chunks of the generated world are made and unloaded
/// around the player. Also the example world behind the main menu, which is
/// only drawn and looked at.
pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ShownWorld>()
            .init_resource::<ExampleWorld>()
            .add_plugins((
                FlatWorldPlugin::<ExampleWorld>::shown_in(AppState::MainMenu),
                ExampleViewPlugin::<ExampleWorld>::default(),
                FlatWorldPlugin::<ShownWorld>::default(),
                BlockHighlightPlugin::<ShownWorld>::default(),
                CracksPlugin::<ShownWorld>::default(),
                GroundPlugin::<ShownWorld>::default(),
                BlockEditingPlugin::<ShownWorld>::default(),
                ChunkStreamingPlugin,
            ))
            .add_systems(OnEnter(AppState::InGame), spawn_test_creature);
    }
}

/// Puts one placeholder creature on the shown world, a few blocks from where
/// the player starts. It goes when the player leaves the world.
fn spawn_test_creature(mut commands: Commands, shown: Res<ShownWorld>) {
    let feet = shown.start_feet() + TEST_CREATURE_FROM_START;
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
    use crate::creatures::Creature;
    use crate::creatures::body::CreatureBody;
    use crate::player::PlayerPlugin;
    use crate::player::movement::Body;
    use crate::tick::TICK;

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

    #[test]
    fn one_creature_stands_on_the_shown_world_a_few_blocks_from_the_start() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .init_resource::<ShownWorld>()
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
        let shown = ShownWorld::default();
        let start = shown.start_feet();
        let feet = found[0].feet;
        assert_eq!(feet.y, start.y, "it stands on the surface, like the player");
        let apart = Vec2::new(feet.x - start.x, feet.z - start.z).length();
        assert!(
            (2.0..=5.0).contains(&apart),
            "a few blocks from the start (no spec sets how far), got {apart}"
        );
        let below = IVec3::new(
            feet.x.floor() as i32,
            feet.y as i32 - 1,
            feet.z.floor() as i32,
        );
        assert!(shown.is_solid(below), "a block is under its feet");
    }
}

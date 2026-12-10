//! The world: its blocks, the block registry, the flat test world and the
//! simulation distance. It is the top layer: it puts the other areas
//! together, and no other area uses it. Where another area needs the world,
//! that area states what it needs as a trait, and this area implements it
//! and adds that area's systems for the world it shows.

pub mod block_kinds;
pub mod block_world;
pub mod flat;
pub mod registry;
pub mod simulation;

use bevy::prelude::*;

use crate::hud::block_highlight::BlockHighlightPlugin;
use crate::player::GroundPlugin;
use crate::render::flat_world::FlatWorldPlugin;
use flat::ShownWorld;

/// The shown test world, and the systems of other areas that read it: the
/// player stands in it, the highlight is drawn in it and its blocks are drawn.
pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ShownWorld>().add_plugins((
            FlatWorldPlugin::<ShownWorld>::default(),
            BlockHighlightPlugin::<ShownWorld>::default(),
            GroundPlugin::<ShownWorld>::default(),
        ));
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
    use crate::app_state::AppState;
    use crate::player::PlayerPlugin;
    use crate::player::movement::Body;

    /// The player's body in a test app.
    fn bodies(app: &mut App) -> Vec<Body> {
        let mut bodies = app.world_mut().query::<&Body>();
        bodies.iter(app.world()).copied().collect()
    }

    #[test]
    fn the_player_enters_standing_on_the_shown_world() {
        // The player starts where the shown world says, and its blocks hold
        // the player up: a few updates later the feet are still there.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            // Each update lets game time pass, so the player's ticks run.
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                75,
            )))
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
        for _ in 0..5 {
            app.update();
        }
        assert_eq!(
            bodies(&mut app)[0].feet,
            start,
            "the blocks hold the player up"
        );
    }
}

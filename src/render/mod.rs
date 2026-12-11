//! Drawing the world.

pub mod cracks;
pub mod creatures;
pub mod example_view;
pub mod flat_world;

use bevy::prelude::*;

use crate::app_state::AppState;

/// Adds the light of the world and the look of creatures. The blocks need
/// the world they are drawn from, so the world area adds them
/// (`flat_world::FlatWorldPlugin`).
pub struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), flat_world::spawn_light)
            .add_systems(
                PostUpdate,
                creatures::dress_creatures.run_if(in_state(AppState::InGame)),
            );
    }
}

//! Drawing the world.

pub mod flat_world;

use bevy::prelude::*;

use crate::app_state::AppState;

/// Adds the light of the world. The blocks need the world they are drawn
/// from, so the world area adds them (`flat_world::FlatWorldPlugin`).
pub struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), flat_world::spawn_light);
    }
}

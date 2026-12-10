//! Drawing the world.

pub mod flat_world;

use bevy::prelude::*;

/// Adds everything that draws the world.
pub struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(flat_world::FlatWorldPlugin);
    }
}

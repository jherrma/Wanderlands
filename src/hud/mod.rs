//! The heads-up display.

pub mod block_highlight;
pub mod crosshair;

use bevy::prelude::*;

/// Adds the crosshair. The outline of the pointed block needs the world it
/// is drawn in, so the world area adds it
/// (`block_highlight::BlockHighlightPlugin`).
pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crosshair::CrosshairPlugin);
    }
}

//! The heads-up display.

pub mod block_highlight;
pub mod crosshair;

use bevy::prelude::*;

/// Adds the crosshair and the outline of the pointed block.
pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            crosshair::CrosshairPlugin,
            block_highlight::BlockHighlightPlugin,
        ));
    }
}

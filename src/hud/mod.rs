//! The heads-up display.

pub mod block_highlight;
pub mod crosshair;
pub mod debug_overlay;
pub mod hotbar;
pub mod inventory_screen;
pub mod slots;
pub mod vitals;

use bevy::prelude::*;

/// Adds the crosshair, the hotbar, the health and hunger bars, the inventory
/// screen and the debug overlay. The outline of the pointed block needs the
/// world it is drawn in, so the world area adds it
/// (`block_highlight::BlockHighlightPlugin`).
pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            crosshair::CrosshairPlugin,
            debug_overlay::DebugOverlayPlugin,
            hotbar::HotbarPlugin,
            inventory_screen::InventoryScreenPlugin,
            vitals::VitalsPlugin,
        ));
    }
}

//! The heads-up display.

pub mod air_bubbles;
pub mod block_highlight;
pub mod crosshair;
pub mod debug_overlay;
pub mod eating_view;
pub mod hotbar;
pub mod inventory_screen;
pub mod slots;
pub mod vitals;

use bevy::prelude::*;

/// Adds the crosshair, the hotbar, the health and hunger bars, the row of
/// air bubbles, the view of
/// eating, the inventory screen and the debug overlay. The outline of the
/// pointed block needs the world it is drawn in, so the world area adds it
/// (`block_highlight::BlockHighlightPlugin`).
pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            air_bubbles::AirBubblesPlugin,
            crosshair::CrosshairPlugin,
            debug_overlay::DebugOverlayPlugin,
            eating_view::EatingViewPlugin,
            hotbar::HotbarPlugin,
            inventory_screen::InventoryScreenPlugin,
            vitals::VitalsPlugin,
        ));
    }
}

//! The interface font (`TOOLS.md`, Fonts): all English text in menus, the HUD
//! and screens is drawn in the Ark Pixel Font, 12 px, proportional.
//!
//! The font takes the place of the engine's built-in font, so every text that
//! names no font of its own uses it. Text is drawn at whole multiples of the
//! font's 12 pixel grid, where its pixels stay sharp.

use bevy::prelude::*;

use crate::assets::AssetLookup;

/// The logical name of the font for text in Latin script, which English uses.
pub const LATIN: &str = "wanderlands:font/latin";

/// The height of the font's pixel grid. Text sizes are whole multiples of it.
pub const PIXEL_GRID: f32 = 12.0;

/// Puts the interface font in place of the engine's built-in font.
pub struct InterfaceFontPlugin;

impl Plugin for InterfaceFontPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, use_interface_font);
    }
}

/// Replaces the engine's built-in font with the interface font. This runs at
/// startup, before any text is laid out: the engine takes in each font once,
/// the first time it lays out text. When no source has a usable font, the
/// lookup has reported it and the built-in font stays.
fn use_interface_font(lookup: Res<AssetLookup>, mut fonts: ResMut<Assets<Font>>) {
    let Some(font) = lookup.font(LATIN) else {
        return;
    };
    if let Err(error) = fonts.insert(AssetId::default(), font) {
        warn!("the interface font {LATIN} could not replace the built-in font: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font_bytes(font: Option<&Font>) -> Option<Vec<u8>> {
        font.map(|font| font.data.as_ref().to_vec())
    }

    #[test]
    fn the_interface_font_replaces_the_engine_font() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Font>()
            .init_resource::<AssetLookup>()
            .add_plugins(InterfaceFontPlugin);
        app.update();

        let interface = font_bytes(AssetLookup::default().font(LATIN).as_ref());
        assert!(interface.is_some(), "the interface font is built in");
        assert_eq!(
            font_bytes(
                app.world()
                    .resource::<Assets<Font>>()
                    .get(AssetId::default())
            ),
            interface,
            "text that names no font is drawn in the interface font"
        );
    }
}

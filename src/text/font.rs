//! The interface font (`TOOLS.md`, Fonts): all English text in menus, the HUD
//! and screens is drawn in the Ark Pixel Font, 12 px, proportional.
//!
//! The font takes the place of the engine's built-in font, so every text that
//! names no font of its own uses it. The font's pixels stay sharp only when
//! each is a whole number of screen pixels, so the text size must be a whole
//! multiple of the 12 pixel grid in physical pixels: the logical size times the
//! scale factor the interface is drawn with. Sizes come from [`interface_text`]
//! (a whole multiple of the grid, no smoothing), and the interface scale is
//! kept at a value that makes the window's scale factor a whole number.

use bevy::{prelude::*, window::PrimaryWindow};

use crate::assets::lookup::AssetLookup;

/// The logical name of the font for text in Latin script, which English uses.
pub const LATIN: &str = "wanderlands:font/latin";

/// The height of the font's pixel grid. Text sizes are whole multiples of it.
pub const PIXEL_GRID: f32 = 12.0;

/// Puts the interface font in place of the engine's built-in font.
pub struct InterfaceFontPlugin;

impl Plugin for InterfaceFontPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, use_interface_font)
            .add_systems(Update, keep_interface_on_whole_pixels);
    }
}

/// The font settings of an interface text that is `multiple` times the pixel
/// grid high. The engine's grey edge smoothing is off, as for any pixel font.
pub fn interface_text(multiple: f32) -> TextFont {
    TextFont {
        font_size: FontSize::Px(multiple * PIXEL_GRID),
        font_smoothing: FontSmoothing::None,
        ..default()
    }
}

/// The interface scale that makes the window's scale factor (the display
/// scaling, such as 1.25 at 125%) a whole number of screen pixels per logical
/// pixel: the factor rounded to the nearest whole number, and at least 1. At a
/// display scaling of 100% or more, the interface then stays within a third of
/// the size the scaling asks for.
pub fn whole_pixel_ui_scale(window_scale_factor: f32) -> f32 {
    if window_scale_factor.is_finite() && window_scale_factor > 0.0 {
        window_scale_factor.round().max(1.0) / window_scale_factor
    } else {
        1.0
    }
}

/// Keeps the interface scale at [`whole_pixel_ui_scale`] of the primary
/// window, which changes when the window moves to another display.
fn keep_interface_on_whole_pixels(
    window: Single<&Window, With<PrimaryWindow>>,
    mut scale: ResMut<UiScale>,
) {
    let wanted = whole_pixel_ui_scale(window.scale_factor());
    if scale.0 != wanted {
        scale.0 = wanted;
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
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use bevy::{
        input::InputPlugin,
        picking::DefaultPickingPlugins,
        render::{camera::CameraPlugin, texture::ManualTextureViews},
        text::{DEFAULT_FONT_DATA, TextPlugin},
        ui::UiPlugin,
        window::WindowResolution,
    };
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    fn font_bytes(font: Option<&Font>) -> Option<Vec<u8>> {
        font.map(|font| font.data.as_ref().to_vec())
    }

    #[test]
    fn the_interface_scale_makes_every_text_size_whole_physical_pixels() {
        for window_scale in [0.8, 1.0, 1.25, 1.49, 1.5, 1.75, 1.9, 2.0, 2.25, 2.5, 3.0] {
            let drawn_scale = window_scale * whole_pixel_ui_scale(window_scale);
            for multiple in [1.0, 2.0, 3.0, 4.0] {
                let size = multiple * PIXEL_GRID;
                assert!(
                    matches!(interface_text(multiple).font_size, FontSize::Px(px) if px == size)
                );
                let physical = size * drawn_scale;
                assert!(
                    (physical % PIXEL_GRID).min(PIXEL_GRID - physical % PIXEL_GRID) < 0.001,
                    "{multiple} x grid at window scale {window_scale} is {physical} physical px"
                );
            }
        }
    }

    #[test]
    fn the_interface_stays_within_a_third_of_the_size_the_display_scaling_asks_for() {
        // Issue #302: at every display scaling from 100% to 300%, the
        // interface is drawn within about a third of the size the scaling asks for.
        for percent in 100..=300 {
            let window_scale = percent as f32 / 100.0;
            let size = whole_pixel_ui_scale(window_scale);
            assert!(
                (2.0 / 3.0 - 0.001..=4.0 / 3.0 + 0.001).contains(&size),
                "at {percent}% the interface is drawn at {size} times the asked size"
            );
        }
    }

    #[test]
    fn the_interface_scale_follows_the_primary_window() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_resource::<UiScale>()
            .init_resource::<AssetLookup>()
            .init_asset::<Font>()
            .add_plugins(InterfaceFontPlugin);
        app.world_mut().spawn((
            Window {
                resolution: bevy::window::WindowResolution::default()
                    .with_scale_factor_override(1.25),
                ..default()
            },
            PrimaryWindow,
        ));
        app.update();
        assert!((app.world().resource::<UiScale>().0 * 1.25 - 1.0).abs() < 0.001);
    }

    #[test]
    fn the_interface_font_replaces_the_engine_font() {
        // AGENTS.md, This repository, Asset lookup: the interface font takes
        // the place of the engine's built-in font, so text that names no font
        // is drawn in it. The engine's own UI text layout shows which font a
        // text is drawn in: "iiiiWWWW" is much narrower in a proportional
        // font than in a font whose letters are all as wide as the widest.
        const TEXT: &str = "iiiiWWWW";
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            WindowPlugin {
                primary_window: None,
                ..default()
            },
            ImagePlugin::default(),
            CameraPlugin,
            TransformPlugin,
            InputPlugin,
            DefaultPickingPlugins,
            TextPlugin,
            UiPlugin,
        ))
        .init_asset::<bevy::image::TextureAtlasLayout>()
        .init_resource::<ManualTextureViews>()
        .init_resource::<AssetLookup>()
        .add_plugins(InterfaceFontPlugin);
        app.world_mut().spawn((
            Window {
                resolution: WindowResolution::new(800, 600),
                ..default()
            },
            PrimaryWindow,
        ));
        app.world_mut().spawn(Camera2d);

        let engine = DEFAULT_FONT_DATA.to_vec();
        assert!(
            font_bytes(
                app.world()
                    .resource::<Assets<Font>>()
                    .get(AssetId::default())
            )
            .as_deref()
                == Some(engine.as_slice()),
            "the engine's own font is in place before the interface font plugin runs"
        );
        let interface = font_bytes(AssetLookup::default().font(LATIN).as_ref());
        assert!(interface.is_some(), "the interface font is built in");
        let interface = interface.unwrap_or_default();
        assert!(interface != engine, "the two fonts are different fonts");

        // The same two fonts under their own handles, named explicitly.
        let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
        let named_interface = fonts.add(Font::from_bytes(interface));
        let named_engine = fonts.add(Font::from_bytes(engine));
        let [no_font, interface_font, engine_font] = [
            TextFont::default(),
            TextFont::default().with_font(named_interface),
            TextFont::default().with_font(named_engine),
        ]
        .map(|font| app.world_mut().spawn((Text::new(TEXT), font)).id());
        for _ in 0..3 {
            app.update();
        }

        let width = |text: Entity| {
            app.world()
                .get::<ComputedNode>(text)
                .map_or(0.0, |node| node.size.x)
        };
        assert!(width(interface_font) > 0.0, "the text was laid out");
        assert_eq!(
            width(no_font),
            width(interface_font),
            "text that names no font is as wide as text in the interface font"
        );
        assert_ne!(
            width(no_font),
            width(engine_font),
            "text that names no font is not as wide as text in the engine's font"
        );
    }
}

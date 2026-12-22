//! The two typefaces of the interface (`specification/INTERFACE.md`, The
//! look; `TOOLS.md`, Fonts): Inter, proportional and with every weight in one
//! file, for all text of the interface, and Liberation Mono, fixed-width, for
//! the debug overlay.
//!
//! Inter takes the place of the engine's built-in font, so every text that
//! names no font of its own uses it. The sizes and weights of texts are in
//! [`crate::theme::TextStyle`]; [`interface_text`] gives a text its style and
//! its colour.

use bevy::{asset::uuid_handle, prelude::*, text::DEFAULT_FONT_DATA, text::LineHeight};

use crate::assets::lookup::AssetLookup;
use crate::theme::{Ink, Paint, TextStyle};

/// The logical name of the font for text in Latin script, which English uses.
pub const LATIN: &str = "wanderlands:font/latin";
/// The logical name of the fixed-width font for text in Latin script.
pub const LATIN_FIXED_WIDTH: &str = "wanderlands:font/latin_fixed_width";

/// The fixed-width font, once [`InterfaceFontPlugin`] has put it in place.
const FIXED_WIDTH: Handle<Font> = uuid_handle!("4f0d7c1e-6a53-4d0b-9f43-2f7f7a1c8e75");

/// The size and the line height of the debug overlay's text, in interface
/// units (`game-mechanics/INTERFACE.md`, Interface: text).
const DEBUG_SIZE: f32 = 20.0;
const DEBUG_LINE_HEIGHT: f32 = 28.0;

/// Puts the interface font in place of the engine's built-in font, and the
/// fixed-width font beside it.
pub struct InterfaceFontPlugin;

impl Plugin for InterfaceFontPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, use_interface_fonts);
    }
}

/// The font, size and weight of an interface text.
pub fn text_font(style: TextStyle) -> TextFont {
    let (size, weight) = style.size_and_weight();
    TextFont {
        font_size: FontSize::Px(size),
        weight,
        ..default()
    }
}

/// The look of an interface text in the primary text colour.
pub fn interface_text(style: TextStyle) -> impl Bundle {
    painted_text(style, Paint::Text)
}

/// The look of an interface text in the colour of the role `paint`.
pub fn painted_text(style: TextStyle, paint: Paint) -> impl Bundle {
    (text_font(style), Ink::new(paint))
}

/// The font, size, weight and line height of the debug overlay's text. Its
/// colours, the same in both schemes, are the overlay's own.
pub fn debug_text() -> impl Bundle {
    (
        TextFont {
            font: FIXED_WIDTH.into(),
            font_size: FontSize::Px(DEBUG_SIZE),
            weight: FontWeight::BOLD,
            ..default()
        },
        LineHeight::Px(DEBUG_LINE_HEIGHT),
    )
}

/// Replaces the engine's built-in font with the interface font and adds the
/// fixed-width font. This runs at startup, before any text is laid out: the
/// engine takes in each font once, the first time it lays out text. When no
/// source has a usable font, the lookup has reported it and the engine's
/// built-in font, a fixed-width one, is used in its place.
fn use_interface_fonts(lookup: Res<AssetLookup>, mut fonts: ResMut<Assets<Font>>) {
    let fixed_width = lookup
        .font(LATIN_FIXED_WIDTH)
        .unwrap_or_else(|| Font::from_bytes(DEFAULT_FONT_DATA.to_vec()));
    let fixed_width = (LATIN_FIXED_WIDTH, FIXED_WIDTH.id(), Some(fixed_width));
    let interface = (LATIN, AssetId::default(), lookup.font(LATIN));
    for (name, place, font) in [interface, fixed_width] {
        if let Some(font) = font
            && let Err(error) = fonts.insert(place, font)
        {
            warn!("the font {name} could not be put in place: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        input::InputPlugin,
        picking::DefaultPickingPlugins,
        render::{camera::CameraPlugin, texture::ManualTextureViews},
        text::TextPlugin,
        ui::UiPlugin,
        window::{PrimaryWindow, WindowResolution},
    };

    fn font_bytes(font: Option<&Font>) -> Option<Vec<u8>> {
        font.map(|font| font.data.as_ref().to_vec())
    }

    /// An app that lays text out with the engine's own layout, with the
    /// interface's fonts put in place at its first update.
    fn text_app() -> App {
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
        app
    }

    /// The width of each of `texts` once it is laid out.
    fn widths<const N: usize>(app: &mut App, texts: [Entity; N]) -> [f32; N] {
        for _ in 0..3 {
            app.update();
        }
        texts.map(|text| {
            app.world()
                .get::<ComputedNode>(text)
                .map_or(0.0, |node| node.size.x)
        })
    }

    #[test]
    fn the_debug_overlay_has_a_fixed_width_font_and_the_interface_has_weights() {
        // specification/INTERFACE.md, The look: one proportional typeface in
        // several weights, and a fixed-width one for the debug overlay.
        let mut app = text_app();
        let world = app.world_mut();
        let texts = [
            world.spawn((Text::new("iiii"), debug_text())).id(),
            world.spawn((Text::new("WWWW"), debug_text())).id(),
            world
                .spawn((Text::new("WWWW"), text_font(TextStyle::Hint)))
                .id(),
            world
                .spawn((Text::new("WWWW"), text_font(TextStyle::StackCount)))
                .id(),
        ];
        let [narrow, wide, regular, bold] = widths(&mut app, texts);
        assert!(narrow > 0.0, "the text was laid out");
        assert_eq!(narrow, wide, "every letter of the debug overlay is as wide");
        assert!(
            bold > regular,
            "bold is wider than regular at the same size: {bold}, {regular}"
        );
        let fixed = font_bytes(app.world().resource::<Assets<Font>>().get(&FIXED_WIDTH));
        let built_in = font_bytes(AssetLookup::default().font(LATIN_FIXED_WIDTH).as_ref());
        assert!(built_in.is_some(), "the fixed-width font is built in");
        assert!(fixed == built_in, "the overlay uses the font of the lookup");
    }

    #[test]
    fn the_interface_font_replaces_the_engine_font() {
        // AGENTS.md, This repository, Asset lookup: the interface font takes
        // the place of the engine's built-in font, so text that names no font
        // is drawn in it. The engine's own UI text layout shows which font a
        // text is drawn in: "iiiiWWWW" is much narrower in a proportional
        // font than in a font whose letters are all as wide as the widest.
        const TEXT: &str = "iiiiWWWW";
        let mut app = text_app();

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

//! The asset lookup: its sources, its problem reports and the decoding of
//! textures and fonts.

use std::fmt;

use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType, TextureError},
    prelude::*,
};

use super::built_in::BuiltIn;
use super::placeholder::placeholder_texture;

/// Where the lookup finds assets: the built-in assets, or later an asset pack.
pub trait AssetSource: Send + Sync + 'static {
    /// Who the source is, for problem reports: `built-in` or a pack's id.
    fn label(&self) -> &str;
    /// The stored bytes of the asset with this logical name, if the source has it.
    fn bytes(&self, name: &str) -> Option<&[u8]>;
}

impl AssetSource for BuiltIn {
    fn label(&self) -> &str {
        BuiltIn::LABEL
    }

    fn bytes(&self, name: &str) -> Option<&[u8]> {
        BuiltIn::find(name)
    }
}

/// Something wrong with one asset, reported by the asset's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetProblem {
    /// A source has the asset, but it cannot be read; the next source is asked.
    Broken {
        name: String,
        source: String,
        error: String,
    },
    /// No source has a usable asset; the placeholder is shown: the
    /// placeholder texture, or for a font the engine's built-in font.
    Placeholder { name: String },
}

impl fmt::Display for AssetProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AssetProblem::Broken {
                name,
                source,
                error,
            } => write!(
                f,
                "asset {name} from {source} could not be read ({error}); asking the next source"
            ),
            AssetProblem::Placeholder { name } => write!(
                f,
                "no source has a usable asset {name}; showing the placeholder"
            ),
        }
    }
}

/// The one asset lookup, with its sources in priority order.
#[derive(Resource)]
pub struct AssetLookup {
    sources: Vec<Box<dyn AssetSource>>,
}

impl Default for AssetLookup {
    /// The built-in assets only.
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl AssetLookup {
    /// A lookup that asks `sources` in this order, then the built-in assets.
    pub fn new(mut sources: Vec<Box<dyn AssetSource>>) -> Self {
        sources.push(Box::new(BuiltIn));
        Self { sources }
    }

    /// The texture with this logical name, or the placeholder. Every problem
    /// met on the way is logged as a warning that names the asset.
    pub fn texture(&self, name: &str) -> Image {
        let (image, problems) = self.find_texture(name);
        for problem in &problems {
            warn!("{problem}");
        }
        image
    }

    /// The texture with this logical name, or the placeholder, and the
    /// problems met on the way.
    fn find_texture(&self, name: &str) -> (Image, Vec<AssetProblem>) {
        let (image, problems) = self.find(name, decode_texture);
        (image.unwrap_or_else(placeholder_texture), problems)
    }

    /// The font with this logical name, or `None` when no source has a usable
    /// one, in which case the engine's built-in font stays in use. Every
    /// problem met on the way is logged as a warning that names the asset.
    pub fn font(&self, name: &str) -> Option<Font> {
        let (font, problems) = self.find_font(name);
        for problem in &problems {
            warn!("{problem}");
        }
        font
    }

    /// The font with this logical name, if a source has a usable one, and the
    /// problems met on the way.
    fn find_font(&self, name: &str) -> (Option<Font>, Vec<AssetProblem>) {
        self.find(name, decode_font)
    }

    /// The first asset with this logical name that `decode` accepts, asking
    /// the sources in order, and the problems met on the way.
    fn find<T, E: fmt::Display>(
        &self,
        name: &str,
        decode: impl Fn(&[u8]) -> Result<T, E>,
    ) -> (Option<T>, Vec<AssetProblem>) {
        let mut problems = Vec::new();
        for source in &self.sources {
            let Some(bytes) = source.bytes(name) else {
                continue;
            };
            match decode(bytes) {
                Ok(asset) => return (Some(asset), problems),
                Err(error) => problems.push(AssetProblem::Broken {
                    name: name.to_owned(),
                    source: source.label().to_owned(),
                    error: error.to_string(),
                }),
            }
        }
        problems.push(AssetProblem::Placeholder {
            name: name.to_owned(),
        });
        (None, problems)
    }
}

/// The first four bytes of the font files the engine reads: TrueType
/// outlines, CFF outlines (`OTTO`), the old Apple TrueType tag and a font
/// collection (OpenType specification, Font file organization).
const FONT_SIGNATURES: [&[u8; 4]; 4] = [b"\0\x01\0\0", b"OTTO", b"true", b"ttcf"];

/// An OpenType or TrueType font. The engine reads the font only when text is
/// laid out, so this checks the file signature to tell a font from other
/// bytes before it replaces anything.
fn decode_font(bytes: &[u8]) -> Result<Font, &'static str> {
    if FONT_SIGNATURES
        .iter()
        .any(|signature| bytes.starts_with(&signature[..]))
    {
        Ok(Font::from_bytes(bytes.to_vec()))
    } else {
        Err("not an OpenType or TrueType font")
    }
}

/// A PNG texture, drawn with sharp pixels.
pub(super) fn decode_texture(bytes: &[u8]) -> Result<Image, TextureError> {
    Image::from_buffer(
        bytes,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::nearest(),
        RenderAssetUsages::RENDER_WORLD,
    )
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::super::built_in::{BUILT_IN, BUILT_IN_FONTS};
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// A source for tests, standing in for an asset pack: a fixed list of
    /// logical names and bytes.
    struct Pack {
        label: &'static str,
        assets: Vec<(&'static str, &'static [u8])>,
    }

    impl AssetSource for Pack {
        fn label(&self) -> &str {
            self.label
        }

        fn bytes(&self, name: &str) -> Option<&[u8]> {
            self.assets
                .iter()
                .find(|(entry, _)| *entry == name)
                .map(|(_, bytes)| *bytes)
        }
    }

    const DIRT: &str = "wanderlands:block/dirt";
    const GRASS_BLOCK: &str = "wanderlands:block/grass_block";
    const NOT_AN_IMAGE: &[u8] = b"these bytes are not a PNG";

    fn built_in(name: &str) -> &'static [u8] {
        BUILT_IN
            .iter()
            .chain(BUILT_IN_FONTS)
            .find(|(entry, _)| *entry == name)
            .map(|(_, bytes)| *bytes)
            .unwrap_or_default()
    }

    /// The pixels of a texture, to tell which asset a lookup returned.
    fn pixels(image: &Image) -> Option<Vec<u8>> {
        image.data.clone()
    }

    fn pixels_of(bytes: &[u8]) -> Option<Vec<u8>> {
        decode_texture(bytes).ok().and_then(|image| image.data)
    }

    fn pack(
        label: &'static str,
        assets: Vec<(&'static str, &'static [u8])>,
    ) -> Box<dyn AssetSource> {
        Box::new(Pack { label, assets })
    }

    #[test]
    fn every_built_in_texture_is_16_by_16_pixels() {
        for (name, bytes) in BUILT_IN {
            let size = decode_texture(bytes).map(|image| image.size());
            assert!(
                matches!(size, Ok(size) if size == UVec2::new(16, 16)),
                "{name}: game-mechanics/ART-STYLE.md, every block texture is 16 by 16 pixels per face"
            );
        }
    }

    #[test]
    fn a_built_in_asset_is_found_by_its_logical_name() {
        let (image, problems) = AssetLookup::default().find_texture(GRASS_BLOCK);
        assert_eq!(problems, Vec::new());
        assert_eq!(pixels(&image), pixels_of(built_in(GRASS_BLOCK)));
    }

    #[test]
    fn the_first_source_that_has_the_asset_wins() {
        let dirt_first = AssetLookup::new(vec![
            pack("first", vec![("test:block/x", built_in(DIRT))]),
            pack("second", vec![("test:block/x", built_in(GRASS_BLOCK))]),
        ]);
        let grass_first = AssetLookup::new(vec![
            pack("first", vec![("test:block/x", built_in(GRASS_BLOCK))]),
            pack("second", vec![("test:block/x", built_in(DIRT))]),
        ]);
        assert_eq!(
            pixels(&dirt_first.texture("test:block/x")),
            pixels_of(built_in(DIRT))
        );
        assert_eq!(
            pixels(&grass_first.texture("test:block/x")),
            pixels_of(built_in(GRASS_BLOCK))
        );
    }

    #[test]
    fn a_source_without_the_asset_is_passed_over() {
        let lookup = AssetLookup::new(vec![
            pack("empty", Vec::new()),
            pack("dirt", vec![("test:block/x", built_in(DIRT))]),
        ]);
        let (image, problems) = lookup.find_texture("test:block/x");
        assert_eq!(problems, Vec::new(), "a source may lack an asset");
        assert_eq!(pixels(&image), pixels_of(built_in(DIRT)));
    }

    #[test]
    fn a_pack_replaces_a_built_in_asset() {
        let lookup = AssetLookup::new(vec![pack("pack", vec![(GRASS_BLOCK, built_in(DIRT))])]);
        assert_eq!(
            pixels(&lookup.texture(GRASS_BLOCK)),
            pixels_of(built_in(DIRT))
        );
    }

    #[test]
    fn a_broken_asset_falls_back_to_the_built_in_one_and_is_reported() {
        // proposals/PACKS.md, Broken asset packs: the built-in asset is used
        // instead and the problem is reported by name.
        let lookup = AssetLookup::new(vec![pack("broken", vec![(GRASS_BLOCK, NOT_AN_IMAGE)])]);
        let (image, problems) = lookup.find_texture(GRASS_BLOCK);
        assert_eq!(pixels(&image), pixels_of(built_in(GRASS_BLOCK)));
        assert!(
            matches!(
                problems.as_slice(),
                [AssetProblem::Broken { name, source, .. }] if name == GRASS_BLOCK && source == "broken"
            ),
            "one report naming the asset and the source, got {problems:?}"
        );
    }

    #[test]
    fn a_missing_asset_shows_the_placeholder() {
        let (image, _) = AssetLookup::default().find_texture("wanderlands:block/missing");
        assert_eq!(pixels(&image), pixels(&placeholder_texture()));
    }

    #[test]
    fn a_missing_asset_is_reported_by_name() {
        let (_, problems) = AssetLookup::default().find_texture("wanderlands:block/missing");
        assert_eq!(
            problems,
            vec![AssetProblem::Placeholder {
                name: "wanderlands:block/missing".to_owned()
            }]
        );
        assert!(
            problems
                .iter()
                .all(|problem| problem.to_string().contains("wanderlands:block/missing")),
            "the warning names the asset"
        );
    }

    #[test]
    fn an_asset_broken_everywhere_shows_the_placeholder() {
        let lookup = AssetLookup::new(vec![pack("broken", vec![("test:block/x", NOT_AN_IMAGE)])]);
        let (image, problems) = lookup.find_texture("test:block/x");
        assert_eq!(pixels(&image), pixels(&placeholder_texture()));
        assert_eq!(
            problems.len(),
            2,
            "the broken file and the placeholder are both reported"
        );
    }

    const LATIN: &str = "wanderlands:font/latin";
    const NOT_A_FONT: &[u8] = b"these bytes are not a font";

    /// The stored bytes of a font, to tell which asset a lookup returned.
    fn font_bytes(font: &Option<Font>) -> Option<Vec<u8>> {
        font.as_ref().map(|font| font.data.as_ref().to_vec())
    }

    #[test]
    fn a_built_in_font_is_found_by_its_logical_name() {
        let (font, problems) = AssetLookup::default().find_font(LATIN);
        assert_eq!(problems, Vec::new());
        assert_eq!(font_bytes(&font), Some(built_in(LATIN).to_vec()));
    }

    #[test]
    fn the_latin_font_is_the_latin_set_of_the_ark_pixel_font_12px_proportional() {
        // TOOLS.md, Fonts, and issue #232 choose the Ark Pixel Font, 12 px,
        // proportional, Latin set. The font file names itself in its name
        // table, in UTF-16 big-endian.
        let family: Vec<u8> = "Ark Pixel 12px Prop latin"
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect();
        assert!(
            built_in(LATIN)
                .windows(family.len())
                .any(|window| window == family.as_slice()),
            "the built-in Latin font is Ark Pixel 12px Prop latin"
        );
    }

    #[test]
    fn a_broken_font_falls_back_to_the_built_in_one_and_is_reported() {
        let lookup = AssetLookup::new(vec![pack("broken", vec![(LATIN, NOT_A_FONT)])]);
        let (font, problems) = lookup.find_font(LATIN);
        assert_eq!(font_bytes(&font), Some(built_in(LATIN).to_vec()));
        assert!(
            matches!(
                problems.as_slice(),
                [AssetProblem::Broken { name, source, .. }] if name == LATIN && source == "broken"
            ),
            "one report naming the asset and the source, got {problems:?}"
        );
    }

    #[test]
    fn a_missing_font_leaves_the_engine_font_and_is_reported() {
        let (font, problems) = AssetLookup::default().find_font("wanderlands:font/missing");
        assert!(
            font.is_none(),
            "nothing replaces the engine's built-in font"
        );
        assert_eq!(
            problems,
            vec![AssetProblem::Placeholder {
                name: "wanderlands:font/missing".to_owned()
            }]
        );
    }
}

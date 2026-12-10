//! The one asset lookup (`AGENTS.md` rule 48): every asset is found by its
//! logical name, never by a file path.
//!
//! A logical name is `namespace:kind/name`, for example
//! `wanderlands:block/grass_block`: the namespace of whatever defines the asset
//! (`wanderlands` for the base game), then what the asset is. The lookup asks
//! its sources in priority order and takes the first usable asset. The
//! built-in assets are always asked last. They are compiled into the program,
//! so every target, the web included, has them without loading files. Asset
//! packs become further sources in front of them.
//!
//! A texture that no source has, or that is broken in every source that has
//! it, is shown with the placeholder texture; such a font is left to the
//! engine's built-in font. Every problem is reported by the
//! asset's name (`proposals/PACKS.md`, Broken asset packs), and none of them
//! crashes the game.

use std::fmt;

use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType, TextureError},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

/// Where the lookup finds assets: the built-in assets, or later an asset pack.
pub trait AssetSource: Send + Sync + 'static {
    /// Who the source is, for problem reports: `built-in` or a pack's id.
    fn label(&self) -> &str;
    /// The stored bytes of the asset with this logical name, if the source has it.
    fn bytes(&self, name: &str) -> Option<&[u8]>;
}

/// The assets built into the program. This table is the only place that names
/// a built-in asset file.
const BUILT_IN: &[(&str, &[u8])] = &[
    (
        "wanderlands:block/dirt",
        include_bytes!("../assets/textures/blocks/dirt.png"),
    ),
    (
        "wanderlands:block/grass_block",
        include_bytes!("../assets/textures/blocks/grass_block.png"),
    ),
    (
        "wanderlands:block/stone",
        include_bytes!("../assets/textures/blocks/stone.png"),
    ),
    (
        "wanderlands:block/cobblestone",
        include_bytes!("../assets/textures/blocks/cobblestone.png"),
    ),
    (
        "wanderlands:block/coal_ore",
        include_bytes!("../assets/textures/blocks/coal_ore.png"),
    ),
    (
        "wanderlands:block/copper_ore",
        include_bytes!("../assets/textures/blocks/copper_ore.png"),
    ),
    (
        "wanderlands:block/iron_ore",
        include_bytes!("../assets/textures/blocks/iron_ore.png"),
    ),
    (
        "wanderlands:block/gold_ore",
        include_bytes!("../assets/textures/blocks/gold_ore.png"),
    ),
    (
        "wanderlands:block/diamond_ore",
        include_bytes!("../assets/textures/blocks/diamond_ore.png"),
    ),
    (
        "wanderlands:block/oak_log",
        include_bytes!("../assets/textures/blocks/oak_log.png"),
    ),
    (
        "wanderlands:block/birch_log",
        include_bytes!("../assets/textures/blocks/birch_log.png"),
    ),
    (
        "wanderlands:block/beech_log",
        include_bytes!("../assets/textures/blocks/beech_log.png"),
    ),
    (
        "wanderlands:block/pine_log",
        include_bytes!("../assets/textures/blocks/pine_log.png"),
    ),
    (
        "wanderlands:block/oak_planks",
        include_bytes!("../assets/textures/blocks/oak_planks.png"),
    ),
    (
        "wanderlands:block/birch_planks",
        include_bytes!("../assets/textures/blocks/birch_planks.png"),
    ),
    (
        "wanderlands:block/beech_planks",
        include_bytes!("../assets/textures/blocks/beech_planks.png"),
    ),
    (
        "wanderlands:block/pine_planks",
        include_bytes!("../assets/textures/blocks/pine_planks.png"),
    ),
    (
        "wanderlands:block/oak_leaves",
        include_bytes!("../assets/textures/blocks/oak_leaves.png"),
    ),
    (
        "wanderlands:block/birch_leaves",
        include_bytes!("../assets/textures/blocks/birch_leaves.png"),
    ),
    (
        "wanderlands:block/beech_leaves",
        include_bytes!("../assets/textures/blocks/beech_leaves.png"),
    ),
    (
        "wanderlands:block/pine_leaves",
        include_bytes!("../assets/textures/blocks/pine_leaves.png"),
    ),
    (
        "wanderlands:block/furnace",
        include_bytes!("../assets/textures/blocks/furnace.png"),
    ),
    (
        "wanderlands:block/furnace_front",
        include_bytes!("../assets/textures/blocks/furnace_front.png"),
    ),
    (
        "wanderlands:block/furnace_front_lit",
        include_bytes!("../assets/textures/blocks/furnace_front_lit.png"),
    ),
];

/// The fonts built into the program, one per script (`TOOLS.md`, Fonts). Like
/// `BUILT_IN`, this table names the files.
const BUILT_IN_FONTS: &[(&str, &[u8])] = &[(
    "wanderlands:font/latin",
    include_bytes!("../assets/fonts/ark-pixel/ark-pixel-12px-proportional-latin.otf"),
)];

/// The built-in assets, the source the lookup always asks last.
pub struct BuiltIn;

impl AssetSource for BuiltIn {
    fn label(&self) -> &str {
        "built-in"
    }

    fn bytes(&self, name: &str) -> Option<&[u8]> {
        BUILT_IN
            .iter()
            .chain(BUILT_IN_FONTS)
            .find(|(entry, _)| *entry == name)
            .map(|(_, bytes)| *bytes)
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

/// Adds the asset lookup with the built-in assets.
pub struct AssetLookupPlugin;

impl Plugin for AssetLookupPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AssetLookup>();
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
fn decode_texture(bytes: &[u8]) -> Result<Image, TextureError> {
    Image::from_buffer(
        bytes,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::nearest(),
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Width and height of the placeholder texture in pixels. A block face is 16
/// pixels (`game-mechanics/ART-STYLE.md`), but the word does not fit legibly
/// into 16 pixels, so the placeholder is twice that.
const PLACEHOLDER_SIZE: u32 = 32;
/// The text on the placeholder, one line per entry.
const PLACEHOLDER_LINES: [&str; 2] = ["PLACE", "HOLDER"];
/// Empty pixel rows between two lines of text.
const LINE_GAP: usize = 2;
const BACKGROUND: [u8; 4] = [196, 196, 196, 255];
const INK: [u8; 4] = [40, 40, 40, 255];

const GLYPH_WIDTH: usize = 3;
const GLYPH_HEIGHT: usize = 5;
/// The letters of the placeholder text, 3 by 5 pixels, `#` for ink.
const GLYPHS: [(char, [&str; GLYPH_HEIGHT]); 9] = [
    ('A', [".#.", "#.#", "###", "#.#", "#.#"]),
    ('C', [".##", "#..", "#..", "#..", ".##"]),
    ('D', ["##.", "#.#", "#.#", "#.#", "##."]),
    ('E', ["###", "#..", "##.", "#..", "###"]),
    ('H', ["#.#", "#.#", "###", "#.#", "#.#"]),
    ('L', ["#..", "#..", "#..", "#..", "###"]),
    ('O', [".#.", "#.#", "#.#", "#.#", ".#."]),
    ('P', ["###", "#.#", "###", "#..", "#.."]),
    ('R', ["##.", "#.#", "##.", "#.#", "#.#"]),
];

fn glyph(letter: char) -> Option<&'static [&'static str; GLYPH_HEIGHT]> {
    GLYPHS
        .iter()
        .find(|(entry, _)| *entry == letter)
        .map(|(_, rows)| rows)
}

/// Width in pixels of a line of text, one empty column between letters.
fn line_width(line: &str) -> usize {
    let letters = line.chars().count();
    letters * GLYPH_WIDTH + letters.saturating_sub(1)
}

/// Height in pixels of the whole placeholder text.
fn text_height() -> usize {
    let lines = PLACEHOLDER_LINES.len();
    lines * GLYPH_HEIGHT + lines.saturating_sub(1) * LINE_GAP
}

/// The texture shown for a missing asset: a plain face with a border and the
/// word "placeholder" on it, drawn here so it can never be missing itself.
fn placeholder_texture() -> Image {
    let size = PLACEHOLDER_SIZE as usize;
    let mut ink = vec![false; size * size];
    let mut paint = |x: usize, y: usize| {
        if let Some(pixel) = ink.get_mut(y * size + x) {
            *pixel = true;
        }
    };

    for i in 0..size {
        paint(i, 0);
        paint(i, size - 1);
        paint(0, i);
        paint(size - 1, i);
    }

    let mut top = size.saturating_sub(text_height()) / 2;
    for line in PLACEHOLDER_LINES {
        let mut left = size.saturating_sub(line_width(line)) / 2;
        for letter in line.chars() {
            for (dy, row) in glyph(letter).into_iter().flatten().enumerate() {
                for (dx, cell) in row.bytes().enumerate() {
                    if cell == b'#' {
                        paint(left + dx, top + dy);
                    }
                }
            }
            left += GLYPH_WIDTH + 1;
        }
        top += GLYPH_HEIGHT + LINE_GAP;
    }

    let data = ink
        .iter()
        .flat_map(|&inked| if inked { INK } else { BACKGROUND })
        .collect();
    let mut image = Image::new(
        Extent3d {
            width: PLACEHOLDER_SIZE,
            height: PLACEHOLDER_SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::nearest();
    image
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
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

    #[test]
    fn the_placeholder_says_placeholder() {
        // Operator decision on issue #11: the text "placeholder" is on the
        // default texture.
        assert_eq!(PLACEHOLDER_LINES.concat().to_lowercase(), "placeholder");
        for letter in PLACEHOLDER_LINES.concat().chars() {
            assert!(glyph(letter).is_some(), "the letter {letter} can be drawn");
        }
    }

    #[test]
    fn the_placeholder_draws_every_letter_of_its_text() {
        // Every inked pixel inside the border belongs to a letter and every
        // letter pixel is inked: no letter is left out, cut off or overlapped.
        let size = PLACEHOLDER_SIZE as usize;
        let letter_pixels: usize = PLACEHOLDER_LINES
            .concat()
            .chars()
            .filter_map(glyph)
            .flatten()
            .map(|row| row.bytes().filter(|&cell| cell == b'#').count())
            .sum();
        let data = placeholder_texture().data.unwrap_or_default();
        let inked_inside = (1..size - 1)
            .flat_map(|y| (1..size - 1).map(move |x| y * size + x))
            .filter(|&pixel| data.get(pixel * 4..pixel * 4 + 4) == Some(&INK[..]))
            .count();
        assert!(letter_pixels > 0, "the text has letters to draw");
        assert_eq!(inked_inside, letter_pixels);
    }

    #[test]
    fn the_placeholder_text_fits_inside_the_border() {
        let inside = PLACEHOLDER_SIZE as usize - 2;
        for line in PLACEHOLDER_LINES {
            assert!(line_width(line) <= inside, "{line} fits the width");
        }
        assert!(text_height() <= inside, "the text fits the height");
    }

    #[test]
    fn the_placeholder_has_its_stated_size() {
        assert_eq!(
            placeholder_texture().size(),
            UVec2::splat(PLACEHOLDER_SIZE),
            "the pixel data matches the texture size"
        );
        assert_eq!(
            placeholder_texture().data.map(|data| data.len()),
            Some((PLACEHOLDER_SIZE * PLACEHOLDER_SIZE * 4) as usize)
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

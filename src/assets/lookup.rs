//! The asset lookup: its sources, its problem reports and the decoding of
//! textures and fonts.

use std::fmt;

use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType, TextureError},
    prelude::*,
    text::{FontCx, FontSmoothing, get_outlined_glyph_texture},
};
use swash::{FontRef, scale::ScaleContext, tag_from_bytes};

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
    /// No source has a usable texture; the placeholder texture is shown.
    Placeholder { name: String },
    /// No source has a usable font; the engine's built-in font is kept.
    BuiltInFontKept { name: String },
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
            AssetProblem::BuiltInFontKept { name } => write!(
                f,
                "no source has a usable font {name}; keeping the engine's built-in font"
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
        let (image, mut problems) = self.find(name, decode_texture);
        let image = image.unwrap_or_else(|| {
            problems.push(AssetProblem::Placeholder {
                name: name.to_owned(),
            });
            placeholder_texture()
        });
        (image, problems)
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
        let (font, mut problems) = self.find(name, decode_font);
        if font.is_none() {
            problems.push(AssetProblem::BuiltInFontKept {
                name: name.to_owned(),
            });
        }
        (font, problems)
    }

    /// The first asset with this logical name that `decode` accepts, asking
    /// the sources in order, and the broken copies met on the way.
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
        (None, problems)
    }
}

/// The first four bytes of the font files the engine reads: TrueType
/// outlines, CFF outlines (`OTTO`), the old Apple TrueType tag and a font
/// collection (OpenType specification, Font file organization).
const FONT_SIGNATURES: [&[u8; 4]; 4] = [b"\0\x01\0\0", b"OTTO", b"true", b"ttcf"];

/// An OpenType or TrueType font. The engine reads the font only when text is
/// laid out, so this checks the file before it replaces anything: its
/// signature tells a font from other bytes, its table directory tells a
/// whole font from a cut-off one, the engine's font parser tells a font it
/// can register from one whose names or character map are damaged, and
/// drawing sample glyphs the way the engine does tells a font that draws
/// and spaces text from one damaged inside its outline, header or metrics
/// tables.
fn decode_font(bytes: &[u8]) -> Result<Font, &'static str> {
    if !FONT_SIGNATURES
        .iter()
        .any(|signature| bytes.starts_with(&signature[..]))
    {
        return Err("not an OpenType or TrueType font");
    }
    let faces = face_offsets(bytes)
        .filter(|faces| !faces.is_empty() && faces.iter().all(|&face| whole_face(bytes, face)));
    let Some(faces) = faces else {
        return Err(
            "cut off or damaged: a table lies outside the file, or the character map or the glyph outlines are missing",
        );
    };
    let font = Font::from_bytes(bytes.to_vec());
    // The engine drops a face whose name table or character map it cannot
    // read, and text that names no font then has no font at all.
    let registered = FontCx::default()
        .collection
        .register_fonts(font.data.clone(), None);
    if registered.is_empty() {
        return Err("damaged: the engine cannot read its names or its character map");
    }
    if !(0..faces.len()).all(|face| draws_text(bytes, face)) {
        return Err("damaged: the engine cannot draw or space its glyphs");
    }
    Ok(font)
}

/// The pixel size of the sample glyphs `draws_text` draws.
const SAMPLE_SIZE: f32 = 16.0;

/// How many characters `draws_text` samples from a face that maps no
/// printable ASCII character: as many as there are printable ASCII ones.
const SAMPLE_CHARACTERS: usize = 95;

/// Whether the face with this index draws and spaces text: it has a header
/// and horizontal metrics, each sample character it maps has an advance
/// width above zero and is drawn by the engine's own glyph renderer, and at
/// least one of them has ink. The sample is the printable ASCII characters
/// the face maps, or, for a face of another script that maps none of them,
/// the first `SAMPLE_CHARACTERS` characters it maps that are neither control
/// nor white space characters and have an advance width above zero (the
/// combining marks and format characters of many scripts have none by
/// design). A face whose advance widths are all zero has no sample and is
/// damaged.
fn draws_text(bytes: &[u8], index: usize) -> bool {
    let Some(face) = FontRef::from_index(bytes, index) else {
        return false;
    };
    // The advance lookup of swash subtracts one from the number of long
    // metrics, which is at offset 34 of `hhea` and stays zero when `head` or
    // `maxp` is missing, so a face without them must not reach it.
    let metrics = face.metrics(&[]);
    let long_metrics = face
        .table(tag_from_bytes(b"hhea"))
        .and_then(|hhea| read_u16(hhea, 34));
    if metrics.units_per_em == 0
        || metrics.glyph_count == 0
        || long_metrics.is_none_or(|count| count == 0)
    {
        return false;
    }
    let charmap = face.charmap();
    let metrics = face.glyph_metrics(&[]);
    let mut context = ScaleContext::new();
    let mut scaler = context.builder(face).size(SAMPLE_SIZE).build();
    let mut ink = false;
    let ascii: Vec<_> = ('!'..='~')
        .map(|ch| charmap.map(ch))
        .filter(|glyph| *glyph != 0)
        .collect();
    let sample: Vec<_> = if ascii.is_empty() {
        ('\0'..=char::MAX)
            .filter(|ch| !ch.is_control() && !ch.is_whitespace())
            .map(|ch| charmap.map(ch))
            .filter(|glyph| *glyph != 0 && metrics.advance_width(*glyph) > 0.0)
            .take(SAMPLE_CHARACTERS)
            .collect()
    } else {
        ascii
    };
    for glyph in sample {
        if metrics.advance_width(glyph) <= 0.0 {
            return false;
        }
        let Ok((image, ..)) =
            get_outlined_glyph_texture(&mut scaler, glyph, FontSmoothing::AntiAliased)
        else {
            return false;
        };
        ink |= image
            .data
            .as_deref()
            .is_some_and(|rgba| rgba.iter().skip(3).step_by(4).any(|alpha| *alpha != 0));
    }
    ink
}

/// Where the table directory of each face in a font file starts: at the
/// start of a single font, or at the offsets a font collection lists
/// (OpenType specification, Font collections).
fn face_offsets(bytes: &[u8]) -> Option<Vec<usize>> {
    if !bytes.starts_with(b"ttcf") {
        return Some(vec![0]);
    }
    let count = read_u32(bytes, 8)?;
    (0..count)
        .map(|face| {
            let entry = usize::try_from(face)
                .ok()?
                .checked_mul(4)?
                .checked_add(12)?;
            usize::try_from(read_u32(bytes, entry)?).ok()
        })
        .collect()
}

/// Whether every table of the face whose table directory starts at `start`
/// lies inside the file, and the face has what text needs: a character map
/// (`cmap`) and glyph outlines (`glyf`, `CFF ` or `CFF2`) (OpenType
/// specification, Table directory).
fn whole_face(bytes: &[u8], start: usize) -> bool {
    let Some(tables) = start.checked_add(4).and_then(|at| read_u16(bytes, at)) else {
        return false;
    };
    let (mut character_map, mut outlines) = (false, false);
    for table in 0..usize::from(tables) {
        let Some(record) = start.checked_add(12 + table * 16) else {
            return false;
        };
        let (Some(tag), Some(offset), Some(length)) = (
            record.checked_add(4).and_then(|end| bytes.get(record..end)),
            record.checked_add(8).and_then(|at| read_u32(bytes, at)),
            record.checked_add(12).and_then(|at| read_u32(bytes, at)),
        ) else {
            return false;
        };
        if u64::from(offset) + u64::from(length) > bytes.len() as u64 {
            return false;
        }
        match tag {
            b"cmap" => character_map = true,
            b"glyf" | b"CFF " | b"CFF2" => outlines = true,
            _ => {}
        }
    }
    character_map && outlines
}

/// The big-endian `u16` at `at`, if the file is long enough.
fn read_u16(bytes: &[u8], at: usize) -> Option<u16> {
    let field = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes(field.try_into().ok()?))
}

/// The big-endian `u32` at `at`, if the file is long enough.
fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let field = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes(field.try_into().ok()?))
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
            vec![AssetProblem::BuiltInFontKept {
                name: "wanderlands:font/missing".to_owned()
            }]
        );
    }

    #[test]
    fn the_missing_font_warning_names_the_font_and_says_the_built_in_font_is_kept() {
        // Issue #300: the warning names the font and says the built-in font
        // is kept, not that a placeholder is shown.
        let (_, problems) = AssetLookup::default().find_font("wanderlands:font/missing");
        let warnings: Vec<String> = problems.iter().map(ToString::to_string).collect();
        assert!(
            matches!(warnings.as_slice(), [warning]
                if warning.contains("wanderlands:font/missing")
                    && warning.contains("keeping the engine's built-in font")),
            "got {warnings:?}"
        );
        assert!(
            warnings
                .iter()
                .all(|warning| !warning.contains("placeholder")),
            "no placeholder is shown for a font, got {warnings:?}"
        );
    }

    /// The font a lookup finds when a pack in front of the built-in assets
    /// holds `bytes` as the Latin font, and the problems it reports.
    fn font_from_a_pack_holding(bytes: &'static [u8]) -> (Option<Font>, Vec<AssetProblem>) {
        AssetLookup::new(vec![pack("pack", vec![(LATIN, bytes)])]).find_font(LATIN)
    }

    /// Whether a lookup reported exactly one broken copy of the Latin font,
    /// in the test pack.
    fn reported_broken_in_the_pack(problems: &[AssetProblem]) -> bool {
        matches!(problems, [AssetProblem::Broken { name, source, .. }]
            if name == LATIN && source == "pack")
    }

    #[test]
    fn a_cut_off_font_is_reported_and_the_built_in_font_is_used() {
        let whole = built_in(LATIN);
        let cut_off = &whole[..whole.len() / 2];
        let (font, problems) = font_from_a_pack_holding(cut_off);
        assert_eq!(
            font_bytes(&font),
            Some(whole.to_vec()),
            "the player sees the built-in font"
        );
        assert!(reported_broken_in_the_pack(&problems), "got {problems:?}");
    }

    #[test]
    fn a_font_cut_off_inside_its_table_directory_is_reported() {
        let (font, problems) = font_from_a_pack_holding(&built_in(LATIN)[..20]);
        assert_eq!(font_bytes(&font), Some(built_in(LATIN).to_vec()));
        assert!(reported_broken_in_the_pack(&problems), "got {problems:?}");
    }

    #[test]
    fn a_font_without_a_character_map_or_outlines_is_reported() {
        // A CFF font header that lists no tables at all.
        const EMPTY: &[u8] = b"OTTO\0\0\0\0\0\0\0\0";
        let (font, problems) = font_from_a_pack_holding(EMPTY);
        assert_eq!(font_bytes(&font), Some(built_in(LATIN).to_vec()));
        assert!(reported_broken_in_the_pack(&problems), "got {problems:?}");
    }

    /// The built-in Latin font as the one face of a font collection: the
    /// collection header, then the font with its table offsets moved past
    /// the header (OpenType specification, Font collections).
    fn latin_as_a_collection() -> Vec<u8> {
        const HEADER: usize = 16;
        let font = built_in(LATIN);
        let mut collection = b"ttcf\0\x01\0\0\0\0\0\x01".to_vec();
        collection.extend((HEADER as u32).to_be_bytes());
        collection.extend_from_slice(font);
        let tables = usize::from(read_u16(font, 4).unwrap_or_default());
        for table in 0..tables {
            let at = HEADER + 12 + table * 16 + 8;
            let offset = read_u32(&collection, at).unwrap_or_default() + HEADER as u32;
            collection[at..at + 4].copy_from_slice(&offset.to_be_bytes());
        }
        collection
    }

    /// Where the directory record of the table `tag` starts in the built-in
    /// Latin font `font`.
    fn table_record(font: &[u8], tag: &[u8; 4]) -> usize {
        let tables = usize::from(read_u16(font, 4).unwrap_or_default());
        let record = (0..tables)
            .map(|table| 12 + table * 16)
            .find(|record| font.get(*record..*record + 4) == Some(&tag[..]));
        assert!(record.is_some(), "the built-in font has no {tag:?} table");
        record.unwrap_or_default()
    }

    /// The built-in Latin font with `damage` applied to it, given the start of
    /// the directory record of the table `tag` and the end of that table's
    /// data: the table directory stays whole, the damage is inside the tables.
    fn latin_with_damaged_table(
        tag: &[u8; 4],
        damage: impl FnOnce(&mut [u8], usize, usize),
    ) -> &'static [u8] {
        let mut font = built_in(LATIN).to_vec();
        let record = table_record(&font, tag);
        let offset = read_u32(&font, record + 8).unwrap_or_default() as usize;
        let length = read_u32(&font, record + 12).unwrap_or_default() as usize;
        damage(&mut font, record, offset + length);
        font.leak()
    }

    #[test]
    fn a_font_whose_character_map_is_zeroed_is_reported() {
        // The directory is whole and every table lies inside the file, but the
        // engine registers no face from it.
        let damaged = latin_with_damaged_table(b"cmap", |font, record, end| {
            let offset = read_u32(font, record + 8).unwrap_or_default() as usize;
            font[offset..end].fill(0);
        });
        let (font, problems) = font_from_a_pack_holding(damaged);
        assert_eq!(font_bytes(&font), Some(built_in(LATIN).to_vec()));
        assert!(reported_broken_in_the_pack(&problems), "got {problems:?}");
    }

    #[test]
    fn a_font_with_a_missing_or_zeroed_header_metrics_or_outline_table_is_reported() {
        // The directory is whole and the character map and names work, but the
        // engine cannot draw or space the glyphs.
        let mut damaged = Vec::new();
        for tag in [b"head", b"hhea", b"hmtx", b"maxp"] {
            damaged.push(latin_with_damaged_table(tag, |font, record, _| {
                font[record..record + 4].copy_from_slice(b"nxxx");
            }));
        }
        for tag in [b"CFF ", b"head", b"hmtx"] {
            damaged.push(latin_with_damaged_table(tag, |font, record, end| {
                let offset = read_u32(font, record + 8).unwrap_or_default() as usize;
                font[offset..end].fill(0);
            }));
        }
        // The end of the file lost, at full length (an interrupted download).
        damaged.push(latin_with_damaged_table(b"cmap", |font, _, _| {
            let from = font.len() - font.len() / 16;
            font[from..].fill(0);
        }));
        for (case, damaged) in damaged.into_iter().enumerate() {
            let (font, problems) = font_from_a_pack_holding(damaged);
            assert!(
                font_bytes(&font).as_deref() == Some(built_in(LATIN)),
                "damage case {case}: the damaged font replaced the built-in font"
            );
            assert!(
                reported_broken_in_the_pack(&problems),
                "damage case {case}, got {problems:?}"
            );
        }
    }

    #[test]
    fn a_font_without_a_name_table_is_reported() {
        let damaged = latin_with_damaged_table(b"name", |font, record, _| {
            font[record..record + 4].copy_from_slice(b"nxme");
        });
        let (font, problems) = font_from_a_pack_holding(damaged);
        assert_eq!(font_bytes(&font), Some(built_in(LATIN).to_vec()));
        assert!(reported_broken_in_the_pack(&problems), "got {problems:?}");
    }

    #[test]
    fn a_whole_font_collection_is_used() {
        let collection: &'static [u8] = latin_as_a_collection().leak();
        let (font, problems) = font_from_a_pack_holding(collection);
        assert_eq!(problems, Vec::new());
        assert_eq!(font_bytes(&font), Some(collection.to_vec()));
    }

    #[test]
    fn a_cut_off_font_collection_is_reported() {
        let whole = latin_as_a_collection();
        let cut_off: &'static [u8] = whole[..whole.len() / 2].to_vec().leak();
        let (font, problems) = font_from_a_pack_holding(cut_off);
        assert_eq!(font_bytes(&font), Some(built_in(LATIN).to_vec()));
        assert!(reported_broken_in_the_pack(&problems), "got {problems:?}");
    }

    /// The first Greek capital letter, where `latin_letters_as_greek` puts the
    /// glyphs of the Latin capital letters.
    const GREEK_ALPHA: u32 = 0x0391;

    /// The built-in Latin font with its character map replaced by one that
    /// maps the glyphs of the capital letters A to Z from the Greek capital
    /// letters (U+0391 onwards) and nothing else. The engine reads a format
    /// 12 subtable here (it prefers it to the format 4 ones), so the new
    /// table is that one alone, written over the start of the old table.
    fn latin_letters_as_greek(damage: impl FnOnce(&mut [u8])) -> &'static [u8] {
        latin_letters_as_greek_after(&[], damage)
    }

    /// `latin_letters_as_greek` with one more group in the character map for
    /// each `(first character, last character, first glyph)` of `before`,
    /// which must be sorted and lie below U+0391.
    fn latin_letters_as_greek_after(
        before: &[[u32; 3]],
        damage: impl FnOnce(&mut [u8]),
    ) -> &'static [u8] {
        let latin = built_in(LATIN);
        let first_glyph = FontRef::from_index(latin, 0).map(|face| face.charmap().map('A'));
        assert!(
            first_glyph.is_some_and(|glyph| glyph != 0),
            "the built-in font draws the letter A"
        );
        let first_glyph = u32::from(first_glyph.unwrap_or_default());
        const LETTERS: u32 = 26;
        let mut table = Vec::new();
        table.extend(0u16.to_be_bytes()); // cmap version
        table.extend(1u16.to_be_bytes()); // one encoding record
        table.extend(3u16.to_be_bytes()); // Windows
        table.extend(10u16.to_be_bytes()); // Unicode full repertoire
        table.extend(12u32.to_be_bytes()); // the subtable follows the record
        table.extend(12u16.to_be_bytes()); // format 12
        table.extend(0u16.to_be_bytes());
        let groups = before.len() as u32 + 1;
        table.extend((16 + 12 * groups).to_be_bytes()); // subtable length
        table.extend(0u32.to_be_bytes()); // language
        table.extend(groups.to_be_bytes());
        let greek = [GREEK_ALPHA, GREEK_ALPHA + LETTERS - 1, first_glyph];
        for field in before.iter().chain([&greek]).flatten() {
            table.extend(field.to_be_bytes());
        }
        latin_with_damaged_table(b"cmap", |font, record, end| {
            let offset = read_u32(font, record + 8).unwrap_or_default() as usize;
            assert!(
                offset + table.len() <= end,
                "the new table fits the old one"
            );
            font[offset..offset + table.len()].copy_from_slice(&table);
            damage(font);
        })
    }

    #[test]
    fn the_greek_test_font_maps_no_printable_ascii_character() {
        // The premise of the three tests below: the font has a character map and
        // glyphs, but no printable ASCII character is mapped.
        let font = latin_letters_as_greek(|_| {});
        let face = FontRef::from_index(font, 0);
        assert!(face.is_some(), "the engine reads the test font");
        let charmap = face.map(|face| face.charmap());
        assert!(
            charmap.is_some_and(|charmap| ('!'..='~').all(|ch| charmap.map(ch) == 0)
                && charmap.map(char::from_u32(GREEK_ALPHA).unwrap_or_default()) != 0),
            "no ASCII character is mapped, the Greek alpha is"
        );
    }

    #[test]
    fn an_undamaged_font_of_another_script_is_accepted() {
        // Issue #376 and AGENTS.md (Asset lookup): a font that covers only
        // another script is judged by the characters it covers and is used.
        let greek = latin_letters_as_greek(|_| {});
        let (font, problems) = font_from_a_pack_holding(greek);
        assert_eq!(problems, Vec::new(), "no warning calls the font damaged");
        assert_eq!(font_bytes(&font), Some(greek.to_vec()));
    }

    #[test]
    fn a_font_of_another_script_with_zero_advance_marks_before_its_letters_is_accepted() {
        // Combining marks have no advance width by design and come before the
        // letters in code point order (U+0300 before the Greek letters, the
        // Hebrew points before the Hebrew letters). The test font maps U+0300
        // to the zero-advance glyph the built-in font has for U+3099.
        let mark = FontRef::from_index(built_in(LATIN), 0).map(|face| {
            let glyph = face.charmap().map('\u{3099}');
            (glyph, face.glyph_metrics(&[]).advance_width(glyph))
        });
        assert!(
            matches!(mark, Some((glyph, advance)) if glyph != 0 && advance == 0.0),
            "the built-in font has a zero-advance glyph for U+3099, got {mark:?}"
        );
        let mark = u32::from(mark.map_or(0, |(glyph, _)| glyph));
        let font = latin_letters_as_greek_after(&[[0x0300, 0x0300, mark]], |_| {});
        let (accepted, problems) = font_from_a_pack_holding(font);
        assert_eq!(problems, Vec::new(), "no warning calls the font damaged");
        assert_eq!(font_bytes(&accepted), Some(font.to_vec()));
    }

    #[test]
    fn a_font_of_another_script_with_damaged_outlines_is_reported() {
        // Issue #376: the characters of a font that cannot be drawn are still
        // reported, whatever script the font covers.
        let damaged = latin_letters_as_greek(|font| {
            let record = table_record(font, b"CFF ");
            let offset = read_u32(font, record + 8).unwrap_or_default() as usize;
            let length = read_u32(font, record + 12).unwrap_or_default() as usize;
            font[offset..offset + length].fill(0);
        });
        let (font, problems) = font_from_a_pack_holding(damaged);
        assert_eq!(font_bytes(&font), Some(built_in(LATIN).to_vec()));
        assert!(reported_broken_in_the_pack(&problems), "got {problems:?}");
    }

    #[test]
    fn a_font_of_another_script_with_zero_advances_is_reported() {
        // Issue #376: the characters of a font that cannot be spaced are still
        // reported, whatever script the font covers.
        let damaged = latin_letters_as_greek(|font| {
            let record = table_record(font, b"hmtx");
            let offset = read_u32(font, record + 8).unwrap_or_default() as usize;
            let length = read_u32(font, record + 12).unwrap_or_default() as usize;
            font[offset..offset + length].fill(0);
        });
        let (font, problems) = font_from_a_pack_holding(damaged);
        assert_eq!(font_bytes(&font), Some(built_in(LATIN).to_vec()));
        assert!(reported_broken_in_the_pack(&problems), "got {problems:?}");
    }
}

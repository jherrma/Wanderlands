//! The asset lookup: its sources, its problem reports and the decoding of
//! fonts; `texture`, `sound`, `music` and `model` decode the others.

use std::fmt;

use bevy::{
    audio::AudioSource,
    image::ImageSampler,
    prelude::*,
    text::{FontCx, FontSmoothing, get_outlined_glyph_texture},
};
use swash::{FontRef, scale::ScaleContext, tag_from_bytes};

use super::built_in::BuiltIn;
use super::model::{Model, decode_model};
use super::music::{MusicTrack, decode_music};
use super::placeholder::placeholder_texture;
use super::sound::decode_sound;
use super::texture::decode_texture;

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
    /// No source has a usable model; a box stands in for it.
    BoxShown { name: String },
    /// No source has a usable sound; nothing is heard where it would play.
    Silent { name: String },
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
            AssetProblem::BoxShown { name } => write!(
                f,
                "no source has a usable model {name}; showing a box in its place"
            ),
            AssetProblem::Silent { name } => {
                write!(f, "no source has a usable sound {name}; it stays silent")
            }
        }
    }
}

/// The pixels along the edge of a block's face (`game-mechanics/ART-STYLE.md`).
const FACE_SIZE: u32 = 16;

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

    /// The icon with this logical name, or the placeholder, as
    /// [`Self::texture`] finds it. An icon drawn finer than a block's face
    /// is smoothed when the screen shows it smaller or larger; a picture as
    /// coarse as a block's face, such as one of a pack, keeps sharp pixels.
    pub fn icon(&self, name: &str) -> Image {
        let mut image = self.texture(name);
        if image.width() > FACE_SIZE {
            image.sampler = ImageSampler::linear();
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

    /// The sound with this logical name, or `None` when no source has a
    /// usable one, in which case nothing is heard where it would play. Every
    /// problem met on the way is logged as a warning that names the asset.
    pub fn sound(&self, name: &str) -> Option<AudioSource> {
        let (sound, problems) = self.find_sound(name);
        for problem in &problems {
            warn!("{problem}");
        }
        sound
    }

    /// The sound with this logical name, if a source has a usable one, and
    /// the problems met on the way.
    fn find_sound(&self, name: &str) -> (Option<AudioSource>, Vec<AssetProblem>) {
        let (sound, mut problems) = self.find(name, decode_sound);
        if sound.is_none() {
            problems.push(AssetProblem::Silent {
                name: name.to_owned(),
            });
        }
        (sound, problems)
    }

    /// The logical name of the main menu theme.
    pub const MENU_THEME: &'static str = BuiltIn::MENU_THEME;

    /// The logical names of the game's tracks for play in the world.
    pub fn world_music(&self) -> Vec<&'static str> {
        BuiltIn::world_music().collect()
    }

    /// The music track with this logical name, or `None` when no source has a
    /// usable one, in which case it is passed over. Every problem met on the
    /// way is logged as a warning that names the asset.
    pub fn music(&self, name: &str) -> Option<MusicTrack> {
        let (track, mut problems) = self.find(name, decode_music);
        if track.is_none() {
            problems.push(AssetProblem::Silent {
                name: name.to_owned(),
            });
        }
        for problem in &problems {
            warn!("{problem}");
        }
        track
    }

    /// The model with this logical name, or `None` when no source has a
    /// usable one, in which case a box is shown in its place. Every problem
    /// met on the way is logged as a warning that names the asset.
    pub fn model(&self, name: &str) -> Option<Model> {
        let (model, problems) = self.find_model(name);
        for problem in &problems {
            warn!("{problem}");
        }
        model
    }

    /// The model with this logical name, if a source has a usable one, and
    /// the problems met on the way.
    fn find_model(&self, name: &str) -> (Option<Model>, Vec<AssetProblem>) {
        let (model, mut problems) = self.find(name, decode_model);
        if model.is_none() {
            problems.push(AssetProblem::BoxShown {
                name: name.to_owned(),
            });
        }
        (model, problems)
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
/// and spaces text from one damaged inside its outline or picture, header or
/// metrics tables.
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
            "cut off or damaged: a table lies outside the file, or the character map or the glyph images are missing",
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
/// (`cmap`) and glyph images, either outlines (`glyf`, `CFF ` or `CFF2`) or
/// colour pictures the engine draws (`sbix`, or `CBDT` with its locations in
/// `CBLC`) (OpenType specification, Table directory).
fn whole_face(bytes: &[u8], start: usize) -> bool {
    let Some(tables) = start.checked_add(4).and_then(|at| read_u16(bytes, at)) else {
        return false;
    };
    let (mut character_map, mut glyph_images) = (false, false);
    let (mut colour_bitmaps, mut colour_bitmap_locations) = (false, false);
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
            b"glyf" | b"CFF " | b"CFF2" | b"sbix" => glyph_images = true,
            b"CBDT" => colour_bitmaps = true,
            b"CBLC" => colour_bitmap_locations = true,
            _ => {}
        }
    }
    character_map && (glyph_images || (colour_bitmaps && colour_bitmap_locations))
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

#[cfg(test)]
mod tests {
    use super::super::built_in::{
        BUILT_IN, BUILT_IN_FONTS, BUILT_IN_ICONS, BUILT_IN_MODELS, BUILT_IN_MUSIC, BUILT_IN_SOUNDS,
        PIXEL_FONT,
    };
    use super::*;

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
            .chain(BUILT_IN_SOUNDS)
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
    fn every_built_in_icon_has_two_pixels_for_each_unit_on_screen() {
        // game-mechanics/INTERFACE.md, Interface: icons: item pictures and
        // equipment outlines 32 across, status and warning icons 16 across. Twice
        // as many pixels keep them sharp when the interface is drawn larger.
        // Interface: screens, Keys and buttons: a binding's picture is 18 across.
        for (name, bytes) in BUILT_IN_ICONS {
            let large = name.contains(":item/") || name.contains(":ui/equipment_");
            let across = match name {
                _ if large => 32,
                _ if name.contains(":ui/control_") => 18,
                _ => 16,
            };
            let size = decode_texture(bytes).map(|image| image.size());
            assert!(
                matches!(size, Ok(size) if size == UVec2::splat(2 * across)),
                "{name} is {across} across on screen, got {size:?}"
            );
        }
    }

    #[test]
    fn no_two_items_show_the_same_icon() {
        // specification/INTERFACE.md, Item list: the grid shows icons without
        // names, so an icon alone tells the item.
        let mut seen = std::collections::HashMap::new();
        for (name, bytes) in BUILT_IN_ICONS {
            if name.contains(":item/") {
                let other = seen.insert(bytes, name);
                assert_eq!(other, None, "{name} looks like it");
            }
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

    /// The pixel font as the one face of a font collection: the
    /// collection header, then the font with its table offsets moved past
    /// the header (OpenType specification, Font collections).
    fn latin_as_a_collection() -> Vec<u8> {
        const HEADER: usize = 16;
        let font = PIXEL_FONT;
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

    /// Where the directory record of the table `tag` starts in the pixel font
    /// `font`.
    fn table_record(font: &[u8], tag: &[u8; 4]) -> usize {
        let tables = usize::from(read_u16(font, 4).unwrap_or_default());
        let record = (0..tables)
            .map(|table| 12 + table * 16)
            .find(|record| font.get(*record..*record + 4) == Some(&tag[..]));
        assert!(record.is_some(), "the pixel font has no {tag:?} table");
        record.unwrap_or_default()
    }

    /// The pixel font with `damage` applied to it, given the start of
    /// the directory record of the table `tag` and the end of that table's
    /// data: the table directory stays whole, the damage is inside the tables.
    fn latin_with_damaged_table(
        tag: &[u8; 4],
        damage: impl FnOnce(&mut [u8], usize, usize),
    ) -> &'static [u8] {
        let mut font = PIXEL_FONT.to_vec();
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

    /// The pixel font with its character map replaced by one that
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
        let latin = PIXEL_FONT;
        let first_glyph = FontRef::from_index(latin, 0).map(|face| face.charmap().map('A'));
        assert!(
            first_glyph.is_some_and(|glyph| glyph != 0),
            "the pixel font draws the letter A"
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
        // to the zero-advance glyph the pixel font has for U+3099.
        let mark = FontRef::from_index(PIXEL_FONT, 0).map(|face| {
            let glyph = face.charmap().map('\u{3099}');
            (glyph, face.glyph_metrics(&[]).advance_width(glyph))
        });
        assert!(
            matches!(mark, Some((glyph, advance)) if glyph != 0 && advance == 0.0),
            "the pixel font has a zero-advance glyph for U+3099, got {mark:?}"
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

    /// `words` as big-endian bytes, the byte order of every OpenType field.
    fn big_endian(words: &[u16]) -> Vec<u8> {
        words.iter().flat_map(|word| word.to_be_bytes()).collect()
    }

    /// A PNG picture of `size` by `size` opaque red pixels, stored without
    /// compression (PNG specification: chunks with a CRC-32 over their type
    /// and data, the image data a zlib stream, RFC 1950, of one stored
    /// deflate block, RFC 1951).
    fn opaque_picture(size: u16) -> Vec<u8> {
        // Each row starts with filter type 0 (none), then RGBA pixels.
        let row: Vec<u8> = std::iter::once(0)
            .chain((0..size).flat_map(|_| [200, 40, 40, 255]))
            .collect();
        let pixels = row.repeat(usize::from(size));
        let length = u16::try_from(pixels.len()).unwrap_or_default();
        let (low, high) = pixels.iter().fold((1u32, 0u32), |(low, high), byte| {
            let low = (low + u32::from(*byte)) % 65521;
            (low, (high + low) % 65521)
        });
        let mut zlib = vec![0x78, 0x01, 0x01];
        zlib.extend(length.to_le_bytes());
        zlib.extend((!length).to_le_bytes());
        zlib.extend(&pixels);
        zlib.extend(((high << 16) | low).to_be_bytes());
        // Width and height, then 8 bits per channel, colour type 6 (RGBA),
        // and compression, filter and interlace method 0.
        let mut header = big_endian(&[0, size, 0, size]);
        header.extend([8, 6, 0, 0, 0]);
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        for (kind, data) in [(b"IHDR", header), (b"IDAT", zlib), (b"IEND", Vec::new())] {
            png.extend(u32::try_from(data.len()).unwrap_or_default().to_be_bytes());
            let start = png.len();
            png.extend(kind);
            png.extend(data);
            let crc = crc32fast::hash(&png[start..]);
            png.extend(crc.to_be_bytes());
        }
        png
    }

    /// The size of the em of a picture font, in font units and in the pixels
    /// its pictures are drawn for.
    const UNITS_PER_EM: u16 = 16;

    /// The glyphs of a picture font: the missing-character glyph, then one
    /// for each of '!' to '~'.
    const GLYPHS: u16 = 1 + (0x7E - 0x21 + 1);

    /// A TrueType font whose letters are only colour pictures in one strike
    /// of PNG pictures (`sbix`), with a picture for every glyph but the
    /// missing-character glyph (OpenType specification, sbix). The pictures
    /// table sorts after the others, so it is stored last and the file ends
    /// where it ends.
    fn picture_font() -> Vec<u8> {
        // One strike at the size of the em, its glyph data offsets counted
        // from the strike's start; glyph 0 has no picture.
        let picture = opaque_picture(4);
        let first = 4 + 4 * (usize::from(GLYPHS) + 1);
        let record = 8 + picture.len();
        let mut sbix = big_endian(&[1, 1, 0, 1, 0, 12, UNITS_PER_EM, 72]);
        for glyph in 0..=GLYPHS {
            let offset = first + record * usize::from(glyph.saturating_sub(1));
            sbix.extend(u32::try_from(offset).unwrap_or_default().to_be_bytes());
        }
        for _ in 1..GLYPHS {
            sbix.extend(big_endian(&[0, 0]));
            sbix.extend(b"png ");
            sbix.extend(&picture);
        }
        font_with_pictures(vec![(b"sbix", sbix)])
    }

    /// A TrueType font with the `pictures` tables as its only glyph images,
    /// built from the OpenType specification with no more than a font needs
    /// besides: a character map (`cmap`) that maps each printable ASCII
    /// character to a glyph of its own, the header (`head`), horizontal
    /// header and metrics (`hhea`, `hmtx`), the glyph count (`maxp`) and a
    /// family name (`name`). It has no outline table. The tables are stored
    /// in the order of their tags. The checksums are left zero, as the
    /// engine does not check them.
    fn font_with_pictures(pictures: Vec<(&[u8; 4], Vec<u8>)>) -> Vec<u8> {
        // Format 4: one segment that maps '!' to '~' onto glyphs 1 onwards,
        // then the closing segment at 0xFFFF.
        let mut cmap = big_endian(&[0, 1, 3, 1, 0, 12]);
        cmap.extend(big_endian(&[
            4,
            32,
            0,
            4,
            4,
            1,
            0,
            0x7E,
            0xFFFF,
            0,
            0x21,
            0xFFFF,
            1u16.wrapping_sub(0x21),
            1,
            0,
            0,
        ]));
        let mut head = big_endian(&[1, 0, 1, 0, 0, 0, 0x5F0F, 0x3CF5, 0, UNITS_PER_EM]);
        head.extend([0; 16]);
        head.extend(big_endian(&[
            0,
            0,
            UNITS_PER_EM,
            UNITS_PER_EM,
            0,
            8,
            2,
            0,
            0,
        ]));
        // One long horizontal metric, so every glyph advances a whole em.
        let hhea = big_endian(&[
            1,
            0,
            UNITS_PER_EM,
            0,
            0,
            UNITS_PER_EM,
            0,
            0,
            UNITS_PER_EM,
            1,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            1,
        ]);
        let mut hmtx = big_endian(&[UNITS_PER_EM, 0]);
        hmtx.resize(hmtx.len() + 2 * usize::from(GLYPHS - 1), 0);
        let maxp = big_endian(&[0, 0x5000, GLYPHS]);
        let family: Vec<u8> = "Picture Test"
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect();
        let family_length = u16::try_from(family.len()).unwrap_or_default();
        let mut name = big_endian(&[0, 1, 18, 3, 1, 0x0409, 1, family_length, 0]);
        name.extend(family);
        let mut tables = vec![
            (b"cmap", cmap),
            (b"head", head),
            (b"hhea", hhea),
            (b"hmtx", hmtx),
            (b"maxp", maxp),
            (b"name", name),
        ];
        tables.extend(pictures);
        tables.sort_by_key(|(tag, _)| **tag);
        // The table count, then the search fields derived from the largest
        // power of two not above it.
        let count = u16::try_from(tables.len()).unwrap_or_default();
        let power = count.checked_ilog2().unwrap_or_default();
        let search_range = 16 << power;
        let entry_selector = u16::try_from(power).unwrap_or_default();
        let range_shift = 16 * count - search_range;
        let directory = 12 + 16 * tables.len();
        let mut font = big_endian(&[1, 0, count, search_range, entry_selector, range_shift]);
        let mut data = Vec::new();
        for (tag, table) in tables {
            data.resize(data.len().next_multiple_of(4), 0);
            font.extend(tag);
            font.extend([0; 4]);
            font.extend(
                u32::try_from(directory + data.len())
                    .unwrap_or_default()
                    .to_be_bytes(),
            );
            font.extend(u32::try_from(table.len()).unwrap_or_default().to_be_bytes());
            data.extend(table);
        }
        font.extend(data);
        font
    }

    #[test]
    fn a_font_of_colour_pictures_only_is_used_and_not_reported() {
        // Issue #375: an undamaged font whose letters are only coloured
        // pictures, offered by an asset pack, is used and no warning calls
        // it damaged.
        let pictures: &'static [u8] = picture_font().leak();
        let (font, problems) = font_from_a_pack_holding(pictures);
        assert_eq!(problems, Vec::new(), "no warning calls the font damaged");
        assert!(
            font_bytes(&font).as_deref() == Some(pictures),
            "the pack's font is used, not the built-in one"
        );
    }

    #[test]
    fn a_cut_off_font_of_colour_pictures_is_reported() {
        // Issue #375: a font that is really damaged is still reported and
        // passed over. The last two bytes of the file are lost, so the
        // pictures table, stored last, ends outside the file.
        let whole = picture_font();
        let cut_off: &'static [u8] = whole[..whole.len() - 2].to_vec().leak();
        let (font, problems) = font_from_a_pack_holding(cut_off);
        assert_eq!(
            font_bytes(&font),
            Some(built_in(LATIN).to_vec()),
            "the next source's font is used"
        );
        assert!(reported_broken_in_the_pack(&problems), "got {problems:?}");
    }

    const STONE_STEP: &str = "wanderlands:sound/block/stone_step_1";
    const PLANKS_STEP: &str = "wanderlands:sound/block/planks_step_1";
    const NOT_A_SOUND: &[u8] = b"these bytes are not a sound";

    fn sound_bytes(sound: &Option<AudioSource>) -> Option<Vec<u8>> {
        sound.as_ref().map(|sound| sound.bytes.to_vec())
    }

    #[test]
    fn every_built_in_sound_is_usable() {
        let lookup = AssetLookup::default();
        for (name, _) in BUILT_IN_SOUNDS {
            let (sound, problems) = lookup.find_sound(name);
            assert!(sound.is_some(), "{name}: {problems:?}");
        }
    }

    /// How long an Ogg Vorbis file plays, in seconds: the position its last
    /// page ends at, by the sample rate in its first packet.
    fn ogg_vorbis_seconds(bytes: &[u8]) -> Option<u64> {
        let (header, rate) = (bytes.get(28..35)?, bytes.get(40..44)?);
        if !bytes.starts_with(b"OggS") || header != b"\x01vorbis" {
            return None;
        }
        let last = bytes.windows(4).rposition(|at| at == b"OggS")?;
        let end = u64::from_le_bytes(bytes.get(last + 6..last + 14)?.try_into().ok()?);
        end.checked_div(u32::from_le_bytes(rate.try_into().ok()?).into())
    }

    /// `game-mechanics/SOUND.md`, Music: nine tracks for the world besides the
    /// main menu theme, each two to three minutes long.
    #[test]
    fn the_soundtrack_is_a_menu_theme_and_nine_tracks_of_two_to_three_minutes() {
        let is_menu = |(name, _): &&(&str, _)| *name == "wanderlands:music/menu";
        let menu = BUILT_IN_MUSIC.iter().filter(is_menu).count();
        assert_eq!((menu, BUILT_IN_MUSIC.len() - menu), (1, 9));
        for (name, bytes) in BUILT_IN_MUSIC {
            let seconds = ogg_vorbis_seconds(bytes);
            assert!(
                seconds.is_some_and(|seconds| (120..180).contains(&seconds)),
                "{name} is Ogg Vorbis of two to three minutes, got {seconds:?} seconds"
            );
        }
    }

    #[test]
    fn a_pack_replaces_a_built_in_sound() {
        let lookup = AssetLookup::new(vec![pack(
            "pack",
            vec![(STONE_STEP, built_in(PLANKS_STEP))],
        )]);
        assert_eq!(
            sound_bytes(&lookup.sound(STONE_STEP)),
            sound_bytes(&AssetLookup::default().sound(PLANKS_STEP))
        );
    }

    #[test]
    fn a_broken_sound_falls_back_to_the_built_in_one_and_is_reported() {
        let lookup = AssetLookup::new(vec![pack("pack", vec![(STONE_STEP, NOT_A_SOUND)])]);
        let (sound, problems) = lookup.find_sound(STONE_STEP);
        assert_eq!(
            sound_bytes(&sound),
            sound_bytes(&AssetLookup::default().sound(STONE_STEP))
        );
        assert!(
            matches!(&problems[..], [AssetProblem::Broken { name, source, .. }]
                if name == STONE_STEP && source == "pack"),
            "got {problems:?}"
        );
    }

    #[test]
    fn a_missing_sound_stays_silent_and_is_reported_by_name() {
        let lookup = AssetLookup::new(vec![pack("pack", vec![("test:sound/x", NOT_A_SOUND)])]);
        let (sound, problems) = lookup.find_sound("test:sound/x");
        assert!(sound.is_none());
        assert_eq!(
            problems.last(),
            Some(&AssetProblem::Silent {
                name: "test:sound/x".to_owned()
            })
        );
    }

    #[test]
    fn every_built_in_model_is_usable() {
        let lookup = AssetLookup::default();
        for (name, _) in BUILT_IN_MODELS {
            let (model, problems) = lookup.find_model(name);
            assert!(model.is_some(), "{name}: {problems:?}");
        }
    }

    #[test]
    fn a_missing_model_is_reported_by_name() {
        let (model, problems) = AssetLookup::default().find_model("test:model/creature/x");
        assert!(model.is_none());
        assert_eq!(
            problems,
            [AssetProblem::BoxShown {
                name: "test:model/creature/x".to_owned()
            }]
        );
    }
}

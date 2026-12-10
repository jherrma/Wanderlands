//! The placeholder texture, shown for a texture that no source has.

use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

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
pub(super) fn placeholder_texture() -> Image {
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
}

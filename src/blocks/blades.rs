//! Which parts of a plant's picture show the plant: its blades. The rest of the
//! picture is clear (`game-mechanics/BLOCKS.md`, Blocks: plants). The line of
//! pointing meets a plant at its blades, and the block highlight goes around
//! them (`specification/CONTROLS.md`, Block highlight and crosshair).
//!
//! The pictures come from the asset lookup, so both fit the plants of an asset
//! pack too. The rules also run where there is none, as on a server; there a
//! plant counts as drawn on the whole of its faces.

use std::cell::RefCell;
use std::sync::Arc;

use bevy::ecs::system::SystemParam;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::assets::lookup::AssetLookup;

/// How opaque a pixel of a plant's picture must be to be drawn, as the
/// plant's material has it.
const DRAWN_ALPHA: f32 = 0.5;
/// The most cells along a side of the picture that are told apart. A
/// finer picture, as an asset pack may have, is followed this finely: the
/// outline around them is made anew for every frame.
const MOST_CELLS: u32 = 64;
/// Which cells of a plant's picture show the plant.
#[derive(Debug, PartialEq)]
pub struct Blades {
    /// How many cells the picture has across and down.
    size: IVec2,
    /// Whether each cell is drawn, row by row from the top left.
    drawn: Vec<bool>,
}

impl Blades {
    /// A picture `size` cells large, of which those `drawn` show the plant, row
    /// by row from the top left.
    #[cfg(test)]
    pub fn new(size: IVec2, drawn: Vec<bool>) -> Self {
        Self { size, drawn }
    }

    /// How many cells the picture has across and down.
    pub fn size(&self) -> IVec2 {
        self.size
    }

    /// The blades of `picture`. A pixel whose colour cannot be read counts
    /// as drawn.
    pub fn of(picture: &Image) -> Self {
        let pixels = picture.size();
        let size = pixels.min(UVec2::splat(MOST_CELLS));
        let drawn = (0..size.y)
            .flat_map(|row| (0..size.x).map(move |column| UVec2::new(column, row)))
            .map(|cell| {
                // The pixel in the middle of the cell.
                let pixel = (cell * 2 + 1) * pixels / (size * 2);
                picture
                    .get_color_at(pixel.x, pixel.y)
                    .map_or(true, |colour| colour.alpha() >= DRAWN_ALPHA)
            })
            .collect();
        Self {
            size: size.as_ivec2(),
            drawn,
        }
    }

    /// A picture that shows the plant everywhere.
    pub fn whole() -> Self {
        Self {
            size: IVec2::ONE,
            drawn: vec![true],
        }
    }

    pub fn drawn(&self, column: i32, row: i32) -> bool {
        (0..self.size.x).contains(&column)
            && (0..self.size.y).contains(&row)
            && self.drawn[(row * self.size.x + column) as usize]
    }

    /// Whether the picture shows the plant at `at`, from (0, 0) at its upper
    /// left to (1, 1) at its lower right.
    pub fn drawn_at(&self, at: Vec2) -> bool {
        let cell = (at * self.size.as_vec2()).floor().as_ivec2();
        self.drawn(cell.x, cell.y)
    }
}

/// The blades on the pictures of the plants, each worked out the first time it
/// is asked for.
#[derive(SystemParam)]
pub struct PlantPictures<'w, 's> {
    lookup: Option<Res<'w, AssetLookup>>,
    known: Local<'s, RefCell<HashMap<String, Arc<Blades>>>>,
}

impl PlantPictures<'_, '_> {
    /// The blades on the picture with the logical name `name`.
    pub fn blades(&self, name: &str) -> Arc<Blades> {
        let Some(lookup) = &self.lookup else {
            return Arc::new(Blades::whole());
        };
        let mut known = self.known.borrow_mut();
        if lookup.is_changed() {
            known.clear();
        }
        if let Some(blades) = known.get(name) {
            return blades.clone();
        }
        let blades = Arc::new(Blades::of(&lookup.texture(name)));
        known.insert(name.to_owned(), blades.clone());
        blades
    }
}

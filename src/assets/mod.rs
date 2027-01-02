//! The one asset lookup (`AGENTS.md` rule 48): every asset is found by its
//! logical name, never by a file path.
//!
//! A logical name is `namespace:kind/name`, for example
//! `wanderlands:block/grass_block`: the namespace of whatever defines the asset
//! (`wanderlands` for the base game), then what the asset is. The lookup asks
//! its sources in priority order and takes the first usable asset. The
//! built-in assets are always asked last. They are compiled into the program,
//! so every target has them without loading files. Asset
//! packs become further sources in front of them.
//!
//! A texture that no source has, or that is broken in every source that has
//! it, is shown with the placeholder texture; for such a font the engine's
//! built-in font is kept, such a sound stays silent, such a music track is
//! passed over, and a box stands in for such a model. Every problem is reported by the
//! asset's name (`proposals/PACKS.md`, Broken asset packs), and none of them
//! crashes the game.

pub mod built_in;
pub mod lookup;
pub mod model;
pub mod music;
pub mod placeholder;
pub mod sound;
pub mod texture;

use bevy::prelude::*;

use lookup::AssetLookup;

/// Adds the asset lookup with the built-in assets.
pub struct AssetLookupPlugin;

impl Plugin for AssetLookupPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AssetLookup>();
    }
}

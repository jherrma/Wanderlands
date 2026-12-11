//! Saving: the `.wlworld` save file, its metadata and chunks, the save
//! versions and the recovery of damaged saves (`specification/WORLD.md`,
//! Saves; `game-mechanics/SAVING.md`).
//!
//! This area writes a world to a stream of bytes and reads it back. Where
//! the file lives is decided by its caller.

pub mod chunk;
pub mod compress;
pub mod file;
pub mod made_world;
pub mod metadata;
pub mod tar;
pub mod version;

pub use chunk::{ChunkSave, GroundItem, LocalPlace, PlacedFurnace, SpreadingFluid};
pub use file::{Damage, LoadedChunk, OpenError, OpenedWorld, SaveError, open_world, write_world};
pub use metadata::{Metadata, WorldSettings};
pub use version::{Feature, FormatNotice, SAVE_FORMAT, Version, game_version};

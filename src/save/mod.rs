//! Saving: the `.wlworld` save file, its metadata and chunks, the save
//! versions and the recovery of damaged saves (`specification/WORLD.md`,
//! Saves; `game-mechanics/SAVING.md`).
//!
//! This area writes a world to a stream of bytes and reads it back, and
//! saves the world the player is in to its file in the data folder
//! ([`open_world`]).

pub mod chunk;
pub mod compress;
pub mod creatures;
pub mod file;
pub mod last_played;
pub mod load;
pub mod made_world;
pub mod manage;
pub mod metadata;
pub mod open_world;
pub mod packs;
pub mod players;
mod stack;
pub mod tar;
pub mod version;

pub use chunk::{ChunkSave, GroundItem, LocalPlace, PlacedChest, PlacedFurnace, SpreadingFluid};
pub use file::{
    Damage, LoadedChunk, OpenError, OpenedWorld, RenameError, SaveError, open_world, rename_world,
    write_world,
};
pub use last_played::{LastPlayed, last_played};
pub use load::{ChunkStore, LoadError, OpeningWorld, open_saved_world};
pub use manage::{
    DeleteWorldError, MAX_WORLD_NAME_CHARS, RenameWorldError, WorldNameError, checked_world_name,
    delete_saved_world, fits_world_name, last_saved, rename_saved_world,
};
pub use metadata::{Metadata, PlayerPlace, WorldSettings};
pub use open_world::{OpenWorld, SaveJob, SavePlugin, SaveWorldError, Saved, WorldSaver};
pub use packs::{UsedPack, WorldPacks};
pub use players::{Rest, SavedAs, SavedPlayer, SavedPlayers};
pub use version::{FormatNotice, SAVE_FORMAT, Version, game_version};

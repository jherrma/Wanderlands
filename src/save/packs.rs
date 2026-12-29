//! The feature packs a world remembers (`specification/PACKS.md`, Worlds).

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// A feature pack as the world was last saved with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsedPack {
    pub id: String,
    pub version: String,
}

/// The feature packs of the open world, also those that are missing now. A save made
/// before worlds remembered them has no such list.
#[derive(Resource, Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WorldPacks(pub Vec<UsedPack>);

impl WorldPacks {
    pub fn lists(&self, id: &str) -> bool {
        self.0.iter().any(|pack| pack.id == id)
    }
}

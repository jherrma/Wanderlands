//! The block registry: the block kinds the world can hold, each under one id.

use std::collections::HashMap;
use std::fmt;

use crate::blocks::kinds::air::AIR_ID;
use crate::blocks::kinds::stone::STONE_ID;
use crate::ids::is_valid_id;

/// A block kind known to a registry. Only the registry that made it can name
/// its id; saves and messages store the id, never this number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockKind(u16);

impl BlockKind {
    /// Whether this kind is one of `kinds`, as
    /// [`BlockRegistry::kinds_where`] gives them.
    pub fn is_in(self, kinds: &[bool]) -> bool {
        kinds.get(usize::from(self.0)).copied().unwrap_or(false)
    }
}

/// Air is always the first kind of every registry.
pub const AIR: BlockKind = BlockKind(0);

/// Why a block kind could not be added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    /// The id is already taken by another kind.
    Duplicate(String),
    /// The id breaks the id rules (`game-mechanics/BLOCKS.md`, Ids).
    InvalidId(String),
    /// No more kinds fit.
    Full,
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegistryError::Duplicate(id) => write!(f, "block kind {id} is already defined"),
            RegistryError::InvalidId(id) => write!(f, "{id:?} is not a valid block id"),
            RegistryError::Full => write!(f, "no more block kinds can be added"),
        }
    }
}

/// The block kinds the world can hold, each under exactly one id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockRegistry {
    ids: Vec<String>,
    by_id: HashMap<String, BlockKind>,
}

impl BlockRegistry {
    /// A registry that holds only air.
    pub fn new() -> Self {
        let mut registry = BlockRegistry {
            ids: Vec::new(),
            by_id: HashMap::new(),
        };
        registry.ids.push(AIR_ID.to_owned());
        registry.by_id.insert(AIR_ID.to_owned(), AIR);
        registry
    }

    /// The two kinds of the first world: air and stone (`WORK.md`, BLK).
    pub fn bootstrap() -> Self {
        let mut registry = Self::new();
        // Stone is a valid, new id, so adding it cannot fail; if it ever did,
        // the registry still holds air and the world stays usable.
        let _ = registry.register(STONE_ID);
        registry
    }

    /// Adds a block kind under `id`. An id can be added only once.
    pub fn register(&mut self, id: &str) -> Result<BlockKind, RegistryError> {
        if !is_valid_id(id) {
            return Err(RegistryError::InvalidId(id.to_owned()));
        }
        if self.by_id.contains_key(id) {
            return Err(RegistryError::Duplicate(id.to_owned()));
        }
        let index = u16::try_from(self.ids.len()).map_err(|_| RegistryError::Full)?;
        let kind = BlockKind(index);
        self.ids.push(id.to_owned());
        self.by_id.insert(id.to_owned(), kind);
        Ok(kind)
    }

    /// The kind with this full id, if it is defined.
    pub fn kind(&self, id: &str) -> Option<BlockKind> {
        self.by_id.get(id).copied()
    }

    /// Which kinds have an id that `wanted` accepts, by the kind's number
    /// ([`BlockKind::is_in`]), for looking through many places at once.
    pub fn kinds_where(&self, wanted: impl Fn(&str) -> bool) -> Vec<bool> {
        self.ids.iter().map(|id| wanted(id)).collect()
    }

    /// The full id of a kind, if this registry made it.
    pub fn id(&self, kind: BlockKind) -> Option<&str> {
        self.ids.get(usize::from(kind.0)).map(String::as_str)
    }
}

impl Default for BlockRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Acceptance: a block kind cannot be added twice under one id.
    #[test]
    fn a_block_kind_cannot_be_added_twice_under_one_id() {
        let mut registry = BlockRegistry::bootstrap();
        for id in [AIR_ID, STONE_ID] {
            assert_eq!(
                registry.register(id),
                Err(RegistryError::Duplicate(id.to_owned())),
                "{id} is already defined"
            );
        }
        let first = registry.register("wanderlands:block:dirt");
        assert!(first.is_ok(), "a new id can be added once");
        assert_eq!(
            registry.register("wanderlands:block:dirt"),
            Err(RegistryError::Duplicate(
                "wanderlands:block:dirt".to_owned()
            ))
        );
        assert_eq!(
            registry.kind("wanderlands:block:dirt"),
            first.ok(),
            "the first kind stays"
        );
    }

    #[test]
    fn the_first_world_has_air_and_stone_under_their_ids() {
        let registry = BlockRegistry::bootstrap();
        assert_eq!(registry.kind(AIR_ID), Some(AIR));
        let stone = registry.kind(STONE_ID);
        assert!(
            stone.is_some() && stone != Some(AIR),
            "stone is its own kind"
        );
        assert_eq!(stone.and_then(|kind| registry.id(kind)), Some(STONE_ID));
    }

    #[test]
    fn an_invalid_id_is_refused() {
        // game-mechanics/BLOCKS.md, Ids.
        let mut registry = BlockRegistry::new();
        for bad in ["stone", "Wanderlands:stone", "wanderlands:", ""] {
            assert_eq!(
                registry.register(bad),
                Err(RegistryError::InvalidId(bad.to_owned()))
            );
        }
    }
}

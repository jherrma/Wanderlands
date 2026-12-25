//! Bedrock (issue #132): the bottom layer of the world. It cannot be broken,
//! by hand or with any tool, in survival or in creative mode, and the player
//! cannot place it. It is solid.
//!
//! Every value comes from the game spec: `specification/BLOCKS.md` (Breaking
//! rules, The MVP block kinds), `game-mechanics/BLOCKS.md` (Ids, properties,
//! drops and tools) and `game-mechanics/BREAKING-TIMES.md` (Breaking times).
//! Where bedrock is made is world generation (issue #63).

/// The block kind bedrock and its properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BedrockDef {
    /// The full id, `namespace:kind:descriptor` (`game-mechanics/BLOCKS.md`, Ids).
    pub id: &'static str,
    /// The logical name of its face texture, the same on every face, for the
    /// asset lookup.
    pub texture: &'static str,
}

/// Bedrock (`game-mechanics/BLOCKS.md`, row Bedrock of each table).
pub const BEDROCK: BedrockDef = BedrockDef {
    id: "wanderlands:block:bedrock",
    texture: "wanderlands:block/bedrock",
};

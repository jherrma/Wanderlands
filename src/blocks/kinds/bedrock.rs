//! Bedrock (issue #132): the bottom layer of the world. It cannot be broken,
//! by hand or with any tool, in survival or in creative mode, and the player
//! cannot place it. It is solid.
//!
//! Every value comes from the game spec: `specification/BLOCKS.md` (Breaking
//! rules, The MVP block kinds), `game-mechanics/BLOCKS.md` (Ids, properties,
//! drops and tools) and `game-mechanics/BREAKING-TIMES.md` (Breaking times).
//! Where bedrock is made is world generation (issue #63).

#![allow(
    dead_code,
    reason = "breaking, placing and world generation are not written yet"
)]

/// The block kind bedrock and its properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BedrockDef {
    /// The full id, `namespace:kind:descriptor` (`game-mechanics/BLOCKS.md`, Ids).
    pub id: &'static str,
    /// Breaking it can finish. For bedrock it never does: by hand, with any
    /// tool, in survival and in creative mode, it stays. It has no breaking
    /// time and no drop.
    pub breakable: bool,
    /// The player can place it from the inventory.
    pub placeable: bool,
    /// The player and creatures stand on it and cannot pass through it.
    pub solid: bool,
    /// Light and sight do not pass through it.
    pub opaque: bool,
    /// The light level it gives (`game-mechanics/LIGHT.md`).
    pub light: u8,
    /// The logical name of its face texture, the same on every face, for the
    /// asset lookup.
    pub texture: &'static str,
}

/// Bedrock (`game-mechanics/BLOCKS.md`, row Bedrock of each table).
pub const BEDROCK: BedrockDef = BedrockDef {
    id: "wanderlands:block:bedrock",
    breakable: false,
    placeable: false,
    solid: true,
    opaque: true,
    light: 0,
    texture: "wanderlands:block/bedrock",
};

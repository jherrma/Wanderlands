//! The definition of a block kind, and the rules that read it: how long a
//! block takes to break and what it drops. Also the table of dirt, the grass
//! block, sand and gravel (`BLOCKS`), which `kinds/ground.rs` tests.

use std::time::Duration;

use crate::blocks::times::{self, Hardness};
use crate::items::tools::{Tool, ToolClass};
use crate::modes::GameMode;

/// One block kind and its properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockDef {
    /// The full id, `namespace:name` (`AGENTS.md`, Block and item ids).
    pub id: &'static str,
    /// The player stands on it and cannot walk through it.
    pub solid: bool,
    /// Light and sight do not pass through it.
    pub opaque: bool,
    /// The player can place it from the inventory.
    pub placeable: bool,
    /// The light level it gives (`game-mechanics/LIGHT.md`).
    pub light: u8,
    /// The full id of the item it drops, one of it, whatever breaks it.
    pub drop: &'static str,
    /// The tool class that breaks it faster than the hand.
    pub faster_with: ToolClass,
    /// Its hardness, which gives its breaking times (`blocks::times`).
    pub hardness: Hardness,
    /// The logical name of its face texture, for the asset lookup; `None`
    /// while it has no texture of its own.
    pub texture: Option<&'static str>,
}

/// How long `def` takes to break with `tool` (`None` is the hand). A tool of
/// another class than the block's faster class works like the hand. Every
/// kind of this shape needs no tool, so every breaker collects it.
pub fn break_time(def: &BlockDef, tool: Option<Tool>, mode: GameMode) -> Duration {
    if mode == GameMode::Creative {
        return Duration::ZERO;
    }
    match tool {
        Some(tool) if tool.class == def.faster_with => def.hardness.tool_time(tool.material, true),
        _ => def.hardness.hand_time(true),
    }
}

/// What breaking `def` gives: the item's full id and the count. Dirt and the
/// grass block give their drop to the hand and to every tool.
pub fn drops(def: &BlockDef, tool: Option<Tool>) -> (&'static str, u32) {
    let _ = tool;
    (def.drop, 1)
}

/// The id of the grass block (`game-mechanics/BLOCKS.md`, Ids).
pub const GRASS_BLOCK_ID: &str = "wanderlands:grass_block";

/// Dirt and the grass block (issue #125).
pub const BLOCKS: &[BlockDef] = &[
    BlockDef {
        id: "wanderlands:dirt",
        solid: true,
        opaque: true,
        placeable: true,
        light: 0,
        drop: "wanderlands:dirt",
        faster_with: ToolClass::Shovel,
        hardness: times::DIRT_AND_SAND,
        texture: Some("wanderlands:block/dirt"),
    },
    BlockDef {
        id: GRASS_BLOCK_ID,
        solid: true,
        opaque: true,
        // Open in game-mechanics/BLOCKS.md; issue #125 says both can be placed.
        placeable: true,
        light: 0,
        drop: "wanderlands:dirt",
        faster_with: ToolClass::Shovel,
        hardness: times::GRASS_BLOCK_AND_GRAVEL,
        texture: Some("wanderlands:block/grass_block"),
    },
    // Sand and gravel (issue #131). How they fall is not part of this table.
    BlockDef {
        id: "wanderlands:sand",
        solid: true,
        opaque: true,
        placeable: true,
        light: 0,
        drop: "wanderlands:sand",
        faster_with: ToolClass::Shovel,
        hardness: times::DIRT_AND_SAND,
        texture: None,
    },
    BlockDef {
        id: "wanderlands:gravel",
        solid: true,
        opaque: true,
        placeable: true,
        light: 0,
        drop: "wanderlands:gravel",
        faster_with: ToolClass::Shovel,
        hardness: times::GRASS_BLOCK_AND_GRAVEL,
        texture: None,
    },
];

/// The definition of a block kind, by its full id.
pub fn block(id: &str) -> Option<&'static BlockDef> {
    BLOCKS.iter().find(|def| def.id == id)
}

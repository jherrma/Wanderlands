//! The definition of a block kind, and the rules that read it: how long a
//! block takes to break and what it drops. Also the table of dirt, the grass
//! block, sand and gravel (`BLOCKS`), which `kinds/ground.rs` tests.

use std::time::Duration;

use crate::items::tools::{Tool, ToolClass};
use crate::modes::GameMode;
use crate::tick::TICK;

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
    /// Breaking time by hand, in ticks.
    pub hand_ticks: u32,
    /// Breaking time with the faster tool class, in ticks, per material.
    pub tool_ticks: [u32; 6],
}

/// How long `def` takes to break with `tool` (`None` is the hand). A tool of
/// another class than the block's faster class works like the hand.
pub fn break_time(def: &BlockDef, tool: Option<Tool>, mode: GameMode) -> Duration {
    if mode == GameMode::Creative {
        return Duration::ZERO;
    }
    let ticks = match tool {
        Some(tool) if tool.class == def.faster_with => def.tool_ticks[tool.material.column()],
        _ => def.hand_ticks,
    };
    TICK * ticks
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
/// Ticks are the seconds of `game-mechanics/BREAKING-TIMES.md` divided by 0.05.
pub const BLOCKS: &[BlockDef] = &[
    BlockDef {
        id: "wanderlands:dirt",
        solid: true,
        opaque: true,
        placeable: true,
        light: 0,
        drop: "wanderlands:dirt",
        faster_with: ToolClass::Shovel,
        // 0.75 s; shovel 0.4, 0.2, 0.15, 0.15, 0.1, 0.1 s.
        hand_ticks: 15,
        tool_ticks: [8, 4, 3, 3, 2, 2],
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
        // 0.9 s; shovel 0.45, 0.25, 0.2, 0.15, 0.1, 0.15 s.
        hand_ticks: 18,
        tool_ticks: [9, 5, 4, 3, 2, 3],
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
        // 0.75 s; shovel 0.4, 0.2, 0.15, 0.15, 0.1, 0.1 s.
        hand_ticks: 15,
        tool_ticks: [8, 4, 3, 3, 2, 2],
    },
    BlockDef {
        id: "wanderlands:gravel",
        solid: true,
        opaque: true,
        placeable: true,
        light: 0,
        drop: "wanderlands:gravel",
        faster_with: ToolClass::Shovel,
        // 0.9 s; shovel 0.45, 0.25, 0.2, 0.15, 0.1, 0.15 s.
        hand_ticks: 18,
        tool_ticks: [9, 5, 4, 3, 2, 3],
    },
];

/// The definition of a block kind, by its full id.
pub fn block(id: &str) -> Option<&'static BlockDef> {
    BLOCKS.iter().find(|def| def.id == id)
}

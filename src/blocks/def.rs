//! The definition of a block kind, and the rules that read it: how long a
//! block takes to break and what it drops.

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

//! The definition of a block kind, and the rules that read it: how long a
//! block takes to break and what it drops. Also the block table, which scripts define.

use std::time::Duration;

use crate::blocks::times::Hardness;
use crate::items::tools::{Tool, ToolClass};
use crate::modes::GameMode;
use crate::scripting::content::active;

/// One block kind and its properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockDef {
    /// The full id, `namespace:kind:descriptor` (`game-mechanics/BLOCKS.md`, Ids).
    pub id: &'static str,
    /// The player stands on it and cannot walk through it.
    pub solid: bool,
    /// Light and sight do not pass through it.
    pub opaque: bool,
    /// The player can place it from the inventory.
    pub placeable: bool,
    /// It falls when the place below it lets it
    /// (`specification/FALLING-BLOCKS.md`, Which blocks fall).
    pub falls: bool,
    /// The full id of the item it drops, one of it, whatever breaks it.
    pub drop: &'static str,
    /// What it now and then drops instead, for a kind that does, as gravel
    /// gives a flint.
    pub rare_drop: Option<RareDrop>,
    /// The tool class that breaks it faster than the hand.
    pub faster_with: ToolClass,
    /// Its hardness, which gives its breaking times (`blocks::times`).
    pub hardness: Hardness,
    /// The logical name of its face texture, for the asset lookup; `None`
    /// while it has no texture of its own. It is the texture of the top, and
    /// of every face unless `faces` names others.
    pub texture: Option<&'static str>,
    /// The textures of its sides and bottom, for a kind whose faces differ.
    pub faces: Option<SideAndBottom>,
}

/// One item that a block now and then drops instead of its ordinary drop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RareDrop {
    /// The full id of the item.
    pub item: &'static str,
    /// Of this many blocks broken, one gives it on average; at least 1.
    pub one_in: u32,
}

/// The textures of the sides and the bottom of a block whose top shows
/// another texture, as the grass block does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SideAndBottom {
    /// The logical name of the texture of the four sides.
    pub side: &'static str,
    /// The logical name of the texture of the bottom.
    pub bottom: &'static str,
}

/// A face of a block, as far as its texture goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Top,
    Bottom,
    /// One of the four upright faces.
    Side,
}

impl BlockDef {
    /// The logical name of the texture `face` shows, if the kind has one.
    pub fn face_texture(&self, face: Face) -> Option<&'static str> {
        match (face, self.faces) {
            (Face::Side, Some(faces)) => Some(faces.side),
            (Face::Bottom, Some(faces)) => Some(faces.bottom),
            _ => self.texture,
        }
    }
}

/// How long `def` takes to break with `tool` (`None` is the hand). A tool of
/// another class than the block's faster class works like the hand. Every
/// kind of this shape needs no tool, so every breaker collects it.
pub fn break_time(def: &BlockDef, tool: Option<Tool>, mode: GameMode) -> Duration {
    def.hardness
        .break_time(Some(def.faster_with), true, tool, mode)
}

/// What breaking `def` ordinarily gives: the item's full id and the count. Dirt and the
/// grass block give their drop to the hand and to every tool.
pub fn drops(def: &BlockDef, tool: Option<Tool>) -> (&'static str, u32) {
    let _ = tool;
    (def.drop, 1)
}

/// The item breaking `def` gives instead of [`drops`] for the 64 random bits
/// `roll`, if they give it.
pub fn rare_drop(def: &BlockDef, roll: u64) -> Option<&'static str> {
    let rare = def.rare_drop?;
    roll.is_multiple_of(u64::from(rare.one_in.max(1)))
        .then_some(rare.item)
}

/// The id of the grass block (`game-mechanics/BLOCKS.md`, Ids).
pub const GRASS_BLOCK_ID: &str = "wanderlands:block:grass_block";

/// The blocks of the block table: dirt, the grass block, tilled dirt, sand, gravel and the
/// workbench, and the blocks mods add. They are defined by scripts (`data/scripts/core/blocks.lua`).
pub fn blocks() -> &'static [&'static BlockDef] {
    active().blocks()
}

/// Whether the block `id` falls when the place below it lets it
/// (`specification/FALLING-BLOCKS.md`, Which blocks fall). A kind outside
/// this table, an unknown one included, stays where it is.
pub fn falls(id: &str) -> bool {
    block(id).is_some_and(|def| def.falls)
}

/// The definition of a block kind, by its full id.
pub fn block(id: &str) -> Option<&'static BlockDef> {
    active().block(id)
}

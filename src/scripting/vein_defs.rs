//! What a script says about the ore veins and pockets in the ground, and how it is read
//! (`super::content`). The fields are explained where the base game's script uses them, in
//! `data/scripts/core/ores.lua`.

use mlua::Table;

use super::content::{bad, required_string, valid_block_id, whole_number};
use super::creature_defs::range_in;
use crate::worldgen::features::ores::{MOST_BLOCKS, MOST_TRIES, Spread, VeinKind};

/// The highest level of the world (`game-mechanics/WORLD.md`, World height).
const HIGHEST_LEVEL: u32 = 255;

pub(super) fn parse_vein(table: &Table) -> mlua::Result<VeinKind> {
    let range = |key: &str, bounds: (u32, u32)| {
        range_in(table, key, bounds)?.ok_or_else(|| bad(format!("{key} is missing")))
    };
    let (lowest, highest) = range("levels", (0, HIGHEST_LEVEL))?;
    Ok(VeinKind {
        block: valid_block_id(&required_string(table, "block")?, "the block")?,
        size: range("size", (1, MOST_BLOCKS))?,
        tries: range("tries", (1, MOST_TRIES))?,
        chance: whole_number(table, "chance", "chance", 100, (1, 100))?,
        // At most the highest level, so they fit.
        levels: (lowest as i32, highest as i32),
        spread: match required_string(table, "spread")?.as_str() {
            "uniform" => Spread::Uniform,
            "triangle" => Spread::Triangle,
            other => return Err(bad(format!("`{other}` is not a way to spread"))),
        },
    })
}

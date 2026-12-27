//! The numbers and tables of world generation, from the scripts `land.lua`, `waters.lua`,
//! `caves.lua`, `plants.lua` and `trees.lua` in `data/scripts/core/` (`AGENTS.md` rule 62). Each is
//! asked once, when the game's content is loaded, so no script is called while land is made, which
//! happens on many threads (`crate::worldgen`). Only the base game's own scripts are asked: a mod
//! changes nothing world generation makes (`specification/WORLD.md`, Seeds and generation).
//!
//! What the numbers mean is explained in the scripts. Here they are read and checked, so that
//! nothing a script says can stop the game: a script that says something that makes no sense is
//! left out as a whole, and new land then lacks what it is about.

pub mod caves;
pub mod land;
mod read;
pub mod trees;
pub mod vegetation;
pub mod waters;

use mlua::Table;

use self::caves::CaveRules;
use self::land::LandRules;
use self::read::Part;
use self::trees::TreeRules;
use self::vegetation::PlantRules;
use self::waters::WaterRules;
use super::content::bad;
use super::{Script, ScriptError, ScriptMemory};
use crate::assets::built_in::{BuiltIn, WorldScripts};
use crate::worldgen::Biome;

/// Everything the scripts say about new land.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldRules {
    pub land: LandRules,
    /// `None`, as for the others, where the script failed: there are no rivers, lakes and oases.
    pub waters: Option<WaterRules>,
    pub caves: Option<CaveRules>,
    pub plants: Option<PlantRules>,
    pub trees: Option<TreeRules>,
}

impl WorldRules {
    /// What the base game's scripts say, and the errors of those that failed. `is_block` says
    /// which ids are blocks of the base game.
    pub fn of_the_game(
        memory: &ScriptMemory,
        is_block: &dyn Fn(&str) -> bool,
    ) -> (WorldRules, Vec<ScriptError>) {
        WorldRules::ask(memory, &BuiltIn::WORLD_SCRIPTS, is_block)
    }

    /// What `scripts` say, within the script memory `memory`. Where the script of the land fails,
    /// the land is flat ([`LandRules::flat`]); without one of the others there is nothing of what
    /// it is about.
    pub fn ask(
        memory: &ScriptMemory,
        scripts: &WorldScripts,
        is_block: &dyn Fn(&str) -> bool,
    ) -> (WorldRules, Vec<ScriptError>) {
        let mut errors = Vec::new();
        let rules = WorldRules {
            land: kept(
                ask(memory, scripts.land, is_block, LandRules::read),
                &mut errors,
            )
            .unwrap_or_else(LandRules::flat),
            waters: kept(
                ask(memory, scripts.waters, is_block, WaterRules::read),
                &mut errors,
            ),
            caves: kept(
                ask(memory, scripts.caves, is_block, CaveRules::read),
                &mut errors,
            ),
            plants: kept(
                ask(memory, scripts.plants, is_block, PlantRules::read),
                &mut errors,
            ),
            trees: kept(
                ask(memory, scripts.trees, is_block, TreeRules::read),
                &mut errors,
            ),
        };
        (rules, errors)
    }
}

fn kept<T>(read: Result<T, ScriptError>, errors: &mut Vec<ScriptError>) -> Option<T> {
    read.map_err(|error| errors.push(error)).ok()
}

/// What `read` makes of the table that `rules` of the script `source` of the name `name` gives.
fn ask<T>(
    memory: &ScriptMemory,
    (name, source): (&str, &str),
    is_block: &dyn Fn(&str) -> bool,
    read: impl FnOnce(&Script, &Part) -> mlua::Result<T>,
) -> Result<T, ScriptError> {
    let script = Script::load_within(memory, name, source, |_| Ok(()))?;
    let given: Table = script.call("rules", ())?;
    read(&script, &Part::whole(given, is_block))
        .map_err(|error| script.error(&format!("rules: {error}")))
}

/// The biome the scripts call `name`.
fn biome_named(name: &str) -> mlua::Result<Biome> {
    Biome::ALL
        .into_iter()
        .find(|biome| biome.label().replace(' ', "_") == name)
        .ok_or_else(|| bad(format!("`{name}` is not a biome")))
}

#[cfg(test)]
mod tests;

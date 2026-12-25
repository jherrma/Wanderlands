//! The scripts of how crops grow, `data/scripts/core/crops.lua`, and how tilled dirt turns wet and
//! dry, `data/scripts/core/tilled_dirt.lua` (`AGENTS.md` rule 62). The game counts the ticks and
//! finds out the light and the water, and asks them when a wait begins and ends
//! (`crate::blocks::crop_growth`, `crate::blocks::soil_water`).

use bevy::prelude::Resource;
use mlua::{IntoLua, Lua, Table, Value};

use super::ScriptError;
use super::block_changes::BlockScript;
use super::content::bad;
use super::using::states_of;
use crate::assets::built_in::BuiltIn;
use crate::blocks::soil_water::DISTANCES;
use crate::blocks::state::BlockStates;

/// Where crops grow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrowsWhere {
    /// The least light level.
    pub light: u8,
    /// The full id of the block a crop stands on.
    pub below: String,
    /// The states that block must have.
    pub states: BlockStates,
}

/// The script of crops. Once it failed, crops do not grow.
#[derive(Resource)]
pub struct CropScript {
    script: BlockScript,
    grows_where: Option<GrowsWhere>,
}

impl Default for CropScript {
    fn default() -> Self {
        Self::of(BuiltIn::CROPS_SCRIPT)
    }
}

impl CropScript {
    pub(crate) fn of(source: (&str, &str)) -> Self {
        Self {
            script: BlockScript::load(source, "crop_growth"),
            grows_where: None,
        }
    }

    /// Where crops grow, and the script to ask about each. `None` once the script failed, whose
    /// error is given once.
    pub fn ready(&mut self) -> Result<Option<(&GrowsWhere, &mut BlockScript)>, ScriptError> {
        if self.grows_where.is_none() {
            self.grows_where = self.script.rule("grows_where", grows_where)?;
        }
        if self.script.is_off() {
            return Ok(None);
        }
        let script = &mut self.script;
        Ok(self.grows_where.as_ref().map(|rule| (rule, script)))
    }
}

fn grows_where(given: Table) -> mlua::Result<GrowsWhere> {
    let below: Table = given.raw_get("below")?;
    let block: String = below.raw_get("block")?;
    Ok(GrowsWhere {
        light: given.raw_get("light")?,
        states: states_of(&block, below.raw_get("states")?)?,
        below: block,
    })
}

/// The script of tilled dirt. Once it failed, tilled dirt stays as wet or dry as it is.
#[derive(Resource)]
pub struct SoilScript {
    script: BlockScript,
    water_within: Option<usize>,
}

impl Default for SoilScript {
    fn default() -> Self {
        Self::of(BuiltIn::TILLED_DIRT_SCRIPT)
    }
}

impl SoilScript {
    pub(crate) fn of(source: (&str, &str)) -> Self {
        Self {
            script: BlockScript::load(source, "tilled_dirt"),
            water_within: None,
        }
    }

    /// How many blocks away water is looked for, at most [`DISTANCES`], and the script to ask
    /// about each tilled dirt. `None` once the script failed, whose error is given once.
    pub fn ready(&mut self) -> Result<Option<(usize, &mut BlockScript)>, ScriptError> {
        if self.water_within.is_none() {
            self.water_within = self.script.rule("water_within", |blocks: usize| {
                if blocks > DISTANCES {
                    return Err(bad(format!("water is looked for at most {DISTANCES} away")));
                }
                Ok(blocks)
            })?;
        }
        if self.script.is_off() {
            return Ok(None);
        }
        let script = &mut self.script;
        Ok(self.water_within.map(|blocks| (blocks, script)))
    }
}

/// What the script of tilled dirt is told of one, in ticks up to now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SoilFacts {
    pub wet: bool,
    /// While it is dry: for each distance, nearest first, how long water has lain that far away.
    pub lain: [Option<u16>; DISTANCES],
    /// How long no water has been near; `None` while there is some.
    pub gone: Option<u16>,
    /// The distance of the nearest water when some was near.
    pub last: Option<u8>,
    /// How long tilled dirt beside it has been wet, where that counts.
    pub beside: Option<u16>,
}

impl IntoLua for SoilFacts {
    fn into_lua(self, lua: &Lua) -> mlua::Result<Value> {
        let lain = lua.create_table_with_capacity(DISTANCES, 0)?;
        for ticks in self.lain {
            match ticks {
                Some(ticks) => lain.raw_push(ticks)?,
                None => lain.raw_push(false)?,
            }
        }
        let water = lua.create_table_with_capacity(0, 5)?;
        water.raw_set("wet", self.wet)?;
        lain.set_readonly(true);
        water.raw_set("lain", lain)?;
        water.raw_set("gone", self.gone)?;
        water.raw_set("last", self.last)?;
        water.raw_set("beside", self.beside)?;
        water.set_readonly(true);
        water.into_lua(lua)
    }
}

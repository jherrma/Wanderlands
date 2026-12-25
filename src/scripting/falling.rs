//! What a falling block does to the blocks in its way, from the script
//! `data/scripts/core/falling.lua` (`AGENTS.md` rule 62). It is asked once for each kind of block,
//! when the content is loaded, so that no script is called while blocks fall, and the answers are
//! part of the content (`crate::falling`).

use bevy::platform::collections::HashMap;

use super::place_defs::Place;
use super::{Script, ScriptError, ScriptMemory};
use crate::blocks::kinds::air::AIR_ID;

/// What happens when a falling block comes to the place of a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Meets {
    /// It falls through, and the block stays.
    Pass,
    /// It falls through, and the block is gone.
    Crush,
    /// It breaks above the block.
    Break,
    /// It lands above the block.
    #[default]
    Land,
}

impl Meets {
    fn named(name: &str) -> Option<Meets> {
        Some(match name {
            "pass" => Meets::Pass,
            "crush" => Meets::Crush,
            "break" => Meets::Break,
            "land" => Meets::Land,
            _ => return None,
        })
    }

    /// Whether a falling block falls through.
    pub fn lets_fall(self) -> bool {
        matches!(self, Meets::Pass | Meets::Crush)
    }
}

/// What happens at each kind of block.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FallingWays {
    kinds: HashMap<&'static str, Meets>,
    /// In air, which is asked for most: it is no block that could be crushed.
    air: Meets,
    /// At a block no script defines.
    unknown: Meets,
}

impl FallingWays {
    /// Asks the script `source` of the name `name` about those of `blocks` that it was not asked
    /// about before, and at first about one that no script defines, within the script memory
    /// `memory`. Where it fails, nothing changes.
    pub fn ask<'a>(
        &mut self,
        memory: &ScriptMemory,
        (name, source): (&str, &str),
        blocks: impl IntoIterator<Item = (&'static str, &'a Place)>,
    ) -> Result<(), ScriptError> {
        let blocks = blocks.into_iter();
        let new: Vec<_> = blocks
            .filter(|(id, _)| !self.kinds.contains_key(id))
            .collect();
        if new.is_empty() {
            return Ok(());
        }
        let script = Script::load_within(memory, name, source, |_| Ok(()))?;
        let meets = |id: Option<&str>, place: &Place| {
            let told = script.state.create_table().and_then(|told| {
                told.raw_set("id", id)?;
                told.raw_set("replaceable", place.replaceable)?;
                told.raw_set("breaks_falling", place.breaks_falling)?;
                Ok(told)
            });
            let told = told.map_err(|error| script.error(&error.to_string()))?;
            let answer: String = script.call("meets", told)?;
            Meets::named(&answer)
                .ok_or_else(|| script.error(&format!("meets gave `{answer}`, which is no way")))
        };
        let mut answers = Vec::with_capacity(new.len());
        for (id, place) in new {
            answers.push((id, meets(Some(id), place)?));
        }
        if self.kinds.is_empty() {
            self.unknown = meets(None, &Place::UNKNOWN)?;
        }
        self.kinds.extend(answers);
        self.air = match self.kinds.get(AIR_ID) {
            Some(Meets::Crush) => Meets::Pass,
            air => air.copied().unwrap_or(self.unknown),
        };
        Ok(())
    }

    /// What happens at the block with the full id `id`, or in air for `None`.
    pub fn at(&self, id: Option<&str>) -> Meets {
        id.map_or(self.air, |id| {
            self.kinds.get(id).copied().unwrap_or(self.unknown)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_that_names_no_way_is_an_error() {
        // AGENTS.md rules 28 and 35.
        for answer in ["nil", "'stop'", "true", "{}", "error('no')"] {
            let source = format!("function meets() return {answer} end");
            let mut ways = FallingWays::default();
            let blocks = [("wanderlands:block:air", &Place::UNKNOWN)];
            let asked = ways.ask(ScriptMemory::game(), ("test", &source), blocks);
            assert!(asked.is_err(), "{answer}");
            assert_eq!(ways, FallingWays::default(), "{answer}");
        }
    }
}

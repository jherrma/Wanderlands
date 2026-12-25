//! The script of how leaves decay, `data/scripts/core/leaf_decay.lua` (`AGENTS.md` rule 62). It
//! gives the rule once: what holds leaves, how far away, and by which chance those that nothing
//! holds decay. The game finds the leaves that nothing holds and draws for them, and asks the script
//! what becomes of those that decay (`crate::blocks::leaf_decay`).

use bevy::prelude::Resource;
use mlua::Table;

use super::ScriptError;
use super::block_changes::BlockScript;
use super::content::{bad, required_string, valid_block_id};
use crate::assets::built_in::BuiltIn;

/// The farthest a block that holds leaves may be looked for, in steps: the work of a search grows
/// with the cube of it. A technical limit; the script says how far it is.
const MOST_WITHIN: u32 = 16;

/// When leaves decay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decays {
    /// The full id of the block that holds leaves.
    pub held_by: &'static str,
    /// How many steps through leaves away it may be.
    pub within: u32,
    /// In each tick, leaves that nothing holds decay with this chance in `out_of`.
    chance: u32,
    out_of: u32,
}

impl Decays {
    /// Whether leaves that nothing holds decay, for one draw of 64 random bits.
    pub fn hit(&self, draw: u64) -> bool {
        draw.checked_rem(u64::from(self.out_of))
            .is_some_and(|draw| draw < u64::from(self.chance))
    }
}

/// The script of leaves. Once it failed, no leaves decay.
#[derive(Resource)]
pub struct DecayScript {
    script: BlockScript,
    decays: Option<Decays>,
}

impl Default for DecayScript {
    fn default() -> Self {
        Self::of(BuiltIn::LEAF_DECAY_SCRIPT)
    }
}

impl DecayScript {
    pub(crate) fn of(source: (&str, &str)) -> Self {
        Self {
            script: BlockScript::load(source, "leaf_decay"),
            decays: None,
        }
    }

    /// When leaves decay, and the script to ask about those that do. `None` once the script failed,
    /// whose error is given once.
    pub fn ready(&mut self) -> Result<Option<(&Decays, &mut BlockScript)>, ScriptError> {
        if self.decays.is_none() {
            self.decays = self.script.rule("decays", decays)?;
        }
        if self.script.is_off() {
            return Ok(None);
        }
        let script = &mut self.script;
        Ok(self.decays.as_ref().map(|rule| (rule, script)))
    }
}

fn decays(given: Table) -> mlua::Result<Decays> {
    let rule = Decays {
        held_by: valid_block_id(&required_string(&given, "held_by")?, "held_by")?,
        within: given.raw_get("within")?,
        chance: given.raw_get("chance")?,
        out_of: given.raw_get("out_of")?,
    };
    if !(1..=MOST_WITHIN).contains(&rule.within) {
        return Err(bad(format!("within must be from 1 to {MOST_WITHIN}")));
    }
    if rule.out_of == 0 || rule.chance > rule.out_of {
        return Err(bad("the chance must be from 0 to out_of"));
    }
    Ok(rule)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_that_nothing_holds_decay_3_times_in_4096_draws() {
        // game-mechanics/MISC.md, Decay: a chance of 3 in 4096 per tick.
        let mut script = DecayScript::default();
        let ready = script.ready().ok().flatten();
        let hits = ready.map(|(rule, _)| (0..4096).filter(|&draw| rule.hit(draw)).count());
        assert_eq!(hits, Some(3));
    }

    #[test]
    fn a_rule_that_makes_no_sense_stops_the_script() {
        // AGENTS.md rules 28 and 35.
        let log = "held_by = 'wanderlands:block:log'";
        for rule in [
            "within = 6, chance = 3, out_of = 4096".to_owned(),
            "held_by = 'log', within = 6, chance = 3, out_of = 4096".to_owned(),
            format!("{log}, within = 0, chance = 3, out_of = 4096"),
            format!("{log}, within = 1000000, chance = 3, out_of = 4096"),
            format!("{log}, within = 6, chance = 3, out_of = 0"),
            format!("{log}, within = 6, chance = 5, out_of = 4"),
            format!("{log}, within = 6, chance = -1, out_of = 4"),
            format!("{log}, within = 6, chance = 0.5, out_of = 4"),
        ] {
            let source = format!("function decays() return {{ {rule} }} end");
            let mut script = DecayScript::of(("test", &source));
            assert!(script.ready().is_err(), "{rule}");
            assert_eq!(script.ready().map(|ready| ready.is_some()), Ok(false));
        }
    }
}

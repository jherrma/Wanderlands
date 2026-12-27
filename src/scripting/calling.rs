//! When creatures are heard by themselves, from the script `data/scripts/core/calling.lua`
//! (`AGENTS.md` rule 62). It is asked once for every case that can come up, when the content is
//! loaded, and the answers are part of the content. So no script is called for this in a tick
//! (`crate::creatures::calling`).

use mlua::{IntoLuaMulti, Value};

use super::{Script, ScriptError, ScriptMemory};

/// When creatures call and chitter. By default, as when the script fails, none does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Calling {
    /// Whether one calls, by whether it flies, sits and is dying; `None` while no script said it.
    calls: Option<[bool; 1 << 3]>,
    /// Whether one of a kind that chitters does so, by whether it hunts and is dying.
    chitters: [bool; 1 << 2],
}

impl Calling {
    /// What the script `source` of the name `name` says, within the script memory `memory`.
    pub fn ask(
        memory: &ScriptMemory,
        (name, source): (&str, &str),
    ) -> Result<Calling, ScriptError> {
        let script = Script::load_within(memory, name, source, |_| Ok(()))?;
        let mut calls = [false; 1 << 3];
        for (case, calls) in calls.iter_mut().enumerate() {
            let [flies, sits, dying] = [1, 2, 4].map(|bit| case & bit != 0);
            *calls = whether(&script, "calls", (flies, sits, dying))?;
        }
        let mut chitters = [false; 1 << 2];
        for (case, chitters) in chitters.iter_mut().enumerate() {
            let [hunts, dying] = [1, 2].map(|bit| case & bit != 0);
            *chitters = whether(&script, "chitters", (hunts, dying))?;
        }
        Ok(Calling {
            calls: Some(calls),
            chitters,
        })
    }

    /// Whether a script said it.
    pub fn is_known(&self) -> bool {
        self.calls.is_some()
    }

    /// Whether a creature calls now and then: whether it `flies`, `sits` in a tree and is `dying`.
    pub fn calls(&self, flies: bool, sits: bool, dying: bool) -> bool {
        let case = usize::from(flies) | usize::from(sits) << 1 | usize::from(dying) << 2;
        self.calls.is_some_and(|calls| calls[case])
    }

    /// Whether a creature whose kind chitters does so now and then: whether it `hunts` a player and
    /// is `dying`.
    pub fn chitters(&self, hunts: bool, dying: bool) -> bool {
        self.chitters[usize::from(hunts) | usize::from(dying) << 1]
    }
}

fn whether(script: &Script, function: &str, told: impl IntoLuaMulti) -> Result<bool, ScriptError> {
    let answer: Value = script.call(function, told)?;
    let wrong = || script.error(&format!("{function} gave neither true nor false"));
    answer.as_boolean().ok_or_else(wrong)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(calls: &str, chitters: &str) -> Option<Calling> {
        let source = format!(
            "function calls(flies, sits, dying) return {calls} end
             function chitters(hunts, dying) return {chitters} end"
        );
        Calling::ask(ScriptMemory::game(), ("test", &source)).ok()
    }

    #[test]
    fn creatures_are_heard_as_the_script_says_for_their_case() {
        // AGENTS.md rule 62. Each of these holds in one case alone.
        for (case, flies, sits, dying) in [
            ("flies and not sits and not dying", true, false, false),
            ("sits and not flies and not dying", false, true, false),
            ("dying and not flies and not sits", false, false, true),
        ] {
            let calling = ask(case, "hunts and not dying").unwrap_or_default();
            assert!(calling.is_known());
            for other in 0..1 << 3 {
                let [f, s, d] = [1, 2, 4].map(|bit| other & bit != 0);
                let same = (f, s, d) == (flies, sits, dying);
                assert_eq!(calling.calls(f, s, d), same, "{case}: {f} {s} {d}");
            }
            for (hunts, dying) in [(false, false), (true, false), (false, true), (true, true)] {
                assert_eq!(calling.chitters(hunts, dying), hunts && !dying);
            }
        }
    }

    #[test]
    fn a_script_that_gives_neither_yes_nor_no_is_an_error_and_without_one_nothing_is_heard() {
        // AGENTS.md rules 28 and 35.
        assert!(ask("true", "true").is_some());
        assert!(ask("nil", "true").is_none());
        assert!(ask("true", "1").is_none());
        let failed = Calling::default();
        assert!(!failed.is_known());
        assert!(!failed.calls(false, false, false) && !failed.chitters(true, false));
    }
}

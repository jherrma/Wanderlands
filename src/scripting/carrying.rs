//! How many items a slot holds, how near one is picked up and how long things lie on the ground,
//! from the script `data/scripts/core/carrying.lua` (`AGENTS.md` rule 62). It is asked once, when
//! the content is loaded, and the answers are part of the content, so items that lie in the world
//! call no script, however many they are (`crate::inventory::drops`, `crate::creatures::arrows`).

use mlua::Table;

use super::content::required_whole_number;
use super::hits::real;
use super::{Script, ScriptError, ScriptMemory};
use crate::inventory::STACK_LIMIT;

/// The farthest an item is picked up, in blocks.
const MOST_DISTANCE: f64 = 16.0;
/// The longest a thing may lie, in ticks.
const MOST_TICKS: u32 = 1_000_000;

/// What holds for all items in slots and on the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Carrying {
    /// The most items of a kind that stacks one slot holds, from 1 to [`STACK_LIMIT`].
    pub stack: u32,
    /// How far from the player's body an item or an arrow is picked up at most, in blocks.
    pub picks_up_within: f32,
    /// After how many ticks an item on the ground disappears.
    pub item_lies: u32,
    /// After how many ticks an arrow that came to rest disappears.
    pub arrow_lies: u32,
}

impl Default for Carrying {
    /// As when the script fails: slots hold as many items as those of a saved world can, so that
    /// none are lost, nothing is picked up and nothing on the ground disappears.
    fn default() -> Self {
        Self {
            stack: STACK_LIMIT,
            picks_up_within: -1.0,
            item_lies: u32::MAX,
            arrow_lies: u32::MAX,
        }
    }
}

impl Carrying {
    /// That of the script `source` of the name `name`, within the script memory `memory`.
    pub fn ask(
        memory: &ScriptMemory,
        (name, source): (&str, &str),
    ) -> Result<Carrying, ScriptError> {
        let script = Script::load_within(memory, name, source, |_| Ok(()))?;
        let given: Table = script.call("rules", ())?;
        let read = || {
            Ok(Carrying {
                stack: required_whole_number(&given, "stack", (1, STACK_LIMIT))?,
                picks_up_within: real(&given, "picks_up_within", MOST_DISTANCE)?,
                item_lies: required_whole_number(&given, "item_lies", (1, MOST_TICKS))?,
                arrow_lies: required_whole_number(&given, "arrow_lies", (1, MOST_TICKS))?,
            })
        };
        read().map_err(|error: mlua::Error| script.error(&format!("rules: {error}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: &str = "stack = 5, picks_up_within = 2.5, item_lies = 30, arrow_lies = 40";

    fn ask(rules: &str) -> Result<Carrying, ScriptError> {
        let source = format!("function rules() return {{ {rules} }} end");
        Carrying::ask(ScriptMemory::game(), ("test", &source))
    }

    #[test]
    fn items_are_carried_as_the_script_says() {
        // AGENTS.md rule 62.
        let expected = Carrying {
            stack: 5,
            picks_up_within: 2.5,
            item_lies: 30,
            arrow_lies: 40,
        };
        assert_eq!(ask(RULES), Ok(expected));
    }

    #[test]
    fn numbers_that_make_no_sense_are_an_error() {
        // AGENTS.md rules 28 and 35.
        for (part, wrong) in [
            // Left out: something else in its place keeps the script free of other errors.
            ("stack = 5", "other = 5"),
            ("stack = 5", "stack = 0"),
            ("stack = 5", "stack = 65"),
            ("picks_up_within = 2.5", "other = 2.5"),
            ("picks_up_within = 2.5", "picks_up_within = -1"),
            ("picks_up_within = 2.5", "picks_up_within = 0 / 0"),
            ("item_lies = 30", "item_lies = 0"),
            ("item_lies = 30", "item_lies = 1e9"),
            ("arrow_lies = 40", "arrow_lies = 0.5"),
            ("arrow_lies = 40", "arrow_lies = 'long'"),
        ] {
            assert!(ask(&RULES.replace(part, wrong)).is_err(), "{part}: {wrong}");
        }
    }
}

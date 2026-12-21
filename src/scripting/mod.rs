//! Scripts written in Luau, which accepts Lua 5.1 syntax (issue 777, a spike).
//!
//! A script is untrusted (`AGENTS.md` rule 35). It runs in its own Lua state with only the
//! maths, string, table, UTF-8 and bit libraries, with its globals read-only, with a memory limit
//! and with a budget of work for every call. A script that fails, runs out of budget or asks for
//! too much memory gives an error that names the script; it never stops the game (rule 28).
//!
//! The only function a script may define is `craft(grid)` (see [`Script::craft`]).

pub mod content;
pub mod craft;
pub mod mods;

use std::cell::Cell;
use std::fmt;
use std::rc::Rc;

use mlua::{Lua, LuaOptions, StdLib, VmState};

/// How much work one load or one call of a script may do, counted in the checks the Luau
/// interpreter makes at function calls and at the end of every loop pass. There is no
/// specification for this number yet; it is a first guess for the spike.
pub const WORK_BUDGET: u32 = 100_000;

/// How much memory one script may hold, in bytes. A first guess for the spike, like
/// [`WORK_BUDGET`].
pub const MEMORY_LIMIT: usize = 16 * 1024 * 1024;

/// An error from a script, with the script's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptError {
    pub script: String,
    pub message: String,
}

impl ScriptError {
    pub(crate) fn new(script: &str, message: impl fmt::Display) -> ScriptError {
        ScriptError {
            script: script.to_owned(),
            message: message.to_string(),
        }
    }
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "script `{}`: {}", self.script, self.message)
    }
}

impl std::error::Error for ScriptError {}

/// One loaded script with its own Lua state, so that it cannot see or change another script.
pub struct Script {
    name: String,
    lua: Lua,
    work: Rc<Cell<u32>>,
}

impl Script {
    /// Loads `source` as the script `name`. The top level of the script runs once, within the
    /// work budget.
    pub fn load(name: &str, source: &str) -> Result<Script, ScriptError> {
        Script::load_with(name, source, |_| Ok(()))
    }

    /// Like [`Script::load`], with `setup` run on the script's state first, to give the script
    /// functions of its own (before the globals are made read-only).
    pub fn load_with(
        name: &str,
        source: &str,
        setup: impl FnOnce(&Lua) -> mlua::Result<()>,
    ) -> Result<Script, ScriptError> {
        let fail = |error: mlua::Error| ScriptError::new(name, error);
        let libraries = StdLib::MATH | StdLib::STRING | StdLib::TABLE | StdLib::UTF8 | StdLib::BIT;
        let lua = Lua::new_with(libraries, LuaOptions::default()).map_err(fail)?;
        lua.set_memory_limit(MEMORY_LIMIT).map_err(fail)?;
        setup(&lua).map_err(fail)?;
        let work = Rc::new(Cell::new(0_u32));
        let counted = Rc::clone(&work);
        lua.set_interrupt(move |_| {
            let done = counted.get().saturating_add(1);
            counted.set(done);
            if done > WORK_BUDGET {
                Err(mlua::Error::runtime("ran too long"))
            } else {
                Ok(VmState::Continue)
            }
        });
        lua.sandbox(true).map_err(fail)?;
        let script = Script {
            name: name.to_owned(),
            lua,
            work,
        };
        script.work.set(0);
        script
            .lua
            .load(source)
            .set_name(name)
            .exec()
            .map_err(fail)?;
        Ok(script)
    }

    /// The name the script was loaded under.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Gives the script a fresh work budget for one call.
    pub(crate) fn start_call(&self) {
        self.work.set(0);
    }

    pub(crate) fn lua(&self) -> &Lua {
        &self.lua
    }

    pub(crate) fn error(&self, message: impl fmt::Display) -> ScriptError {
        ScriptError::new(&self.name, message)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    #![expect(
        clippy::expect_used,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]

    use super::*;

    /// The source of the script `tests/lua/<name>.lua`, read when the test runs.
    #[expect(
        clippy::expect_used,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    pub(crate) fn fixture(name: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("lua")
            .join(format!("{name}.lua"));
        std::fs::read_to_string(&path).expect("the script fixture exists")
    }

    #[test]
    fn a_script_that_tries_to_escape_gets_nothing() {
        let script = Script::load("escape", &fixture("escape")).expect("the script itself loads");
        let made = script.craft(&craft::GridView::empty(3, 3), &["test:escaped"]);
        assert_eq!(made, Ok(None), "no escape attempt may work");
    }

    #[test]
    fn a_script_cannot_change_what_another_script_sees() {
        let _vandal = Script::load(
            "vandal",
            "pcall(function() string.rep = nil; math.floor = nil end)",
        );
        let honest = Script::load(
            "honest",
            "function craft(grid) if string.rep and math.floor then return 'test:ok', 1 end end",
        )
        .expect("loads");
        let made = honest.craft(&craft::GridView::empty(2, 2), &["test:ok"]);
        assert_eq!(made, Ok(Some(("test:ok", 1))));
    }

    #[test]
    fn a_script_that_loops_forever_is_stopped_and_the_next_call_works() {
        let script = Script::load("loop", &fixture("loop")).expect("loads");
        let grid = craft::GridView::empty(2, 2);
        for _ in 0..2 {
            let error = script.craft(&grid, &[]).expect_err("must be stopped");
            assert_eq!(error.script, "loop", "the error names the script");
        }
        let other = Script::load("two_wheat", &fixture("two_wheat")).expect("loads");
        assert_eq!(other.craft(&grid, &["test:bread"]), Ok(None));
    }

    #[test]
    fn a_script_that_loops_forever_while_loading_is_stopped() {
        let error = Script::load("loop_on_load", &fixture("loop_on_load")).err();
        assert!(error.is_some(), "the load must fail, not hang");
    }

    #[test]
    fn a_script_that_takes_too_much_memory_is_stopped() {
        let script = Script::load("memory_hog", &fixture("memory_hog")).expect("loads");
        let result = script.craft(&craft::GridView::empty(2, 2), &[]);
        let error = result.expect_err("must be stopped");
        assert!(
            error.message.contains("memory"),
            "stopped by the memory limit, not by something else: {error}"
        );
    }

    #[test]
    fn a_script_that_is_not_valid_lua_gives_an_error() {
        assert!(Script::load("broken", "function craft(grid) end end end").is_err());
    }

    #[test]
    fn a_script_recipe_makes_its_output_from_the_grid() {
        let script = Script::load("two_wheat", &fixture("two_wheat")).expect("loads");
        let mut grid = craft::GridView::empty(3, 3);
        grid.put(0, 0, "test:wheat", None);
        grid.put(1, 0, "test:wheat", None);
        assert_eq!(
            script.craft(&grid, &["test:bread"]),
            Ok(Some(("test:bread", 3)))
        );
        grid.put(1, 0, "test:other", None);
        assert_eq!(script.craft(&grid, &["test:bread"]), Ok(None));
    }

    #[test]
    fn output_that_is_not_a_known_item_with_a_sane_count_gives_an_error() {
        let grid = craft::GridView::empty(2, 2);
        let cases = [
            "return 'test:unknown', 1",
            "return 'test:bread', 0",
            "return 'test:bread', -1",
            "return 'test:bread', 1000000",
            "return 'test:bread', 1.5",
            "return 5, 1",
            "return {}, 1",
            "return 'test:bread'",
        ];
        for body in cases {
            let script = Script::load("bad_output", &format!("function craft(grid) {body} end"))
                .expect("loads");
            assert!(
                script.craft(&grid, &["test:bread"]).is_err(),
                "`{body}` must be an error"
            );
        }
    }

    #[test]
    fn a_script_with_no_craft_function_makes_nothing() {
        let script = Script::load("empty", "local x = 1").expect("loads");
        assert_eq!(script.craft(&craft::GridView::empty(2, 2), &[]), Ok(None));
    }
}

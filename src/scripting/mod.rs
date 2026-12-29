//! Scripts written in Luau, which accepts Lua 5.1 syntax (issue 777, a spike).
//!
//! A script is untrusted (`AGENTS.md` rule 35). It runs in its own Lua state with only the
//! maths, string, table, UTF-8 and bit libraries, with its globals read-only, within the script
//! memory all scripts share ([`ScriptMemory`]) and with a budget of work for its load. A script
//! that fails, runs out of budget or asks for too much memory gives an error that names the
//! script and says why it was stopped ([`Stop`]); it never stops the game (rule 28).
//!
//! A script gives the same result every time and on every computer (`steady`).
//!
//! A definition script runs only while it is loaded: it defines content through the functions the
//! game gives it (`content`). A behaviour script is asked during play, each time within a budget of
//! its own: one that answers single questions through `behaviour`, one that says what creatures do
//! through `creature_behaviours`.

pub mod air;
pub mod appearing;
pub mod attacks;
pub mod behaviour;
pub mod birds;
pub mod block_changes;
pub mod breaking;
pub mod breaking_defs;
pub mod burning;
pub mod calling;
pub mod carrying;
pub mod content;
pub mod creature_behaviours;
pub mod creature_defs;
pub mod creature_life;
pub mod creatures;
pub mod crops;
pub mod daylight;
pub mod defs;
pub mod each_world;
pub mod falling;
pub mod falls;
pub mod fire;
pub mod fluids;
pub mod hits;
pub mod hunger;
pub mod leaf_decay;
mod measured;
pub mod place_defs;
pub mod poisoning;
mod power_sign;
pub mod returning;
pub mod sleeping;
pub mod smelting;
mod steady;
pub mod stopped;
pub mod using;
pub mod vanishing;
mod vein_defs;
pub mod world_rules;

use std::fmt;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use bevy::prelude::Resource;
use mlua::chunk::ChunkMode;
use mlua::{FromLuaMulti, Function, IntoLuaMulti, Lua, LuaOptions, StdLib, VmState};

/// How much work one load of a script, or one call of it, may do, in steps: the checks the Luau
/// interpreter makes at function calls and at the end of every loop pass. There is no
/// specification for this number yet; it is a first guess for the spike.
pub const WORK_BUDGET: u32 = 100_000;

/// How long the top level of a script may run, whatever its steps: those of a script made to be
/// slow can take seconds each. An honest script needs some milliseconds. Calls during play have no
/// such limit, as what comes of them must not depend on how fast the computer is.
const LOAD_TIME: Duration = Duration::from_secs(2);

/// The longest text of an error that is kept, in characters: a script writes its own.
const LONGEST_ERROR: usize = 1000;

/// Why a script was stopped or left out, first what depends most on the computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// The scripts together would have used more than the script memory.
    OutOfMemory,
    /// The script ran longer than its budget of work.
    OutOfTime,
    /// The script failed, or what it defined was not allowed.
    Error,
}

/// An error from a script, with the script's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptError {
    pub script: String,
    pub message: String,
    pub stop: Stop,
}

impl ScriptError {
    pub(crate) fn new(script: &str, message: impl fmt::Display) -> ScriptError {
        ScriptError {
            script: script.to_owned(),
            message: message.to_string().chars().take(LONGEST_ERROR).collect(),
            stop: Stop::Error,
        }
    }

    /// The error of the Lua error `error` in the script `name`, which had done `work`.
    fn from_lua(name: &str, error: &mlua::Error, work: &Work) -> ScriptError {
        let out_of_memory = error.chain().any(|cause| {
            matches!(
                cause.downcast_ref::<mlua::Error>(),
                Some(mlua::Error::MemoryError(_))
            )
        });
        let stop = if out_of_memory {
            Stop::OutOfMemory
        } else if work.is_over() {
            Stop::OutOfTime
        } else {
            Stop::Error
        };
        ScriptError {
            stop,
            ..ScriptError::new(name, error)
        }
    }
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "script `{}`: {}", self.script, self.message)
    }
}

impl std::error::Error for ScriptError {}

/// One MiB, 1024 times 1024 bytes, the unit of the script memory
/// (`game-mechanics/MISC.md`, Script memory).
pub const MIB: u64 = 1024 * 1024;

/// The script memory a new player starts with, in MiB.
pub const STARTING_SCRIPT_MEMORY: u32 = 256;

/// The memory all scripts may use together (`game-mechanics/MISC.md`, Script memory): one total
/// for the scripts of the base game and of every mod added up. A script that is loaded holds what
/// it uses until it is dropped; a script that loads may use what the others do not hold. Clones
/// share the same total.
#[derive(Debug, Clone)]
pub struct ScriptMemory(Arc<MemoryTotal>);

#[derive(Debug)]
struct MemoryTotal {
    limit: AtomicUsize,
    held: AtomicUsize,
}

impl ScriptMemory {
    /// A total of `limit` bytes, of which nothing is held.
    pub fn new(limit: usize) -> ScriptMemory {
        ScriptMemory(Arc::new(MemoryTotal {
            limit: AtomicUsize::new(limit),
            held: AtomicUsize::new(0),
        }))
    }

    /// The total the game's scripts share, which the script memory setting sets. It starts at
    /// the starting value of the setting.
    pub fn game() -> &'static ScriptMemory {
        /// The tests are many games in one process, which would stop each other's scripts.
        const GAMES: u64 = if cfg!(test) { 64 } else { 1 };
        static GAME: OnceLock<ScriptMemory> = OnceLock::new();
        GAME.get_or_init(|| {
            let of_one = u64::from(STARTING_SCRIPT_MEMORY) * MIB;
            ScriptMemory::new(bytes(GAMES * of_one))
        })
    }

    /// The total, in bytes.
    pub fn limit(&self) -> usize {
        self.0.limit.load(Ordering::Relaxed)
    }

    /// Sets the total to `limit` bytes. Scripts loaded from now on are held to it.
    pub fn set_limit(&self, limit: usize) {
        self.0.limit.store(limit, Ordering::Relaxed);
    }

    /// What the loaded scripts hold together, in bytes.
    pub fn used(&self) -> usize {
        self.0.held.load(Ordering::Relaxed)
    }

    /// What a script that loads now may use, in bytes: the total less what loaded scripts hold.
    fn available(&self) -> usize {
        self.limit().saturating_sub(self.used())
    }

    fn hold(&self, used: usize) {
        self.0.held.fetch_add(used, Ordering::Relaxed);
    }

    fn release(&self, used: usize) {
        let _ = self
            .0
            .held
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |held| {
                Some(held.saturating_sub(used))
            });
    }
}

/// The script memory the game's scripts are held to: [`ScriptMemory::game`] unless a test puts
/// in its own.
#[derive(Resource, Debug, Clone)]
pub struct ScriptMemoryInUse(pub ScriptMemory);

impl Default for ScriptMemoryInUse {
    fn default() -> Self {
        Self(ScriptMemory::game().clone())
    }
}

/// `count` bytes as a size in memory, the largest size where it does not fit.
pub fn bytes(count: u64) -> usize {
    usize::try_from(count).unwrap_or(usize::MAX)
}

/// The work a script does in one load or call, in steps. Clones count together.
#[derive(Debug, Clone, Default)]
struct Work(Arc<WorkDone>);

#[derive(Debug, Default)]
struct WorkDone {
    steps: AtomicU32,
    most: AtomicU32,
}

impl Work {
    /// A load or call begins that may do at most `most` steps.
    fn begin(&self, most: u32) {
        self.0.steps.store(0, Ordering::Relaxed);
        self.0.most.store(most, Ordering::Relaxed);
    }

    fn steps(&self) -> u32 {
        self.0.steps.load(Ordering::Relaxed)
    }

    fn is_over(&self) -> bool {
        self.steps() > self.0.most.load(Ordering::Relaxed)
    }

    /// Nothing more may be done.
    fn run_out(&self) {
        self.0.steps.store(u32::MAX, Ordering::Relaxed);
    }

    /// Does `steps` more; an error once that is more than it may do.
    fn spend(&self, steps: u32) -> mlua::Result<()> {
        // Only the thread that runs the script writes it.
        let done = self.steps().saturating_add(steps);
        self.0.steps.store(done, Ordering::Relaxed);
        if self.is_over() {
            return Err(mlua::Error::runtime("ran too long"));
        }
        Ok(())
    }
}

/// One loaded script with its own Lua state, so that it cannot see or change another script.
pub struct Script {
    name: String,
    /// The script's state, kept for as long as the script is loaded; what it used once it was
    /// loaded is `held`.
    state: Lua,
    /// The work its load or its last call has done.
    work: Work,
    memory: ScriptMemory,
    held: usize,
}

impl Drop for Script {
    fn drop(&mut self) {
        self.memory.release(self.held);
    }
}

impl Script {
    /// Calls the script's global function `function` with `args`, within the work budget.
    pub fn call<R: FromLuaMulti>(
        &self,
        function: &str,
        args: impl IntoLuaMulti,
    ) -> Result<R, ScriptError> {
        self.work.begin(WORK_BUDGET);
        let function: mlua::Result<Function> = self.state.globals().get(function);
        function
            .and_then(|function| function.call(args))
            .map_err(|error| ScriptError::from_lua(&self.name, &error, &self.work))
    }

    /// Runs `source`, the script `name`, in the state of this one, which it shares from then on.
    fn add(&self, name: &str, source: &str) -> Result<(), ScriptError> {
        run(&self.state, &self.work, name, source)
    }

    /// Notes what the script holds by now, and lets it take a `share`th of what is left of the
    /// script memory besides.
    fn settle(&mut self, share: usize) -> mlua::Result<()> {
        self.memory.release(self.held);
        self.held = self.state.used_memory();
        self.memory.hold(self.held);
        let more = self.memory.available() / share.max(1);
        self.state.set_memory_limit((self.held + more).max(1))?;
        Ok(())
    }

    /// An error of this script that the game found in what it gave.
    fn error(&self, message: &str) -> ScriptError {
        ScriptError::new(&self.name, message)
    }

    /// `points`, which `function` of the script gave, if they are health points to take or give.
    fn points(&self, function: &str, points: f32) -> Result<f32, ScriptError> {
        if !points.is_finite() || points < 0.0 {
            return Err(self.error(&format!("{function} gave no health points")));
        }
        Ok(points)
    }

    /// Loads `source` as the script `name`, within the game's script memory. The top level of
    /// the script runs once, within the work budget.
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
        Script::load_within(ScriptMemory::game(), name, source, setup)
    }

    /// Like [`Script::load_with`], within the script memory `memory`. A script that would take
    /// more than the others leave of it is stopped, with [`Stop::OutOfMemory`].
    pub fn load_within(
        memory: &ScriptMemory,
        name: &str,
        source: &str,
        setup: impl FnOnce(&Lua) -> mlua::Result<()>,
    ) -> Result<Script, ScriptError> {
        let work = Work::default();
        let fail = |error: mlua::Error| ScriptError::from_lua(name, &error, &work);
        let libraries = StdLib::MATH | StdLib::STRING | StdLib::TABLE | StdLib::UTF8 | StdLib::BIT;
        let lua = Lua::new_with(libraries, LuaOptions::default()).map_err(fail)?;
        // A limit of zero would be no limit at all; one byte stops the first allocation.
        lua.set_memory_limit(memory.available().max(1))
            .map_err(fail)?;
        steady::make_steady(&lua).map_err(fail)?;
        measured::measure(&lua, &work).map_err(fail)?;
        setup(&lua).map_err(fail)?;
        lua.sandbox(true).map_err(fail)?;
        run(&lua, &work, name, source)?;
        let held = lua.used_memory();
        memory.hold(held);
        Ok(Script {
            name: name.to_owned(),
            state: lua,
            work: work.clone(),
            memory: memory.clone(),
            held,
        })
    }
}

/// Runs the top level of `source`, the script `name`, in the state `lua`, within the work budget
/// and [`LOAD_TIME`].
fn run(lua: &Lua, work: &Work, name: &str, source: &str) -> Result<(), ScriptError> {
    let began = Instant::now();
    run_until(move || began.elapsed() > LOAD_TIME, lua, work, name, source)
}

/// Like [`run`], until `over`.
fn run_until(
    over: impl Fn() -> bool + Send + 'static,
    lua: &Lua,
    work: &Work,
    name: &str,
    source: &str,
) -> Result<(), ScriptError> {
    let fail = |error: mlua::Error| ScriptError::from_lua(name, &error, work);
    work.begin(WORK_BUDGET);
    // Only text: what is already compiled could not be looked through.
    let script = lua.load(source).set_name(name).set_mode(ChunkMode::Text);
    let run = script.into_function().map_err(fail)?;
    if let Some(refusal) = power_sign::refusal(source) {
        return Err(ScriptError::new(name, refusal));
    }
    let counted = work.clone();
    lua.set_interrupt(move |_| {
        // Looked at every time: one step can take long, and a script chooses how far a search
        // moves the count.
        if over() {
            counted.run_out();
        }
        counted.spend(1).map(|()| VmState::Continue)
    });
    let done = run.call::<()>(()).map_err(fail);
    let counted = work.clone();
    lua.set_interrupt(move |_| counted.spend(1).map(|()| VmState::Continue));
    done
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
        let loaded = Script::load("escape", &fixture("escape"));
        assert!(
            loaded.is_ok(),
            "no escape attempt may work: {:?}",
            loaded.err()
        );
    }

    #[test]
    fn a_script_cannot_change_what_another_script_sees() {
        let _vandal = Script::load(
            "vandal",
            "pcall(function() string.rep = nil; math.floor = nil end)",
        );
        let honest = Script::load(
            "honest",
            "if not (string.rep and math.floor) then error('changed') end",
        );
        assert!(honest.is_ok(), "{:?}", honest.err());
    }

    #[test]
    fn a_script_that_loops_forever_while_loading_is_stopped() {
        let error = Script::load("loop_on_load", &fixture("loop_on_load")).err();
        assert!(error.is_some(), "the load must fail, not hang");
        assert_eq!(error.map(|error| error.stop), Some(Stop::OutOfTime));
    }

    #[test]
    fn a_script_whose_time_is_over_is_stopped_whatever_it_has_done() {
        // PROTOCOL.md, Packs and scripts: a time limit per call.
        let lua = Lua::new();
        let work = Work::default();
        let few_steps = "for i = 1, 100 do end";
        let error = run_until(|| true, &lua, &work, "slow", few_steps).err();
        assert_eq!(error.map(|error| error.stop), Some(Stop::OutOfTime));
        assert_eq!(run(&lua, &work, "quick", few_steps), Ok(()));
    }

    #[test]
    fn a_script_cannot_step_past_the_look_at_its_time() {
        // The same rule. A search counts as many steps as the script likes, so it can choose
        // which counts the loop comes by.
        for steps in 0..16 {
            let lua = Lua::new();
            let work = Work::default();
            assert!(measured::measure(&lua, &work).is_ok());
            let source = format!(
                "local long, part = string.rep('a', 10000), string.rep('b', {steps})
                for i = 1, 100 do string.find(long, part, 1, true) end"
            );
            // Time is left at the first look and over at the next.
            let looked = AtomicU32::new(0);
            let over = move || looked.fetch_add(1, Ordering::Relaxed) > 0;
            let error = run_until(over, &lua, &work, "sly", &source).err();
            let stop = error.map(|error| error.stop);
            assert_eq!(stop, Some(Stop::OutOfTime), "{steps} steps at once");
        }
    }

    #[test]
    fn what_a_script_says_as_it_fails_is_kept_only_in_part() {
        let error = Script::load("loud", "error(string.rep('a', 1000000))").err();
        let length = error.map(|error| error.message.len());
        assert!(length.is_some_and(|length| length < 10_000), "{length:?}");
    }

    /// A script memory of `mib` MiB of its own, so that a test shares nothing with another.
    pub(crate) fn memory_of(mib: usize) -> ScriptMemory {
        ScriptMemory::new(mib * 1024 * 1024)
    }

    /// A script that keeps about `mib` MiB, in a global, for as long as it is loaded.
    pub(crate) fn keeping(mib: usize) -> String {
        // Each MiB is a string of its own, made in one piece, so that none is shared and little
        // is left over for the garbage collector.
        format!(
            "kept = {{}} for i = 1, {mib} do \
             kept[i] = string.rep(string.char(65 + i % 26, 65 + math.floor(i / 26)), 512 * 1024 - 32) \
             end"
        )
    }

    #[test]
    fn a_script_that_takes_too_much_memory_is_stopped() {
        let error =
            Script::load_within(&memory_of(16), "memory_hog", &fixture("memory_hog"), |_| {
                Ok(())
            })
            .err()
            .expect("must be stopped");
        assert_eq!(
            error.stop,
            Stop::OutOfMemory,
            "stopped by the memory limit, not by something else: {error}"
        );
    }

    #[test]
    fn the_script_memory_is_one_total_for_all_scripts_together() {
        // game-mechanics/MISC.md, Script memory: one total for all scripts, not a limit for each.
        let memory = memory_of(32);
        let first = Script::load_within(&memory, "first", &keeping(20), |_| Ok(()));
        assert!(first.is_ok(), "20 MiB fit in 32: {:?}", first.err());
        let second = Script::load_within(&memory, "second", &keeping(20), |_| Ok(()));
        assert_eq!(
            second.err().map(|error| error.stop),
            Some(Stop::OutOfMemory),
            "20 MiB more do not fit beside the first script's 20"
        );
        drop(first);
        let after = Script::load_within(&memory, "after", &keeping(20), |_| Ok(()));
        assert!(
            after.is_ok(),
            "what an unloaded script held is free again: {:?}",
            after.err()
        );
    }

    #[test]
    fn a_script_that_is_not_valid_lua_gives_an_error() {
        assert!(Script::load("broken", "function f() end end end").is_err());
    }
}

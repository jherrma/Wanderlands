//! What every script that says how a kind of block changes over time is built on (`AGENTS.md`
//! rule 62; `TOOLS.md`, Scripting: Blocks over time). Such a script gives a wait (`wait`) and is
//! asked again only when it is over, what the block becomes (`becomes`). In between the game counts,
//! so a block that waits calls no script.
//!
//! **The same everywhere.** A script reads the blocks as they were when the asking began, and draws
//! from the seed of the world, the place, the time and the name of its own stream. Nothing depends
//! on a clock or on a thread.
//!
//! **Limits** are counted in steps ([`super::Work`]), never in time: [`CALL_STEPS`] for one block and
//! [`TICK_STEPS`] for all that are asked about at once. The blocks left over then are asked about in
//! the next tick.

use std::cell::{Cell, RefCell};

use bevy::math::IVec3;
use mlua::{FromLuaMulti, Function, IntoLua, IntoLuaMulti, MultiValue, Table, Value};

use super::behaviour::Behaviour;
use super::content::bad;
use super::using::{number_states, states_of};
use super::{Script, ScriptError};
use crate::blocks::access::BlockAccess;
use crate::blocks::state::BlockStates;
use crate::worldgen::WorldSeed;

/// The steps one call may do.
const CALL_STEPS: u32 = 20_000;
/// The steps after which no more blocks are asked about at once.
const TICK_STEPS: u32 = 200_000;

/// The world a script reads, and what its draws come from besides the place.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    pub world: &'a dyn BlockAccess,
    pub seed: WorldSeed,
    /// The game tick, so that a block draws other numbers at another time.
    pub now: u64,
}

/// A script that says how a kind of block changes over time. Once it failed, the blocks stay as
/// they are.
pub struct BlockScript {
    script: Behaviour,
    /// The name of the stream its draws come from.
    draws: &'static str,
}

impl BlockScript {
    /// Loads `source` as the script `name`, whose draws come from the stream `draws`.
    pub fn load((name, source): (&str, &str), draws: &'static str) -> Self {
        Self {
            script: Behaviour::load(name, source),
            draws,
        }
    }

    /// Whether it failed, so that it is not asked any more.
    pub fn is_off(&self) -> bool {
        self.script.is_off()
    }

    /// What `function` of the script gives without being told anything, as `read` takes it: a rule
    /// that holds for every block. `None` once the script failed, whose error is given once.
    pub fn rule<A: FromLuaMulti, R>(
        &mut self,
        function: &str,
        read: impl FnOnce(A) -> mlua::Result<R>,
    ) -> Result<Option<R>, ScriptError> {
        self.script.ask(|script| {
            let given = script.call(function, ())?;
            read(given).map_err(|error| script.error(&format!("{function}: {error}")))
        })
    }

    /// How many ticks each block of `asks` waits, at least 1, or `None` for one that waits for
    /// nothing. Each comes with what else the script is told of it, which it must not be able to
    /// change. The answers are in the order of
    /// `asks`; those left over for the next tick are missing at the end. `None` once the script
    /// failed, whose error is given once.
    pub fn waits<F: IntoLuaMulti + PartialEq + Clone>(
        &mut self,
        around: Around,
        asks: impl IntoIterator<Item = (IVec3, F)>,
    ) -> Result<Option<Vec<Option<u32>>>, ScriptError> {
        self.ask("wait", around, asks, |_, ticks: Option<u32>| match ticks {
            Some(0) => Err(bad("wait gave no ticks")),
            ticks => Ok(ticks),
        })
    }

    /// The states each block of `asks` gets now that its wait is over, or `None` for one that
    /// stays as it is; otherwise like [`BlockScript::waits`]. A state the script does not name stays.
    pub fn becomes<F: IntoLuaMulti + PartialEq + Clone>(
        &mut self,
        around: Around,
        asks: impl IntoIterator<Item = (IVec3, F)>,
    ) -> Result<Option<Vec<Option<BlockStates>>>, ScriptError> {
        self.ask("becomes", around, asks, |pos, given: Option<Table>| {
            let Some(given) = given else {
                return Ok(None);
            };
            let id = around.world.block_id(pos);
            let changed = states_of(id.unwrap_or_default(), Some(given))?;
            let mut states = around.world.block_states(pos);
            for (name, value) in changed.iter() {
                states
                    .set(name, value)
                    .map_err(|error| bad(error.to_string()))?;
            }
            Ok(Some(states))
        })
    }

    fn ask<F: IntoLuaMulti + PartialEq + Clone, A: FromLuaMulti, R>(
        &mut self,
        function: &str,
        around: Around,
        asks: impl IntoIterator<Item = (IVec3, F)>,
        read: impl Fn(IVec3, A) -> mlua::Result<R>,
    ) -> Result<Option<Vec<R>>, ScriptError> {
        let mut asks = asks.into_iter().peekable();
        if asks.peek().is_none() {
            return Ok(Some(Vec::new()));
        }
        let draws = self.draws;
        self.script.ask(|script| {
            ask_all(script, function, (around, draws), asks, read)
                .map_err(|error| ScriptError::from_lua(&script.name, &error, &script.work))
        })
    }
}

/// Calls `function` of `script` for each of `asks`, until it has done all it may at once.
fn ask_all<F: IntoLuaMulti + PartialEq + Clone, A: FromLuaMulti, R>(
    script: &Script,
    function: &str,
    (around, draws): (Around, &str),
    asks: impl Iterator<Item = (IVec3, F)>,
    read: impl Fn(IVec3, A) -> mlua::Result<R>,
) -> mlua::Result<Vec<R>> {
    let Around { world, seed, now } = around;
    let (lua, work) = (&script.state, &script.work);
    let here = Cell::new(IVec3::ZERO);
    // The draws of the block asked about, once it makes one.
    let stream = RefCell::new(None);
    let near = |x: Option<i32>, y: Option<i32>, z: Option<i32>| {
        let to = IVec3::new(x.unwrap_or(0), y.unwrap_or(0), z.unwrap_or(0));
        here.get().saturating_add(to)
    };
    let below = |draw: u64, count: u32| {
        draw.checked_rem(u64::from(count))
            .ok_or_else(|| mlua::Error::runtime("a draw needs a number above 0"))
    };
    let mut answers = Vec::new();
    lua.scope(|scope| {
        let function: Function = lua.globals().get(function)?;
        let block = lua.create_table()?;
        type Way = (Option<i32>, Option<i32>, Option<i32>);
        block.raw_set(
            "id",
            scope.create_function(|lua, (_, (x, y, z)): (Value, Way)| {
                world
                    .block_id(near(x, y, z))
                    .map(|id| lua.create_string(id))
                    .transpose()
            })?,
        )?;
        block.raw_set(
            "state",
            scope.create_function(|lua, (_, name, (x, y, z)): (Value, String, Way)| {
                let pos = near(x, y, z);
                let states = world.block_states(pos);
                let numbers = number_states(world.block_id(pos));
                if let Some(state) = numbers.iter().find(|state| state.name == name) {
                    return state.of(&states).into_lua(lua);
                }
                states.get(&name).into_lua(lua)
            })?,
        )?;
        block.raw_set(
            "own_draw",
            scope.create_function(|_, (_, count): (Value, u32)| {
                let pos = here.get();
                let draw = seed.stream_at(draws, pos.x, pos.z).next_u64();
                below(draw ^ u64::from(pos.y as u32).rotate_left(29), count)
            })?,
        )?;
        block.raw_set(
            "draw",
            scope.create_function(|_, (_, count): (Value, u32)| {
                let mut stream = stream.borrow_mut();
                let stream =
                    stream.get_or_insert_with(|| seed.stream_of_block(draws, here.get(), now));
                below(stream.next_u64(), count)
            })?,
        )?;
        block.set_readonly(true);
        let mut steps = 0u32;
        let mut last: Option<(F, MultiValue)> = None;
        for (pos, facts) in asks {
            if steps >= TICK_STEPS {
                break;
            }
            here.set(pos);
            stream.take();
            work.begin(CALL_STEPS);
            // Blocks beside each other are often told the same, and making that
            // costs more than the call.
            let told = match last.take_if(|(same, _)| *same == facts) {
                Some((_, told)) => told,
                None => facts.clone().into_lua_multi(lua)?,
            };
            let answer = function.call((&block, told.clone()))?;
            last = Some((facts, told));
            answers.push(read(pos, answer)?);
            steps = steps.saturating_add(work.steps().max(1));
        }
        Ok(())
    })?;
    Ok(answers)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::items::stack::ItemStack;
    use crate::scripting::Stop;

    /// A world of a few blocks that nothing changes.
    #[derive(Default)]
    struct Blocks(HashMap<IVec3, (&'static str, BlockStates)>);

    impl BlockAccess for Blocks {
        fn block_id(&self, pos: IVec3) -> Option<&str> {
            self.0.get(&pos).map(|(id, _)| *id)
        }
        fn block_states(&self, pos: IVec3) -> BlockStates {
            let block = self.0.get(&pos);
            block.map(|(_, states)| states.clone()).unwrap_or_default()
        }
        fn holds(&self, _pos: IVec3) -> bool {
            true
        }
        fn remove_block(&mut self, _pos: IVec3) -> bool {
            false
        }
        fn put_block(&mut self, _pos: IVec3, _id: &str) -> bool {
            false
        }
        fn drop_item(&mut self, _pos: IVec3, _stack: ItemStack) {}
    }

    const AT: IVec3 = IVec3::new(-3, 65, 8);

    fn script(source: &str) -> BlockScript {
        BlockScript::load(("test", source), "test")
    }

    fn around(world: &Blocks, seed: u64, now: u64) -> Around<'_> {
        Around {
            world,
            seed: WorldSeed::chosen(seed),
            now,
        }
    }

    fn at(places: &[IVec3]) -> impl Iterator<Item = (IVec3, ())> + '_ {
        places.iter().map(|&pos| (pos, ()))
    }

    #[test]
    fn a_script_reads_a_block_and_those_near_it_and_changes_only_the_states_it_names() {
        let mut world = Blocks::default();
        let states = |all: &[(&str, &str)]| {
            let mut states = BlockStates::new();
            for (name, value) in all {
                assert_eq!(states.set(name, value), Ok(()));
            }
            states
        };
        let crop = states(&[("growth_stage", "3"), ("other", "kept")]);
        world.0.insert(AT, ("wanderlands:block:wheat_crop", crop));
        let soil = ("wanderlands:block:tilled_dirt", states(&[("wet", "yes")]));
        world.0.insert(AT - IVec3::Y, soil);
        let mut script = script(
            "function becomes(block)
               assert(block:id() == 'wanderlands:block:wheat_crop')
               assert(block:id(0, -1, 0) == 'wanderlands:block:tilled_dirt')
               assert(block:state('wet', 0, -1, 0) == 'yes')
               assert(block:id(0, 1, 0) == nil and block:state('wet', 0, 1, 0) == nil)
               return { growth_stage = block:state('growth_stage') + 1 }
             end",
        );
        let given = script.becomes(around(&world, 1, 0), at(&[AT]));
        let grown = states(&[("growth_stage", "4"), ("other", "kept")]);
        assert_eq!(given, Ok(Some(vec![Some(grown)])));
    }

    #[test]
    fn draws_follow_from_the_seed_the_place_and_the_time_whatever_else_is_asked() {
        // AGENTS.md rule 27.
        let world = Blocks::default();
        let source = |draw: &str| format!("function wait(block) return 1 + {draw} end");
        let draws = |draw: &str, seed, now, places: &[IVec3]| {
            let given = script(&source(draw)).waits(around(&world, seed, now), at(places));
            given.ok().flatten().unwrap_or_default()
        };
        let places: Vec<IVec3> = (0..20).map(|y| AT + IVec3::new(y % 3, y, 0)).collect();
        let backwards: Vec<IVec3> = places.iter().rev().copied().collect();
        for (draw, changes_with_time) in [
            ("block:draw(1000000) + block:draw(1000000)", true),
            ("block:own_draw(1000000)", false),
        ] {
            let first = draws(draw, 7, 5, &places);
            let mut turned = draws(draw, 7, 5, &backwards);
            turned.reverse();
            assert_eq!(first, turned, "{draw}: in another order");
            let mut distinct = first.clone();
            distinct.sort_unstable();
            distinct.dedup();
            assert!(distinct.len() > 15, "{draw}: other places, other numbers");
            assert_ne!(first, draws(draw, 8, 5, &places), "{draw}: another seed");
            let later = draws(draw, 7, 6, &places);
            assert_eq!(first != later, changes_with_time, "{draw}: another time");
        }
    }

    #[test]
    fn blocks_left_over_once_enough_was_done_are_missing_at_the_end() {
        let world = Blocks::default();
        let places = vec![AT; 100];
        let mut busy = script("function wait() for i = 1, 15000 do end return 3 end");
        let given = busy.waits(around(&world, 1, 0), at(&places));
        let given = given.ok().flatten().unwrap_or_default();
        assert!((1..100).contains(&given.len()), "{} answers", given.len());
        assert!(given.iter().all(|&wait| wait == Some(3)));
    }

    #[test]
    fn a_script_that_never_ends_or_draws_wrongly_is_stopped() {
        // AGENTS.md rules 28 and 35.
        let world = Blocks::default();
        for (source, stop) in [
            ("function wait() while true do end end", Stop::OutOfTime),
            ("function wait(b) return b:draw(0) end", Stop::Error),
            ("function wait(b) return b:own_draw(-1) end", Stop::Error),
            ("function wait(b) b.memory = 1 return 1 end", Stop::Error),
            ("function wait() return 1.5 end", Stop::Error),
        ] {
            let mut script = script(source);
            let given = script.waits(around(&world, 1, 0), at(&[AT]));
            assert_eq!(given.map_err(|error| error.stop), Err(stop), "{source}");
            assert!(script.is_off(), "{source}");
        }
    }
}

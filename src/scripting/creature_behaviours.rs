//! The behaviours of creatures that scripts decide (issue #1255). A script names a behaviour with
//! `behaviour(name, { before_move = function(me) ... end })`. In every tick the game calls it for
//! each creature that nothing more important keeps busy. The script reads how the creature is,
//! may ask the game something, and says what it wants; `crate::creatures::minds` carries that out.
//!
//! **The same everywhere.** The creatures are shared out over [`PARTS`] parts by their numbers,
//! however many processor cores there are. Each part has a Lua state of its own and goes through
//! its creatures in the order of their numbers, so the parts can run at the same time on any
//! number of threads and give the same. No script can change anything that another one sees in the
//! same tick, and the draws of a creature are its own ([`CreatureDraws::of_its_own`]).
//!
//! **Limits** are counted in steps ([`super::Work`]), never in time: [`CALL_STEPS`] for one call and
//! [`PART_STEPS`] for a part in a tick, after which the creatures left over keep what they wanted
//! and are asked first in the next tick.
//!
//! **Failures.** A behaviour that fails or runs too long is off from then on, in every part, and
//! its error is given once.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

use bevy::prelude::*;
use bevy::tasks::ComputeTaskPool;
use mlua::{Function, Lua, Table};

use super::{Script, ScriptError, ScriptMemory};
use crate::assets::built_in::BuiltIn;
use crate::creatures::Number;
use crate::creatures::draws::{CreatureDraws, Draws};
use crate::creatures::kinds::CreatureKind;
use crate::creatures::ways::{Goal, Progress};

/// Into how many parts the creatures are shared out. Another number changes nothing but which
/// creatures are left over once a part has done all it may.
const PARTS: usize = 8;
/// The steps one call of a behaviour may do.
const CALL_STEPS: u32 = 20_000;
/// The steps after which a part asks no more creatures in a tick.
const PART_STEPS: u32 = 50_000;
/// The steps a look for a place to stand counts as.
const PLACE_STEPS: u32 = 200;
/// With fewer creatures than this one thread asks them all: sharing out would cost more.
const FEW: usize = 64;

/// Run in the state of every part before its script: what a behaviour script calls, and the
/// functions by which the game calls it.
const FRAME: &str = r##"
local host, asked, closed
local order, known, memories = {}, {}, {}

local function is_asked(me)
  if me ~= asked then
    error("a creature can be asked and told something only while its behaviour is called", 3)
  end
end

local methods = {}
function methods.whole(me, least, most)
  is_asked(me)
  return host.whole(least, most)
end
function methods.number(me, least, most)
  is_asked(me)
  return host.number(least, most)
end
function methods.place_to_stand(me, x, y, z)
  is_asked(me)
  return host.place_to_stand(x, y, z)
end
function methods.go(me, x, y, z, speed, within)
  is_asked(me)
  host.go(x, y, z, speed, within or 0)
end
function methods.stop(me)
  is_asked(me)
  host.stop()
end
function methods.stand_at_ease(me)
  is_asked(me)
  host.stand_at_ease()
end
table.freeze(methods)

local creature = table.freeze({
  __index = methods,
  __newindex = function()
    error("what a creature remembers goes into its memory", 2)
  end,
  __metatable = false,
})

function behaviour(name, its)
  if closed then
    error("a behaviour can only be named while the script is loaded", 2)
  end
  if type(name) ~= "string" or not string.find(name, "^[a-z_]+$") then
    error("the name of a behaviour is made of small letters and _", 2)
  end
  if type(its) ~= "table" or type(its.before_move) ~= "function" then
    error("the behaviour " .. name .. " has no function before_move", 2)
  end
  for _, other in order do
    if other.name == name then
      error("the behaviour " .. name .. " is there already", 2)
    end
  end
  table.insert(order, { name = name, before_move = its.before_move })
  table.insert(memories, {})
end

-- What the game calls.
return {
  -- No more behaviours can be named from now on.
  close = function()
    closed = true
  end,
  -- The names of the behaviours so far.
  names = function()
    local names = {}
    for i, it in order do
      names[i] = it.name
    end
    return names
  end,
  begin = function(functions)
    host = functions
  end,
  -- How the creature `number` is now.
  now = function(number, kind, x, y, z, moved_x, moved_z, home_x, home_z, way, tamed, yaw,
      hurt_x, hurt_y, hurt_z)
    local me = known[number]
    if not me then
      me = setmetatable({ kind = kind }, creature)
      known[number] = me
    end
    rawset(me, "x", x)
    rawset(me, "y", y)
    rawset(me, "z", z)
    rawset(me, "moved_x", moved_x)
    rawset(me, "moved_z", moved_z)
    rawset(me, "home_x", home_x)
    rawset(me, "home_z", home_z)
    rawset(me, "way", way)
    rawset(me, "tamed", tamed)
    rawset(me, "yaw", yaw)
    rawset(me, "hurt_x", hurt_x)
    rawset(me, "hurt_y", hurt_y)
    rawset(me, "hurt_z", hurt_z)
  end,
  -- Asks the behaviour `i` about the creature `number`: whether it is busy with it.
  ask = function(i, number)
    local me, all = known[number], memories[i]
    rawset(me, "memory", all[number] or {})
    asked = me
    local busy = order[i].before_move(me)
    asked = nil
    if type(me.memory) ~= "table" then
      error("the memory of a creature is a table")
    end
    all[number] = me.memory
    return busy == true
  end,
  -- The creature `number` forgets what it kept for the behaviours from `i` on.
  forget = function(i, number)
    for at = i, #order do
      memories[at][number] = nil
    end
  end,
  gone = function(number)
    known[number] = nil
    for _, all in memories do
      all[number] = nil
    end
  end,
}
"##;

/// A creature as its behaviours see it.
#[derive(Debug, Clone, Copy)]
pub struct Asked {
    pub number: Number,
    pub kind: &'static CreatureKind,
    pub place: Vec3,
    /// How far it got in the last tick, across the ground.
    pub moved: Vec2,
    pub home: Vec2,
    /// How its way to its goal stands, if it has one.
    pub way: Option<Progress>,
    pub tamed: bool,
    /// The way it looks, in radians.
    pub yaw: f32,
    /// Where an attack came from that hurt it since the last tick.
    pub hurt_from: Option<Vec3>,
    /// Whether something keeps it busy that no script decides: then it forgets what it kept for
    /// its behaviours.
    pub busy: bool,
}

/// What a creature wants after its behaviours were asked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wish {
    /// Which of the creatures asked, by its place in the list.
    pub who: usize,
    /// Where it wants to go from now on, `Some(None)` for nowhere; `None` if that stays as it is.
    pub goal: Option<Option<Goal>>,
    /// Whether it stands and nothing holds its mind, so that it may feed and look about.
    pub at_ease: bool,
    /// Whether a behaviour keeps it busy.
    pub busy: bool,
}

/// What came of asking.
#[derive(Debug, Default, PartialEq)]
pub struct Answers {
    /// In the order of the numbers of the creatures.
    pub wishes: Vec<Wish>,
    /// The errors of the behaviours that are off from now on, each given once.
    pub stopped: Vec<ScriptError>,
}

/// Where the creature with this place in the list could stand near a place, if anywhere.
pub type PlaceToStand<'a> = dyn Fn(usize, Vec3) -> Option<Vec3> + Sync + 'a;

/// What the behaviours are asked about.
#[derive(Clone, Copy)]
pub struct Asking<'a> {
    /// The creatures, in the order of their numbers.
    pub creatures: &'a [Asked],
    pub draws: &'a CreatureDraws,
    pub place_to_stand: &'a PlaceToStand<'a>,
}

/// The behaviour scripts during play. They are loaded when the first creature is to be asked, and
/// what creatures remember ends with the player's stay in the world.
#[derive(Resource)]
pub struct Behaviours {
    /// The scripts, as (name, source), the most important one first.
    sources: Vec<(String, String)>,
    memory: ScriptMemory,
    /// None before the first creature is asked, and none at all if the script did not load.
    parts: Option<Vec<Part>>,
    /// Which behaviours are off.
    off: HashSet<usize>,
}

impl Default for Behaviours {
    fn default() -> Self {
        Self::of(BuiltIn::CREATURE_SCRIPTS, ScriptMemory::game().clone())
    }
}

impl Behaviours {
    fn of(sources: &[(&str, &str)], memory: ScriptMemory) -> Self {
        Self {
            sources: sources
                .iter()
                .map(|(name, source)| ((*name).to_owned(), (*source).to_owned()))
                .collect(),
            memory,
            parts: None,
            off: HashSet::new(),
        }
    }

    /// Asks the behaviours of every creature what it wants in this tick.
    pub fn ask(&mut self, asking: Asking) -> Answers {
        self.ask_on(asking, ComputeTaskPool::try_get().map(|pool| &**pool))
    }

    fn ask_on(&mut self, asking: Asking, pool: Option<&bevy::tasks::TaskPool>) -> Answers {
        if asking.creatures.is_empty() {
            return Answers::default();
        }
        let mut answers = Answers::default();
        if self.parts.is_none() {
            let parts = (0..PARTS).map(|_| Part::load(&self.memory, &self.sources));
            self.parts = Some(parts.collect::<Result<_, _>>().unwrap_or_else(|error| {
                answers.stopped.push(error);
                Vec::new()
            }));
        }
        let parts = self.parts.as_mut().map_or(&mut [][..], Vec::as_mut_slice);
        let mut own: [Vec<usize>; PARTS] = Default::default();
        for (who, asked) in asking.creatures.iter().enumerate() {
            own[(asked.number.value() % PARTS as u64) as usize].push(who);
        }
        // One after another, so that what each may take does not hang on which is first.
        for part in &mut *parts {
            if let Err(error) = part.script.settle(PARTS) {
                warn!("a script's memory limit stays as it was: {error}");
            }
        }
        let shares = parts.iter_mut().zip(&own);
        let off = &self.off;
        let given: Vec<Given> = match pool {
            Some(pool) if asking.creatures.len() >= FEW => pool.scope(|scope| {
                for (part, own) in shares {
                    scope.spawn(async move { part.ask(asking, own, off) });
                }
            }),
            _ => shares
                .map(|(part, own)| part.ask(asking, own, off))
                .collect(),
        };
        let mut failed: Vec<Failure> = Vec::new();
        for given in given {
            answers.wishes.extend(given.wishes);
            failed.extend(given.failed);
        }
        answers.wishes.sort_by_key(|wish| wish.who);
        // Of each behaviour the failure of the lowest number is told.
        failed.sort_by_key(|failure| (failure.who, failure.behaviours.start));
        for failure in failed {
            let before = self.off.len();
            self.off.extend(failure.behaviours);
            if self.off.len() > before {
                answers.stopped.push(failure.error);
            }
        }
        answers
    }

    /// Forgets the creatures that are no longer there. `there` gives the numbers of all that are.
    pub fn keep_only(&mut self, count: usize, there: impl Iterator<Item = Number>) {
        let parts = self.parts.as_mut().map_or(&mut [][..], Vec::as_mut_slice);
        let known: usize = parts.iter().map(|part| part.known.len()).sum();
        // Those that are gone are few: they wait until there are more of them than of others.
        if known <= 2 * count {
            return;
        }
        let there: HashSet<Number> = there.collect();
        for part in parts {
            part.keep_only(&there);
        }
    }
}

/// What a part gave in a tick.
#[derive(Default)]
struct Given {
    wishes: Vec<Wish>,
    failed: Vec<Failure>,
}

/// Behaviours that failed for the creature `who`: one, or all of them at once.
struct Failure {
    who: usize,
    behaviours: Range<usize>,
    error: ScriptError,
}

/// One of the parts the creatures are shared out over.
struct Part {
    script: Script,
    /// The behaviours, the most important one first.
    behaviours: Vec<Named>,
    frame: Frame,
    /// The tables that tell the script about the kinds of creatures.
    kinds: HashMap<&'static str, Table>,
    /// The creatures its state knows, and whether it remembers something for them.
    known: HashMap<Number, bool>,
    /// The first creature that was left over in the last tick.
    left_over: Option<Number>,
    /// Where the attacks came from that creatures left over do not know of yet.
    untold: HashMap<Number, Vec3>,
}

/// A behaviour: its name and that of its script.
struct Named {
    name: String,
    script: String,
}

/// The functions of [`FRAME`] the game calls.
struct Frame {
    begin: Function,
    now: Function,
    ask: Function,
    forget: Function,
    gone: Function,
}

/// The stream of draws of a behaviour, in which creature draws from it.
#[derive(Clone, Copy)]
struct Whose<'a> {
    name: &'a str,
    number: Number,
}

impl Part {
    /// A part with the scripts `sources`, all in one state.
    fn load(memory: &ScriptMemory, sources: &[(String, String)]) -> Result<Self, ScriptError> {
        let Some(((first, source), others)) = sources.split_first() else {
            return Err(ScriptError::new("", "there is no behaviour script"));
        };
        let mut frame = None;
        let script = Script::load_within(memory, first, source, |lua| {
            frame = Some(lua.load(FRAME).set_name("behaviours").eval::<Table>()?);
            Ok(())
        })?;
        let fail = |error: mlua::Error| ScriptError::from_lua(first, &error, &script.work);
        let frame = frame.ok_or_else(|| ScriptError::new(first, "no frame"))?;
        let get = |function: &str| frame.get::<Function>(function).map_err(fail);
        let names = get("names")?;
        let mut behaviours: Vec<Named> = Vec::new();
        let mut note = |script: &str| {
            let all: Vec<String> = names.call(()).map_err(fail)?;
            let its = all.into_iter().skip(behaviours.len());
            let its: Vec<Named> = its
                .map(|name| Named {
                    name,
                    script: script.to_owned(),
                })
                .collect();
            behaviours.extend(its);
            Ok(())
        };
        note(first)?;
        for (name, source) in others {
            script.add(name, source)?;
            note(name)?;
        }
        get("close")?.call::<()>(()).map_err(fail)?;
        let frame = Frame {
            begin: get("begin")?,
            now: get("now")?,
            ask: get("ask")?,
            forget: get("forget")?,
            gone: get("gone")?,
        };
        Ok(Self {
            script,
            behaviours,
            frame,
            kinds: HashMap::new(),
            known: HashMap::new(),
            left_over: None,
            untold: HashMap::new(),
        })
    }

    /// Asks about the creatures `own`, by their places in the list, those left over first.
    fn ask(&mut self, asking: Asking, own: &[usize], off: &HashSet<usize>) -> Given {
        let mut given = Given::default();
        if own.is_empty() {
            return given;
        }
        if let Err(error) = self.ask_all(asking, own, off, &mut given) {
            // The frame itself failed, as when no memory is left: nothing works any more.
            let error = ScriptError::from_lua(&self.script.name, &error, &self.script.work);
            given.failed.push(Failure {
                who: own[0],
                behaviours: 0..self.behaviours.len(),
                error,
            });
        }
        given
    }

    fn ask_all(
        &mut self,
        asking: Asking,
        own: &[usize],
        off: &HashSet<usize>,
        given: &mut Given,
    ) -> mlua::Result<()> {
        let Self {
            script,
            behaviours,
            frame,
            kinds,
            known,
            left_over,
            untold,
        } = self;
        let (lua, work) = (&script.state, &script.work);
        let start = left_over.take().map_or(0, |first| {
            own.partition_point(|&who| asking.creatures[who].number < first)
        });
        let (later, first) = own.split_at(start.min(own.len()));
        let who = Cell::new(own[0]);
        let whose = RefCell::new(Whose {
            name: "",
            number: asking.creatures[own[0]].number,
        });
        let draws: RefCell<Option<Draws>> = RefCell::new(None);
        let wish: RefCell<Option<Wish>> = RefCell::new(None);
        let draw = |least: f64, most: f64, one: &dyn Fn(&mut Draws) -> mlua::Result<f64>| {
            if !(least.is_finite() && most.is_finite() && least <= most) {
                return Err(mlua::Error::runtime(
                    "a draw needs a least and a most number",
                ));
            }
            let mut draws = draws.borrow_mut();
            let its = draws.get_or_insert_with(|| {
                let Whose { name, number } = *whose.borrow();
                asking
                    .draws
                    .of_its_own(&format!("creatures/{name}"), number)
            });
            one(its)
        };
        let wants = |change: &dyn Fn(&mut Wish)| {
            if let Some(wish) = wish.borrow_mut().as_mut() {
                change(wish);
            }
        };
        lua.scope(|scope| {
            let host = lua.create_table()?;
            host.raw_set(
                "whole",
                scope.create_function(|_, (least, most): (u32, u32)| {
                    draw(least.into(), most.into(), &|draws| {
                        Ok(draws.between((least, most)).into())
                    })
                })?,
            )?;
            host.raw_set(
                "number",
                scope.create_function(|_, (least, most): (f64, f64)| {
                    draw(least, most, &|draws| {
                        Ok(draws.share() * (most - least) + least)
                    })
                })?,
            )?;
            host.raw_set(
                "place_to_stand",
                scope.create_function(|_, (x, y, z): (f64, f64, f64)| {
                    work.spend(PLACE_STEPS)?;
                    let near = place(x, y, z)?;
                    let found = (asking.place_to_stand)(who.get(), near);
                    Ok(found.map_or((None, None, None), |at| {
                        (Some(at.x), Some(at.y), Some(at.z))
                    }))
                })?,
            )?;
            host.raw_set(
                "go",
                scope.create_function(
                    |_, (x, y, z, speed, within): (f64, f64, f64, f64, f64)| {
                        let place = place(x, y, z)?;
                        let (speed, within) = (speed as f32, within as f32);
                        if !(speed > 0.0 && speed.is_finite() && within >= 0.0) {
                            return Err(mlua::Error::runtime(
                                "go needs a speed above 0 and a distance of 0 or more",
                            ));
                        }
                        let goal = Goal {
                            place,
                            speed,
                            within,
                        };
                        wants(&|wish| wish.goal = Some(Some(goal)));
                        Ok(())
                    },
                )?,
            )?;
            host.raw_set(
                "stop",
                scope.create_function(|_, ()| {
                    wants(&|wish| wish.goal = Some(None));
                    Ok(())
                })?,
            )?;
            host.raw_set(
                "stand_at_ease",
                scope.create_function(|_, ()| {
                    wants(&|wish| wish.at_ease = true);
                    Ok(())
                })?,
            )?;
            work.begin(CALL_STEPS);
            frame.begin.call::<()>(host)?;

            let mut done = 0_u32;
            let mut failed: HashSet<usize> = HashSet::new();
            for &creature in first.iter().chain(later) {
                let asked = &asking.creatures[creature];
                let number = asked.number.value();
                if asked.busy {
                    untold.remove(&asked.number);
                    if let Some(remembers) = known.get_mut(&asked.number).filter(|it| **it) {
                        *remembers = false;
                        work.begin(CALL_STEPS);
                        frame.forget.call::<()>((1, number))?;
                    }
                    continue;
                }
                if done >= PART_STEPS {
                    left_over.get_or_insert(asked.number);
                    if let Some(from) = asked.hurt_from {
                        untold.insert(asked.number, from);
                    }
                    continue;
                }
                work.begin(CALL_STEPS);
                let kind = match kinds.get(asked.kind.id) {
                    Some(kind) => kind.clone(),
                    None => {
                        let kind = kind_table(lua, asked.kind)?;
                        kinds.insert(asked.kind.id, kind.clone());
                        kind
                    }
                };
                let way = asked.way.map(|way| match way {
                    Progress::OnTheWay => "going",
                    Progress::Arrived => "arrived",
                    Progress::NoWay => "none",
                });
                let earlier = untold.remove(&asked.number);
                let hurt_from = asked.hurt_from.or(earlier);
                known.insert(asked.number, true);
                frame.now.call::<()>((
                    number,
                    kind,
                    asked.place.x,
                    asked.place.y,
                    asked.place.z,
                    asked.moved.x,
                    asked.moved.y,
                    asked.home.x,
                    asked.home.y,
                    way,
                    asked.tamed,
                    asked.yaw,
                    hurt_from.map(|from| from.x),
                    hurt_from.map(|from| from.y),
                    hurt_from.map(|from| from.z),
                ))?;
                who.set(creature);
                let nothing = Wish {
                    who: creature,
                    goal: None,
                    at_ease: false,
                    busy: false,
                };
                let mut wanted = nothing;
                for (behaviour, Named { name, script }) in behaviours.iter().enumerate() {
                    if off.contains(&behaviour) || failed.contains(&behaviour) {
                        continue;
                    }
                    *whose.borrow_mut() = Whose {
                        name,
                        number: asked.number,
                    };
                    *draws.borrow_mut() = None;
                    *wish.borrow_mut() = Some(wanted);
                    work.begin(CALL_STEPS);
                    let busy = frame.ask.call::<bool>((behaviour + 1, number));
                    done = done.saturating_add(work.steps());
                    match busy {
                        Ok(busy) => {
                            wanted = wish.borrow_mut().take().unwrap_or(nothing);
                            wanted.busy = busy;
                            if busy {
                                frame.forget.call::<()>((behaviour + 2, number))?;
                                break;
                            }
                        }
                        Err(error) => {
                            failed.insert(behaviour);
                            given.failed.push(Failure {
                                who: creature,
                                behaviours: behaviour..behaviour + 1,
                                error: ScriptError::from_lua(script, &error, work),
                            });
                        }
                    }
                }
                given.wishes.push(wanted);
            }
            Ok(())
        })
    }

    fn keep_only(&mut self, there: &HashSet<Number>) {
        self.untold.retain(|number, _| there.contains(number));
        let gone = &self.frame.gone;
        self.known.retain(|number, _| {
            // One that cannot be forgotten only takes memory.
            there.contains(number) || gone.call::<()>(number.value()).is_err()
        });
    }
}

/// The place a script named.
fn place(x: f64, y: f64, z: f64) -> mlua::Result<Vec3> {
    let place = Vec3::new(x as f32, y as f32, z as f32);
    if place.is_finite() {
        Ok(place)
    } else {
        Err(mlua::Error::runtime("a place is made of three numbers"))
    }
}

/// What a script reads of `kind`; it cannot change it.
fn kind_table(lua: &Lua, kind: &CreatureKind) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    table.raw_set("id", kind.id)?;
    table.raw_set("swims", kind.swims)?;
    table.raw_set("wanders", kind.wanders)?;
    table.raw_set("area", kind.area)?;
    table.raw_set("flees", kind.flees)?;
    table.set_readonly(true);
    Ok(table)
}

#[cfg(test)]
impl Behaviours {
    /// Those of the script `source`, for a test.
    pub(crate) fn test(source: &str) -> Self {
        Self::of(&[("test", source)], ScriptMemory::new(64 * 1024 * 1024))
    }

    /// For how many creatures a script keeps something.
    pub(crate) fn known(&self) -> usize {
        self.parts
            .iter()
            .flatten()
            .map(|part| part.known.len())
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use bevy::tasks::TaskPoolBuilder;

    use super::*;
    use crate::creatures::kinds::COW;
    use crate::scripting::Stop;
    use crate::worldgen::WorldSeed;

    /// `count` cows, the one of number n at x = n.
    fn cows(count: u64) -> Vec<Asked> {
        (0..count)
            .map(|number| Asked {
                number: Number::test(number),
                kind: *COW,
                place: Vec3::X * number as f32,
                moved: Vec2::ZERO,
                home: Vec2::ZERO,
                way: None,
                tamed: false,
                yaw: 0.0,
                hurt_from: None,
                busy: false,
            })
            .collect()
    }

    fn ask(behaviours: &mut Behaviours, creatures: &[Asked]) -> Answers {
        ask_with(behaviours, creatures, None)
    }

    fn ask_with(
        behaviours: &mut Behaviours,
        creatures: &[Asked],
        pool: Option<&bevy::tasks::TaskPool>,
    ) -> Answers {
        let asking = Asking {
            creatures,
            draws: &CreatureDraws::of(WorldSeed::chosen(7)),
            place_to_stand: &|_, near| Some(near + Vec3::Y),
        };
        behaviours.ask_on(asking, pool)
    }

    /// A behaviour that does `what`.
    fn doing(what: &str) -> Behaviours {
        Behaviours::test(&format!(
            "behaviour('test', {{ before_move = function(me) {what} end }})"
        ))
    }

    /// The numbers of the cows that have a wish to go somewhere.
    fn go(answers: &Answers) -> Vec<usize> {
        let going = |wish: &&Wish| matches!(wish.goal, Some(Some(_)));
        answers
            .wishes
            .iter()
            .filter(going)
            .map(|wish| wish.who)
            .collect()
    }

    #[test]
    fn what_creatures_want_does_not_hang_on_the_number_of_threads() {
        // AGENTS.md rule 27.
        let script = "
            local memory = me.memory
            memory.ticks = (memory.ticks or 0) + me:whole(1, 6)
            local x, y, z = me:place_to_stand(me.x, me:number(0, 9), memory.ticks)
            me:go(x, y, z, 1 + me:number(0, 1))
            for _ = 1, me:whole(0, 9000) do end -- Some are left over.
            return true";
        let cows = cows(400);
        let run = |threads: Option<usize>| -> Vec<Answers> {
            let pool = threads.map(|n| TaskPoolBuilder::new().num_threads(n).build());
            let mut behaviours = doing(script);
            let mut tick = || ask_with(&mut behaviours, &cows, pool.as_ref());
            (0..6).map(|_| tick()).collect()
        };
        let alone = run(None);
        assert!(alone.iter().all(|answers| answers.stopped.is_empty()));
        let asked = |answers: &Answers| (1..400).contains(&answers.wishes.len());
        assert!(alone.iter().all(asked), "some are asked and some left over");
        let in_order = |answers: &Answers| answers.wishes.is_sorted_by_key(|wish| wish.who);
        assert!(alone.iter().all(in_order), "in the order of the numbers");
        for threads in [1, 3, 8] {
            assert!(run(Some(threads)) == alone, "{threads} threads");
        }
    }

    #[test]
    fn a_behaviour_that_fails_is_told_once_and_is_off_and_its_wish_is_dropped() {
        let mut behaviours = doing(
            "me:go(1, 2, 3, 1)
             if me.x == 9 or me.x == 12 then error('oh no') end
             return true",
        );
        let first = ask(&mut behaviours, &cows(16));
        // Cow 9 is asked in one part, 12 in another.
        assert!(!go(&first).contains(&9) && !go(&first).contains(&12));
        assert!(go(&first).contains(&0) && go(&first).contains(&1));
        assert_eq!(first.stopped.len(), 1, "{:?}", first.stopped);
        assert!(first.stopped[0].message.contains("oh no"));
        assert_eq!(first.stopped[0].script, "test");
        let second = ask(&mut behaviours, &cows(16));
        assert_eq!(second.stopped, []);
        assert!(go(&second).is_empty());
        assert!(second.wishes.iter().all(|wish| !wish.busy));
    }

    #[test]
    fn another_behaviour_goes_on_after_one_failed() {
        let mut behaviours = Behaviours::test(
            "behaviour('bad', { before_move = function(me) error('oh no') end })
             behaviour('good', { before_move = function(me) me:go(1, 2, 3, 1) return true end })",
        );
        assert_eq!(ask(&mut behaviours, &cows(1)).stopped.len(), 1);
        let after = ask(&mut behaviours, &cows(1));
        assert_eq!((go(&after), after.stopped), (vec![0], vec![]));
    }

    #[test]
    fn a_script_that_does_not_load_is_told_once_and_the_creatures_do_nothing() {
        let mut behaviours = Behaviours::test("behaviour('test', {})");
        assert_eq!(ask(&mut behaviours, &cows(3)).stopped.len(), 1);
        assert_eq!(ask(&mut behaviours, &cows(3)), Answers::default());
    }

    #[test]
    fn a_call_that_does_too_much_is_stopped_even_if_it_catches_that() {
        // The questions it asks the game count as well.
        for what in [
            "while true do end",
            "pcall(function() while true do end end) return true",
            "for _ = 1, 150 do me:place_to_stand(0, 0, 0) end return true",
        ] {
            let answers = ask(&mut doing(what), &cows(1));
            let stops: Vec<_> = answers.stopped.iter().map(|error| error.stop).collect();
            assert_eq!(stops, [Stop::OutOfTime], "{what}");
        }
        let few = "for _ = 1, 50 do me:place_to_stand(0, 0, 0) end return true";
        assert_eq!(ask(&mut doing(few), &cows(1)).stopped, []);
    }

    #[test]
    fn creatures_left_over_in_a_tick_are_asked_first_in_the_next() {
        // All of one part; each does a good part of what the part may in a tick.
        let of_one_part: Vec<Asked> = cows(80).into_iter().step_by(PARTS).collect();
        let mut behaviours = doing("for _ = 1, 15000 do end me:go(1, 2, 3, 1) return true");
        let mut asked = Vec::new();
        for _ in 0..10 {
            let now = go(&ask(&mut behaviours, &of_one_part));
            assert!(!now.is_empty() && now.len() < of_one_part.len(), "{now:?}");
            asked.extend(now);
        }
        for who in 0..of_one_part.len() {
            let times = asked.iter().filter(|&&it| it == who).count();
            assert!(times >= 2, "creature {who} was asked {times} times");
        }
    }

    #[test]
    fn wishes_and_questions_without_sense_stop_the_behaviour() {
        for what in [
            "me:go(0/0, 0, 0, 1)",
            "me:go(1e300, 0, 0, 1)",
            "me:go(0, 0, 0, 0)",
            "me:go(0, 0, 0, 0/0)",
            "me:go(0, 0, 0, math.huge)",
            "me:go(0, 0, 0, 1, -1)",
            "me:go(0, 0, 0, 1, 0/0)",
            "me:go('a', 0, 0, 1)",
            "me:go()",
            "me.go({}, 0, 0, 0, 1)",
            "me:whole(5, 2)",
            "me:whole(-1, 2)",
            "me:number(0, math.huge)",
            "me:number(0/0, 1)",
            "me:place_to_stand(0/0, 0, 0)",
            "me.speed = 3",
            "me.kind.wanders = 3",
            "me.memory = 3",
            "behaviour('late', { before_move = function() end })",
        ] {
            let answers = ask(&mut doing(&format!("{what} return true")), &cows(1));
            assert_eq!(answers.stopped.len(), 1, "{what}");
            assert!(answers.wishes.iter().all(|wish| wish.goal.is_none()));
        }
    }

    #[test]
    fn a_creature_can_only_be_told_something_while_it_is_asked() {
        let mut behaviours = Behaviours::test(
            "local kept
             behaviour('test', { before_move = function(me)
                 if kept and kept ~= me then kept:go(1, 2, 3, 1) end
                 kept = me
                 return true
             end })",
        );
        let of_one_part: Vec<Asked> = cows(16).into_iter().step_by(PARTS).collect();
        let answers = ask(&mut behaviours, &of_one_part);
        assert_eq!((answers.stopped.len(), go(&answers)), (1, vec![]));
    }

    #[test]
    fn a_creature_remembers_until_something_keeps_it_busy_or_it_is_gone() {
        // Goes to x = how many times it was asked.
        let mut behaviours = doing(
            "me.memory.times = (me.memory.times or 0) + 1
             me:go(me.memory.times, 0, 0, 1)
             return true",
        );
        let mut cow = cows(1);
        let times = |behaviours: &mut Behaviours, cow: &[Asked]| {
            let wish = ask(behaviours, cow)
                .wishes
                .first()
                .and_then(|wish| wish.goal);
            wish.flatten().map(|goal| goal.place.x)
        };
        assert_eq!(times(&mut behaviours, &cow), Some(1.0));
        assert_eq!(times(&mut behaviours, &cow), Some(2.0));
        cow[0].busy = true;
        assert_eq!(times(&mut behaviours, &cow), None, "it is not asked");
        cow[0].busy = false;
        assert_eq!(times(&mut behaviours, &cow), Some(1.0));
        behaviours.keep_only(1, [Number::test(0)].into_iter());
        assert_eq!(times(&mut behaviours, &cow), Some(2.0), "it is still there");
        behaviours.keep_only(0, std::iter::empty());
        assert_eq!(behaviours.known(), 0);
        assert_eq!(times(&mut behaviours, &cow), Some(1.0));
    }

    #[test]
    fn a_behaviour_that_is_busy_makes_the_less_important_ones_forget() {
        // The second one goes to x = how many times it was asked.
        let mut behaviours = Behaviours::test(
            "behaviour('first', { before_move = function(me) return me.tamed end })
             behaviour('second', { before_move = function(me)
                 me.memory.times = (me.memory.times or 0) + 1
                 me:go(me.memory.times, 0, 0, 1)
                 return true
             end })",
        );
        let mut cow = cows(1);
        let mut seen = Vec::new();
        for tamed in [false, false, true, false] {
            cow[0].tamed = tamed;
            let goal = ask(&mut behaviours, &cow).wishes[0].goal.flatten();
            seen.push(goal.map(|goal| goal.place.x));
        }
        assert_eq!(seen, [Some(1.0), Some(2.0), None, Some(1.0)]);
    }

    #[test]
    fn a_creature_left_over_as_it_was_hurt_is_told_of_that_later() {
        // Each goes to where it was hurt from; nobody but the last one was.
        let mut creatures: Vec<Asked> = cows(80).into_iter().step_by(PARTS).collect();
        let last = creatures.len() - 1;
        creatures[last].hurt_from = Some(Vec3::new(5.0, 6.0, 7.0));
        let mut behaviours = doing(
            "for _ = 1, 15000 do end
             if me.hurt_x then me:go(me.hurt_x, me.hurt_y, me.hurt_z, 1) end
             return true",
        );
        assert!(
            go(&ask(&mut behaviours, &creatures)).is_empty(),
            "left over"
        );
        creatures[last].hurt_from = None;
        let mut told = Vec::new();
        for _ in 0..10 {
            let wishes = ask(&mut behaviours, &creatures).wishes;
            let goals = wishes.iter().filter_map(|wish| wish.goal.flatten());
            told.extend(goals.map(|goal| goal.place));
        }
        assert_eq!(told, [Vec3::new(5.0, 6.0, 7.0)], "once");
    }

    #[test]
    fn the_error_of_a_behaviour_names_its_script_among_several() {
        let sources = [
            (
                "one",
                "behaviour('good', { before_move = function() return false end })",
            ),
            (
                "two",
                "behaviour('bad', { before_move = function() error('oh no') end })",
            ),
        ];
        let memory = ScriptMemory::new(64 * 1024 * 1024);
        let stopped = ask(&mut Behaviours::of(&sources, memory), &cows(1)).stopped;
        let scripts: Vec<&str> = stopped.iter().map(|error| error.script.as_str()).collect();
        assert_eq!(scripts, ["two"]);
    }
}

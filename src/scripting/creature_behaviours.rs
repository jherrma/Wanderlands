//! The behaviours of creatures that scripts decide (issue #1255). A script names a behaviour with
//! `behaviour(name, { is_for = function(kind) ... end, before_move = function(me) ... end })`. In
//! every tick the game calls it for each creature of a kind it is for that nothing more important
//! keeps busy. The script reads how the creature is, may ask the game something, and says what it
//! wants; `crate::creatures::minds` carries that out.
//!
//! **The same everywhere.** The creatures are shared out over [`PARTS`] parts by their numbers,
//! however many processor cores there are. Each part has a Lua state of its own and goes through
//! its creatures in the order of their numbers, so the parts can run at the same time on any
//! number of threads and give the same. No script can change anything that another one sees in the
//! same tick, and the draws of a creature are its own ([`CreatureDraws::of_its_own`]).
//!
//! **Limits** are counted in steps ([`super::Work`]), never in time: [`CALL_STEPS`] for one call and
//! [`PART_STEPS`] for a part in a round ([`Round`]) of a tick, after which the creatures left over
//! keep what they wanted and are asked first in the next tick.
//!
//! **Failures.** A behaviour that fails or runs too long is off from then on, in every part, and
//! its error is given once.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use bevy::prelude::*;
use bevy::tasks::ComputeTaskPool;
use mlua::{Function, Lua, Table, Value};

use super::{Script, ScriptError, ScriptMemory};
use crate::assets::built_in::BuiltIn;
use crate::creatures::Number;
use crate::creatures::draws::{CreatureDraws, Draws};
use crate::creatures::hunting::Hunt;
use crate::creatures::kinds::CreatureKind;
use crate::creatures::ways::{Goal, Progress};
use crate::creatures::wolves::{Fight, Foe};

/// Into how many parts the creatures are shared out. Another number changes nothing but which
/// creatures are left over once a part has done all it may.
const PARTS: usize = 8;
/// The steps one call of a behaviour may do.
const CALL_STEPS: u32 = 20_000;
/// The steps after which a part asks no more creatures in a round of a tick.
const PART_STEPS: u32 = 50_000;
/// The steps a look for a place to stand counts as.
const PLACE_STEPS: u32 = 200;
/// The steps a look at the blocks between two places, or below one, counts as.
const LOOK_STEPS: u32 = 100;
/// With fewer creatures than this one thread asks them all: sharing out would cost more.
const FEW: usize = 64;

/// Run in the state of every part before its script: what a behaviour script calls, and the
/// functions by which the game calls it.
const FRAME: &str = r##"
-- By which number the game knows each of its functions.
local IS = ...
local host, asked, closed
local order, known, memories = {}, {}, {}
-- What the scripts asked for in this round: it is the same for every creature.
local players, others

local function is_asked(me)
  if me ~= asked then
    error("a creature can be asked and told something only while its behaviour is called", 3)
  end
end

local methods = {}
function methods.whole(me, least, most)
  is_asked(me)
  return host(IS.whole, least, most)
end
function methods.number(me, least, most)
  is_asked(me)
  return host(IS.number, least, most)
end
function methods.place_to_stand(me, x, y, z)
  is_asked(me)
  return host(IS.place_to_stand, x, y, z)
end
function methods.go(me, x, y, z, speed, within)
  is_asked(me)
  host(IS.go, x, y, z, speed, within or 0)
end
function methods.stop(me)
  is_asked(me)
  host(IS.stop)
end
function methods.stand_at_ease(me)
  is_asked(me)
  host(IS.stand_at_ease)
end
function methods.players(me)
  is_asked(me)
  if not players then
    players = {}
    for i = 1, host(IS.players) do
      local x, y, z, dead, creative, id = host(IS.player, i)
      players[i] = table.freeze({
        player = i, id = id, x = x, y = y, z = z, dead = dead, creative = creative,
      })
    end
    table.freeze(players)
  end
  return players
end
function methods.owner(me)
  is_asked(me)
  return me:players()[host(IS.owner) or 0]
end
function methods.creature(me, number)
  -- Asked for each of many foes: a call more for each would cost.
  if me ~= asked then
    is_asked(me)
  end
  local other = others[number]
  if other == nil then
    local x, y, z, tamed = host(IS.creature, number)
    other = x and table.freeze({ creature = number, x = x, y = y, z = z, tamed = tamed })
    others[number] = other or false
  end
  return other or nil
end
function methods.sees(me, player, farthest)
  is_asked(me)
  return host(IS.sees, player.player, farthest)
end
function methods.reaches(me, other)
  is_asked(me)
  return host(IS.reaches, other.creature)
end
function methods.ground_below(me, x, y, z)
  is_asked(me)
  return host(IS.ground_below, x, y, z)
end
function methods.hunt(me, player, speed, shoots)
  is_asked(me)
  return host(IS.hunt, player.player, speed, shoots and 1 or nil)
end
function methods.search(me)
  is_asked(me)
  host(IS.search)
end
function methods.fight(me, foe, speed, shoots)
  is_asked(me)
  return host(IS.fight, foe.player, foe.creature, speed, shoots and 1 or nil)
end
function methods.hold(me)
  is_asked(me)
  host(IS.hold)
end
function methods.face(me, x, z)
  is_asked(me)
  host(IS.face, x, z)
end
function methods.turn(me, by)
  is_asked(me)
  host(IS.turn, by)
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
  if its.is_for ~= nil and type(its.is_for) ~= "function" then
    error("is_for of the behaviour " .. name .. " is not a function", 2)
  end
  for _, other in order do
    if other.name == name then
      error("the behaviour " .. name .. " is there already", 2)
    end
  end
  table.insert(order, { name = name, is_for = its.is_for, before_move = its.before_move })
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
  -- A round begins.
  begin = function(its_host)
    host, players, others = its_host, nil, {}
  end,
  -- Whether the behaviour `i` is for creatures of `kind`.
  is_for = function(i, kind)
    local is_for = order[i].is_for
    return not is_for or not not is_for(kind)
  end,
  -- How the creature `number` is now.
  now = function(number, kind, x, y, z, moved_x, moved_z, home_x, home_z, way, tamed, yaw,
      sits, laughing)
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
    rawset(me, "sits", sits)
    rawset(me, "laughing", laughing)
  end,
  -- What happened to the creature `number`, or that nothing did after something had.
  news = function(number, hurt_x, hurt_y, hurt_z, hit_x, hit_y, hit_z, hit_by, attacker,
      foes)
    local me = known[number]
    rawset(me, "hurt_x", hurt_x)
    rawset(me, "hurt_y", hurt_y)
    rawset(me, "hurt_z", hurt_z)
    rawset(me, "hit_x", hit_x)
    rawset(me, "hit_y", hit_y)
    rawset(me, "hit_z", hit_z)
    rawset(me, "hit_by", hit_by)
    rawset(me, "attacker", attacker)
    rawset(me, "foes", foes)
  end,
  -- Asks the behaviour `i` about the creature `number`: whether it is busy with it. Then it
  -- forgets what it kept for the less important ones.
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
    if busy ~= true then
      return false
    end
    for at = i + 1, #order do
      memories[at][number] = nil
    end
    return true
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
    /// Whether it is tamed and sits.
    pub sits: bool,
    /// Whether it laughs before its blast.
    pub laughing: bool,
    /// The way it looks, in radians.
    pub yaw: f32,
    pub news: News,
}

/// What happened to a creature since the last tick.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct News {
    /// Where the last attack came from that hurt it.
    pub hurt_from: Option<Vec3>,
    /// Where the player stood who hit it.
    pub hit_from: Option<Vec3>,
    pub hit_by: Option<Entity>,
    /// The creature that attacked it last.
    pub attacker: Option<Number>,
}

impl News {
    /// These and the `earlier` ones the creature was not told of.
    fn after(self, earlier: News) -> News {
        News {
            hurt_from: self.hurt_from.or(earlier.hurt_from),
            hit_from: self.hit_from.or(earlier.hit_from),
            hit_by: self.hit_by.or(earlier.hit_by),
            attacker: self.attacker.or(earlier.attacker),
        }
    }
}

/// A player as the behaviours see them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerNow {
    pub id: Entity,
    pub feet: Vec3,
    /// Whether they are dead and wait to return.
    pub dead: bool,
    pub creative: bool,
}

/// Another creature as the behaviours see it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OtherNow {
    pub feet: Vec3,
    pub tamed: bool,
}

/// Whom a behaviour names: a player by their place in the list, or a creature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whom {
    Player(usize),
    Creature(Number),
}

/// How a creature goes for a foe in this tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chase {
    pub foe: Foe,
    /// The way it turns to face them.
    pub face: Option<f32>,
    /// The direction in which it has to shoot to hit them, if it shoots and has a clear line of
    /// flight.
    pub aim: Option<Vec3>,
    /// The place on the ground where they are, and how near to it is enough.
    pub place: Vec3,
    pub within: f32,
}

/// Whom a creature is after.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum After {
    Nobody,
    /// Whoever it was after before.
    AsBefore,
    /// It hunts a player, whom it may not see.
    Hunts(Hunt),
    Fights(Fight),
}

/// What a creature wants after its behaviours were asked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wish {
    /// Which of the creatures asked, by its place in the list.
    pub who: usize,
    /// Where it wants to go from now on, `Some(None)` for nowhere; `None` if that stays as it is.
    pub goal: Option<Option<Goal>>,
    /// Whether it looks for a way to that goal anew; if not it keeps to its way as long as the
    /// goal is near its end.
    pub anew: bool,
    pub after: After,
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

/// What the game finds out for the behaviours. `who` is the place of a creature in the list of
/// those asked.
pub trait Surroundings: Sync {
    /// Where `who` could stand near a place, if anywhere.
    fn place_to_stand(&self, who: usize, near: Vec3) -> Option<Vec3>;
    /// The place on the ground below a player who is at `place`; that place where there is none.
    fn ground_below(&self, place: Vec3) -> Vec3;
    /// The players in the world.
    fn players(&self) -> &[PlayerNow];
    /// The player that `who`, which is tamed, belongs to, by their place in the list.
    fn owner(&self, who: usize) -> Option<usize>;
    /// The creature `number`, if it is alive and its surroundings are loaded.
    fn creature(&self, number: Number) -> Option<OtherNow>;
    /// Whether `who` sees a player who is at most `farthest` blocks away.
    fn sees(&self, who: usize, player: usize, farthest: f32) -> bool;
    /// Whether `who` is near enough to strike `other`, with no block between them.
    fn reaches(&self, who: usize, other: Number) -> bool;
    /// How `who` goes for `foe`, with a look for a line of flight if it `shoots`.
    fn chase(&self, who: usize, foe: Whom, shoots: bool) -> Option<Chase>;
    /// The way `who` turns to face the place (x, z).
    fn facing(&self, who: usize, place: Vec2) -> Option<f32>;
}

/// The creatures are asked in two rounds in each tick, as those that defend themselves or their
/// player have to know whom those that hunt attack in the same tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Round {
    /// Those of the kinds that hunt.
    Hunters,
    /// All others.
    Others,
}

/// What the behaviours are asked about.
#[derive(Clone, Copy)]
pub struct Asking<'a> {
    pub round: Round,
    /// The creatures, in the order of their numbers.
    pub creatures: &'a [Asked],
    /// The creatures that players hit or that attacked a player since the last tick, in the order
    /// in which they did.
    pub foes: &'a [Number],
    /// None only where the creatures of this world got no seed.
    pub draws: Option<&'a CreatureDraws>,
    pub around: &'a dyn Surroundings,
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
    kinds: HashMap<&'static str, Arc<KindNow>>,
    /// The creatures its state knows, and whether it was told news of them the last time.
    known: HashMap<Number, bool>,
    /// The first creature that was left over in each round of the last tick.
    left_over: [Option<Number>; 2],
    /// What creatures left over do not know of yet: their news and the foes of their player.
    untold: HashMap<Number, (News, Vec<Number>)>,
}

/// A kind of creatures as a part knows it.
struct KindNow {
    /// The table that tells the script about it.
    table: Table,
    /// The behaviours that are for it.
    behaviours: Vec<usize>,
}

/// A behaviour: its name and that of its script.
struct Named {
    name: String,
    script: String,
}

/// The functions of [`FRAME`] the game calls.
struct Frame {
    begin: Function,
    is_for: Function,
    now: Function,
    news: Function,
    ask: Function,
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
            let numbers = lua.create_table()?;
            for (at, (name, _)) in (1..).zip(HostCall::ALL) {
                numbers.raw_set(name, at)?;
            }
            let load = lua.load(FRAME).set_name("behaviours");
            frame = Some(load.call::<Table>(numbers)?);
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
            is_for: get("is_for")?,
            now: get("now")?,
            news: get("news")?,
            ask: get("ask")?,
            gone: get("gone")?,
        };
        Ok(Self {
            script,
            behaviours,
            frame,
            kinds: HashMap::new(),
            known: HashMap::new(),
            left_over: [None; 2],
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
        let left_over = &mut left_over[asking.round as usize];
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
            let all = asking
                .draws
                .ok_or_else(|| mlua::Error::runtime("the creatures of this world have no seed"))?;
            let mut draws = draws.borrow_mut();
            let its = draws.get_or_insert_with(|| {
                let Whose { name, number } = *whose.borrow();
                all.of_its_own(&format!("creatures/{name}"), number)
            });
            one(its)
        };
        let wants = |change: &dyn Fn(&mut Wish)| {
            if let Some(wish) = wish.borrow_mut().as_mut() {
                change(wish);
            }
        };
        // Goes for `foe`; gives where they are.
        let chase = |foe: Whom, speed: f64, shoots: bool, after: &dyn Fn(Chase) -> After| {
            work.spend(LOOK_STEPS)?;
            let chase = asking.around.chase(who.get(), foe, shoots);
            let chase = chase.ok_or_else(|| mlua::Error::runtime("that one is not there"))?;
            let goal = goal(chase.place, speed, chase.within)?;
            wants(&|wish| {
                wish.goal = Some(Some(goal));
                wish.anew = false;
                wish.after = after(chase);
            });
            Ok(three(chase.place))
        };
        // Changes the hunt it is on.
        let turns = |change: &dyn Fn(&mut Hunt)| {
            let mut wish = wish.borrow_mut();
            let Some(After::Hunts(hunt)) = wish.as_mut().map(|wish| &mut wish.after) else {
                return Err(mlua::Error::runtime("only one that searches turns"));
            };
            change(hunt);
            Ok(())
        };
        // One function for all of it: with more than some ten of them in a scope, making them and
        // every call from the script takes several times as long.
        let host = |_: &Lua, (call, a, b, c, d, e): HostArgs| -> mlua::Result<Values> {
            let nothing = || Ok(Values::default());
            let call = usize::from(call).checked_sub(1);
            let call = call.and_then(|call| HostCall::ALL.get(call));
            let Some((_, call)) = call else {
                return Err(mlua::Error::runtime("the game has no such function"));
            };
            match call {
                HostCall::Whole => {
                    let (least, most): (u32, u32) = (whole(a)?, whole(b)?);
                    let drawn = draw(least.into(), most.into(), &|draws| {
                        Ok(draws.between((least, most)).into())
                    })?;
                    Ok(one(Value::Number(drawn)))
                }
                HostCall::Number => {
                    let (least, most) = (given_number(a)?, given_number(b)?);
                    let drawn = draw(least, most, &|draws| {
                        Ok(draws.share() * (most - least) + least)
                    })?;
                    Ok(one(Value::Number(drawn)))
                }
                HostCall::PlaceToStand => {
                    work.spend(PLACE_STEPS)?;
                    let near = place(a, b, c)?;
                    let found = asking.around.place_to_stand(who.get(), near);
                    Ok(found.map_or_else(Values::default, three))
                }
                HostCall::GroundBelow => {
                    work.spend(LOOK_STEPS)?;
                    Ok(three(asking.around.ground_below(place(a, b, c)?)))
                }
                HostCall::Players => {
                    let count = asking.around.players().len();
                    Ok(one(Value::Number(count as f64)))
                }
                HostCall::Player => {
                    let now = asking.around.players().get(player(a)?).copied();
                    let now = now.ok_or_else(|| mlua::Error::runtime("there is no such player"))?;
                    let (x, y, z, ..) = three(now.feet);
                    let is = |is| Some(Value::Boolean(is));
                    let id = Some(Value::Number(id_number(now.id)));
                    Ok((x, y, z, is(now.dead), is(now.creative), id))
                }
                HostCall::Owner => {
                    let owner = asking.around.owner(who.get());
                    Ok(
                        owner
                            .map_or_else(Values::default, |at| one(Value::Number((at + 1) as f64))),
                    )
                }
                HostCall::Creature => {
                    let Some(other) = asking.around.creature(number(a)?) else {
                        return nothing();
                    };
                    let (x, y, z, ..) = three(other.feet);
                    Ok((x, y, z, Some(Value::Boolean(other.tamed)), None, None))
                }
                HostCall::Sees => {
                    work.spend(LOOK_STEPS)?;
                    let farthest = given_number(b)? as f32;
                    let sees = asking.around.sees(who.get(), player(a)?, farthest);
                    Ok(one(Value::Boolean(sees)))
                }
                HostCall::Reaches => {
                    work.spend(LOOK_STEPS)?;
                    let reaches = asking.around.reaches(who.get(), number(a)?);
                    Ok(one(Value::Boolean(reaches)))
                }
                HostCall::Go => {
                    let within = given_number(e)? as f32;
                    let goal = goal(place(a, b, c)?, given_number(d)?, within)?;
                    wants(&|wish| {
                        wish.goal = Some(Some(goal));
                        wish.anew = true;
                    });
                    nothing()
                }
                HostCall::Stop => {
                    wants(&|wish| wish.goal = Some(None));
                    nothing()
                }
                HostCall::StandAtEase => {
                    wants(&|wish| wish.at_ease = true);
                    nothing()
                }
                HostCall::Hunt => {
                    let foe = Whom::Player(player(a)?);
                    chase(foe, given_number(b)?, c.is_some(), &|chase| {
                        After::Hunts(Hunt::after(chase))
                    })
                }
                HostCall::Fight => {
                    let foe = match a {
                        Some(_) => Whom::Player(player(a)?),
                        None => Whom::Creature(number(b)?),
                    };
                    chase(foe, given_number(c)?, d.is_some(), &|chase| {
                        After::Fights(Fight::of(chase))
                    })
                }
                HostCall::Search => {
                    wants(&|wish| wish.after = After::Hunts(Hunt::searching()));
                    nothing()
                }
                HostCall::Hold => {
                    wants(&|wish| wish.after = After::AsBefore);
                    nothing()
                }
                HostCall::Face => {
                    let to = place(a, Some(0.0), b)?;
                    let yaw = asking.around.facing(who.get(), to.xz());
                    turns(&|hunt| hunt.face_at_once(yaw))?;
                    nothing()
                }
                HostCall::Turn => {
                    let by = given_number(a)?;
                    if !by.is_finite() {
                        return Err(mlua::Error::runtime("a turn is a number"));
                    }
                    let yaw = asking.creatures[who.get()].yaw + by as f32;
                    turns(&|hunt| hunt.face(yaw))?;
                    nothing()
                }
            }
        };
        lua.scope(|scope| {
            let host = scope.create_function(host)?;
            work.begin(CALL_STEPS);
            frame.begin.call::<()>(host)?;

            let mut done = 0_u32;
            let mut failed: HashSet<usize> = HashSet::new();
            let mut foes: Option<Table> = None;
            for &creature in first.iter().chain(later) {
                let asked = &asking.creatures[creature];
                let number = asked.number.value();
                let nothing = Wish {
                    who: creature,
                    goal: None,
                    anew: false,
                    after: After::Nobody,
                    at_ease: false,
                    busy: false,
                };
                let its_foes = if asked.tamed { asking.foes } else { &[] };
                if done >= PART_STEPS {
                    left_over.get_or_insert(asked.number);
                    if asked.news != News::default() || !its_foes.is_empty() {
                        let (news, foes) = untold.entry(asked.number).or_default();
                        *news = asked.news.after(*news);
                        foes.extend(its_foes);
                    }
                    continue;
                }
                work.begin(CALL_STEPS);
                let kind = match kinds.get(asked.kind.id) {
                    Some(kind) => Arc::clone(kind),
                    None => {
                        let table = kind_table(lua, asked.kind)?;
                        let mut its = Vec::new();
                        for (at, Named { script, .. }) in behaviours.iter().enumerate() {
                            work.begin(CALL_STEPS);
                            match frame.is_for.call::<bool>((at + 1, &table)) {
                                Ok(true) => its.push(at),
                                Ok(false) => {}
                                Err(error) => {
                                    failed.insert(at);
                                    given.failed.push(Failure {
                                        who: creature,
                                        behaviours: at..at + 1,
                                        error: ScriptError::from_lua(script, &error, work),
                                    });
                                }
                            }
                        }
                        let kind = Arc::new(KindNow {
                            table,
                            behaviours: its,
                        });
                        kinds.insert(asked.kind.id, Arc::clone(&kind));
                        kind
                    }
                };
                if kind.behaviours.is_empty() {
                    given.wishes.push(nothing);
                    continue;
                }
                work.begin(CALL_STEPS);
                let way = asked.way.map(|way| match way {
                    Progress::OnTheWay => "going",
                    Progress::Arrived => "arrived",
                    Progress::NoWay => "none",
                });
                frame.now.call::<()>((
                    number,
                    &kind.table,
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
                    asked.sits,
                    asked.laughing,
                ))?;
                let (earlier, earlier_foes) = untold.remove(&asked.number).unwrap_or_default();
                let news = asked.news.after(earlier);
                let has_news =
                    news != News::default() || !its_foes.is_empty() || !earlier_foes.is_empty();
                let had_news = known.insert(asked.number, has_news);
                if has_news || had_news == Some(true) {
                    let its_foes = if earlier_foes.is_empty() {
                        if foes.is_none() && !its_foes.is_empty() {
                            foes = Some(number_table(lua, its_foes)?);
                        }
                        foes.clone().filter(|_| !its_foes.is_empty())
                    } else {
                        let all: Vec<Number> =
                            earlier_foes.iter().chain(its_foes).copied().collect();
                        Some(number_table(lua, &all)?)
                    };
                    frame.news.call::<()>((
                        number,
                        news.hurt_from.map(|from| from.x),
                        news.hurt_from.map(|from| from.y),
                        news.hurt_from.map(|from| from.z),
                        news.hit_from.map(|from| from.x),
                        news.hit_from.map(|from| from.y),
                        news.hit_from.map(|from| from.z),
                        news.hit_by.map(id_number),
                        news.attacker.map(Number::value),
                        its_foes,
                    ))?;
                }
                who.set(creature);
                let mut wanted = nothing;
                for &behaviour in &kind.behaviours {
                    let Named { name, script } = &behaviours[behaviour];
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

/// What a behaviour asks the game or wants of it, with up to five numbers.
#[derive(Clone, Copy)]
enum HostCall {
    Whole,
    Number,
    PlaceToStand,
    GroundBelow,
    Players,
    Player,
    Owner,
    Creature,
    Sees,
    Reaches,
    Go,
    Stop,
    StandAtEase,
    Hunt,
    Fight,
    Search,
    Hold,
    Face,
    Turn,
}

impl HostCall {
    /// All of them, with their names in [`FRAME`].
    const ALL: [(&'static str, HostCall); 19] = [
        ("whole", HostCall::Whole),
        ("number", HostCall::Number),
        ("place_to_stand", HostCall::PlaceToStand),
        ("ground_below", HostCall::GroundBelow),
        ("players", HostCall::Players),
        ("player", HostCall::Player),
        ("owner", HostCall::Owner),
        ("creature", HostCall::Creature),
        ("sees", HostCall::Sees),
        ("reaches", HostCall::Reaches),
        ("go", HostCall::Go),
        ("stop", HostCall::Stop),
        ("stand_at_ease", HostCall::StandAtEase),
        ("hunt", HostCall::Hunt),
        ("fight", HostCall::Fight),
        ("search", HostCall::Search),
        ("hold", HostCall::Hold),
        ("face", HostCall::Face),
        ("turn", HostCall::Turn),
    ];
}

/// Which call it is, by its place in [`HostCall::ALL`] from 1 on, and its numbers.
type HostArgs = (
    u8,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
);

/// What a call gives: up to six values.
type Values = (
    Option<Value>,
    Option<Value>,
    Option<Value>,
    Option<Value>,
    Option<Value>,
    Option<Value>,
);

/// The number by which a script tells a player from the others and knows them again.
fn id_number(player: Entity) -> f64 {
    player.to_bits() as f64
}

fn one(value: Value) -> Values {
    (Some(value), None, None, None, None, None)
}

fn three(place: Vec3) -> Values {
    let [x, y, z] = place.to_array().map(|at| Some(Value::Number(at.into())));
    (x, y, z, None, None, None)
}

fn given_number(number: Option<f64>) -> mlua::Result<f64> {
    number.ok_or_else(|| mlua::Error::runtime("a number is missing"))
}

/// A whole number a script gave, not below 0.
fn whole<T: TryFrom<u64>>(number: Option<f64>) -> mlua::Result<T> {
    let number = given_number(number)?;
    // Up to 2^53 every whole number is told apart.
    let is_whole = number.fract() == 0.0 && (0.0..=9_007_199_254_740_992.0).contains(&number);
    let whole = is_whole.then_some(number as u64);
    let whole = whole.and_then(|whole| T::try_from(whole).ok());
    whole.ok_or_else(|| mlua::Error::runtime("it takes a whole number, not below 0"))
}

/// The number of a creature a script gave.
fn number(number: Option<f64>) -> mlua::Result<Number> {
    whole(number).map(Number::of)
}

/// The place in the list of the players that a script gave: there lists begin at 1.
fn player(number: Option<f64>) -> mlua::Result<usize> {
    let at: usize = whole(number)?;
    at.checked_sub(1)
        .ok_or_else(|| mlua::Error::runtime("there is no player 0"))
}

/// The goal at `place` for one that goes there at `speed`.
fn goal(place: Vec3, speed: f64, within: f32) -> mlua::Result<Goal> {
    let speed = speed as f32;
    if speed > 0.0 && speed.is_finite() && within >= 0.0 {
        Ok(Goal {
            place,
            speed,
            within,
        })
    } else {
        Err(mlua::Error::runtime(
            "going somewhere needs a speed above 0 and a distance of 0 or more",
        ))
    }
}

/// The place a script named.
fn place(x: Option<f64>, y: Option<f64>, z: Option<f64>) -> mlua::Result<Vec3> {
    let (x, y, z) = (given_number(x)?, given_number(y)?, given_number(z)?);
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
    table.raw_set("strikes", kind.strikes.is_some())?;
    table.raw_set("shoots", kind.shoots.is_some())?;
    if let Some(hunter) = kind.hunts {
        let hunts = lua.create_table()?;
        hunts.raw_set("speed", hunter.speed)?;
        hunts.raw_set("sees", hunter.sees)?;
        hunts.set_readonly(true);
        table.raw_set("hunts", hunts)?;
    }
    if let Some(defender) = kind.defends {
        let defends = lua.create_table()?;
        defends.raw_set("speed", defender.speed)?;
        defends.raw_set("lets_go", defender.lets_go)?;
        defends.raw_set("angry", defender.angry)?;
        defends.raw_set("unreached", defender.unreached)?;
        defends.set_readonly(true);
        table.raw_set("defends", defends)?;
    }
    table.set_readonly(true);
    Ok(table)
}

/// The list of the creatures `numbers`.
fn number_table(lua: &Lua, numbers: &[Number]) -> mlua::Result<Table> {
    let table = lua.create_sequence_from(numbers.iter().map(|number| number.value()))?;
    table.set_readonly(true);
    Ok(table)
}

#[cfg(test)]
impl Behaviours {
    /// Those of the script `source`, for a test.
    pub(crate) fn test(source: &str) -> Self {
        Self::of(&[("test", source)], ScriptMemory::new(64 * 1024 * 1024))
    }

    /// Those of the base game that decide whom creatures go after, without fleeing and wandering:
    /// who is after nobody stands, or goes where the test sends it.
    pub(crate) fn of_fights() -> Self {
        let fights = |(name, _): &&(&str, &str)| {
            let name = name.rsplit('/').next();
            matches!(name, Some("fighting_back" | "hunting" | "wolves"))
        };
        let scripts = BuiltIn::CREATURE_SCRIPTS.iter().filter(fights);
        let mut scripts: Vec<(&str, &str)> = scripts.copied().collect();
        scripts.push((
            "test",
            "behaviour('test', { before_move = function() return true end })",
        ));
        Self::of(&scripts, ScriptMemory::game().clone())
    }

    /// The creature `number` forgets all it kept.
    pub(crate) fn forget(&mut self, number: Number) {
        for part in self.parts.iter_mut().flatten() {
            part.known.remove(&number);
            assert!(part.frame.gone.call::<()>(number.value()).is_ok());
        }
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
                number: Number::of(number),
                kind: *COW,
                place: Vec3::X * number as f32,
                moved: Vec2::ZERO,
                home: Vec2::ZERO,
                way: None,
                tamed: false,
                yaw: 0.0,
                sits: false,
                laughing: false,
                news: News::default(),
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
            round: Round::Others,
            creatures,
            foes: &[],
            draws: Some(&CreatureDraws::of(WorldSeed::chosen(7))),
            around: &Plain,
        };
        behaviours.ask_on(asking, pool)
    }

    /// A plain with a player at x = 4, who sees and is seen, a dead one at x = 2, and the
    /// creatures 0 to 9, each at x = its number, of which 5 is tamed.
    struct Plain;

    impl Surroundings for Plain {
        fn place_to_stand(&self, _who: usize, near: Vec3) -> Option<Vec3> {
            Some(near + Vec3::Y)
        }
        fn ground_below(&self, place: Vec3) -> Vec3 {
            place.with_y(0.0)
        }
        fn players(&self) -> &[PlayerNow] {
            const ALIVE: PlayerNow = PlayerNow {
                id: Entity::PLACEHOLDER,
                feet: Vec3::new(4.0, 0.0, 0.0),
                dead: false,
                creative: false,
            };
            const DEAD: PlayerNow = PlayerNow {
                id: Entity::PLACEHOLDER,
                feet: Vec3::new(2.0, 0.0, 0.0),
                dead: true,
                creative: false,
            };
            &[ALIVE, DEAD]
        }
        fn owner(&self, _who: usize) -> Option<usize> {
            Some(0)
        }
        fn creature(&self, number: Number) -> Option<OtherNow> {
            (number.value() < 10).then(|| OtherNow {
                feet: Vec3::X * number.value() as f32,
                tamed: number.value() == 5,
            })
        }
        fn sees(&self, _who: usize, player: usize, _farthest: f32) -> bool {
            player == 0
        }
        fn reaches(&self, who: usize, other: Number) -> bool {
            who as u64 == other.value()
        }
        fn chase(&self, _who: usize, foe: Whom, _shoots: bool) -> Option<Chase> {
            let (foe, place) = match foe {
                Whom::Player(at) => (
                    Foe::Player(Entity::PLACEHOLDER),
                    self.players().get(at)?.feet,
                ),
                Whom::Creature(number) => {
                    let foe = Foe::Creature(Entity::PLACEHOLDER);
                    (foe, self.creature(number)?.feet)
                }
            };
            Some(Chase {
                foe,
                face: None,
                aim: None,
                place,
                within: 0.0,
            })
        }
        fn facing(&self, _who: usize, _place: Vec2) -> Option<f32> {
            None
        }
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
            "for _ = 1, 250 do me:sees(me:players()[1], 16) end return true",
            "for _ = 1, 250 do me:reaches(me:creature(3)) end return true",
            "for _ = 1, 250 do me:ground_below(0, 0, 0) end return true",
            "for _ = 1, 250 do me:hunt(me:players()[1], 1) end return true",
            "for _ = 1, 250 do me:fight(me:creature(3), 1) end return true",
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
            "me:whole(1.5, 2)",
            "me:creature(-1)",
            "me:creature(0.5)",
            "me:creature('a')",
            "me:sees({}, 16)",
            "me:reaches({})",
            "me:hunt({}, 1)",
            "me:hunt({ player = 0 }, 1)",
            "me:hunt({ player = 9 }, 1)",
            "me:hunt(me:creature(3), 1)",
            "me:hunt(me:players()[1], 0)",
            "me:fight({}, 1)",
            "me:fight({ creature = 99 }, 1)",
            "me:fight(nil, 1)",
            "me:turn(1)",
            "me:search() me:turn(0/0)",
            "me:search() me:face(0/0, 1)",
            "me:players()[1].x = 3",
            "me:creature(3).x = 3",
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

    /// Whom the first of `cows` is after, by what a behaviour does with it.
    fn after(what: &str) -> After {
        let answers = ask(&mut doing(&format!("{what} return true")), &cows(1));
        assert_eq!(answers.stopped, [], "{what}");
        answers.wishes[0].after
    }

    #[test]
    fn a_behaviour_says_whom_a_creature_is_after() {
        let foe = |after: After| match after {
            After::Fights(fight) => Some(fight.foe()),
            _ => None,
        };
        let sees = |after: After| match after {
            After::Hunts(hunt) => Some(hunt.sees()),
            _ => None,
        };
        assert_eq!(sees(after("me:hunt(me:players()[1], 1)")), Some(true));
        assert_eq!(sees(after("me:search()")), Some(false));
        let player = foe(after("me:fight(me:owner(), 1)"));
        assert!(matches!(player, Some(Foe::Player(_))), "{player:?}");
        let creature = foe(after("me:fight(me:creature(3), 1)"));
        assert!(matches!(creature, Some(Foe::Creature(_))), "{creature:?}");
        assert_eq!(after("me:hold()"), After::AsBefore);
        // It has to be said in every tick.
        assert_eq!(after(""), After::Nobody);
    }

    #[test]
    fn a_behaviour_learns_who_is_around() {
        // Each goes to x = what it learnt.
        for (what, x) in [
            ("#me:players()", 2.0),
            ("me:players()[1].x", 4.0),
            ("me:players()[2].dead and 1 or 0", 1.0),
            ("me:players()[1].dead and 1 or 0", 0.0),
            ("me:owner().x", 4.0),
            ("me:creature(3).x", 3.0),
            ("me:creature(5).tamed and 1 or 0", 1.0),
            ("me:creature(3).tamed and 1 or 0", 0.0),
            ("me:creature(99) and 1 or 0", 0.0),
            ("me:sees(me:players()[1], 16) and 1 or 0", 1.0),
            ("me:sees(me:players()[2], 16) and 1 or 0", 0.0),
            ("me:reaches(me:creature(0)) and 1 or 0", 1.0),
            ("me:reaches(me:creature(3)) and 1 or 0", 0.0),
            ("select(2, me:ground_below(1, 70, 1))", 0.0),
            ("(me:fight(me:creature(3), 1))", 3.0),
        ] {
            let mut behaviours = doing(&format!("me:go({what}, 0, 0, 1) return true"));
            let answers = ask(&mut behaviours, &cows(1));
            assert_eq!(answers.stopped, [], "{what}");
            let goal = answers.wishes[0].goal.flatten();
            assert_eq!(goal.map(|goal| goal.place.x), Some(x), "{what}");
        }
    }

    #[test]
    fn a_behaviour_is_asked_only_about_the_kinds_it_is_for() {
        for (is_for, asked) in [("wanders", true), ("hunts", false)] {
            let mut behaviours = Behaviours::test(&format!(
                "behaviour('test', {{
                     is_for = function(kind) return kind.{is_for} ~= nil end,
                     before_move = function(me) me:go(1, 2, 3, 1) return true end,
                 }})"
            ));
            let answers = ask(&mut behaviours, &cows(1));
            assert_eq!(!go(&answers).is_empty(), asked, "{is_for}");
            assert_eq!(answers.wishes[0].busy, asked, "{is_for}");
        }
    }

    #[test]
    fn a_behaviour_that_fails_to_say_whom_it_is_for_is_told_once_and_is_off() {
        let mut behaviours = Behaviours::test(
            "behaviour('bad', {
                 is_for = function() error('oh no') end,
                 before_move = function(me) me:go(1, 2, 3, 1) return true end,
             })
             behaviour('good', { before_move = function(me) me:go(5, 2, 3, 1) return true end })",
        );
        for told in [1, 0] {
            let answers = ask(&mut behaviours, &cows(16));
            assert_eq!(answers.stopped.len(), told, "{:?}", answers.stopped);
            let places = answers.wishes.iter().filter_map(|wish| wish.goal.flatten());
            let places: Vec<f32> = places.map(|goal| goal.place.x).collect();
            assert_eq!(places, [5.0; 16]);
        }
    }

    #[test]
    fn a_tamed_creature_left_over_is_told_later_of_the_foes_of_its_player() {
        // Each goes to x = the number of the last foe it is told of, and z = how many.
        let mut creatures: Vec<Asked> = cows(80).into_iter().step_by(PARTS).collect();
        let last = creatures.len() - 1;
        creatures[last].tamed = true;
        let mut behaviours = doing(
            "for _ = 1, 15000 do end
             if me.foes then me:go(me.foes[#me.foes], 0, #me.foes, 1) end
             return true",
        );
        let draws = CreatureDraws::of(WorldSeed::chosen(7));
        let mut told = Vec::new();
        for foes in [
            &[Number::of(3)][..],
            &[Number::of(4)],
            &[],
            &[],
            &[],
            &[],
            &[],
        ] {
            let answers = behaviours.ask_on(
                Asking {
                    round: Round::Others,
                    creatures: &creatures,
                    foes,
                    draws: Some(&draws),
                    around: &Plain,
                },
                None,
            );
            let goals = answers.wishes.iter();
            let goals = goals.filter_map(|wish| Some((wish.who, wish.goal.flatten()?.place)));
            told.extend(goals.map(|(who, place)| (who, place.x, place.z)));
        }
        assert_eq!(told, [(last, 4.0, 2.0)], "of both, once, and no wild one");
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
    fn a_creature_remembers_until_it_is_gone() {
        // Goes to x = how many times it was asked.
        let mut behaviours = doing(
            "me.memory.times = (me.memory.times or 0) + 1
             me:go(me.memory.times, 0, 0, 1)
             return true",
        );
        let cow = cows(1);
        let times = |behaviours: &mut Behaviours, cow: &[Asked]| {
            let wish = ask(behaviours, cow)
                .wishes
                .first()
                .and_then(|wish| wish.goal);
            wish.flatten().map(|goal| goal.place.x)
        };
        assert_eq!(times(&mut behaviours, &cow), Some(1.0));
        assert_eq!(times(&mut behaviours, &cow), Some(2.0));
        behaviours.keep_only(1, [Number::of(0)].into_iter());
        assert_eq!(times(&mut behaviours, &cow), Some(3.0), "it is still there");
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
        creatures[last].news.hurt_from = Some(Vec3::new(5.0, 6.0, 7.0));
        let mut behaviours = doing(
            "for _ = 1, 15000 do end
             if me.hurt_x then me:go(me.hurt_x, me.hurt_y, me.hurt_z, 1) end
             return true",
        );
        assert!(
            go(&ask(&mut behaviours, &creatures)).is_empty(),
            "left over"
        );
        creatures[last].news.hurt_from = None;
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

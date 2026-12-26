//! The scripts that say when a creature strikes, shoots, laughs and explodes, and what its blast
//! does: `striking.lua`, `shooting.lua` and `blast.lua` in `data/scripts/core/` (`AGENTS.md` rule
//! 62). The game asks them during play about the creatures that are about to attack or do so, and
//! carries out what they answer (`crate::creatures`): it finds out who is in reach, counts the
//! ticks, lets arrows fly and takes blocks away.
//!
//! They are asked in a game tick, so they work with the basic operations alone, as the tick does.
//! Each answer is `None` once the script failed; its error is given once.

use std::sync::Arc;

use bevy::math::IVec3;
use mlua::LuaString;

use super::behaviour::Behaviour;
use super::{Script, ScriptError};
use crate::assets::built_in::BuiltIn;
use crate::creatures::kinds::Blaster;

/// What a function of a script gave: one of the words it may give.
fn one_of<T: Copy>(
    script: &Script,
    function: &str,
    given: Option<LuaString>,
    words: &[(&str, T)],
) -> Result<Option<T>, ScriptError> {
    let Some(given) = given else {
        return Ok(None);
    };
    let mut words = words.iter();
    let word = words.find(|(word, _)| *given.as_bytes() == *word.as_bytes());
    word.map(|(_, it)| Some(*it)).ok_or_else(|| {
        let given = given.to_string_lossy();
        script.error(&format!("{function} gave \"{given}\", which it cannot"))
    })
}

/// A creature in the middle of a strike. Times are in ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrikeNow {
    pub since: u32,
    /// From the start of one strike of its kind to the start of the next.
    pub every: u32,
    /// Whether the strike is a leap.
    pub leaps: bool,
    /// Whether it is on a leap now.
    pub leaping: bool,
    pub on_ground: bool,
}

/// How a strike goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrikeGoes {
    Rests,
    /// The hit lands now.
    Lands,
    /// The creature may strike again.
    Ready,
}

/// The script of strikes. Whether one begins is asked once ([`super::hits::StrikeRules`]). Once
/// the script failed, no creature strikes up close.
pub struct StrikingScript(Behaviour);

impl Default for StrikingScript {
    fn default() -> Self {
        let (name, source) = BuiltIn::STRIKING_SCRIPT;
        Self(Behaviour::load(name, source))
    }
}

impl StrikingScript {
    /// Whether the script failed.
    pub fn is_off(&self) -> bool {
        self.0.is_off()
    }

    /// How the strike of a creature goes on.
    pub fn goes_on(&mut self, strike: StrikeNow) -> Result<Option<StrikeGoes>, ScriptError> {
        let StrikeNow {
            since,
            every,
            leaps,
            leaping,
            on_ground,
        } = strike;
        self.0.ask(|script| {
            let function = "goes_on";
            let given = script.call(function, (since, every, leaps, leaping, on_ground))?;
            let words = [
                ("rests", StrikeGoes::Rests),
                ("lands", StrikeGoes::Lands),
                ("ready", StrikeGoes::Ready),
            ];
            one_of(script, function, given, &words)?
                .ok_or_else(|| script.error("goes_on gave nothing"))
        })
    }
}

/// What a creature does with its bow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BowDoes {
    /// It begins to draw.
    Draws,
    /// The arrow leaves.
    Shoots,
    Lowers,
}

/// The script of shooting. Once it failed, no creature shoots.
pub struct ShootingScript(Behaviour);

impl Default for ShootingScript {
    fn default() -> Self {
        let (name, source) = BuiltIn::SHOOTING_SCRIPT;
        Self(Behaviour::load(name, source))
    }
}

impl ShootingScript {
    /// What a creature does that began to draw `since` ticks ago, if it did, that takes `draws`
    /// ticks for that and `every` ticks from one draw to the next, and that `aims` if it has a
    /// clear line of flight. `Some(None)` if it goes on with what it does.
    pub fn shoot(
        &mut self,
        since: Option<u32>,
        (draws, every): (u32, u32),
        aims: bool,
    ) -> Result<Option<Option<BowDoes>>, ScriptError> {
        self.0.ask(|script| {
            let given = script.call("shoot", (since, draws, every, aims))?;
            let words = [
                ("draws", BowDoes::Draws),
                ("shoots", BowDoes::Shoots),
                ("lowers", BowDoes::Lowers),
            ];
            one_of(script, "shoot", given, &words)
        })
    }
}

/// How a creature that laughs goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaughGoes {
    /// It calms down.
    Calms,
    /// It blows itself up.
    Explodes,
}

/// What a blast takes: the places of the blocks from the one in which it goes off, and whether
/// each leaves items, in the order in which they go.
pub type Crater = Vec<(IVec3, bool)>;

/// The script of blasts. Once it failed, no creature laughs, and no blast does anything.
pub struct BlastScript {
    script: Behaviour,
    /// The craters asked for so far, by the numbers they follow from.
    craters: Vec<((i32, i32), Arc<Crater>)>,
}

impl Default for BlastScript {
    fn default() -> Self {
        let (name, source) = BuiltIn::BLAST_SCRIPT;
        Self::of(name, source)
    }
}

impl BlastScript {
    fn of(name: &str, source: &str) -> Self {
        Self {
            script: Behaviour::load(name, source),
            craters: Vec::new(),
        }
    }

    /// Whether a creature that blows itself up heeds a player who is `dead` or plays in
    /// `creative` mode.
    pub fn heeds(&mut self, dead: bool, creative: bool) -> Result<Option<bool>, ScriptError> {
        self.script
            .ask(|script| script.call("heeds", (dead, creative)))
    }

    /// Whether a creature that hunts begins to laugh: it `sees` whom it hunts, and the nearest
    /// player it heeds is `apart` blocks away.
    pub fn laughs(
        &mut self,
        sees: bool,
        apart: f64,
        by: &Blaster,
    ) -> Result<Option<bool>, ScriptError> {
        self.script
            .ask(|script| script.call("laughs", (sees, apart, by.near)))
    }

    /// How a creature goes on that has laughed for `since` ticks; `Some(None)` if it laughs on.
    pub fn laughs_on(
        &mut self,
        since: u32,
        apart: f64,
        by: &Blaster,
    ) -> Result<Option<Option<LaughGoes>>, ScriptError> {
        self.script.ask(|script| {
            let function = "laughs_on";
            let given = script.call(function, (since, by.laughs, apart, by.far))?;
            let words = [
                ("calms", LaughGoes::Calms),
                ("explodes", LaughGoes::Explodes),
            ];
            one_of(script, function, given, &words)
        })
    }

    /// What the blast `by` takes. The script is asked about the first blast of a kind.
    pub fn crater(&mut self, by: &Blaster) -> Result<Option<Arc<Crater>>, ScriptError> {
        let key = (by.destroys, by.leaves_nothing);
        if self.script.is_off() {
            return Ok(None);
        }
        if let Some((_, crater)) = self.craters.iter().find(|(its, _)| *its == key) {
            return Ok(Some(Arc::clone(crater)));
        }
        let crater = self.script.ask(|script| crater(script, by))?;
        Ok(crater.map(|crater| {
            let crater = Arc::new(crater);
            self.craters.push((key, Arc::clone(&crater)));
            crater
        }))
    }

    /// How many health points the blast `by`, which takes `damage` at its centre, takes from
    /// someone who is `near`, from 0 where it ends to 1 at its centre, and how far it pushes them.
    pub fn hurts(
        &mut self,
        near: f32,
        damage: f32,
        by: &Blaster,
    ) -> Result<Option<(f32, f32)>, ScriptError> {
        self.script.ask(|script| {
            let (points, push): (f32, f32) = script.call("hurts", (near, damage, by.push))?;
            if !push.is_finite() || push < 0.0 {
                return Err(script.error("hurts gave no distance to push"));
            }
            Ok((script.points("hurts", points)?, push))
        })
    }
}

/// The blocks up to `destroys` from the middle in each direction, as the script says of each.
/// Those that leave something go first, so that a door or a bed that is only partly in the middle
/// leaves its item.
fn crater(script: &Script, by: &Blaster) -> Result<Crater, ScriptError> {
    let steps = || -by.destroys..=by.destroys;
    let mut crater = Crater::new();
    for (y, z) in steps().flat_map(|y| steps().map(move |z| (y, z))) {
        for x in steps() {
            let given = script.call("takes", (x, y, z, by.destroys, by.leaves_nothing))?;
            let words = [
                ("stays", None),
                ("goes", Some(false)),
                ("drops", Some(true)),
            ];
            let taken = one_of(script, "takes", given, &words)?
                .ok_or_else(|| script.error("takes gave nothing"))?;
            crater.extend(taken.map(|leaves| (IVec3::new(x, y, z), leaves)));
        }
    }
    crater.sort_by_key(|(_, leaves)| !leaves);
    Ok(crater)
}

#[cfg(test)]
impl StrikingScript {
    /// The script `source`, for a test.
    pub(crate) fn test(source: &str) -> Self {
        Self(Behaviour::load("test", source))
    }
}

#[cfg(test)]
impl ShootingScript {
    /// The script `source`, for a test.
    pub(crate) fn test(source: &str) -> Self {
        Self(Behaviour::load("test", source))
    }
}

#[cfg(test)]
impl BlastScript {
    /// The script `source`, for a test.
    pub(crate) fn test(source: &str) -> Self {
        Self::of("test", source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creatures::kinds::CACKLER;

    #[test]
    fn a_script_that_gives_what_makes_no_sense_is_stopped_and_reported_once() {
        // AGENTS.md rules 28 and 35.
        let strike = StrikeNow {
            since: 1,
            every: 20,
            leaps: false,
            leaping: false,
            on_ground: true,
        };
        for answer in ["", "'jumps'", "1 / 0", "{}", "error('no')"] {
            let mut script =
                StrikingScript::test(&format!("function goes_on() return {answer} end"));
            assert!(script.goes_on(strike).is_err(), "{answer}");
            assert_eq!(script.goes_on(strike), Ok(None), "{answer}: only once");
        }
        for answer in ["'jumps'", "{}", "error('no')"] {
            let mut script = ShootingScript::test(&format!("function shoot() return {answer} end"));
            assert!(script.shoot(None, (20, 40), true).is_err(), "{answer}");
            assert_eq!(script.shoot(None, (20, 40), true), Ok(None), "{answer}");
        }
        let blaster = CACKLER.blasts;
        assert!(blaster.is_some(), "the cackler blasts");
        let Some(by) = blaster else { return };
        for answer in ["1", "0 / 0, 1", "-1, 1", "1, -1", "1, 1 / 0", "'much', 1"] {
            let mut script = BlastScript::test(&format!("function hurts() return {answer} end"));
            assert!(script.hurts(0.5, 8.0, &by).is_err(), "{answer}");
            assert_eq!(script.hurts(0.5, 8.0, &by), Ok(None), "{answer}");
        }
        for answer in ["", "'melts'", "error('no')"] {
            let mut script = BlastScript::test(&format!("function takes() return {answer} end"));
            assert!(script.crater(&by).is_err(), "{answer}");
            assert_eq!(script.crater(&by), Ok(None), "{answer}");
        }
    }

    #[test]
    fn a_blast_takes_what_the_script_says_and_first_what_leaves_something() {
        // AGENTS.md rule 62. The order: a door that is only partly in the middle leaves its item.
        let blaster = CACKLER.blasts;
        assert!(blaster.is_some(), "the cackler blasts");
        let Some(by) = blaster else { return };
        let mut script = BlastScript::test(
            "function takes(x, y, z)
                 if y ~= 0 or z ~= 0 then return 'stays' end
                 if x == 0 then return 'goes' end
                 return x == 2 and 'drops' or 'stays'
             end",
        );
        let crater = script.crater(&by).ok().flatten();
        let expected = vec![(IVec3::X * 2, true), (IVec3::ZERO, false)];
        assert_eq!(crater.as_deref(), Some(&expected));
    }
}

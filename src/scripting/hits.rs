//! How damage hurts and how a strike lands, from the scripts `data/scripts/core/hits.lua` and
//! `data/scripts/core/striking.lua` (`AGENTS.md` rule 62). They are asked once for every case that
//! can come up, when the content is loaded, and the answers are part of the content. So however
//! many are hurt in a tick, by a blast for instance, no script is called for the damage rule
//! (`crate::combat::damage`).

use mlua::{Table, Value};

use super::content::{bad, number_of, optional_bool, whole_number};
use super::{Script, ScriptError, ScriptMemory};
use crate::combat::damage::{Source, Target};
use crate::modes::GameMode;

/// The farthest a hit pushes or a creature reaches, in blocks.
const MOST_DISTANCE: f64 = 16.0;
/// The most health points the hand takes.
const MOST_POINTS: f64 = 1000.0;
/// The longest protection, and the longest until a hit lands, in ticks.
const MOST_TICKS: u32 = 1_000_000;

/// Who can take damage.
const TARGETS: [Target; 3] = [
    Target::Creature,
    Target::Player(GameMode::Survival),
    Target::Player(GameMode::Creative),
];

/// A living thing about to take damage, as far as the damage rule goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HitCase {
    pub source: Source,
    pub target: Target,
    /// The short protection after its last damage still lasts.
    pub protected: bool,
    /// It returned after death a moment ago.
    pub safe: bool,
    /// The damage is no more than 0 points.
    pub nothing: bool,
}

/// How many cases there are for one source and target.
const STATES: usize = 1 << 3;
const CASES: usize = Source::ALL.len() * TARGETS.len() * STATES;

impl HitCase {
    /// Every case, each at its [`HitCase::index`].
    fn all() -> impl Iterator<Item = HitCase> {
        Source::ALL.into_iter().flat_map(|(_, source)| {
            TARGETS.into_iter().flat_map(move |target| {
                (0..STATES).map(move |state| HitCase {
                    source,
                    target,
                    protected: state & 1 != 0,
                    safe: state & 2 != 0,
                    nothing: state & 4 != 0,
                })
            })
        })
    }

    fn index(self) -> usize {
        let target = match self.target {
            Target::Creature => 0,
            Target::Player(GameMode::Survival) => 1,
            Target::Player(GameMode::Creative) => 2,
        };
        let state = usize::from(self.protected)
            | usize::from(self.safe) << 1
            | usize::from(self.nothing) << 2;
        (self.source as usize * TARGETS.len() + target) * STATES + state
    }
}

/// What damage does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HitDoes {
    /// Its target loses the points.
    pub hurts: bool,
    /// For how many ticks its target is protected from now on; 0 changes nothing.
    pub protects: u32,
    /// A hit or a blast pushes its target.
    pub pushes: bool,
    /// Its target hops, if it stands on the ground.
    pub hops: bool,
}

/// The damage rule. By default, as when the script fails, nothing hurts anybody.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hits {
    /// What a hit with the bare hand takes, in health points.
    pub hand: f32,
    /// How far a hit pushes, in blocks.
    pub push_back: f32,
    /// How high a player whom another hits hops, in blocks.
    pub hop: f32,
    /// What damage does in each case, by [`HitCase::index`]; empty while no script said it.
    does: Vec<HitDoes>,
}

impl Hits {
    /// The damage rule of the script `source` of the name `name`, within the script memory
    /// `memory`.
    pub fn ask(memory: &ScriptMemory, (name, source): (&str, &str)) -> Result<Hits, ScriptError> {
        let script = Script::load_within(memory, name, source, |_| Ok(()))?;
        let given: Table = script.call("rules", ())?;
        let rule = |key: &str, most: f64| {
            real(&given, key, most).map_err(|error| script.error(&format!("rules: {error}")))
        };
        let (hand, push_back, hop) = (
            rule("hand", MOST_POINTS)?,
            rule("push_back", MOST_DISTANCE)?,
            rule("hop", MOST_DISTANCE)?,
        );
        let mut does = Vec::with_capacity(CASES);
        for case in HitCase::all() {
            let wrong = |error: mlua::Error| script.error(&format!("hit: {error}"));
            let told = told(&script, case).map_err(wrong)?;
            let given: Table = script.call("hit", told)?;
            does.push(does_in(&given).map_err(wrong)?);
        }
        Ok(Hits {
            hand,
            push_back,
            hop,
            does,
        })
    }

    /// Whether a script said how damage hurts.
    pub fn is_known(&self) -> bool {
        !self.does.is_empty()
    }

    /// What damage does in the case `case`.
    pub fn does(&self, case: HitCase) -> HitDoes {
        self.does.get(case.index()).copied().unwrap_or_default()
    }
}

/// `case` as the script is told it.
fn told(script: &Script, case: HitCase) -> mlua::Result<Table> {
    let name = Source::ALL
        .iter()
        .find(|(_, source)| *source == case.source);
    let told = script.state.create_table()?;
    told.raw_set("source", name.map(|(name, _)| *name))?;
    told.raw_set("player", case.target != Target::Creature)?;
    told.raw_set(
        "creative",
        case.target == Target::Player(GameMode::Creative),
    )?;
    told.raw_set("protected", case.protected)?;
    told.raw_set("safe", case.safe)?;
    told.raw_set("nothing", case.nothing)?;
    Ok(told)
}

fn does_in(given: &Table) -> mlua::Result<HitDoes> {
    for key in ["hurts", "protects", "pushes", "hops"] {
        if !given.contains_key(key)? {
            return Err(bad(format!("{key} is missing")));
        }
    }
    Ok(HitDoes {
        hurts: optional_bool(given, "hurts", false)?,
        protects: whole_number(given, "protects", "protects", 0, (0, MOST_TICKS))?,
        pushes: optional_bool(given, "pushes", false)?,
        hops: optional_bool(given, "hops", false)?,
    })
}

/// The number `key` of `given`, from 0 to `most`.
pub(super) fn real(given: &Table, key: &str, most: f64) -> mlua::Result<f32> {
    let number = number_of(given.get::<Value>(key)?, key)?;
    if (0.0..=most).contains(&number) {
        Ok(number as f32)
    } else {
        Err(bad(format!("{key} must be from 0 to {most}")))
    }
}

/// What holds for every strike up close. By default, as when the script fails, a creature reaches
/// only what it touches; none strikes then, as the same script says when.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StrikeRules {
    /// How near its hit box has to be to whom a creature strikes, in blocks.
    pub reach: f32,
    /// The hit lands this many ticks after the strike began; 0 while no script said it.
    pub lands_after: u32,
    /// Whether a creature begins a strike in each case, by [`StrikeRules::case`].
    begins: [bool; 1 << 3],
}

impl StrikeRules {
    /// Those of the script `source` of the name `name`, within the script memory `memory`.
    pub fn ask(
        memory: &ScriptMemory,
        (name, source): (&str, &str),
    ) -> Result<StrikeRules, ScriptError> {
        let script = Script::load_within(memory, name, source, |_| Ok(()))?;
        let given: Table = script.call("rules", ())?;
        let mut begins = [false; 1 << 3];
        for [sees, in_reach, leaping] in
            (0..begins.len()).map(|case| [1, 2, 4].map(|bit| case & bit != 0))
        {
            let answer: Value = script.call("begins", (sees, in_reach, leaping))?;
            begins[Self::case(sees, in_reach, leaping)] = answer
                .as_boolean()
                .ok_or_else(|| script.error("begins gave neither true nor false"))?;
        }
        let read = || {
            let key = "lands_after";
            Ok(StrikeRules {
                reach: real(&given, "reach", MOST_DISTANCE)?,
                // Left out, it is 0, which is no time either.
                lands_after: match whole_number(&given, key, key, 0, (1, MOST_TICKS))? {
                    0 => return Err(bad("lands_after is missing")),
                    ticks => ticks,
                },
                begins,
            })
        };
        read().map_err(|error| script.error(&format!("rules: {error}")))
    }

    fn case(sees: bool, in_reach: bool, leaping: bool) -> usize {
        usize::from(sees) | usize::from(in_reach) << 1 | usize::from(leaping) << 2
    }

    /// Whether a creature that is ready begins a strike: whether it `sees` whom it is after, has
    /// them `in_reach` and is `leaping` at them.
    pub fn begins(&self, sees: bool, in_reach: bool, leaping: bool) -> bool {
        self.begins[Self::case(sees, in_reach, leaping)]
    }

    /// Whether a script said it.
    pub fn is_known(&self) -> bool {
        self.lands_after > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: &str = "hand = 2, push_back = 3, hop = 4";
    const DOES: &str = "hurts = true, protects = 5, pushes = false, hops = false";

    fn ask(rules: &str, does: &str) -> Result<Hits, ScriptError> {
        let source = format!(
            "function rules() return {{ {rules} }} end
             function hit(case) return {{ {does} }} end"
        );
        Hits::ask(ScriptMemory::game(), ("test", &source))
    }

    #[test]
    fn damage_does_what_the_script_says_for_its_case() {
        // AGENTS.md rule 62. Each answer of this script tells one thing of the case, so that no
        // case can stand for another.
        let does = "hurts = case.source == 'lava' and not case.player, \
             protects = (case.protected and 1 or 0) + (case.safe and 2 or 0) \
                 + (case.nothing and 4 or 0), \
             pushes = case.creative, hops = case.source == 'player_hit'";
        let hits = ask(RULES, does).unwrap_or_default();
        assert!(hits.is_known());
        assert_eq!((hits.hand, hits.push_back, hits.hop), (2.0, 3.0, 4.0));
        for (_, source) in Source::ALL {
            for target in TARGETS {
                for (protected, safe, nothing, protects) in [
                    (false, false, false, 0),
                    (true, false, false, 1),
                    (false, true, false, 2),
                    (false, false, true, 4),
                    (true, true, true, 7),
                ] {
                    let case = HitCase {
                        source,
                        target,
                        protected,
                        safe,
                        nothing,
                    };
                    let expected = HitDoes {
                        hurts: source == Source::Lava && target == Target::Creature,
                        protects,
                        pushes: target == Target::Player(GameMode::Creative),
                        hops: source == Source::PlayerHit,
                    };
                    assert_eq!(hits.does(case), expected, "{case:?}");
                }
            }
        }
    }

    #[test]
    fn rules_and_answers_that_make_no_sense_are_an_error() {
        // AGENTS.md rules 28 and 35.
        assert!(ask(RULES, DOES).is_ok(), "nothing else is wrong with them");
        for (part, wrong) in [
            // Left out: something else in its place keeps the script free of other errors.
            ("hand = 2", "other = 2"),
            ("hand = 2", "hand = -1"),
            ("hand = 2", "hand = 0 / 0"),
            ("push_back = 3", "push_back = 1 / 0"),
            ("push_back = 3", "push_back = 'far'"),
            ("hop = 4", "hop = -1"),
        ] {
            assert!(ask(&RULES.replace(part, wrong), DOES).is_err(), "{wrong}");
        }
        for (part, wrong) in [
            ("hurts = true", "other = true"),
            ("hurts = true", "hurts = 1"),
            ("protects = 5", "protects = -1"),
            ("protects = 5", "protects = 0.5"),
            ("protects = 5", "protects = 1 / 0"),
            ("pushes = false", "pushes = nil"),
            ("hops = false", "hops = 1"),
        ] {
            assert!(ask(RULES, &DOES.replace(part, wrong)).is_err(), "{wrong}");
        }
    }

    #[test]
    fn strikes_go_by_the_script_and_rules_that_make_no_sense_are_an_error() {
        // AGENTS.md rules 28, 35 and 62.
        let ask = |rules: &str| {
            let source = format!(
                "function rules() return {{ {rules} }} end
                 function begins(sees, in_reach, leaping) return sees and not in_reach end"
            );
            StrikeRules::ask(ScriptMemory::game(), ("test", &source))
        };
        let rules = ask("reach = 2, lands_after = 3").unwrap_or_default();
        assert_eq!((rules.reach, rules.lands_after), (2.0, 3));
        for case in [
            [true, false, false],
            [true, true, false],
            [false, true, true],
        ] {
            let [sees, in_reach, leaping] = case;
            let begins = rules.begins(sees, in_reach, leaping);
            assert_eq!(begins, sees && !in_reach, "{case:?}");
        }
        let nothing = "function rules() return { reach = 2, lands_after = 3 } end
             function begins() end";
        assert!(StrikeRules::ask(ScriptMemory::game(), ("test", nothing)).is_err());
        for wrong in [
            "reach = 2",
            "lands_after = 3",
            "reach = 1 / 0, lands_after = 3",
            "reach = -1, lands_after = 3",
            "reach = 2, lands_after = 0",
            "reach = 2, lands_after = 1.5",
        ] {
            assert!(ask(wrong).is_err(), "{wrong}");
        }
    }
}

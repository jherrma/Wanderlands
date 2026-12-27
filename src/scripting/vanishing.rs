//! How creatures vanish, from the script `data/scripts/core/vanishing.lua` (`AGENTS.md` rule 62). It
//! is asked once for every case that can come up, when the content is loaded, and the answers are
//! part of the content. So however many creatures there are, no script is called for this in a tick
//! (`crate::creatures::vanishing`).

use mlua::{Table, Value};

use super::appearing::{NATURES, difficulty_name};
use super::content::{bad, number_of, whole_number};
use super::{Script, ScriptError, ScriptMemory};
use crate::creatures::kinds::Nature;
use crate::difficulty::Difficulty;
use crate::light::BRIGHTEST;

/// The farthest distance the script may give, in blocks.
const MOST_DISTANCE: f64 = 1000.0;
/// The longest time it may give, in ticks, and the smallest chance, as one in so many.
const MOST_TICKS: u32 = 1_000_000;

/// How many light levels the open sky can have.
const LEVELS: usize = BRIGHTEST as usize + 1;

/// How the creatures of one nature vanish. By default they never do.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Vanishes {
    /// The difficulties on which they cannot be, peaceful first.
    not_on: [bool; 4],
    /// They vanish this near to where a player returns after death.
    near_return: Option<f32>,
    /// The chance that one vanishes in a tick, as one in so many, for one that is neither far away
    /// nor left alone, far away, left alone, and both.
    chances: [Option<u32>; 4],
    /// Whether one fades at each light level of the open sky: dry under a roof and in the open, wet
    /// under a roof and in the open.
    fades: [[bool; 4]; LEVELS],
}

/// How creatures vanish. By default, as when the script fails, none does.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Vanishing {
    /// One farther than this from every player is far away, in blocks.
    pub far: f32,
    /// One with no player within this many blocks for longer than `alone_for` ticks is left alone.
    pub near: f32,
    pub alone_for: u32,
    /// The longest one that is to fade waits, in ticks.
    pub waits_in_daylight: u32,
    /// How long the fade takes, in ticks; 0 while no script said it.
    pub fades_for: u32,
    of: [Vanishes; NATURES.len()],
}

impl Vanishing {
    /// What the script `source` of the name `name` says, within the script memory `memory`.
    pub fn ask(
        memory: &ScriptMemory,
        (name, source): (&str, &str),
    ) -> Result<Vanishing, ScriptError> {
        let script = Script::load_within(memory, name, source, |_| Ok(()))?;
        let yes_or_no = |function: &str, answer: Value| {
            let wrong = || script.error(&format!("{function} gave neither true nor false"));
            answer.as_boolean().ok_or_else(wrong)
        };
        let mut vanishing = Vanishing::default();
        for (name, nature) in NATURES {
            let its = &mut vanishing.of[nature as usize];
            for (difficulty, not_on) in Difficulty::ALL.into_iter().zip(&mut its.not_on) {
                let function = "lives_on";
                let lives = script.call(function, (name, difficulty_name(difficulty)))?;
                *not_on = !yes_or_no(function, lives)?;
            }
            its.near_return = match script.call("near_return", name)? {
                Value::Nil => None,
                near => {
                    let near = distance(near, "near_return");
                    Some(near.map_err(|error| script.error(&error.to_string()))?)
                }
            };
            for (case, chance) in its.chances.iter_mut().enumerate() {
                let [far, alone] = [1, 2].map(|bit| case & bit != 0);
                let given: Option<f64> = script.call("vanishes", (name, far, alone))?;
                *chance = match given {
                    None => None,
                    Some(one_in)
                        if one_in.fract() == 0.0
                            && (1.0..=f64::from(MOST_TICKS)).contains(&one_in) =>
                    {
                        Some(one_in as u32)
                    }
                    Some(_) => return Err(script.error("vanishes gave no chance")),
                };
            }
            for (sky, fades) in its.fades.iter_mut().enumerate() {
                for (case, fades) in fades.iter_mut().enumerate() {
                    let [open, wet] = [1, 2].map(|bit| case & bit != 0);
                    let function = "fades";
                    let given = script.call(function, (name, sky, open, wet))?;
                    *fades = yes_or_no(function, given)?;
                }
            }
        }
        let given: Table = script.call("rules", ())?;
        let read = || {
            // Left out, it is 0, which only the wait can be.
            let ticks = |key: &str, least: u32| {
                if given.contains_key(key)? {
                    whole_number(&given, key, key, 0, (least, MOST_TICKS))
                } else {
                    Err(bad(format!("{key} is missing")))
                }
            };
            Ok(Vanishing {
                far: distance(given.get("far")?, "far")?,
                near: distance(given.get("near")?, "near")?,
                alone_for: ticks("alone_for", 0)?,
                waits_in_daylight: ticks("waits_in_daylight", 0)?,
                fades_for: ticks("fades_for", 1)?,
                of: vanishing.of,
            })
        };
        read().map_err(|error: mlua::Error| script.error(&format!("rules: {error}")))
    }

    /// Whether a script said it.
    pub fn is_known(&self) -> bool {
        self.fades_for > 0
    }

    /// Whether creatures of `nature` can be in a world of `difficulty`.
    pub fn lives_on(&self, nature: Nature, difficulty: Difficulty) -> bool {
        !difficulty.of(self.of[nature as usize].not_on)
    }

    /// Whether creatures of every nature can be in a world of `difficulty`.
    pub fn all_live_on(&self, difficulty: Difficulty) -> bool {
        NATURES
            .iter()
            .all(|&(_, nature)| self.lives_on(nature, difficulty))
    }

    /// How near to where a player returns after death those of `nature` vanish, in blocks.
    pub fn near_return(&self, nature: Nature) -> Option<f32> {
        self.of[nature as usize].near_return
    }

    /// Whether those of `nature` ever vanish or fade by themselves.
    pub fn is_for(&self, nature: Nature) -> bool {
        let its = &self.of[nature as usize];
        its.chances.iter().any(Option::is_some) || its.fades.iter().flatten().any(|&fades| fades)
    }

    /// The chance that one of `nature` vanishes in a tick, as one in so many; `None` for never.
    pub fn chance(&self, nature: Nature, far: bool, alone: bool) -> Option<u32> {
        self.of[nature as usize].chances[usize::from(far) | usize::from(alone) << 1]
    }

    /// Whether one of `nature` fades while the open sky has the light level `sky`, by whether it is
    /// `wet` and whether it is in the `open`. These are only looked at where it depends on them.
    pub fn fades(
        &self,
        nature: Nature,
        sky: u8,
        wet: impl FnOnce() -> bool,
        open: impl FnOnce() -> bool,
    ) -> bool {
        let [roofed, in_the_open, roofed_wet, in_the_open_wet] =
            self.of[nature as usize].fades[usize::from(sky.min(BRIGHTEST))];
        let (dry, soaked) = ((roofed, in_the_open), (roofed_wet, in_the_open_wet));
        let (roofed, in_the_open) = if dry == soaked || !wet() { dry } else { soaked };
        if roofed == in_the_open || !open() {
            roofed
        } else {
            in_the_open
        }
    }
}

fn distance(given: Value, what: &str) -> mlua::Result<f32> {
    let given = number_of(given, what)?;
    if (0.0..=MOST_DISTANCE).contains(&given) {
        Ok(given as f32)
    } else {
        Err(bad(format!("{what} must be from 0 to {MOST_DISTANCE}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: &str = "far = 9, near = 8, alone_for = 7, waits_in_daylight = 6, fades_for = 5";

    /// The rules of a script whose functions give `lives`, `near`, `vanishes` and `fades`.
    fn ask(rules: &str, [lives, near, vanishes, fades]: [&str; 4]) -> Option<Vanishing> {
        let source = format!(
            "function rules() return {{ {rules} }} end
             function lives_on(nature, difficulty) return {lives} end
             function near_return(nature) return {near} end
             function vanishes(nature, far, alone) return {vanishes} end
             function fades(nature, sky, open, wet) return {fades} end"
        );
        Vanishing::ask(ScriptMemory::game(), ("test", &source)).ok()
    }

    const NOTHING: [&str; 4] = ["true", "nil", "nil", "false"];

    #[test]
    fn creatures_vanish_as_the_script_says_for_their_case() {
        // AGENTS.md rule 62. Each answer tells one case from all others.
        let said = ask(
            RULES,
            [
                "nature .. difficulty ~= 'neutralmedium'",
                "if nature == 'bird' then 3 else nil",
                "if nature == 'hostile' then 1 + (far and 1 or 0) + (alone and 2 or 0) else nil",
                "nature == 'friendly' and sky == 4 and open and not wet",
            ],
        );
        let said = said.unwrap_or_default();
        assert!(said.is_known());
        assert_eq!((said.far, said.near, said.alone_for), (9.0, 8.0, 7));
        assert_eq!((said.waits_in_daylight, said.fades_for), (6, 5));
        for (_, nature) in NATURES {
            for difficulty in Difficulty::ALL {
                let not = (nature, difficulty) == (Nature::Neutral, Difficulty::Medium);
                assert_eq!(said.lives_on(nature, difficulty), !not, "{nature:?}");
                assert_eq!(
                    said.all_live_on(difficulty),
                    difficulty != Difficulty::Medium
                );
            }
            let near = (nature == Nature::Bird).then_some(3.0);
            assert_eq!(said.near_return(nature), near);
            let by_itself = matches!(nature, Nature::Friendly | Nature::Hostile);
            assert_eq!(said.is_for(nature), by_itself, "{nature:?}");
            for (far, alone, one_in) in [
                (false, false, 1),
                (true, false, 2),
                (false, true, 3),
                (true, true, 4),
            ] {
                let chance = (nature == Nature::Hostile).then_some(one_in);
                assert_eq!(said.chance(nature, far, alone), chance);
            }
            for (sky, open, wet) in [
                (4, true, false),
                (4, false, false),
                (4, true, true),
                (4, false, true),
                (3, true, false),
            ] {
                let fades = nature == Nature::Friendly && (sky, open, wet) == (4, true, false);
                let given = said.fades(nature, sky, || wet, || open);
                assert_eq!(given, fades, "{nature:?} {sky} {open} {wet}");
            }
        }
    }

    #[test]
    fn what_is_around_a_creature_is_looked_at_only_where_it_matters() {
        // No source of truth: it keeps the nights as cheap as they were.
        let fades = |fades| ask(RULES, ["true", "nil", "nil", fades]).unwrap_or_default();
        let look = |said: &Vanishing, sky| {
            let looks = std::cell::Cell::new((false, false));
            let see = |wet, open| {
                let (was_wet, was_open) = looks.get();
                looks.set((was_wet || wet, was_open || open));
                true
            };
            said.fades(
                Nature::Hostile,
                sky,
                || see(true, false),
                || see(false, true),
            );
            looks.get()
        };
        let day = fades("sky > 7 and open and not wet");
        assert_eq!(look(&day, 7), (false, false));
        assert_eq!(look(&day, 8), (true, false), "it is wet");
        assert_eq!(look(&fades("open"), 8), (false, true));
        assert_eq!(look(&fades("wet"), 8), (true, false));
    }

    #[test]
    fn answers_that_make_no_sense_are_an_error_and_without_any_nothing_vanishes() {
        // AGENTS.md rules 28 and 35.
        assert!(ask(RULES, NOTHING).is_some(), "nothing else is wrong");
        for (part, wrong) in [
            // Left out: something else in its place keeps the script free of other errors.
            ("far = 9", "other = 9"),
            ("far = 9", "far = -1"),
            ("near = 8", "near = 0 / 0"),
            ("alone_for = 7", "other = 7"),
            ("fades_for = 5", "other = 5"),
            ("waits_in_daylight = 6", "waits_in_daylight = 1.5"),
            ("fades_for = 5", "fades_for = 0"),
            ("fades_for = 5", "fades_for = 1 / 0"),
        ] {
            assert!(
                ask(&RULES.replace(part, wrong), NOTHING).is_none(),
                "{wrong}"
            );
        }
        for (at, wrong) in [
            (0, "nil"),
            (1, "-1"),
            (1, "'far'"),
            (2, "0"),
            (2, "1.5"),
            (2, "0 / 0"),
            (3, "nil"),
        ] {
            let mut functions = NOTHING;
            functions[at] = wrong;
            assert!(ask(RULES, functions).is_none(), "{at}: {wrong}");
        }
        let failed = Vanishing::default();
        assert!(!failed.is_known());
        for (_, nature) in NATURES {
            assert!(!failed.is_for(nature) && failed.near_return(nature).is_none());
            assert!(failed.lives_on(nature, Difficulty::Peaceful));
        }
    }
}

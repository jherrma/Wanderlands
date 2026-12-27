//! How the furnace works, from the script `data/scripts/core/smelting.lua` (`AGENTS.md` rule 62). It
//! is asked once for every case that can come up, when the content is loaded, so that no script is
//! called while furnaces work, however many there are, and the answers are part of the content
//! (`crate::blocks::kinds::furnace`).

use mlua::Table;

use super::content::{bad, optional_bool, required_string, whole_number};
use super::defs::optional_table;
use super::{Script, ScriptError, ScriptMemory};

/// The longest smelting may take, in ticks.
const MOST_TICKS: u32 = 1_000_000;

/// What a player can put into a slot of the furnace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Takes {
    #[default]
    Nothing,
    Fuel,
    Anything,
}

/// A furnace at the start of a tick, as far as its work goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FurnaceCase {
    /// A fuel item burns in it.
    pub burning: bool,
    /// A furnace recipe takes its input.
    pub smeltable: bool,
    /// The output slot has room for what the input becomes.
    pub room: bool,
    /// It has something that burns in the fuel slot.
    pub fuel: bool,
    /// The player is in creative mode.
    pub creative: bool,
}

/// How many cases there are: one for each answer to the five questions.
const CASES: usize = 1 << 5;

impl FurnaceCase {
    fn of_index(index: usize) -> Self {
        let is = |bit: usize| index & (1 << bit) != 0;
        Self {
            burning: is(0),
            smeltable: is(1),
            room: is(2),
            fuel: is(3),
            creative: is(4),
        }
    }

    fn index(self) -> usize {
        usize::from(self.burning)
            | usize::from(self.smeltable) << 1
            | usize::from(self.room) << 2
            | usize::from(self.fuel) << 3
            | usize::from(self.creative) << 4
    }
}

/// What a furnace does in one tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Work {
    /// It lights the next fuel item.
    pub lights: bool,
    /// Its fire burns down by the tick.
    pub burns: bool,
    /// Its input gets on by the tick.
    pub smelts: bool,
    /// A fuel item that it lights leaves its slot.
    pub uses_fuel: bool,
    /// An input that has become its output is used up.
    pub uses_input: bool,
}

/// How furnaces work. By default, as when the script fails, they stand still, keep what they hold
/// and take nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Smelting {
    /// How many ticks an input takes to become its output; 0 while no script said it.
    pub time: u32,
    pub input_takes: Takes,
    pub fuel_takes: Takes,
    pub output_takes: Takes,
    /// Whether what was done of an input is lost when a player takes it out.
    pub new_input_starts_over: bool,
    /// What a furnace does in each case, by [`FurnaceCase::index`].
    work: [Work; CASES],
}

impl Smelting {
    /// How furnaces work by the script `source` of the name `name`, within the script memory
    /// `memory`.
    pub fn ask(
        memory: &ScriptMemory,
        (name, source): (&str, &str),
    ) -> Result<Smelting, ScriptError> {
        let script = Script::load_within(memory, name, source, |_| Ok(()))?;
        let wrong =
            |function: &str, error: mlua::Error| script.error(&format!("{function}: {error}"));
        let given: Table = script.call("rules", ())?;
        let mut smelting = rules(&given).map_err(|error| wrong("rules", error))?;
        for (index, work) in smelting.work.iter_mut().enumerate() {
            let case = FurnaceCase::of_index(index);
            if case.room && !case.smeltable {
                continue;
            }
            let told = told(&script, case).map_err(|error| wrong("work", error))?;
            let given: Table = script.call("work", told)?;
            *work = work_in(case, &given).map_err(|error| wrong("work", error))?;
        }
        Ok(smelting)
    }

    /// Whether a script said how furnaces work.
    pub fn is_known(&self) -> bool {
        self.time > 0
    }

    /// What a furnace does in the case `case`.
    pub fn work(&self, case: FurnaceCase) -> Work {
        self.work.get(case.index()).copied().unwrap_or_default()
    }
}

/// `case` as the script is told it.
fn told(script: &Script, case: FurnaceCase) -> mlua::Result<Table> {
    let told = script.state.create_table()?;
    told.raw_set("burning", case.burning)?;
    told.raw_set("smeltable", case.smeltable)?;
    told.raw_set("room", case.room)?;
    told.raw_set("fuel", case.fuel)?;
    told.raw_set("creative", case.creative)?;
    Ok(told)
}

/// The answer `key` of `given`, which must be there.
pub(super) fn yes_or_no(given: &Table, key: &str) -> mlua::Result<bool> {
    if !given.contains_key(key)? {
        return Err(bad(format!("{key} is missing")));
    }
    optional_bool(given, key, false)
}

fn rules(given: &Table) -> mlua::Result<Smelting> {
    let slots = optional_table(given, "takes", "a table with what each slot takes")?
        .ok_or_else(|| bad("takes is missing"))?;
    let takes = |slot: &str| match required_string(&slots, slot)?.as_str() {
        "nothing" => Ok(Takes::Nothing),
        "fuel" => Ok(Takes::Fuel),
        "anything" => Ok(Takes::Anything),
        other => Err(bad(format!("`{other}` is nothing a slot takes"))),
    };
    let time = "smelting_time";
    Ok(Smelting {
        // Left out, it is 0, which is no time either.
        time: match whole_number(given, time, time, 0, (1, MOST_TICKS))? {
            0 => return Err(bad("smelting_time is missing")),
            ticks => ticks,
        },
        input_takes: takes("input")?,
        fuel_takes: takes("fuel")?,
        output_takes: takes("output")?,
        new_input_starts_over: yes_or_no(given, "new_input_starts_over")?,
        work: [Work::default(); CASES],
    })
}

/// What `given` says a furnace does in the case `case`, if a furnace can do it there.
fn work_in(case: FurnaceCase, given: &Table) -> mlua::Result<Work> {
    let work = Work {
        lights: yes_or_no(given, "lights")?,
        burns: yes_or_no(given, "burns")?,
        smelts: yes_or_no(given, "smelts")?,
        uses_fuel: yes_or_no(given, "uses_fuel")?,
        uses_input: yes_or_no(given, "uses_input")?,
    };
    if work.lights && (case.burning || !case.fuel) {
        return Err(bad("only a furnace that has fuel and does not burn lights"));
    }
    if work.burns && !(case.burning || work.lights) {
        return Err(bad("only a furnace with a fire burns"));
    }
    if work.smelts && !(case.smeltable && case.room) {
        return Err(bad("only a furnace with room for the output smelts"));
    }
    Ok(work)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: &str = "smelting_time = 5, new_input_starts_over = false, \
         takes = { input = 'anything', fuel = 'fuel', output = 'nothing' }";
    const WORK: &str = "lights = false, burns = false, smelts = false, \
         uses_fuel = false, uses_input = false";

    fn ask(rules: &str, work: &str) -> Result<Smelting, ScriptError> {
        let source = format!(
            "function rules() return {{ {rules} }} end
             function work(furnace) return {{ {work} }} end"
        );
        Smelting::ask(ScriptMemory::game(), ("test", &source))
    }

    #[test]
    fn a_furnace_works_as_the_script_says_for_its_case() {
        // AGENTS.md rule 62. This script lights fuel although there is nothing to smelt, and its
        // fires never burn down.
        let work = "lights = furnace.fuel and not furnace.burning, burns = false, \
             smelts = furnace.room and furnace.burning, uses_fuel = furnace.creative, \
             uses_input = furnace.smeltable";
        let smelting = ask(RULES, work).unwrap_or_default();
        let case = FurnaceCase::default();
        let fuel = FurnaceCase { fuel: true, ..case };
        assert!(smelting.is_known());
        assert_eq!(smelting.work(case), Work::default());
        let lights = Work {
            lights: true,
            ..Work::default()
        };
        assert_eq!(smelting.work(fuel), lights);
        let all = FurnaceCase::of_index(CASES - 1);
        let smelts = Work {
            smelts: true,
            uses_fuel: true,
            uses_input: true,
            ..Work::default()
        };
        assert_eq!(smelting.work(all), smelts);
    }

    #[test]
    fn rules_that_make_no_sense_are_an_error() {
        // AGENTS.md rules 28 and 35.
        assert!(ask(RULES, WORK).is_ok(), "nothing else is wrong with them");
        for (part, wrong) in [
            // Left out: something else in its place keeps the script free of other errors.
            ("smelting_time = 5", "other = 5"),
            ("smelting_time = 5", "smelting_time = 0"),
            ("smelting_time = 5", "smelting_time = -1"),
            ("smelting_time = 5", "smelting_time = 0.5"),
            ("smelting_time = 5", "smelting_time = 0 / 0"),
            ("smelting_time = 5", "smelting_time = 1 / 0"),
            ("smelting_time = 5", "smelting_time = 'long'"),
            ("new_input_starts_over = false", "x = 1"),
            ("new_input_starts_over = false", "new_input_starts_over = 1"),
            ("fuel = 'fuel'", "other = 'fuel'"),
            ("fuel = 'fuel'", "fuel = 'stones'"),
            ("takes = {", "slots = {"),
        ] {
            assert!(ask(&RULES.replace(part, wrong), WORK).is_err(), "{wrong}");
        }
    }

    #[test]
    fn work_that_no_furnace_can_do_is_an_error() {
        // AGENTS.md rules 28 and 35. Smelting on without room would lose the output.
        for (part, wrong) in [
            ("lights = false", "lights = true"),
            ("lights = false", "lights = furnace.fuel"),
            ("lights = false", "lights = not furnace.burning"),
            ("lights = false", "lights = 1"),
            ("lights = false", "x = 1"),
            ("burns = false", "burns = true"),
            ("smelts = false", "smelts = true"),
            ("smelts = false", "smelts = furnace.smeltable"),
            ("uses_input = false", "uses_input = nil"),
        ] {
            assert!(ask(RULES, &WORK.replace(part, wrong)).is_err(), "{wrong}");
        }
        for source in [
            "",
            "function work() end",
            "function rules() while true do end end",
        ] {
            let asked = Smelting::ask(ScriptMemory::game(), ("test", source));
            assert!(asked.is_err(), "{source}");
        }
    }
}

//! The day of a world and the light of the open sky, from the script
//! `data/scripts/core/daylight.lua` (`AGENTS.md` rule 62). It is asked once, when the content is
//! loaded, and the answers are part of the content: the light of the sky is looked up on many
//! threads and for every picture (`crate::light`, `crate::day_night`).

use mlua::Table;

use super::content::{bad, required_whole_number};
use super::{Script, ScriptError, ScriptMemory};
use crate::light::BRIGHTEST;

/// The longest day, in ticks.
const MOST_TICKS: u32 = 1_000_000;

/// The day and the light of the open sky.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Daylight {
    /// The ticks of a day, at least 1. A time of day is below it.
    pub lasts: u32,
    /// The time of day at which a new world starts.
    pub starts_at: u32,
    /// The time of day from which the light of the open sky falls.
    pub dusk_at: u32,
    /// How many ticks it falls, at least 1, and rises again at the end of the day.
    pub twilight_lasts: u32,
    /// The light level of the open sky by night.
    pub night: u8,
}

impl Default for Daylight {
    /// As when the script fails: it is always as bright as by day. The day is as long as the times
    /// of day in saved worlds go, so that these still open.
    fn default() -> Self {
        Self {
            lasts: 24_000,
            starts_at: 0,
            dusk_at: 24_000,
            twilight_lasts: 1,
            night: BRIGHTEST,
        }
    }
}

impl Daylight {
    /// That of the script `source` of the name `name`, within the script memory `memory`.
    pub fn ask(
        memory: &ScriptMemory,
        (name, source): (&str, &str),
    ) -> Result<Daylight, ScriptError> {
        let script = Script::load_within(memory, name, source, |_| Ok(()))?;
        let given: Table = script.call("rules", ())?;
        read(&given).map_err(|error| script.error(&format!("rules: {error}")))
    }

    /// The time of day from which the light of the open sky rises again.
    pub fn dawn_at(&self) -> u32 {
        self.lasts.saturating_sub(self.twilight_lasts)
    }
}

fn read(given: &Table) -> mlua::Result<Daylight> {
    let whole = |key: &str, bounds| required_whole_number(given, key, bounds);
    let lasts = whole("lasts", (1, MOST_TICKS))?;
    let daylight = Daylight {
        lasts,
        starts_at: whole("starts_at", (0, lasts - 1))?,
        dusk_at: whole("dusk_at", (0, lasts))?,
        twilight_lasts: whole("twilight_lasts", (1, lasts))?,
        // At most the brightest level, so it fits.
        night: whole("night", (0, BRIGHTEST.into()))? as u8,
    };
    if daylight.dusk_at + 2 * daylight.twilight_lasts > lasts {
        return Err(bad("the day is over before it is bright again"));
    }
    Ok(daylight)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: &str = "lasts = 100, starts_at = 7, dusk_at = 50, twilight_lasts = 20, night = 3";

    fn ask(rules: &str) -> Result<Daylight, ScriptError> {
        let source = format!("function rules() return {{ {rules} }} end");
        Daylight::ask(ScriptMemory::game(), ("test", &source))
    }

    #[test]
    fn the_day_is_as_the_script_says() {
        // AGENTS.md rule 62.
        let expected = Daylight {
            lasts: 100,
            starts_at: 7,
            dusk_at: 50,
            twilight_lasts: 20,
            night: 3,
        };
        assert_eq!(ask(RULES), Ok(expected));
    }

    #[test]
    fn a_day_that_makes_no_sense_is_an_error() {
        // AGENTS.md rules 28 and 35.
        for (part, wrong) in [
            // Left out: something else in its place keeps the script free of other errors.
            ("lasts = 100", "other = 100"),
            ("lasts = 100", "lasts = 0"),
            ("lasts = 100", "lasts = 1 / 0"),
            ("lasts = 100", "lasts = 1e9"),
            ("starts_at = 7", "starts_at = 100"),
            ("dusk_at = 50", "dusk_at = -1"),
            ("dusk_at = 50", "dusk_at = 61"),
            ("twilight_lasts = 20", "twilight_lasts = 0"),
            ("twilight_lasts = 20", "twilight_lasts = 0.5"),
            ("night = 3", "night = 16"),
            ("night = 3", "night = 'dark'"),
        ] {
            assert!(ask(&RULES.replace(part, wrong)).is_err(), "{part}: {wrong}");
        }
    }
}

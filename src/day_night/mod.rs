//! The time of day. A world's time of day is its day clock ([`clock`]). The
//! main menu's example world follows the player's own clock instead
//! (`specification/MENUS.md`, The main menu; `game-mechanics/MISC.md`, Main
//! menu: time of day).

pub mod clock;

pub use clock::{DayClock, DayClockPlugin, Moment};

use std::time::Duration;

use bevy::prelude::*;
use bevy::time::common_conditions::on_real_timer;

use crate::app_state::AppState;

/// Ticks in one day of a world (`game-mechanics/LIGHT.md`, Sky light and
/// time of day). A world's time of day is a tick of the day, from 0 to one
/// less than this.
pub const DAY_LENGTH_TICKS: u32 = 24_000;

/// Minutes in one day of the clock.
const MINUTES_PER_DAY: u32 = 24 * 60;

/// Dawn is at 6 am (`game-mechanics/MISC.md`, Main menu: time of day).
const DAWN_AT: u32 = 6 * 60;
/// Noon is at 12 pm.
const NOON_AT: u32 = 12 * 60;
/// Dusk is at 6 pm.
const DUSK_AT: u32 = 18 * 60;
/// Night is at 9 pm.
const NIGHT_AT: u32 = 21 * 60;

/// How often the clock is read while the main menu is shown. Placeholder: no
/// spec sets it; the light changes over hours, so once a second is plenty.
const CLOCK_READ_EVERY: Duration = Duration::from_secs(1);

/// The four times of day the example world shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DayPart {
    Dawn,
    Noon,
    Dusk,
    Night,
}

/// Where the day stands: between the time of day `from` and the next one,
/// `to`, and how far along, from 0 (at `from`) to just below 1 (at `to`).
/// From night until dawn the night holds: `from` and `to` are both night.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeOfDay {
    pub from: DayPart,
    pub to: DayPart,
    pub progress: f32,
}

impl TimeOfDay {
    /// The time of day the example world shows at a clock time, given in
    /// minutes after midnight. Minutes past a whole day wrap around.
    pub fn at_clock(minute_of_day: u32) -> Self {
        let minute = minute_of_day % MINUTES_PER_DAY;
        let between = |from, to, start: u32, end: u32| TimeOfDay {
            from,
            to,
            progress: (minute - start) as f32 / (end - start) as f32,
        };
        match minute {
            m if (DAWN_AT..NOON_AT).contains(&m) => {
                between(DayPart::Dawn, DayPart::Noon, DAWN_AT, NOON_AT)
            }
            m if (NOON_AT..DUSK_AT).contains(&m) => {
                between(DayPart::Noon, DayPart::Dusk, NOON_AT, DUSK_AT)
            }
            m if (DUSK_AT..NIGHT_AT).contains(&m) => {
                between(DayPart::Dusk, DayPart::Night, DUSK_AT, NIGHT_AT)
            }
            _ => TimeOfDay {
                from: DayPart::Night,
                to: DayPart::Night,
                progress: 0.0,
            },
        }
    }
}

/// The time of day the main menu's example world shows, from the player's
/// clock.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct MenuTimeOfDay(pub TimeOfDay);

impl Default for MenuTimeOfDay {
    fn default() -> Self {
        Self(TimeOfDay::at_clock(NOON_AT))
    }
}

/// Keeps the main menu's time of day in step with the player's clock, and
/// runs the day clock of the world the player is in.
pub struct DayNightPlugin;

impl Plugin for DayNightPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(DayClockPlugin)
            .init_resource::<MenuTimeOfDay>()
            .add_systems(OnEnter(AppState::MainMenu), read_clock)
            .add_systems(
                Update,
                read_clock
                    .run_if(in_state(AppState::MainMenu))
                    .run_if(on_real_timer(CLOCK_READ_EVERY)),
            );
    }
}

/// The player's local clock time, in minutes after midnight.
fn local_minute_of_day() -> u32 {
    use chrono::Timelike;
    let now = chrono::Local::now();
    now.hour() * 60 + now.minute()
}

fn read_clock(mut time_of_day: ResMut<MenuTimeOfDay>) {
    time_of_day.set_if_neq(MenuTimeOfDay(TimeOfDay::at_clock(local_minute_of_day())));
}

#[cfg(test)]
mod tests {
    use super::*;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// A clock time in minutes after midnight.
    fn clock(hour: u32, minute: u32) -> u32 {
        hour * 60 + minute
    }

    /// Whether the example world shows exactly `part` at a clock time.
    fn shows_exactly(hour: u32, minute: u32, part: DayPart) -> bool {
        let time = TimeOfDay::at_clock(clock(hour, minute));
        time.from == part && time.progress == 0.0
    }

    #[test]
    fn dawn_is_at_6_am() {
        assert!(shows_exactly(6, 0, DayPart::Dawn));
    }

    #[test]
    fn noon_is_at_12_pm() {
        assert!(shows_exactly(12, 0, DayPart::Noon));
    }

    #[test]
    fn dusk_is_at_6_pm() {
        assert!(shows_exactly(18, 0, DayPart::Dusk));
    }

    #[test]
    fn night_is_at_9_pm() {
        assert!(shows_exactly(21, 0, DayPart::Night));
    }

    #[test]
    fn the_night_lasts_until_dawn() {
        // Night is at 9 pm and dawn at 6 am, so every time in between is night.
        for minute in (clock(21, 0)..MINUTES_PER_DAY).chain(0..clock(6, 0)) {
            let time = TimeOfDay::at_clock(minute);
            assert_eq!(
                (time.from, time.to),
                (DayPart::Night, DayPart::Night),
                "minute {minute}"
            );
        }
    }

    #[test]
    fn between_two_times_of_day_the_day_moves_from_one_to_the_next() {
        let pairs = [
            (DayPart::Dawn, DayPart::Noon),
            (DayPart::Noon, DayPart::Dusk),
            (DayPart::Dusk, DayPart::Night),
        ];
        let mut last = TimeOfDay::at_clock(clock(6, 0));
        for minute in clock(6, 1)..clock(21, 0) {
            let time = TimeOfDay::at_clock(minute);
            assert!(pairs.contains(&(time.from, time.to)), "minute {minute}");
            assert!((0.0..1.0).contains(&time.progress), "minute {minute}");
            if time.from == last.from {
                assert!(
                    time.progress > last.progress,
                    "the day moves on at minute {minute}"
                );
            }
            last = time;
        }
    }

    #[test]
    fn a_clock_time_past_midnight_wraps_around() {
        assert_eq!(
            TimeOfDay::at_clock(MINUTES_PER_DAY + clock(12, 0)),
            TimeOfDay::at_clock(clock(12, 0))
        );
    }
}

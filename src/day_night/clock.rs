//! The world's day clock: the time of day of the world the player is in,
//! one tick of the day further with every game tick (`specification/WORLD.md`,
//! Day and night; `game-mechanics/LIGHT.md`, Sky light and time of day).
//!
//! The clock is plain data and one simulation step. What the time of day
//! changes (the light, the sun and the moon, creatures) reads it from here.

use bevy::prelude::*;

use crate::app_state::{AppState, playing};

use super::DAY_LENGTH_TICKS;

/// The time of day of the world the player is in: a tick of the day, from 0
/// to one less than [`DAY_LENGTH_TICKS`]. It exists while a world is open.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DayClock {
    tick: u32,
}

impl DayClock {
    /// The time of day a new world starts at. Placeholder: no spec states a
    /// new world's starting time yet (issue #108); the first tick of the day
    /// is kept until it does.
    pub const NEW_WORLD: DayClock = DayClock { tick: 0 };

    /// The clock at `tick` of the day; `None` when `tick` is not a tick of
    /// the day.
    pub const fn at(tick: u32) -> Option<Self> {
        if tick < DAY_LENGTH_TICKS {
            Some(Self { tick })
        } else {
            None
        }
    }

    /// The tick of the day, from 0 to one less than a day's length.
    pub const fn tick(self) -> u32 {
        self.tick
    }

    /// One game tick later. After the last tick of the day the next day
    /// begins at its first tick.
    pub fn advance(&mut self) {
        self.tick = (self.tick + 1) % DAY_LENGTH_TICKS;
    }

    /// The moment of the day the clock shows, if it shows one exactly.
    pub fn moment(self) -> Option<Moment> {
        Moment::ALL
            .into_iter()
            .find(|moment| moment.tick() == self.tick)
    }
}

/// The named moments of a day (`game-mechanics/LIGHT.md`, Sky light and
/// time of day).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Moment {
    Noon,
    Sunset,
    Midnight,
    Sunrise,
}

impl Moment {
    /// Every moment, in the order of the day.
    pub const ALL: [Moment; 4] = [
        Moment::Noon,
        Moment::Sunset,
        Moment::Midnight,
        Moment::Sunrise,
    ];

    /// The tick of the day the moment comes at.
    pub const fn tick(self) -> u32 {
        match self {
            Moment::Noon => 6_000,
            Moment::Sunset => 12_000,
            Moment::Midnight => 18_000,
            Moment::Sunrise => 23_000,
        }
    }
}

/// Runs the day clock of the world the player is in: a world entered without
/// a clock (a new world) starts at [`DayClock::NEW_WORLD`], a world a loader
/// gave a clock keeps it, and the clock moves one tick of the day per game
/// tick while the world moves on (`crate::app_state::playing`).
pub struct DayClockPlugin;

impl Plugin for DayClockPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), start_clock)
            .add_systems(FixedUpdate, advance_clock.run_if(playing))
            .add_systems(OnExit(AppState::InGame), stop_clock);
    }
}

fn start_clock(mut commands: Commands, existing: Option<Res<DayClock>>) {
    if existing.is_none() {
        commands.insert_resource(DayClock::NEW_WORLD);
    }
}

fn advance_clock(clock: Option<ResMut<DayClock>>) {
    if let Some(mut clock) = clock {
        clock.advance();
    }
}

fn stop_clock(mut commands: Commands) {
    commands.remove_resource::<DayClock>();
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::tick::TICK;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// The clock `ticks` game ticks after `start`.
    fn after(start: DayClock, ticks: u32) -> DayClock {
        let mut clock = start;
        for _ in 0..ticks {
            clock.advance();
        }
        clock
    }

    /// A test app in a world whose clock was set to `start`. Each update
    /// lasts one game tick.
    fn app_in_a_world_at(start: DayClock) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
            .init_state::<AppState>()
            .insert_resource(start)
            .add_plugins(DayClockPlugin);
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    fn clock(app: &App) -> Option<DayClock> {
        app.world().get_resource::<DayClock>().copied()
    }

    /// The number of game ticks that ran in `app` during `updates` updates.
    fn game_ticks(app: &mut App, updates: u32) -> u32 {
        #[derive(Resource, Default)]
        struct Ticks(u32);
        fn count(mut ticks: ResMut<Ticks>) {
            ticks.0 += 1;
        }
        app.init_resource::<Ticks>()
            .add_systems(FixedUpdate, count.run_if(playing));
        for _ in 0..updates {
            app.update();
        }
        app.world().resource::<Ticks>().0
    }

    // Issue #187: the time of day moves forward while the player plays, one
    // tick of the day per game tick.
    #[test]
    fn the_clock_moves_one_tick_per_game_tick() {
        let start = DayClock::at(1_000).unwrap_or(DayClock::NEW_WORLD);
        let mut app = app_in_a_world_at(start);
        let before = clock(&app).map(DayClock::tick).unwrap_or_default();
        let ticks = game_ticks(&mut app, 40);
        assert!(ticks > 0, "game ticks ran");
        assert_eq!(
            clock(&app).map(DayClock::tick),
            Some(before + ticks),
            "one tick of the day per game tick"
        );
    }

    // game-mechanics/LIGHT.md: a full day lasts 24,000 ticks, and the next
    // day begins after the last tick of a day.
    #[test]
    fn the_clock_wraps_after_a_full_day() {
        let last = DayClock::at(23_999).unwrap_or(DayClock::NEW_WORLD);
        assert_eq!(last.tick(), 23_999, "the last tick of the day exists");
        assert_eq!(after(last, 1).tick(), 0, "the next day begins at 0");
        assert_eq!(
            DayClock::at(24_000),
            None,
            "24,000 is not a tick of the day"
        );
    }

    // Issue #187: after one full cycle the world is back at the same time of
    // day.
    #[test]
    fn a_full_day_brings_the_clock_back_to_the_same_time() {
        for tick in [0, 1, 6_000, 17_999, 23_999] {
            let start = DayClock::at(tick).unwrap_or(DayClock::NEW_WORLD);
            assert_eq!(after(start, 24_000), start, "from tick {tick}");
        }
    }

    // game-mechanics/LIGHT.md: noon at 6,000, sunset at 12,000, midnight at
    // 18,000 and sunrise at 23,000 ticks.
    #[test]
    fn the_moments_of_the_day_come_at_their_ticks() {
        let day_start = DayClock::at(0).unwrap_or(DayClock::NEW_WORLD);
        for (moment, tick) in [
            (Moment::Noon, 6_000),
            (Moment::Sunset, 12_000),
            (Moment::Midnight, 18_000),
            (Moment::Sunrise, 23_000),
        ] {
            assert_eq!(after(day_start, tick).moment(), Some(moment), "{tick}");
            assert_eq!(after(day_start, tick - 1).moment(), None, "{tick} - 1");
        }
    }

    // A world entered without a saved clock gets one; leaving the world
    // takes it away.
    #[test]
    fn a_new_world_gets_a_clock_and_leaving_takes_it_away() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
            .init_state::<AppState>()
            .add_plugins(DayClockPlugin);
        app.update();
        assert_eq!(clock(&app), None, "no clock on the main menu");
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        assert!(clock(&app).is_some(), "the new world has a clock");
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::MainMenu);
        app.update();
        assert_eq!(clock(&app), None, "the clock went with the world");
    }
}

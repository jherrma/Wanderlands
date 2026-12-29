//! The time of day. In play, the time of day the sun follows starts at the
//! world's saved time and moves on with the game's ticks ([`PlayTime`]),
//! until the world's own day clock exists (issue #187).

use bevy::prelude::*;

use crate::app_state::{AppState, moves_on};
use crate::scripting::content::active;
use crate::scripting::daylight::Daylight;
use crate::tick::TICKS_PER_SECOND;

/// How long a day of a world is, when it is dark and at what time a new world
/// starts, as the script `data/scripts/core/daylight.lua` says
/// (`game-mechanics/LIGHT.md`, Sky light and time of day). A world's time of
/// day is a tick of the day, from 0 to one less than it lasts.
pub fn day() -> Daylight {
    active().daylight()
}

/// Keeps the time of day of play.
pub struct DayNightPlugin;

impl Plugin for DayNightPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayTime>()
            .add_systems(OnEnter(AppState::InGame), start_play_time)
            .add_systems(FixedUpdate, count_play_tick.run_if(moves_on));
    }
}

/// The time of day in play, as the sun follows it (issue #569): the world's
/// saved time of day when play started, and the game ticks run since. The
/// ticks stop while the game is paused, as every tick does. A save keeps the
/// time of day it tells (`crate::save::WorldSaver`). The world's own day
/// clock (issue #187) will take its place.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlayTime {
    /// The tick of the day at which play started.
    pub start: u32,
    /// The game ticks run since play started.
    pub ticks: u64,
    /// The ticks of the nights that players have slept through. Only the time of day has
    /// gone on by them.
    pub slept: u32,
    /// Those of the night they sleep through now. Until they wake they have not slept yet
    /// (`specification/PLAYER.md`, Sleeping).
    pub tonight: u32,
}

impl PlayTime {
    /// The tick of the day now, from 0 to one less than a day.
    pub fn time_of_day(&self) -> u32 {
        (self.awake() + self.tonight) % day().lasts
    }

    /// The time of day for somebody who does not sleep, as a save keeps it.
    pub fn awake(&self) -> u32 {
        let day = u64::from(day().lasts);
        let slept = u64::from(self.slept);
        let now = (u64::from(self.start) + self.ticks % day + slept) % day;
        // Below a day, so it fits.
        now as u32
    }

    /// The time of day goes on to `left` ticks before `morning`.
    pub(crate) fn sleep_to(&mut self, morning: u32, left: u32) {
        let day = day().lasts;
        self.tonight = (2 * day + morning - left % day - self.awake()) % day;
    }

    /// Whoever slept is awake.
    pub(crate) fn wake(&mut self) {
        self.slept = (self.slept + self.tonight) % day().lasts;
        self.tonight = 0;
    }

    /// Puts the time of day right to `told`, the one of the game whose world it is.
    /// Less than a second is left as it is, so that the light does not jump with
    /// every message that comes a little early or late.
    pub fn put_right(&mut self, told: u32) {
        let day = u64::from(day().lasts);
        let ahead = (u64::from(told) % day + day - u64::from(self.time_of_day())) % day;
        if ahead.min(day - ahead) > TICKS_PER_SECOND as u64 {
            // Below a day, so it fits.
            self.start = ((u64::from(self.start) + ahead) % day) as u32;
        }
    }

    /// The game ticks since the first tick of the day at which play started.
    pub fn now(&self) -> u64 {
        u64::from(self.start).saturating_add(self.ticks)
    }
}

/// The tick of the day at which play in the world about to be entered starts:
/// the time of day a saved world was saved at. It is used once, when play
/// starts; a world without it is new and starts at the script's time ([`day`]).
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartsAt(pub u32);

/// Starts the time of day of play at the time the world was saved at, or at the
/// time a new world starts for a world with none.
fn start_play_time(
    mut commands: Commands,
    mut time: ResMut<PlayTime>,
    starts_at: Option<Res<StartsAt>>,
) {
    let day = day();
    *time = PlayTime {
        start: starts_at.map_or(day.starts_at, |start| start.0 % day.lasts),
        ticks: 0,
        ..default()
    };
    commands.remove_resource::<StartsAt>();
}

/// One game tick moves the time of day of play on by one tick.
pub(crate) fn count_play_tick(mut time: ResMut<PlayTime>) {
    time.ticks = time.ticks.saturating_add(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn play_time_moves_on_from_where_it_started() {
        let time = PlayTime {
            start: 1_000,
            ticks: 250,
            ..default()
        };
        assert_eq!(time.time_of_day(), 1_250);
    }

    #[test]
    fn play_time_wraps_around_after_a_day() {
        // game-mechanics/LIGHT.md: a day lasts 24,000 ticks.
        let start = PlayTime {
            start: 23_000,
            ticks: 0,
            ..default()
        };
        let a_day_later = PlayTime {
            ticks: u64::from(day().lasts),
            ..start
        };
        assert_eq!(a_day_later.time_of_day(), start.time_of_day());
        let past_midnight = PlayTime {
            ticks: 1_500,
            ..start
        };
        assert_eq!(past_midnight.time_of_day(), 500);
        let far_on = PlayTime {
            start: day().lasts - 1,
            ticks: u64::MAX,
            ..default()
        };
        assert!(far_on.time_of_day() < day().lasts);
    }

    /// A test app that enters play in a world saved at `saved`, with one
    /// game tick per update and the pause state of the in-game menu.
    fn app_in_play(saved: u32) -> App {
        use bevy::state::app::StatesPlugin;
        use bevy::time::TimeUpdateStrategy;

        use crate::app_state::PauseState;
        use crate::tick::TICK;

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_plugins(DayNightPlugin);
        app.update();
        app.insert_resource(StartsAt(saved));
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    fn time_of_day(app: &App) -> u32 {
        app.world().resource::<PlayTime>().time_of_day()
    }

    #[test]
    fn play_starts_at_the_time_of_day_the_world_was_saved_at() {
        let app = app_in_play(13_000);
        let now = time_of_day(&app);
        assert!((13_000..13_010).contains(&now), "{now}");
    }

    #[test]
    fn the_time_of_day_moves_on_with_the_game_ticks() {
        let mut app = app_in_play(13_000);
        let before = time_of_day(&app);
        for _ in 0..20 {
            app.update();
        }
        let after = time_of_day(&app);
        assert!(after > before, "{before} then {after}");
    }

    #[test]
    fn the_time_of_day_stands_still_while_the_game_is_paused() {
        use crate::app_state::PauseState;
        let mut app = app_in_play(13_000);
        app.world_mut()
            .resource_mut::<NextState<PauseState>>()
            .set(PauseState::Paused);
        app.update();
        let before = time_of_day(&app);
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(time_of_day(&app), before);
    }
}

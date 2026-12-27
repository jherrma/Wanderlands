//! Holds the frame rate at the player's limit, and lower in menus and while
//! the window is not in focus (`specification/MENUS.md`, Settings;
//! `game-mechanics/GRAPHICS.md`, Display settings).
//!
//! The game waits at the end of a frame, so that the next one begins with the
//! newest input. The game tick does not follow the frame rate, so the world
//! runs on at its own speed.

use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::app_state::{AppState, InGameOverlay, PauseState, menu_closed};
use crate::settings::Settings;

/// The most frames per second in menus.
const IN_MENUS: u32 = 60;
/// The most frames per second while the window is not in focus.
const OUT_OF_FOCUS: u32 = 15;

/// Holds the frame rate.
pub struct FrameRatePlugin;

impl Plugin for FrameRatePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FrameLimit>()
            .add_systems(Last, (choose_limit, wait_for_next_frame).chain());
    }
}

/// The most frames per second now, if there is a limit.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
struct FrameLimit(Option<u32>);

/// The lowest of the limits that hold now. The menus are the main menu, the
/// in-game menu, the screens they open and the death screen; the inventory and
/// the other screens over a running world are play.
fn choose_limit(
    settings: Res<Settings>,
    app: Option<Res<State<AppState>>>,
    pause: Option<Res<State<PauseState>>>,
    overlay: Option<Res<State<InGameOverlay>>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut limit: ResMut<FrameLimit>,
) {
    let dead = overlay.is_some_and(|overlay| *overlay.get() == InGameOverlay::Death);
    let in_menu = dead || !menu_closed(app, pause);
    let out_of_focus = windows.iter().any(|window| !window.focused);
    let limits = [
        settings.frame_rate_limit,
        in_menu.then_some(IN_MENUS),
        out_of_focus.then_some(OUT_OF_FOCUS),
    ];
    limit.set_if_neq(FrameLimit(limits.into_iter().flatten().min()));
}

/// When the next frame may begin, on a clock that counts from any moment.
#[derive(Debug, Default)]
struct Pace(Duration);

impl Pace {
    /// How long to wait at `now` before the next frame, with at most `limit`
    /// frames per second. The frames are counted from when each was due, so
    /// that waking a little late does not add up; a frame that was slower than
    /// the limit is not made up for by faster ones.
    fn wait(&mut self, now: Duration, limit: Option<u32>) -> Duration {
        let Some(limit) = limit.filter(|limit| *limit > 0) else {
            self.0 = now;
            return Duration::ZERO;
        };
        let period = Duration::from_secs(1) / limit;
        // A lower limit before this one may have set it further away.
        let begins = self.0.clamp(now, now + period);
        self.0 = begins + period;
        begins - now
    }
}

fn wait_for_next_frame(
    limit: Res<FrameLimit>,
    mut pace: Local<Pace>,
    mut start: Local<Option<Instant>>,
) {
    let start = start.get_or_insert_with(Instant::now);
    let wait = pace.wait(start.elapsed(), limit.0);
    if !wait.is_zero() {
        std::thread::sleep(wait);
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;

    use super::*;

    /// How many frames begin in ten seconds, on a clock of the test's own, when
    /// drawing one takes `work` and each wait ends `late`.
    fn frames_in_ten_seconds(limit: Option<u32>, work: Duration, late: Duration) -> u32 {
        let (mut pace, mut now, mut frames) = (Pace::default(), Duration::ZERO, 0);
        while now < Duration::from_secs(10) {
            frames += 1;
            now += work;
            let wait = pace.wait(now, limit);
            if !wait.is_zero() {
                now += wait + late;
            }
        }
        frames
    }

    #[test]
    fn the_frame_rate_reaches_the_limit_and_stays_at_or_below_it() {
        // game-mechanics/GRAPHICS.md, Display settings: the limits.
        let (work, late) = (Duration::from_millis(1), Duration::from_micros(300));
        for limit in [15, 30, 60, 90, 120, 144, 240] {
            let frames = frames_in_ten_seconds(Some(limit), work, late);
            // The first frame needs no wait before it, nor does the second.
            assert!(frames <= 10 * limit + 2, "{frames} at {limit}");
            assert!(frames + 2 >= 10 * limit, "{frames} at {limit}");
        }
        let unlimited = frames_in_ten_seconds(None, work, late);
        assert_eq!(unlimited, 10_000, "nothing is waited for");
    }

    #[test]
    fn a_slow_frame_is_not_made_up_for() {
        let mut pace = Pace::default();
        let limit = Some(50);
        pace.wait(Duration::ZERO, limit);
        let after = Duration::from_secs(3);
        assert_eq!(pace.wait(after, limit), Duration::ZERO);
        assert_eq!(pace.wait(after, limit), Duration::from_millis(20));
    }

    #[test]
    fn menus_and_a_window_out_of_focus_have_lower_limits() {
        // game-mechanics/GRAPHICS.md, Display settings: at most 60 in menus and
        // at most 15 while the window is not in focus.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .init_resource::<Settings>()
            .init_resource::<FrameLimit>()
            .add_systems(Last, choose_limit);
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        let mut check = |screen: &str, menu: bool, change: &dyn Fn(&mut App)| {
            change(&mut app);
            for (chosen, focused, wanted) in [
                (None, true, menu.then_some(60)),
                (Some(144), true, Some(if menu { 60 } else { 144 })),
                (Some(30), true, Some(30)),
                (None, false, Some(15)),
                (Some(144), false, Some(15)),
            ] {
                app.world_mut().resource_mut::<Settings>().frame_rate_limit = chosen;
                if let Some(mut window) = app.world_mut().get_mut::<Window>(window) {
                    window.focused = focused;
                }
                app.update();
                assert_eq!(
                    app.world().resource::<FrameLimit>().0,
                    wanted,
                    "{screen}, limit {chosen:?}, in focus: {focused}"
                );
            }
        };
        fn to<S: bevy::state::state::FreelyMutableState>(state: S) -> impl Fn(&mut App) {
            move |app| {
                app.insert_resource(NextState::Pending(state.clone()))
                    .update()
            }
        }
        check("the main menu", true, &|_| {});
        check("play", false, &to(AppState::InGame));
        check("the inventory", false, &to(InGameOverlay::Inventory));
        check("the death screen", true, &to(InGameOverlay::Death));
        check("play again", false, &to(InGameOverlay::None));
        check("the in-game menu", true, &to(PauseState::Paused));
    }
}

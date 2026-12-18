//! The player's hunger: the hunger bar, saturation, and the exhaustion that
//! makes both fall (`specification/FOOD-AND-HUNGER.md`, Hunger, Saturation
//! and How hunger falls; `game-mechanics/FOOD.md`, Food, Food: saturation and
//! Food: exhaustion and falling hunger). A player whose hunger bar is low
//! cannot run (`specification/FOOD-AND-HUNGER.md`, When hunger is low or
//! empty; `specification/PLAYER.md`, Movement). In creative mode hunger has no
//! effect (`specification/GAME-MODES.md`), so it never stops running.
//! Starving, eating, healing and saving hunger are not here yet (issue #52);
//! the bar on screen is [`crate::hud::vitals`].
//!
//! Exhaustion is kept in whole units so that a tick sums no inexact floats:
//! one unit is 1/3000 of exhaustion, so every number of the game spec below is
//! a whole number of units.

use bevy::prelude::*;

use super::movement::Body;
use crate::difficulty::Difficulty;
use crate::modes::GameMode;
use crate::save::open_world::OpenWorld;
use crate::tick::TICKS_PER_SECOND;

/// How many points a full hunger bar holds (`game-mechanics/FOOD.md`, Food).
pub const MAX_HUNGER: u32 = 20;
/// At this many points or fewer the player cannot run
/// (`game-mechanics/FOOD.md`, Food).
pub const RUN_LIMIT: u32 = 6;
/// How many points saturation holds at most (`game-mechanics/FOOD.md`, Food:
/// saturation).
pub const MAX_SATURATION: u32 = 10;

/// Units in one whole of exhaustion (2.0 is 6000 units).
const UNITS_PER_EXHAUSTION: u32 = 3000;
/// The exhaustion that uses up one saturation point: 2.0 (`game-mechanics/FOOD.md`,
/// Food: exhaustion and falling hunger).
const UNITS_PER_SATURATION_POINT: u32 = 2 * UNITS_PER_EXHAUSTION;
/// The exhaustion that uses up one hunger point once saturation is empty: 4.0
/// (`game-mechanics/FOOD.md`, Food: exhaustion and falling hunger). Twice the
/// cost of a saturation point, as saturation empties twice as fast
/// (`game-mechanics/FOOD.md`, Food: saturation).
const UNITS_PER_HUNGER_POINT: u32 = 4 * UNITS_PER_EXHAUSTION;
/// Time adds 4.0 of exhaustion every 60 seconds (`game-mechanics/FOOD.md`,
/// Food: exhaustion and falling hunger): 12000 units in 1200 ticks.
const STEADY_UNITS_PER_TICK: u32 = 4 * UNITS_PER_EXHAUSTION / (60 * TICKS_PER_SECOND as u32);
/// Running adds 0.1 for each block run (`game-mechanics/FOOD.md`, Food:
/// exhaustion and falling hunger, table).
const RUN_UNITS_PER_BLOCK: u32 = UNITS_PER_EXHAUSTION / 10;
/// A jump adds 0.05.
const JUMP_UNITS: u32 = UNITS_PER_EXHAUSTION / 20;
/// A jump while running adds 0.2, in place of the plain jump's.
const RUNNING_JUMP_UNITS: u32 = UNITS_PER_EXHAUSTION / 5;
/// Breaking a block adds 0.005.
pub const BREAK_UNITS: u32 = UNITS_PER_EXHAUSTION / 200;
/// A hit adds 0.1.
pub const HIT_UNITS: u32 = UNITS_PER_EXHAUSTION / 10;

/// The player's hunger bar and saturation, in points, and the exhaustion that
/// is on its way to using them up. A player enters the world with a full bar
/// and no saturation.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerHunger {
    pub points: u32,
    /// Saturation, from 0 to [`MAX_SATURATION`]. It is used up before the
    /// hunger bar falls.
    pub saturation: u32,
    /// Exhaustion not yet spent, in units: less than the cost of the next
    /// point.
    pub exhaustion: u32,
    /// Exhaustion of work the player did since the last tick, in units. The
    /// body, breaking and hitting add it as it happens; the next tick of
    /// [`exhaust`] adds it to the store or, in creative mode and on peaceful,
    /// drops it, so no work ever makes hunger fall there.
    pub work: u32,
}

impl Default for PlayerHunger {
    fn default() -> Self {
        Self {
            points: MAX_HUNGER,
            saturation: 0,
            exhaustion: 0,
            work: 0,
        }
    }
}

impl PlayerHunger {
    /// Whether the bar is too low to run in the game mode `mode`.
    pub fn too_low_to_run(&self, mode: GameMode) -> bool {
        mode != GameMode::Creative && self.points <= RUN_LIMIT
    }

    /// Adds `units` of exhaustion and spends it: every full 2.0 uses up one
    /// saturation point while saturation is left, and every full 4.0 uses up
    /// one hunger point once it is empty. Hunger never goes below 0.
    fn add_exhaustion(&mut self, units: u32) {
        self.exhaustion += units;
        let saturation_used = (self.exhaustion / UNITS_PER_SATURATION_POINT).min(self.saturation);
        self.saturation -= saturation_used;
        self.exhaustion -= saturation_used * UNITS_PER_SATURATION_POINT;
        let hunger_used = self.exhaustion / UNITS_PER_HUNGER_POINT;
        self.exhaustion %= UNITS_PER_HUNGER_POINT;
        self.points = self.points.saturating_sub(hunger_used);
    }

    /// Notes the work of one tick of the body that moved from `from`: a jump
    /// (more while running) and the blocks run. Running while flying is
    /// creative only and never counts.
    pub fn note_movement(&mut self, body: &Body, from: Vec3) {
        if body.jumped {
            self.work += if body.running {
                RUNNING_JUMP_UNITS
            } else {
                JUMP_UNITS
            };
        }
        if body.running && !body.flying {
            let run = Vec2::new(body.feet.x - from.x, body.feet.z - from.z).length();
            self.work += (run * RUN_UNITS_PER_BLOCK as f32).round() as u32;
        }
    }
}

/// One tick of time passing: the work done since the last tick and the steady
/// exhaustion of time are added to the store, unless the player is in
/// creative mode or the world is on peaceful, where neither hunger nor
/// saturation falls (`specification/DIFFICULTY.md`, Hunger;
/// `specification/GAME-MODES.md`). Where there is no world to read a
/// difficulty from, the difficulty is not peaceful.
pub(super) fn exhaust(
    mode: Res<GameMode>,
    world: Option<Res<OpenWorld>>,
    mut players: Query<&mut PlayerHunger>,
) {
    let falls = *mode != GameMode::Creative
        && world.is_none_or(|world| world.difficulty != Difficulty::Peaceful);
    for mut hunger in &mut players {
        let work = std::mem::take(&mut hunger.work);
        if falls {
            hunger.add_exhaustion(STEADY_UNITS_PER_TICK + work);
        }
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;

    #[test]
    fn a_full_hunger_bar_lets_the_player_run() {
        assert!(!PlayerHunger::default().too_low_to_run(GameMode::Survival));
    }

    #[test]
    fn in_survival_a_hunger_bar_at_6_or_below_stops_running() {
        // game-mechanics/FOOD.md: the player cannot run at 6 or below.
        for points in 0..=6 {
            assert!(
                PlayerHunger {
                    points,
                    ..PlayerHunger::default()
                }
                .too_low_to_run(GameMode::Survival),
                "{points} points"
            );
        }
        assert!(
            !PlayerHunger {
                points: 7,
                ..PlayerHunger::default()
            }
            .too_low_to_run(GameMode::Survival),
            "7 points is above the limit"
        );
    }

    #[test]
    fn in_creative_hunger_never_stops_running() {
        // specification/GAME-MODES.md: in creative mode hunger has no effect.
        for points in 0..=MAX_HUNGER {
            assert!(
                !PlayerHunger {
                    points,
                    ..PlayerHunger::default()
                }
                .too_low_to_run(GameMode::Creative),
                "{points} points"
            );
        }
    }

    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;

    use crate::app_state::{AppState, PauseState};
    use crate::tick::TICK;

    /// Game ticks that have run, whatever the state.
    #[derive(Resource, Default)]
    struct Ticks(u32);

    fn count_tick(mut ticks: ResMut<Ticks>) {
        ticks.0 += 1;
    }

    /// An app in play with one player of the given hunger, one update a tick.
    fn app_in_play(hunger: PlayerHunger) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .init_resource::<GameMode>()
            .init_resource::<Ticks>()
            .add_systems(
                FixedUpdate,
                (count_tick, exhaust.run_if(crate::app_state::playing)),
            );
        app.world_mut().spawn(hunger);
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    fn run_ticks(app: &mut App, ticks: u32) {
        let start = app.world().resource::<Ticks>().0;
        while app.world().resource::<Ticks>().0 - start < ticks {
            app.update();
        }
        assert_eq!(app.world().resource::<Ticks>().0 - start, ticks);
    }

    fn hunger_of(app: &mut App) -> PlayerHunger {
        let mut players = app.world_mut().query::<&PlayerHunger>();
        let found: Vec<_> = players.iter(app.world()).copied().collect();
        assert_eq!(found.len(), 1, "one player");
        found[0]
    }

    fn in_world_on(app: &mut App, difficulty: Difficulty) {
        app.insert_resource(OpenWorld {
            id: None,
            name: "test".into(),
            difficulty,
            time_of_day: 0,
        });
    }

    #[test]
    fn a_new_player_has_no_saturation_and_no_exhaustion() {
        // game-mechanics/FOOD.md, Food: saturation: a new player and a player
        // returning after death start with saturation 0.
        let hunger = PlayerHunger::default();
        assert_eq!((hunger.saturation, hunger.exhaustion), (0, 0));
        assert_eq!(hunger.points, 20);
    }

    #[test]
    fn with_saturation_empty_1200_ticks_take_one_hunger_point() {
        // game-mechanics/FOOD.md, Food: exhaustion and falling hunger: time
        // adds 4.0 per 60 s and every full 4.0 takes one point, so a full bar
        // empties in 1200 s.
        let mut app = app_in_play(PlayerHunger::default());
        run_ticks(&mut app, 1200);
        let hunger = hunger_of(&mut app);
        assert_eq!((hunger.points, hunger.exhaustion), (19, 0));
    }

    #[test]
    fn hunger_does_not_fall_a_point_early() {
        let mut app = app_in_play(PlayerHunger::default());
        run_ticks(&mut app, 1199);
        assert_eq!(hunger_of(&mut app).points, 20);
    }

    #[test]
    fn saturation_empties_twice_as_fast_as_hunger() {
        // game-mechanics/FOOD.md: every full 2.0 takes one saturation point,
        // so 600 ticks (2.0 from time) take one.
        let mut app = app_in_play(PlayerHunger {
            saturation: 10,
            ..PlayerHunger::default()
        });
        run_ticks(&mut app, 600);
        assert_eq!(hunger_of(&mut app).saturation, 9);
    }

    #[test]
    fn hunger_does_not_fall_while_saturation_is_left() {
        // game-mechanics/FOOD.md: hunger falls only once saturation is empty.
        let mut app = app_in_play(PlayerHunger {
            saturation: 2,
            ..PlayerHunger::default()
        });
        run_ticks(&mut app, 1200);
        let hunger = hunger_of(&mut app);
        assert_eq!((hunger.points, hunger.saturation), (20, 0));
    }

    #[test]
    fn exhaustion_left_over_from_saturation_goes_on_to_hunger() {
        // game-mechanics/FOOD.md, Food: exhaustion and falling hunger: 2.0
        // uses up the last saturation point and the next 4.0 a hunger point,
        // also when 6.0 come at once (3000 units to 1.0).
        let mut hunger = PlayerHunger {
            saturation: 1,
            ..PlayerHunger::default()
        };
        hunger.add_exhaustion((2 + 4) * 3000);
        assert_eq!(
            (hunger.points, hunger.saturation, hunger.exhaustion),
            (19, 0, 0)
        );
    }

    #[test]
    fn work_is_spent_with_the_next_tick_on_top_of_time() {
        // game-mechanics/FOOD.md: 0.1 exhaustion for a hit, 3000 units to 1.0;
        // time adds 10 units a tick.
        let mut app = app_in_play(PlayerHunger {
            work: 300,
            ..PlayerHunger::default()
        });
        run_ticks(&mut app, 1);
        let hunger = hunger_of(&mut app);
        assert_eq!((hunger.work, hunger.exhaustion), (0, 310));
    }

    #[test]
    fn hunger_never_falls_below_0() {
        // specification/FOOD-AND-HUNGER.md, How hunger falls: hunger never
        // falls below empty.
        let mut app = app_in_play(PlayerHunger {
            points: 1,
            ..PlayerHunger::default()
        });
        run_ticks(&mut app, 2400);
        assert_eq!(hunger_of(&mut app).points, 0);
    }

    #[test]
    fn more_exhaustion_than_the_bar_holds_leaves_hunger_at_0() {
        // specification/FOOD-AND-HUNGER.md, How hunger falls: hunger never
        // falls below empty. Here 3 points' worth of exhaustion (4.0 each,
        // 3000 units to 1.0) come at once on a bar of 1.
        let mut hunger = PlayerHunger {
            points: 1,
            ..PlayerHunger::default()
        };
        hunger.add_exhaustion(3 * 4 * 3000);
        assert_eq!(hunger.points, 0);
    }

    #[test]
    fn nothing_falls_in_creative() {
        // specification/GAME-MODES.md: in creative mode neither hunger nor
        // saturation falls, and work adds nothing.
        let mut app = app_in_play(PlayerHunger {
            saturation: 5,
            work: 300,
            ..PlayerHunger::default()
        });
        *app.world_mut().resource_mut::<GameMode>() = GameMode::Creative;
        run_ticks(&mut app, 1200);
        let hunger = hunger_of(&mut app);
        assert_eq!(
            (hunger.points, hunger.saturation, hunger.exhaustion),
            (20, 5, 0)
        );
    }

    #[test]
    fn nothing_falls_on_peaceful() {
        // specification/DIFFICULTY.md, Hunger: on peaceful neither hunger nor
        // saturation falls, and work adds nothing.
        let mut app = app_in_play(PlayerHunger {
            saturation: 5,
            work: 300,
            ..PlayerHunger::default()
        });
        in_world_on(&mut app, Difficulty::Peaceful);
        run_ticks(&mut app, 1200);
        let hunger = hunger_of(&mut app);
        assert_eq!(
            (hunger.points, hunger.saturation, hunger.exhaustion),
            (20, 5, 0)
        );
    }

    #[test]
    fn hunger_falls_on_easy_medium_and_hard() {
        for difficulty in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            let mut app = app_in_play(PlayerHunger::default());
            in_world_on(&mut app, difficulty);
            run_ticks(&mut app, 1200);
            assert_eq!(hunger_of(&mut app).points, 19, "{difficulty:?}");
        }
    }

    fn walker(running: bool, flying: bool, jumped: bool) -> Body {
        Body {
            running,
            flying,
            jumped,
            ..Body::at(Vec3::new(1.0, 0.0, 0.0), 0.0)
        }
    }

    fn work_of(body: &Body) -> u32 {
        let mut hunger = PlayerHunger::default();
        hunger.note_movement(body, Vec3::ZERO);
        hunger.work
    }

    #[test]
    fn a_jump_adds_0_05_exhaustion() {
        // game-mechanics/FOOD.md, table: jump 0.05, which is 150 units. The
        // body stands where it started, so no run is counted.
        let mut hunger = PlayerHunger::default();
        hunger.note_movement(&walker(false, false, true), Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(hunger.work, 150);
    }

    #[test]
    fn a_jump_while_running_adds_0_2_in_place_of_the_plain_jump() {
        // game-mechanics/FOOD.md, table: jump while running 0.2 (600 units).
        let mut hunger = PlayerHunger::default();
        hunger.note_movement(&walker(true, false, true), Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(hunger.work, 600);
    }

    #[test]
    fn running_adds_0_1_exhaustion_per_block() {
        // game-mechanics/FOOD.md, table: running 0.1 per block (300 units).
        assert_eq!(work_of(&walker(true, false, false)), 300);
    }

    #[test]
    fn running_counts_the_horizontal_distance_only() {
        let mut hunger = PlayerHunger::default();
        let mut body = walker(true, false, false);
        body.feet.y = 5.0;
        hunger.note_movement(&body, Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(hunger.work, 0);
    }

    #[test]
    fn walking_adds_nothing() {
        assert_eq!(work_of(&walker(false, false, false)), 0);
    }

    #[test]
    fn running_while_flying_adds_nothing() {
        // Flying is creative only, where nothing falls; running while flying
        // is no run on the ground.
        assert_eq!(work_of(&walker(true, true, false)), 0);
    }
}

//! The player's hunger: the hunger bar, saturation, and the exhaustion that
//! makes both fall (`specification/FOOD-AND-HUNGER.md`, Hunger, Saturation
//! and How hunger falls; `game-mechanics/FOOD.md`, Food, Food: saturation and
//! Food: exhaustion and falling hunger). A player whose hunger bar is low
//! cannot run (`specification/FOOD-AND-HUNGER.md`, When hunger is low or
//! empty; `specification/PLAYER.md`, Movement). In creative mode hunger has no
//! effect (`specification/GAME-MODES.md`), so it never stops running. A
//! player whose bar is empty is starving and is hurt over time, as far as the
//! difficulty allows (`specification/FOOD-AND-HUNGER.md`, When hunger is low
//! or empty; `game-mechanics/PLAYER.md`, Player: health and healing).
//! A fed player heals over time, and each point healed costs exhaustion
//! (`specification/FOOD-AND-HUNGER.md`, Hunger and health;
//! `specification/DIFFICULTY.md`, Health regeneration). Eating fills the bar
//! and saturation ([`PlayerHunger::eat`], [`super::eating`]). Hunger is saved
//! with the world, with the player ([`crate::save::metadata`]); the bar on
//! screen is [`crate::hud::vitals`].
//!
//! Exhaustion is kept in whole units so that a tick sums no inexact floats:
//! one unit is 1/3000 of exhaustion, so every number of the game spec below is
//! a whole number of units.

use bevy::prelude::*;

use super::air::PlayerAir;
use super::health::MAX_HEALTH;
use super::movement::Body;
use crate::combat::damage::{Damage, Health, Source, Target};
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

/// How long an empty bar takes to hurt the player once: 4 seconds
/// (`game-mechanics/PLAYER.md`, Player: health and healing, Starving).
const STARVING_TICKS: u32 = 4 * TICKS_PER_SECOND as u32;

/// The hunger bar level from which a player heals: 18 points
/// (`game-mechanics/PLAYER.md`, Player: health and healing, Healing while fed).
const HEALING_LEVEL: u32 = 18;
/// How long a fed player takes to heal 1 point: 4 seconds (`game-mechanics/PLAYER.md`,
/// Player: health and healing, Healing while fed).
const FED_HEALING_TICKS: u32 = 4 * TICKS_PER_SECOND as u32;
/// How long fast healing, and healing on peaceful, take to heal 1 point: 0.5
/// seconds, which is 2 points a second (`game-mechanics/PLAYER.md`, Player:
/// health and healing, Fast healing and Peaceful).
const FAST_HEALING_TICKS: u32 = TICKS_PER_SECOND as u32 / 2;
/// Each point healed adds 6.0 exhaustion (`game-mechanics/PLAYER.md`, Player:
/// health and healing).
const HEALING_UNITS: u32 = 6 * UNITS_PER_EXHAUSTION;

/// The player's hunger bar and saturation, in points, and the exhaustion that
/// is on its way to using them up. A new player enters the world with a full
/// bar and no saturation; a saved world puts the player back with the hunger
/// it saved.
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
    /// body, breaking, hitting and healing add it as it happens; the next tick of
    /// [`exhaust`] adds it to the store or, in creative mode and on peaceful,
    /// drops it, so no work ever makes hunger fall there.
    pub work: u32,
    /// Ticks the bar has been empty, counting toward the next hurt from
    /// starving. It is 0 whenever the bar is above 0.
    pub starving: u32,
    /// Ticks the player has been allowed to heal, counting toward the next
    /// point. It is 0 whenever healing is not allowed.
    pub healing: u32,
}

impl Default for PlayerHunger {
    fn default() -> Self {
        Self {
            points: MAX_HUNGER,
            saturation: 0,
            exhaustion: 0,
            work: 0,
            starving: 0,
            healing: 0,
        }
    }
}

impl PlayerHunger {
    /// The hunger with every number brought within what play can reach, for
    /// hunger read from outside the game, such as a damaged save (`AGENTS.md`
    /// rule 28): the bar and saturation at most full, the store below the
    /// cost of a hunger point, the work at most what empties a full bar and
    /// full saturation (more could take nothing more), and each counter at
    /// most its longest wait.
    pub fn within_limits(self) -> Self {
        Self {
            points: self.points.min(MAX_HUNGER),
            saturation: self.saturation.min(MAX_SATURATION),
            exhaustion: self.exhaustion.min(UNITS_PER_HUNGER_POINT - 1),
            work: self.work.min(
                MAX_HUNGER * UNITS_PER_HUNGER_POINT + MAX_SATURATION * UNITS_PER_SATURATION_POINT,
            ),
            starving: self.starving.min(STARVING_TICKS),
            healing: self.healing.min(FED_HEALING_TICKS.max(FAST_HEALING_TICKS)),
        }
    }

    /// Eats a food of `food` hunger points (`specification/FOOD-AND-HUNGER.md`,
    /// Eating; `game-mechanics/FOOD.md`, Food: saturation): the bar fills by
    /// them up to full, the rest is lost, and saturation grows by all of them
    /// up to [`MAX_SATURATION`]. An empty bar filled ends starving at once.
    pub fn eat(&mut self, food: u32) {
        self.points = (self.points + food).min(MAX_HUNGER);
        self.saturation = (self.saturation + food).min(MAX_SATURATION);
        self.starving = 0;
    }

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

/// How far starving may lower the health of a player on `difficulty`, as
/// the health it stops at (`game-mechanics/PLAYER.md`, Player: health and
/// healing, Starving): easy 10; medium and hard 0, so that it can kill.
/// Peaceful has none: hunger never hurts there (`specification/DIFFICULTY.md`).
fn starving_floor(difficulty: Difficulty) -> Option<f32> {
    match difficulty {
        Difficulty::Peaceful => None,
        Difficulty::Easy => Some(10.0),
        Difficulty::Medium | Difficulty::Hard => Some(0.0),
    }
}

/// One tick of an empty bar: every 4 seconds it takes 1 health point, as far
/// as the world's difficulty allows (`game-mechanics/PLAYER.md`, Player:
/// health and healing, Starving). The damage rule keeps creative mode safe
/// (`specification/TOOLS-AND-WEAPONS.md`, The damage rule). Without a world
/// there is no difficulty to read, so nothing hurts.
pub(super) fn starve(
    mode: Res<GameMode>,
    world: Option<Res<OpenWorld>>,
    mut players: Query<(&mut PlayerHunger, &mut Health)>,
) {
    let floor = world.and_then(|world| starving_floor(world.difficulty));
    for (mut hunger, mut health) in &mut players {
        if hunger.points > 0 {
            hunger.starving = 0;
            continue;
        }
        hunger.starving += 1;
        if hunger.starving < STARVING_TICKS {
            continue;
        }
        hunger.starving = 0;
        let amount = floor.map_or(0.0, |floor| (health.points - floor).clamp(0.0, 1.0));
        if amount > 0.0 {
            health.take(
                Target::Player(*mode),
                Damage {
                    source: Source::Starving,
                    amount,
                },
            );
        }
    }
}

/// How many ticks the player waits for each point of health, or `None` where
/// no health comes back (`game-mechanics/PLAYER.md`, Player: health and
/// healing). Peaceful heals fast with or without food; on the other
/// difficulties a full bar with saturation left heals fast and a bar of 18 or
/// more heals at the fed rate. Without a world there is no difficulty to read,
/// so nothing heals.
fn healing_period(difficulty: Option<Difficulty>, hunger: &PlayerHunger) -> Option<u32> {
    let fast = difficulty? == Difficulty::Peaceful
        || (hunger.points == MAX_HUNGER && hunger.saturation > 0);
    if fast {
        Some(FAST_HEALING_TICKS)
    } else if hunger.points >= HEALING_LEVEL {
        Some(FED_HEALING_TICKS)
    } else {
        None
    }
}

/// One tick of healing: when the player has been allowed to heal for the
/// period that applies, 1 health point comes back, never above the maximum,
/// and it adds 6.0 exhaustion for the next tick of [`exhaust`] (which drops it
/// on peaceful and in creative mode). A player at full health is not healing,
/// and one whose health is gone is left to the death flow. While the air is
/// empty under water nothing heals, on every difficulty
/// (`game-mechanics/PLAYER.md`, Player: falls, air and drowning).
pub(super) fn heal(
    world: Option<Res<OpenWorld>>,
    mut players: Query<(&mut PlayerHunger, &mut Health, Option<&PlayerAir>)>,
) {
    let difficulty = world.map(|world| world.difficulty);
    for (mut hunger, mut health, air) in &mut players {
        let drowning = air.is_some_and(|air| air.is_empty());
        let period = healing_period(difficulty, &hunger)
            .filter(|_| !drowning && !health.is_gone() && health.points < MAX_HEALTH);
        let Some(period) = period else {
            hunger.healing = 0;
            continue;
        };
        hunger.healing += 1;
        if hunger.healing < period {
            continue;
        }
        hunger.healing = 0;
        health.points = (health.points + 1.0).min(MAX_HEALTH);
        hunger.work += HEALING_UNITS;
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;

    // AGENTS.md rule 28: hunger read from a damaged save is brought within
    // what play can reach (the bar at most game-mechanics/FOOD.md's 20,
    // saturation at most its 10), so that a tick never overflows a count.
    #[test]
    fn hunger_from_outside_is_brought_within_limits() {
        let damaged = PlayerHunger {
            points: u32::MAX,
            saturation: u32::MAX,
            exhaustion: u32::MAX,
            work: u32::MAX,
            starving: u32::MAX,
            healing: u32::MAX,
        };
        let mut hunger = damaged.within_limits();
        assert_eq!(
            (hunger.points, hunger.saturation),
            (MAX_HUNGER, MAX_SATURATION)
        );
        let work = std::mem::take(&mut hunger.work);
        hunger.add_exhaustion(STEADY_UNITS_PER_TICK + work);
        hunger.starving += 1;
        hunger.healing += 1;
        assert_eq!(hunger.points, 0, "the most work empties the bar");
    }

    // Hunger that play can reach is kept as it is.
    #[test]
    fn hunger_within_limits_is_kept() {
        let hunger = PlayerHunger {
            points: 3,
            saturation: 1,
            exhaustion: UNITS_PER_HUNGER_POINT - 1,
            work: HEALING_UNITS + RUNNING_JUMP_UNITS,
            starving: STARVING_TICKS - 1,
            healing: FED_HEALING_TICKS - 1,
        };
        assert_eq!(hunger.within_limits(), hunger);
    }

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
    use crate::player::health::full_health;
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
                (
                    count_tick,
                    (exhaust, starve, heal)
                        .chain()
                        .run_if(crate::app_state::playing),
                ),
            );
        app.world_mut().spawn((hunger, full_health()));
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

    fn health_of(app: &mut App) -> f32 {
        let mut players = app.world_mut().query::<&Health>();
        let found: Vec<_> = players.iter(app.world()).map(|h| h.points).collect();
        assert_eq!(found.len(), 1, "one player");
        found[0]
    }

    fn set_health(app: &mut App, points: f32) {
        let mut players = app.world_mut().query::<&mut Health>();
        for mut health in players.iter_mut(app.world_mut()) {
            health.points = points;
        }
    }

    fn set_points(app: &mut App, points: u32) {
        let mut players = app.world_mut().query::<&mut PlayerHunger>();
        for mut hunger in players.iter_mut(app.world_mut()) {
            hunger.points = points;
        }
    }

    /// An app with a player whose bar is empty, in a world on `difficulty`.
    fn starving_on(difficulty: Difficulty) -> App {
        let mut app = app_in_play(PlayerHunger {
            points: 0,
            ..PlayerHunger::default()
        });
        in_world_on(&mut app, difficulty);
        app
    }

    #[test]
    fn with_an_empty_bar_80_ticks_take_1_health_point() {
        // game-mechanics/PLAYER.md, Player: health and healing, Starving: 1
        // point every 4 seconds (20 ticks a second), on hard where nothing
        // stops it.
        let mut app = starving_on(Difficulty::Hard);
        run_ticks(&mut app, 79);
        assert_eq!(health_of(&mut app), 20.0, "not a tick early");
        run_ticks(&mut app, 1);
        assert_eq!(health_of(&mut app), 19.0);
    }

    #[test]
    fn with_an_empty_bar_every_further_80_ticks_take_another_point() {
        // game-mechanics/PLAYER.md, Player: health and healing, Starving: 1 point every 4
        // seconds.
        let mut app = starving_on(Difficulty::Hard);
        run_ticks(&mut app, 80 * 3);
        assert_eq!(health_of(&mut app), 17.0);
    }

    #[test]
    fn a_bar_above_0_does_not_hurt() {
        // specification/FOOD-AND-HUNGER.md, When hunger is low or empty: only
        // an empty bar is starving.
        let mut app = app_in_play(PlayerHunger {
            points: 1,
            ..PlayerHunger::default()
        });
        in_world_on(&mut app, Difficulty::Hard);
        run_ticks(&mut app, 80 * 3);
        assert_eq!(health_of(&mut app), 20.0);
    }

    #[test]
    fn a_bar_filled_again_starts_the_wait_for_the_next_hurt_anew() {
        // specification/FOOD-AND-HUNGER.md, When hunger is low or empty: eating ends
        // starving at once; game-mechanics/PLAYER.md, Player: health and healing,
        // Starving: 1 point every 4 seconds of an empty bar, so the 4 seconds start again
        // when the bar is empty again.
        let mut app = starving_on(Difficulty::Hard);
        run_ticks(&mut app, 79);
        set_points(&mut app, 1);
        run_ticks(&mut app, 1);
        set_points(&mut app, 0);
        run_ticks(&mut app, 79);
        assert_eq!(health_of(&mut app), 20.0, "79 ticks after the bar emptied");
        run_ticks(&mut app, 1);
        assert_eq!(health_of(&mut app), 19.0);
    }

    #[test]
    fn on_easy_starving_stops_at_10_health() {
        // game-mechanics/PLAYER.md, Player: health and healing, Starving: easy stops at 10
        // health.
        let mut app = starving_on(Difficulty::Easy);
        run_ticks(&mut app, 80 * 15);
        assert_eq!(health_of(&mut app), 10.0);
    }

    #[test]
    fn on_medium_starving_can_kill() {
        // game-mechanics/PLAYER.md, Player: health and healing, Starving: medium never
        // stops and can kill; specification/TOOLS-AND-WEAPONS.md, The damage rule: no
        // health left is dead.
        let mut app = starving_on(Difficulty::Medium);
        run_ticks(&mut app, 80 * 25);
        assert_eq!(health_of(&mut app), 0.0);
    }

    #[test]
    fn on_hard_starving_can_kill() {
        // game-mechanics/PLAYER.md, Player: health and healing, Starving: hard never stops
        // and can kill; specification/TOOLS-AND-WEAPONS.md, The damage rule: no health left is dead.
        let mut app = starving_on(Difficulty::Hard);
        run_ticks(&mut app, 80 * 25);
        assert_eq!(health_of(&mut app), 0.0);
    }

    #[test]
    fn starving_takes_only_what_is_left_above_its_floor() {
        // game-mechanics/PLAYER.md, Player: health and healing, Starving: easy stops at 10
        // health, so from 10.5 a hurt takes the half point and no more.
        let mut app = starving_on(Difficulty::Easy);
        set_health(&mut app, 10.5);
        run_ticks(&mut app, 80);
        assert_eq!(health_of(&mut app), 10.0);
    }

    #[test]
    fn a_player_below_the_floor_is_not_hurt_by_starving() {
        // game-mechanics/PLAYER.md, Player: health and healing, Starving: easy stops at 10
        // health, so a player already below 10 is not hurt.
        let mut app = starving_on(Difficulty::Easy);
        set_health(&mut app, 4.0);
        run_ticks(&mut app, 160);
        assert_eq!(health_of(&mut app), 4.0);
    }

    #[test]
    fn on_peaceful_starving_never_hurts() {
        // game-mechanics/PLAYER.md, Player: health and healing, Starving, peaceful: no
        // starving; specification/DIFFICULTY.md: hunger never harms the player there.
        let mut app = starving_on(Difficulty::Peaceful);
        run_ticks(&mut app, 80 * 3);
        assert_eq!(health_of(&mut app), 20.0);
    }

    #[test]
    fn in_creative_starving_never_hurts() {
        // specification/TOOLS-AND-WEAPONS.md, The damage rule: in creative
        // mode the player takes no damage.
        let mut app = starving_on(Difficulty::Hard);
        *app.world_mut().resource_mut::<GameMode>() = GameMode::Creative;
        run_ticks(&mut app, 80 * 3);
        assert_eq!(health_of(&mut app), 20.0);
    }

    #[test]
    fn without_a_world_there_is_no_difficulty_and_starving_does_not_hurt() {
        // No spec states this: the difficulty is read from the world, so with
        // none there is nothing that allows starving.
        let mut app = app_in_play(PlayerHunger {
            points: 0,
            ..PlayerHunger::default()
        });
        run_ticks(&mut app, 80 * 3);
        assert_eq!(health_of(&mut app), 20.0);
    }

    fn in_world_on(app: &mut App, difficulty: Difficulty) {
        app.insert_resource(OpenWorld {
            id: None,
            name: "test".into(),
            difficulty,
            time_of_day: 0,
        });
    }

    /// An app with a hurt player (10 health) whose bar holds `points` and
    /// `saturation`, in a world on `difficulty`.
    fn hurt_on(difficulty: Difficulty, points: u32, saturation: u32) -> App {
        let mut app = app_in_play(PlayerHunger {
            points,
            saturation,
            ..PlayerHunger::default()
        });
        in_world_on(&mut app, difficulty);
        set_health(&mut app, 10.0);
        app
    }

    #[test]
    fn a_fed_player_heals_1_point_every_80_ticks() {
        // game-mechanics/PLAYER.md, Player: health and healing, Healing while fed:
        // 1 point every 4 seconds (20 ticks a second) while the bar is at 18 or
        // more; easy, medium and hard heal by the same rules.
        for difficulty in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            let mut app = hurt_on(difficulty, 18, 0);
            run_ticks(&mut app, 79);
            assert_eq!(
                health_of(&mut app),
                10.0,
                "{difficulty:?}: not a tick early"
            );
            run_ticks(&mut app, 1);
            assert_eq!(health_of(&mut app), 11.0, "{difficulty:?}");
        }
    }

    #[test]
    fn a_fed_player_heals_on_every_further_80_ticks() {
        // game-mechanics/PLAYER.md, Player: health and healing, Healing while fed:
        // 1 point every 4 seconds. The first point's exhaustion takes the bar
        // from 20 to 19, still above 18.
        let mut app = hurt_on(Difficulty::Hard, 20, 0);
        run_ticks(&mut app, 159);
        assert_eq!(health_of(&mut app), 11.0, "not a tick early");
        run_ticks(&mut app, 1);
        assert_eq!(health_of(&mut app), 12.0);
    }

    #[test]
    fn a_bar_below_18_does_not_heal() {
        // game-mechanics/PLAYER.md, Player: health and healing, Healing while fed:
        // only while the hunger bar is at 18 or more;
        // specification/FOOD-AND-HUNGER.md, Hunger and health: below that level
        // health stops coming back.
        let mut app = hurt_on(Difficulty::Easy, 17, 0);
        run_ticks(&mut app, 200);
        assert_eq!(health_of(&mut app), 10.0);
    }

    #[test]
    fn a_bar_that_falls_below_18_starts_the_wait_for_the_next_point_anew() {
        // specification/FOOD-AND-HUNGER.md, Hunger and health: health stops coming
        // back below the level and starts again once the player has eaten enough;
        // game-mechanics/PLAYER.md, Player: health and healing, Healing while fed:
        // 1 point every 4 seconds of a bar at 18 or more.
        let mut app = hurt_on(Difficulty::Easy, 18, 0);
        run_ticks(&mut app, 79);
        set_points(&mut app, 17);
        run_ticks(&mut app, 1);
        set_points(&mut app, 18);
        run_ticks(&mut app, 79);
        assert_eq!(health_of(&mut app), 10.0, "79 ticks after the bar rose");
        run_ticks(&mut app, 1);
        assert_eq!(health_of(&mut app), 11.0);
    }

    #[test]
    fn a_full_bar_with_saturation_heals_1_point_every_10_ticks() {
        // game-mechanics/PLAYER.md, Player: health and healing, Fast healing: 1
        // point every 0.5 seconds while the bar is full and saturation is left.
        let mut app = hurt_on(Difficulty::Hard, 20, 10);
        run_ticks(&mut app, 9);
        assert_eq!(health_of(&mut app), 10.0, "not a tick early");
        run_ticks(&mut app, 1);
        assert_eq!(health_of(&mut app), 11.0);
    }

    #[test]
    fn a_full_bar_without_saturation_heals_at_the_fed_rate() {
        // game-mechanics/PLAYER.md, Player: health and healing, Fast healing: fast
        // only while saturation is left; otherwise Healing while fed, 1 point
        // every 4 seconds.
        let mut app = hurt_on(Difficulty::Hard, 20, 0);
        run_ticks(&mut app, 79);
        assert_eq!(health_of(&mut app), 10.0);
        run_ticks(&mut app, 1);
        assert_eq!(health_of(&mut app), 11.0);
    }

    #[test]
    fn a_bar_of_19_with_saturation_heals_at_the_fed_rate() {
        // game-mechanics/PLAYER.md, Player: health and healing, Fast healing: fast
        // only while the bar is full.
        let mut app = hurt_on(Difficulty::Hard, 19, 10);
        run_ticks(&mut app, 79);
        assert_eq!(health_of(&mut app), 10.0);
        run_ticks(&mut app, 1);
        assert_eq!(health_of(&mut app), 11.0);
    }

    #[test]
    fn easy_medium_and_hard_heal_at_the_same_speed() {
        // specification/DIFFICULTY.md, Health regeneration: easy, medium and hard
        // heal by the same rules and at the same speed; game-mechanics/PLAYER.md,
        // Player: health and healing, Fast healing: 1 point every 0.5 seconds.
        for difficulty in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            let mut app = hurt_on(difficulty, 20, 10);
            run_ticks(&mut app, 10);
            assert_eq!(health_of(&mut app), 11.0, "{difficulty:?}");
        }
    }

    #[test]
    fn each_point_healed_uses_up_3_saturation_points() {
        // game-mechanics/PLAYER.md, Player: health and healing: each point healed
        // costs 6.0 exhaustion, which is 3 saturation points (2.0 each). The
        // point comes at tick 10 and its exhaustion is spent at tick 11; time's
        // 11 ticks add only 0.11 of exhaustion, too little for a saturation point.
        let mut app = hurt_on(Difficulty::Hard, 20, 10);
        run_ticks(&mut app, 11);
        let hunger = hunger_of(&mut app);
        assert_eq!((hunger.points, hunger.saturation), (20, 7));
    }

    #[test]
    fn a_player_at_full_health_uses_up_no_saturation_on_healing() {
        // specification/FOOD-AND-HUNGER.md, Hunger and health: healing costs food
        // for each step of health regained, so none at full health. Time's 11
        // ticks add too little exhaustion for a saturation point.
        let mut app = hurt_on(Difficulty::Hard, 20, 10);
        set_health(&mut app, 20.0);
        run_ticks(&mut app, 11);
        assert_eq!(hunger_of(&mut app).saturation, 10);
    }

    #[test]
    fn with_no_saturation_each_point_healed_uses_up_1_5_hunger_points() {
        // game-mechanics/PLAYER.md, Player: health and healing: 6.0 exhaustion
        // per point, which is 1.5 hunger points (4.0 each) once saturation is
        // empty. The point comes at tick 80 and its exhaustion is spent at tick 81
        // together with the exhaustion of time, 4.0 a minute, of 81 ticks (0.27):
        // 6.27 is one hunger point (4.0) and 2.27 over (3000 units to 1.0).
        let mut app = hurt_on(Difficulty::Hard, 20, 0);
        run_ticks(&mut app, 81);
        let hunger = hunger_of(&mut app);
        assert_eq!((hunger.points, hunger.exhaustion), (19, 6000 + 810));
    }

    #[test]
    fn a_part_of_a_point_healed_costs_as_much_as_a_whole_one() {
        // No spec states the cost of a part of a point; the step that heals 19.5
        // to 20 costs the same 6.0 as any other (3 saturation points,
        // game-mechanics/PLAYER.md, Player: health and healing).
        let mut app = hurt_on(Difficulty::Hard, 20, 10);
        set_health(&mut app, 19.5);
        run_ticks(&mut app, 11);
        assert_eq!(hunger_of(&mut app).saturation, 7);
    }

    #[test]
    fn healing_never_takes_health_above_the_maximum() {
        // game-mechanics/PLAYER.md, Player: health and healing: the maximum is 20
        // points, so 19.5 heals to 20.0 and stays there.
        let mut app = hurt_on(Difficulty::Hard, 20, 10);
        set_health(&mut app, 19.5);
        run_ticks(&mut app, 10);
        assert_eq!(health_of(&mut app), 20.0);
        run_ticks(&mut app, 100);
        assert_eq!(health_of(&mut app), 20.0, "stays at the maximum");
    }

    #[test]
    fn on_peaceful_health_comes_back_at_2_points_a_second_without_food() {
        // game-mechanics/PLAYER.md, Player: health and healing, Peaceful: 2 points
        // per second with or without food (20 ticks a second); the bar is empty.
        let mut app = hurt_on(Difficulty::Peaceful, 0, 0);
        run_ticks(&mut app, 19);
        assert_eq!(health_of(&mut app), 11.0, "1 point after 10 ticks");
        run_ticks(&mut app, 1);
        assert_eq!(health_of(&mut app), 12.0, "2 points after 20 ticks");
    }

    #[test]
    fn healing_on_peaceful_leaves_the_hunger_bar_full() {
        // specification/FOOD-AND-HUNGER.md, Hunger and health: because hunger does
        // not fall on peaceful, healing there leaves the hunger bar full (and
        // saturation as it was). 200 ticks heal all of the 19 missing points.
        let mut app = hurt_on(Difficulty::Peaceful, 20, 5);
        set_health(&mut app, 1.0);
        run_ticks(&mut app, 200);
        assert_eq!(health_of(&mut app), 20.0, "healed");
        let hunger = hunger_of(&mut app);
        assert_eq!(
            (hunger.points, hunger.saturation, hunger.exhaustion),
            (20, 5, 0)
        );
    }

    #[test]
    fn nothing_heals_while_the_air_is_empty_under_water() {
        // game-mechanics/PLAYER.md, Player: falls, air and drowning: while air
        // is empty and the eyes are under water the player does not heal on
        // any difficulty, not on peaceful, not while fed and not by fast
        // healing. Air is empty only under water (super::air::PlayerAir).
        for (difficulty, points, saturation) in [
            (Difficulty::Peaceful, 0, 0),
            (Difficulty::Hard, 18, 0),
            (Difficulty::Easy, 20, 10),
        ] {
            let mut app = hurt_on(difficulty, points, saturation);
            let mut players = app
                .world_mut()
                .query_filtered::<Entity, With<PlayerHunger>>();
            let players: Vec<_> = players.iter(app.world()).collect();
            for player in players {
                app.world_mut().entity_mut(player).insert(PlayerAir {
                    units: 0,
                    ..PlayerAir::default()
                });
            }
            run_ticks(&mut app, 200);
            assert_eq!(
                health_of(&mut app),
                10.0,
                "{difficulty:?} {points}/{saturation}"
            );
        }
    }

    #[test]
    fn healing_goes_on_with_air_left() {
        // game-mechanics/PLAYER.md, Player: health and healing, Peaceful: 2
        // points per second; only empty air stops it, so a player with air
        // left heals as before.
        let mut app = hurt_on(Difficulty::Peaceful, 0, 0);
        let mut players = app
            .world_mut()
            .query_filtered::<Entity, With<PlayerHunger>>();
        let players: Vec<_> = players.iter(app.world()).collect();
        for player in players {
            app.world_mut().entity_mut(player).insert(PlayerAir {
                units: 4,
                ..PlayerAir::default()
            });
        }
        run_ticks(&mut app, 20);
        assert_eq!(health_of(&mut app), 12.0);
    }

    #[test]
    fn a_player_without_health_is_not_healed() {
        // specification/TOOLS-AND-WEAPONS.md, The damage rule: no health left is
        // dead; a dead player does not heal back (the death screen decides what
        // comes next). Fast healing would give a point by tick 10.
        let mut app = hurt_on(Difficulty::Hard, 20, 10);
        set_health(&mut app, 0.0);
        run_ticks(&mut app, 200);
        assert_eq!(health_of(&mut app), 0.0);
    }

    #[test]
    fn without_a_world_there_is_no_difficulty_and_nothing_heals() {
        // No spec states this: the difficulty is read from the world, so with
        // none there is nothing that allows healing.
        let mut app = app_in_play(PlayerHunger {
            saturation: 10,
            ..PlayerHunger::default()
        });
        set_health(&mut app, 10.0);
        run_ticks(&mut app, 200);
        assert_eq!(health_of(&mut app), 10.0);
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

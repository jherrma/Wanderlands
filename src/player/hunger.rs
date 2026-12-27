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
//! and saturation ([`super::eating`]). Hunger is saved
//! with the world, with the player ([`crate::save::metadata`]); the bar on
//! screen is [`crate::hud::vitals`].
//!
//! How hunger falls, starving, healing, what eating gives and what setting the
//! world to a difficulty does to the bar are in the script
//! `data/scripts/core/hunger.lua` ([`HungerScript`]). What the code here says by
//! itself is what a bar and a saved world can hold, and at which level running
//! ends, which the movement reads and which stays in Rust with it (`TOOLS.md`,
//! Game tick and movement).
//!
//! Exhaustion is kept in whole units so that a tick sums no inexact floats:
//! one unit is 1/3000 of exhaustion, so every number of the game spec is a whole
//! number of units.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::air::PlayerAir;
use super::health::MAX_HEALTH;
use super::movement::Body;
use crate::combat::damage::{Damage, Health, Source, Target};
use crate::difficulty::Difficulty;
use crate::messages::MessageLog;
use crate::modes::GameMode;
use crate::scripting::hunger::{Deed, HungerScript};
use crate::scripting::stopped::answer;
use crate::tick::TICKS_PER_SECOND;

/// How many points a full hunger bar holds (`game-mechanics/FOOD.md`, Food).
pub const MAX_HUNGER: u32 = 20;
/// At this many points or fewer the player cannot run
/// (`game-mechanics/FOOD.md`, Food).
pub const RUN_LIMIT: u32 = 6;
/// How many points saturation holds at most (`game-mechanics/FOOD.md`, Food:
/// saturation).
pub const MAX_SATURATION: u32 = 10;

/// The most exhaustion that is not spent yet, in units: less than the 4.0 that
/// use up a hunger point (`game-mechanics/FOOD.md`, Food: exhaustion and falling
/// hunger).
const MOST_EXHAUSTION: u32 = 4 * UNITS_PER_EXHAUSTION - 1;
/// Units in one whole of exhaustion, as the script counts them.
const UNITS_PER_EXHAUSTION: u32 = 3000;
/// The most work of one tick, in units: what empties a full bar and full
/// saturation, 4.0 for each point of the one and 2.0 for each of the other. More
/// could take nothing more.
pub const MOST_WORK: u32 = (4 * MAX_HUNGER + 2 * MAX_SATURATION) * UNITS_PER_EXHAUSTION;
/// The most ticks counted toward the next hurt from starving or the next point of
/// healing: 4 seconds (`game-mechanics/PLAYER.md`, Player: health and healing).
pub const MOST_TICKS: u32 = 4 * TICKS_PER_SECOND as u32;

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
            exhaustion: self.exhaustion.min(MOST_EXHAUSTION),
            work: self.work.min(MOST_WORK),
            starving: self.starving.min(MOST_TICKS),
            healing: self.healing.min(MOST_TICKS),
        }
    }

    /// Adds the exhaustion `units` of work the player did.
    pub fn tire(&mut self, units: u32) {
        self.work = self.work.saturating_add(units);
    }

    /// Whether the bar is too low to run in the game mode `mode`.
    pub fn too_low_to_run(&self, mode: GameMode) -> bool {
        mode != GameMode::Creative && self.points <= RUN_LIMIT
    }

    /// Notes the work of one tick of the body that moved from `from`: a jump
    /// (more while running) and the blocks run or swum. Running while flying is
    /// creative only and never counts. `work` says how many units each costs.
    pub fn note_movement(&mut self, body: &Body, from: Vec3, mut work: impl FnMut(Deed) -> u32) {
        if body.jumped {
            self.tire(work(if body.running {
                Deed::RunningJump
            } else {
                Deed::Jump
            }));
        }
        let moving = if body.running && !body.flying {
            Deed::Run
        } else if body.swimming {
            Deed::Swim
        } else {
            return;
        };
        let moved = Vec2::new(body.feet.x - from.x, body.feet.z - from.z).length();
        self.tire((moved * work(moving) as f32).round() as u32);
    }
}

/// What a system needs to tell the hunger of every player that the world was set
/// to a difficulty.
#[derive(SystemParam)]
pub struct Hungers<'w, 's> {
    players: Query<'w, 's, &'static mut PlayerHunger>,
    script: NonSendMut<'w, HungerScript>,
    messages: Option<ResMut<'w, MessageLog>>,
}

impl Hungers<'_, '_> {
    /// The world was set to `difficulty`, which on peaceful fills the bar and
    /// saturation (`specification/DIFFICULTY.md`, Hunger). A bar that is no longer
    /// empty ends starving.
    pub fn difficulty_set(&mut self, difficulty: Difficulty) {
        for mut hunger in &mut self.players {
            let after = self.script.difficulty_set(*hunger, difficulty);
            if let Some(mut after) = answer(after, &mut self.messages) {
                if after.points > 0 {
                    after.starving = 0;
                }
                *hunger = after;
            }
        }
    }
}

/// One tick of time passing: the work done since the last tick and the steady
/// exhaustion of time make saturation and the bar fall, unless the player is in
/// creative mode or the world is on peaceful (`specification/DIFFICULTY.md`,
/// Hunger; `specification/GAME-MODES.md`).
pub(super) fn exhaust(
    difficulty: Option<Res<Difficulty>>,
    mut script: NonSendMut<HungerScript>,
    mut messages: Option<ResMut<MessageLog>>,
    mut players: Query<(&GameMode, &mut PlayerHunger)>,
) {
    let difficulty = difficulty.as_deref().copied();
    for (mode, mut hunger) in &mut players {
        let after = script.exhaust(*hunger, mode.is_creative(), difficulty);
        match answer(after, &mut messages) {
            Some(after) => *hunger = after,
            None => hunger.work = 0,
        }
    }
}

/// One tick of an empty bar, which hurts from time to time, as far as the world's
/// difficulty allows (`game-mechanics/PLAYER.md`, Player: health and healing,
/// Starving). The damage rule keeps creative mode safe
/// (`specification/TOOLS-AND-WEAPONS.md`, The damage rule).
pub(super) fn starve(
    difficulty: Option<Res<Difficulty>>,
    mut script: NonSendMut<HungerScript>,
    mut messages: Option<ResMut<MessageLog>>,
    mut players: Query<(&GameMode, &mut PlayerHunger, &mut Health)>,
) {
    let difficulty = difficulty.as_deref().copied();
    for (mode, mut hunger, mut health) in &mut players {
        if hunger.points > 0 {
            hunger.starving = 0;
            continue;
        }
        let starved = script.starve(hunger.starving, health.points, difficulty);
        let Some((amount, ticks)) = answer(starved, &mut messages) else {
            continue;
        };
        hunger.starving = ticks;
        let source = Source::Starving;
        health.take(Target::Player(*mode), Damage { source, amount });
    }
}

/// One tick of healing: health comes back from time to time, never above the
/// maximum, and costs exhaustion, which the next tick of [`exhaust`] spends (and
/// drops on peaceful and in creative mode). A player at full health is not healing,
/// and one whose health is gone is left to the death flow. While the air is
/// empty under water nothing heals, on every difficulty
/// (`game-mechanics/PLAYER.md`, Player: falls, air and drowning).
pub(super) fn heal(
    difficulty: Option<Res<Difficulty>>,
    mut script: NonSendMut<HungerScript>,
    mut messages: Option<ResMut<MessageLog>>,
    mut players: Query<(&mut PlayerHunger, &mut Health, Option<&PlayerAir>)>,
) {
    let difficulty = difficulty.as_deref().copied();
    for (mut hunger, mut health, air) in &mut players {
        if health.is_gone() || health.points >= MAX_HEALTH {
            hunger.healing = 0;
            continue;
        }
        let no_air = air.is_some_and(|air| air.is_empty());
        let healed = script.heal(&hunger, no_air, difficulty);
        let Some(healed) = answer(healed, &mut messages) else {
            continue;
        };
        hunger.healing = healed.ticks;
        if healed.points > 0.0 {
            health.points = (health.points + healed.points).min(MAX_HEALTH);
        }
        hunger.tire(healed.work);
    }
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::player::testing::OwnPlayer;
    use crate::scripting::each_world::ScriptsOfEachWorld;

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
        let hunger = damaged.within_limits();
        assert_eq!(
            (hunger.points, hunger.saturation),
            (MAX_HUNGER, MAX_SATURATION)
        );
        let mut script = HungerScript::default();
        let hard = Some(Difficulty::Hard);
        assert!(matches!(
            script.starve(hunger.starving, 20.0, hard),
            Ok(Some(_))
        ));
        assert!(matches!(script.heal(&hunger, false, hard), Ok(Some(_))));
        let after = script.exhaust(hunger, false, hard).ok().flatten();
        let points = after.map(|after| after.points);
        assert_eq!(points, Some(0), "the most work empties the bar");
    }

    // Hunger that play can reach is kept as it is.
    #[test]
    fn hunger_within_limits_is_kept() {
        let hunger = PlayerHunger {
            points: 3,
            saturation: 1,
            // game-mechanics/FOOD.md: just below 4.0; 6.0 for a point healed and
            // 0.2 for a running jump. game-mechanics/PLAYER.md: 4 seconds.
            exhaustion: 11_999,
            work: 18_600,
            starving: 79,
            healing: 79,
        };
        assert_eq!(hunger.within_limits(), hunger);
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
            .add_plugins(crate::combat::damage::DamagePlugin)
            .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .init_resource::<crate::modes::WorldMode>()
            .init_resource::<Ticks>()
            .init_script::<HungerScript>()
            .add_systems(
                FixedUpdate,
                (
                    count_tick,
                    (exhaust, starve, heal)
                        .chain()
                        .run_if(crate::app_state::playing),
                ),
            );
        app.world_mut()
            .spawn((GameMode::Survival, hunger, full_health()));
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
        app.play_in(GameMode::Creative);
        run_ticks(&mut app, 80 * 3);
        assert_eq!(health_of(&mut app), 20.0);
    }

    fn in_world_on(app: &mut App, difficulty: Difficulty) {
        app.insert_resource(difficulty);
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
    fn nothing_falls_in_creative() {
        // specification/GAME-MODES.md: in creative mode neither hunger nor
        // saturation falls, and work adds nothing.
        let mut app = app_in_play(PlayerHunger {
            saturation: 5,
            work: 300,
            ..PlayerHunger::default()
        });
        app.play_in(GameMode::Creative);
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
        work_from(body, Vec3::ZERO)
    }

    /// The work of a tick that moved `body` from `from`.
    fn work_from(body: &Body, from: Vec3) -> u32 {
        let mut hunger = PlayerHunger::default();
        let mut script = HungerScript::default();
        hunger.note_movement(body, from, |deed| {
            script.work(deed).ok().flatten().unwrap_or(u32::MAX)
        });
        hunger.work
    }

    #[test]
    fn a_jump_adds_0_05_exhaustion() {
        // game-mechanics/FOOD.md, table: jump 0.05, which is 150 units. The
        // body stands where it started, so no run is counted.
        let work = work_from(&walker(false, false, true), Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(work, 150);
    }

    #[test]
    fn a_jump_while_running_adds_0_2_in_place_of_the_plain_jump() {
        // game-mechanics/FOOD.md, table: jump while running 0.2 (600 units).
        let work = work_from(&walker(true, false, true), Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(work, 600);
    }

    #[test]
    fn running_adds_0_1_exhaustion_per_block() {
        // game-mechanics/FOOD.md, table: running 0.1 per block (300 units).
        assert_eq!(work_of(&walker(true, false, false)), 300);
    }

    #[test]
    fn running_counts_the_horizontal_distance_only() {
        let mut body = walker(true, false, false);
        body.feet.y = 5.0;
        assert_eq!(work_from(&body, Vec3::new(1.0, 0.0, 0.0)), 0);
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

    #[test]
    fn swimming_adds_0_01_exhaustion_per_block_and_running_in_water_counts_as_running() {
        // game-mechanics/FOOD.md, table: swimming 0.01 per block (30 units);
        // running in water follows the running rule (0.1 per block).
        let swimmer = |running| Body {
            swimming: true,
            ..walker(running, false, false)
        };
        assert_eq!(work_of(&swimmer(false)), 30, "swimming");
        assert_eq!(work_of(&swimmer(true)), 300, "running in water");
    }
}

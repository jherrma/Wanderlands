//! Poisoning: eating raw pork, chicken, mutton or fish may poison the
//! player, who is then hurt over a short time (`specification/FOOD-AND-HUNGER.md`,
//! Food, Poisoning; `game-mechanics/FOOD.md`, Food: values, Poisoning). It
//! hurts through the damage rule, which keeps creative mode safe, but never
//! takes the last health point, so it cannot kill. The difficulty changes
//! nothing about it. How often a meal poisons, for how long and how much it
//! hurts is in the script `data/scripts/core/poisoning.lua`
//! ([`PoisoningScript`]). Which foods can poison is in [`crate::food`]; eating is
//! [`super::eating`]. Poisoning is saved with the player
//! ([`crate::save::metadata`]).
//!
//! Whether a meal poisons is drawn from the world's seed and the count of
//! such meals the player ate (`AGENTS.md` rule 27), without those eaten while
//! nothing could hurt them after a return from death. The count is saved, so
//! opening a save again neither repeats the draws from the first one nor
//! gives the next meal another outcome.

use bevy::prelude::*;

use crate::combat::damage::{Damage, Health, Source, Target};
use crate::messages::MessageLog;
use crate::modes::GameMode;
use crate::scripting::poisoning::PoisoningScript;
use crate::scripting::stopped::answer;
use crate::tick::TICKS_PER_SECOND;
use crate::worldgen::WorldSeed;

/// The longest that poisoning lasts, in ticks: 5 seconds (`game-mechanics/FOOD.md`,
/// Poisoning).
pub const LONGEST: u32 = 5 * TICKS_PER_SECOND as u32;
/// The name of the seeded stream the draws come from.
const DRAWS: &str = "food_poisoning";

/// The player's poisoning. A new player is not poisoned and has eaten
/// nothing that could.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Poisoning {
    /// Ticks until it wears off; 0 while the player is not poisoned.
    pub left: u32,
    /// How many meals that could poison the player ate in this world. One eaten
    /// while nothing could hurt them after a return from death does not count.
    pub meals: u32,
}

impl Poisoning {
    /// The poisoning brought within what play can reach, for one read from
    /// outside the game, such as a damaged save (`AGENTS.md` rule 28).
    pub fn within_limits(self) -> Self {
        Self {
            left: self.left.min(LONGEST),
            ..self
        }
    }

    /// The player ate a food that can poison, in the world of `seed`. A
    /// player who is poisoned again is poisoned for the full time from now.
    pub(super) fn risk(
        &mut self,
        seed: WorldSeed,
        script: &mut PoisoningScript,
        messages: &mut Option<ResMut<MessageLog>>,
    ) {
        let mut draws = seed.stream_at(DRAWS, self.meals.cast_signed(), 0);
        let left = script.ate(self.left, |n| draws.next_u64().is_multiple_of(n.into()));
        if let Some(left) = answer(left, messages) {
            self.left = left;
        }
        self.meals = self.meals.wrapping_add(1);
    }

    /// The same count of meals, with the poisoning gone.
    pub(super) fn cured(self) -> Self {
        Self { left: 0, ..self }
    }
}

/// One tick of poisoning: it runs down and hurts from time to time, the last
/// moment included. The short protection after damage neither holds it back nor
/// follows from it ([`crate::combat::damage`]).
pub(super) fn hurt(
    mut script: NonSendMut<PoisoningScript>,
    mut messages: Option<ResMut<MessageLog>>,
    mut players: Query<(&GameMode, &mut Poisoning, &mut Health)>,
) {
    for (mode, mut poisoning, mut health) in &mut players {
        if poisoning.left == 0 {
            continue;
        }
        let hurt = script.tick(poisoning.left, health.points);
        let Some((amount, left)) = answer(hurt, &mut messages) else {
            continue;
        };
        poisoning.left = left;
        let source = Source::Poisoning;
        health.take(Target::Player(*mode), Damage { source, amount });
    }
}

/// Whether the meal after `meals` others that can poison does so, in the
/// world of `seed`.
#[cfg(test)]
fn poisons(seed: WorldSeed, meals: u32, script: &mut PoisoningScript) -> bool {
    let mut poisoning = Poisoning { left: 0, meals };
    poisoning.risk(seed, script, &mut None);
    poisoning.left > 0
}

/// The first count of meals after which the next one poisons, or does not,
/// in the world of `seed`, for tests that need a known outcome.
#[cfg(test)]
pub(super) fn meals_before(seed: WorldSeed, poisoned: bool) -> Option<u32> {
    let mut script = PoisoningScript::default();
    (0..1000).find(|&meals| poisons(seed, meals, &mut script) == poisoned)
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::app_state::{AppState, PauseState, playing};
    use crate::combat::damage::DamagePlugin;
    use crate::player::testing::OwnPlayer;
    use crate::scripting::each_world::ScriptsOfEachWorld;
    use crate::tick::TICK;

    /// An app in play with one player of `health` points who was just
    /// poisoned. One update is one tick.
    fn app_poisoned(health: f32) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, DamagePlugin))
            .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .play_in(GameMode::Survival)
            .init_script::<PoisoningScript>()
            .add_systems(FixedUpdate, hurt.run_if(playing));
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.world_mut().spawn((
            GameMode::Survival,
            Health::of(health),
            Poisoning {
                left: LONGEST,
                meals: 1,
            },
        ));
        app
    }

    /// The player's health after `ticks` more ticks.
    fn health_after(app: &mut App, ticks: u32) -> f32 {
        for _ in 0..ticks {
            app.update();
        }
        let mut players = app.world_mut().query::<&Health>();
        players
            .iter(app.world())
            .map(|health| health.points)
            .sum::<f32>()
    }

    #[test]
    fn poisoning_takes_a_point_every_1_25_seconds_for_5_seconds() {
        // game-mechanics/FOOD.md, Poisoning: 25 ticks and 100 ticks.
        let mut app = app_poisoned(20.0);
        assert_eq!(health_after(&mut app, 24), 20.0, "before 1.25 seconds");
        assert_eq!(health_after(&mut app, 1), 19.0, "at 1.25 seconds");
        assert_eq!(health_after(&mut app, 25), 18.0, "at 2.5 seconds");
        assert_eq!(health_after(&mut app, 50), 16.0, "at 5 seconds");
        assert_eq!(health_after(&mut app, 200), 16.0, "it has worn off");
    }

    #[test]
    fn poisoning_never_lowers_health_below_the_last_point() {
        // game-mechanics/FOOD.md, Poisoning: never below 1 point. Health
        // that is already below it is left as it is.
        for (before, after) in [(2.0, 1.0), (1.5, 1.0), (1.0, 1.0), (0.5, 0.5)] {
            let mut app = app_poisoned(before);
            assert_eq!(health_after(&mut app, 100), after, "from {before}");
        }
    }

    #[test]
    fn about_one_meal_in_four_poisons() {
        // game-mechanics/FOOD.md, Poisoning: a chance of 1 in 4. The meals
        // are those of a few worlds; the bounds are over 5 standard
        // deviations wide, and the draws are the same on every run.
        let mut script = PoisoningScript::default();
        let poisoned = (0..4)
            .flat_map(|seed| (0..1000).map(move |meals| (WorldSeed::chosen(seed), meals)))
            .filter(|&(seed, meals)| poisons(seed, meals, &mut script))
            .count();
        assert!((850..=1150).contains(&poisoned), "{poisoned} of 4000");
    }
}

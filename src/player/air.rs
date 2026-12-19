//! The player's air: it runs down while the eyes are under water, refills
//! once they are out, and an empty supply drowns the player
//! (`specification/FLUIDS.md`, Air under water; `specification/PLAYER.md`,
//! Air; `game-mechanics/PLAYER.md`, Player: falls, air and drowning). In
//! creative mode air does not run down and there is no drowning
//! (`specification/GAME-MODES.md`); the difficulty changes nothing about air
//! (`specification/DIFFICULTY.md`), so peaceful still drowns. Air is saved
//! with the player ([`crate::save::metadata`]); the row of bubbles on screen
//! is [`crate::hud::air_bubbles`].
//!
//! Air is kept in whole units so that a tick sums no inexact floats: a full
//! supply is 1200 units, which both the 300 ticks it lasts and the 80 ticks
//! it takes to refill divide exactly.

use bevy::prelude::*;

use super::ground::Ground;
use super::movement::Body;
use crate::combat::damage::{Damage, Health, Source, Target};
use crate::modes::GameMode;
use crate::tick::TICKS_PER_SECOND;

/// Air lasts 15 seconds under water (`specification/FLUIDS.md`, Air under
/// water).
const AIR_TICKS: u32 = 15 * TICKS_PER_SECOND as u32;
/// An empty supply takes 4 seconds to fill again, once the eyes are out of
/// the water (`specification/FLUIDS.md`, Air under water).
const REFILL_TICKS: u32 = 4 * TICKS_PER_SECOND as u32;

/// A full supply of air, in units: a whole number of units for each tick of
/// both times above.
pub const FULL_AIR: u32 = 1200;
/// What a tick under water takes: a full supply in [`AIR_TICKS`].
const RUN_DOWN_PER_TICK: u32 = FULL_AIR / AIR_TICKS;
/// What a tick out of the water gives back: a full supply in
/// [`REFILL_TICKS`].
const REFILL_PER_TICK: u32 = FULL_AIR / REFILL_TICKS;
const _: () = assert!(RUN_DOWN_PER_TICK * AIR_TICKS == FULL_AIR);
const _: () = assert!(REFILL_PER_TICK * REFILL_TICKS == FULL_AIR);

/// How long an empty supply takes to hurt the player again, and the least
/// time between two drowning hits: 20 ticks (`game-mechanics/PLAYER.md`,
/// Player: falls, air and drowning).
const DROWNING_TICKS: u32 = 20;
/// What a drowning hit takes: 2 health points (`game-mechanics/PLAYER.md`,
/// Player: falls, air and drowning).
const DROWNING_DAMAGE: f32 = 2.0;

/// The player's supply of air. A new player, and a player back from the
/// death screen, has it full; a saved world puts the player back with the air
/// it saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerAir {
    /// What is left, in units, from 0 to [`FULL_AIR`].
    pub units: u32,
    /// Ticks since the last drowning hit, counted in and out of the water, up
    /// to [`DROWNING_TICKS`], which stands for no hit in the last second.
    pub since_hit: u32,
}

impl Default for PlayerAir {
    fn default() -> Self {
        Self {
            units: FULL_AIR,
            since_hit: DROWNING_TICKS,
        }
    }
}

impl PlayerAir {
    /// The air with every number brought within what play can reach, for air
    /// read from outside the game, such as a damaged save (`AGENTS.md` rule
    /// 28): at most a full supply, and the count of ticks since the last hit
    /// at most the value that stands for no recent hit.
    pub fn within_limits(self) -> Self {
        Self {
            units: self.units.min(FULL_AIR),
            since_hit: self.since_hit.min(DROWNING_TICKS),
        }
    }

    /// Whether the air is empty. After a tick of [`breathe`] that is only
    /// while the eyes are under water, as a tick out of the water gives air
    /// back; the player does not heal while it is
    /// ([`super::hunger::heal`]).
    pub fn is_empty(self) -> bool {
        self.units == 0
    }

    /// One tick of breathing, with the eyes under water or not. Returns
    /// whether the player drowns a hit in this tick: while the air is empty
    /// under water, a hit comes as soon as the last one is 20 ticks back. So
    /// the first comes in the tick the air runs out, the next every 20 ticks
    /// the air stays empty, and a short breath that lets the air run out
    /// again never brings a hit closer than 20 ticks to the one before.
    fn breathe(&mut self, under_water: bool) -> bool {
        self.since_hit = (self.since_hit + 1).min(DROWNING_TICKS);
        if !under_water {
            self.units = (self.units + REFILL_PER_TICK).min(FULL_AIR);
            return false;
        }
        self.units = self.units.saturating_sub(RUN_DOWN_PER_TICK);
        if self.units > 0 || self.since_hit < DROWNING_TICKS {
            return false;
        }
        self.since_hit = 0;
        true
    }
}

/// One tick of breathing for the player: the air runs down while the eyes
/// are under water and refills while they are out, and an empty supply hurts
/// through the damage rule, which keeps creative mode safe
/// (`specification/TOOLS-AND-WEAPONS.md`, The damage rule). In creative mode
/// the eyes never count as under water, so the air does not run down. The
/// eyes are at the eye height of the body, which is lower while ducking
/// (`game-mechanics/PLAYER.md`, Player: movement). It runs before
/// [`super::hunger::heal`] in a tick, so that healing stops in the tick the
/// air runs out under water and starts again in the tick the eyes come out
/// ([`PlayerAir::is_empty`]).
pub(super) fn breathe<G: Ground>(
    shown: Res<G>,
    mode: Res<GameMode>,
    mut players: Query<(&Body, &mut PlayerAir, &mut Health)>,
) {
    for (body, mut air, mut health) in &mut players {
        let eye = body.feet + Vec3::Y * body.eye_height();
        let under_water = *mode != GameMode::Creative && shown.eye_in_water(eye);
        if air.breathe(under_water) {
            health.take(
                Target::Player(*mode),
                Damage {
                    source: Source::Drowning,
                    amount: DROWNING_DAMAGE,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::app_state::{AppState, PauseState, playing};
    use crate::player::health::full_health;
    use crate::player::hunger::PlayerHunger;
    use crate::tick::TICK;

    /// The height of the water surface of [`Pool`].
    const SURFACE: f32 = 66.5;

    /// A test world whose water fills everything up to [`SURFACE`]: an eye at
    /// or below it is under water.
    #[derive(Resource, Default)]
    struct Pool;

    impl Ground for Pool {
        fn is_solid(&self, _pos: IVec3) -> bool {
            false
        }

        fn eye_in_water(&self, eye: Vec3) -> bool {
            eye.y <= SURFACE
        }

        fn start_feet(&self) -> Vec3 {
            Vec3::new(0.5, 65.0, 0.5)
        }
    }

    /// Feet that put even the standing eyes (1.62 above) under water.
    const DEEP: f32 = 64.0;
    /// Feet in the water whose standing eyes (1.62 above) are above the
    /// surface and whose ducking eyes (1.27 above) are below it.
    const WADING: f32 = 65.0;
    /// Feet that keep the eyes well out of the water.
    const ABOVE: f32 = 70.0;

    /// Game ticks that have run, whatever the state.
    #[derive(Resource, Default)]
    struct Ticks(u32);

    fn count_tick(mut ticks: ResMut<Ticks>) {
        ticks.0 += 1;
    }

    /// An app in play with one player holding `air` at `feet`, ducking or
    /// not, in `mode`; each update runs one tick.
    fn app_in_play(air: PlayerAir, feet: f32, ducking: bool, mode: GameMode) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
            .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .init_resource::<Pool>()
            .insert_resource(mode)
            .init_resource::<Ticks>()
            .add_systems(
                FixedUpdate,
                (count_tick, breathe::<Pool>.run_if(playing)).chain(),
            );
        let body = Body {
            ducking,
            ..Body::at(Vec3::new(0.5, feet, 0.5), 0.0)
        };
        app.world_mut()
            .spawn((body, air, full_health(), PlayerHunger::default()));
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    fn app_under_water(air: PlayerAir) -> App {
        app_in_play(air, DEEP, false, GameMode::Survival)
    }

    fn run_ticks(app: &mut App, ticks: u32) {
        let start = app.world().resource::<Ticks>().0;
        while app.world().resource::<Ticks>().0 - start < ticks {
            app.update();
        }
        assert_eq!(app.world().resource::<Ticks>().0 - start, ticks);
    }

    fn air_of(app: &mut App) -> PlayerAir {
        let mut players = app.world_mut().query::<&PlayerAir>();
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

    /// Moves the player's feet to height `feet`, which puts the eyes in or
    /// out of the water.
    fn move_feet(app: &mut App, feet: f32) {
        let mut players = app.world_mut().query::<&mut Body>();
        for mut body in players.iter_mut(app.world_mut()) {
            body.feet.y = feet;
        }
    }

    /// Air that has run out, with no drowning hit in the last second.
    const EMPTY: PlayerAir = PlayerAir {
        units: 0,
        since_hit: DROWNING_TICKS,
    };

    // AGENTS.md rule 28: air read from a damaged save is brought within what
    // play can reach, so that a tick never overflows a count.
    #[test]
    fn air_from_outside_is_brought_within_limits() {
        let damaged = PlayerAir {
            units: u32::MAX,
            since_hit: u32::MAX,
        };
        let air = damaged.within_limits();
        assert_eq!((air.units, air.since_hit), (FULL_AIR, DROWNING_TICKS));
    }

    // Air that play can reach is kept as it is.
    #[test]
    fn air_within_limits_is_kept() {
        let air = PlayerAir {
            units: FULL_AIR - 1,
            since_hit: DROWNING_TICKS - 1,
        };
        assert_eq!(air.within_limits(), air);
    }

    #[test]
    fn full_air_runs_out_in_300_ticks_under_water() {
        // specification/FLUIDS.md, Air under water: air lasts 15 seconds, which
        // is 300 ticks of 0.05 seconds.
        let mut app = app_under_water(PlayerAir::default());
        run_ticks(&mut app, 299);
        assert_ne!(air_of(&mut app).units, 0, "air is left after 299 ticks");
        run_ticks(&mut app, 1);
        assert_eq!(air_of(&mut app).units, 0, "air is gone after 300 ticks");
    }

    #[test]
    fn feet_in_the_water_with_the_eyes_above_use_no_air() {
        // specification/FLUIDS.md, Air under water: only the eyes under water
        // use air.
        let mut app = app_in_play(PlayerAir::default(), WADING, false, GameMode::Survival);
        run_ticks(&mut app, 400);
        assert_eq!(air_of(&mut app), PlayerAir::default());
        assert_eq!(health_of(&mut app), 20.0);
    }

    #[test]
    fn ducking_lowers_the_eyes_that_count() {
        // game-mechanics/PLAYER.md, Player: movement: the eyes are 1.27 above
        // the feet while ducking, 1.62 standing. The same feet that keep the
        // standing eyes dry put the ducking eyes under water.
        let mut ducking = app_in_play(PlayerAir::default(), WADING, true, GameMode::Survival);
        run_ticks(&mut ducking, 10);
        assert_eq!(
            air_of(&mut ducking).units,
            FULL_AIR - 10 * RUN_DOWN_PER_TICK,
            "ducking eyes are under water"
        );
    }

    #[test]
    fn air_fills_from_empty_in_80_ticks_out_of_the_water() {
        // specification/FLUIDS.md, Air under water: an empty supply takes 4
        // seconds, which is 80 ticks, to fill once the eyes are out.
        let mut app = app_in_play(EMPTY, ABOVE, false, GameMode::Survival);
        run_ticks(&mut app, 79);
        assert_ne!(air_of(&mut app).units, FULL_AIR, "not full after 79 ticks");
        run_ticks(&mut app, 1);
        assert_eq!(air_of(&mut app).units, FULL_AIR, "full after 80 ticks");
    }

    #[test]
    fn the_first_drowning_hit_comes_in_the_tick_the_air_runs_out() {
        // game-mechanics/PLAYER.md, Player: falls, air and drowning: the first
        // hit of 2 points comes in the tick the air runs out.
        let mut app = app_under_water(PlayerAir::default());
        run_ticks(&mut app, 299);
        assert_eq!(health_of(&mut app), 20.0, "no hit while air is left");
        run_ticks(&mut app, 1);
        assert_eq!(health_of(&mut app), 18.0);
    }

    #[test]
    fn the_next_drowning_hits_come_every_20_ticks_for_2_points() {
        // game-mechanics/PLAYER.md, Player: falls, air and drowning: 2 points
        // every 20 ticks while the air stays empty.
        let mut app = app_under_water(PlayerAir {
            units: RUN_DOWN_PER_TICK,
            since_hit: DROWNING_TICKS,
        });
        run_ticks(&mut app, 1);
        assert_eq!(health_of(&mut app), 18.0, "first hit as the air runs out");
        run_ticks(&mut app, 19);
        assert_eq!(health_of(&mut app), 18.0, "none in the 19 ticks after");
        run_ticks(&mut app, 1);
        assert_eq!(health_of(&mut app), 16.0, "next hit 20 ticks later");
        run_ticks(&mut app, 19);
        assert_eq!(health_of(&mut app), 16.0);
        run_ticks(&mut app, 1);
        assert_eq!(health_of(&mut app), 14.0, "and every 20 ticks after");
    }

    #[test]
    fn a_short_breath_never_brings_the_next_hit_closer_than_20_ticks() {
        // game-mechanics/PLAYER.md, Player: falls, air and drowning: a drowning
        // hit never comes less than 1 second (20 ticks) after the one before,
        // also when the air runs out again after a short breath.
        let mut app = app_under_water(EMPTY);
        run_ticks(&mut app, 1);
        assert_eq!(health_of(&mut app), 18.0, "the first hit");
        // One tick with the eyes out gives back 15 units, which four ticks
        // under water use up again.
        move_feet(&mut app, ABOVE);
        run_ticks(&mut app, 1);
        move_feet(&mut app, DEEP);
        run_ticks(&mut app, 4);
        assert_eq!(air_of(&mut app).units, 0, "the air has run out again");
        assert_eq!(health_of(&mut app), 18.0, "no hit 5 ticks after the last");
        run_ticks(&mut app, 14);
        assert_eq!(health_of(&mut app), 18.0, "none 19 ticks after the last");
        run_ticks(&mut app, 1);
        assert_eq!(health_of(&mut app), 16.0, "the next 20 ticks after it");
    }

    #[test]
    fn breathing_keeps_the_rules_of_air_and_drowning() {
        // Property test (AGENTS.md rule 53) of one tick of breathing against
        // the rules of FLUIDS.md, Air under water, and game-mechanics/PLAYER.md,
        // Player: falls, air and drowning, over runs of ticks in and out of the
        // water from many starting points. In every tick: the air stays within
        // a full supply; it falls under water and rises out of it; a hit comes
        // only with the air empty under water; two hits are never closer than
        // 20 ticks; and air empty under water with no hit in the last 19
        // ticks always hurts.
        let mut seed: u32 = 0x2545_f491;
        let mut coin = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            !seed.is_multiple_of(4)
        };
        let starts = [0, 3, 4, 15, 30, FULL_AIR - 1, FULL_AIR];
        for units in starts {
            for since_hit in [0, 1, 10, DROWNING_TICKS - 1, DROWNING_TICKS] {
                for _ in 0..200 {
                    let mut air = PlayerAir { units, since_hit };
                    // The tick of the last hit, counted from this run's start.
                    let mut last_hit =
                        (since_hit < DROWNING_TICKS).then_some(-i64::from(since_hit));
                    for tick in 1..=120_i64 {
                        let under_water = coin();
                        let before = air.units;
                        let hit = air.breathe(under_water);
                        assert!(air.units <= FULL_AIR, "within a full supply");
                        if under_water {
                            assert!(air.units < before || before == 0, "falls");
                        } else {
                            assert!(air.units > before || before == FULL_AIR, "rises");
                        }
                        let free = last_hit.is_none_or(|at| tick - at >= 20);
                        if hit {
                            assert!(under_water && air.is_empty(), "hit only when empty");
                            assert!(free, "hit {tick} too close to {last_hit:?}");
                            last_hit = Some(tick);
                        } else {
                            assert!(
                                !(under_water && air.is_empty() && free),
                                "a hit was due at {tick}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn with_the_eyes_out_of_the_water_there_is_no_drowning_and_air_refills() {
        // specification/FLUIDS.md, Air under water: eyes out of the water end
        // the drowning, and the air fills again.
        let mut app = app_in_play(EMPTY, ABOVE, false, GameMode::Survival);
        run_ticks(&mut app, 100);
        assert_eq!(health_of(&mut app), 20.0);
        assert_eq!(air_of(&mut app), PlayerAir::default());
    }

    #[test]
    fn creative_mode_uses_no_air_and_does_not_drown() {
        // specification/GAME-MODES.md: air does not run down in creative mode
        // and there is no drowning.
        let mut app = app_in_play(PlayerAir::default(), DEEP, false, GameMode::Creative);
        run_ticks(&mut app, 400);
        assert_eq!(air_of(&mut app), PlayerAir::default());
        assert_eq!(health_of(&mut app), 20.0);
    }

    #[test]
    fn peaceful_still_drowns() {
        // specification/DIFFICULTY.md: the difficulty changes nothing about
        // air, so a player in a world on peaceful drowns like any other, and
        // peaceful healing (2 points a second) does not save the player: it
        // stops while the air is empty under water. The healing system runs
        // with the breathing one, and the health runs out.
        let mut app = app_under_water(EMPTY);
        app.add_systems(FixedUpdate, crate::player::hunger::heal.run_if(playing));
        app.insert_resource(crate::save::open_world::OpenWorld {
            id: None,
            name: "test".into(),
            difficulty: crate::difficulty::Difficulty::Peaceful,
            time_of_day: 0,
        });
        run_ticks(&mut app, DROWNING_TICKS);
        assert_eq!(health_of(&mut app), 18.0);
        run_ticks(&mut app, 10 * DROWNING_TICKS);
        assert_eq!(health_of(&mut app), 0.0);
    }
}

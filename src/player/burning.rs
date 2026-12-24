//! Lava and burning for the player ([`crate::combat::burning`]): what the
//! player's body touches in the world it stands in.

use bevy::prelude::*;

use super::ground::Ground;
use super::movement::{Body, in_lava, in_water};
use crate::combat::burning::{Burning, Touching};
use crate::combat::damage::{Health, Target};
use crate::modes::GameMode;

/// One tick of lava and burning for the player, where the body ended its
/// move of the tick.
pub(super) fn burn<G: Ground>(
    shown: Res<G>,
    mode: Res<GameMode>,
    mut players: Query<(&Body, &mut Burning, &mut Health)>,
) {
    for (body, mut burning, mut health) in &mut players {
        burning.tick(&mut health, Target::Player(*mode), touching(&*shown, body));
    }
}

/// Whether `body` touches lava and water in the world it stands in.
pub(super) fn touching(shown: &impl Ground, body: &Body) -> Touching {
    Touching {
        lava: in_lava(body, |pos| shown.lava_level(pos)),
        water: in_water(body, |pos| shown.water_level(pos)),
    }
}

#[cfg(test)]
mod tests {
    use bevy::input::mouse::AccumulatedMouseMotion;
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;
    use bevy::window::PrimaryWindow;

    use super::*;
    use crate::app_state::{AppState, InGameOverlay, PauseState};
    use crate::difficulty::Difficulty;
    use crate::falling::FallingPlugin;
    use crate::falling::hurt::Buried;
    use crate::falling::tests::TestWorld;
    use crate::fluids::water::STILL;
    use crate::player::fall::Fall;
    use crate::player::hunger::PlayerHunger;
    use crate::player::poisoning::Poisoning;
    use crate::player::{GroundPlugin, PlayerPlugin};
    use crate::save::OpenWorld;
    use crate::tick::TICK;

    /// A test world: solid at level 64 and below, with lava and water where
    /// the tests put them above it. The player stands at its middle.
    #[derive(Resource)]
    struct Pools {
        lava: fn(IVec3) -> bool,
        water: fn(IVec3) -> bool,
    }

    impl Default for Pools {
        fn default() -> Self {
            Self {
                lava: nowhere,
                water: nowhere,
            }
        }
    }

    fn nowhere(_: IVec3) -> bool {
        false
    }

    fn at_the_feet(pos: IVec3) -> bool {
        pos.y == 65
    }

    impl Ground for Pools {
        fn is_solid(&self, pos: IVec3) -> bool {
            pos.y <= 64
        }

        fn is_water(&self, pos: IVec3) -> bool {
            (self.water)(pos)
        }

        fn lava_level(&self, pos: IVec3) -> Option<u8> {
            (self.lava)(pos).then_some(STILL)
        }

        fn start_feet(&self) -> Vec3 {
            Vec3::new(0.5, 65.0, 0.5)
        }
    }

    /// More health than any test here takes, and more than heals.
    const HEALTH: f32 = 100.0;

    /// A test app in play in [`Pools`] with none yet, one tick for each
    /// update, the player with [`HEALTH`] points.
    fn app_in(mode: GameMode, difficulty: Difficulty) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(TICK))
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_state::<AppState>()
            .add_sub_state::<PauseState>()
            .add_sub_state::<InGameOverlay>()
            .init_resource::<Pools>()
            .insert_resource(OpenWorld {
                id: None,
                name: String::new(),
                difficulty,
                time_of_day: 0,
            })
            .add_plugins((PlayerPlugin, GroundPlugin::<Pools>::default()))
            .insert_resource(mode);
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        let mut players = app.world_mut().query_filtered::<&mut Health, With<Body>>();
        for mut health in players.iter_mut(app.world_mut()) {
            *health = Health::of(HEALTH);
        }
        app
    }

    fn app_in_survival() -> App {
        app_in(GameMode::Survival, Difficulty::Medium)
    }

    fn health_of(app: &mut App) -> f32 {
        let mut players = app.world_mut().query_filtered::<&Health, With<Body>>();
        let found: Vec<_> = players.iter(app.world()).map(|h| h.points).collect();
        assert_eq!(found.len(), 1, "one player");
        found[0]
    }

    /// Runs `ticks` ticks with this lava and this water. Returns the ticks,
    /// counted from 1, in which the player lost health, and how much.
    fn losses(
        app: &mut App,
        lava: fn(IVec3) -> bool,
        water: fn(IVec3) -> bool,
        ticks: u32,
    ) -> Vec<(u32, f32)> {
        app.insert_resource(Pools { lava, water });
        let mut losses = Vec::new();
        for tick in 1..=ticks {
            let before = health_of(app);
            app.update();
            let lost = before - health_of(app);
            if lost != 0.0 {
                losses.push((tick, lost));
            }
        }
        losses
    }

    /// The hits of burning after lava: 1 point every second, 15 times
    /// (`game-mechanics/FLUIDS.md`, Lava).
    fn burning_hits() -> Vec<(u32, f32)> {
        (1..=15).map(|second| (second * 20, 1.0)).collect()
    }

    #[test]
    fn lava_takes_4_points_every_10_ticks() {
        // game-mechanics/FLUIDS.md, Lava: 4 points, one hit every 10 ticks,
        // which is 8 points a second, so burning adds nothing to it.
        let mut app = app_in_survival();
        let lost = losses(&mut app, at_the_feet, nowhere, 50);
        let hits = [(1, 4.0), (11, 4.0), (21, 4.0), (31, 4.0), (41, 4.0)];
        assert_eq!(lost, hits);
    }

    #[test]
    fn lava_slows_the_player_and_takes_most_of_a_long_fall() {
        // game-mechanics/FLUIDS.md, Lava: half the walking speed to the
        // sides, and each tick in lava halves the fall distance. A fall of 20
        // blocks onto stone does 17 points; lava one block deep hurts by
        // itself 4 points in the first half second.
        let lost_in_fall = |lava: fn(IVec3) -> bool| {
            let mut app = app_in_survival();
            app.world_mut().resource_mut::<Pools>().lava = lava;
            let mut players = app.world_mut().query::<(&mut Body, &mut Fall)>();
            for (mut body, mut fall) in players.iter_mut(app.world_mut()) {
                body.feet.y = 85.0;
                *fall = Fall::at(85.0);
            }
            while health_of(&mut app) == HEALTH {
                app.update();
            }
            HEALTH - health_of(&mut app)
        };
        assert_eq!(lost_in_fall(nowhere), 17.0, "onto stone");
        let into_lava = lost_in_fall(at_the_feet);
        assert!(into_lava < 17.0 / 2.0, "{into_lava} points into lava");

        let mut app = app_in_survival();
        app.world_mut().resource_mut::<Pools>().lava = at_the_feet;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        let mut bodies = app.world_mut().query::<&Body>();
        let mut feet = |app: &mut App| bodies.single(app.world()).map(|body| body.feet);
        let start = feet(&mut app).unwrap_or_default();
        for _ in 0..20 {
            app.update();
        }
        let walked = (feet(&mut app).unwrap_or_default() - start).length();
        assert!((walked - 4.317 / 2.0).abs() < 0.01, "{walked} blocks");
    }

    #[test]
    fn lava_hurts_whichever_part_of_the_body_it_touches() {
        // game-mechanics/FLUIDS.md, Lava: while the player touches lava. The
        // player stands in the middle of the block at 0, 65, 0 and is
        // less than one block wide and less than two high.
        type Case = (&'static str, fn(IVec3) -> bool, bool);
        let cases: [Case; 3] = [
            ("at the head", |pos| pos == IVec3::new(0, 66, 0), true),
            ("one block beside", |pos| pos.x == 1, false),
            ("above the head", |pos| pos.y == 67, false),
        ];
        for (place, lava, hurts) in cases {
            let mut app = app_in_survival();
            let lost = losses(&mut app, lava, nowhere, 5);
            assert_eq!(!lost.is_empty(), hurts, "{place}: {lost:?}");
        }
    }

    #[test]
    fn the_player_burns_for_15_seconds_after_the_lava() {
        // game-mechanics/FLUIDS.md, Lava: 300 ticks, 1 point every second;
        // specification/FLUIDS.md, Lava: the time starts over in lava, so a
        // long stay and a second one leave as much of it as a short one.
        let mut app = app_in_survival();
        losses(&mut app, at_the_feet, nowhere, 1);
        assert_eq!(losses(&mut app, nowhere, nowhere, 400), burning_hits());
        losses(&mut app, at_the_feet, nowhere, 45);
        losses(&mut app, nowhere, nowhere, 70);
        losses(&mut app, at_the_feet, nowhere, 1);
        assert_eq!(losses(&mut app, nowhere, nowhere, 400), burning_hits());
    }

    #[test]
    fn water_puts_the_burning_out_at_once() {
        // specification/FLUIDS.md, Water and fire: one who burns stops
        // burning when they enter water. One tick before a hit is due, a
        // single tick in the water ends it for good.
        let mut app = app_in_survival();
        losses(&mut app, at_the_feet, nowhere, 1);
        losses(&mut app, nowhere, nowhere, 19);
        assert_eq!(losses(&mut app, nowhere, at_the_feet, 1), []);
        assert_eq!(losses(&mut app, nowhere, nowhere, 400), []);
    }

    #[test]
    fn lava_beside_water_hurts_and_leaves_no_burning() {
        // No source of truth: the spec does not say what happens to one who
        // touches both. The choice made here follows from its two rules:
        // lava hurts while it is touched, and water puts burning out.
        let mut app = app_in_survival();
        let lost = losses(&mut app, |pos| pos.y == 66, at_the_feet, 1);
        assert_eq!(lost, [(1, 4.0)]);
        assert_eq!(losses(&mut app, nowhere, nowhere, 400), []);
    }

    #[test]
    fn a_starving_hit_due_in_the_same_tick_does_not_hold_off_the_lava() {
        // game-mechanics/FLUIDS.md, Lava: 4 points; game-mechanics/PLAYER.md,
        // Starving: 1 point. No source of truth for which comes first: the
        // choice made here is that touching lava always hurts at once.
        for (lava, lost) in [(nowhere as fn(IVec3) -> bool, 1.0), (at_the_feet, 4.0)] {
            let mut app = app_in_survival();
            let mut players = app.world_mut().query::<&mut PlayerHunger>();
            for mut hunger in players.iter_mut(app.world_mut()) {
                // The longest wait for a starving hit is over.
                *hunger = PlayerHunger {
                    points: 0,
                    starving: u32::MAX,
                    ..default()
                }
                .within_limits();
            }
            assert_eq!(losses(&mut app, lava, nowhere, 5), [(1, lost)]);
        }
    }

    #[test]
    fn poisoning_due_in_the_same_tick_comes_after_the_lava() {
        // game-mechanics/FLUIDS.md, Lava: 4 points; game-mechanics/FOOD.md,
        // Poisoning: 1 point, but never the last one. No source of truth for
        // which comes first: with 5 points left, the lava first leaves 1.
        for (lava, lost) in [(nowhere as fn(IVec3) -> bool, 1.0), (at_the_feet, 4.0)] {
            let mut app = app_in_survival();
            let mut players = app.world_mut().query::<(&mut Poisoning, &mut Health)>();
            for (mut poisoning, mut health) in players.iter_mut(app.world_mut()) {
                poisoning.left = 1;
                *health = Health::of(5.0);
            }
            assert_eq!(losses(&mut app, lava, nowhere, 1), [(1, lost)]);
        }
    }

    #[test]
    fn a_landed_block_round_the_player_does_not_hold_off_the_lava() {
        // game-mechanics/FLUIDS.md, Lava: 4 points; game-mechanics/
        // FALLING-BLOCKS.md, Landing damage: 1 point every 10 ticks inside
        // the block, as often as the lava hurts. No source of truth for
        // which comes first: the choice made here is that touching lava
        // always hurts at once.
        const FEET: IVec3 = IVec3::new(0, 65, 0);
        for (lava, lost) in [(nowhere as fn(IVec3) -> bool, 1.0), (at_the_feet, 4.0)] {
            let mut app = app_in_survival();
            app.insert_resource(TestWorld::made(&[(FEET, "wanderlands:block:sand")]))
                .add_plugins(FallingPlugin::<TestWorld>::default());
            let mut buried = Buried::default();
            buried.add(FEET);
            let mut players = app.world_mut().query_filtered::<Entity, With<Body>>();
            let players: Vec<_> = players.iter(app.world()).collect();
            for player in players {
                app.world_mut().entity_mut(player).insert(buried.clone());
            }
            assert_eq!(losses(&mut app, nowhere, nowhere, 9), []);
            let hits = [(1, lost), (11, lost), (21, lost)];
            assert_eq!(losses(&mut app, lava, nowhere, 25), hits);
        }
    }

    #[test]
    fn lava_and_burning_hurt_the_same_on_every_difficulty() {
        // specification/DIFFICULTY.md: it changes no damage from burning or
        // lava.
        for difficulty in Difficulty::ALL {
            let mut app = app_in(GameMode::Survival, difficulty);
            let in_lava = losses(&mut app, at_the_feet, nowhere, 11);
            assert_eq!(in_lava, [(1, 4.0), (11, 4.0)], "{difficulty:?}");
            let after = losses(&mut app, nowhere, nowhere, 400);
            assert_eq!(after, burning_hits(), "{difficulty:?}");
        }
    }

    #[test]
    fn in_creative_mode_neither_lava_nor_burning_hurts() {
        // specification/FLUIDS.md, Lava; specification/GAME-MODES.md.
        let mut app = app_in(GameMode::Creative, Difficulty::Medium);
        assert_eq!(losses(&mut app, at_the_feet, nowhere, 50), []);
        assert_eq!(losses(&mut app, nowhere, nowhere, 400), []);
    }
}

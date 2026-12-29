//! The player's eyes at the surface of the water: a sound when they go under
//! it and another when they come back out (`specification/SOUND.md`, Which
//! events make a sound, Water).

use bevy::prelude::*;

use crate::combat::damage::Health;
use crate::player::events::{PlayerDid, PlayerEvent};

use super::death::Returning;
use super::ground::Ground;
use super::movement::Body;

/// Whether the player's eyes were under water at the end of the last tick,
/// or `None` before the first tick in the world. A player who enters or
/// returns to the world passes no surface, so nothing is heard then.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EyesUnder(Option<bool>);

/// One tick of the player's eyes: they are heard when they have gone under
/// water since the last tick, and when they have come back out. They are at
/// the eye height of the body, as for breathing ([`super::air::breathe`]).
pub(super) fn hear_the_surface<G: Ground>(
    shown: Res<G>,
    mut players: Query<(Entity, &Body, Option<&Health>, &mut EyesUnder), Without<Returning>>,
    mut events: MessageWriter<PlayerDid>,
) {
    for (player, body, health, mut eyes) in &mut players {
        if health.is_some_and(Health::is_gone) {
            // The way from where they died is no way out of the water.
            *eyes = EyesUnder::default();
            continue;
        }
        let under = shown.eye_in_water(body.feet + Vec3::Y * body.eye_height());
        match (eyes.0.replace(under), under) {
            (Some(false), true) => {
                events.write(PlayerDid {
                    player,
                    event: PlayerEvent::EyesUnder,
                });
            }
            (Some(true), false) => {
                events.write(PlayerDid {
                    player,
                    event: PlayerEvent::EyesOut,
                });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;

    /// The height of the water surface of [`Pool`].
    const SURFACE: f32 = 66.5;

    /// A test world whose water fills everything up to [`SURFACE`].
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
            Vec3::new(0.5, 70.0, 0.5)
        }
    }

    /// Feet well above the water, feet in it with the eyes above the surface,
    /// and feet deep enough for the eyes to be under it.
    const ABOVE: f32 = 70.0;
    const WADING: f32 = 65.0;
    const DEEP: f32 = 64.0;

    /// What is heard while the feet of a player who enters the world are at
    /// each of `feet` for one tick, standing or `ducking`.
    fn heard(feet: &[(f32, bool)]) -> Vec<PlayerEvent> {
        let mut app = App::new();
        app.init_resource::<Pool>().add_message::<PlayerDid>();
        let body = Body::at(Vec3::ZERO, 0.0);
        let player = app.world_mut().spawn((body, EyesUnder::default())).id();
        for &(height, ducking) in feet {
            let at = Body {
                ducking,
                ..Body::at(Vec3::new(0.5, height, 0.5), 0.0)
            };
            app.world_mut().entity_mut(player).insert(at);
            assert!(
                app.world_mut()
                    .run_system_once(hear_the_surface::<Pool>)
                    .is_ok()
            );
        }
        let sounds = app.world().resource::<Messages<PlayerDid>>();
        let sounds = sounds.iter_current_update_messages();
        sounds.map(|did| did.event).collect()
    }

    #[test]
    fn going_under_and_coming_out_are_each_heard_once() {
        // specification/SOUND.md, Which events make a sound, Water: the eyes
        // going under the water's surface, and coming back out.
        let dive = [ABOVE, WADING, DEEP, DEEP, DEEP].map(|feet| (feet, false));
        assert_eq!(heard(&dive), [PlayerEvent::EyesUnder]);
        let dive_and_back = [ABOVE, DEEP, DEEP, WADING, ABOVE].map(|feet| (feet, false));
        assert_eq!(
            heard(&dive_and_back),
            [PlayerEvent::EyesUnder, PlayerEvent::EyesOut]
        );
    }

    #[test]
    fn water_that_does_not_reach_the_eyes_is_not_heard() {
        // Issue #585: walking in shallow water with the eyes above it plays
        // neither.
        let walk = [ABOVE, WADING, WADING, ABOVE].map(|feet| (feet, false));
        assert_eq!(heard(&walk), []);
    }

    #[test]
    fn ducking_under_the_surface_is_heard() {
        // game-mechanics/PLAYER.md, Player: movement: the eyes are 1.27 above
        // the feet while ducking, 1.62 standing.
        assert_eq!(
            heard(&[(WADING, false), (WADING, true), (WADING, false)]),
            [PlayerEvent::EyesUnder, PlayerEvent::EyesOut]
        );
    }

    #[test]
    fn a_player_who_enters_the_world_under_water_hears_nothing() {
        // Our reading of specification/SOUND.md: the eyes did not go under
        // the surface, they were under it already.
        assert_eq!(heard(&[(DEEP, false), (DEEP, false)]), []);
    }
}

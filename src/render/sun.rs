//! The light of the world in play (`specification/WORLD.md`, Day and
//! night; `game-mechanics/LIGHT.md`, Sunlight and shadows): the sun crosses
//! the sky with the time of day, from the east through high in the south at
//! noon to the west, and the dim light of the moon comes from the opposite
//! side by night. With the shadows setting on, where the game offers it,
//! blocks cast shadows from that light.
//!
//! The time of day is the one of play ([`PlayTime`]): the world's saved time
//! moved on by the game's ticks, until the world's own day clock exists
//! (issue #187).

use std::f32::consts::TAU;

use bevy::light::CascadeShadowConfigBuilder;
use bevy::prelude::*;

use crate::app_state::AppState;
use crate::day_night::{DAY_LENGTH_TICKS, PlayTime};
use crate::settings::Settings;

/// The tick of the day at which the sun stands on the eastern horizon: the
/// first tick, a quarter of a day before noon (`game-mechanics/LIGHT.md`,
/// Sky light and time of day: noon at 6,000).
const SUNRISE_TICK: u32 = 0;

/// How far the sun's path leans to the south (positive z), as a share of
/// its height: the sun at noon stands a little south of straight up, so
/// that the faces towards north and south are lit differently.
/// Placeholder: no spec sets it (`game-mechanics/LIGHT.md`, Sunlight and
/// shadows, open).
const SOUTH_LEAN: f32 = 0.35;

/// The sunlight at noon, in lux: the light the world had before the sun
/// moved. Placeholder art.
const NOON_SUNLIGHT: f32 = 10_000.0;
/// The moonlight, in lux, the light by night. Placeholder art: dim, but the
/// land can still be made out.
const MOONLIGHT: f32 = 1_000.0;
/// The light of the sky around, in the units of the engine's ambient
/// light: by day it lights the faces the sun does not reach, so they are
/// darker than the sunlit ones but never black; by night it is dim.
/// Placeholder art.
const DAY_SKY_LIGHT: f32 = 1_000.0;
const NIGHT_SKY_LIGHT: f32 = 200.0;
/// The height of the sun, as the sine of its angle above the horizon, from
/// which the sunlight is full; below it, it fades to moonlight at the
/// horizon. Placeholder art.
const FULL_SUN_FROM: f32 = 0.3;

/// The farthest distance from the camera at which shadows are drawn, in
/// blocks, and the end of the first, sharpest band of them. Placeholder:
/// within the view of the starting view distance.
const SHADOW_DISTANCE: f32 = 96.0;
const SHARP_SHADOW_DISTANCE: f32 = 12.0;

/// The direction towards the sun at the tick of the day `tick`, a unit
/// vector: from the east (positive x) at sunrise, highest at noon, to the
/// west at sunset, and below the horizon by night.
pub fn towards_sun(tick: u32) -> Vec3 {
    let day = DAY_LENGTH_TICKS;
    let since_sunrise = (tick % day + day - SUNRISE_TICK % day) % day;
    let angle = since_sunrise as f32 / day as f32 * TAU;
    let (height, east) = (ops::sin(angle), ops::cos(angle));
    Vec3::new(east, height, SOUTH_LEAN).normalize()
}

/// How much of the day's light there is at the tick of the day `tick`,
/// from 0, by night, to 1, while the sun stands high enough.
pub fn daylight(tick: u32) -> f32 {
    (towards_sun(tick).y / FULL_SUN_FROM).clamp(0.0, 1.0)
}

/// The light of the world at the tick of the day `tick`: the direction
/// towards where it comes from, always above the horizon (the sun by day,
/// the moon by night), and its strength in lux.
pub fn sky_light(tick: u32) -> (Vec3, f32) {
    let sun = towards_sun(tick);
    let strength = MOONLIGHT + (NOON_SUNLIGHT - MOONLIGHT) * daylight(tick);
    if sun.y > 0.0 {
        (sun, strength)
    } else {
        // The moon stands across the sky from the sun.
        (Vec3::new(-sun.x, -sun.y, sun.z), strength)
    }
}

/// The light of the sky around at the tick of the day `tick`, which lights
/// every face alike.
pub fn light_around(tick: u32) -> f32 {
    NIGHT_SKY_LIGHT + (DAY_SKY_LIGHT - NIGHT_SKY_LIGHT) * daylight(tick)
}

/// The light of the world, while the player is in it.
#[derive(Component)]
pub struct WorldLight;

/// Lights the world as play starts, at the time of day of play and with
/// shadows as the settings say.
pub(super) fn spawn_world_light(
    mut commands: Commands,
    time: Option<Res<PlayTime>>,
    settings: Option<Res<Settings>>,
    around: Option<ResMut<GlobalAmbientLight>>,
) {
    let tick = time.map_or(0, |time| time.time_of_day());
    let (towards, strength) = sky_light(tick);
    if let Some(mut around) = around {
        around.brightness = light_around(tick);
    }
    commands.spawn((
        DespawnOnExit(AppState::InGame),
        WorldLight,
        DirectionalLight {
            illuminance: strength,
            shadow_maps_enabled: settings.is_some_and(|settings| settings.draws_shadows()),
            ..default()
        },
        CascadeShadowConfigBuilder {
            first_cascade_far_bound: SHARP_SHADOW_DISTANCE,
            maximum_distance: SHADOW_DISTANCE,
            ..default()
        }
        .build(),
        Transform::default().looking_to(-towards, Vec3::Y),
    ));
}

/// Keeps the light of the world at the time of day of play, and its
/// shadows as the settings say.
pub(super) fn follow_the_sun(
    time: Option<Res<PlayTime>>,
    settings: Option<Res<Settings>>,
    mut lights: Query<(&mut DirectionalLight, &mut Transform), With<WorldLight>>,
    around: Option<ResMut<GlobalAmbientLight>>,
) {
    let tick = time.map_or(0, |time| time.time_of_day());
    let (towards, strength) = sky_light(tick);
    if let Some(mut around) = around {
        let wanted = light_around(tick);
        if around.brightness != wanted {
            around.brightness = wanted;
        }
    }
    let shadows = settings.is_some_and(|settings| settings.draws_shadows());
    let wanted = Transform::default().looking_to(-towards, Vec3::Y);
    for (mut light, mut transform) in &mut lights {
        if light.illuminance != strength {
            light.illuminance = strength;
        }
        if light.shadow_maps_enabled != shadows {
            light.shadow_maps_enabled = shadows;
        }
        transform.set_if_neq(wanted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// Noon, sunset and midnight (`game-mechanics/LIGHT.md`, Sky light and
    /// time of day).
    const NOON: u32 = 6_000;
    const SUNSET: u32 = 12_000;
    const MIDNIGHT: u32 = 18_000;

    #[test]
    fn the_sun_is_highest_at_noon() {
        let noon = towards_sun(NOON).y;
        for tick in (0..DAY_LENGTH_TICKS).step_by(250) {
            assert!(towards_sun(tick).y <= noon, "tick {tick}");
        }
    }

    #[test]
    fn the_sun_comes_from_the_east_in_the_morning_and_the_west_in_the_evening() {
        // East is positive x (`game-mechanics/WORLD.md`; north is negative z).
        for morning in [1_000, 3_000, 5_000] {
            assert!(towards_sun(morning).x > 0.0, "tick {morning}");
            assert!(towards_sun(morning).y > 0.0, "tick {morning}");
        }
        for evening in [7_000, 9_000, 11_000] {
            assert!(towards_sun(evening).x < 0.0, "tick {evening}");
            assert!(towards_sun(evening).y > 0.0, "tick {evening}");
        }
    }

    #[test]
    fn the_sun_is_below_the_horizon_at_midnight() {
        assert!(towards_sun(MIDNIGHT).y < 0.0);
    }

    #[test]
    fn the_sun_rises_and_sets_at_the_horizon() {
        assert!(towards_sun(0).y.abs() < 1e-3, "sunrise");
        assert!(towards_sun(SUNSET).y.abs() < 1e-3, "sunset");
    }

    #[test]
    fn the_light_always_comes_from_above_the_horizon() {
        for tick in (0..DAY_LENGTH_TICKS).step_by(100) {
            assert!(sky_light(tick).0.y >= 0.0, "tick {tick}");
        }
    }

    #[test]
    fn by_night_the_light_comes_from_the_side_opposite_the_sun() {
        let (towards, _) = sky_light(MIDNIGHT);
        let sun = towards_sun(MIDNIGHT);
        assert!(towards.y > 0.0);
        assert!(towards.dot(sun) < 0.0, "{towards} against the sun at {sun}");
    }

    #[test]
    fn the_light_is_strongest_at_noon_and_dim_at_night() {
        let noon = sky_light(NOON).1;
        for tick in (0..DAY_LENGTH_TICKS).step_by(250) {
            assert!(sky_light(tick).1 <= noon, "tick {tick}");
        }
        assert!(sky_light(MIDNIGHT).1 < noon / 2.0, "night is dim");
        assert!(sky_light(MIDNIGHT).1 > 0.0, "but not black");
    }

    #[test]
    fn the_sky_around_is_brighter_by_day_than_by_night() {
        assert!(light_around(NOON) > light_around(MIDNIGHT));
        assert!(light_around(MIDNIGHT) > 0.0, "the night is not black");
    }

    #[test]
    fn the_light_weakens_towards_sunset() {
        let evening = [NOON, 10_000, 11_500];
        let strengths = evening.map(|tick| sky_light(tick).1);
        assert!(
            strengths[1] <= strengths[0] && strengths[2] < strengths[1],
            "{strengths:?}"
        );
    }

    /// A test app in play at the tick of the day `tick`, with `settings`.
    fn lit_app(tick: u32, settings: Settings) -> App {
        use bevy::state::app::StatesPlugin;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<AppState>()
            .init_resource::<GlobalAmbientLight>()
            .insert_resource(PlayTime {
                start: tick,
                ticks: 0,
            })
            .insert_resource(settings)
            .add_systems(OnEnter(AppState::InGame), spawn_world_light)
            .add_systems(Update, follow_the_sun.run_if(in_state(AppState::InGame)));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app
    }

    /// The light of the world: where it comes from, and whether it casts
    /// shadows.
    fn light(app: &mut App) -> (Vec3, bool) {
        let mut lights = app
            .world_mut()
            .query_filtered::<(&DirectionalLight, &Transform), With<WorldLight>>();
        let found: Vec<(Vec3, bool)> = lights
            .iter(app.world())
            .map(|(light, transform)| (-transform.forward().as_vec3(), light.shadow_maps_enabled))
            .collect();
        assert_eq!(found.len(), 1, "one light of the world");
        found[0]
    }

    #[test]
    fn the_world_is_lit_from_where_the_sun_stands() {
        for tick in [NOON, 3_000, 9_000, MIDNIGHT] {
            let mut app = lit_app(tick, Settings::default());
            let (towards, _) = light(&mut app);
            assert!(towards.distance(sky_light(tick).0) < 1e-4, "tick {tick}");
        }
    }

    #[test]
    fn the_light_moves_on_with_the_time_of_day() {
        let mut app = lit_app(3_000, Settings::default());
        let morning = light(&mut app).0;
        app.world_mut().resource_mut::<PlayTime>().ticks = 6_000;
        app.update();
        let afternoon = light(&mut app).0;
        assert!(
            morning.x > 0.0 && afternoon.x < 0.0,
            "{morning} then {afternoon}"
        );
    }

    #[test]
    fn the_sky_around_follows_the_time_of_day() {
        let mut app = lit_app(NOON, Settings::default());
        let around = |app: &App| app.world().resource::<GlobalAmbientLight>().brightness;
        assert_eq!(around(&app), light_around(NOON));
        app.world_mut().resource_mut::<PlayTime>().ticks = 12_000;
        app.update();
        assert_eq!(around(&app), light_around(MIDNIGHT));
    }

    #[test]
    fn shadows_follow_the_setting() {
        let mut app = lit_app(NOON, Settings::default());
        assert!(!light(&mut app).1, "off for a new player");
        app.world_mut().resource_mut::<Settings>().shadows = true;
        app.update();
        assert_eq!(light(&mut app).1, crate::settings::shadows_offered());
        app.world_mut().resource_mut::<Settings>().shadows = false;
        app.update();
        assert!(!light(&mut app).1);
    }
}

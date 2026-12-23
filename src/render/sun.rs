//! The light of the world in play (`specification/WORLD.md`, Day and
//! night; `game-mechanics/LIGHT.md`, Sunlight and shadows): the sun crosses
//! the sky with the time of day, from the east through high in the south at
//! noon to the west, and the dim light of the moon comes from the opposite
//! side by night. With the shadows setting above off, where the game offers
//! it, blocks cast shadows from that light, drawn as the setting's step says
//! (`super::graphics`).
//!
//! The time of day is the one of play ([`PlayTime`]): the world's saved time
//! moved on by the game's ticks, until the world's own day clock exists
//! (issue #187).

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::app_state::AppState;
use crate::day_night::{DAY_LENGTH_TICKS, PlayTime};
use crate::light::{BRIGHTEST, NIGHT_SKY_LEVEL, day_share};
use crate::settings::{Quality, Settings};

use super::graphics::light_shadows;

/// The tick of the day at which the sun stands on the eastern horizon: the
/// first tick, a quarter of a day before noon (`game-mechanics/LIGHT.md`,
/// Sky light and time of day: noon at 6,000).
const SUNRISE_TICK: u32 = 0;
/// Noon (`game-mechanics/LIGHT.md`, Sky light and time of day).
const NOON_TICK: u32 = 6_000;

/// How far the sun's path leans to the south (positive z), as a share of
/// its height: the sun at noon stands a little south of straight up, so
/// that the faces towards north and south are lit differently.
/// Placeholder: no spec sets it (`game-mechanics/LIGHT.md`, Sunlight and
/// shadows, open).
const SOUTH_LEAN: f32 = 0.35;

/// The sunlight at noon, in lux: the light the world had before the sun
/// moved. Placeholder art.
pub(super) const NOON_SUNLIGHT: f32 = 10_000.0;
/// The moonlight, in lux, the light by night. Placeholder art: dim, but the
/// land can still be made out.
const MOONLIGHT: f32 = 1_000.0;
/// The light of the sky around at noon and by night, in the units of the
/// engine's ambient light: at noon it lights the faces the sun does not reach,
/// so they are darker than the sunlit ones but never black; by night it is
/// dim, a fifth of that (`game-mechanics/LIGHT.md`, Sunlight and shadows).
/// Placeholder art.
pub(super) const DAY_SKY_LIGHT: f32 = 1_000.0;
const NIGHT_SKY_LIGHT: f32 = 200.0;
/// The height of the sun, as the sine of its angle above the horizon, from
/// which the sunlight is full; below it, it fades to moonlight at the
/// horizon. Placeholder art.
const FULL_SUN_FROM: f32 = 0.3;

/// The direction towards the sun at the tick of the day `tick`, a unit
/// vector: from the east (positive x) at sunrise, highest at noon, to the
/// west at sunset, and below the horizon by night.
pub fn towards_sun(tick: u32) -> Vec3 {
    towards_sun_between(tick % DAY_LENGTH_TICKS, 0.0)
}

/// The direction towards the sun when the part `on` of the tick after the
/// tick of the day `tick` has passed.
fn towards_sun_between(tick: u32, on: f32) -> Vec3 {
    let since_sunrise = (tick as f32 - SUNRISE_TICK as f32) + on;
    let angle = since_sunrise / DAY_LENGTH_TICKS as f32 * TAU;
    let (height, east) = (ops::sin(angle), ops::cos(angle));
    Vec3::new(east, height, SOUTH_LEAN).normalize()
}

/// How bright the open is at the tick of the day `tick`, from 0, by night, to
/// 1, by day (`game-mechanics/LIGHT.md`, Sky light and time of day): the
/// colours of the sky, the fog and the clouds change with it.
pub fn daylight(tick: u32) -> f32 {
    day_share(tick)
}

/// The light level of the open sky at the tick of the day `tick`, before it
/// is rounded to a whole level, as a share of the brightest level.
fn open_share(tick: u32) -> f32 {
    let night = f32::from(NIGHT_SKY_LEVEL) / f32::from(BRIGHTEST);
    night + (1.0 - night) * day_share(tick)
}

/// The light of the world at the tick of the day `tick`: the direction
/// towards where it comes from, always above the horizon (the sun by day,
/// the moon by night), and its strength in lux.
pub fn sky_light(tick: u32) -> (Vec3, f32) {
    sky_light_between(tick % DAY_LENGTH_TICKS, 0.0)
}

/// [`sky_light`] when the part `on` of the tick after `tick` has passed. The
/// strength is that of the tick.
fn sky_light_between(tick: u32, on: f32) -> (Vec3, f32) {
    let sun = towards_sun_between(tick, on);
    let full = (towards_sun(tick).y / FULL_SUN_FROM).clamp(0.0, 1.0);
    let strength = MOONLIGHT + (NOON_SUNLIGHT - MOONLIGHT) * full;
    if sun.y > 0.0 {
        (sun, strength)
    } else {
        // The moon stands across the sky from the sun.
        (Vec3::new(-sun.x, -sun.y, sun.z), strength)
    }
}

/// How bright level ground in the open shows by the sun alone at the tick of
/// the day `tick`, for a white block: the lighting step of blocks
/// (`super::block_light`) worked out for a face turned straight up, with the
/// engine's formula for the light a matte face scatters, seen head on.
fn sun_on_ground(tick: u32) -> f32 {
    let sun = towards_sun(tick);
    if sun.y <= 0.0 {
        return 0.0;
    }
    let half = (sun + Vec3::Y).normalize();
    let grazing = 0.5 + 2.0 * half.dot(sun).powi(2);
    let scattered = (1.0 + (grazing - 1.0) * (1.0 - sun.y).powi(5)) / PI;
    scattered * sun.y * sky_light(tick).1
}

/// How bright a white block face shows by a light of the sky around of 1: the
/// engine's formula for it, for a matte face seen head on, as the lighting
/// step of blocks uses it.
const SHOWN_AROUND: f32 = 0.4524;

/// The light of the sky around at the tick of the day `tick`, which lights
/// every face in the open alike (`game-mechanics/LIGHT.md`, Sunlight and
/// shadows). By day it grows by what level ground loses of the sunlight since
/// noon, or lacks of it before, so that the ground is as bright as at noon the
/// whole day; at dusk it falls to its strength by night, and at dawn it rises
/// again.
pub fn light_around(tick: u32) -> f32 {
    let lost = (sun_on_ground(NOON_TICK) - sun_on_ground(tick)) / SHOWN_AROUND;
    NIGHT_SKY_LIGHT + (DAY_SKY_LIGHT + lost - NIGHT_SKY_LIGHT) * day_share(tick)
}

/// The colour of the light of the sky around at the tick of the day `tick`:
/// white. Its alpha, which the engine hands on and does not use, tells the
/// lighting step of blocks how bright the open sky is ([`open_share`]).
fn colour_around(tick: u32) -> Color {
    Color::WHITE.with_alpha(open_share(tick))
}

/// How far the light of the world is rolled about its own direction, in
/// radians. Nothing in the world lies along the rows of the shadow maps
/// then, so the straight edge of a block's shadow moves on texel by texel
/// and not all of it at once. Any angle does that is not near a quarter turn
/// or half of one.
const ROLL: f32 = 0.45;

/// The light of the world shining from the direction `towards`. The sun and
/// the moon go round the axis from north to south, and the light keeps to
/// that axis: it hardly rolls as they go on, so the shadow maps hardly turn.
pub(super) fn shining_from(towards: Vec3) -> Transform {
    let mut light = Transform::default().looking_to(-towards, Vec3::Z);
    light.rotate_local_z(ROLL);
    light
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
        around.color = colour_around(tick);
    }
    let shadows = settings.map_or(Quality::Off, |settings| settings.drawn_shadows());
    let (shadow_maps_enabled, cascades, applied) = light_shadows(shadows);
    commands.spawn((
        DespawnOnExit(AppState::InGame),
        WorldLight,
        DirectionalLight {
            illuminance: strength,
            shadow_maps_enabled,
            ..default()
        },
        cascades,
        applied,
        shining_from(towards),
    ));
}

/// Keeps the light of the world at the time of day of play. Its shadows
/// follow the settings in `super::graphics`. The light moves on with every
/// picture and not only with every tick, between the last two ticks as the
/// camera does, so that the long shadows of a low sun glide.
pub(super) fn follow_the_sun(
    time: Option<Res<PlayTime>>,
    ticks: Option<Res<Time<Fixed>>>,
    mut lights: Query<(&mut DirectionalLight, &mut Transform), With<WorldLight>>,
    around: Option<ResMut<GlobalAmbientLight>>,
) {
    let tick = time.as_ref().map_or(0, |time| time.time_of_day());
    // Before the first tick there is none to come from.
    let (last, on) = match (&time, ticks) {
        (Some(time), Some(ticks)) if time.ticks > 0 => (
            (tick + DAY_LENGTH_TICKS - 1) % DAY_LENGTH_TICKS,
            ticks.overstep_fraction(),
        ),
        _ => (tick, 0.0),
    };
    let (towards, strength) = sky_light_between(last, on);
    if let Some(mut around) = around {
        let (brightness, color) = (light_around(tick), colour_around(tick));
        if around.brightness != brightness || around.color != color {
            around.brightness = brightness;
            around.color = color;
        }
    }
    let wanted = shining_from(towards);
    for (mut light, mut transform) in &mut lights {
        if light.illuminance != strength {
            light.illuminance = strength;
        }
        transform.set_if_neq(wanted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Noon, sunset and midnight (`game-mechanics/LIGHT.md`, Sky light and
    /// time of day).
    const NOON: u32 = NOON_TICK;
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

    /// How bright level ground in the open shows at the tick of the day `tick`,
    /// for a white block.
    fn ground(tick: u32) -> f32 {
        sun_on_ground(tick) + SHOWN_AROUND * light_around(tick)
    }

    #[test]
    fn the_light_on_level_ground_is_what_the_lighting_step_of_blocks_works_out() {
        // The numbers the engine's formulas give for a white face turned
        // straight up, seen head on: worked out apart from the code here, as
        // the light of the sky around makes up for whatever this says.
        assert!((SHOWN_AROUND - 0.45245).abs() < 1e-4, "{SHOWN_AROUND}");
        for (tick, wanted) in [(1_000, 766.44), (2_000, 1562.15), (NOON, 3004.40)] {
            let found = sun_on_ground(tick);
            assert!((found - wanted).abs() < 0.1, "tick {tick}: {found}");
        }
    }

    #[test]
    fn level_ground_stays_as_bright_as_at_noon_from_the_first_tick_until_sunset() {
        // game-mechanics/LIGHT.md, Sunlight and shadows.
        let noon = ground(NOON);
        for tick in (0..=SUNSET).step_by(250) {
            let now = ground(tick);
            assert!((now / noon - 1.0).abs() < 1e-3, "tick {tick}: {now}");
        }
    }

    #[test]
    fn the_open_gets_dark_from_sunset_to_14_000_and_bright_from_22_000_to_24_000() {
        // game-mechanics/LIGHT.md, Sky light and time of day: evenly, and
        // night-dark between them.
        let night = light_around(MIDNIGHT);
        assert!(
            (night / DAY_SKY_LIGHT - 0.2).abs() < 1e-3,
            "a fifth: {night}"
        );
        let day = light_around(SUNSET);
        for (tick, share) in [
            (12_000, 1.0),
            (12_500, 0.75),
            (13_000, 0.5),
            (14_000, 0.0),
            (22_000, 0.0),
            (23_000, 0.5),
            (23_999, 1.0),
        ] {
            let found = (light_around(tick) - night) / (day - night);
            assert!((found - share).abs() < 1e-3, "tick {tick}: {found}");
            assert!(
                (daylight(tick) - share).abs() < 1e-3,
                "tick {tick}: colours"
            );
        }
        for tick in (14_000..=22_000).step_by(500) {
            assert!((light_around(tick) - night).abs() < 1e-3, "tick {tick}");
        }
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
        // The level of the open sky, for the lighting step of blocks: 15 by
        // day and 4 by night (`game-mechanics/LIGHT.md`).
        let open = |app: &App| {
            let share = app.world().resource::<GlobalAmbientLight>().color.alpha();
            (share * 15.0 * 100.0).round() / 100.0
        };
        assert_eq!((around(&app), open(&app)), (light_around(NOON), 15.0));
        app.world_mut().resource_mut::<PlayTime>().ticks = 12_000;
        app.update();
        assert_eq!((around(&app), open(&app)), (light_around(MIDNIGHT), 4.0));
        app.world_mut().resource_mut::<PlayTime>().ticks = 7_000;
        app.update();
        assert_eq!(open(&app), 9.5, "halfway through dusk");
    }

    #[test]
    fn the_light_starts_with_the_shadows_of_the_setting() {
        let mut app = lit_app(NOON, Settings::default());
        assert!(!light(&mut app).1, "off for a new player");
        for shadows in Quality::ALL {
            let mut app = lit_app(
                NOON,
                Settings {
                    shadows: crate::settings::QualitySetting::at(shadows, Quality::Low),
                    ..default()
                },
            );
            let drawn = app.world().resource::<Settings>().drawn_shadows();
            assert_eq!(light(&mut app).1, drawn != Quality::Off, "{shadows:?}");
        }
    }

    #[test]
    fn the_light_moves_on_between_two_ticks() {
        // specification/WORLD.md, Day and night: the shadows glide.
        let mut app = lit_app(3_000, Settings::default());
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            crate::tick::TICK / 4,
        ));
        app.world_mut().resource_mut::<PlayTime>().ticks = 1;
        app.update();
        let before = light(&mut app).0;
        app.update();
        let after = light(&mut app).0;
        let tick = towards_sun(3_000).distance(towards_sun(3_001));
        let moved = before.distance(after);
        assert!(
            moved > 0.0 && moved < tick,
            "{moved} of the {tick} of a tick"
        );
    }
}

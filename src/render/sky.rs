//! The colour of the sky in play (`specification/WORLD.md`, Sky and clouds;
//! `game-mechanics/WORLD.md`, Sky and clouds): a clear blue by day and a
//! dark blue by night, changing between them as the sunlight does, at
//! sunrise and sunset. The distance fog always has the sky's colour
//! (`game-mechanics/WORLD.md`, Distance fog), so it changes with it.

use bevy::prelude::*;

use super::sun::daylight;
use super::view_fog::EdgeFog;
use crate::day_night::PlayTime;

/// The clear blue of the sky by day. The sky is drawn as the land is,
/// through the engine's tone mapping (`super::view_fog::SkyDome`), so this
/// is the colour before it: on screen it shows as about sRGB (0.53, 0.74,
/// 0.96), matched by eye on screenshots. Placeholder art.
pub const DAY_SKY: Color = Color::linear_rgb(0.2, 0.9, 3.0);

/// The dark blue of the sky by night, before tone mapping, as [`DAY_SKY`].
/// Placeholder art, matched by eye on screenshots.
pub const NIGHT_SKY: Color = Color::linear_rgb(0.004, 0.008, 0.04);

/// The colour of the sky at the tick of the day `tick`: the day's blue while
/// the sunlight is full, the night's while there is only moonlight, and
/// between them as the sunlight fades (`game-mechanics/WORLD.md`, Sky and
/// clouds).
pub fn sky_colour(tick: u32) -> Color {
    let share = daylight(tick);
    let (night, day) = (NIGHT_SKY.to_linear(), DAY_SKY.to_linear());
    Color::LinearRgba(night.mix(&day, share))
}

/// Keeps the sky of every camera of play, and so its fog, at the colour of
/// the time of day of play.
pub(super) fn follow_the_time_of_day(
    time: Option<Res<PlayTime>>,
    mut cameras: Query<(&mut Camera, &mut EdgeFog)>,
) {
    let tick = time.map_or(0, |time| time.time_of_day());
    let wanted = sky_colour(tick);
    for (mut camera, mut fog) in &mut cameras {
        if fog.sky != wanted {
            fog.sky = wanted;
        }
        if !matches!(camera.clear_color, ClearColorConfig::Custom(sky) if sky == wanted) {
            camera.clear_color = ClearColorConfig::Custom(wanted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::day_night::DAY_LENGTH_TICKS;
    use crate::render::view_fog::edge_fog;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// Noon, sunset and midnight (`game-mechanics/LIGHT.md`, Sky light and
    /// time of day).
    const NOON: u32 = 6_000;
    const SUNSET: u32 = 12_000;
    const MIDNIGHT: u32 = 18_000;

    /// How bright a colour is: the sum of its linear channels.
    fn brightness(colour: Color) -> f32 {
        let c = colour.to_linear();
        c.red + c.green + c.blue
    }

    #[test]
    fn the_sky_is_brighter_by_day_than_by_night() {
        assert!(brightness(sky_colour(NOON)) > brightness(sky_colour(MIDNIGHT)));
    }

    #[test]
    fn the_sky_is_blue_by_day_and_by_night() {
        for tick in [NOON, MIDNIGHT] {
            let c = sky_colour(tick).to_linear();
            assert!(c.blue > c.red && c.blue > c.green, "tick {tick}: {c:?}");
        }
    }

    #[test]
    fn the_sky_darkens_as_the_sun_sets() {
        let evening = [NOON, 11_000, SUNSET, 13_000].map(|tick| brightness(sky_colour(tick)));
        assert!(
            evening.windows(2).all(|pair| pair[1] <= pair[0]),
            "{evening:?}"
        );
        assert!(evening[3] < evening[0], "{evening:?}");
    }

    #[test]
    fn the_sky_is_brightest_at_noon() {
        let noon = brightness(sky_colour(NOON));
        for tick in (0..DAY_LENGTH_TICKS).step_by(250) {
            assert!(brightness(sky_colour(tick)) <= noon, "tick {tick}");
        }
    }

    /// A test app with one camera of play at the tick of the day `tick`.
    fn app_at(tick: u32) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(PlayTime {
                start: tick,
                ticks: 0,
            })
            .add_systems(Update, follow_the_time_of_day);
        app.world_mut()
            .spawn((Camera::default(), edge_fog(DAY_SKY)));
        app.update();
        app
    }

    /// The sky and the fog's sky of the one camera.
    fn skies(app: &mut App) -> (ClearColorConfig, Color) {
        let mut cameras = app.world_mut().query::<(&Camera, &EdgeFog)>();
        let found: Vec<_> = cameras
            .iter(app.world())
            .map(|(camera, fog)| (camera.clear_color, fog.sky))
            .collect();
        assert_eq!(found.len(), 1, "one camera of play");
        found[0]
    }

    #[test]
    fn the_sky_of_play_follows_the_time_of_day() {
        let mut app = app_at(NOON);
        let (_, noon) = skies(&mut app);
        app.world_mut().resource_mut::<PlayTime>().ticks = u64::from(MIDNIGHT - NOON);
        app.update();
        let (_, midnight) = skies(&mut app);
        assert!(
            brightness(midnight) < brightness(noon),
            "{noon:?} then {midnight:?}"
        );
    }

    #[test]
    fn the_fog_keeps_the_colour_of_the_sky() {
        // game-mechanics/WORLD.md, Distance fog: the fog is always the colour
        // of the sky.
        for tick in [NOON, SUNSET, MIDNIGHT] {
            let mut app = app_at(tick);
            let (clear, fog) = skies(&mut app);
            assert!(
                matches!(clear, ClearColorConfig::Custom(sky) if sky == fog),
                "tick {tick}: the fog {fog:?} is not the sky {clear:?}"
            );
            assert_eq!(fog, sky_colour(tick), "tick {tick}");
        }
    }
}

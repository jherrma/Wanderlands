//! The colour of the sky in play (`specification/WORLD.md`, Sky and clouds;
//! `game-mechanics/WORLD.md`, Sky and clouds): a clear blue by day and a
//! dark blue by night, changing between them as the light in the open does, at
//! dusk and at dawn. The distance fog always has the sky's colour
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

/// The colour of the sky at the tick of the day `tick`: the day's blue by day,
/// the night's by night, and between them as the light in the open falls and
/// rises (`game-mechanics/WORLD.md`, Sky and clouds).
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
    use crate::render::view_fog::edge_fog;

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
    fn the_sky_keeps_the_blue_of_the_day_until_sunset_and_then_darkens() {
        // game-mechanics/LIGHT.md, Sky light and time of day: from tick
        // 12,000 to tick 14,000.
        for tick in [0, NOON, 11_000, SUNSET] {
            assert_eq!(sky_colour(tick), sky_colour(NOON), "tick {tick}");
        }
        let dusk = [SUNSET, 12_500, 13_000, 13_500, 14_000];
        let dusk = dusk.map(|tick| brightness(sky_colour(tick)));
        assert!(dusk.windows(2).all(|pair| pair[1] < pair[0]), "{dusk:?}");
        assert_eq!(sky_colour(14_000), sky_colour(MIDNIGHT));
    }

    /// A test app with one camera of play at the tick of the day `tick`.
    fn app_at(tick: u32) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(PlayTime {
                start: tick,
                ticks: 0,
                ..default()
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

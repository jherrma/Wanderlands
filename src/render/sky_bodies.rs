//! The sun and the moon in the sky of play (`specification/WORLD.md`, Day
//! and night; `game-mechanics/LIGHT.md`, Sun and moon): each is a square
//! drawn far away in the direction its light comes from, so it crosses the
//! sky with the time of day as the light does. They keep their place in the
//! sky as the player moves, as anything infinitely far away does, and
//! neither the distance fog nor the view under water hides them. Each shows
//! only while it stands above the horizon.

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use bevy::transform::TransformSystems;

use super::sun::towards_sun;
use super::view_fog::EdgeFog;
use crate::app_state::AppState;
use crate::day_night::PlayTime;

/// How far from the camera the sun and the moon are drawn, in blocks:
/// beyond the farthest cloud ([`super::clouds::CLOUD_REACH`] across, the
/// cloud layer's height up), so the clouds pass in front of them, and
/// within the sky ([`super::view_fog::SKY_RADIUS`]), so the sky does not
/// hide them.
pub const SKY_BODY_DISTANCE: f32 = 800.0;

/// How wide the sun looks, as the share of its distance its side spans:
/// about six degrees of the sky (`game-mechanics/LIGHT.md`, Sun and moon).
const SUN_WIDTH: f32 = 0.1;

/// How wide the moon looks, as [`SUN_WIDTH`]: a little smaller than the
/// sun (`game-mechanics/LIGHT.md`, Sun and moon).
const MOON_WIDTH: f32 = 0.08;

/// The colour of the sun, before tone mapping: a bright pale yellow, which
/// stays yellow enough through the engine's tone mapping to stand apart from
/// the white clouds. Placeholder art, matched by eye on screenshots.
const SUN_COLOUR: Color = Color::linear_rgb(6.0, 4.0, 1.0);

/// The colour of the moon: a pale grey, before tone mapping. Placeholder
/// art, matched by eye on screenshots.
const MOON_COLOUR: Color = Color::linear_rgb(1.2, 1.2, 1.4);

/// The sun or the moon.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkyBody {
    Sun,
    Moon,
}

impl SkyBody {
    /// The direction from the player towards this body at the tick of the
    /// day `tick`, a unit vector. The moon stands across the sky from the
    /// sun, as its light does ([`super::sun::sky_light`]).
    pub fn towards(self, tick: u32) -> Vec3 {
        let sun = towards_sun(tick);
        match self {
            SkyBody::Sun => sun,
            SkyBody::Moon => Vec3::new(-sun.x, -sun.y, sun.z),
        }
    }

    /// The side of this body's square, in blocks, at [`SKY_BODY_DISTANCE`].
    fn side(self) -> f32 {
        SKY_BODY_DISTANCE
            * match self {
                SkyBody::Sun => SUN_WIDTH,
                SkyBody::Moon => MOON_WIDTH,
            }
    }

    /// Whether any of this body stands above the horizon at the tick of the
    /// day `tick`.
    pub fn is_up(self, tick: u32) -> bool {
        // The sine of half the angle its square spans, so it sets only when
        // its top edge is under the horizon.
        let half = self.side() / 2.0 / SKY_BODY_DISTANCE;
        self.towards(tick).y > -half
    }

    fn colour(self) -> Color {
        match self {
            SkyBody::Sun => SUN_COLOUR,
            SkyBody::Moon => MOON_COLOUR,
        }
    }
}

/// The sun and the moon in play.
pub struct SkyBodiesPlugin;

impl Plugin for SkyBodiesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            place_sky_bodies
                .before(TransformSystems::Propagate)
                .run_if(in_state(AppState::InGame)),
        );
    }
}

/// Where a body is drawn for a camera at `eye` at the tick of the day
/// `tick`: far off in its direction, its square turned towards the camera.
/// Its edges keep to the directions of the sky (south is "up" on the
/// square), so it does not turn as the player turns.
fn placed(body: SkyBody, eye: Vec3, tick: u32) -> Transform {
    let towards = body.towards(tick);
    Transform::from_translation(eye + towards * SKY_BODY_DISTANCE).looking_to(-towards, Vec3::Z)
}

/// Draws the sun and the moon of the camera of play where the time of day
/// puts them, and only while they are up.
fn place_sky_bodies(
    mut commands: Commands,
    time: Option<Res<PlayTime>>,
    cameras: Query<&Transform, (With<EdgeFog>, Without<SkyBody>)>,
    mut bodies: Query<(&SkyBody, &mut Transform, &mut Visibility)>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let Some(camera) = cameras.iter().next() else {
        return;
    };
    let tick = time.map_or(0, |time| time.time_of_day());
    let eye = camera.translation;
    if bodies.is_empty() {
        let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else {
            return;
        };
        for body in [SkyBody::Sun, SkyBody::Moon] {
            let side = body.side();
            commands.spawn((
                DespawnOnExit(AppState::InGame),
                body,
                Mesh3d(meshes.add(Rectangle::new(side, side))),
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: body.colour(),
                    unlit: true,
                    // Neither the distance fog nor the view under water
                    // hides the sun and the moon (`specification/FLUIDS.md`).
                    fog_enabled: false,
                    cull_mode: None,
                    ..default()
                })),
                NotShadowCaster,
                NotShadowReceiver,
                placed(body, eye, tick),
                visibility(body, tick),
            ));
        }
        return;
    }
    for (&body, mut transform, mut shown) in &mut bodies {
        transform.set_if_neq(placed(body, eye, tick));
        shown.set_if_neq(visibility(body, tick));
    }
}

fn visibility(body: SkyBody, tick: u32) -> Visibility {
    if body.is_up(tick) {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::clouds::{CLOUD_BOTTOM, CLOUD_HEIGHT, CLOUD_REACH};
    use crate::render::sky::DAY_SKY;
    use crate::render::sun::sky_light;
    use crate::render::view_fog::{SKY_RADIUS, edge_fog};
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// Noon and midnight (`game-mechanics/LIGHT.md`, Sky light and
    /// time of day).
    const NOON: u32 = 6_000;
    const MIDNIGHT: u32 = 18_000;

    /// The lowest level of the world (`game-mechanics/WORLD.md`, World
    /// height).
    const LOWEST_LEVEL: f32 = 0.0;

    /// A test app in play at the tick of the day `tick`, with a camera of
    /// play at `eye`.
    fn app_at(tick: u32, eye: Vec3) -> App {
        use bevy::state::app::StatesPlugin;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_state::<AppState>()
            .insert_resource(PlayTime {
                start: tick,
                ticks: 0,
            })
            .add_plugins(SkyBodiesPlugin);
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.world_mut()
            .spawn((Transform::from_translation(eye), edge_fog(DAY_SKY)));
        app.update();
        app
    }

    /// Where `body` is drawn, whether it is shown, and its material.
    fn drawn(app: &mut App, body: SkyBody) -> (Vec3, bool, StandardMaterial) {
        let mut bodies = app.world_mut().query::<(
            &SkyBody,
            &Transform,
            &Visibility,
            &MeshMaterial3d<StandardMaterial>,
        )>();
        let found: Vec<_> = bodies
            .iter(app.world())
            .filter(|(found, ..)| **found == body)
            .map(|(_, transform, shown, material)| {
                (
                    transform.translation,
                    *shown != Visibility::Hidden,
                    material.0.clone(),
                )
            })
            .collect();
        assert_eq!(found.len(), 1, "one {body:?}");
        let (at, shown, material) = found[0].clone();
        let material = app
            .world()
            .resource::<Assets<StandardMaterial>>()
            .get(&material)
            .cloned()
            .unwrap_or_default();
        (at, shown, material)
    }

    fn set_tick(app: &mut App, tick: u32) {
        *app.world_mut().resource_mut::<PlayTime>() = PlayTime {
            start: tick,
            ticks: 0,
        };
        app.update();
    }

    #[test]
    fn the_sun_is_drawn_where_the_sunlight_comes_from() {
        // specification/WORLD.md, Day and night: the sunlight falls from
        // where the sun stands.
        let eye = Vec3::new(10.0, 70.0, -5.0);
        for tick in [1_000, 3_000, NOON, 9_000, 11_000] {
            let mut app = app_at(tick, eye);
            let (at, shown, _) = drawn(&mut app, SkyBody::Sun);
            assert!(shown, "the sun is up at tick {tick}");
            let seen = (at - eye).normalize();
            assert!(
                seen.distance(sky_light(tick).0) < 1e-3,
                "tick {tick}: {seen}"
            );
        }
    }

    #[test]
    fn the_moon_is_drawn_where_the_moonlight_comes_from() {
        let eye = Vec3::new(0.0, 64.0, 0.0);
        for tick in [14_000, MIDNIGHT, 22_000] {
            let mut app = app_at(tick, eye);
            let (at, shown, _) = drawn(&mut app, SkyBody::Moon);
            assert!(shown, "the moon is up at tick {tick}");
            let seen = (at - eye).normalize();
            assert!(
                seen.distance(sky_light(tick).0) < 1e-3,
                "tick {tick}: {seen}"
            );
        }
    }

    #[test]
    fn the_sun_crosses_the_sky_from_east_to_west() {
        // From the east in the morning to the west in the evening
        // (specification/WORLD.md, Day and night); east is positive x, as
        // for the sunlight.
        let mut app = app_at(2_000, Vec3::ZERO);
        let morning = drawn(&mut app, SkyBody::Sun).0;
        set_tick(&mut app, NOON);
        let noon = drawn(&mut app, SkyBody::Sun).0;
        set_tick(&mut app, 10_000);
        let evening = drawn(&mut app, SkyBody::Sun).0;
        assert!(
            morning.x > 0.0 && evening.x < 0.0,
            "{morning} then {evening}"
        );
        assert!(
            noon.y > morning.y && noon.y > evening.y,
            "highest at noon: {noon}"
        );
    }

    #[test]
    fn the_sun_is_gone_at_night_and_the_moon_by_day() {
        let mut app = app_at(MIDNIGHT, Vec3::ZERO);
        assert!(!drawn(&mut app, SkyBody::Sun).1, "no sun at midnight");
        assert!(drawn(&mut app, SkyBody::Moon).1, "the moon at midnight");
        set_tick(&mut app, NOON);
        assert!(drawn(&mut app, SkyBody::Sun).1, "the sun at noon");
        assert!(!drawn(&mut app, SkyBody::Moon).1, "no moon at noon");
    }

    #[test]
    fn the_sun_keeps_its_place_in_the_sky_as_the_player_moves() {
        let start = Vec3::new(0.0, 64.0, 0.0);
        let mut app = app_at(3_000, start);
        let before = drawn(&mut app, SkyBody::Sun).0 - start;
        let moved = Vec3::new(500.0, 120.0, -300.0);
        let mut cameras = app
            .world_mut()
            .query_filtered::<&mut Transform, With<EdgeFog>>();
        for mut transform in cameras.iter_mut(app.world_mut()) {
            transform.translation = moved;
        }
        app.update();
        let after = drawn(&mut app, SkyBody::Sun).0 - moved;
        assert!(before.distance(after) < 1e-2, "{before} then {after}");
    }

    #[test]
    fn neither_fog_hides_the_sun_or_the_moon() {
        // specification/FLUIDS.md and specification/WORLD.md: the view under
        // water and the distance fog do not hide them.
        let mut app = app_at(NOON, Vec3::ZERO);
        for body in [SkyBody::Sun, SkyBody::Moon] {
            assert!(!drawn(&mut app, body).2.fog_enabled, "{body:?}");
        }
    }

    #[test]
    fn the_sun_and_the_moon_cast_no_shadow() {
        let mut app = app_at(NOON, Vec3::ZERO);
        let mut casters = app
            .world_mut()
            .query_filtered::<(), (With<SkyBody>, With<NotShadowCaster>)>();
        assert_eq!(casters.iter(app.world()).count(), 2);
    }

    #[test]
    fn the_sun_and_the_moon_lie_behind_the_clouds_and_inside_the_sky() {
        // The farthest a cloud can be from a player standing on the lowest
        // level: its reach across and the top of the layer up.
        let top = (CLOUD_BOTTOM + CLOUD_HEIGHT) as f32 - LOWEST_LEVEL;
        let farthest_cloud = (CLOUD_REACH * CLOUD_REACH + top * top).sqrt();
        assert!(SKY_BODY_DISTANCE > farthest_cloud);
        assert!(SKY_BODY_DISTANCE + SkyBody::Sun.side() < SKY_RADIUS);
    }

    #[test]
    fn the_sun_rises_and_sets_at_the_horizon() {
        // It is up at sunrise and sunset, half over the horizon, and gone a
        // little after sunset (game-mechanics/LIGHT.md, Sunlight and shadows:
        // the sun stands on the horizon at the first tick of the day and at
        // sunset).
        assert!(SkyBody::Sun.is_up(0));
        assert!(SkyBody::Sun.is_up(12_000));
        assert!(!SkyBody::Sun.is_up(13_000));
    }
}

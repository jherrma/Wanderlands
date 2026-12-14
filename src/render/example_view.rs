//! The view of the example world behind the main menu: a camera that drifts
//! slowly around it, and its light and sky at the time of day of the
//! player's clock (`specification/MENUS.md`, The main menu).
//!
//! The camera circles inside the example's land and looks down at its
//! middle, so every line of sight ends on the ground. A haze in the colour
//! of the sky hides the ground beyond [`HAZE_END`], so the land needs to
//! reach only that far from the camera for its end never to be seen; past
//! the land a plain far ground goes on under the haze, so that no line of
//! sight ever leaves the ground. What was once seen there, the side of the
//! last chunk and the empty sky behind it, is out of sight.

use std::f32::consts::TAU;
use std::marker::PhantomData;

use bevy::prelude::*;

use crate::app_state::AppState;
use crate::day_night::{DayPart, MenuTimeOfDay, TimeOfDay};

use super::flat_world::DrawnWorld;

/// How long the camera takes to go once around the example world.
/// Placeholder: the spec says only that it moves slowly.
const ORBIT_SECONDS: f32 = 240.0;
/// How far the camera stays from the middle of the example, in blocks, and
/// how high above its highest block.
pub const ORBIT_RADIUS: f32 = 36.0;
const ORBIT_HEIGHT: f32 = 14.0;
/// The haze: the ground is clear up to `HAZE_START` blocks from the camera
/// and has wholly taken the colour of the sky at `HAZE_END`. Placeholder
/// art: no spec sets them. The middle of the picture, 55 to 60 blocks from
/// the camera, stays clear.
pub const HAZE_START: f32 = 64.0;
pub const HAZE_END: f32 = 112.0;
/// The width of the far ground under the haze, in blocks: wider than any
/// line of sight reaches before the camera stops drawing.
const FAR_GROUND_WIDTH: f32 = 4096.0;
/// The colour of the far ground, which only ever shows through the haze.
const FAR_GROUND: Color = Color::srgb(0.3, 0.5, 0.25);

/// The camera that drifts around the example world.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct ExampleCamera {
    /// Where the camera is on its circle, in radians.
    pub angle: f32,
}

/// The sun over the example world.
#[derive(Component)]
struct ExampleSun;

/// The plain ground that goes on past the example's land, under the haze.
#[derive(Component)]
pub struct FarGround;

/// Shows the example world `W` while the main menu is open: the drifting
/// camera, the sun and the sky. The world area adds it for its example world.
pub struct ExampleViewPlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for ExampleViewPlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: DrawnWorld> Plugin for ExampleViewPlugin<W> {
    fn build(&self, app: &mut App) {
        app.init_resource::<MenuTimeOfDay>()
            .add_systems(OnEnter(AppState::MainMenu), spawn_view::<W>)
            .add_systems(
                Update,
                (drift_camera::<W>, show_time_of_day).run_if(in_state(AppState::MainMenu)),
            );
    }
}

/// The point the camera circles and looks at, and the circle's radius.
fn orbit<W: DrawnWorld>(world: &W) -> (Vec3, f32) {
    let width = world.width() as f32;
    let middle = Vec3::new(width / 2.0, world.highest_level() as f32 - 6.0, width / 2.0);
    (middle, ORBIT_RADIUS)
}

/// The haze of the example view in the colour `sky`.
fn haze(sky: Color) -> DistanceFog {
    DistanceFog {
        color: sky,
        falloff: FogFalloff::Linear {
            start: HAZE_START,
            end: HAZE_END,
        },
        ..default()
    }
}

/// Where the camera stands at an angle of its circle, looking at the middle.
pub fn camera_at<W: DrawnWorld>(world: &W, angle: f32) -> Transform {
    let (middle, radius) = orbit(world);
    let eye = Vec3::new(
        middle.x + radius * ops::cos(angle),
        world.highest_level() as f32 + ORBIT_HEIGHT,
        middle.z + radius * ops::sin(angle),
    );
    Transform::from_translation(eye).looking_at(middle, Vec3::Y)
}

fn spawn_view<W: DrawnWorld>(
    mut commands: Commands,
    world: Res<W>,
    time_of_day: Res<MenuTimeOfDay>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let look = Look::at(time_of_day.0);
    // The far ground lies level with the lowest blocks of the land, under
    // all of it, and shows only past its end, where the haze covers it.
    if let (Some(mut meshes), Some(mut materials)) = (meshes, materials) {
        let (middle, _) = orbit(&*world);
        commands.spawn((
            FarGround,
            DespawnOnExit(AppState::MainMenu),
            Mesh3d(
                meshes.add(
                    Plane3d::default()
                        .mesh()
                        .size(FAR_GROUND_WIDTH, FAR_GROUND_WIDTH),
                ),
            ),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: FAR_GROUND,
                unlit: true,
                ..default()
            })),
            Transform::from_xyz(middle.x, world.lowest_level() as f32, middle.z),
        ));
    }
    let camera = ExampleCamera { angle: 0.0 };
    commands.spawn((
        DespawnOnExit(AppState::MainMenu),
        Camera3d::default(),
        Camera {
            clear_color: ClearColorConfig::Custom(look.sky),
            ..default()
        },
        AmbientLight {
            color: look.sky,
            brightness: look.ambient,
            ..default()
        },
        haze(look.sky),
        camera,
        camera_at(&*world, camera.angle),
    ));
    commands.spawn((
        DespawnOnExit(AppState::MainMenu),
        ExampleSun,
        DirectionalLight {
            shadow_maps_enabled: false,
            color: look.sun,
            illuminance: look.sunlight,
            ..default()
        },
        sun_transform(look.sun_height),
    ));
}

/// Moves the camera on along its circle by the time that passed.
fn drift_camera<W: DrawnWorld>(
    time: Res<Time>,
    world: Res<W>,
    mut cameras: Query<(&mut ExampleCamera, &mut Transform)>,
) {
    for (mut camera, mut transform) in &mut cameras {
        camera.angle = (camera.angle + time.delta_secs() * TAU / ORBIT_SECONDS) % TAU;
        *transform = camera_at(&*world, camera.angle);
    }
}

/// Keeps the sky and the light at the time of day of the player's clock.
fn show_time_of_day(
    time_of_day: Res<MenuTimeOfDay>,
    mut cameras: Query<(&mut Camera, &mut AmbientLight, &mut DistanceFog), With<ExampleCamera>>,
    mut suns: Query<(&mut DirectionalLight, &mut Transform), With<ExampleSun>>,
) {
    if !time_of_day.is_changed() {
        return;
    }
    let look = Look::at(time_of_day.0);
    for (mut camera, mut ambient, mut fog) in &mut cameras {
        fog.color = look.sky;
        camera.clear_color = ClearColorConfig::Custom(look.sky);
        ambient.color = look.sky;
        ambient.brightness = look.ambient;
    }
    for (mut light, mut transform) in &mut suns {
        light.color = look.sun;
        light.illuminance = look.sunlight;
        *transform = sun_transform(look.sun_height);
    }
}

/// The sun shining down from `height` (0 at the horizon, 1 straight above).
fn sun_transform(height: f32) -> Transform {
    let height = height.clamp(0.15, 1.0);
    Transform::default().looking_to(Vec3::new(-0.6, -height, 0.35), Vec3::Y)
}

/// The sky and the light at one time of day. Placeholder art: no spec or
/// asset sets these colours; they are our own.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    sky: Color,
    sun: Color,
    /// Sunlight in lux.
    sunlight: f32,
    ambient: f32,
    /// How high the sun stands, 0 at the horizon, 1 straight above.
    sun_height: f32,
}

impl Look {
    fn of(part: DayPart) -> Self {
        match part {
            DayPart::Dawn => Look {
                sky: Color::srgb(0.93, 0.66, 0.55),
                sun: Color::srgb(1.0, 0.78, 0.6),
                sunlight: 3_000.0,
                ambient: 250.0,
                sun_height: 0.2,
            },
            DayPart::Noon => Look {
                sky: Color::srgb(0.53, 0.74, 0.96),
                sun: Color::srgb(1.0, 0.98, 0.94),
                sunlight: 10_000.0,
                ambient: 400.0,
                sun_height: 1.0,
            },
            DayPart::Dusk => Look {
                sky: Color::srgb(0.85, 0.48, 0.38),
                sun: Color::srgb(1.0, 0.66, 0.45),
                sunlight: 2_500.0,
                ambient: 220.0,
                sun_height: 0.2,
            },
            DayPart::Night => Look {
                sky: Color::srgb(0.04, 0.06, 0.14),
                sun: Color::srgb(0.6, 0.7, 1.0),
                sunlight: 250.0,
                ambient: 120.0,
                sun_height: 0.6,
            },
        }
    }

    /// The look at a time of day, blended between its two times of day.
    fn at(time: TimeOfDay) -> Self {
        let (from, to, t) = (Look::of(time.from), Look::of(time.to), time.progress);
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Look {
            sky: from.sky.mix(&to.sky, t),
            sun: from.sun.mix(&to.sun, t),
            sunlight: mix(from.sunlight, to.sunlight),
            ambient: mix(from.ambient, to.ambient),
            sun_height: mix(from.sun_height, to.sun_height),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;

    /// A drawn world of one stone block in a square of 32 by 32.
    #[derive(Resource)]
    struct Square;

    impl DrawnWorld for Square {
        fn is_solid(&self, pos: IVec3) -> bool {
            pos == IVec3::ZERO
        }

        fn width(&self) -> i32 {
            32
        }

        fn highest_level(&self) -> i32 {
            0
        }

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            self.is_solid(pos).then_some("wanderlands:stone")
        }
    }

    /// How much game time each update of a test app lets pass, so that no test
    /// depends on how long it takes to run. It stays below the most game time
    /// one update may let pass (a quarter of a second, `Time<Virtual>`'s
    /// default), so all of it passes.
    const UPDATE_STEP: Duration = Duration::from_millis(100);

    fn view_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(UPDATE_STEP))
            .init_state::<AppState>()
            .insert_resource(Square)
            .add_plugins(ExampleViewPlugin::<Square>::default());
        app.update();
        app
    }

    fn camera(app: &mut App) -> Option<Transform> {
        let mut cameras = app
            .world_mut()
            .query_filtered::<&Transform, With<ExampleCamera>>();
        cameras.iter(app.world()).next().copied()
    }

    fn angle(app: &mut App) -> f32 {
        let mut cameras = app.world_mut().query::<&ExampleCamera>();
        cameras.iter(app.world()).next().map_or(0.0, |c| c.angle)
    }

    #[test]
    fn the_camera_drifts_around_the_example_world() {
        let mut app = view_app();
        let first = camera(&mut app).unwrap_or_default();
        let first_angle = angle(&mut app);
        let updates: u32 = 10;
        for _ in 0..updates {
            app.update();
        }
        let later = camera(&mut app).unwrap_or_default();
        // It goes once around in ORBIT_SECONDS of game time, which each update
        // lets pass by a fixed step: a game time that follows the real clock
        // covers almost nothing.
        let expected = UPDATE_STEP.as_secs_f32() * updates as f32 * TAU / ORBIT_SECONDS;
        let went = angle(&mut app) - first_angle;
        assert!(
            (went - expected).abs() < 1e-4,
            "the camera went {went} radians in {updates} updates, expected {expected}"
        );
        assert!(camera(&mut app).is_some(), "the main menu shows a camera");
        assert_ne!(first.translation, later.translation, "the camera moves");
        let (middle, _) = orbit(&Square);
        let flat = |at: Vec3| Vec2::new(at.x - middle.x, at.z - middle.z).length();
        assert!(
            (flat(first.translation) - flat(later.translation)).abs() < 0.01,
            "it keeps its distance from the middle of the example"
        );
        let looks_at_middle = later
            .forward()
            .dot((middle - later.translation).normalize());
        assert!(looks_at_middle > 0.999, "it keeps looking at the example");
    }

    #[test]
    fn the_camera_drifts_slowly() {
        let mut app = view_app();
        let first = camera(&mut app).unwrap_or_default().translation;
        app.update();
        assert!(camera(&mut app).is_some(), "the main menu shows a camera");
        let later = camera(&mut app).unwrap_or_default().translation;
        // No spec sets the speed; "slowly" is taken as less than a block a second.
        let per_second = first.distance(later) / UPDATE_STEP.as_secs_f32();
        assert!(per_second < 1.0, "moved {per_second} blocks per second");
    }

    #[test]
    fn leaving_the_main_menu_removes_the_example_view() {
        let mut app = view_app();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        assert!(camera(&mut app).is_none());
    }

    #[test]
    fn noon_is_brighter_than_dawn_and_dusk_and_they_are_brighter_than_night() {
        let light = |part| Look::of(part).sunlight;
        assert!(light(DayPart::Noon) > light(DayPart::Dawn));
        assert!(light(DayPart::Noon) > light(DayPart::Dusk));
        assert!(light(DayPart::Dawn) > light(DayPart::Night));
        assert!(light(DayPart::Dusk) > light(DayPart::Night));
    }

    #[test]
    fn the_haze_has_the_colour_of_the_sky_at_every_time_of_day() {
        // Where the haze is whole the ground cannot be told from the sky.
        let mut app = view_app();
        let colours = |app: &mut App| {
            let mut cameras = app
                .world_mut()
                .query_filtered::<(&Camera, &DistanceFog), With<ExampleCamera>>();
            cameras
                .iter(app.world())
                .next()
                .map(|(camera, fog)| (camera.clear_color, fog.color))
        };
        for minutes in [12 * 60, 23 * 60] {
            app.world_mut()
                .insert_resource(MenuTimeOfDay(TimeOfDay::at_clock(minutes)));
            app.update();
            let found = colours(&mut app);
            assert!(found.is_some(), "the camera has a haze");
            if let Some((sky, haze)) = found {
                assert!(
                    matches!(sky, ClearColorConfig::Custom(sky) if sky == haze),
                    "the haze {haze:?} is not the sky {sky:?} at minute {minutes}"
                );
            }
        }
    }

    #[test]
    fn the_haze_ends_further_away_than_it_starts() {
        let mut app = view_app();
        let mut cameras = app
            .world_mut()
            .query_filtered::<&DistanceFog, With<ExampleCamera>>();
        let falloff = cameras
            .iter(app.world())
            .next()
            .map(|fog| fog.falloff.clone());
        assert!(
            matches!(falloff, Some(FogFalloff::Linear { start, end }) if 0.0 < start && start < end),
            "{falloff:?}"
        );
    }

    #[test]
    fn the_sky_follows_the_time_of_day() {
        let mut app = view_app();
        let sky = |app: &mut App| {
            let mut cameras = app
                .world_mut()
                .query_filtered::<&Camera, With<ExampleCamera>>();
            cameras
                .iter(app.world())
                .next()
                .and_then(|c| match c.clear_color {
                    ClearColorConfig::Custom(colour) => Some(colour),
                    _ => None,
                })
        };
        let before = sky(&mut app);
        app.world_mut()
            .insert_resource(MenuTimeOfDay(TimeOfDay::at_clock(23 * 60)));
        app.update();
        let night = sky(&mut app);
        assert!(before.is_some(), "the camera shows a sky");
        assert_ne!(before, night, "the sky changes from noon to night");
        assert_eq!(night, Some(Look::of(DayPart::Night).sky));
    }
}

//! The view under water (`specification/FLUIDS.md`, The player and water;
//! `game-mechanics/FLUIDS.md`, View under water): while the eye of the
//! camera of play is under water, the player sees the water around them from
//! inside. The layers inside the water are hidden, the surface is seen from
//! below, and a dark blue fog closes in. The fog is thick the moment the eye
//! goes under and clears over the ticks that follow; it is counted in game
//! ticks, so a pause holds it.
//!
//! The eye is the camera's place, not the player's feet: feet in water with
//! the eye above it keep the open view.

use bevy::prelude::*;

use super::flat_world::{DrawnWorld, eye_in_water};
use super::view_fog::EdgeFog;

/// The colour of the fog under water: a dark blue
/// (`game-mechanics/FLUIDS.md`, View under water). Every biome has this
/// one until biomes give their own (issue #586).
pub const WATER_FOG: Color = Color::srgb_u8(0x05, 0x05, 0x33);

/// How far the eye sees the moment it goes under water: the fog is whole
/// this many blocks away (`game-mechanics/FLUIDS.md`, View under water).
pub const THICK_FOG_END: f32 = 6.0;

/// How far the eye sees once the fog under water has cleared: the fog is
/// whole this many blocks away (`game-mechanics/FLUIDS.md`, View under
/// water).
pub const CLEAR_FOG_END: f32 = 48.0;

/// The tick after going under at which the fog has made
/// [`PART_CLEARED_SHARE`] of its way from thick to clear: 5 seconds
/// (`game-mechanics/FLUIDS.md`, View under water).
pub const PART_CLEARED_TICK: u32 = 100;

/// The share of its way from thick to clear the fog has made at
/// [`PART_CLEARED_TICK`] (`game-mechanics/FLUIDS.md`, View under water).
pub const PART_CLEARED_SHARE: f32 = 0.6;

/// The tick after going under from which the fog stays clear: 30 seconds
/// (`game-mechanics/FLUIDS.md`, View under water).
pub const CLEARED_TICK: u32 = 600;

/// Whether the eye of a camera of play is under water, and for how many
/// game ticks it has been under since it last went under.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Immersion {
    under: bool,
    ticks: u32,
}

impl Immersion {
    /// The game ticks the eye has been under water since it went under, or
    /// `None` while it is above the water.
    pub fn ticks_under(&self) -> Option<u32> {
        self.under.then_some(self.ticks)
    }
}

/// A mesh of the surface of water seen from above, whose opacity shows the
/// depth of the water under it (issue #670): hidden while the eye is under
/// water, which sees the surface from below.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct WaterLayer;

/// How far the fog under water has cleared after `ticks` game ticks under
/// water: 0 when it is as thick as it gets, 1 when it is clear. It clears
/// evenly to [`PART_CLEARED_SHARE`] at [`PART_CLEARED_TICK`], then evenly
/// on to clear at [`CLEARED_TICK`].
pub fn cleared(ticks: u32) -> f32 {
    if ticks >= CLEARED_TICK {
        1.0
    } else if ticks <= PART_CLEARED_TICK {
        PART_CLEARED_SHARE * ticks as f32 / PART_CLEARED_TICK as f32
    } else {
        let later = (ticks - PART_CLEARED_TICK) as f32 / (CLEARED_TICK - PART_CLEARED_TICK) as f32;
        PART_CLEARED_SHARE + (1.0 - PART_CLEARED_SHARE) * later
    }
}

/// How far away the fog under water is whole after `ticks` game ticks
/// under water, in blocks.
pub fn water_fog_end(ticks: u32) -> f32 {
    THICK_FOG_END + (CLEAR_FOG_END - THICK_FOG_END) * cleared(ticks)
}

/// Looks, each frame, whether the eye of each camera of play is under water
/// in the world `W`. An eye that is above the water starts its count again,
/// so the fog is thick again after every dive.
pub(super) fn follow_the_eye<W: DrawnWorld>(
    shown: Option<Res<W>>,
    mut cameras: Query<(&Transform, &mut Immersion), With<EdgeFog>>,
) {
    for (transform, mut immersion) in &mut cameras {
        let under = shown
            .as_deref()
            .is_some_and(|shown| eye_in_water(shown, transform.translation));
        let next = Immersion {
            under,
            ticks: if under { immersion.ticks } else { 0 },
        };
        immersion.set_if_neq(next);
    }
}

/// Counts one game tick for every eye under water.
pub(super) fn count_ticks_under(mut cameras: Query<&mut Immersion, With<EdgeFog>>) {
    for mut immersion in &mut cameras {
        if immersion.under {
            immersion.ticks = immersion.ticks.saturating_add(1);
        }
    }
}

/// Hides the layers inside water while the eye of the camera of play is
/// under water, and shows them again when it comes out.
pub(super) fn hide_layers_under_water(
    cameras: Query<&Immersion, With<EdgeFog>>,
    mut layers: Query<&mut Visibility, With<WaterLayer>>,
) {
    let under = cameras.iter().any(|immersion| immersion.under);
    let wanted = if under {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    for mut visibility in &mut layers {
        visibility.set_if_neq(wanted);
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
    use crate::app_state::AppState;
    use crate::assets::lookup::AssetLookup;
    use crate::blocks::breaking::WATER_ID;
    use crate::render::flat_world::{ChunkDrawBudget, FlatWorldPlugin};
    use crate::render::view_fog::edge_fog;

    /// The level of the surface of the test pool: water fills levels 1 to
    /// 4, so its surface is at the top of level 4.
    const SURFACE: f32 = 5.0;

    /// The side of the test pool, in blocks: nine chunks, so that the edge
    /// of the shown land lies beyond the clear fog under water from its
    /// middle.
    const POOL_SIDE: i32 = 9 * 16;

    /// A pool of still water four blocks deep over a floor of dirt.
    #[derive(Resource, Default)]
    struct Pool;

    impl DrawnWorld for Pool {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn width(&self) -> i32 {
            POOL_SIDE
        }

        fn highest_level(&self) -> i32 {
            6
        }

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            let inside = (0..POOL_SIDE).contains(&pos.x) && (0..POOL_SIDE).contains(&pos.z);
            match pos.y {
                0 if inside => Some("wanderlands:dirt"),
                1..=4 if inside => Some(WATER_ID),
                _ => None,
            }
        }

        fn see_through(&self, pos: IVec3) -> bool {
            self.block_id(pos) == Some(WATER_ID)
        }

        fn fluid_level(&self, pos: IVec3) -> Option<u8> {
            (self.block_id(pos) == Some(WATER_ID)).then_some(0)
        }
    }

    /// The colour of the sky of the test camera.
    const SKY: Color = Color::srgb(0.5, 0.7, 0.9);

    /// An app in play that draws the pool, with its camera of play at `eye`.
    fn pool_app(eye: Vec3) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default()))
            // No game time passes by itself: each test lets the ticks pass
            // that it counts.
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<crate::render::block_light::BlockMaterial>()
            .init_asset::<crate::render::flat_world::OutOfDepthMaterial>()
            .init_asset::<Image>()
            .init_resource::<AssetLookup>()
            .init_state::<AppState>()
            .insert_resource(ChunkDrawBudget {
                chunks: 1000,
                time: Duration::MAX,
            })
            .init_resource::<Pool>()
            .add_plugins(FlatWorldPlugin::<Pool>::shown_in(AppState::InGame));
        app.world_mut().spawn((
            Camera3d::default(),
            edge_fog(SKY),
            Transform::from_translation(eye),
        ));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.update();
        app
    }

    /// Moves the camera of play to `eye` and lets one frame pass.
    fn move_eye(app: &mut App, eye: Vec3) {
        let mut cameras = app
            .world_mut()
            .query_filtered::<&mut Transform, With<EdgeFog>>();
        for mut transform in cameras.iter_mut(app.world_mut()) {
            transform.translation = eye;
        }
        app.update();
    }

    /// Lets `ticks` game ticks pass, without a frame.
    fn run_ticks(app: &mut App, ticks: u32) {
        for _ in 0..ticks {
            app.world_mut().run_schedule(FixedUpdate);
        }
    }

    /// The colour of the camera's fog and how far away it is whole.
    #[expect(
        clippy::panic,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn fog(app: &mut App) -> (Color, f32) {
        let mut fogs = app
            .world_mut()
            .query_filtered::<&DistanceFog, With<EdgeFog>>();
        let Some(fog) = fogs.iter(app.world()).next() else {
            panic!("a camera of play");
        };
        let end = match fog.falloff {
            FogFalloff::Linear { end, .. } => end,
            _ => f32::NAN,
        };
        (fog.color, end)
    }

    /// The visibility of every mesh of the layers inside the water.
    fn layers(app: &mut App) -> Vec<Visibility> {
        let mut layers = app
            .world_mut()
            .query_filtered::<&Visibility, With<WaterLayer>>();
        layers.iter(app.world()).copied().collect()
    }

    /// The middle of the pool, in x and z.
    const MIDDLE: f32 = POOL_SIDE as f32 / 2.0 + 0.5;
    const UNDER: Vec3 = Vec3::new(MIDDLE, 2.5, MIDDLE);
    const ABOVE: Vec3 = Vec3::new(MIDDLE, SURFACE + 1.62, MIDDLE);

    #[test]
    fn under_water_the_layers_inside_the_water_are_hidden() {
        // Issue #584: an eye under water sees the water around it from
        // inside, not the layers between the water blocks.
        let mut app = pool_app(ABOVE);
        let above = layers(&mut app);
        assert!(!above.is_empty(), "the pool has layers inside its water");
        assert!(
            above.iter().all(|v| *v != Visibility::Hidden),
            "from above the water its layers show: {above:?}"
        );
        move_eye(&mut app, UNDER);
        let under = layers(&mut app);
        assert!(
            under.iter().all(|v| *v == Visibility::Hidden),
            "under water: {under:?}"
        );
        move_eye(&mut app, ABOVE);
        let again = layers(&mut app);
        assert!(
            again.iter().all(|v| *v != Visibility::Hidden),
            "above the water again: {again:?}"
        );
    }

    #[test]
    fn under_water_the_fog_is_the_dark_blue_of_water_and_thick() {
        let mut app = pool_app(ABOVE);
        let (colour, open_end) = fog(&mut app);
        assert_eq!(colour, SKY, "above the water the fog is the sky's");
        move_eye(&mut app, UNDER);
        let (colour, end) = fog(&mut app);
        assert_eq!(colour, WATER_FOG, "under water");
        assert!(
            end < open_end,
            "under water the view is shorter: {end} against {open_end}"
        );
        assert!(
            (end - THICK_FOG_END).abs() < 1e-3,
            "right after going under the fog is as thick as it gets: {end}"
        );
    }

    #[test]
    fn the_fog_under_water_clears_with_the_ticks_and_stays_clear() {
        // game-mechanics/FLUIDS.md, View under water: it clears with time,
        // not with depth, and is counted in game ticks.
        let mut app = pool_app(UNDER);
        let mut last = fog(&mut app).1;
        for _ in 0..(CLEARED_TICK / 50) {
            run_ticks(&mut app, 50);
            app.update();
            let end = fog(&mut app).1;
            assert!(
                end > last,
                "the fog clears with every tick: {last} then {end}"
            );
            last = end;
        }
        assert!(
            (last - CLEAR_FOG_END).abs() < 1e-3,
            "clear after the clearing time: {last}"
        );
        run_ticks(&mut app, CLEARED_TICK);
        app.update();
        assert_eq!(fog(&mut app).1, last, "and it stays clear");
    }

    #[test]
    fn each_new_dive_starts_with_the_thick_fog() {
        let mut app = pool_app(UNDER);
        run_ticks(&mut app, CLEARED_TICK);
        app.update();
        move_eye(&mut app, ABOVE);
        assert_eq!(fog(&mut app).0, SKY, "the open view at once out of water");
        move_eye(&mut app, UNDER);
        let end = fog(&mut app).1;
        assert!(
            (end - THICK_FOG_END).abs() < 1e-3,
            "thick again after the new dive: {end}"
        );
    }

    #[test]
    fn frames_without_ticks_do_not_clear_the_fog() {
        // A paused game runs frames but no ticks: the fog holds.
        let mut app = pool_app(UNDER);
        for _ in 0..20 {
            app.update();
        }
        let end = fog(&mut app).1;
        assert!((end - THICK_FOG_END).abs() < 1e-3, "{end}");
    }

    #[test]
    fn the_fog_has_cleared_its_share_at_the_part_way_tick() {
        // game-mechanics/FLUIDS.md, View under water: about three fifths
        // clear after 5 seconds, wholly clear after 30.
        assert_eq!(cleared(0), 0.0, "thick at first");
        assert!((cleared(PART_CLEARED_TICK) - PART_CLEARED_SHARE).abs() < 1e-6);
        assert!(cleared(CLEARED_TICK - 1) < 1.0, "not clear before its tick");
        assert_eq!(cleared(CLEARED_TICK), 1.0);
        assert_eq!(cleared(u32::MAX), 1.0);
        let mut last = cleared(0);
        for ticks in 1..=CLEARED_TICK {
            let now = cleared(ticks);
            assert!(now > last, "it clears with every tick, at {ticks}");
            last = now;
        }
    }

    #[test]
    fn the_eye_is_under_water_below_the_surface_only() {
        assert!(eye_in_water(&Pool, UNDER));
        assert!(eye_in_water(
            &Pool,
            Vec3::new(MIDDLE, SURFACE - 0.01, MIDDLE)
        ));
        assert!(
            !eye_in_water(&Pool, Vec3::new(MIDDLE, SURFACE + 0.01, MIDDLE)),
            "just above the surface"
        );
        assert!(!eye_in_water(&Pool, ABOVE), "standing at the surface");
        assert!(
            !eye_in_water(&Pool, Vec3::new(-0.5, 2.5, MIDDLE)),
            "beside the pool"
        );
        assert!(!eye_in_water(&Pool, Vec3::NAN), "no place");
    }
}

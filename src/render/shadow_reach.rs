//! Which blocks draw into the shadow maps (issue #669). The view is split
//! into bands, each with a shadow map of its own (`super::graphics`). The
//! engine draws into each band every block between the band and the sun,
//! however far away, so with the sun low over the land each band drew
//! nearly every chunk on the side of the sun again, every frame. Here a
//! band keeps only the blocks that stand in it or at most
//! [`SUNWARD_REACH`] blocks beyond it towards the sun: what lies farther
//! towards the sun casts no shadow into that band.

use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::CascadesVisibleEntities;
use bevy::light::Cascades;
use bevy::light::cascade::Cascade;
use bevy::prelude::*;

use super::sun::WorldLight;

/// How far beyond a band, towards the sun, blocks still cast their shadow
/// into it, in blocks. Placeholder: no spec sets it (issue #726); with the
/// sun high it keeps everything that can shade the land near the player,
/// and with the sun low it leaves out the far land on the side of the sun,
/// whose long shadows would be all a band draws.
pub const SUNWARD_REACH: f32 = 32.0;

/// Whether a mesh with the bounds `aabb`, placed by `transform`, can cast a
/// shadow into the band `cascade`: no part of it stands more than `reach`
/// blocks beyond the band towards the light.
pub fn casts_into(cascade: &Cascade, aabb: &Aabb, transform: &GlobalTransform, reach: f32) -> bool {
    // The band looks along its -z, away from the light, and its near plane,
    // the side towards the light, is at z = 0 of its own space.
    let band_from_world = cascade.world_from_cascade.inverse();
    let towards_light = band_from_world.row(2).truncate();
    let affine = transform.affine();
    let centre = band_from_world.transform_point3(affine.transform_point3(aabb.center.into()));
    let half = Vec3::from(aabb.half_extents);
    let depth = (0..3)
        .map(|axis| towards_light.dot(affine.matrix3.col(axis).into()).abs() * half[axis])
        .sum::<f32>();
    centre.z - depth <= reach
}

/// Leaves far blocks out of the shadow maps of the light of the world.
pub struct ShadowReachPlugin;

impl Plugin for ShadowReachPlugin {
    fn build(&self, app: &mut App) {
        // After the engine has found what each band of the light draws.
        app.add_systems(
            PostUpdate,
            keep_shadows_near_their_band
                .after(bevy::light::SimulationLightSystems::CheckLightVisibility),
        );
    }
}

/// Leaves out of each band of the light of the world the blocks that stand
/// farther than [`SUNWARD_REACH`] beyond it towards the sun.
fn keep_shadows_near_their_band(
    mut lights: Query<(&Cascades, &mut CascadesVisibleEntities), With<WorldLight>>,
    casters: Query<(&Aabb, &GlobalTransform)>,
) {
    for (cascades, mut visible) in &mut lights {
        for (view, bands) in &cascades.cascades {
            let Some(lists) = visible.entities.get_mut(view) else {
                continue;
            };
            for (band, list) in bands.iter().zip(lists.iter_mut()) {
                list.entities.retain(|&entity| {
                    casters.get(entity).ok().is_none_or(|(aabb, transform)| {
                        casts_into(band, aabb, transform, SUNWARD_REACH)
                    })
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::graphics::light_shadows;
    use crate::render::sun::sky_light;
    use crate::settings::Quality;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// A band of a light that shines straight down, whose side towards the
    /// light is at the height `top`.
    fn band_under_a_high_sun(top: f32) -> Cascade {
        Cascade {
            world_from_cascade: Transform::from_xyz(0.0, top, 0.0)
                .looking_to(Vec3::NEG_Y, Vec3::Z)
                .to_matrix(),
            clip_from_cascade: Mat4::IDENTITY,
            clip_from_world: Mat4::IDENTITY,
            texel_size: 1.0,
        }
    }

    /// The bounds of one block whose lowest corner is `corner`.
    fn block(corner: Vec3) -> Aabb {
        Aabb::from_min_max(corner, corner + Vec3::ONE)
    }

    #[test]
    fn a_block_in_the_band_casts_into_it() {
        let band = band_under_a_high_sun(10.0);
        let here = block(Vec3::new(3.0, 2.0, -4.0));
        assert!(casts_into(
            &band,
            &here,
            &GlobalTransform::IDENTITY,
            SUNWARD_REACH
        ));
    }

    #[test]
    fn a_block_beyond_the_band_but_within_reach_casts_into_it() {
        let band = band_under_a_high_sun(10.0);
        let above = block(Vec3::new(0.0, 10.0 + SUNWARD_REACH - 2.0, 0.0));
        assert!(casts_into(
            &band,
            &above,
            &GlobalTransform::IDENTITY,
            SUNWARD_REACH
        ));
    }

    #[test]
    fn a_block_farther_towards_the_sun_than_the_reach_casts_nothing_into_the_band() {
        let band = band_under_a_high_sun(10.0);
        let far = block(Vec3::new(0.0, 10.0 + SUNWARD_REACH + 5.0, 0.0));
        assert!(!casts_into(
            &band,
            &far,
            &GlobalTransform::IDENTITY,
            SUNWARD_REACH
        ));
    }

    #[test]
    fn a_mesh_that_stretches_into_the_reach_casts_into_the_band() {
        let band = band_under_a_high_sun(10.0);
        let tall = Aabb::from_min_max(Vec3::new(0.0, 12.0, 0.0), Vec3::new(1.0, 200.0, 1.0));
        assert!(casts_into(
            &band,
            &tall,
            &GlobalTransform::IDENTITY,
            SUNWARD_REACH
        ));
    }

    #[test]
    fn where_a_mesh_is_placed_counts() {
        let band = band_under_a_high_sun(10.0);
        let raised = GlobalTransform::from_translation(Vec3::Y * (10.0 + SUNWARD_REACH + 5.0));
        assert!(!casts_into(
            &band,
            &block(Vec3::ZERO),
            &raised,
            SUNWARD_REACH
        ));
    }

    /// A world with the engine's light and view systems, a camera at the
    /// origin looking west, the light of the world shining from the sun low
    /// in the east with shadows on at `quality`, and a block at each of
    /// `blocks`.
    fn lit_world(quality: Quality, blocks: &[Vec3]) -> (App, Vec<Entity>) {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            bevy::transform::TransformPlugin,
            bevy::mesh::MeshPlugin,
            bevy::window::WindowPlugin {
                primary_window: None,
                ..default()
            },
            bevy::image::ImagePlugin::default(),
            bevy::camera::CameraPlugin,
            bevy::gizmos::GizmoPlugin,
            bevy::light::LightPlugin,
            ShadowReachPlugin,
        ));
        app.world_mut().spawn((
            Camera3d::default(),
            Transform::default().looking_to(Vec3::NEG_X, Vec3::Y),
        ));
        // Early in the morning, the sun is low in the east.
        let (towards, strength) = sky_light(500);
        let (on, cascades, _) = light_shadows(quality);
        app.world_mut().spawn((
            WorldLight,
            DirectionalLight {
                illuminance: strength,
                shadow_maps_enabled: on,
                ..default()
            },
            cascades,
            Transform::default().looking_to(-towards, Vec3::Y),
        ));
        let mesh = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(Cuboid::new(1.0, 1.0, 1.0));
        let blocks = blocks
            .iter()
            .map(|&at| {
                app.world_mut()
                    .spawn((Mesh3d(mesh.clone()), Transform::from_translation(at)))
                    .id()
            })
            .collect();
        app.update();
        app.update();
        (app, blocks)
    }

    /// How many bands of the light of the world draw `block`.
    fn bands_drawing(app: &mut App, block: Entity) -> usize {
        let mut lights = app
            .world_mut()
            .query_filtered::<&CascadesVisibleEntities, With<WorldLight>>();
        lights
            .iter(app.world())
            .flat_map(|visible| visible.entities.values().flatten())
            .filter(|band| band.entities.contains(&block))
            .count()
    }

    #[test]
    fn the_game_leaves_far_land_out_of_its_shadow_maps() {
        let mut app = App::new();
        // The block materials the render plugin adds need the asset store.
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .add_plugins(crate::render::RenderPlugin);
        assert!(app.is_plugin_added::<ShadowReachPlugin>());
    }

    #[test]
    fn a_block_in_view_draws_into_the_shadow_maps() {
        let (mut app, blocks) = lit_world(Quality::High, &[Vec3::new(-8.0, -2.0, 0.0)]);
        assert!(bands_drawing(&mut app, blocks[0]) > 0);
    }

    #[test]
    fn far_land_on_the_side_of_the_sun_draws_into_no_shadow_map() {
        // Behind the camera, on the side of the low sun, far past every band.
        let (towards, _) = sky_light(500);
        let far = Vec3::new(-8.0, -2.0, 0.0) + towards * 300.0;
        let (mut app, blocks) = lit_world(Quality::High, &[far]);
        assert_eq!(bands_drawing(&mut app, blocks[0]), 0, "at {far}");
    }
}

//! Which blocks draw into the shadow maps (issue #669). The view is split
//! into bands, each with a shadow map of its own (`super::graphics`). The
//! engine draws into each band every block between the band and the sun,
//! however far away, so with the sun low over the land each band drew
//! nearly every chunk on the side of the sun again, every frame. Here a
//! band keeps only the blocks that stand in it or at most
//! [`SUNWARD_REACH`] blocks beyond it towards the sun: what lies farther
//! towards the sun casts no shadow into that band. Nor does a band keep
//! blocks whose shadow falls on nothing the player sees, such as most of
//! those behind the player: the bands lie all around the eye
//! (`super::steady_shadows`).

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

/// How far around the land in view blocks are kept, in blocks, so that the
/// blur of a shadow's edge finds them too.
const VIEW_RIM: f32 = 1.0;

/// The bounds of a mesh as a band sees them: across the light, and along it
/// with the side towards the light positive.
struct SeenBounds {
    centre: Vec3,
    half: Vec3,
}

impl SeenBounds {
    /// The bounds `aabb` of a mesh placed by `transform`.
    fn of(aabb: &Aabb, transform: &GlobalTransform, band_from_world: &Mat4) -> Self {
        let band_from_mesh = *band_from_world * transform.to_matrix();
        let half = Vec3::from(aabb.half_extents);
        let along = |axis: Vec4, half: f32| axis.truncate().abs() * half;
        Self {
            centre: band_from_mesh.transform_point3(aabb.center.into()),
            half: along(band_from_mesh.x_axis, half.x)
                + along(band_from_mesh.y_axis, half.y)
                + along(band_from_mesh.z_axis, half.z),
        }
    }
}

/// Whether `mesh` can cast a shadow into the band that sees it so: no part
/// of it stands more than `reach` blocks beyond the band towards the light.
fn in_reach(mesh: &SeenBounds, reach: f32) -> bool {
    // The band looks along its -z, away from the light, and its near plane,
    // the side towards the light, is at z = 0 of its own space.
    mesh.centre.z - mesh.half.z <= reach
}

/// The land in view that a band shades, looked at along the light: a mesh
/// that does not cover any of it shades nothing the player sees.
struct LandInView {
    /// Directions across the light, and from where to where along each of
    /// them the land in view lies.
    spans: Vec<(Vec2, f32, f32)>,
    /// How far along the light the land in view goes.
    deepest: f32,
}

impl LandInView {
    /// The land within `corners`, in the space of the band.
    fn within(corners: &[Vec3]) -> Self {
        // Where two flat outlines do not touch, a line along a side of one
        // of them runs between them. The sides of the land in view run
        // between two of its corners, those of a mesh along the two axes.
        let sides = corners.iter().enumerate().flat_map(|(i, from)| {
            corners[..i]
                .iter()
                .filter_map(move |to| (to - from).xy().perp().try_normalize())
        });
        let spans = [Vec2::X, Vec2::Y]
            .into_iter()
            .chain(sides)
            .map(|across| {
                let (mut from, mut to) = (f32::INFINITY, f32::NEG_INFINITY);
                for corner in corners {
                    let at = across.dot(corner.xy());
                    (from, to) = (from.min(at), to.max(at));
                }
                (across, from - VIEW_RIM, to + VIEW_RIM)
            })
            .collect();
        let deepest = corners
            .iter()
            .map(|corner| corner.z)
            .fold(f32::INFINITY, f32::min);
        Self { spans, deepest }
    }

    /// Whether `mesh` stands before or in the land in view, seen from the
    /// light.
    fn is_shaded_by(&self, mesh: &SeenBounds) -> bool {
        mesh.centre.z + mesh.half.z >= self.deepest - VIEW_RIM
            && self.spans.iter().all(|&(across, from, to)| {
                let at = across.dot(mesh.centre.xy());
                let half = across.abs().dot(mesh.half.xy());
                at + half >= from && at - half <= to
            })
    }
}

/// The corners of what the camera at `eye` sees up to `depth` blocks deep:
/// the eye itself and the four corners of the picture.
fn view_corners(eye: &GlobalTransform, projection: &Projection, depth: f32) -> [Vec3; 5] {
    let far = projection.get_frustum_corners(-depth, -depth);
    let corner = |i: usize| eye.transform_point(far[i].into());
    [
        eye.translation(),
        corner(0),
        corner(1),
        corner(2),
        corner(3),
    ]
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
/// farther than [`SUNWARD_REACH`] beyond the shadows towards the sun, and
/// those whose shadow falls on nothing the player sees.
fn keep_shadows_near_their_band(
    mut lights: Query<(&Cascades, &mut CascadesVisibleEntities), With<WorldLight>>,
    views: Query<(&GlobalTransform, &Projection)>,
    casters: Query<(&Aabb, &GlobalTransform)>,
) {
    for (cascades, mut visible) in &mut lights {
        for (view, bands) in &cascades.cascades {
            let (Some(lists), Ok((eye, projection))) =
                (visible.entities.get_mut(view), views.get(*view))
            else {
                continue;
            };
            // How far a band goes from the eye: half its depth.
            let from_the_eye = |band: &Cascade| 0.5 / band.clip_from_cascade.z_axis.z;
            let widest = bands.last().map_or(0.0, from_the_eye);
            for (band, list) in bands.iter().zip(lists.iter_mut()) {
                let own_reach = from_the_eye(band);
                // The same land casts shadows into every band, or a long
                // shadow would end where a sharper band begins.
                let reach = SUNWARD_REACH + 0.0 * (widest - own_reach);
                let band_from_world = band.world_from_cascade.inverse();
                let land = LandInView::within(
                    &view_corners(eye, projection, own_reach)
                        .map(|corner| band_from_world.transform_point3(corner)),
                );
                list.entities.retain(|&entity| {
                    casters.get(entity).ok().is_none_or(|(aabb, transform)| {
                        let mesh = SeenBounds::of(aabb, transform, &band_from_world);
                        in_reach(&mesh, reach) && land.is_shaded_by(&mesh)
                    })
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::graphics::shadow_look;
    use crate::render::steady_shadows::test_world::app_with_light;
    use crate::render::sun::sky_light;
    use crate::settings::Quality;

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

    /// Whether a mesh with the bounds `aabb` casts into the band `cascade`.
    fn casts_into(cascade: &Cascade, aabb: &Aabb, transform: &GlobalTransform, reach: f32) -> bool {
        let band_from_world = cascade.world_from_cascade.inverse();
        in_reach(&SeenBounds::of(aabb, transform, &band_from_world), reach)
    }

    /// The bounds of one block whose lowest corner is `corner`.
    fn block(corner: Vec3) -> Aabb {
        Aabb::from_min_max(corner, corner + Vec3::ONE)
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

    /// A world lit by the sun low in the east with shadows on at `quality`,
    /// a camera at the origin looking west, and a block at each of `blocks`.
    fn lit_world(quality: Quality, blocks: &[Vec3]) -> (App, Vec<Entity>) {
        // Early in the morning.
        lit_world_at(500, quality, blocks)
    }

    /// [`lit_world`] at the tick of the day `tick`.
    fn lit_world_at(tick: u32, quality: Quality, blocks: &[Vec3]) -> (App, Vec<Entity>) {
        let camera = Transform::default().looking_to(Vec3::NEG_X, Vec3::Y);
        let mut app = app_with_light(camera, tick, quality);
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

    #[test]
    fn land_that_casts_into_the_widest_band_casts_into_every_band() {
        // Towards the low sun, past what the first band alone would keep:
        // its shadow must not end where the first band begins.
        let (towards, _) = sky_light(500);
        let (mut app, blocks) = lit_world(Quality::High, &[towards * 100.0]);
        let bands = shadow_look(Quality::High).map(|look| look.cascades);
        assert_eq!(Some(bands_drawing(&mut app, blocks[0])), bands);
    }

    #[test]
    fn every_block_that_shades_a_place_in_view_draws_into_the_bands_of_that_place() {
        // Low sun behind the player, high sun, and low sun ahead. The camera
        // looks west; 20 degrees off that to any side is in its picture.
        for tick in [500, 6_000, 11_000] {
            let (towards, _) = sky_light(tick);
            let mut places = Vec::new();
            for deep in [1.0, 10.0, 20.0, 40.0, 60.0] {
                for (up, side) in [(0.0, 0.0), (0.35, 0.35), (-0.35, -0.35), (-0.35, 0.35)] {
                    for apart in [1.5, 12.0, 30.0] {
                        places.push((Vec3::new(-1.0, up, side) * deep, apart));
                    }
                }
            }
            let blocks: Vec<Vec3> = places
                .iter()
                .map(|(place, apart)| place + towards * *apart)
                .collect();
            let (mut app, blocks) = lit_world_at(tick, Quality::High, &blocks);
            let reaches = shadow_look(Quality::High)
                .map(|look| look.cascade_config().bounds)
                .unwrap_or_default();
            for ((place, apart), block) in places.iter().zip(blocks) {
                let wanted = reaches.iter().filter(|&&reach| place.length() < reach);
                assert!(
                    bands_drawing(&mut app, block) >= wanted.count(),
                    "at {tick}, {apart} blocks towards the sun from {place}"
                );
            }
        }
    }

    #[test]
    fn a_block_whose_shadow_falls_out_of_sight_draws_into_no_shadow_map() {
        // At noon the shadow of a block behind the player stays behind them.
        let behind = Vec3::new(20.0, 0.0, 0.0);
        let (mut app, blocks) = lit_world_at(6_000, Quality::High, &[behind]);
        assert_eq!(bands_drawing(&mut app, blocks[0]), 0);
    }
}

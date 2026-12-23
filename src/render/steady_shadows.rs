//! Shadows that hold still (`specification/WORLD.md`, Day and night; issue
//! #1058): where each band of the view (`super::graphics`) lies, and where
//! the texels of its shadow map lie on the land.
//!
//! The engine lays the texels of a shadow map out from the middle of the
//! world. The light turns a little with every tick, and far from the middle
//! of the world even that little moves the texels by many times their own
//! size. So each tick drew every shadow edge, and every patch of light under
//! leaves, with other texels than the tick before. The engine also fits each
//! band to what the camera looks at, so a turn of the head moved the borders
//! between sharp and coarse shadows over the land.
//!
//! Here the texels turn about the player: near the player they move less
//! than the shadows do. A band is everything up to a distance from the eye,
//! on every side, so turning the head changes no shadow. That also takes a
//! smaller piece of land into each map than the engine's fit, so the same
//! map draws the shadows finer.

use bevy::ecs::entity::EntityHashMap;
use bevy::light::cascade::Cascade;
use bevy::light::{
    CascadeShadowConfig, Cascades, DirectionalLightShadowMap, SimulationLightSystems,
};
use bevy::math::{DMat3, DVec3};
use bevy::prelude::*;

use super::sun::WorldLight;

/// How many texels at each side of a shadow map lie beyond its band, so that
/// the blur of the edges finds texels there too. The lighting step of blocks
/// takes the same number off again (`super::block_light`).
pub(super) const RIM_TEXELS: usize = 4;

/// How far from the eye each band of the light reaches, in blocks, the
/// nearest first.
#[derive(Component, Debug, Clone, PartialEq)]
#[require(TexelLattices)]
pub struct BandReaches(pub Vec<f32>);

/// Where the texels of each band's shadow map lay last, for each view.
#[derive(Component, Debug, Default)]
pub struct TexelLattices(EntityHashMap<Vec<TexelLattice>>);

/// Where the texels of one shadow map lie: in rows along the first two axes
/// of the light, with a corner of a texel at the anchor.
#[derive(Debug, Clone, Copy)]
struct TexelLattice {
    anchor: DVec3,
    /// The axes of the light: along the rows, across them, and towards the
    /// light.
    axes: DMat3,
    /// The side of a texel, in blocks.
    texel: f64,
}

impl TexelLattice {
    /// The corner of a texel nearest to `eye`, at the depth of `eye`.
    fn corner_near(&self, eye: DVec3) -> DVec3 {
        let apart = self.axes.transpose() * (eye - self.anchor);
        let whole = |along: f64| (along / self.texel).round() * self.texel;
        self.anchor + self.axes * DVec3::new(whole(apart.x), whole(apart.y), apart.z)
    }

    /// The texels after the light turned to `axes`: turned about their
    /// corner nearest to `eye`.
    fn turned(&self, eye: DVec3, axes: DMat3) -> Self {
        Self {
            anchor: self.corner_near(eye),
            axes,
            texel: self.texel,
        }
    }
}

/// The band that reaches `reach` blocks from `eye` on every side, drawn on
/// the texels of `lattice`.
fn band_around(eye: DVec3, reach: f32, lattice: &TexelLattice) -> Cascade {
    let reach = f64::from(reach);
    let half = reach + RIM_TEXELS as f64 * lattice.texel;
    let light_from_world = lattice.axes.transpose();
    // The middle of the band's side towards the light, in the light's axes.
    let mut near = light_from_world * lattice.corner_near(eye);
    near.z += reach;
    let near = near.as_vec3();
    let rows = light_from_world.as_mat3();
    let cascade_from_world = Mat4::from_cols(
        rows.x_axis.extend(0.0),
        rows.y_axis.extend(0.0),
        rows.z_axis.extend(0.0),
        (-near).extend(1.0),
    );
    let world_from_light = Mat4::from_mat3(lattice.axes.as_mat3());
    let world_from_cascade = world_from_light * Mat4::from_translation(near);
    // Straight on, with the depth from 1 at the side towards the light to 0.
    let (across, deep) = (half.recip() as f32, (2.0 * reach).recip() as f32);
    let clip_from_cascade = Mat4::from_cols(
        Vec4::new(across, 0.0, 0.0, 0.0),
        Vec4::new(0.0, across, 0.0, 0.0),
        Vec4::new(0.0, 0.0, deep, 0.0),
        Vec4::new(0.0, 0.0, 1.0, 1.0),
    );
    Cascade {
        world_from_cascade,
        clip_from_cascade,
        clip_from_world: clip_from_cascade * cascade_from_world,
        texel_size: lattice.texel as f32,
    }
}

/// The side of a texel, in blocks, of a map of `size` texels for a band that
/// reaches `reach` blocks.
fn texel_side(reach: f32, size: usize) -> f64 {
    let across = size.saturating_sub(2 * RIM_TEXELS).max(1);
    2.0 * f64::from(reach) / across as f64
}

/// Puts the shadow bands of the light of the world around the eye.
pub struct SteadyShadowsPlugin;

impl Plugin for SteadyShadowsPlugin {
    fn build(&self, app: &mut App) {
        // In place of the bands the engine has fitted to the view.
        app.add_systems(
            PostUpdate,
            put_bands_around_the_eye
                .after(SimulationLightSystems::UpdateDirectionalLightCascades)
                .before(SimulationLightSystems::UpdateLightFrusta),
        );
    }
}

/// A light of the world with its bands.
type BandedLight = (
    &'static GlobalTransform,
    &'static BandReaches,
    &'static mut CascadeShadowConfig,
    &'static mut Cascades,
    &'static mut TexelLattices,
);

fn put_bands_around_the_eye(
    map: Option<Res<DirectionalLightShadowMap>>,
    views: Query<(&GlobalTransform, &Projection)>,
    mut lights: Query<BandedLight, With<WorldLight>>,
) {
    let Some(size) = map.map(|map| map.size) else {
        return;
    };
    for (light, reaches, mut config, mut cascades, mut lattices) in &mut lights {
        let axes = DMat3::from_quat(light.rotation().as_dquat().normalize());
        lattices
            .0
            .retain(|view, _| cascades.cascades.contains_key(view));
        for (&view, bands) in &mut cascades.cascades {
            let Ok((eye, projection)) = views.get(view) else {
                continue;
            };
            let eye = eye.translation().as_dvec3();
            let kept = lattices.0.entry(view).or_default();
            kept.resize_with(reaches.0.len(), || TexelLattice {
                anchor: eye,
                axes,
                texel: 0.0,
            });
            for (lattice, &reach) in kept.iter_mut().zip(&reaches.0) {
                let texel = texel_side(reach, size);
                *lattice = if lattice.texel == texel {
                    lattice.turned(eye, axes)
                } else {
                    TexelLattice {
                        anchor: eye,
                        axes,
                        texel,
                    }
                };
            }
            *bands = kept
                .iter()
                .zip(&reaches.0)
                .map(|(lattice, &reach)| band_around(eye, reach, lattice))
                .collect();
            let depths = band_depths(&reaches.0, projection);
            if config.bounds != depths {
                config.bounds = depths;
            }
        }
    }
}

/// How deep into the view each band is used by what the engine lights
/// itself, such as water and creatures. The engine picks a band by depth and
/// not by distance, so all but the last end where the corners of the picture
/// leave the band.
fn band_depths(reaches: &[f32], projection: &Projection) -> Vec<f32> {
    let corner = projection.get_frustum_corners(-1.0, -1.0)[0].length();
    let last = reaches.len().saturating_sub(1);
    reaches
        .iter()
        .enumerate()
        .map(|(band, &reach)| {
            if band == last {
                reach
            } else {
                reach / corner.max(1.0)
            }
        })
        .collect()
}

#[cfg(test)]
pub(super) mod test_world {
    use super::*;
    use crate::render::graphics::{light_shadows, shadow_look};
    use crate::render::shadow_reach::ShadowReachPlugin;
    use crate::render::sun::{shining_from, sky_light};
    use crate::settings::Quality;

    /// A world with the engine's light and view systems, a camera at
    /// `camera`, and the light of the world as at the tick of the day `tick`
    /// with shadows on at `quality`.
    pub fn app_with_light(camera: Transform, tick: u32, quality: Quality) -> App {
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
            SteadyShadowsPlugin,
        ));
        if let Some(look) = shadow_look(quality) {
            app.insert_resource(DirectionalLightShadowMap {
                size: look.map_size,
            });
        }
        app.world_mut().spawn((Camera3d::default(), camera));
        let (towards, strength) = sky_light(tick);
        let (on, bands, _) = light_shadows(quality);
        app.world_mut().spawn((
            WorldLight,
            DirectionalLight {
                illuminance: strength,
                shadow_maps_enabled: on,
                ..default()
            },
            bands,
            shining_from(towards),
        ));
        app
    }
}

#[cfg(test)]
mod tests {
    use super::test_world::app_with_light;
    use super::*;
    use crate::render::graphics::shadow_look;
    use crate::render::sun::{shining_from, sky_light};
    use crate::settings::Quality;

    const STEPS: [Quality; 3] = [Quality::Low, Quality::Medium, Quality::High];

    /// An eye far from the middle of the world, as after a long walk.
    const EYE: Vec3 = Vec3::new(3_000.3, 70.6, -2_000.8);

    fn eye_at(eye: Vec3, look: Vec3) -> Transform {
        Transform::from_translation(eye).looking_to(look, Vec3::Y)
    }

    fn bands(app: &mut App) -> Vec<Cascade> {
        app.update();
        let mut lights = app
            .world_mut()
            .query_filtered::<&Cascades, With<WorldLight>>();
        lights
            .iter(app.world())
            .flat_map(|cascades| cascades.cascades.values().flatten().cloned())
            .collect()
    }

    fn move_camera(app: &mut App, to: Transform) {
        let mut cameras = app
            .world_mut()
            .query_filtered::<&mut Transform, With<Camera3d>>();
        for mut camera in cameras.iter_mut(app.world_mut()) {
            *camera = to;
        }
    }

    fn set_time(app: &mut App, tick: u32) {
        let mut lights = app
            .world_mut()
            .query_filtered::<&mut Transform, With<WorldLight>>();
        for mut light in lights.iter_mut(app.world_mut()) {
            *light = shining_from(sky_light(tick).0);
        }
    }

    /// Where `place` falls on the shadow map of `band`, in texels.
    fn texel(band: &Cascade, place: Vec3) -> Vec2 {
        let blocks = 1.0 / band.clip_from_cascade.x_axis.x;
        band.clip_from_world.project_point3(place).xy() * blocks / band.texel_size
    }

    /// How far a shadow map moved over the land at `place`, as a part of a
    /// texel: a move by whole texels draws the same shadows.
    fn slip(before: &Cascade, after: &Cascade, place: Vec3) -> f32 {
        let moved = texel(after, place) - texel(before, place);
        (moved - moved.round()).abs().max_element()
    }

    #[test]
    fn as_the_sun_and_the_moon_move_on_the_shadow_maps_do_not_jump() {
        // specification/WORLD.md, Day and night: shadow edges glide or stay
        // still, at every step, by day and by night, for a player who has
        // walked far. Low morning sun, noon, afternoon and moonlight.
        for quality in STEPS {
            for tick in [1_000, 6_000, 9_000, 16_000] {
                let mut app = app_with_light(eye_at(EYE, Vec3::X), tick, quality);
                let mut before = bands(&mut app);
                for later in 1..=5 {
                    set_time(&mut app, tick + later);
                    let after = bands(&mut app);
                    for (before, after) in before.iter().zip(&after) {
                        for beside in [Vec3::ZERO, Vec3::new(4.0, -2.0, 5.0)] {
                            let slip = slip(before, after, EYE + beside);
                            assert!(
                                slip < 0.25,
                                "{quality:?} at {tick}: {slip} of a texel in a tick"
                            );
                        }
                    }
                    before = after;
                }
            }
        }
    }

    #[test]
    fn walking_moves_the_shadow_maps_by_whole_texels() {
        for quality in STEPS {
            let mut app = app_with_light(eye_at(EYE, Vec3::X), 3_000, quality);
            let start = bands(&mut app);
            for step in 1..=5 {
                let eye = EYE + Vec3::new(0.137, 0.05, -0.211) * step as f32;
                move_camera(&mut app, eye_at(eye, Vec3::X));
                for (before, after) in start.iter().zip(&bands(&mut app)) {
                    let slip = slip(before, after, EYE);
                    assert!(slip < 0.25, "{quality:?}: {slip} of a texel");
                }
            }
        }
    }

    #[test]
    fn looking_around_changes_no_shadow_map() {
        for quality in STEPS {
            let mut app = app_with_light(eye_at(EYE, Vec3::X), 3_000, quality);
            let before = bands(&mut app);
            for look in [Vec3::NEG_X, Vec3::Z, Vec3::new(1.0, -2.0, 0.5)] {
                move_camera(&mut app, eye_at(EYE, look));
                for (before, after) in before.iter().zip(&bands(&mut app)) {
                    assert_eq!(
                        before.clip_from_world, after.clip_from_world,
                        "{quality:?} looking to {look}"
                    );
                }
            }
        }
    }

    #[test]
    fn each_band_holds_everything_within_its_reach() {
        // game-mechanics/LIGHT.md, Shadow quality: the reach is how far from
        // the player shadows are drawn.
        for quality in STEPS {
            let reaches = shadow_look(quality)
                .map(|look| look.cascade_config().bounds)
                .unwrap_or_default();
            let mut app = app_with_light(eye_at(EYE, Vec3::X), 3_000, quality);
            let bands = bands(&mut app);
            assert_eq!(bands.len(), reaches.len());
            for (band, reach) in bands.iter().zip(reaches) {
                for x in -1..=1 {
                    for y in -1..=1 {
                        for z in -1..=1 {
                            let side = Vec3::new(x as f32, y as f32, z as f32);
                            let place = EYE + side.normalize_or_zero() * reach * 0.99;
                            let at = band.clip_from_world.project_point3(place);
                            assert!(
                                at.xy().abs().max_element() < 1.0 && (0.0..=1.0).contains(&at.z),
                                "{quality:?}, {reach} blocks to {side}: {at}"
                            );
                        }
                    }
                }
            }
        }
    }
}

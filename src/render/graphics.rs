//! What the graphics settings draw (`specification/MENUS.md`, Settings;
//! issue #647): each setting is a ladder of quality steps, from off to high,
//! and each step costs the graphics chip more than the one before. The
//! settings apply at once, to every 3D camera and to the light of the world.
//!
//! - Shadows: how many bands (cascades) of the view get a shadow map of
//!   their own, how large each map is, how the shadow edges are filtered
//!   and how far from the player shadows reach.
//! - Anti-aliasing: how the edges of what is drawn are smoothed, from the
//!   cheapest pass after the picture is drawn to drawing every pixel four
//!   times. The passes after drawing are SMAA's: on an integrated graphics
//!   chip SMAA's light pass takes about half the graphics time of FXAA's
//!   for the same frame time, and it keeps the block textures crisp, which
//!   FXAA blurred (issue #673).
//!
//! Only what the engine offers on every desktop platform is used: 4x
//! multisampling is the only multisampling every graphics chip has.

use bevy::anti_alias::smaa::{Smaa, SmaaPreset};
use bevy::light::{
    CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap,
    ShadowFilteringMethod,
};
use bevy::prelude::*;

use crate::settings::{Quality, Settings};

use super::sun::WorldLight;

/// How the shadows of one step of the ladder are drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowLook {
    /// The width and height of each shadow map, in texels: a power of two.
    pub map_size: usize,
    /// How many bands of the view have a shadow map of their own. Each
    /// band draws the world near the player once more.
    pub cascades: usize,
    /// How the edges of the shadows are filtered.
    pub filtering: ShadowFilteringMethod,
    /// How far from the camera shadows are drawn, in blocks.
    pub distance: f32,
    /// Where the first, sharpest band ends, in blocks. Unused with one band.
    pub sharp_distance: f32,
}

/// The shadows of the steps of the ladder. High is the shadows the game
/// drew before the ladder. Placeholder numbers: no spec sets them (issue
/// #647).
const LOW_SHADOWS: ShadowLook = ShadowLook {
    map_size: 1024,
    cascades: 1,
    filtering: ShadowFilteringMethod::Hardware2x2,
    distance: 48.0,
    sharp_distance: 12.0,
};
const MEDIUM_SHADOWS: ShadowLook = ShadowLook {
    map_size: 2048,
    cascades: 2,
    filtering: ShadowFilteringMethod::Gaussian,
    distance: 64.0,
    sharp_distance: 12.0,
};
const HIGH_SHADOWS: ShadowLook = ShadowLook {
    map_size: 2048,
    cascades: 4,
    filtering: ShadowFilteringMethod::Gaussian,
    distance: 96.0,
    sharp_distance: 12.0,
};

/// How the shadows of `quality` are drawn; none when off.
pub fn shadow_look(quality: Quality) -> Option<ShadowLook> {
    match quality {
        Quality::Off => None,
        Quality::Low => Some(LOW_SHADOWS),
        Quality::Medium => Some(MEDIUM_SHADOWS),
        Quality::High => Some(HIGH_SHADOWS),
    }
}

impl ShadowLook {
    /// The bands of the view this look draws shadows in.
    pub fn cascade_config(&self) -> CascadeShadowConfig {
        CascadeShadowConfigBuilder {
            num_cascades: self.cascades,
            first_cascade_far_bound: self.sharp_distance,
            maximum_distance: self.distance,
            ..default()
        }
        .build()
    }
}

/// The look shadows have while they are off: that of the lowest step, so a
/// light always has bands to draw in once shadows are turned on.
fn look_or_lowest(quality: Quality) -> ShadowLook {
    shadow_look(quality).unwrap_or(LOW_SHADOWS)
}

/// How a camera smooths edges for one step of the anti-aliasing ladder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdgeSmoothing {
    /// How many samples the camera draws of each pixel.
    pub msaa: Msaa,
    /// How thoroughly a pass over the finished picture smooths its edges
    /// (SMAA), if one does.
    pub smaa: Option<SmaaPass>,
}

/// The passes over the finished picture the ladder uses: two of SMAA's
/// presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmaaPass {
    /// Four search steps along each edge, no slanted edges or corners.
    Light,
    /// Sixteen search steps, slanted edges and corners: SMAA's default.
    Sharp,
}

impl SmaaPass {
    /// The engine's preset of this pass.
    pub fn preset(self) -> SmaaPreset {
        match self {
            SmaaPass::Light => SmaaPreset::Low,
            SmaaPass::Sharp => SmaaPreset::High,
        }
    }
}

/// How a camera smooths edges at `quality`: off, a light pass over the
/// finished picture (low), a sharper pass that also follows slanted edges
/// and corners (medium), or every pixel drawn four times (high).
pub fn edge_smoothing(quality: Quality) -> EdgeSmoothing {
    let none = EdgeSmoothing {
        msaa: Msaa::Off,
        smaa: None,
    };
    match quality {
        Quality::Off => none,
        Quality::Low => EdgeSmoothing {
            smaa: Some(SmaaPass::Light),
            ..none
        },
        Quality::Medium => EdgeSmoothing {
            smaa: Some(SmaaPass::Sharp),
            ..none
        },
        Quality::High => EdgeSmoothing {
            msaa: Msaa::Sample4,
            ..none
        },
    }
}

/// The shadow quality a light of the world was last given.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightShadows(pub Quality);

/// The light of the world with shadows as `quality` draws them: whether it
/// casts any and the bands they are drawn in.
pub fn light_shadows(quality: Quality) -> (bool, CascadeShadowConfig, LightShadows) {
    (
        shadow_look(quality).is_some(),
        look_or_lowest(quality).cascade_config(),
        LightShadows(quality),
    )
}

/// Gives the light of the world, the shadow maps and every 3D camera the
/// shadows the settings ask for, whenever they differ.
pub(super) fn apply_shadows(
    settings: Option<Res<Settings>>,
    mut map: Option<ResMut<DirectionalLightShadowMap>>,
    mut lights: Query<
        (
            &mut DirectionalLight,
            &mut CascadeShadowConfig,
            &mut LightShadows,
        ),
        With<WorldLight>,
    >,
    mut cameras: Query<(Entity, Option<&ShadowFilteringMethod>), With<Camera3d>>,
    mut commands: Commands,
) {
    let quality = settings.map_or(Quality::Off, |settings| settings.drawn_shadows());
    let look = look_or_lowest(quality);
    if let Some(map) = map.as_mut()
        && map.size != look.map_size
    {
        map.size = look.map_size;
    }
    for (mut light, mut cascades, mut applied) in &mut lights {
        if applied.0 == quality {
            continue;
        }
        let (on, config, marker) = light_shadows(quality);
        light.shadow_maps_enabled = on;
        *cascades = config;
        *applied = marker;
    }
    for (camera, filtering) in &mut cameras {
        if filtering != Some(&look.filtering) {
            commands.entity(camera).insert(look.filtering);
        }
    }
}

/// What a camera has of the ways to smooth edges.
type CameraSmoothing = (Entity, Option<&'static Msaa>, Option<&'static Smaa>);

/// Gives every 3D camera the anti-aliasing the settings ask for, whenever it
/// differs.
pub(super) fn apply_anti_aliasing(
    settings: Option<Res<Settings>>,
    cameras: Query<CameraSmoothing, With<Camera3d>>,
    mut commands: Commands,
) {
    let quality = settings.map_or(Quality::Off, |settings| settings.anti_aliasing.drawn());
    let wanted = edge_smoothing(quality);
    for (camera, msaa, smaa) in &cameras {
        let mut camera = commands.entity(camera);
        if msaa != Some(&wanted.msaa) {
            camera.insert(wanted.msaa);
        }
        match (smaa.map(|smaa| smaa.preset), wanted.smaa) {
            (had, Some(pass)) if had != Some(pass.preset()) => {
                camera.insert(Smaa {
                    preset: pass.preset(),
                });
            }
            (Some(_), None) => {
                camera.remove::<Smaa>();
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::QualitySetting;
    use bevy::anti_alias::fxaa::Fxaa;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn off_draws_no_shadows() {
        assert_eq!(shadow_look(Quality::Off), None);
    }

    #[test]
    fn each_shadow_step_costs_no_less_than_the_one_below() {
        // Issue #647: a step up never draws fewer bands, smaller maps or a
        // shorter reach, and some part grows at every step.
        let looks: Vec<ShadowLook> = [Quality::Low, Quality::Medium, Quality::High]
            .into_iter()
            .filter_map(shadow_look)
            .collect();
        assert_eq!(looks.len(), 3);
        for pair in looks.windows(2) {
            let (lower, higher) = (pair[0], pair[1]);
            assert!(higher.cascades >= lower.cascades, "{pair:?}");
            assert!(higher.map_size >= lower.map_size, "{pair:?}");
            assert!(higher.distance >= lower.distance, "{pair:?}");
            assert!(
                higher.cascades > lower.cascades
                    || higher.map_size > lower.map_size
                    || higher.distance > lower.distance,
                "{pair:?}"
            );
        }
    }

    #[test]
    fn the_low_shadows_are_the_cheapest_the_engine_draws() {
        let low = shadow_look(Quality::Low);
        assert_eq!(low.map(|low| low.cascades), Some(1));
        assert_eq!(
            low.map(|low| low.filtering),
            Some(ShadowFilteringMethod::Hardware2x2)
        );
    }

    #[test]
    fn every_shadow_look_is_one_the_engine_takes() {
        for look in Quality::ALL.into_iter().filter_map(shadow_look) {
            assert!(look.map_size.is_power_of_two(), "{look:?}");
            assert!(look.sharp_distance < look.distance, "{look:?}");
            assert_eq!(look.cascade_config().bounds.len(), look.cascades);
        }
    }

    #[test]
    fn the_high_shadows_are_those_the_game_drew_before_the_ladder() {
        // Shadows on, before issue #647: the engine's four bands and map
        // size, shadows up to 96 blocks, the first band ending at 12.
        let high = shadow_look(Quality::High);
        assert_eq!(
            high.map(|high| (
                high.cascades,
                high.map_size,
                high.distance,
                high.sharp_distance
            )),
            Some((4, DirectionalLightShadowMap::default().size, 96.0, 12.0))
        );
    }

    #[test]
    fn each_anti_aliasing_step_smooths_edges_one_way_only() {
        assert_eq!(
            edge_smoothing(Quality::Off),
            EdgeSmoothing {
                msaa: Msaa::Off,
                smaa: None
            }
        );
        for quality in [Quality::Low, Quality::Medium, Quality::High] {
            let smoothing = edge_smoothing(quality);
            let ways = [smoothing.msaa != Msaa::Off, smoothing.smaa.is_some()];
            assert_eq!(ways.iter().filter(|way| **way).count(), 1, "{quality:?}");
        }
    }

    #[test]
    fn the_anti_aliasing_ladder_goes_from_the_cheapest_pass_to_multisampling() {
        // Issue #673: the light SMAA pass takes about half the graphics time
        // of FXAA and keeps the block textures crisp, so the cheapest step
        // is SMAA's lightest preset and Medium its sharper default one.
        assert_eq!(edge_smoothing(Quality::Low).smaa, Some(SmaaPass::Light));
        assert_eq!(edge_smoothing(Quality::Medium).smaa, Some(SmaaPass::Sharp));
        assert!(SmaaPass::Light.preset() == SmaaPreset::Low);
        assert!(SmaaPass::Sharp.preset() == SmaaPreset::default());
        // 4x is the only multisampling every graphics chip offers.
        assert_eq!(edge_smoothing(Quality::High).msaa, Msaa::Sample4);
    }

    /// A test app with `settings`, a 3D camera and the light of the world.
    fn app_with(settings: Settings) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(settings)
            .init_resource::<DirectionalLightShadowMap>()
            .add_systems(Update, (apply_shadows, apply_anti_aliasing));
        app.world_mut().spawn(Camera3d::default());
        let (_, cascades, applied) = light_shadows(Quality::Off);
        app.world_mut().spawn((
            WorldLight,
            DirectionalLight {
                shadow_maps_enabled: false,
                ..default()
            },
            cascades,
            applied,
        ));
        app.update();
        app
    }

    fn camera<C: Component + Clone>(app: &mut App) -> Option<C> {
        let mut cameras = app
            .world_mut()
            .query_filtered::<Option<&C>, With<Camera3d>>();
        let found: Vec<Option<C>> = cameras.iter(app.world()).map(|c| c.cloned()).collect();
        assert_eq!(found.len(), 1, "one camera");
        found.into_iter().next().flatten()
    }

    /// The SMAA pass of the one camera, if it smooths with one of the
    /// ladder's SMAA presets.
    fn smaa_preset(app: &mut App) -> Option<SmaaPass> {
        camera::<Smaa>(app).and_then(|smaa| {
            [SmaaPass::Light, SmaaPass::Sharp]
                .into_iter()
                .find(|pass| pass.preset() == smaa.preset)
        })
    }

    fn light(app: &mut App) -> (bool, usize) {
        let mut lights = app
            .world_mut()
            .query_filtered::<(&DirectionalLight, &CascadeShadowConfig), With<WorldLight>>();
        let found: Vec<(bool, usize)> = lights
            .iter(app.world())
            .map(|(light, config)| (light.shadow_maps_enabled, config.bounds.len()))
            .collect();
        assert_eq!(found.len(), 1, "one light of the world");
        found[0]
    }

    fn set(app: &mut App, change: impl FnOnce(&mut Settings)) {
        change(&mut app.world_mut().resource_mut::<Settings>());
        app.update();
        // Inserted components land at the end of the update.
        app.update();
    }

    #[test]
    fn each_anti_aliasing_step_reaches_the_camera_at_once() {
        let mut app = app_with(Settings::default());
        for quality in Quality::ALL
            .into_iter()
            .chain(Quality::ALL.into_iter().rev())
        {
            set(&mut app, |settings| {
                settings.anti_aliasing = QualitySetting::at(quality, Quality::Low)
            });
            let wanted = edge_smoothing(quality);
            assert_eq!(camera::<Msaa>(&mut app), Some(wanted.msaa), "{quality:?}");
            assert_eq!(smaa_preset(&mut app), wanted.smaa, "{quality:?}");
        }
    }

    #[test]
    fn a_new_player_gets_the_starting_anti_aliasing_not_the_engines_multisampling() {
        let mut app = app_with(Settings::default());
        app.update();
        let wanted = edge_smoothing(crate::settings::STARTING_ANTI_ALIASING);
        assert_eq!(camera::<Msaa>(&mut app), Some(wanted.msaa));
        assert_eq!(smaa_preset(&mut app), wanted.smaa);
    }

    #[test]
    fn a_new_player_gets_the_cheap_smaa_pass_not_fxaa_or_multisampling() {
        // Issue #673: 4x multisampling, the engine's default, costs a fifth
        // to a third of the frame on an integrated graphics chip at the
        // largest view, and FXAA blurs the block textures.
        let mut app = app_with(Settings::default());
        app.update();
        assert_eq!(camera::<Msaa>(&mut app), Some(Msaa::Off));
        assert_eq!(smaa_preset(&mut app), Some(SmaaPass::Light));
        assert!(camera::<Fxaa>(&mut app).is_none());
    }

    #[test]
    fn each_shadow_step_reaches_the_light_and_the_camera_at_once() {
        let mut app = app_with(Settings::default());
        for quality in Quality::ALL
            .into_iter()
            .chain(Quality::ALL.into_iter().rev())
        {
            set(&mut app, |settings| {
                settings.shadows = QualitySetting::at(quality, Quality::Low)
            });
            let drawn = app.world().resource::<Settings>().drawn_shadows();
            let look = look_or_lowest(drawn);
            assert_eq!(
                light(&mut app),
                (shadow_look(drawn).is_some(), look.cascades),
                "{quality:?}"
            );
            assert_eq!(
                app.world().resource::<DirectionalLightShadowMap>().size,
                look.map_size,
                "{quality:?}"
            );
            assert_eq!(
                camera::<ShadowFilteringMethod>(&mut app),
                Some(look.filtering),
                "{quality:?}"
            );
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn turning_shadows_up_on_the_desktop_draws_them() {
        let mut app = app_with(Settings::default());
        assert!(!light(&mut app).0, "off for a new player");
        set(&mut app, |settings| {
            settings.shadows = QualitySetting::at(Quality::Low, Quality::Low)
        });
        assert_eq!(light(&mut app), (true, 1));
        set(&mut app, |settings| {
            settings.shadows = QualitySetting::at(Quality::High, Quality::Low)
        });
        assert_eq!(light(&mut app), (true, 4));
        set(&mut app, |settings| {
            settings.shadows = QualitySetting::at(Quality::Off, Quality::Low)
        });
        assert!(!light(&mut app).0);
    }

    #[test]
    fn a_setting_switched_off_draws_nothing_whatever_its_step() {
        // Issue #679: off is the lowest behaviour, for every step kept.
        for step in Quality::STEPS {
            let off = QualitySetting { on: false, step };
            let mut app = app_with(Settings {
                shadows: off,
                anti_aliasing: off,
                ..default()
            });
            app.update();
            assert!(!light(&mut app).0, "no shadows at {step:?}");
            let none = edge_smoothing(Quality::Off);
            assert_eq!(camera::<Msaa>(&mut app), Some(none.msaa), "{step:?}");
            assert!(camera::<Fxaa>(&mut app).is_none(), "{step:?}");
            assert_eq!(smaa_preset(&mut app), None, "{step:?}");
        }
    }
}

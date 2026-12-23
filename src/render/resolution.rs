//! The render resolution (`specification/MENUS.md`, Settings): the world is
//! drawn as finely as the player chose, and the interface always at the
//! resolution of the window.
//!
//! At the window's own resolution the camera of play draws straight into the
//! window, at no extra cost. At every other one it draws into a picture of that
//! size, and a second camera shows the picture in the whole window and draws
//! the interface over it. That camera is then the only one that draws into the
//! window, so the engine puts the interface on it, and glass blurs what it
//! shows (`crate::glass::blur`).
//!
//! The picture has the window's size in logical pixels, so everything that is
//! placed or measured through the camera of play stays where it is.

use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ImageRenderTarget, RenderTarget, ScalingMode};
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::renderer::RenderDevice;
use bevy::window::PrimaryWindow;

use crate::settings::Settings;
use crate::settings::display::FULL_RESOLUTION;

/// The layer of the picture and of the camera that shows it, which sees nothing
/// else.
const LAYER: usize = 1;

/// The camera that shows the picture of the world in the window, and the size
/// of that picture. The picture is its child.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorldScreen(UVec2);

/// The size of the picture of the world for a window of `window` physical
/// pixels, at most `largest` along each side: a graphics card has a largest
/// picture. The picture keeps the window's shape.
fn picture_size(window: UVec2, percent: u32, largest: u32) -> UVec2 {
    let share = percent as f32 / 100.0;
    let share = share.min(largest as f32 / window.max_element().max(1) as f32);
    let size = (window.as_vec2() * share).round().as_uvec2();
    size.clamp(UVec2::ONE, UVec2::splat(largest.max(1)))
}

/// Has the camera of play draw the world at the render resolution, as soon as
/// that, the window or the camera changes.
pub(super) fn draw_at_resolution(
    mut commands: Commands,
    settings: Option<Res<Settings>>,
    device: Option<Res<RenderDevice>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    images: Option<ResMut<Assets<Image>>>,
    mut cameras: Query<(&mut RenderTarget, &mut Projection), With<Camera3d>>,
    screens: Query<(Entity, &WorldScreen)>,
) {
    let (Some(settings), Some(mut images), Ok(window)) = (settings, images, windows.single())
    else {
        return;
    };
    let shown = screens.iter().next();
    let window_size = window.physical_size();
    if settings.render_resolution == FULL_RESOLUTION || cameras.is_empty() {
        if let Some((screen, _)) = shown {
            commands.entity(screen).despawn();
            for (mut target, mut projection) in &mut cameras {
                *target = RenderTarget::default();
                // The engine looks at a camera's target anew when its
                // projection changes.
                projection.set_changed();
            }
        }
        return;
    }
    // A minimised window has no size.
    if window_size.min_element() == 0 {
        return;
    }
    let largest = device.map_or(u32::MAX, |device| device.limits().max_texture_dimension_2d);
    let size = picture_size(window_size, settings.render_resolution, largest);
    let into_window = |target: &RenderTarget| matches!(target, RenderTarget::Window(_));
    let is_new = cameras.iter().any(|(target, _)| into_window(target));
    if !is_new && shown.is_some_and(|(_, screen)| screen.0 == size) {
        return;
    }
    if let Some((screen, _)) = shown {
        commands.entity(screen).despawn();
    }
    let mut picture =
        Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
    // It is only ever drawn into.
    picture.data = None;
    picture.copy_on_resize = false;
    picture.sampler = ImageSampler::linear();
    let picture = images.add(picture);
    for (mut target, mut projection) in &mut cameras {
        *target = RenderTarget::Image(ImageRenderTarget {
            handle: picture.clone(),
            scale_factor: size.x as f32 / window.width().max(1.0),
        });
        projection.set_changed();
    }
    commands.spawn((
        WorldScreen(size),
        Camera2d,
        Camera {
            // After the camera of play.
            order: 1,
            ..default()
        },
        // One unit is the whole window, whatever its shape.
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::Fixed {
                width: 1.0,
                height: 1.0,
            },
            ..OrthographicProjection::default_2d()
        }),
        Msaa::Off,
        RenderLayers::layer(LAYER),
        children![(
            Sprite {
                image: picture,
                custom_size: Some(Vec2::ONE),
                ..default()
            },
            RenderLayers::layer(LAYER),
            Pickable::IGNORE,
        )],
    ));
}

#[cfg(test)]
mod tests {
    use bevy::render::camera::CameraPlugin;
    use bevy::render::texture::ManualTextureViews;
    use bevy::ui::DefaultUiCamera;
    use bevy::window::WindowResolution;

    use super::*;
    use crate::settings::display::RENDER_RESOLUTIONS;

    /// An app with a window of `window` physical pixels on a display scaled by
    /// 1.25, and the camera of play.
    fn app_with(window: UVec2) -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            WindowPlugin {
                primary_window: None,
                ..default()
            },
            ImagePlugin::default(),
            CameraPlugin,
            TransformPlugin,
        ))
        .init_resource::<ManualTextureViews>()
        .init_resource::<Settings>()
        .add_systems(Update, draw_at_resolution);
        app.world_mut().spawn((
            Window {
                resolution: WindowResolution::new(window.x, window.y)
                    .with_scale_factor_override(1.25),
                ..default()
            },
            PrimaryWindow,
        ));
        app.world_mut().spawn(Camera3d::default());
        app
    }

    fn set(app: &mut App, percent: u32) {
        app.world_mut().resource_mut::<Settings>().render_resolution = percent;
        app.update();
    }

    fn sizes<C: Component>(app: &mut App) -> Vec<(Option<UVec2>, Option<Vec2>)> {
        let mut cameras = app.world_mut().query_filtered::<&Camera, With<C>>();
        cameras
            .iter(app.world())
            .map(|camera| (camera.physical_target_size(), camera.logical_target_size()))
            .collect()
    }

    /// The size, in physical pixels, that the interface is drawn at.
    fn interface_size(app: &mut App) -> Option<UVec2> {
        let camera = app
            .world_mut()
            .run_system_cached(|camera: DefaultUiCamera| camera.get());
        let camera = camera.ok().flatten()?;
        app.world().get::<Camera>(camera)?.physical_target_size()
    }

    #[test]
    fn the_world_is_drawn_at_the_share_and_the_interface_at_the_windows_resolution() {
        // specification/MENUS.md, Settings: the render resolution is a share of
        // the window's; the interface stays sharp at every share.
        let window = UVec2::new(1600, 1000);
        let mut app = app_with(window);
        for percent in RENDER_RESOLUTIONS
            .into_iter()
            .chain(RENDER_RESOLUTIONS.into_iter().rev())
        {
            set(&mut app, percent);
            let logical = Some(Vec2::new(1280.0, 800.0));
            let wanted = vec![(Some(window * percent / 100), logical)];
            assert_eq!(sizes::<Camera3d>(&mut app), wanted, "at {percent}%");
            assert_eq!(interface_size(&mut app), Some(window), "at {percent}%");
        }
    }

    #[test]
    fn the_picture_follows_the_window_and_the_camera_of_play() {
        let mut app = app_with(UVec2::new(1600, 1000));
        set(&mut app, 50);
        let mut windows = app.world_mut().query::<&mut Window>();
        for mut window in windows.iter_mut(app.world_mut()) {
            window.resolution.set_physical_resolution(1000, 800);
        }
        app.update();
        let size = |app: &mut App| sizes::<Camera3d>(app).first().and_then(|sizes| sizes.0);
        assert_eq!(size(&mut app), Some(UVec2::new(500, 400)));
        // The player leaves the world: nothing is left to show.
        let mut cameras = app.world_mut().query_filtered::<Entity, With<Camera3d>>();
        let camera = cameras.iter(app.world()).next();
        assert!(camera.is_some());
        camera.map(|camera| app.world_mut().despawn(camera));
        app.update();
        assert_eq!(sizes::<WorldScreen>(&mut app), []);
        // And enters another.
        app.world_mut().spawn(Camera3d::default());
        app.update();
        assert_eq!(size(&mut app), Some(UVec2::new(500, 400)));
        assert_eq!(sizes::<WorldScreen>(&mut app).len(), 1);
    }

    #[test]
    fn the_picture_is_never_larger_than_the_graphics_card_can_draw() {
        let size = picture_size(UVec2::new(6000, 3000), 200, 8192);
        assert_eq!(size, UVec2::new(8192, 4096), "and keeps its shape");
        assert_eq!(picture_size(UVec2::ONE, 50, 8192), UVec2::ONE);
    }
}

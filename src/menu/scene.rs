//! The drawn scene behind the main menu and its submenus
//! (`specification/MENUS.md`, The main menu): a still picture, by day in the
//! Light scheme and by night in the Dark scheme, that covers the whole window.
//!
//! A camera draws it, not the interface, so the glass on top blurs it as it
//! blurs the world (`crate::glass`).

use bevy::{camera::ScalingMode, image::ImageSampler, prelude::*};

use crate::app_state::AppState;
use crate::assets::lookup::AssetLookup;
use crate::settings::{ColourScheme, Settings};

/// The logical name of the scene in a scheme.
const fn scene_name(scheme: ColourScheme) -> &'static str {
    match scheme {
        ColourScheme::Light => "wanderlands:ui/scene_day",
        ColourScheme::Dark => "wanderlands:ui/scene_night",
    }
}

/// The view of a camera that shows as much of a picture of `size` as fits the
/// shape of the window and nothing beside it: a window of another shape than
/// the picture cuts it off at two sides, evenly.
fn covering(size: Vec2) -> OrthographicProjection {
    OrthographicProjection {
        scaling_mode: ScalingMode::AutoMax {
            max_width: size.x,
            max_height: size.y,
        },
        ..OrthographicProjection::default_2d()
    }
}

/// The picture, and the scheme it is for.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct Scene(Option<ColourScheme>);

/// Shows the scene while the main menu or one of its submenus is open.
pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Settings>()
            .init_resource::<AssetLookup>()
            .add_systems(
                OnEnter(AppState::MainMenu),
                (spawn_scene, show_scheme).chain(),
            )
            .add_systems(Update, show_scheme.run_if(in_state(AppState::MainMenu)));
    }
}

fn spawn_scene(mut commands: Commands) {
    commands.spawn((
        DespawnOnExit(AppState::MainMenu),
        Camera2d,
        // A picture with whole edges has nothing to smooth.
        Msaa::Off,
        Scene(None),
    ));
    commands.spawn((
        DespawnOnExit(AppState::MainMenu),
        Sprite::default(),
        Scene(None),
    ));
}

/// Shows the picture of the chosen scheme, as soon as it is chosen.
fn show_scheme(
    settings: Res<Settings>,
    lookup: Res<AssetLookup>,
    mut images: ResMut<Assets<Image>>,
    mut pictures: Query<(&mut Scene, &mut Sprite)>,
    mut cameras: Query<&mut Projection, With<Scene>>,
) {
    let scheme = Some(settings.colour_scheme);
    for (mut scene, mut sprite) in &mut pictures {
        if scene.0 == scheme {
            continue;
        }
        scene.0 = scheme;
        let mut picture = lookup.texture(scene_name(settings.colour_scheme));
        // The picture is not drawn pixel by pixel, as the blocks are.
        picture.sampler = ImageSampler::linear();
        for mut projection in &mut cameras {
            *projection = Projection::Orthographic(covering(picture.size_f32()));
        }
        sprite.image = images.add(picture);
    }
}

#[cfg(test)]
mod tests {
    use bevy::camera::CameraProjection;
    use bevy::state::app::StatesPlugin;

    use super::*;

    #[test]
    fn the_scene_covers_the_window_at_every_shape_and_is_not_distorted() {
        // specification/MENUS.md, The main menu: it covers the whole window
        // at every window shape.
        let picture = Vec2::new(2560.0, 1440.0);
        let windows = [
            (1280.0, 720.0),
            crate::app::SMALLEST_WINDOW.into(),
            (3440.0, 1440.0),
            (900.0, 1600.0),
            (4000.0, 500.0),
        ];
        for (width, height) in windows {
            let mut view = covering(picture);
            view.update(width, height);
            let seen = view.area;
            assert!(
                seen.min.cmpge(-picture / 2.0 - 0.01).all()
                    && seen.max.cmple(picture / 2.0 + 0.01).all(),
                "nothing beside the picture shows at {width} by {height}: {seen:?}"
            );
            let (across, down) = (width / seen.width(), height / seen.height());
            assert!(
                (across / down - 1.0).abs() < 0.001,
                "one scale across and down at {width} by {height}: {across} and {down}"
            );
        }
    }

    #[test]
    fn the_scene_follows_the_scheme_and_ends_with_the_main_menu() {
        // specification/MENUS.md, The main menu: by day in the Light scheme
        // and by night in the Dark scheme; Settings: a change of the scheme
        // applies at once.
        fn shown(app: &mut App) -> Vec<Handle<Image>> {
            let mut sprites = app.world_mut().query::<&Sprite>();
            let sprites = sprites.iter(app.world());
            sprites.map(|sprite| sprite.image.clone()).collect()
        }
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_state::<AppState>()
            .add_plugins(ScenePlugin);
        for scheme in [ColourScheme::Light, ColourScheme::Dark] {
            app.world_mut().resource_mut::<Settings>().colour_scheme = scheme;
            app.update();
            let wanted = match scheme {
                ColourScheme::Light => "wanderlands:ui/scene_day",
                ColourScheme::Dark => "wanderlands:ui/scene_night",
            };
            let wanted = AssetLookup::default().texture(wanted);
            let shown = shown(&mut app);
            assert_eq!(shown.len(), 1, "one scene");
            let image = app.world().resource::<Assets<Image>>().get(&shown[0]);
            assert!(
                image.is_some_and(|image| image.data == wanted.data),
                "the scene of {scheme:?}"
            );
        }
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        assert!(shown(&mut app).is_empty(), "no scene in play");
    }
}

//! The field of view of the camera of play (`game-mechanics/PLAYER.md`, Field
//! of view).

use bevy::prelude::*;

use crate::app_state::AppState;
use crate::player::local::LocalPlayer;
use crate::settings::Settings;

/// The camera of play shows the field of view of the settings.
pub(super) struct FieldOfViewPlugin;

impl Plugin for FieldOfViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            follow_field_of_view.run_if(in_state(AppState::InGame)),
        );
    }
}

/// Gives the camera of play the field of view the settings ask for
/// (`specification/MENUS.md`, Settings), at once when it changes, from the
/// bottom to the top of the picture. Without settings, the starting value.
/// It changes the camera only when the angle differs.
fn follow_field_of_view(
    settings: Option<Res<Settings>>,
    mut cameras: Query<&mut Projection, With<LocalPlayer>>,
) {
    let wanted = settings.map_or_else(
        || Settings::default().field_of_view_radians(),
        |settings| settings.field_of_view_radians(),
    );
    for mut projection in &mut cameras {
        if let Projection::Perspective(perspective) = &*projection
            && perspective.fov == wanted
        {
            continue;
        }
        if let Projection::Perspective(perspective) = projection.as_mut() {
            perspective.fov = wanted;
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;

    use super::*;
    use crate::player::movement::Body;

    /// The field of view of the camera of play, from the bottom to the top
    /// of the picture, in degrees.
    fn field_of_view_degrees(app: &mut App) -> f32 {
        let mut cameras = app.world_mut().query_filtered::<&Projection, With<Body>>();
        let found: Vec<f32> = cameras
            .iter(app.world())
            .map(|projection| match projection {
                Projection::Perspective(perspective) => perspective.fov.to_degrees(),
                _ => f32::NAN,
            })
            .collect();
        assert_eq!(found.len(), 1, "one camera of play");
        found[0]
    }

    #[test]
    fn the_camera_of_play_shows_the_field_of_view_of_the_settings_at_once() {
        // specification/MENUS.md, Settings: the field of view is the angle
        // from the bottom to the top of the picture, in degrees, and a
        // change applies at once; game-mechanics/PLAYER.md, Field of view:
        // a new player starts at 70 degrees, and the setting runs from 30 to
        // 110 degrees.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, FieldOfViewPlugin))
            .insert_state(AppState::InGame)
            .insert_resource(Settings::default());
        let camera = Projection::Perspective(PerspectiveProjection::default());
        app.world_mut()
            .spawn((LocalPlayer, Body::at(Vec3::ZERO, 0.0), camera));
        app.update();
        let close = |shown: f32, wanted: f32| (shown - wanted).abs() < 0.01;
        let shown = field_of_view_degrees(&mut app);
        assert!(
            close(shown, 70.0),
            "a new player sees 70 degrees, not {shown}"
        );
        for wanted in [30, 110] {
            app.world_mut()
                .resource_mut::<Settings>()
                .set_field_of_view(wanted);
            app.update();
            let shown = field_of_view_degrees(&mut app);
            assert!(
                close(shown, wanted as f32),
                "{wanted} degrees set, {shown} shown"
            );
        }
    }
}

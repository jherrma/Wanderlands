//! Hands the rules of the game what the player's settings say of them, at the
//! start and whenever a setting changes. The rules keep it as values of their
//! own and do not know the settings.

use bevy::prelude::*;

use super::Settings;
use crate::player::view::{TurnSpeeds, TurnsView};
use crate::world::simulation::DistanceSettings;
use crate::world::streaming::FollowsPlayers;

pub(super) fn build(app: &mut App) {
    app.init_resource::<DistanceSettings>()
        .init_resource::<TurnSpeeds>()
        .add_systems(
            Update,
            (
                follow_distances.before(FollowsPlayers),
                follow_turn_speeds.before(TurnsView),
            )
                .run_if(resource_exists_and_changed::<Settings>),
        );
}

/// Takes the view distance, and the simulation distance that follows it,
/// from the settings. The chunks around the players then follow
/// the new distances: a lower view distance unloads the chunks beyond it,
/// which are then no longer drawn, and a higher one makes and draws more.
fn follow_distances(settings: Res<Settings>, mut distances: ResMut<DistanceSettings>) {
    distances.set_if_neq(DistanceSettings::of_view(settings.view_distance));
}

/// Takes how far the mouse and the right stick turn the view from the settings.
fn follow_turn_speeds(settings: Res<Settings>, mut speeds: ResMut<TurnSpeeds>) {
    speeds.set_if_neq(TurnSpeeds {
        mouse: settings.mouse_turn_factor(),
        stick: settings.stick_turn_radians(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::SettingsPlugin;

    #[test]
    fn a_change_of_the_settings_reaches_the_rules_at_once() {
        // specification/MENUS.md, Settings: a change applies at once. The view
        // distance is the player's only choice of distance, and the simulation
        // distance follows it (game-mechanics/WORLD.md, Simulation distance);
        // the turn speed is in degrees per second (game-mechanics/CONTROLLER.md)
        // and the sensitivity in percent.
        let mut app = App::new();
        app.insert_resource(Settings::default())
            .add_plugins(SettingsPlugin);
        app.update();
        let distances = |app: &App| {
            let distances = app.world().resource::<DistanceSettings>();
            (distances.simulation.chunks(), distances.view.chunks())
        };
        assert_eq!(distances(&app), (25, 25), "a new player's");
        let mut settings = app.world_mut().resource_mut::<Settings>();
        settings.set_view_distance(81);
        settings.set_mouse_sensitivity(300);
        settings.set_controller_turn_speed(360);
        app.update();
        assert_eq!(distances(&app), (81, 81));
        let speeds = app.world().resource::<TurnSpeeds>();
        assert_eq!(speeds.mouse, 3.0);
        assert!((speeds.stick - std::f32::consts::TAU).abs() < 1e-5);
    }
}

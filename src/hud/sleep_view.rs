//! What a player sees who sleeps (`specification/PLAYER.md`, Sleeping): the picture fades
//! to black and back to colour. It stands still while the in-game menu pauses the world.

use bevy::prelude::*;

use super::slot_focus::FOCUS_LAYER;
use crate::app_state::AppState;
use crate::player::local::LocalPlayer;
use crate::player::sleeping::Sleeping;

/// The dark over the picture.
#[derive(Component)]
struct Dark;

/// Shows the dark of sleep.
pub struct SleepViewPlugin;

impl Plugin for SleepViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), spawn_dark)
            .add_systems(Update, darken.run_if(in_state(AppState::InGame)));
    }
}

fn spawn_dark(mut commands: Commands) {
    commands.spawn((
        Dark,
        DespawnOnExit(AppState::InGame),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        // Over all of play and under the in-game menu.
        GlobalZIndex(FOCUS_LAYER.0 + 2),
        BackgroundColor(Color::NONE),
        Pickable::IGNORE,
    ));
}

fn darken(
    own: Option<Single<&Sleeping, With<LocalPlayer>>>,
    mut dark: Single<&mut BackgroundColor, With<Dark>>,
) {
    let darkness = own.map_or(0.0, |sleeping| sleeping.darkness());
    dark.set_if_neq(BackgroundColor(Color::BLACK.with_alpha(darkness)));
}

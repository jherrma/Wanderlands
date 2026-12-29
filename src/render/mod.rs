//! Drawing the world.

mod arrows;
pub mod block_light;
mod box_faces;
mod caves;
mod chunk_light;
pub mod clouds;
pub mod cracks;
pub mod creatures;
pub mod crossed_faces;
pub mod dropped;
pub mod falling;
mod field_of_view;
pub mod flat_world;
pub mod graphics;
mod held_light;
mod loose_light;
mod made_world;
mod merge;
mod players;
pub mod resolution;
pub mod shading;
pub mod shadow_reach;
pub mod sky;
pub mod sky_bodies;
pub mod steady_shadows;
pub mod sun;
#[cfg(test)]
mod test_cave;
pub mod underwater;
pub mod view_fog;

use bevy::prelude::*;

use crate::app_state::{AppState, moves_on};

/// Adds the light of the world, the colour of the sky and the sun and the
/// moon, which follow the time of day, and the look of creatures, of the other
/// players, of arrows and of falling blocks, and applies the graphics settings to
/// every 3D camera, in the menus too. The blocks need the world they are drawn
/// from, so the start adds them (`flat_world::FlatWorldPlugin`).
pub struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<flat_world::BlockLooks>()
            .add_plugins(block_light::BlockLightPlugin)
            .add_plugins(clouds::CloudLookPlugin)
            .add_plugins(field_of_view::FieldOfViewPlugin)
            .add_plugins(MaterialPlugin::<flat_world::OutOfDepthMaterial>::default())
            .add_plugins((
                sky_bodies::SkyBodiesPlugin,
                shadow_reach::ShadowReachPlugin,
                steady_shadows::SteadyShadowsPlugin,
            ))
            .add_systems(OnEnter(AppState::InGame), sun::spawn_world_light)
            // Before the light is laid on them, in the same frame.
            .init_resource::<creatures::CreatureModels>()
            .add_systems(
                Update,
                (
                    creatures::undress,
                    creatures::follow_bodies,
                    creatures::dress_creatures,
                    creatures::move_parts,
                    creatures::show_states,
                )
                    .chain()
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                (
                    players::dress_players,
                    players::move_players,
                    players::show_held,
                    players::show_states,
                )
                    .chain()
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(
                Update,
                (
                    graphics::apply_shadows,
                    graphics::apply_anti_aliasing,
                    resolution::draw_at_resolution,
                ),
            )
            .add_systems(
                Update,
                (
                    falling::draw_falling,
                    arrows::draw_arrows,
                    // While the game is paused no tick comes, and the light
                    // stands still.
                    sun::follow_the_sun.run_if(moves_on),
                    sky::follow_the_time_of_day,
                )
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

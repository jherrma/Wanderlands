//! The look of arrows ([`crate::creatures::arrows`]): each is drawn as a thin
//! shaft that points the way it flies, moving smoothly between the game's
//! ticks. One that sticks in a block is partly sunk into it.
//!
//! Placeholder: the arrow has no model yet (issue #267), so the shaft is plain.

use bevy::prelude::*;

use crate::creatures::arrows::Arrow;

use super::block_light::CreatureMaterial;
use super::creatures::matte;
use super::loose_light::LooseBlock;

/// The thickness and the length of the shaft, in blocks. No spec gives them.
const SHAFT: (f32, f32) = (0.0625, 0.75);
/// How far the shaft reaches ahead of the arrow's place, which is just outside
/// the block it sticks in, in blocks.
const AHEAD: f32 = 0.1875;
/// The brown of wood.
const COLOUR: Color = Color::srgb(0.45, 0.31, 0.18);

/// Marks an arrow that has its look.
#[derive(Component)]
pub(super) struct Drawn;

/// Where an arrow is drawn, `fraction` of the way from the last tick to this
/// one.
fn drawn_place(arrow: &Arrow, fraction: f32) -> Transform {
    // Mixing two equal places would make one at rest tremble by a rounding.
    let place = if arrow.before == arrow.place {
        arrow.place
    } else {
        arrow.before.lerp(arrow.place, fraction)
    };
    Transform::from_translation(place)
        .with_rotation(Quat::from_rotation_arc(Vec3::NEG_Z, arrow.direction))
}

/// The mesh and the material that all arrows share.
type SharedLook = (Mesh3d, MeshMaterial3d<CreatureMaterial>);

/// Moves every drawn arrow to where it is, and gives each new one its look.
pub(super) fn draw_arrows(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CreatureMaterial>>,
    mut shared: Local<Option<SharedLook>>,
    time: Res<Time<Fixed>>,
    new: Query<(Entity, &Arrow), Without<Drawn>>,
    mut drawn: Query<(&Arrow, &mut Transform), With<Drawn>>,
) {
    let fraction = time.overstep_fraction();
    for (arrow, mut place) in &mut drawn {
        place.set_if_neq(drawn_place(arrow, fraction));
    }
    for (entity, arrow) in &new {
        let (mesh, material) = shared.get_or_insert_with(|| {
            let (thick, long) = SHAFT;
            let material = matte(StandardMaterial::from(COLOUR));
            (
                Mesh3d(meshes.add(Cuboid::new(thick, thick, long))),
                MeshMaterial3d(materials.add(material)),
            )
        });
        commands
            .entity(entity)
            .insert((
                Drawn,
                // It shows the light of its place, which is never in a block.
                LooseBlock::with_middle(Vec3::ZERO),
                drawn_place(arrow, fraction),
                Visibility::default(),
            ))
            .with_child((
                mesh.clone(),
                material.clone(),
                Transform::from_xyz(0.0, 0.0, SHAFT.1 / 2.0 - AHEAD),
            ));
    }
}

#[cfg(test)]
mod tests {
    use bevy::asset::AssetPlugin;

    use super::*;
    use crate::creatures::arrows::{Flight, arrow};

    #[test]
    fn an_arrow_at_rest_is_drawn_in_one_place_all_the_time() {
        let place = Vec3::new(3.0, 70.0, -2.0);
        let flight = Flight {
            speed: 1.0,
            drop: 0.0,
        };
        let resting = arrow(place, Vec3::X, flight).map(|bundle| bundle.0);
        assert!(resting.is_some(), "there is an arrow");
        for step in 0..100 {
            let fraction = step as f32 / 100.0;
            let drawn = resting.as_ref().map(|arrow| drawn_place(arrow, fraction));
            let drawn = drawn.map(|drawn| drawn.translation);
            assert_eq!(drawn, Some(place), "{fraction} of a tick on");
        }
    }

    #[test]
    fn a_flying_arrow_is_drawn_on_its_way_between_two_ticks() {
        let before = Vec3::new(3.0, 70.0, -2.0);
        let flight = Flight {
            speed: 1.0,
            drop: 0.0,
        };
        let flying = arrow(before, Vec3::X, flight).map(|(mut arrow, _)| {
            arrow.place += Vec3::X;
            arrow
        });
        for (fraction, x) in [(0.0, 3.0), (0.25, 3.25), (0.5, 3.5)] {
            let drawn = flying.as_ref().map(|arrow| drawn_place(arrow, fraction));
            let drawn = drawn.map(|drawn| drawn.translation);
            assert!(
                drawn.is_some_and(|drawn| drawn.distance(Vec3::new(x, 70.0, -2.0)) < 1.0e-4),
                "{fraction} of a tick on: {drawn:?}"
            );
        }
    }

    #[test]
    fn an_arrow_is_drawn_pointing_the_way_it_flies() {
        // specification/MOBS.md, Archer: the player can see the arrow fly.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<CreatureMaterial>()
            .add_systems(Update, draw_arrows);
        let flight = Flight {
            speed: 1.0,
            drop: 0.0,
        };
        let from = Vec3::new(3.0, 70.0, -2.0);
        for way in [Vec3::X, Vec3::NEG_Y, Vec3::Z, Vec3::new(-1.0, 0.5, 2.0)] {
            let shot = app.world_mut().spawn_empty().id();
            if let Some(bundle) = arrow(from, way, flight) {
                app.world_mut().entity_mut(shot).insert(bundle);
            }
            app.update();
            let place = app.world().get::<Transform>(shot);
            assert_eq!(place.map(|place| place.translation), Some(from));
            assert!(
                place.is_some_and(|place| place.forward().dot(way.normalize()) > 0.999),
                "along {way}: {place:?}"
            );
            let parts = app.world().get::<Children>(shot).map_or(0, |all| all.len());
            assert!(parts > 0, "it has something to see");
        }
    }
}

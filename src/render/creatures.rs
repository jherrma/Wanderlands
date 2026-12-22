//! The look of creatures: each creature is drawn as the box its body fills,
//! with the texture of its kind on every face.

use bevy::prelude::*;

use crate::assets::lookup::AssetLookup;
use crate::creatures::Creature;
use crate::creatures::body::CreatureBody;
use crate::creatures::kinds::kind;

/// Gives every creature that has just appeared its look: a box the size of
/// its body, standing where it stands.
pub(super) fn dress_creatures(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    lookup: Res<AssetLookup>,
    creatures: Query<(Entity, &Creature, &CreatureBody), Added<Creature>>,
) {
    for (entity, creature, body) in &creatures {
        // A kind the game does not know shows the placeholder texture.
        let texture = kind(creature.kind)
            .map(|kind| kind.texture)
            .unwrap_or_default();
        let material = StandardMaterial {
            base_color_texture: Some(images.add(lookup.texture(texture))),
            perceptual_roughness: 1.0,
            ..default()
        };
        commands.entity(entity).insert((
            Mesh3d(meshes.add(Cuboid::new(body.width, body.height, body.width))),
            MeshMaterial3d(materials.add(material)),
            Transform::from_translation(body.centre()),
        ));
    }
}

/// Moves the look of every creature whose body moved, as a hit pushes it, to
/// where the body stands now.
pub(super) fn follow_bodies(
    mut creatures: Query<(&CreatureBody, &mut Transform), (With<Creature>, Changed<CreatureBody>)>,
) {
    for (body, mut look) in &mut creatures {
        look.translation = body.centre();
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::creatures::creature;
    use crate::creatures::kinds::PLACEHOLDER_CUBE;

    #[test]
    fn a_creature_that_is_pushed_is_seen_where_its_body_stands() {
        let mut world = World::new();
        let (kind, body, health) = creature(&PLACEHOLDER_CUBE, Vec3::new(4.5, 65.0, 0.5));
        let pushed = world.spawn((kind, body, health, Transform::default())).id();
        let _ = world.run_system_once(follow_bodies);
        let look = world.get::<Transform>(pushed).map(|look| look.translation);
        assert_eq!(look, Some(body.centre()));
    }
}

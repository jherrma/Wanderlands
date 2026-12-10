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

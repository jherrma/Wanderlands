//! The look of falling blocks: each is drawn as a block with its kind's
//! texture, moving down smoothly between the game's ticks
//! (`specification/FALLING-BLOCKS.md`, When a block falls).

use std::collections::HashSet;

use bevy::prelude::*;

use crate::app_state::AppState;
use crate::assets::lookup::AssetLookup;
use crate::blocks::breaking::texture;
use crate::falling::{FallingBlock, FallingBlocks};

use super::flat_world::DrawStores;

/// The drawn block of the falling block with this serial.
#[derive(Component)]
pub(super) struct FallingLook(u64);

/// Draws every falling block where it is between the last two ticks, gives
/// each new one its look and takes away the look of each that landed.
pub(super) fn draw_falling(
    mut commands: Commands,
    mut stores: DrawStores,
    lookup: Res<AssetLookup>,
    time: Res<Time<Fixed>>,
    falling: Option<Res<FallingBlocks>>,
    mut looks: Query<(Entity, &FallingLook, &mut Transform)>,
) {
    let fraction = time.overstep_fraction();
    let blocks = falling.as_deref().map_or(&[][..], |f| &f.blocks[..]);
    let centre = |block: &FallingBlock| {
        Vec3::new(
            block.column.x as f32 + 0.5,
            block.drawn_bottom(fraction) + 0.5,
            block.column.y as f32 + 0.5,
        )
    };
    let mut drawn = HashSet::new();
    for (entity, look, mut transform) in &mut looks {
        match blocks.iter().find(|block| block.serial == look.0) {
            Some(block) => {
                transform.translation = centre(block);
                drawn.insert(look.0);
            }
            None => commands.entity(entity).despawn(),
        }
    }
    for block in blocks.iter().filter(|block| !drawn.contains(&block.serial)) {
        // A kind without a texture shows the placeholder.
        let name = texture(&block.id).unwrap_or_default();
        let material = StandardMaterial {
            base_color_texture: Some(stores.images.add(lookup.texture(&name))),
            perceptual_roughness: 1.0,
            ..default()
        };
        commands.spawn((
            FallingLook(block.serial),
            DespawnOnExit(AppState::InGame),
            Mesh3d(stores.meshes.add(Cuboid::new(1.0, 1.0, 1.0))),
            MeshMaterial3d(stores.materials.add(material)),
            Transform::from_translation(centre(block)),
        ));
    }
}

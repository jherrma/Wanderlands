//! The look of falling blocks: each is drawn as a block with the look its
//! kind has when placed, moving down smoothly between the game's ticks
//! (`specification/FALLING-BLOCKS.md`, When a block falls).

use std::collections::{BTreeMap, HashSet};

use bevy::prelude::*;

use crate::app_state::AppState;
use crate::assets::lookup::AssetLookup;
use crate::falling::{FallingBlock, FallingBlocks};

use super::flat_world::{DrawStores, DrawnWorld, Faces, Look, block_faces, block_material};

/// The drawn block of the falling block with this serial.
#[derive(Component)]
pub(super) struct FallingLook(u64);

/// A drawn world of one block of a kind, standing alone at the origin: a
/// placed block of that kind with nothing touching it.
#[derive(Resource)]
struct Alone(String);

impl DrawnWorld for Alone {
    fn is_solid(&self, pos: IVec3) -> bool {
        pos == IVec3::ZERO
    }

    fn width(&self) -> i32 {
        1
    }

    fn highest_level(&self) -> i32 {
        0
    }

    fn block_id(&self, pos: IVec3) -> Option<String> {
        (pos == IVec3::ZERO).then(|| self.0.clone())
    }
}

/// The faces of a falling block of kind `id`, from its bottom corner: the
/// same faces, textures and texture coordinates as a placed block of that
/// kind that nothing touches.
fn falling_faces(id: &str) -> BTreeMap<Look, Faces> {
    block_faces(&Alone(id.to_owned()))
}

/// Where the bottom corner of a falling block is drawn, `fraction` of the
/// way from the last tick to this one.
fn drawn_corner(block: &FallingBlock, fraction: f32) -> Vec3 {
    Vec3::new(
        block.column.x as f32,
        block.drawn_bottom(fraction),
        block.column.y as f32,
    )
}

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
    let mut drawn = HashSet::new();
    for (entity, look, mut transform) in &mut looks {
        match blocks.iter().find(|block| block.serial == look.0) {
            Some(block) => {
                transform.translation = drawn_corner(block, fraction);
                drawn.insert(look.0);
            }
            None => commands.entity(entity).despawn(),
        }
    }
    for block in blocks.iter().filter(|block| !drawn.contains(&block.serial)) {
        let parts: Vec<_> = falling_faces(&block.id)
            .into_iter()
            .filter_map(|(look, faces)| match faces.mesh() {
                Ok(mesh) => Some((look, mesh)),
                Err(error) => {
                    error!(
                        "the mesh of falling {} could not be built: {error}",
                        look.id
                    );
                    None
                }
            })
            .collect();
        commands
            .spawn((
                FallingLook(block.serial),
                DespawnOnExit(AppState::InGame),
                Transform::from_translation(drawn_corner(block, fraction)),
                Visibility::default(),
            ))
            .with_children(|parent| {
                for (look, mesh) in parts {
                    let material =
                        block_material(&look, |name| stores.images.add(lookup.texture(name)));
                    parent.spawn((
                        Mesh3d(stores.meshes.add(mesh)),
                        MeshMaterial3d(stores.materials.add(material)),
                    ));
                }
            });
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::blocks::breaking::face_texture;
    use crate::render::flat_world::{CUBE_FACES, face_of, face_uvs};
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    const SAND: &str = "wanderlands:sand";
    const GRAVEL: &str = "wanderlands:gravel";

    /// One drawn face: the look it shows, its corners and its texture
    /// coordinates.
    type DrawnFace<'a> = (&'a Look, Vec<[f32; 3]>, Vec<[f32; 2]>);

    /// The face with outward direction `normal` of the falling faces, with
    /// the look it shows: its corners and texture coordinates.
    fn face(faces: &BTreeMap<Look, Faces>, normal: IVec3) -> Option<DrawnFace<'_>> {
        let normal = normal.as_vec3().to_array();
        faces.iter().find_map(|(look, faces)| {
            let at = faces.normals.iter().step_by(4).position(|n| *n == normal)?;
            let corners = faces.positions[at * 4..at * 4 + 4].to_vec();
            let uvs = faces.uvs[at * 4..at * 4 + 4].to_vec();
            Some((look, corners, uvs))
        })
    }

    #[test]
    fn falling_sand_and_gravel_show_every_face_of_their_placed_block() {
        // specification/FALLING-BLOCKS.md, When a block falls: the block
        // itself moves down; issue #269: it looks the same as the placed
        // block of its kind.
        for id in [SAND, GRAVEL] {
            let faces = falling_faces(id);
            for (normal, corners) in CUBE_FACES {
                let found = face(&faces, normal);
                assert!(
                    found.is_some(),
                    "falling {id} has no face with normal {normal}"
                );
                let Some((look, drawn, uvs)) = found else {
                    continue;
                };
                assert_eq!(look.id, id, "falling {id}, face {normal}: kind");
                assert_eq!(
                    look.texture,
                    face_texture(id, face_of(normal)),
                    "falling {id}, face {normal}: the texture of the placed block's face"
                );
                assert!(
                    look.texture.is_some(),
                    "falling {id} has a texture of its own, not the placeholder"
                );
                assert_eq!(drawn, corners, "falling {id}, face {normal}: corners");
                assert_eq!(
                    uvs,
                    face_uvs(corners, None),
                    "falling {id}, face {normal}: the texture the placed block's way round"
                );
            }
        }
    }

    #[test]
    fn a_falling_block_at_a_whole_level_covers_the_place_it_would_land_in() {
        // The falling block is drawn where a placed block at that level is.
        let place = IVec3::new(2, 5, -3);
        let block = FallingBlock::starting(0, SAND, place);
        let corner = drawn_corner(&block, 0.5);
        let faces = falling_faces(SAND);
        let corners: Vec<Vec3> = faces
            .values()
            .flat_map(|faces| faces.positions.iter())
            .map(|p| Vec3::from_array(*p) + corner)
            .collect();
        assert!(!corners.is_empty(), "the falling block has faces");
        let low = corners.iter().fold(Vec3::MAX, |a, b| a.min(*b));
        let high = corners.iter().fold(Vec3::MIN, |a, b| a.max(*b));
        assert_eq!(low, place.as_vec3(), "lowest corner");
        assert_eq!(high, (place + IVec3::ONE).as_vec3(), "highest corner");
    }
}

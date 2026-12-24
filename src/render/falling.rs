//! The look of falling blocks: each is drawn as a block with the look its
//! kind has when placed, moving down smoothly between the game's ticks
//! (`specification/FALLING-BLOCKS.md`, When a block falls).

use std::collections::{BTreeMap, HashSet};

use bevy::prelude::*;

use crate::app_state::AppState;
use crate::assets::lookup::AssetLookup;
use crate::blocks::breaking::item_face_texture;
use crate::blocks::def::Face;
use crate::blocks::state::BlockStates;
use crate::falling::{FallingBlock, FallingBlocks};
use crate::items::stack::ItemStack;
use crate::light::world::LitWorld;

use super::flat_world::{BlockLooks, DrawStores, DrawnWorld, Faces, Look, block_faces};
use super::loose_light::LooseBlock;

/// The drawn block of the falling block with this serial.
#[derive(Component)]
pub(super) struct FallingLook(u64);

/// A drawn world of one block of a kind in a state, standing alone at the
/// origin: a placed block of that kind with nothing touching it.
#[derive(Resource)]
struct Alone(String, BlockStates);

impl LitWorld for Alone {
    fn is_solid(&self, pos: IVec3) -> bool {
        pos == IVec3::ZERO
    }

    fn highest_level(&self) -> i32 {
        0
    }

    fn block_id(&self, pos: IVec3) -> Option<&str> {
        (pos == IVec3::ZERO).then_some(self.0.as_str())
    }
}

impl DrawnWorld for Alone {
    fn width(&self) -> i32 {
        1
    }

    fn texture(&self, pos: IVec3, face: Face) -> Option<String> {
        self.block_id(pos)
            .and_then(|id| item_face_texture(id, &self.1, face))
    }
}

/// The faces of a falling block of kind `id`, from its bottom corner: the
/// same faces, textures and texture coordinates as a placed block of that
/// kind that nothing touches.
pub(super) fn falling_faces(id: &str) -> BTreeMap<Look, Faces> {
    block_faces(&Alone(id.to_owned(), BlockStates::new()))
}

/// The faces of an item of `stack`'s kind and state lying on the ground,
/// from its bottom corner: a block of that kind whose faces show the
/// item's look, as logs and planks show their tree type.
pub(super) fn item_faces(stack: &ItemStack) -> BTreeMap<Look, Faces> {
    block_faces(&Alone(stack.id.clone(), stack.states.clone()))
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
    mut block_looks: ResMut<BlockLooks>,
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
                // Its place is its bottom corner.
                LooseBlock::with_middle(Vec3::splat(0.5)),
                DespawnOnExit(AppState::InGame),
                Transform::from_translation(drawn_corner(block, fraction)),
                Visibility::default(),
            ))
            .with_children(|parent| {
                for (look, mesh) in parts {
                    let material = block_looks.material(&look, &mut stores, &lookup);
                    material.put_on(&mut parent.spawn(Mesh3d(stores.meshes.add(mesh))), false);
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::breaking::face_texture;
    use crate::render::flat_world::{CUBE_FACES, face_of, face_uvs};

    const SAND: &str = "wanderlands:block:sand";
    const GRAVEL: &str = "wanderlands:block:gravel";

    /// One drawn face: the look it shows, its corners and its texture
    /// coordinates.
    type DrawnFace<'a> = (&'a Look, Vec<[f32; 3]>, Vec<[f32; 2]>);

    /// The face with outward direction `normal` of the falling faces, with
    /// the look it shows: its corners and texture coordinates.
    fn face(faces: &BTreeMap<Look, Faces>, normal: IVec3) -> Option<DrawnFace<'_>> {
        faces.iter().find_map(|(look, faces)| {
            let at = (0..faces.normals.len())
                .step_by(4)
                .position(|corner| faces.normal_at(corner) == normal)?;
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

    /// The textures the faces of a lying item of `stack` show.
    fn item_textures(stack: &ItemStack) -> std::collections::BTreeSet<Option<String>> {
        item_faces(stack)
            .into_keys()
            .map(|look| look.texture)
            .collect()
    }

    // specification/ITEMS.md, What an item is: items of one kind in
    // different states look different, also lying on the ground.
    #[test]
    fn lying_planks_show_the_look_of_their_tree_type() {
        use crate::blocks::state::tree_states;
        let planks = |tree: &str| {
            ItemStack::new("wanderlands:item:planks", 1).with_states(tree_states(tree))
        };
        let (oak, birch) = (
            item_textures(&planks("oak")),
            item_textures(&planks("birch")),
        );
        assert!(
            !oak.contains(&None) && !birch.contains(&None),
            "a look of their own"
        );
        assert_ne!(oak, birch);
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

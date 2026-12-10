//! The mesh of the flat test world, drawn again whenever its blocks change
//! (`specification/BLOCKS.md`, Rules for every block: breaking and placing
//! change the world for the player at once).

use std::collections::BTreeMap;
use std::marker::PhantomData;

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::app_state::AppState;
use crate::assets::lookup::AssetLookup;
use crate::blocks::breaking::texture;

/// What drawing needs of a flat world: which blocks are solid, the square
/// and the height that hold them, and the kind of each block. The render
/// area does not know which world that is: the world area implements this
/// for the world it shows.
pub trait DrawnWorld: Resource {
    /// Whether the block at `pos` is drawn.
    fn is_solid(&self, pos: IVec3) -> bool;
    /// The drawn square covers columns 0 to `width - 1` in both directions.
    fn width(&self) -> i32;
    /// The highest level that holds a block.
    fn highest_level(&self) -> i32;
    /// The full id of the block at `pos`; `None` for air.
    fn block_id(&self, pos: IVec3) -> Option<String>;
}

/// Draws the world `W` when the player enters it, and again whenever its
/// blocks change. The world area adds it for the world it shows.
pub struct FlatWorldPlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for FlatWorldPlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: DrawnWorld> Plugin for FlatWorldPlugin<W> {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), draw_flat_world::<W>)
            .add_systems(
                PostUpdate,
                draw_flat_world::<W>
                    .run_if(in_state(AppState::InGame))
                    .run_if(resource_changed::<W>),
            );
    }
}

/// A mesh of the drawn world.
#[derive(Component)]
struct WorldMesh;

fn draw_flat_world<W: DrawnWorld>(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    drawn: Query<Entity, With<WorldMesh>>,
    shown: Res<W>,
    lookup: Res<AssetLookup>,
) {
    for old in &drawn {
        commands.entity(old).despawn();
    }
    for (id, mesh) in block_meshes(&*shown) {
        // The block's rules name its texture; a kind without one shows the
        // placeholder.
        let name = texture(&id).unwrap_or_default();
        let material = StandardMaterial {
            base_color_texture: Some(images.add(lookup.texture(&name))),
            perceptual_roughness: 1.0,
            ..default()
        };
        match mesh {
            Ok(mesh) => {
                commands.spawn((
                    WorldMesh,
                    DespawnOnExit(AppState::InGame),
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(materials.add(material)),
                ));
            }
            Err(error) => error!("the mesh of {id} in the test world could not be built: {error}"),
        }
    }
}

/// The light of the world, while the player is in it.
pub(super) fn spawn_light(mut commands: Commands) {
    commands.spawn((
        DespawnOnExit(AppState::InGame),
        DirectionalLight {
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, 0.0).looking_to(Vec3::new(-0.4, -1.0, 0.3), Vec3::Y),
    ));
}

/// The six faces of a unit cube for the mesh: normal, then four corners in
/// counter-clockwise order seen from outside.
const CUBE_FACES: [(IVec3, [[f32; 3]; 4]); 6] = [
    (
        IVec3::X,
        [[1., 0., 0.], [1., 1., 0.], [1., 1., 1.], [1., 0., 1.]],
    ),
    (
        IVec3::NEG_X,
        [[0., 0., 1.], [0., 1., 1.], [0., 1., 0.], [0., 0., 0.]],
    ),
    (
        IVec3::Y,
        [[0., 1., 0.], [0., 1., 1.], [1., 1., 1.], [1., 1., 0.]],
    ),
    (
        IVec3::NEG_Y,
        [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.], [0., 0., 1.]],
    ),
    (
        IVec3::Z,
        [[1., 0., 1.], [1., 1., 1.], [0., 1., 1.], [0., 0., 1.]],
    ),
    (
        IVec3::NEG_Z,
        [[0., 0., 0.], [0., 1., 0.], [1., 1., 0.], [1., 0., 0.]],
    ),
];
/// The whole texture on every face, the right way round seen from outside:
/// across a face u runs to the viewer's right and v runs down.
const FACE_UVS: [[f32; 2]; 4] = [[1., 1.], [1., 0.], [0., 0.], [0., 1.]];

/// The faces of one block kind, ready to become a mesh.
#[derive(Default)]
struct Faces {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Faces {
    fn mesh(self) -> Result<Mesh, impl std::fmt::Display> {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .try_with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .and_then(|mesh| mesh.try_with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals))
        .and_then(|mesh| mesh.try_with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs))
        .and_then(|mesh| mesh.try_with_inserted_indices(Indices::U32(self.indices)))
    }
}

/// One mesh per block kind of the shown square, by the kind's full id, with
/// a face only where a block borders air or the edge of the square.
fn block_meshes(shown: &impl DrawnWorld) -> Vec<(String, Result<Mesh, impl std::fmt::Display>)> {
    block_faces(shown)
        .into_iter()
        .map(|(id, faces)| (id, faces.mesh()))
        .collect()
}

fn block_faces(shown: &impl DrawnWorld) -> BTreeMap<String, Faces> {
    let solid = |pos: IVec3| shown.is_solid(pos);
    let width = shown.width();
    let highest = shown.highest_level();
    let mut kinds: BTreeMap<String, Faces> = BTreeMap::new();

    for x in 0..width {
        for z in 0..width {
            for y in 0..=highest {
                let pos = IVec3::new(x, y, z);
                if !solid(pos) {
                    continue;
                }
                let Some(id) = shown.block_id(pos) else {
                    continue;
                };
                let faces = kinds.entry(id).or_default();
                for (normal, corners) in CUBE_FACES {
                    if solid(pos + normal) {
                        continue;
                    }
                    let Ok(first) = u32::try_from(faces.positions.len()) else {
                        continue;
                    };
                    for corner in corners {
                        faces.positions.push([
                            corner[0] + x as f32,
                            corner[1] + y as f32,
                            corner[2] + z as f32,
                        ]);
                        faces.normals.push(normal.as_vec3().to_array());
                    }
                    faces.uvs.extend(FACE_UVS);
                    faces.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
                }
            }
        }
    }
    kinds
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// A drawn world of a 2 by 2 square: one dirt block at (0, 0, 0) and,
    /// on top of it, one stone block.
    #[derive(Resource)]
    struct Pile;

    impl DrawnWorld for Pile {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn width(&self) -> i32 {
            2
        }

        fn highest_level(&self) -> i32 {
            1
        }

        fn block_id(&self, pos: IVec3) -> Option<String> {
            match (pos.x, pos.y, pos.z) {
                (0, 0, 0) => Some("wanderlands:dirt".to_owned()),
                (0, 1, 0) => Some("wanderlands:stone".to_owned()),
                _ => None,
            }
        }
    }

    #[test]
    fn each_block_kind_gets_the_faces_of_its_own_blocks() {
        let kinds = block_faces(&Pile);
        let faces = |id: &str| kinds.get(id).map_or(0, |faces| faces.positions.len() / 4);
        // Each block shows five faces: the sixth is covered by the other.
        assert_eq!(faces("wanderlands:dirt"), 5, "dirt");
        assert_eq!(faces("wanderlands:stone"), 5, "stone, above the surface");
    }

    #[test]
    fn every_face_shows_its_texture_the_right_way_round() {
        // From corner 1, u grows along corner 2 and v grows along corner 0.
        assert_eq!(FACE_UVS[1][1], FACE_UVS[2][1], "u runs from corner 1 to 2");
        assert_eq!(FACE_UVS[1][0], FACE_UVS[0][0], "v runs from corner 1 to 0");
        let du = FACE_UVS[2][0] - FACE_UVS[1][0];
        let dv = FACE_UVS[0][1] - FACE_UVS[1][1];
        for (normal, corners) in CUBE_FACES {
            let [c0, c1, c2, _] = corners.map(Vec3::from_array);
            let u_axis = (c2 - c1) / du;
            let v_axis = (c0 - c1) / dv;
            // Right (u) crossed with down (v) points into the face.
            assert!(
                u_axis.cross(v_axis).dot(normal.as_vec3()) < 0.0,
                "the texture is mirrored on the face with normal {normal}"
            );
        }
    }
}

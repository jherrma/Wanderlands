//! The mesh of the flat test world.

use std::marker::PhantomData;

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::app_state::AppState;
use crate::assets::lookup::AssetLookup;
use crate::blocks::def::block;

/// What drawing needs of a flat world made of one block kind: which blocks
/// are solid, the square and the height that hold them, and the kind. The
/// render area does not know which world that is: the world area implements
/// this for the world it shows.
pub trait DrawnWorld: Resource {
    /// Whether the block at `pos` is drawn.
    fn is_solid(&self, pos: IVec3) -> bool;
    /// The drawn square covers columns 0 to `width - 1` in both directions.
    fn width(&self) -> i32;
    /// The highest level that holds a block.
    fn surface(&self) -> i32;
    /// The full id of the block kind the world is made of.
    fn block_id(&self) -> Option<String>;
}

/// Draws the world `W` when the player enters it. The world area adds it for
/// the world it shows.
pub struct FlatWorldPlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for FlatWorldPlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: DrawnWorld> Plugin for FlatWorldPlugin<W> {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), spawn_flat_world::<W>);
    }
}

fn spawn_flat_world<W: DrawnWorld>(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    shown: Res<W>,
    lookup: Res<AssetLookup>,
) {
    // The block table names the texture of each kind; a kind without one
    // shows the placeholder.
    let texture = shown
        .block_id()
        .and_then(|id| block(&id))
        .and_then(|def| def.texture)
        .unwrap_or_default();
    let material = StandardMaterial {
        base_color_texture: Some(images.add(lookup.texture(texture))),
        perceptual_roughness: 1.0,
        ..default()
    };

    match block_mesh(&*shown) {
        Ok(mesh) => {
            commands.spawn((
                DespawnOnExit(AppState::InGame),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(materials.add(material)),
            ));
        }
        Err(error) => error!("the test world mesh could not be built: {error}"),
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

/// One mesh for the shown square, with a face only where a block borders air
/// or the edge of the square.
fn block_mesh(shown: &impl DrawnWorld) -> Result<Mesh, impl std::fmt::Display> {
    let solid = |pos: IVec3| shown.is_solid(pos);
    let width = shown.width();
    let surface = shown.surface();

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for x in 0..width {
        for z in 0..width {
            for y in 0..=surface {
                let pos = IVec3::new(x, y, z);
                if !solid(pos) {
                    continue;
                }
                for (normal, corners) in CUBE_FACES {
                    if solid(pos + normal) {
                        continue;
                    }
                    let Ok(first) = u32::try_from(positions.len()) else {
                        continue;
                    };
                    for corner in corners {
                        positions.push([
                            corner[0] + x as f32,
                            corner[1] + y as f32,
                            corner[2] + z as f32,
                        ]);
                        normals.push(normal.as_vec3().to_array());
                    }
                    uvs.extend(FACE_UVS);
                    indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
                }
            }
        }
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .try_with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .and_then(|mesh| mesh.try_with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals))
    .and_then(|mesh| mesh.try_with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs))
    .and_then(|mesh| mesh.try_with_inserted_indices(Indices::U32(indices)))
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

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

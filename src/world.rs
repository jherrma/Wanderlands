//! A flat, predefined test world made of one block kind.
//!
//! One block is a cube of 1 m (`specification/WORLD.md`, Scale); block
//! positions are integer levels, with level 0 at the bottom of the world
//! (`game-mechanics/WORLD.md`, World height).

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::{AppState, assets::AssetLookup};

/// The usual surface height, level 64 (`game-mechanics/WORLD.md`, World height).
const SURFACE_LEVEL: i32 = 64;
/// Chunk width in blocks (`game-mechanics/WORLD.md`, Chunks).
const CHUNK_WIDTH: i32 = 16;
/// How many chunks wide the shown square of the test world is. Placeholder:
/// no spec sets it; the view distance in the spec is not used by this sample.
const SHOWN_CHUNKS: i32 = 4;

/// The logical name of the grass block face texture (`assets`).
const GRASS_BLOCK_TEXTURE: &str = "wanderlands:block/grass_block";

/// What fills one block position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Block {
    Air,
    /// The grass block, id `wanderlands:grass_block` (`game-mechanics/BLOCKS.md`).
    GrassBlock,
}

/// A flat world: every position from level 0 up to and including `surface`
/// holds one block kind, every position above it is air.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlatWorld {
    /// The highest level that holds a block.
    pub surface: i32,
}

impl FlatWorld {
    /// The block at a position. Below level 0 there is no world, so air.
    pub fn block_at(&self, pos: IVec3) -> Block {
        if (0..=self.surface).contains(&pos.y) {
            Block::GrassBlock
        } else {
            Block::Air
        }
    }
}

/// The shown square of the flat world: the blocks that are drawn, and the
/// only blocks that stop the player. Beyond its edges there is nothing, and a
/// player who walks off falls.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownWorld {
    pub world: FlatWorld,
    /// The square covers columns 0 to `width - 1` in both directions.
    pub width: i32,
}

impl Default for ShownWorld {
    fn default() -> Self {
        Self {
            world: FlatWorld {
                surface: SURFACE_LEVEL,
            },
            width: CHUNK_WIDTH * SHOWN_CHUNKS,
        }
    }
}

impl ShownWorld {
    /// Whether the block at a position is drawn and stops the player.
    pub fn is_solid(&self, pos: IVec3) -> bool {
        (0..self.width).contains(&pos.x)
            && (0..self.width).contains(&pos.z)
            && self.world.block_at(pos) != Block::Air
    }

    /// Where the player starts: the feet in the middle of the square, on the
    /// top face of its surface.
    pub fn start_feet(&self) -> Vec3 {
        let middle = self.width as f32 / 2.0;
        Vec3::new(middle, (self.world.surface + 1) as f32, middle)
    }
}

pub struct FlatWorldPlugin;

impl Plugin for FlatWorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ShownWorld>()
            .add_systems(OnEnter(AppState::InGame), spawn_flat_world);
    }
}

fn spawn_flat_world(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    shown: Res<ShownWorld>,
    lookup: Res<AssetLookup>,
) {
    let material = StandardMaterial {
        base_color_texture: Some(images.add(lookup.texture(GRASS_BLOCK_TEXTURE))),
        perceptual_roughness: 1.0,
        ..default()
    };

    match block_mesh(&shown) {
        Ok(mesh) => {
            commands.spawn((
                DespawnOnExit(AppState::InGame),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(materials.add(material)),
            ));
        }
        Err(error) => error!("the test world mesh could not be built: {error}"),
    }

    commands.spawn((
        DespawnOnExit(AppState::InGame),
        DirectionalLight {
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, 0.0).looking_to(Vec3::new(-0.4, -1.0, 0.3), Vec3::Y),
    ));
}

/// The six faces of a unit cube: normal, then four corners in counter-clockwise
/// order seen from outside.
const FACES: [(IVec3, [[f32; 3]; 4]); 6] = [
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
fn block_mesh(shown: &ShownWorld) -> Result<Mesh, impl std::fmt::Display> {
    let solid = |pos: IVec3| shown.is_solid(pos);
    let ShownWorld { world, width } = *shown;

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for x in 0..width {
        for z in 0..width {
            for y in 0..=world.surface {
                let pos = IVec3::new(x, y, z);
                if !solid(pos) {
                    continue;
                }
                for (normal, corners) in FACES {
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
    use super::*;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// A few surfaces and columns, so the rule is checked away from one value.
    const SURFACES: [i32; 3] = [0, 5, 64];
    const COLUMNS: [(i32, i32); 4] = [(0, 0), (7, -3), (-12, 40), (1000, -1000)];

    #[test]
    fn every_face_shows_its_texture_the_right_way_round() {
        // From corner 1, u grows along corner 2 and v grows along corner 0.
        assert_eq!(FACE_UVS[1][1], FACE_UVS[2][1], "u runs from corner 1 to 2");
        assert_eq!(FACE_UVS[1][0], FACE_UVS[0][0], "v runs from corner 1 to 0");
        let du = FACE_UVS[2][0] - FACE_UVS[1][0];
        let dv = FACE_UVS[0][1] - FACE_UVS[1][1];
        for (normal, corners) in FACES {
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

    #[test]
    fn every_position_at_or_below_the_surface_is_a_grass_block() {
        for surface in SURFACES {
            let world = FlatWorld { surface };
            for (x, z) in COLUMNS {
                for y in 0..=surface {
                    assert_eq!(
                        world.block_at(IVec3::new(x, y, z)),
                        Block::GrassBlock,
                        "surface {surface}, position ({x}, {y}, {z}) is at or below the surface"
                    );
                }
            }
        }
    }

    #[test]
    fn every_position_above_the_surface_is_air() {
        for surface in SURFACES {
            let world = FlatWorld { surface };
            for (x, z) in COLUMNS {
                for y in surface + 1..=surface + 32 {
                    assert_eq!(
                        world.block_at(IVec3::new(x, y, z)),
                        Block::Air,
                        "surface {surface}, position ({x}, {y}, {z}) is above the surface"
                    );
                }
            }
        }
    }

    #[test]
    fn only_the_drawn_square_stops_the_player() {
        let shown = ShownWorld::default();
        let top = shown.world.surface;
        let last = shown.width - 1;
        for (x, z) in [(0, 0), (last, 0), (0, last), (last, last), (5, 9)] {
            assert!(
                shown.is_solid(IVec3::new(x, top, z)),
                "surface at ({x}, {z})"
            );
            assert!(shown.is_solid(IVec3::new(x, 0, z)), "bottom at ({x}, {z})");
            assert!(
                !shown.is_solid(IVec3::new(x, top + 1, z)),
                "air above ({x}, {z})"
            );
        }
        for (x, z) in [(-1, 0), (0, -1), (shown.width, 0), (0, shown.width)] {
            assert!(
                !shown.is_solid(IVec3::new(x, top, z)),
                "({x}, {z}) is outside the drawn square, so nothing is there"
            );
        }
    }

    #[test]
    fn the_player_starts_on_the_surface_inside_the_drawn_square() {
        // No spec sets the start of this test world; the test checks only
        // that the player starts standing on it, not inside a block.
        let shown = ShownWorld::default();
        let feet = shown.start_feet();
        let below = IVec3::new(
            feet.x.floor() as i32,
            feet.y as i32 - 1,
            feet.z.floor() as i32,
        );
        assert!(shown.is_solid(below), "a block is under the feet");
        assert_eq!(
            feet.y,
            (shown.world.surface + 1) as f32,
            "feet on the top face"
        );
        assert!(
            !shown.is_solid(below + IVec3::Y) && !shown.is_solid(below + IVec3::Y * 2),
            "the player's body is in the air"
        );
    }
}

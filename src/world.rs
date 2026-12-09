//! A flat, predefined test world made of one block kind.
//!
//! One block is a cube of 1 m (`specification/WORLD.md`, Scale); block
//! positions are integer levels, with level 0 at the bottom of the world
//! (`game-mechanics/WORLD.md`, World height).

use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::AppState;

/// The usual surface height, level 64 (`game-mechanics/WORLD.md`, World height).
const SURFACE_LEVEL: i32 = 64;
/// Chunk width in blocks (`game-mechanics/WORLD.md`, Chunks).
const CHUNK_WIDTH: i32 = 16;
/// How many chunks wide the shown square of the test world is. Placeholder:
/// no spec sets it; the view distance in the spec is not used by this sample.
const SHOWN_CHUNKS: i32 = 4;

/// The grass block face texture, 16 by 16 pixels (`game-mechanics/ART-STYLE.md`),
/// made by `scripts/make_block_textures.py`. It is built into the program,
/// so every target, the web included, has it without loading files.
const GRASS_BLOCK_PNG: &[u8] = include_bytes!("../assets/textures/blocks/grass_block.png");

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

pub struct FlatWorldPlugin;

impl Plugin for FlatWorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), spawn_flat_world);
    }
}

fn spawn_flat_world(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let world = FlatWorld {
        surface: SURFACE_LEVEL,
    };
    let width = CHUNK_WIDTH * SHOWN_CHUNKS;

    let material = match grass_block_texture() {
        Ok(image) => StandardMaterial {
            base_color_texture: Some(images.add(image)),
            perceptual_roughness: 1.0,
            ..default()
        },
        Err(error) => {
            warn!("placeholder block texture could not be read ({error}); using a plain colour");
            StandardMaterial {
                base_color: Color::srgb(0.35, 0.6, 0.25),
                perceptual_roughness: 1.0,
                ..default()
            }
        }
    };

    match block_mesh(&world, width) {
        Ok(mesh) => {
            commands.spawn((
                DespawnOnExit(AppState::InGame),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(materials.add(material)),
            ));
        }
        Err(error) => error!("the test world mesh could not be built: {error}"),
    }

    let centre = Vec3::new(width as f32 / 2.0, SURFACE_LEVEL as f32, width as f32 / 2.0);
    commands.spawn((
        DespawnOnExit(AppState::InGame),
        Camera3d::default(),
        Transform::from_xyz(-24.0, SURFACE_LEVEL as f32 + 32.0, -24.0).looking_at(centre, Vec3::Y),
    ));
    commands.spawn((
        DespawnOnExit(AppState::InGame),
        DirectionalLight {
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, 0.0).looking_to(Vec3::new(-0.4, -1.0, 0.3), Vec3::Y),
    ));
}

fn grass_block_texture() -> Result<Image, impl std::fmt::Display> {
    Image::from_buffer(
        GRASS_BLOCK_PNG,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::nearest(),
        RenderAssetUsages::RENDER_WORLD,
    )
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
/// The whole texture on every face.
const FACE_UVS: [[f32; 2]; 4] = [[0., 1.], [0., 0.], [1., 0.], [1., 1.]];

/// One mesh for a square of `width` by `width` columns of the world, with a
/// face only where a block borders air or the edge of the square.
fn block_mesh(world: &FlatWorld, width: i32) -> Result<Mesh, impl std::fmt::Display> {
    let solid = |pos: IVec3| {
        (0..width).contains(&pos.x)
            && (0..width).contains(&pos.z)
            && world.block_at(pos) != Block::Air
    };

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

    /// A few surfaces and columns, so the rule is checked away from one value.
    const SURFACES: [i32; 3] = [0, 5, 64];
    const COLUMNS: [(i32, i32); 4] = [(0, 0), (7, -3), (-12, 40), (1000, -1000)];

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
    fn the_placeholder_texture_is_16_by_16_pixels() {
        let size = grass_block_texture().map(|image| image.size());
        assert!(
            matches!(size, Ok(size) if size == UVec2::new(16, 16)),
            "game-mechanics/ART-STYLE.md: every block texture is 16 by 16 pixels per face"
        );
    }
}

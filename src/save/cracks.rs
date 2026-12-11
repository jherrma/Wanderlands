//! The cracks of a break: while the player breaks a block, the crack of the
//! stage the break has reached is drawn over every face of the block that
//! shows (`specification/BLOCKS.md`, Breaking rules: the player sees how far
//! a break has come; `game-mechanics/BREAKING-TIMES.md`, Break progress). The
//! stage comes from the player's breaking progress; when it ends, the cracks
//! go at once and the block shows its normal look.
//!
//! The cracks are the same pictures on every block kind: each stage is one
//! texture, asked for by its logical name through the asset lookup, laid
//! over the block's own faces with the same corners and the same texture
//! coordinates as those faces, a hair outside them so the faces do not cover
//! it.

use std::collections::HashMap;
use std::marker::PhantomData;

use bevy::prelude::*;

use super::flat_world::{CUBE_FACES, DrawnWorld, FACE_UVS, Faces, hidden};
use crate::app_state::AppState;
use crate::assets::lookup::AssetLookup;
use crate::player::breaking::BreakProgress;

/// How far the cracks sit outside the block's faces, in blocks, so the faces
/// do not cover them. Template value: the spec gives no number; this is far
/// below anything a player sees, and inside the block highlight's border.
const CRACK_GAP: f32 = 0.001;

/// The logical name of the texture of crack stage `stage`, 1 to
/// `BREAK_STAGES` (`blocks::times`).
pub fn crack_texture(stage: u32) -> String {
    format!("wanderlands:env/crack_{stage}")
}

/// Draws the cracks of the block the player breaks in the world `W`. The
/// world area adds it for the world the player plays in.
pub struct CracksPlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for CracksPlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: DrawnWorld> Plugin for CracksPlugin<W> {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            draw_cracks::<W>.run_if(in_state(AppState::InGame)),
        );
    }
}

/// The mesh of the cracks drawn in the world `W`.
#[derive(Component)]
struct Cracks<W: Resource>(PhantomData<fn() -> W>);

/// The look of a crack: its texture, blended over the face below it.
fn crack_material(texture: Handle<Image>) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(texture),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 1.0,
        ..default()
    }
}

/// What the cracks were last drawn for, and the look of each stage drawn so
/// far, made once.
#[derive(Default)]
struct Drawn {
    stage: Option<(IVec3, u32)>,
    looks: HashMap<u32, Handle<StandardMaterial>>,
}

#[allow(clippy::too_many_arguments)]
fn draw_cracks<W: DrawnWorld>(
    mut commands: Commands,
    progress: Option<Res<BreakProgress>>,
    shown: Res<W>,
    lookup: Res<AssetLookup>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    cracks: Query<Entity, With<Cracks<W>>>,
    mut drawn: Local<Drawn>,
) {
    let stage = progress.and_then(|progress| progress.stage());
    // Drawn again when the stage or the world changes, or when the cracks
    // went with the state they were drawn in.
    if stage == drawn.stage && !shown.is_changed() && stage.is_some() != cracks.is_empty() {
        return;
    }
    for old in &cracks {
        commands.entity(old).despawn();
    }
    drawn.stage = stage;
    let Some((block, stage)) = stage else {
        return;
    };
    let faces = crack_faces(&*shown, block);
    if faces.positions.is_empty() {
        return;
    }
    let look = drawn
        .looks
        .entry(stage)
        .or_insert_with(|| {
            let texture = images.add(lookup.texture(&crack_texture(stage)));
            materials.add(crack_material(texture))
        })
        .clone();
    match faces.mesh() {
        Ok(mesh) => {
            commands.spawn((
                Cracks::<W>(PhantomData),
                DespawnOnExit(AppState::InGame),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(look),
            ));
        }
        Err(error) => error!("the mesh of the cracks on {block} could not be built: {error}"),
    }
}

/// The faces of the cracks on `block`: one over each face of the block that
/// is drawn, just outside it, with the face's own texture coordinates. None
/// when no block is there.
fn crack_faces(shown: &impl DrawnWorld, block: IVec3) -> Faces {
    let mut faces = Faces::default();
    if !shown.is_solid(block) {
        return faces;
    }
    for (normal, corners) in CUBE_FACES {
        if hidden(shown, block, block + normal) {
            continue;
        }
        let Ok(first) = u32::try_from(faces.positions.len()) else {
            continue;
        };
        let out = normal.as_vec3() * CRACK_GAP;
        for corner in corners {
            let position = block.as_vec3() + Vec3::from_array(corner) + out;
            faces.positions.push(position.to_array());
            faces.normals.push(normal.as_vec3().to_array());
        }
        faces.uvs.extend(FACE_UVS);
        faces.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
    faces
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::blocks::times::BREAK_STAGES;
    use crate::faces::FACES;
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

    const STONE: IVec3 = IVec3::new(0, 1, 0);

    /// The outward normal of each face of `faces`.
    fn normals(faces: &Faces) -> Vec<IVec3> {
        faces
            .normals
            .iter()
            .step_by(4)
            .map(|normal| Vec3::from_array(*normal).as_ivec3())
            .collect()
    }

    #[test]
    fn the_cracks_cover_every_face_of_the_block_that_shows() {
        // The stone stands on dirt: its bottom is covered, its five other
        // faces show.
        let faces = crack_faces(&Pile, STONE);
        let mut expected: Vec<IVec3> = FACES.into_iter().filter(|f| *f != IVec3::NEG_Y).collect();
        let mut got = normals(&faces);
        expected.sort_by_key(|f| f.to_array());
        got.sort_by_key(|f| f.to_array());
        assert_eq!(got, expected);
        assert_eq!(faces.positions.len(), 5 * 4, "four corners per face");
        assert_eq!(faces.indices.len(), 5 * 6, "two triangles per face");
    }

    #[test]
    fn the_cracks_sit_just_outside_the_faces_they_cover() {
        let faces = crack_faces(&Pile, STONE);
        assert!(!faces.positions.is_empty(), "the stone shows faces");
        let centre = STONE.as_vec3() + Vec3::splat(0.5);
        for (position, normal) in faces.positions.iter().zip(&faces.normals) {
            let from_centre = Vec3::from_array(*position) - centre;
            let normal = Vec3::from_array(*normal);
            let out = from_centre.dot(normal);
            assert!(
                (out - (0.5 + CRACK_GAP)).abs() < 1.0e-5,
                "corner {position:?} is CRACK_GAP outside its face, got {out}"
            );
            let across = from_centre - normal * out;
            assert!(
                across.abs().max_element() <= 0.5 + 1.0e-5,
                "corner {position:?} is within the face"
            );
        }
    }

    #[test]
    fn the_cracks_use_the_texture_coordinates_of_the_block_faces() {
        // The same stages on every block: drawn over the block's own face.
        let faces = crack_faces(&Pile, STONE);
        assert!(!faces.uvs.is_empty(), "the stone shows faces");
        for face in faces.uvs.chunks(4) {
            assert_eq!(face, FACE_UVS);
        }
    }

    #[test]
    fn no_cracks_where_no_block_is() {
        assert!(crack_faces(&Pile, IVec3::new(1, 0, 1)).positions.is_empty());
    }

    #[test]
    fn each_stage_has_a_texture_of_its_own() {
        let names: Vec<String> = (1..=BREAK_STAGES).map(crack_texture).collect();
        for (i, name) in names.iter().enumerate() {
            assert!(name.starts_with("wanderlands:"), "{name} is a base asset");
            assert!(!names[..i].contains(name), "{name} is named twice");
        }
    }
}

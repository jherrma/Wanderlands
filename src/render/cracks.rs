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
//! it. They are lit as those faces are, by the light level of the place they
//! are in (`game-mechanics/LIGHT.md`, Light sources). A door breaks as one, so
//! both its halves show them, and so do both squares of a bed.

use std::collections::HashMap;
use std::marker::PhantomData;

use bevy::prelude::*;

use super::block_light::{BlockLight, BlockMaterial};
use super::box_faces::box_faces;
use super::chunk_light::{ChunkLight, Lit};
use super::flat_world::{
    CUBE_FACES, DrawStores, DrawnChunks, DrawnWorld, FACE_UVS, Faces, door_faces, hidden,
    pack_light, pack_normal,
};
use crate::app_state::AppState;
use crate::assets::lookup::AssetLookup;
use crate::blocks::kinds::door;
use crate::blocks::shape::is_built_of_boxes;
use crate::player::breaking::BreakProgress;
use crate::player::local::LocalPlayer;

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
/// start adds it for the world the player plays in.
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

/// The look of a crack: its texture, blended over the face below it and lit
/// as that face is.
fn crack_material(texture: Handle<Image>) -> BlockMaterial {
    BlockMaterial {
        base: StandardMaterial {
            base_color_texture: Some(texture),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            ..default()
        },
        extension: BlockLight::default(),
    }
}

/// What the cracks were last drawn for, and the look of each stage drawn so
/// far, made once.
#[derive(Default)]
struct Drawn {
    stage: Option<(IVec3, u32)>,
    /// The number for the light around the block
    /// ([`DrawnChunks::light_around`]).
    light: Option<u64>,
    looks: HashMap<u32, Handle<BlockMaterial>>,
}

#[allow(
    clippy::too_many_arguments,
    reason = "a system: each argument is one thing it reads or draws with"
)]
fn draw_cracks<W: DrawnWorld>(
    mut commands: Commands,
    progress: Option<Single<&BreakProgress, With<LocalPlayer>>>,
    shown: Res<W>,
    land: Res<DrawnChunks<W>>,
    lookup: Res<AssetLookup>,
    mut stores: DrawStores,
    cracks: Query<Entity, With<Cracks<W>>>,
    mut drawn: Local<Drawn>,
) {
    let stage = progress.and_then(|progress| progress.stage());
    let around = stage.and_then(|(block, _)| land.light_around(block));
    let mark = around.map(|(mark, _)| mark);
    // Drawn again when the stage, the world or the light around the block
    // changes, or when the cracks went with the state they were drawn in.
    if stage == drawn.stage
        && mark == drawn.light
        && !shown.is_changed()
        && stage.is_some() != cracks.is_empty()
    {
        return;
    }
    for old in &cracks {
        commands.entity(old).despawn();
    }
    drawn.stage = stage;
    drawn.light = mark;
    let Some((block, stage)) = stage else {
        return;
    };
    let faces = crack_faces(&*shown, block, around.and_then(|(_, light)| light));
    if faces.positions.is_empty() {
        return;
    }
    let look = drawn
        .looks
        .entry(stage)
        .or_insert_with(|| {
            let texture = stores.images.add(lookup.texture(&crack_texture(stage)));
            stores.blocks.add(crack_material(texture))
        })
        .clone();
    match faces.mesh() {
        Ok(mesh) => {
            commands.spawn((
                Cracks::<W>(PhantomData),
                DespawnOnExit(AppState::InGame),
                Mesh3d(stores.meshes.add(mesh)),
                MeshMaterial3d(look),
            ));
        }
        Err(error) => error!("the mesh of the cracks on {block} could not be built: {error}"),
    }
}

/// The faces of the cracks on `block`: one over each face of the block that
/// is drawn, just outside it, with the face's own texture coordinates and
/// lit as the face is by `light`, the light kept around the block's chunk.
/// On a door they lie on both halves, on a bed on both squares. None when no
/// block is there.
fn crack_faces(shown: &impl DrawnWorld, block: IVec3, light: Option<&ChunkLight>) -> Faces {
    let mut faces = Faces::default();
    if !shown.is_solid(block) {
        return faces;
    }
    if shown.block_id(block).is_some_and(is_built_of_boxes) {
        for block in std::iter::once(block).chain(shown.other_half_of_bed(block)) {
            for part in box_faces(&shown.block_boxes(block), 1.0) {
                let beside = block.saturating_add(part.normal);
                let covered = shown.is_solid(beside) && !shown.see_through(beside);
                if !(part.on_edge && covered) {
                    let lit = Lit::on_face(shown, block, part.normal, light);
                    add_crack(&mut faces, block, part.normal, part.corners, part.uvs, lit);
                }
            }
        }
        return faces;
    }
    if shown.block_id(block) == Some(door::ID) {
        let other = shown
            .door(block)
            .map(|door| block + door.to_other_half())
            .filter(|other| shown.door(*other).is_some());
        for half in std::iter::once(block).chain(other) {
            for (_, normal, corners) in door_faces(shown, half) {
                let lit = Lit::on_face(shown, half, normal, light);
                add_crack(&mut faces, half, normal, corners, FACE_UVS, lit);
            }
        }
        return faces;
    }
    // Snow is only as high as its layers.
    let size = Vec3::new(1.0, shown.top_height(block), 1.0);
    for (normal, corners) in CUBE_FACES {
        if hidden(shown, block, block + normal) {
            continue;
        }
        let corners = corners.map(|corner| Vec3::from_array(corner) * size);
        let lit = Lit::on_face(shown, block, normal, light);
        add_crack(&mut faces, block, normal, corners, FACE_UVS, lit);
    }
    faces
}

/// Adds the cracks over the face of `block` with the outward direction
/// `normal` and the `corners`, counted from the block's lowest corner, with
/// the face's own texture coordinates `uvs` and the light on it, `lit`.
fn add_crack(
    faces: &mut Faces,
    block: IVec3,
    normal: IVec3,
    corners: [Vec3; 4],
    uvs: [[f32; 2]; 4],
    lit: Lit,
) {
    let Ok(first) = u32::try_from(faces.positions.len()) else {
        return;
    };
    let out = normal.as_vec3() * CRACK_GAP;
    for corner in corners {
        let position = block.as_vec3() + corner + out;
        faces.positions.push(position.to_array());
        faces.normals.push(pack_normal(normal));
    }
    faces.uvs.extend(uvs);
    faces.push_light(pack_light(lit), 4);
    faces.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
}

#[cfg(test)]
mod tests {
    use crate::light::world::LitWorld;
    use std::collections::BTreeSet;
    use std::time::Duration;

    use bevy::mesh::VertexAttributeValues;

    use super::super::block_light::WaterMaterial;
    use super::super::flat_world::{FlatWorldPlugin, OutOfDepthMaterial, chunk_faces};
    use super::super::test_cave::{Cave, IN_ROOM, TORCH};
    use super::*;
    use crate::blocks::kinds::bed;
    use crate::blocks::kinds::chest::CHEST_ID;
    use crate::blocks::kinds::door::{Door, Half, Hinge};
    use crate::blocks::kinds::fence::FENCE_ID;
    use crate::blocks::kinds::snow::{MOST_LAYERS, SNOW_ID, layer_states};
    use crate::blocks::kinds::stairs::{Facing, Stairs};
    use crate::blocks::kinds::torch;
    use crate::blocks::times::BREAK_STAGES;
    use crate::faces::FACES;
    use crate::player::testing::give;
    use crate::world::streaming::MadeWorld;
    use crate::worldgen::WorldSeed;

    /// A drawn world of a 2 by 2 square: one dirt block at (0, 0, 0) and,
    /// on top of it, one stone block.
    #[derive(Resource)]
    struct Pile;

    impl LitWorld for Pile {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn highest_level(&self) -> i32 {
            1
        }

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            match (pos.x, pos.y, pos.z) {
                (0, 0, 0) => Some("wanderlands:block:dirt"),
                (0, 1, 0) => Some("wanderlands:block:stone"),
                _ => None,
            }
        }
    }

    impl DrawnWorld for Pile {
        fn width(&self) -> i32 {
            2
        }
    }

    const STONE: IVec3 = IVec3::new(0, 1, 0);

    /// The outward normal of each face of `faces`.
    fn normals(faces: &Faces) -> Vec<IVec3> {
        (0..faces.normals.len())
            .step_by(4)
            .map(|corner| faces.normal_at(corner))
            .collect()
    }

    #[test]
    fn the_cracks_cover_every_face_of_the_block_that_shows() {
        // The stone stands on dirt: its bottom is covered, its five other
        // faces show.
        let faces = crack_faces(&Pile, STONE, None);
        let mut expected: Vec<IVec3> = FACES.into_iter().filter(|f| *f != IVec3::NEG_Y).collect();
        let mut got = normals(&faces);
        expected.sort_by_key(|f| f.to_array());
        got.sort_by_key(|f| f.to_array());
        assert_eq!(got, expected);
        assert_eq!(faces.positions.len(), 5 * 4, "four corners per face");
        assert_eq!(faces.indices.len(), 5 * 6, "two triangles per face");
    }

    #[test]
    fn no_cracks_where_no_block_is() {
        let faces = crack_faces(&Pile, IVec3::new(1, 0, 1), None);
        assert!(faces.positions.is_empty());
    }

    const DIRT: &str = "wanderlands:block:dirt";

    /// The direction and the light of each corner of `faces`, each once.
    fn lights(faces: &Faces) -> BTreeSet<([i32; 3], [u16; 2])> {
        (0..faces.positions.len())
            .map(|corner| (faces.normal_at(corner).to_array(), faces.light_of(corner)))
            .collect()
    }

    #[test]
    fn the_cracks_are_lit_as_the_faces_they_lie_on() {
        // game-mechanics/LIGHT.md, Light sources: a face shows the light that
        // reaches it. In a closed cave none does, and the cracks are as dark
        // as the block; beside a torch they are as bright as it. The light is
        // the same where none is kept for the chunk. The door closes the
        // way to the back of the room: its side there is brighter than the
        // place before it.
        let doorway = IVec3::new(6, 1, 6);
        // In the roof of the room, stairs on top that close off the open sky.
        let under_stairs = IVec3::new(6, 3, 6);
        for (id, at) in [
            (DIRT, IN_ROOM),
            (Stairs::STONE_ID, IN_ROOM),
            (CHEST_ID, IN_ROOM),
            (FENCE_ID, IN_ROOM),
            (door::ID, doorway),
            (CHEST_ID, under_stairs),
        ] {
            for lamp in [false, true] {
                let mut cave = Cave::default();
                if at == doorway {
                    for (y, z) in (1..3).flat_map(|y| (4..10).map(move |z| (y, z))) {
                        cave.set(IVec3::new(at.x, y, z), DIRT);
                    }
                }
                cave.set(at, id);
                if at == under_stairs {
                    cave.set(at + IVec3::Y, Stairs::STONE_ID);
                }
                if lamp {
                    cave.set(TORCH, torch::ID);
                }
                let block: BTreeSet<_> = chunk_faces(&cave, IVec2::ZERO)
                    .iter()
                    .filter(|(look, _)| look.id == id)
                    .flat_map(|(_, faces)| lights(faces))
                    .collect();
                assert!(!block.is_empty(), "{id} is drawn");
                let lit = block.iter().any(|(_, [blocks, _])| *blocks > 0);
                assert_eq!(lit, lamp, "{id} is lit by the torch alone");
                let kept = ChunkLight::of(&cave, IVec2::ZERO);
                assert!(kept.is_some(), "the light is known");
                for light in [kept.as_ref(), None] {
                    let cracks = lights(&crack_faces(&cave, at, light));
                    let kept = light.is_some();
                    assert_eq!(cracks, block, "{id}, torch: {lamp}, kept: {kept}");
                }
            }
        }
    }

    /// Where a face lies: its direction, its corners and its texture
    /// coordinates, in ten-thousandths, and the light on its corners.
    type FacePlace = ([i32; 3], Vec<[i32; 3]>, Vec<[i32; 2]>, Vec<[u16; 2]>);

    /// Each face of `faces`, moved by `out` blocks to the side it faces.
    fn places(faces: &Faces, out: f32) -> BTreeSet<FacePlace> {
        let count = |number: f32| (number * 10_000.0).round() as i32;
        (0..faces.positions.len())
            .step_by(4)
            .map(|first| {
                let normal = faces.normal_at(first);
                let at = |corner: &[f32; 3]| {
                    (Vec3::from_array(*corner) + normal.as_vec3() * out)
                        .to_array()
                        .map(count)
                };
                let corners = first..first + 4;
                (
                    normal.to_array(),
                    faces.positions[corners.clone()].iter().map(at).collect(),
                    faces.uvs[corners.clone()]
                        .iter()
                        .map(|uv| uv.map(count))
                        .collect(),
                    corners.map(|corner| faces.light_of(corner)).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn the_cracks_lie_on_the_faces_of_a_door_and_of_thin_snow() {
        // game-mechanics/BREAKING-TIMES.md, Break progress: the crack is drawn
        // over the block. A door is a thin panel (game-mechanics/BLOCKS.md,
        // Blocks: shapes) and snow as high as its layers (Blocks: snow), so the
        // cracks lie there, not around the whole square.
        let mut world = MadeWorld::new(WorldSeed::chosen(1));
        world.make_chunk(IVec2::ZERO);
        let at = IVec3::new(8, 200, 8);
        let doors = [Half::Lower, Half::Upper].into_iter().flat_map(|half| {
            [false, true].map(|open| Door {
                facing: Facing::East,
                half,
                open,
                hinge: Hinge::Left,
            })
        });
        let snow = [1, 4, MOST_LAYERS].map(|layers| (SNOW_ID, layer_states(layers)));
        for (id, states) in doors.map(|door| (door::ID, door.states())).chain(snow) {
            assert_eq!(world.set_block_with_states(at, id, &states), Ok(()));
            let mut block = BTreeSet::new();
            for (look, faces) in chunk_faces(&world, IVec2::ZERO) {
                if look.id == id {
                    // Snow of the land lies far below.
                    let mut faces = places(&faces, CRACK_GAP);
                    faces.retain(|(_, corners, ..)| corners.iter().all(|at| at[1] >= 1_990_000));
                    block.extend(faces);
                }
            }
            assert!(block.len() >= 4, "{id} is drawn: {states:?}");
            let cracks = places(&crack_faces(&world, at, None), 0.0);
            assert_eq!(cracks, block, "{id} {states:?}");
        }
    }

    #[test]
    fn the_cracks_lie_on_both_halves_of_a_door() {
        // game-mechanics/BREAKING-TIMES.md, Break progress: whichever half the
        // player points at, both show the cracks, each lit as its own half: the
        // torch is beside the upper one. The door that stands on top of this
        // one shows none.
        let mut world = MadeWorld::new(WorldSeed::chosen(1));
        world.make_chunk(IVec2::ZERO);
        let at = IVec3::new(8, 200, 8);
        assert_eq!(world.set_block(at + IVec3::new(2, 1, 0), torch::ID), Ok(()));
        for open in [false, true] {
            for (y, half) in (at.y..).zip([Half::Lower, Half::Upper].repeat(2)) {
                let door = Door {
                    facing: Facing::East,
                    half,
                    open,
                    hinge: Hinge::Left,
                };
                let set = world.set_block_with_states(at.with_y(y), door::ID, &door.states());
                assert_eq!(set, Ok(()));
            }
            let mut door = BTreeSet::new();
            for (look, faces) in chunk_faces(&world, IVec2::ZERO) {
                if look.id == door::ID {
                    let mut faces = places(&faces, CRACK_GAP);
                    faces.retain(|(_, corners, ..)| corners.iter().all(|at| at[1] <= 2_020_010));
                    door.extend(faces);
                }
            }
            assert_eq!(door.len(), 4 + 5, "the sides of both halves and the top");
            for pointed in [at, at + IVec3::Y] {
                let cracks = crack_faces(&world, pointed, None);
                assert_eq!(cracks.positions.len(), door.len() * 4, "each face once");
                assert_eq!(places(&cracks, 0.0), door, "{pointed}, open: {open}");
            }
        }
    }

    #[test]
    fn the_cracks_lie_on_both_squares_of_a_bed() {
        // specification/BLOCKS.md, Bed: it is one block of two squares, so
        // whichever the player points at, both show the cracks. The bed that
        // follows it in the same line shows none. Only where the faces are is
        // compared: a crack keeps its own size on the low sides of the bed,
        // and the second bed changes the light.
        let mut world = MadeWorld::new(WorldSeed::chosen(1));
        world.make_chunk(IVec2::ZERO);
        let facing = Facing::East;
        let near = IVec3::new(4, 200, 8);
        let put = |world: &mut MadeWorld, from: IVec3| {
            for (pos, half) in [(from, bed::Half::Near), (from + IVec3::X, bed::Half::Far)] {
                let states = bed::Bed { facing, half }.states();
                assert_eq!(
                    world.set_block_with_states(pos, bed::BED.id, &states),
                    Ok(())
                );
            }
        };
        let corners = |faces: &Faces, out: f32| -> BTreeSet<_> {
            let places = places(faces, out).into_iter();
            places.map(|(side, corners, ..)| (side, corners)).collect()
        };
        put(&mut world, near);
        let mut drawn = BTreeSet::new();
        for (look, faces) in chunk_faces(&world, IVec2::ZERO) {
            if look.id == bed::BED.id {
                drawn.extend(corners(&faces, CRACK_GAP));
            }
        }
        assert!(drawn.len() >= 10, "both squares are drawn");
        put(&mut world, near + IVec3::X * 2);
        for pointed in [near, near + IVec3::X] {
            let cracks = corners(&crack_faces(&world, pointed, None), 0.0);
            assert_eq!(cracks, drawn, "{pointed}");
        }
    }

    #[test]
    fn in_the_open_no_light_is_kept_from_the_cracks() {
        // The highest block, on the ground above the room.
        let mut cave = Cave::default();
        let top = IVec3::new(6, 5, 6);
        cave.set(top, DIRT);
        let light = ChunkLight::of(&cave, IVec2::ZERO);
        let faces = crack_faces(&cave, top, light.as_ref());
        assert_eq!(faces.positions.len(), 5 * 4, "all sides but the bottom");
        assert!(lights(&faces).iter().all(|(_, light)| *light == [0, 0]));
    }

    /// The light from blocks on the brightest corner of the cracks drawn in
    /// `app`, as the lighting step of blocks reads it; `None` where there is
    /// not one mesh of cracks with the material of blocks.
    fn brightest_crack(app: &mut App) -> Option<u16> {
        let mut cracks = app
            .world_mut()
            .query_filtered::<(&Mesh3d, &MeshMaterial3d<BlockMaterial>), With<Cracks<Cave>>>();
        let (mesh, _) = cracks.single(app.world()).ok()?;
        let mesh = app.world().resource::<Assets<Mesh>>().get(&mesh.0)?;
        match mesh.attribute(Mesh::ATTRIBUTE_UV_1) {
            Some(VertexAttributeValues::Unorm16x2(lights)) => {
                lights.iter().map(|[blocks, _]| *blocks).max()
            }
            _ => None,
        }
    }

    #[test]
    fn the_cracks_follow_the_light_when_it_changes_during_the_break() {
        // A torch set beside the block while it is being broken lights the
        // cracks, though the stage stays as it is. The cracks are drawn before
        // the land here, so they see the new light only once the land has it.
        let mut cave = Cave::default();
        cave.set(IN_ROOM, DIRT);
        let mut progress = BreakProgress::default();
        for _ in 0..50 {
            progress.tick(true, Some(IN_ROOM), |_| Some(Duration::from_secs(5)));
        }
        assert!(progress.stage().is_some(), "a crack stage is reached");
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::state::app::StatesPlugin,
            AssetPlugin::default(),
        ))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_asset::<BlockMaterial>()
        .init_asset::<WaterMaterial>()
        .init_asset::<OutOfDepthMaterial>()
        .init_asset::<Image>()
        .init_resource::<AssetLookup>()
        .init_state::<AppState>()
        .insert_resource(cave)
        .add_plugins(FlatWorldPlugin::<Cave>::shown_in(AppState::MainMenu))
        .add_systems(PreUpdate, draw_cracks::<Cave>);
        give(&mut app, progress);
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(brightest_crack(&mut app), Some(0), "dark without a torch");
        app.world_mut().resource_mut::<Cave>().set(TORCH, torch::ID);
        for _ in 0..3 {
            app.update();
        }
        // The place before the side towards the torch is three blocks from it.
        let [lit, _] = pack_light(Lit {
            blocks: 14 - 3,
            lost: 0,
        });
        assert_eq!(brightest_crack(&mut app), Some(lit), "lit by the torch");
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

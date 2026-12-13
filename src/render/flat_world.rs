//! The mesh of the flat test world, drawn again whenever its blocks change
//! (`specification/BLOCKS.md`, Rules for every block: breaking and placing
//! change the world for the player at once).

use std::collections::{BTreeMap, HashMap};
use std::marker::PhantomData;

use bevy::{
    asset::RenderAssetUsages,
    ecs::system::SystemParam,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::app_state::AppState;
use crate::assets::lookup::AssetLookup;
use crate::blocks::breaking::{LAVA_ID, WATER_ID, face_texture};
use crate::blocks::def::Face;
use crate::blocks::kinds::leaves;
use crate::fire::FIRE_ID;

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
    /// The logical name of the texture `face` of the block at `pos` shows. By
    /// default the one its kind's rules name; a world that keeps a block's
    /// state, such as the tree type of a log, names the texture for that state.
    fn texture(&self, pos: IVec3, face: Face) -> Option<String> {
        self.block_id(pos).and_then(|id| face_texture(&id, face))
    }
    /// The texture of the face of the block at `pos` whose outward direction
    /// is `normal`, and the direction in the world that the texture's up-down
    /// must run along, where it must run one way, as the bark of a lying log
    /// runs the length of the log. By default the texture of
    /// [`DrawnWorld::texture`], drawn the face's own way round.
    fn face_look(&self, pos: IVec3, normal: IVec3) -> (Option<String>, Option<IVec3>) {
        (self.texture(pos, face_of(normal)), None)
    }
    /// Whether the faces behind the block at `pos` stay visible, as behind
    /// water and leaves. By default no block can be seen through.
    fn see_through(&self, _pos: IVec3) -> bool {
        false
    }
    /// The fluid level of the block at `pos`, if it holds a fluid with a
    /// level: 0 for still water or lava, more for flowing. By default no
    /// block has one.
    fn fluid_level(&self, _pos: IVec3) -> Option<u8> {
        None
    }
    /// The chunks that are drawn, each by its (x, z) in chunks. By default
    /// the chunks that cover the square of [`DrawnWorld::width`].
    fn drawn_chunks(&self) -> Vec<IVec2> {
        let side = (self.width().max(0) + CHUNK_SIDE - 1) / CHUNK_SIDE;
        (0..side)
            .flat_map(|z| (0..side).map(move |x| IVec2::new(x, z)))
            .collect()
    }
    /// A number that changes whenever a block the mesh of `chunk` shows
    /// changes, so that only changed chunks are drawn again. By default it
    /// never changes, and a chunk is drawn only when it first comes into
    /// view and whenever the world is drawn anew.
    fn chunk_stamp(&self, _chunk: IVec2) -> u64 {
        0
    }
    /// A level at or above the highest block of `chunk`. By default the
    /// highest level of the whole world.
    fn chunk_highest(&self, _chunk: IVec2) -> i32 {
        self.highest_level()
    }
}

/// The side of a chunk in blocks (`game-mechanics/WORLD.md`, Chunks): the
/// world is drawn one chunk at a time.
const CHUNK_SIDE: i32 = 16;

/// Draws the world `W` while the game is in one state: when the state is
/// entered, and again whenever the world's blocks change. The world area adds
/// it for each world it shows: the player's world in play, the example world
/// behind the main menu.
pub struct FlatWorldPlugin<W> {
    state: AppState,
    world: PhantomData<fn() -> W>,
}

impl<W> FlatWorldPlugin<W> {
    /// Draws `W` while the game is in `state`.
    pub fn shown_in(state: AppState) -> Self {
        Self {
            state,
            world: PhantomData,
        }
    }
}

/// The player's world, drawn during play.
impl<W> Default for FlatWorldPlugin<W> {
    fn default() -> Self {
        Self::shown_in(AppState::InGame)
    }
}

impl<W: DrawnWorld> Plugin for FlatWorldPlugin<W> {
    fn build(&self, app: &mut App) {
        app.insert_resource(DrawnIn::<W> {
            state: self.state,
            world: PhantomData,
        })
        .insert_resource(DrawnChunks::<W> {
            chunks: HashMap::new(),
            world: PhantomData,
        })
        .add_systems(OnEnter(self.state), draw_world_anew::<W>)
        .add_systems(
            PostUpdate,
            draw_flat_world::<W>
                .run_if(in_state(self.state))
                .run_if(resource_exists::<W>)
                .run_if(resource_changed::<W>),
        );
    }
}

/// The state in which the world `W` is drawn.
#[derive(Resource)]
struct DrawnIn<W: Resource> {
    state: AppState,
    world: PhantomData<fn() -> W>,
}

/// A mesh of the drawn world `W`.
#[derive(Component)]
struct WorldMesh<W: Resource>(PhantomData<fn() -> W>);

/// The chunks of the world `W` that are drawn, each with the stamp it was
/// drawn at and its meshes.
#[derive(Resource)]
struct DrawnChunks<W: Resource> {
    chunks: HashMap<IVec2, (u64, Vec<Entity>)>,
    world: PhantomData<fn() -> W>,
}

/// The tint of still water, which has no texture of its own yet.
/// Placeholder art: no spec or asset sets the look of water.
const WATER_TINT: Color = Color::srgba(0.2, 0.4, 0.8, 0.72);

/// The tint of flowing water: lighter than still water, so the two can be
/// told apart (`specification/FLUIDS.md`, Still water and flowing water).
/// Placeholder art.
const FLOWING_WATER_TINT: Color = Color::srgba(0.3, 0.52, 0.86, 0.64);

/// The tint of water that falls straight down: lighter again, so a falling
/// column stands out (issue #197). Placeholder art.
const FALLING_WATER_TINT: Color = Color::srgba(0.48, 0.66, 0.92, 0.58);

/// The fluid level of water that falls straight down
/// (`game-mechanics/FLUIDS.md`, Water).
const FALLING_WATER_LEVEL: u8 = 8;

/// The level of the last flowing water block on flat ground, the highest
/// level below the falling level (`game-mechanics/FLUIDS.md`, Water).
const LAST_FLOWING_WATER_LEVEL: u8 = 7;

/// The colour of still lava, and the glow it gives, which has no texture of
/// its own yet (issue #145). Placeholder art: no spec or asset sets the look
/// of lava; it glows because lava gives the brightest light.
const STILL_LAVA: Color = Color::srgb(0.85, 0.25, 0.02);

/// The colour of flowing lava: brighter and yellower than still lava, so the
/// two can be told apart (`specification/FLUIDS.md`, Lava). Placeholder art.
const FLOWING_LAVA: Color = Color::srgb(1.0, 0.6, 0.1);

/// The colour of fire, which has no texture of its own yet (issue #146).
/// Placeholder art.
const FIRE_TINT: Color = Color::srgba(1.0, 0.75, 0.2, 0.8);

/// The material a block shows: water is a clear tint, leaves let the light
/// through the gaps of their texture, every other block shows its texture.
pub(super) fn block_material(
    look: &Look,
    image: impl FnOnce(&str) -> Handle<Image>,
) -> StandardMaterial {
    if look.id == WATER_ID {
        let tint = match (look.falling, look.flowing) {
            (true, _) => FALLING_WATER_TINT,
            (false, true) => FLOWING_WATER_TINT,
            (false, false) => WATER_TINT,
        };
        return StandardMaterial {
            base_color: tint,
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.3,
            ..default()
        };
    }
    if look.id == LAVA_ID || look.id == FIRE_ID {
        let colour = match (look.id == FIRE_ID, look.flowing) {
            (true, _) => FIRE_TINT,
            (false, false) => STILL_LAVA,
            (false, true) => FLOWING_LAVA,
        };
        return StandardMaterial {
            base_color: colour,
            emissive: colour.to_linear(),
            unlit: true,
            alpha_mode: if look.id == FIRE_ID {
                AlphaMode::Blend
            } else {
                AlphaMode::Opaque
            },
            ..default()
        };
    }
    // A kind without a texture shows the placeholder.
    let name = look.texture.as_deref().unwrap_or_default();
    StandardMaterial {
        base_color_texture: Some(image(name)),
        perceptual_roughness: 1.0,
        alpha_mode: if look.id == leaves::ID {
            AlphaMode::Mask(0.5)
        } else {
            AlphaMode::Opaque
        },
        ..default()
    }
}

/// Where the meshes, materials and pictures of the drawn world are kept.
#[derive(SystemParam)]
pub(super) struct DrawStores<'w> {
    pub(super) meshes: ResMut<'w, Assets<Mesh>>,
    pub(super) materials: ResMut<'w, Assets<StandardMaterial>>,
    pub(super) images: ResMut<'w, Assets<Image>>,
}

/// Draws every chunk of the world `W` anew, as the state it is drawn in is
/// entered: the meshes of an earlier stay are gone.
fn draw_world_anew<W: DrawnWorld>(
    commands: Commands,
    stores: DrawStores,
    mut drawn: ResMut<DrawnChunks<W>>,
    shown: Option<Res<W>>,
    drawn_in: Res<DrawnIn<W>>,
    lookup: Res<AssetLookup>,
) {
    drawn.chunks.clear();
    if let Some(shown) = shown {
        draw_flat_world(commands, stores, drawn, shown, drawn_in, lookup);
    }
}

/// Draws the chunks of the world `W` that are new or whose stamp changed,
/// and takes away the meshes of the chunks that are no longer drawn.
fn draw_flat_world<W: DrawnWorld>(
    mut commands: Commands,
    mut stores: DrawStores,
    mut drawn: ResMut<DrawnChunks<W>>,
    shown: Res<W>,
    drawn_in: Res<DrawnIn<W>>,
    lookup: Res<AssetLookup>,
) {
    let wanted = shown.drawn_chunks();
    let gone: Vec<IVec2> = drawn
        .chunks
        .keys()
        .filter(|chunk| !wanted.contains(chunk))
        .copied()
        .collect();
    for chunk in gone {
        if let Some((_, meshes)) = drawn.chunks.remove(&chunk) {
            for mesh in meshes {
                commands.entity(mesh).try_despawn();
            }
        }
    }
    for chunk in wanted {
        let stamp = shown.chunk_stamp(chunk);
        if drawn
            .chunks
            .get(&chunk)
            .is_some_and(|(drawn_at, _)| *drawn_at == stamp)
        {
            continue;
        }
        if let Some((_, meshes)) = drawn.chunks.remove(&chunk) {
            for mesh in meshes {
                commands.entity(mesh).try_despawn();
            }
        }
        let mut meshes = Vec::new();
        for (look, faces) in chunk_faces(&*shown, chunk) {
            let material = block_material(&look, |name| stores.images.add(lookup.texture(name)));
            match faces.mesh() {
                Ok(mesh) => {
                    let entity = commands
                        .spawn((
                            WorldMesh::<W>(PhantomData),
                            DespawnOnExit(drawn_in.state),
                            Mesh3d(stores.meshes.add(mesh)),
                            MeshMaterial3d(stores.materials.add(material)),
                        ))
                        .id();
                    meshes.push(entity);
                }
                Err(error) => error!(
                    "the mesh of {} in the drawn world could not be built: {error}",
                    look.id
                ),
            }
        }
        drawn.chunks.insert(chunk, (stamp, meshes));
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
pub(super) const CUBE_FACES: [(IVec3, [[f32; 3]; 4]); 6] = [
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
/// Which face of a block has the outward normal `normal`.
pub fn face_of(normal: IVec3) -> Face {
    match normal.y {
        1 => Face::Top,
        -1 => Face::Bottom,
        _ => Face::Side,
    }
}

/// The whole texture on every face, the right way round seen from outside:
/// across a face u runs to the viewer's right and v runs down.
pub(super) const FACE_UVS: [[f32; 2]; 4] = [[1., 1.], [1., 0.], [0., 0.], [0., 1.]];

/// The texture coordinates of a face with these `corners` (as in
/// [`CUBE_FACES`]): [`FACE_UVS`], or, when the texture's up-down must run
/// `along` a direction in the world that is not the face's own, the texture
/// turned a quarter so that it does.
pub(super) fn face_uvs(corners: [[f32; 3]; 4], along: Option<IVec3>) -> [[f32; 2]; 4] {
    let Some(along) = along else {
        return FACE_UVS;
    };
    // v grows from corner 1 to corner 0 (see `FACE_UVS`).
    let [c0, c1, ..] = corners.map(Vec3::from_array);
    if (c0 - c1).dot(along.as_vec3()) != 0.0 {
        return FACE_UVS;
    }
    // A quarter turn: each corner takes the coordinates of the next one.
    [FACE_UVS[1], FACE_UVS[2], FACE_UVS[3], FACE_UVS[0]]
}

/// The faces of one block kind, ready to become a mesh.
#[derive(Default)]
pub(super) struct Faces {
    pub(super) positions: Vec<[f32; 3]>,
    pub(super) normals: Vec<[f32; 3]>,
    pub(super) uvs: Vec<[f32; 2]>,
    pub(super) indices: Vec<u32>,
}

impl Faces {
    pub(super) fn mesh(self) -> Result<Mesh, impl std::fmt::Display> {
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

/// How a block face looks: its kind's full id, the texture it shows,
/// whether it is a flowing fluid rather than a still one, and whether it is
/// water that falls straight down.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Look {
    pub(super) id: String,
    pub(super) texture: Option<String>,
    pub(super) flowing: bool,
    pub(super) falling: bool,
}

/// Whether the block at `pos` is water.
fn is_water(shown: &impl DrawnWorld, pos: IVec3) -> bool {
    shown.block_id(pos).as_deref() == Some(WATER_ID)
}

/// How high the water at `pos` reaches within its block, from 0 to 1, or
/// `None` where there is no water. Still water, falling water and water
/// under water fill their block; flowing water is shallower the higher its
/// level, the farther it is from its still water.
fn water_height(shown: &impl DrawnWorld, pos: IVec3) -> Option<f32> {
    if !is_water(shown, pos) {
        return None;
    }
    if is_water(shown, pos + IVec3::Y) {
        return Some(1.0);
    }
    Some(match shown.fluid_level(pos) {
        Some(level) if (1..=LAST_FLOWING_WATER_LEVEL).contains(&level) => {
            f32::from(LAST_FLOWING_WATER_LEVEL + 1 - level)
                / f32::from(LAST_FLOWING_WATER_LEVEL + 1)
        }
        _ => 1.0,
    })
}

/// How high the top corner of the water block at `pos` reaches at the
/// corner `corner_x`, `corner_z` (each 0 or 1): the mean height of the water
/// of the four blocks that share the corner. So the top of flowing water
/// slopes down the way it flows, and two water blocks side by side meet
/// without a gap.
fn water_corner(shown: &impl DrawnWorld, pos: IVec3, corner_x: i32, corner_z: i32) -> f32 {
    if is_water(shown, pos + IVec3::Y) {
        return 1.0;
    }
    let mut sum = 0.0;
    let mut count = 0.0;
    for dx in [corner_x - 1, corner_x] {
        for dz in [corner_z - 1, corner_z] {
            if let Some(height) = water_height(shown, pos + IVec3::new(dx, 0, dz)) {
                sum += height;
                count += 1.0;
            }
        }
    }
    if count > 0.0 { sum / count } else { 1.0 }
}

/// Whether the face of the block at `pos` that touches `beside` is hidden: a
/// block hides it, unless that block can be seen through and is of another
/// kind (water does not hide the ground under it, but does hide water).
pub(super) fn hidden(shown: &impl DrawnWorld, pos: IVec3, beside: IVec3) -> bool {
    shown.is_solid(beside)
        && (!shown.see_through(beside) || shown.block_id(beside) == shown.block_id(pos))
}

/// The faces of the shown square, by look, with a face only where a block
/// borders air, the edge of the square or a block it can be seen through.
pub(super) fn block_faces(shown: &impl DrawnWorld) -> BTreeMap<Look, Faces> {
    let width = shown.width();
    faces_in(shown, 0..width, 0..width, shown.highest_level())
}

/// The faces of the blocks of one chunk, by look, as [`block_faces`] gives
/// them.
pub(super) fn chunk_faces(shown: &impl DrawnWorld, chunk: IVec2) -> BTreeMap<Look, Faces> {
    let Some(corner) = chunk
        .x
        .checked_mul(CHUNK_SIDE)
        .zip(chunk.y.checked_mul(CHUNK_SIDE))
    else {
        return BTreeMap::new();
    };
    let xs = corner.0..corner.0.saturating_add(CHUNK_SIDE);
    let zs = corner.1..corner.1.saturating_add(CHUNK_SIDE);
    faces_in(shown, xs, zs, shown.chunk_highest(chunk))
}

fn faces_in(
    shown: &impl DrawnWorld,
    xs: std::ops::Range<i32>,
    zs: std::ops::Range<i32>,
    highest: i32,
) -> BTreeMap<Look, Faces> {
    let solid = |pos: IVec3| shown.is_solid(pos);
    let mut kinds: BTreeMap<Look, Faces> = BTreeMap::new();

    for x in xs {
        for z in zs.clone() {
            for y in 0..=highest {
                let pos = IVec3::new(x, y, z);
                if !solid(pos) {
                    continue;
                }
                let Some(id) = shown.block_id(pos) else {
                    continue;
                };
                let level = shown.fluid_level(pos);
                let water = id == WATER_ID;
                let falling = water && level == Some(FALLING_WATER_LEVEL);
                let flowing = !falling && level.is_some_and(|level| level > 0);
                // The top corners of water, lowered to the height of the
                // water there.
                let tops = water.then(|| {
                    [[0, 0], [0, 1], [1, 0], [1, 1]]
                        .map(|[cx, cz]| water_corner(shown, pos, cx, cz))
                });
                for (normal, corners) in CUBE_FACES {
                    // Between two water blocks, one above the other, the
                    // surface stays, so deeper water looks darker
                    // (`specification/FLUIDS.md`, Water and the world).
                    let water_layer = water && normal == IVec3::Y && is_water(shown, pos + normal);
                    if hidden(shown, pos, pos + normal) && !water_layer {
                        continue;
                    }
                    let (texture, along) = shown.face_look(pos, normal);
                    let faces = kinds
                        .entry(Look {
                            id: id.clone(),
                            texture,
                            flowing,
                            falling,
                        })
                        .or_default();
                    let Ok(first) = u32::try_from(faces.positions.len()) else {
                        continue;
                    };
                    for corner in corners {
                        let height = match tops {
                            Some(tops) if corner[1] == 1.0 => {
                                let index = usize::from(corner[0] == 1.0) * 2
                                    + usize::from(corner[2] == 1.0);
                                tops[index]
                            }
                            _ => corner[1],
                        };
                        faces.positions.push([
                            corner[0] + x as f32,
                            height + y as f32,
                            corner[2] + z as f32,
                        ]);
                        faces.normals.push(normal.as_vec3().to_array());
                    }
                    faces.uvs.extend(face_uvs(corners, along));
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
    fn a_chunk_shows_the_faces_of_its_own_blocks_only() {
        // Pile lies within the first chunk: that chunk shows all of it, the
        // next chunk nothing.
        assert!(Pile.width() <= CHUNK_SIDE);
        let whole = block_faces(&Pile);
        let first = chunk_faces(&Pile, IVec2::ZERO);
        assert_eq!(
            first.keys().collect::<Vec<_>>(),
            whole.keys().collect::<Vec<_>>()
        );
        for (look, faces) in &whole {
            assert_eq!(first[look].positions, faces.positions, "{look:?}");
        }
        assert!(chunk_faces(&Pile, IVec2::X).is_empty());
        assert_eq!(Pile.drawn_chunks(), vec![IVec2::ZERO]);
    }

    #[test]
    fn each_block_kind_gets_the_faces_of_its_own_blocks() {
        let kinds = block_faces(&Pile);
        let faces = |id: &str| {
            kinds
                .iter()
                .filter(|(look, _)| look.id == id)
                .map(|(_, faces)| faces.positions.len() / 4)
                .sum::<usize>()
        };
        // Each block shows five faces: the sixth is covered by the other.
        assert_eq!(faces("wanderlands:dirt"), 5, "dirt");
        assert_eq!(faces("wanderlands:stone"), 5, "stone, above the surface");
    }

    /// A drawn world of a 2 by 1 square: dirt at (0, 0, 0) and (1, 0, 0),
    /// with two water blocks on top of them.
    #[derive(Resource)]
    struct Pond;

    impl DrawnWorld for Pond {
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
                (0..=1, 0, 0) => Some("wanderlands:dirt".to_owned()),
                (0..=1, 1, 0) => Some(WATER_ID.to_owned()),
                _ => None,
            }
        }

        fn see_through(&self, pos: IVec3) -> bool {
            self.block_id(pos).as_deref() == Some(WATER_ID)
        }
    }

    #[test]
    fn the_ground_shows_through_water_but_water_hides_water() {
        let kinds = block_faces(&Pond);
        let faces = |id: &str| {
            kinds
                .iter()
                .filter(|(look, _)| look.id == id)
                .map(|(_, faces)| faces.positions.len() / 4)
                .sum::<usize>()
        };
        // Each dirt block hides one side of the other; its top stays, under the water.
        assert_eq!(
            faces("wanderlands:dirt"),
            10,
            "dirt, its top under water included"
        );
        // Each water block hides one side of the other and shows no bottom on the dirt.
        assert_eq!(
            faces(WATER_ID),
            8,
            "water, without the face between the two"
        );
    }

    /// A drawn world of one grass block standing alone.
    #[derive(Resource)]
    struct Tuft;

    impl DrawnWorld for Tuft {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn width(&self) -> i32 {
            1
        }

        fn highest_level(&self) -> i32 {
            0
        }

        fn block_id(&self, pos: IVec3) -> Option<String> {
            (pos == IVec3::ZERO).then(|| "wanderlands:grass_block".to_owned())
        }
    }

    #[test]
    fn a_grass_block_shows_grass_on_top_dirt_below_and_its_side_on_the_sides() {
        // Issue #394: the faces of one block show the texture of their face.
        let kinds = block_faces(&Tuft);
        let normals = |texture: &str| -> Vec<[f32; 3]> {
            kinds
                .iter()
                .filter(|(look, _)| look.texture.as_deref() == Some(texture))
                .flat_map(|(_, faces)| faces.normals.iter().step_by(4).copied())
                .collect()
        };
        assert_eq!(
            normals("wanderlands:block/grass_block"),
            [[0., 1., 0.]],
            "top"
        );
        assert_eq!(normals("wanderlands:block/dirt"), [[0., -1., 0.]], "bottom");
        let sides = normals("wanderlands:block/grass_block_side");
        assert_eq!(sides.len(), 4, "four sides");
        assert!(sides.iter().all(|n| n[1] == 0.0), "only upright faces");
    }

    /// The direction in the world in which v grows across a face drawn
    /// with these corners and texture coordinates.
    fn v_direction(corners: [[f32; 3]; 4], uvs: [[f32; 2]; 4]) -> Vec3 {
        // Two neighbouring corners with the same u differ only in v.
        (0..4)
            .map(|i| (i, (i + 1) % 4))
            .find(|&(a, b)| uvs[a][0] == uvs[b][0])
            .map(|(a, b)| {
                (Vec3::from_array(corners[b]) - Vec3::from_array(corners[a]))
                    * (uvs[b][1] - uvs[a][1]).signum()
            })
            .unwrap_or(Vec3::ZERO)
    }

    #[test]
    fn a_texture_that_must_run_along_a_direction_runs_along_it_on_every_face() {
        // specification/BLOCKS.md, Trees, Log orientation: the bark runs the
        // length of the log, whichever way the log lies.
        for (normal, corners) in CUBE_FACES {
            for along in [IVec3::X, IVec3::Y, IVec3::Z] {
                if along.dot(normal) != 0 {
                    continue;
                }
                let v = v_direction(corners, face_uvs(corners, Some(along)));
                assert!(
                    v.cross(along.as_vec3()).length() < 1e-6 && v.length() > 0.5,
                    "face {normal}: the texture runs along {v}, not {along}"
                );
            }
        }
    }

    #[test]
    fn a_face_with_no_direction_keeps_its_own_way_round() {
        for (_, corners) in CUBE_FACES {
            assert_eq!(face_uvs(corners, None), FACE_UVS);
        }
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
    /// A drawn world of a 2 by 1 square: still lava at (0, 0, 0) and flowing
    /// lava, level 2, at (1, 0, 0).
    #[derive(Resource)]
    struct LavaRun;

    impl DrawnWorld for LavaRun {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn width(&self) -> i32 {
            2
        }

        fn highest_level(&self) -> i32 {
            0
        }

        fn block_id(&self, pos: IVec3) -> Option<String> {
            (pos.y == 0 && pos.z == 0 && (0..=1).contains(&pos.x)).then(|| LAVA_ID.to_owned())
        }

        fn fluid_level(&self, pos: IVec3) -> Option<u8> {
            self.block_id(pos).map(|_| if pos.x == 0 { 0 } else { 2 })
        }
    }

    #[test]
    fn still_lava_flowing_lava_and_water_look_different() {
        // specification/FLUIDS.md, Lava: still and flowing lava can be told
        // apart by looking; issue #212: and both apart from water.
        let looks: Vec<Look> = block_faces(&LavaRun).into_keys().collect();
        let colour = |look: &Look| block_material(look, |_| Handle::default()).base_color;
        let of = |flowing: bool| -> Vec<Color> {
            looks
                .iter()
                .filter(|look| look.flowing == flowing)
                .map(colour)
                .collect()
        };
        let (still, flowing) = (of(false), of(true));
        assert_eq!(
            (still.len(), flowing.len()),
            (1, 1),
            "one look each: {looks:?}"
        );
        let water = Look {
            id: WATER_ID.to_owned(),
            texture: None,
            flowing: false,
            falling: false,
        };
        let water = colour(&water);
        assert_ne!(still[0], flowing[0], "still and flowing lava");
        assert_ne!(still[0], water, "still lava and water");
        assert_ne!(flowing[0], water, "flowing lava and water");
    }

    /// A drawn world of a dirt floor at level 0 and water above it: each
    /// water block with its level (`None` for water world generation made).
    #[derive(Resource)]
    struct Waters(std::collections::HashMap<IVec3, Option<u8>>);

    impl Waters {
        fn of(water: &[(IVec3, Option<u8>)]) -> Self {
            Self(water.iter().copied().collect())
        }
    }

    impl DrawnWorld for Waters {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn width(&self) -> i32 {
            12
        }

        fn highest_level(&self) -> i32 {
            6
        }

        fn block_id(&self, pos: IVec3) -> Option<String> {
            if pos.y == 0 {
                return Some("wanderlands:dirt".to_owned());
            }
            self.0.contains_key(&pos).then(|| WATER_ID.to_owned())
        }

        fn see_through(&self, pos: IVec3) -> bool {
            self.0.contains_key(&pos)
        }

        fn fluid_level(&self, pos: IVec3) -> Option<u8> {
            self.0.get(&pos).copied().flatten()
        }
    }

    /// The upward water faces of `world`, each as its four corners.
    fn water_tops(world: &impl DrawnWorld) -> Vec<[Vec3; 4]> {
        block_faces(world)
            .into_iter()
            .filter(|(look, _)| look.id == WATER_ID)
            .flat_map(|(_, faces)| {
                (0..faces.positions.len() / 4)
                    .filter(|&i| faces.normals[i * 4] == [0., 1., 0.])
                    .map(|i| [0, 1, 2, 3].map(|c| Vec3::from_array(faces.positions[i * 4 + c])))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// The upward water faces over the column at `x`, `z`.
    fn tops_over(world: &impl DrawnWorld, x: i32, z: i32) -> Vec<[Vec3; 4]> {
        water_tops(world)
            .into_iter()
            .filter(|corners| {
                let middle = corners.iter().copied().sum::<Vec3>() / 4.0;
                middle.x.floor() as i32 == x && middle.z.floor() as i32 == z
            })
            .collect()
    }

    /// The mean height of the corners of `corners`.
    fn mean_height(corners: &[Vec3; 4]) -> f32 {
        corners.iter().map(|c| c.y).sum::<f32>() / 4.0
    }

    #[test]
    fn still_flowing_and_falling_water_each_look_different() {
        // specification/FLUIDS.md, Still water and flowing water; issue #197:
        // still water, flowing water and a falling column look different.
        let world = Waters::of(&[
            (IVec3::new(0, 1, 0), None),
            (IVec3::new(1, 1, 0), Some(1)),
            (IVec3::new(4, 1, 4), Some(8)),
        ]);
        let colours: Vec<Color> = block_faces(&world)
            .into_keys()
            .filter(|look| look.id == WATER_ID)
            .map(|look| block_material(&look, |_| Handle::default()).base_color)
            .collect();
        assert_eq!(colours.len(), 3, "one look per form: {colours:?}");
        assert_ne!(colours[0], colours[1]);
        assert_ne!(colours[0], colours[2]);
        assert_ne!(colours[1], colours[2]);
    }

    #[test]
    fn flowing_water_is_shallower_the_farther_it_is_from_its_still_water() {
        // game-mechanics/FLUIDS.md, Water: one level more for each block.
        let mut row = vec![(IVec3::new(0, 1, 0), None)];
        row.extend((1..=7).map(|x| (IVec3::new(x, 1, 0), Some(x as u8))));
        let world = Waters::of(&row);
        let heights: Vec<f32> = (0..=7)
            .map(|x| {
                let tops = tops_over(&world, x, 0);
                assert_eq!(tops.len(), 1, "one top over x {x}");
                mean_height(&tops[0])
            })
            .collect();
        for pair in heights.windows(2) {
            assert!(pair[1] < pair[0], "lower farther away: {heights:?}");
        }
        assert!(
            heights[7] > 1.0,
            "the last block still holds water: {heights:?}"
        );
    }

    #[test]
    fn the_top_of_flowing_water_slopes_down_the_way_it_flows() {
        // Issue #197: flowing water shows which way it moves. It flows along
        // +X here, away from its still water at x = 0.
        let mut row = vec![(IVec3::new(0, 1, 0), None)];
        row.extend((1..=4).map(|x| (IVec3::new(x, 1, 0), Some(x as u8))));
        let world = Waters::of(&row);
        let tops = tops_over(&world, 2, 0);
        let corners = &tops[0];
        let near: f32 = corners.iter().filter(|c| c.x == 2.0).map(|c| c.y).sum();
        let far: f32 = corners.iter().filter(|c| c.x == 3.0).map(|c| c.y).sum();
        assert!(near > far, "higher toward the still water: {corners:?}");
    }

    #[test]
    fn looking_down_deep_water_crosses_more_water_than_shallow_water() {
        // specification/FLUIDS.md, Water and the world: the deeper the player
        // looks into water, the darker it gets. Each water surface the view
        // crosses darkens it.
        let world = Waters::of(&[
            (IVec3::new(0, 1, 0), None),
            (IVec3::new(0, 2, 0), None),
            (IVec3::new(0, 3, 0), None),
            (IVec3::new(4, 1, 0), None),
        ]);
        let deep = tops_over(&world, 0, 0).len();
        let shallow = tops_over(&world, 4, 0).len();
        assert!(deep > shallow, "deep {deep}, shallow {shallow}");
    }
}

//! The mesh of the flat test world, drawn again whenever its blocks change
//! (`specification/BLOCKS.md`, Rules for every block: breaking and placing
//! change the world for the player at once).

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use bevy::{
    asset::RenderAssetUsages,
    core_pipeline::prepass::DepthPrepass,
    ecs::system::SystemParam,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    mesh::{Indices, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues, VertexFormat},
    pbr::{ExtendedMaterial, MaterialExtension},
    platform::time::Instant,
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    tasks::{AsyncComputeTaskPool, Task},
};

use crate::app_state::{AppState, playing};
use crate::assets::lookup::AssetLookup;
use crate::blocks::breaking::{LAVA_ID, WATER_ID, face_texture};
use crate::blocks::def::{Face, GRASS_BLOCK_ID};
use crate::blocks::kinds::bed::BED;
use crate::blocks::kinds::door;
use crate::blocks::kinds::fence::{self, Joins};
use crate::blocks::kinds::glass;
use crate::blocks::kinds::leaves;
use crate::blocks::kinds::plants::Plant;
use crate::blocks::kinds::snow::SNOW_ID;
use crate::blocks::kinds::torch;
use crate::blocks::shape;
use crate::blocks::state::NO_STATES;
use crate::fire::FIRE_ID;
use crate::settings::Settings;

use super::block_light::{BlockLight, BlockMaterial, WaterLight, WaterMaterial};
use super::box_faces::box_faces;
use super::caves::{self, CaveLayer, CavesShown, SkyReach};
use super::chunk_light::{self, ChunkLight, Lit};
use super::crossed_faces::{crossed_faces, plant_faces};
use super::held_light::{self, HELD_LIGHT, HeldLight};
use super::shading::{
    OPEN_CORNER, Shading, corner_brightness, corner_level, face_brightness, grass_tint, grass_turn,
    quad_order, turned_uvs,
};
use super::underwater::WaterLayer;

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
    /// A level at or below the lowest block. By default the bottom of the
    /// world.
    fn lowest_level(&self) -> i32 {
        0
    }
    /// Whether nothing lies below [`DrawnWorld::lowest_level`] and no eye
    /// ever looks up from there, as below the bottom of the world: then
    /// the space below it hides the faces that point down into it, as a
    /// block would (issue #678). By default it does not.
    fn closed_below(&self) -> bool {
        false
    }
    /// The full id of the block at `pos`; `None` for air.
    fn block_id(&self, pos: IVec3) -> Option<&str>;
    /// The logical name of the texture `face` of the block at `pos` shows. By
    /// default the one its kind's rules name; a world that keeps a block's
    /// state, such as the tree type of a log, names the texture for that state.
    fn texture(&self, pos: IVec3, face: Face) -> Option<String> {
        self.block_id(pos).and_then(|id| face_texture(id, face))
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
    /// The direction from the torch at `pos` to the block it is set against,
    /// when that is a side of the block: the torch is drawn nearer to it. By
    /// default `IVec3::ZERO`: a torch stands in the middle of its square.
    fn support_side(&self, _pos: IVec3) -> IVec3 {
        IVec3::ZERO
    }
    /// The light level the block at `pos` gives (`game-mechanics/LIGHT.md`,
    /// Light sources). By default the light of its kind
    /// ([`crate::light::given`]) without states, so a furnace, whose light
    /// follows its state, gives none.
    fn light_given(&self, pos: IVec3) -> u8 {
        self.block_id(pos)
            .map_or(0, |id| crate::light::given(id, &NO_STATES))
    }
    /// How high the top of the block at `pos` is, in blocks, for snow,
    /// which is as high as its layers. By default a full block high.
    fn top_height(&self, _pos: IVec3) -> f32 {
        1.0
    }
    /// The door at `pos`, read from its states, when the block there is a
    /// wooden door: it is drawn as its panel ([`door::Door::panel`]). By
    /// default none, and a door is drawn as a closed door facing north.
    fn door(&self, _pos: IVec3) -> Option<door::Door> {
        None
    }
    /// The boxes the fence, the fence gate, stairs, the bed or the chest at `pos` is
    /// built of, each from its lowest corner to its highest, from the lowest
    /// corner of its square ([`shape::boxes_at`]). By default those of a
    /// block without states that joins to nothing.
    fn block_boxes(&self, pos: IVec3) -> Vec<(Vec3, Vec3)> {
        self.block_id(pos)
            .map(|id| shape::boxes(id, &NO_STATES, Joins::default()))
            .unwrap_or_default()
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
    /// A number that changes whenever a block of `chunk`, or a block across
    /// its edge, is changed, but not when a neighbouring chunk is only made
    /// or unloaded. A drawn chunk whose stamp changed while this did not
    /// only gained or lost a neighbour: it is drawn again after the new
    /// chunks, within the budget (issue #498). By default the same as
    /// [`DrawnWorld::chunk_stamp`], so every change is drawn at once.
    fn chunk_block_stamp(&self, chunk: IVec2) -> u64 {
        self.chunk_stamp(chunk)
    }
    /// The places whose changes gave `chunk` a new stamp after `stamp`: its
    /// own changed blocks and its neighbours' beside its edge, so that only
    /// the blocks around them are drawn again (issue #499). `None` when the
    /// world does not know them all, as after the chunk was made or a
    /// neighbour came or went: then the whole chunk is drawn again. By
    /// default the world never knows them.
    fn changed_since(&self, _chunk: IVec2, _stamp: u64) -> Option<Vec<IVec3>> {
        None
    }
    /// A number that changes whenever [`DrawnWorld::drawn_chunks`] may give
    /// other chunks or another order, so that drawing asks for them only
    /// then (issue #723). `None` where the world does not tell, as by
    /// default: then drawing asks for them whenever the world changed.
    fn drawn_layout(&self) -> Option<u64> {
        None
    }
    /// The newest stamp the world gave a chunk, where it tells which chunks
    /// it gave new stamps ([`DrawnWorld::restamped_since`]). By default it
    /// does not.
    fn latest_stamp(&self) -> Option<u64> {
        None
    }
    /// The chunks given a new stamp ([`DrawnWorld::chunk_stamp`]) after
    /// `stamp`, as [`DrawnWorld::latest_stamp`] counts, so that a change
    /// names its chunks and drawing does not compare every drawn chunk
    /// (issue #723). `None` where the world does not know them all, as by
    /// default.
    fn restamped_since(&self, _stamp: u64) -> Option<Vec<IVec2>> {
        None
    }
    /// Whether the faces of caves closed to the sky are drawn as pieces of
    /// their own, hidden while the eye of the camera of play stands in the
    /// open (issue #719). By default they are not.
    fn hides_caves(&self) -> bool {
        false
    }
    /// A level at or above the highest block of `chunk`. By default the
    /// highest level of the whole world.
    fn chunk_highest(&self, _chunk: IVec2) -> i32 {
        self.highest_level()
    }
    /// Whether the faces of `chunk` are kept once it is drawn, so that a
    /// small change draws again only the faces around it (issue #499).
    /// They are a second copy of everything the chunk shows, so a world
    /// keeps them only where changes are likely (issue #676); a change in a
    /// chunk without them draws the whole chunk again. By default every
    /// chunk keeps them.
    fn keeps_faces(&self, _chunk: IVec2) -> bool {
        true
    }
    /// Whether the blocks at `a` and `b` are of the same kind. By default
    /// their ids are compared; a world that numbers its kinds can compare
    /// the numbers.
    fn same_kind(&self, a: IVec3, b: IVec3) -> bool {
        self.block_id(a) == self.block_id(b)
    }
    /// Whether [`DrawnWorld::face_look`] depends only on the id of the
    /// block and the direction of the face, not on where the block is or
    /// its state, so that drawing asks it once for each id and direction.
    /// By default not.
    fn looks_follow_ids(&self) -> bool {
        false
    }
    /// Where [`DrawnWorld::looks_follow_ids`] holds, the ids whose look
    /// depends on the block's state as well, such as a log or leaves of a
    /// tree type: drawing asks their look for every block. By default none.
    fn look_follows_states(&self, _id: &str) -> bool {
        false
    }
    /// Where [`DrawnWorld::look_follows_states`] holds for the block at
    /// `pos`, a number for the states its look depends on: two blocks of
    /// one id and one number look the same in every direction, so drawing
    /// asks [`DrawnWorld::face_look`] once for each id, number and
    /// direction (issue #722). By default 0, as for a world whose looks
    /// follow no states.
    fn look_state(&self, _pos: IVec3) -> u32 {
        0
    }
    /// A world that holds everything drawing `chunk` reads, as this world
    /// holds it now, so that its faces can be worked out on other cores
    /// while this world goes on (issue #750). `None`, as by default, where
    /// the world gives no copy: then the chunk is drawn in the frame.
    fn copy_around(&self, _chunk: IVec2) -> Option<Self>
    where
        Self: Sized,
    {
        None
    }
    /// What drawing needs of the block at `pos`, all at once. By default
    /// each part is asked of the methods above; a world can answer with one
    /// look-up, since drawing a chunk reads every block of it (issue #492).
    fn cell(&self, pos: IVec3) -> Cell<'_> {
        if !self.is_solid(pos) {
            return Cell::default();
        }
        Cell {
            solid: true,
            id: self.block_id(pos),
            see_through: self.see_through(pos),
            level: self.fluid_level(pos),
        }
    }
    /// Gives `each` what drawing needs of every block of the box from `min`
    /// to `max`, both included, x fastest, then z, then y: for each block
    /// what [`DrawnWorld::cell`] tells of it. By default each block is asked
    /// of [`DrawnWorld::cell`]; a world can read the blocks a chunk at a
    /// time, since drawing a chunk reads every block of it and of a rim
    /// around it.
    fn each_cell<'s>(&'s self, min: IVec3, max: IVec3, mut each: impl FnMut(Cell<'s>)) {
        for y in min.y..=max.y {
            for z in min.z..=max.z {
                for x in min.x..=max.x {
                    each(self.cell(IVec3::new(x, y, z)));
                }
            }
        }
    }
}

/// The side of a chunk in blocks (`game-mechanics/WORLD.md`, Chunks): the
/// world is drawn one chunk at a time.
pub(crate) const CHUNK_SIDE: i32 = 16;

/// How many chunks one frame draws beyond the ones whose blocks changed
/// (issue #498): new chunks, nearest first, and then chunks that only
/// gained or lost a neighbour. A frame stops when it drew `chunks` of them
/// or spent `time`, whichever comes first, but always draws at least one,
/// so the drawing goes on even on a slow machine.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkDrawBudget {
    /// The most chunks one frame draws.
    pub chunks: usize,
    /// The time after which a frame draws no further chunk.
    pub time: Duration,
}

impl Default for ChunkDrawBudget {
    /// Two chunks or 4 ms, so a frame at 60 frames a second keeps most of
    /// its time for the rest of the game.
    fn default() -> Self {
        Self {
            chunks: 2,
            time: Duration::from_millis(4),
        }
    }
}

/// How many chunks have their faces worked out on other cores at once
/// (issue #750), where the world gives copies for it
/// ([`DrawnWorld::copy_around`]): new chunks, nearest first, and then
/// chunks that only gained or lost a neighbour. Each finished chunk is shown
/// in a later frame; the frame itself works out none of their faces.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct FacesBudget {
    /// The most chunks whose faces are worked out at once.
    pub chunks: usize,
}

impl Default for FacesBudget {
    /// Eight chunks: enough to keep the engine's background cores busy, few
    /// enough that a view left behind leaves little work behind.
    /// Placeholder number; no spec sets it.
    fn default() -> Self {
        Self { chunks: 8 }
    }
}

/// Draws the world `W` while the game is in one state: when the state is
/// entered, and again whenever the world's blocks change. The world area adds
/// it for the world it shows, the player's world in play.
pub struct FlatWorldPlugin<W> {
    state: AppState,
    shaded: bool,
    world: PhantomData<fn() -> W>,
}

impl<W> FlatWorldPlugin<W> {
    /// Draws `W` while the game is in `state`, without shading its faces.
    pub fn shown_in(state: AppState) -> Self {
        Self {
            state,
            shaded: false,
            world: PhantomData,
        }
    }

    /// Shades the faces of `W` as in play (`specification/WORLD.md`,
    /// Shading of blocks): by their direction, and their corners as the
    /// player's corner shading setting says.
    pub fn shaded(self) -> Self {
        Self {
            shaded: true,
            ..self
        }
    }
}

/// The player's world, drawn and shaded during play.
impl<W> Default for FlatWorldPlugin<W> {
    fn default() -> Self {
        Self::shown_in(AppState::InGame).shaded()
    }
}

impl<W: DrawnWorld> Plugin for FlatWorldPlugin<W> {
    fn build(&self, app: &mut App) {
        app.init_resource::<BlockLooks>()
            .init_resource::<ChunkDrawBudget>()
            .init_resource::<FacesBudget>()
            .init_resource::<DepthPassReach>()
            .init_resource::<LeafGapReach>()
            .init_resource::<CavesShown>()
            .init_resource::<HeldLight>()
            .insert_resource(DrawnIn::<W> {
                state: self.state,
                shaded: self.shaded,
                world: PhantomData,
            })
            .insert_resource(DrawnChunks::<W> {
                chunks: HashMap::new(),
                waiting: false,
                shading: Shading::NONE,
                depth_centre: None,
                shown: None,
                under_way: HashMap::new(),
                #[cfg(test)]
                drawn_in_frame: 0,
                world: PhantomData,
            })
            .add_systems(
                OnEnter(self.state),
                (follow_shading::<W>, draw_world_anew::<W>).chain(),
            )
            .add_systems(
                PostUpdate,
                (
                    follow_shading::<W>.run_if(shading_setting_changed),
                    follow_the_eye_with_depth::<W>,
                    draw_flat_world::<W>
                        .run_if(resource_exists::<W>)
                        .run_if(world_changed::<W>.or_else(chunks_wait::<W>)),
                )
                    .chain()
                    .run_if(in_state(self.state)),
            )
            // The fog of play follows the chunks as they are drawn
            // (`game-mechanics/WORLD.md`, Distance fog), and closes in while
            // the eye is under water (`game-mechanics/FLUIDS.md`, View under
            // water).
            .add_systems(
                PostUpdate,
                (
                    super::view_fog::dress_the_sky,
                    lay_depth_first,
                    (
                        super::underwater::follow_the_eye::<W>,
                        super::underwater::hide_layers_under_water,
                        super::caves::hide_caves_in_the_open::<W>,
                        super::view_fog::follow_the_edge::<W>,
                    )
                        .chain()
                        .after(draw_flat_world::<W>)
                        .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
                )
                    .run_if(in_state(self.state)),
            )
            // The torch in hand lights what is around the player, and falling
            // blocks and lying items show the light of the drawn land.
            .add_systems(
                PostUpdate,
                (
                    held_light::carry_light::<W>,
                    super::loose_light::light_loose_blocks::<W>,
                )
                    .chain()
                    .after(draw_flat_world::<W>)
                    .run_if(resource_exists::<W>)
                    .run_if(in_state(self.state)),
            )
            .add_systems(OnExit(self.state), held_light::put_out)
            // The fog under water clears with the game's ticks, which stop
            // while the game is paused.
            .add_systems(
                FixedUpdate,
                super::underwater::count_ticks_under
                    .run_if(in_state(self.state))
                    .run_if(playing),
            );
    }
}

/// The state in which the world `W` is drawn.
#[derive(Resource)]
struct DrawnIn<W: Resource> {
    state: AppState,
    /// Whether the faces are shaded as in play.
    shaded: bool,
    world: PhantomData<fn() -> W>,
}

/// A mesh of the drawn world `W`.
#[derive(Component)]
struct WorldMesh<W: Resource>(PhantomData<fn() -> W>);

/// The chunks of the world `W` that are drawn, whether chunks wait to be
/// drawn in a later frame, and the shading chunks are drawn with now.
#[derive(Resource)]
pub struct DrawnChunks<W: Resource> {
    chunks: HashMap<IVec2, Drawn>,
    waiting: bool,
    shading: Shading,
    /// The chunk of the camera of play the depth pass follows (issue #720).
    depth_centre: Option<IVec2>,
    /// The chunks the world draws, from the last time it was asked, where
    /// the world tells when they change; `None` when they must be asked
    /// for again.
    shown: Option<ShownChunks>,
    /// The chunks whose faces are worked out on other cores (issue #750).
    under_way: HashMap<IVec2, UnderWay>,
    /// How many chunks the frames worked out the faces of themselves: lets
    /// a test see which chunks are worked out on other cores.
    #[cfg(test)]
    drawn_in_frame: usize,
    world: PhantomData<fn() -> W>,
}

impl<W: Resource> DrawnChunks<W> {
    /// The number for the light around the drawn chunk that holds the place
    /// `pos` ([`ChunkLight::mark_of`]), and the light the place shows where it
    /// is kept for that chunk. `None` where no chunk is drawn.
    pub(super) fn light_in(&self, pos: IVec3) -> Option<(u64, Option<Lit>)> {
        let (mark, light) = self.light_around(pos)?;
        Some((mark, light.map(|light| light.at(pos))))
    }

    /// The number for the light around the drawn chunk that holds the place
    /// `pos`, as [`DrawnChunks::light_in`] gives it, and that light, where it
    /// is kept.
    pub(super) fn light_around(&self, pos: IVec3) -> Option<(u64, Option<&ChunkLight>)> {
        let chunk = pos.xz().div_euclid(IVec2::splat(CHUNK_SIDE));
        let drawn = self.chunks.get(&chunk)?;
        let kept = drawn.surroundings.as_ref();
        let light = kept.and_then(|around| around.light.as_deref());
        Some((drawn.light, light))
    }
}

/// A chunk whose faces are worked out on other cores (issue #750): the
/// stamps of the copy they are worked out from, the shading, and the work.
struct UnderWay {
    stamp: u64,
    block_stamp: u64,
    shading: Shading,
    /// Whether a block in a chunk around it changed since the copy was made,
    /// so that its [`Surroundings`] may no longer be right.
    outdated: bool,
    task: Task<WorkedFaces>,
}

/// What the faces of a chunk were worked out from besides its blocks: where
/// sight from the sky reaches, where the world hides closed caves, and the
/// light. Both take in many blocks around the chunk, so where the
/// faces are kept these are kept too, and a change of a few blocks only
/// brings them up to date.
struct Surroundings {
    sky: Option<Arc<SkyReach>>,
    light: Option<Arc<ChunkLight>>,
}

impl Surroundings {
    /// The surroundings of `chunk`, worked out from every block.
    fn of(shown: &impl DrawnWorld, chunk: IVec2) -> Self {
        Self {
            sky: closed_caves(shown, chunk),
            light: ChunkLight::of(shown, chunk).map(Arc::new),
        }
    }

    /// The surroundings of `chunk` after the blocks at `places` changed and no
    /// others, and what stayed as it was at all other places its faces look
    /// into.
    fn after(self, shown: &impl DrawnWorld, chunk: IVec2, places: &[IVec3]) -> (Self, Stayed) {
        let (light, same_light) = match self.light {
            Some(light) => light.after(shown, chunk, places),
            None => (None, true),
        };
        let Some(before) = self.sky else {
            let stayed = Stayed {
                sight: true,
                light: same_light,
            };
            return (Self { sky: None, light }, stayed);
        };
        let (sky, same) = match SkyReach::clone(&before).after(shown, places) {
            Some((sky, others)) => (Some(Arc::new(sky)), !others),
            None => {
                let sky = closed_caves(shown, chunk);
                let same = sky.as_ref().is_some_and(|sky| sky.is_as(&before, places));
                (sky, same)
            }
        };
        let stayed = Stayed {
            sight: same,
            light: same_light,
        };
        (Self { sky, light }, stayed)
    }

    /// The numbers for both ([`SkyReach::mark`], [`ChunkLight::mark_of`]).
    fn marks(&self) -> (Option<u64>, u64) {
        (
            self.sky.as_ref().map(|sky| sky.mark()),
            ChunkLight::mark_of(self.light.as_deref()),
        )
    }
}

/// What is as before a change of a few blocks at every place the faces of a
/// chunk look into but the changed ones ([`Surroundings::after`]).
#[derive(Clone, Copy)]
struct Stayed {
    /// Sight from the sky reaches the same places.
    sight: bool,
    /// The light is the same.
    light: bool,
}

/// The faces of a chunk worked out on other cores, ready to be shown: which
/// of its places sight from the sky reaches ([`SkyReach::mark`]), its faces
/// where they are kept, and the mesh of each look.
struct WorkedFaces {
    caves: Option<u64>,
    /// The light at its faces ([`ChunkLight::mark_of`]).
    light: u64,
    faces: Option<BTreeMap<Look, Faces>>,
    surroundings: Option<Surroundings>,
    meshes: Vec<(Look, Result<Mesh, String>)>,
}

/// The chunks a world draws, kept from frame to frame until a chunk is made
/// or unloaded or the players move into other chunks (issue #723), so that
/// a block change looks only at the chunks it gave new stamps.
struct ShownChunks {
    /// The world's [`DrawnWorld::drawn_layout`] when they were asked for.
    layout: u64,
    /// The newest stamp looked at ([`DrawnWorld::latest_stamp`]).
    stamp: u64,
    /// Each chunk with its place in the world's order.
    order: HashMap<IVec2, usize>,
    /// The chunks that wait for a later frame.
    waiting: Vec<IVec2>,
}

impl<W: Resource> DrawnChunks<W> {
    /// Whether `chunk` is drawn.
    pub(super) fn holds(&self, chunk: IVec2) -> bool {
        self.chunks.contains_key(&chunk)
    }

    /// How many chunks are drawn.
    pub fn count(&self) -> usize {
        self.chunks.len()
    }

    /// Every drawn chunk.
    #[cfg(test)]
    pub(super) fn chunks(&self) -> impl Iterator<Item = IVec2> + '_ {
        self.chunks.keys().copied()
    }
}

/// A drawn chunk: the stamps it was drawn at, its meshes, the faces they
/// were made from, kept where the world asks for them so that a small
/// change draws again only the faces around it (issues #499 and #676), and
/// the shading they were drawn with.
struct Drawn {
    stamp: u64,
    block_stamp: u64,
    /// The mesh of each look and its material (issue #723: a small change
    /// draws again only the meshes of the looks whose faces changed).
    meshes: BTreeMap<Look, (Entity, LookMaterial)>,
    /// Whether its solid blocks are in the depth pass (issue #720).
    near: bool,
    /// Which of its places sight from the sky reaches, as
    /// [`SkyReach::mark`] tells, where the world hides closed caves.
    caves: Option<u64>,
    /// The light at its faces, as [`ChunkLight::mark_of`] tells.
    light: u64,
    /// Whether a change in a chunk around it may have changed the light at
    /// its faces (issue #219): it is drawn whole again.
    relight: bool,
    /// Whether a change in a chunk around it may have changed its caves
    /// (issue #719) or its light (issue #219): it is drawn whole again,
    /// though none of its own blocks changed (issue #839).
    again: bool,
    faces: Option<BTreeMap<Look, Faces>>,
    /// Kept beside `faces`, while no block around the chunk changes.
    surroundings: Option<Surroundings>,
    shading: Shading,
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

/// The tint of water that is falling or flowing, or neither.
fn water_tint(falling: bool, flowing: bool) -> Color {
    match (falling, flowing) {
        (true, _) => FALLING_WATER_TINT,
        (false, true) => FLOWING_WATER_TINT,
        (false, false) => WATER_TINT,
    }
}

/// How opaque a stack of `depth` water layers of the tint `tint` is, seen
/// straight through: each layer lets through what the one before let
/// through, less its own share.
fn stacked_opacity(tint: Color, depth: u32) -> f32 {
    let clear = 1.0 - tint.alpha();
    1.0 - (0..depth).fold(1.0, |through, _| through * clear)
}

/// The colour of each corner of the surface of a column of water `depth`
/// blocks deep, seen from above (issue #670): white, so the tint keeps its
/// colour, and as opaque as a layer of the tint at the top of each block of
/// the column would make it, so deeper water looks darker. The material of
/// the surface seen from above is wholly opaque ([`block_material`]), so
/// the corners give the opacity itself, which lies from 0 to 1 as a packed
/// colour must (issue #707).
fn surface_colour(tint: Color, depth: u32) -> [f32; 4] {
    [1.0, 1.0, 1.0, stacked_opacity(tint, depth)]
}

/// The most water blocks the surface of water counts below it: deeper water
/// looks no different, as so many layers let nothing through.
const DEEPEST_COUNTED_WATER: u32 = 64;

/// How many water blocks stand one on another from `pos` downwards, `pos`
/// included, up to [`DEEPEST_COUNTED_WATER`].
fn water_depth(shown: &Snapshot<impl DrawnWorld>, pos: IVec3) -> u32 {
    let mut depth = 0;
    let mut at = pos;
    while depth < DEEPEST_COUNTED_WATER && is_water(shown, at) {
        depth += 1;
        at = at.saturating_sub(IVec3::Y);
    }
    depth
}

/// The material a block shows: water is a clear tint, leaves let the light
/// through the gaps of their texture, every other block shows its texture.
pub(super) fn block_material(
    look: &Look,
    image: impl FnOnce(&str) -> Handle<Image>,
) -> StandardMaterial {
    if look.id == WATER_ID {
        let tint = water_tint(look.falling, look.flowing);
        // The faces where water meets a block seen through it, or air at
        // its sides, are seen from both sides, so an eye under water sees
        // the water's edges from inside (issue #584). The surface is two
        // faces (issue #670): the one seen from above is as opaque as the
        // depth of the water under it, and is hidden while the eye is under
        // water (`super::underwater`); the one seen from below has the
        // water's own tint. The opacity of the one seen from above is
        // given by its corners (`surface_colour`), so its own is whole. The
        // lighting step of water tells the surface by its one side
        // (`super::block_light`).
        let (cull_mode, double_sided) = match look.seen {
            Seen::Both => (None, true),
            Seen::Above | Seen::Below => (Some(bevy::render::render_resource::Face::Back), false),
        };
        let base_color = if look.seen == Seen::Above {
            tint.with_alpha(1.0)
        } else {
            tint
        };
        return StandardMaterial {
            base_color,
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.3,
            cull_mode,
            double_sided,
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
    // A plant's and a torch's two crossed faces are seen from both sides
    // (`game-mechanics/BLOCKS.md`, Blocks: plants).
    let plant = Plant::from_id(&look.id).is_some() || look.id == torch::ID;
    StandardMaterial {
        base_color_texture: Some(image(name)),
        perceptual_roughness: 1.0,
        alpha_mode: if look.id == leaves::ID || look.id == glass::ID || plant {
            AlphaMode::Mask(0.5)
        } else {
            AlphaMode::Opaque
        },
        cull_mode: if plant {
            None
        } else {
            Some(bevy::render::render_resource::Face::Back)
        },
        double_sided: plant,
        // A plant's faces are lit as if they faced up; seen from the side,
        // that would make them shine white at the edge of the view.
        reflectance: if plant { 0.0 } else { 0.5 },
        ..default()
    }
}

/// What keeps a material out of the depth pass (issue #720): cut-out faces,
/// leaves and plants, everywhere, and solid blocks beyond the reach of the
/// depth pass. A cut-out face must be shaded to know where its gaps are, so
/// laying its depth down first would shade it twice. Far solid blocks are
/// many small faces that cover little of the screen: laying down their
/// depth costs about what it saves.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct OutOfDepthPass {
    /// The light of the torch in the player's hand (`super::held_light`).
    #[texture(100, sample_type = "u_int", dimension = "3d")]
    held: Handle<Image>,
}

impl Default for OutOfDepthPass {
    fn default() -> Self {
        Self { held: HELD_LIGHT }
    }
}

impl MaterialExtension for OutOfDepthPass {
    fn fragment_shader() -> ShaderRef {
        super::block_light::block_light_shader()
    }

    fn enable_prepass() -> bool {
        false
    }
}

/// The block material, left out of the depth pass.
pub type OutOfDepthMaterial = ExtendedMaterial<StandardMaterial, OutOfDepthPass>;

/// How many chunks from the chunk of the camera of play, counted along x
/// and z, the depth of solid blocks is laid down before the land is shaded
/// (issue #720). The near land hides the most and is few faces. Placeholder
/// number, measured on an integrated graphics chip at the largest view
/// distance; no spec sets it.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct DepthPassReach(pub i32);

impl Default for DepthPassReach {
    fn default() -> Self {
        Self(2)
    }
}

/// How many chunks from the chunk of the camera of play, counted along x
/// and z, crowns of leaves are drawn with the gaps of their texture and the
/// leaves behind them (issue #721). Farther out a gap is smaller than a
/// pixel, and a crown is drawn as solid faces: only its outer faces, with
/// no gaps, so it hides what lies behind it. Placeholder number: from this
/// distance on one texel of a leaf is about a pixel at full HD; no spec
/// sets it.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeafGapReach(pub i32);

impl Default for LeafGapReach {
    fn default() -> Self {
        Self(4)
    }
}

/// The shading `chunk` is drawn with: the world's, with its crowns drawn
/// solid where the chunk lies beyond the reach of the gaps of leaves from
/// `centre`, the chunk of the camera of play (issue #721). Without a camera
/// of play, as behind the main menu, crowns keep their gaps.
fn chunk_shading(
    shading: Shading,
    chunk: IVec2,
    centre: Option<IVec2>,
    gaps: LeafGapReach,
) -> Shading {
    let far = centre.is_some_and(|centre| {
        let apart = chunk.as_i64vec2() - centre.as_i64vec2();
        apart.abs().max_element() > i64::from(gaps.0)
    });
    shading.with_solid_leaves(far)
}

/// The material of a look, as it is kept: solid textured blocks have one
/// for near chunks, in the depth pass, and one for far chunks, out of it;
/// cut-out looks are always out of it; water has its own, and lava and fire
/// keep the engine's.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum LookMaterial {
    Whole(Handle<StandardMaterial>),
    Solid {
        near: Handle<BlockMaterial>,
        far: Handle<OutOfDepthMaterial>,
    },
    CutOut(Handle<OutOfDepthMaterial>),
    Water(Handle<WaterMaterial>),
}

impl LookMaterial {
    /// Gives `entity` this material, as a mesh of a near chunk or a far one.
    pub(super) fn put_on(&self, entity: &mut EntityCommands, near: bool) {
        match self {
            LookMaterial::Whole(material) => {
                entity.insert(MeshMaterial3d(material.clone()));
            }
            LookMaterial::Water(material) => {
                entity.insert(MeshMaterial3d(material.clone()));
            }
            LookMaterial::Solid { near: material, .. } if near => {
                entity
                    .remove::<MeshMaterial3d<OutOfDepthMaterial>>()
                    .insert(MeshMaterial3d(material.clone()));
            }
            LookMaterial::Solid { far: material, .. } | LookMaterial::CutOut(material) => {
                entity
                    .remove::<MeshMaterial3d<BlockMaterial>>()
                    .insert(MeshMaterial3d(material.clone()));
            }
        }
    }

    /// Whether the material differs between near and far chunks.
    fn follows_distance(&self) -> bool {
        matches!(self, LookMaterial::Solid { .. })
    }
}

/// Whether `chunk` is near enough to `centre`, the chunk of the camera of
/// play, for its solid blocks to be laid into the depth pass.
fn in_depth_reach(chunk: IVec2, centre: Option<IVec2>, reach: DepthPassReach) -> bool {
    centre.is_some_and(|centre| {
        let apart = chunk.as_i64vec2() - centre.as_i64vec2();
        apart.abs().max_element() <= i64::from(reach.0)
    })
}

/// Follows the camera of play with the depth pass (issue #720): when it
/// enters another chunk, the solid blocks of the chunks that came within
/// the reach of the depth pass are laid into it, and those of the chunks
/// that left it are taken out.
fn follow_the_eye_with_depth<W: DrawnWorld>(
    mut commands: Commands,
    cameras: Query<&Transform, With<super::view_fog::EdgeFog>>,
    reach: Res<DepthPassReach>,
    gaps: Res<LeafGapReach>,
    mut drawn: ResMut<DrawnChunks<W>>,
) {
    let centre = cameras.iter().next().map(|camera| {
        let at = camera.translation.xz().floor();
        IVec2::new(at.x as i32, at.y as i32).div_euclid(IVec2::splat(CHUNK_SIDE))
    });
    if drawn.depth_centre == centre && !reach.is_changed() && !gaps.is_changed() {
        return;
    }
    drawn.depth_centre = centre;
    // The chunks that crossed the reach of the gaps of leaves are drawn
    // again with their crowns solid or open, within the budget (issue
    // #721): every drawn chunk is looked at once more.
    drawn.shown = None;
    drawn.waiting = true;
    for (&chunk, drawn) in &mut drawn.chunks {
        let near = in_depth_reach(chunk, centre, *reach);
        if drawn.near == near {
            continue;
        }
        drawn.near = near;
        for (mesh, material) in drawn.meshes.values() {
            if material.follows_distance()
                && let Ok(mut entity) = commands.get_entity(*mesh)
            {
                material.put_on(&mut entity, near);
            }
        }
    }
}

/// Lays down the depth of the land before it is shaded, for each new camera
/// of play (issue #720): the pieces of the land reach the graphics chip in
/// no order of distance, so without it a pixel would be shaded for every
/// piece that covers it, near or far. With the depth known, only the
/// nearest face of each pixel is shaded.
pub(super) fn lay_depth_first(
    mut commands: Commands,
    cameras: Query<Entity, (Added<super::view_fog::EdgeFog>, Without<DepthPrepass>)>,
) {
    for camera in &cameras {
        commands.entity(camera).insert(DepthPrepass);
    }
}

/// How dark the gaps of leaves drawn solid are, as a share of the mean
/// colour of their leaves: the inside of a crown is in its own shade.
/// Placeholder art, matched by eye; no spec sets it.
const GAP_SHADE: f32 = 0.55;

/// Fills the gaps of a cut-out texture of 8-bit colour with four channels
/// (issue #721): every pixel becomes whole, the clear ones in the mean
/// colour of the others, darkened by [`GAP_SHADE`]. A texture of another
/// kind is left as it is.
fn fill_gaps(image: &mut Image) {
    if image.texture_descriptor.format.block_copy_size(None) != Some(4) {
        return;
    }
    let Some(data) = image.data.as_mut() else {
        return;
    };
    let covered = |pixel: &[u8; 4]| pixel[3] >= 128;
    let (mut sum, mut count) = ([0u64; 3], 0u64);
    for pixel in data
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| covered(pixel))
    {
        for (total, channel) in sum.iter_mut().zip(pixel) {
            *total += u64::from(*channel);
        }
        count += 1;
    }
    let fill = sum.map(|total| {
        let mean = total.checked_div(count).unwrap_or(0) as f32;
        (mean * GAP_SHADE).round().clamp(0.0, 255.0) as u8
    });
    for pixel in data.as_chunks_mut::<4>().0 {
        if !covered(pixel) {
            pixel[..3].copy_from_slice(&fill);
        }
        pixel[3] = u8::MAX;
    }
}

/// `sampler` with the texture repeated beyond its edges, so a face larger
/// than one block shows it once per block; nothing else changes.
fn repeating(sampler: ImageSampler) -> ImageSampler {
    let mut descriptor = match sampler {
        ImageSampler::Descriptor(descriptor) => descriptor,
        ImageSampler::Default => ImageSamplerDescriptor::default(),
    };
    descriptor.address_mode_u = ImageAddressMode::Repeat;
    descriptor.address_mode_v = ImageAddressMode::Repeat;
    ImageSampler::Descriptor(descriptor)
}

/// Where the meshes, materials and pictures of the drawn world are kept.
#[derive(SystemParam)]
pub(super) struct DrawStores<'w> {
    pub(super) meshes: ResMut<'w, Assets<Mesh>>,
    pub(super) materials: ResMut<'w, Assets<StandardMaterial>>,
    pub(super) blocks: ResMut<'w, Assets<BlockMaterial>>,
    pub(super) out_of_depth: ResMut<'w, Assets<OutOfDepthMaterial>>,
    pub(super) water: ResMut<'w, Assets<WaterMaterial>>,
    pub(super) images: ResMut<'w, Assets<Image>>,
}

/// The textures and materials of block looks, each made once, the first
/// time a look is drawn, and kept for every later drawing (issue #492).
#[derive(Resource, Default)]
pub(super) struct BlockLooks {
    images: HashMap<String, Handle<Image>>,
    materials: HashMap<Look, LookMaterial>,
}

impl BlockLooks {
    /// The texture with this logical name, decoded the first time it is
    /// asked for.
    pub(super) fn image(
        &mut self,
        name: &str,
        images: &mut Assets<Image>,
        lookup: &AssetLookup,
    ) -> Handle<Image> {
        if let Some(handle) = self.images.get(name) {
            return handle.clone();
        }
        let mut image = lookup.texture(name);
        // A joined face repeats its texture once per block (issue #672).
        image.sampler = repeating(image.sampler);
        let handle = images.add(image);
        self.images.insert(name.to_owned(), handle.clone());
        handle
    }

    /// The texture with this logical name with its gaps filled, for crowns
    /// drawn solid (issue #721), made the first time it is asked for.
    fn solid_image(
        &mut self,
        name: &str,
        images: &mut Assets<Image>,
        lookup: &AssetLookup,
    ) -> Handle<Image> {
        let key = format!("{name} without gaps");
        if let Some(handle) = self.images.get(&key) {
            return handle.clone();
        }
        let mut image = lookup.texture(name);
        image.sampler = repeating(image.sampler);
        fill_gaps(&mut image);
        let handle = images.add(image);
        self.images.insert(key, handle.clone());
        handle
    }

    /// The material of `look`, made the first time it is asked for.
    pub(super) fn material(
        &mut self,
        look: &Look,
        stores: &mut DrawStores,
        lookup: &AssetLookup,
    ) -> LookMaterial {
        // The faces of a cave closed to the sky look as any other (issue
        // #719): they share the material.
        let shared;
        let look = if look.deep {
            shared = Look {
                deep: false,
                ..look.clone()
            };
            &shared
        } else {
            look
        };
        if let Some(material) = self.materials.get(look) {
            return material.clone();
        }
        let mut base = block_material(look, |name| self.image(name, &mut stores.images, lookup));
        if look.whole {
            // A crown drawn solid: its leaves without gaps (issue #721).
            let name = look.texture.as_deref().unwrap_or_default();
            base.alpha_mode = AlphaMode::Opaque;
            base.base_color_texture = Some(self.solid_image(name, &mut stores.images, lookup));
        }
        let material = match base.alpha_mode {
            AlphaMode::Mask(_) => {
                LookMaterial::CutOut(stores.out_of_depth.add(OutOfDepthMaterial {
                    base,
                    extension: OutOfDepthPass::default(),
                }))
            }
            AlphaMode::Opaque if base.base_color_texture.is_some() => LookMaterial::Solid {
                far: stores.out_of_depth.add(OutOfDepthMaterial {
                    base: base.clone(),
                    extension: OutOfDepthPass::default(),
                }),
                near: stores.blocks.add(BlockMaterial {
                    base,
                    extension: BlockLight::default(),
                }),
            },
            _ if look.id == WATER_ID => LookMaterial::Water(stores.water.add(WaterMaterial {
                base,
                extension: WaterLight::default(),
            })),
            _ => LookMaterial::Whole(stores.materials.add(base)),
        };
        self.materials.insert(look.clone(), material.clone());
        material
    }
}

/// What drawing the chunks of the world `W` changes: the meshes and their
/// looks, and the record of the drawn chunks.
#[derive(SystemParam)]
struct Drawer<'w, 's, W: DrawnWorld> {
    commands: Commands<'w, 's>,
    stores: DrawStores<'w>,
    looks: ResMut<'w, BlockLooks>,
    drawn: ResMut<'w, DrawnChunks<W>>,
    drawn_in: Res<'w, DrawnIn<W>>,
    lookup: Res<'w, AssetLookup>,
    depth_reach: Res<'w, DepthPassReach>,
    gap_reach: Res<'w, LeafGapReach>,
    caves_shown: Res<'w, CavesShown>,
}

/// Draws every chunk of the world `W` anew, as the state it is drawn in is
/// entered: the meshes of an earlier stay are gone. Every chunk is drawn in
/// this one frame, without the budget.
fn draw_world_anew<W: DrawnWorld>(mut drawer: Drawer<W>, shown: Option<Res<W>>) {
    drawer.drawn.chunks.clear();
    drawer.drawn.under_way.clear();
    drawer.drawn.shown = None;
    drawer.drawn.waiting = false;
    if let Some(shown) = shown {
        draw_chunks(&mut drawer, &*shown, None);
    }
}

/// Whether the player's settings changed, so that the shading may have.
fn shading_setting_changed(settings: Option<Res<Settings>>) -> bool {
    settings.is_some_and(|settings| settings.is_changed())
}

/// Takes the shading the world `W` is drawn with from where it is drawn and
/// from the player's settings. When it changed, every chunk is drawn again
/// with it, within the budget, each in place of its old meshes, so the
/// world never shows a hole while it is drawn again.
fn follow_shading<W: DrawnWorld>(
    drawn_in: Res<DrawnIn<W>>,
    settings: Option<Res<Settings>>,
    mut drawn: ResMut<DrawnChunks<W>>,
) {
    let shading = if drawn_in.shaded {
        Shading::in_play(settings.is_none_or(|settings| settings.corner_shading))
    } else {
        Shading::NONE
    };
    if drawn.shading != shading {
        drawn.shading = shading;
        drawn.waiting = !drawn.chunks.is_empty() || !drawn.under_way.is_empty();
        // Every drawn chunk waits to be drawn again.
        drawn.shown = None;
    }
}

/// Whether chunks of the world `W` wait to be drawn in a later frame.
fn chunks_wait<W: DrawnWorld>(drawn: Res<DrawnChunks<W>>) -> bool {
    drawn.waiting
}

/// Whether the world `W` was added or changed since the last frame. The
/// world is optional here: it is removed when the player leaves the game,
/// while this system is still scheduled, so a missing world is not a change.
fn world_changed<W: DrawnWorld>(shown: Option<Res<W>>) -> bool {
    shown.is_some_and(|world| world.is_changed())
}

/// Draws the chunks of the world `W` that are new or whose stamp changed,
/// within the budget, and takes away the meshes of the chunks that are no
/// longer drawn.
fn draw_flat_world<W: DrawnWorld>(
    mut drawer: Drawer<W>,
    shown: Res<W>,
    budget: Res<ChunkDrawBudget>,
    faces_budget: Res<FacesBudget>,
) {
    let background = background_pool().map(|pool| (pool, *faces_budget));
    show_worked_faces(&mut drawer, &*shown);
    draw_chunks_with(&mut drawer, &*shown, Some(*budget), background);
}

/// The pool of other cores that works out the faces of chunks, or `None`
/// where no pool was started: then a frame draws the chunks itself, within
/// the budget (issue #750).
fn background_pool() -> Option<&'static AsyncComputeTaskPool> {
    AsyncComputeTaskPool::try_get()
}

/// Draws the chunks of `shown` that need it (issue #498):
///
/// - a chunk whose blocks changed, at once, however many chunks wait, so
///   breaking and placing show in the frame they happen;
/// - the chunks around a change whose caves or light it may have changed
///   ([`draw_whole_again`], [`light_again_around`]), whole, however many
///   wait;
/// - then the new chunks, in the order the world lists them;
/// - then, once no new chunk waits, the chunks that only gained or lost a
///   neighbour, so they are never drawn in the same frame as new chunks.
///
/// With a budget, a frame draws new and neighbour chunks until the budget
/// is spent, and the rest wait for the next frames; without one, all.
fn draw_chunks<W: DrawnWorld>(drawer: &mut Drawer<W>, shown: &W, budget: Option<ChunkDrawBudget>) {
    draw_chunks_with(drawer, shown, budget, None);
}

/// [`draw_chunks`], with the faces of new and neighbour chunks worked out
/// on the other cores of `background`, where it is given and the world
/// gives copies for it (issue #750): those chunks wait while their faces
/// are worked out, no more at once than its budget, and the frame works out
/// none of them. A chunk whose blocks changed is still drawn at once.
fn draw_chunks_with<W: DrawnWorld>(
    drawer: &mut Drawer<W>,
    shown: &W,
    budget: Option<ChunkDrawBudget>,
    background: Option<(&AsyncComputeTaskPool, FacesBudget)>,
) {
    let start = Instant::now();
    // Drawing a chunk can have the chunks around it drawn again in the next
    // frame ([`draw_whole_again`], [`light_again_around`]): they wait as
    // well as the ones this frame leaves.
    drawer.drawn.waiting = false;
    let wanted = match chunks_since(&mut drawer.drawn, shown) {
        Some(chunks) => chunks,
        None => all_chunks(drawer, shown),
    };
    let (mut changed, mut again, mut new, mut beside) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for chunk in wanted {
        match drawer.drawn.chunks.get(&chunk) {
            None => new.push(chunk),
            Some(drawn) if drawn.block_stamp != shown.chunk_block_stamp(chunk) => {
                changed.push(chunk);
            }
            Some(drawn) if drawn.again => again.push(chunk),
            Some(drawn) if drawn.stamp != shown.chunk_stamp(chunk) => beside.push(chunk),
            Some(drawn)
                if drawn.shading
                    != chunk_shading(
                        drawer.drawn.shading,
                        chunk,
                        drawer.drawn.depth_centre,
                        *drawer.gap_reach,
                    ) =>
            {
                beside.push(chunk);
            }
            Some(_) => {}
        }
    }
    for &chunk in &changed {
        follow_around(&mut drawer.drawn, shown, chunk);
    }
    for chunk in changed {
        // Faces worked out from the blocks before the change are of no use.
        drawer.drawn.under_way.remove(&chunk);
        draw_chunk(drawer, shown, chunk);
    }
    // With a budget, the neighbours wait until every new chunk is drawn.
    let (later, held) = match budget {
        None => (new.into_iter().chain(beside).collect(), Vec::new()),
        Some(_) if new.is_empty() => (beside, Vec::new()),
        Some(_) => (new, beside),
    };
    let background = background.filter(|_| budget.is_some());
    let mut waiting = Vec::new();
    // The chunks around a change whose caves or light may have changed
    // (issue #839): worked out on other cores where the world gives copies,
    // however many wait, so a block change never has the frame after it
    // draw the chunks around it; otherwise drawn at once, as before.
    for chunk in again {
        if let Some((pool, _)) = background
            && work_out_elsewhere(drawer, shown, pool, chunk)
        {
            waiting.push(chunk);
            continue;
        }
        draw_chunk(drawer, shown, chunk);
    }
    let mut done = 0;
    for &chunk in &later {
        if let Some((pool, faces_budget)) = background {
            if under_way_as_it_is(drawer, shown, chunk) {
                waiting.push(chunk);
                continue;
            }
            if drawer.drawn.under_way.len() >= faces_budget.chunks {
                waiting.push(chunk);
                continue;
            }
            if work_out_elsewhere(drawer, shown, pool, chunk) {
                waiting.push(chunk);
                continue;
            }
        }
        if let Some(budget) = budget
            && done > 0
            && (done >= budget.chunks || start.elapsed() >= budget.time)
        {
            waiting.push(chunk);
            continue;
        }
        draw_chunk(drawer, shown, chunk);
        done += 1;
    }
    waiting.extend(held);
    drawer.drawn.waiting |= !waiting.is_empty();
    if let Some(known) = &mut drawer.drawn.shown {
        waiting.append(&mut known.waiting);
        known.waiting = waiting;
    }
}

/// Whether the faces of `chunk` are being worked out on other cores from the
/// blocks `shown` holds now, with the shading it is drawn with now. Work
/// from blocks or a shading that changed since is dropped.
fn under_way_as_it_is<W: DrawnWorld>(drawer: &mut Drawer<W>, shown: &W, chunk: IVec2) -> bool {
    let shading = chunk_shading(
        drawer.drawn.shading,
        chunk,
        drawer.drawn.depth_centre,
        *drawer.gap_reach,
    );
    let Some(under_way) = drawer.drawn.under_way.get(&chunk) else {
        return false;
    };
    if under_way.stamp == shown.chunk_stamp(chunk)
        && under_way.block_stamp == shown.chunk_block_stamp(chunk)
        && under_way.shading == shading
    {
        return true;
    }
    drawer.drawn.under_way.remove(&chunk);
    false
}

/// Has the faces of `chunk` worked out on the other cores of `pool`, from a
/// copy of `shown` (issue #750), unless they are already being worked out
/// from the blocks it holds now. `false` where the world gives no copy:
/// then the frame has to draw the chunk itself.
fn work_out_elsewhere<W: DrawnWorld>(
    drawer: &mut Drawer<W>,
    shown: &W,
    pool: &AsyncComputeTaskPool,
    chunk: IVec2,
) -> bool {
    if under_way_as_it_is(drawer, shown, chunk) {
        return true;
    }
    let Some(copy) = shown.copy_around(chunk) else {
        return false;
    };
    let shading = chunk_shading(
        drawer.drawn.shading,
        chunk,
        drawer.drawn.depth_centre,
        *drawer.gap_reach,
    );
    let keep = shown.keeps_faces(chunk);
    let task = pool.spawn(async move { work_out_faces(&copy, chunk, shading, keep) });
    drawer.drawn.under_way.insert(
        chunk,
        UnderWay {
            stamp: shown.chunk_stamp(chunk),
            block_stamp: shown.chunk_block_stamp(chunk),
            shading,
            outdated: false,
            task,
        },
    );
    true
}

/// The chunks to look at when the drawn chunks are known from an earlier
/// frame and the world tells which chunks it gave new stamps since (issue
/// #723): those chunks and the ones that waited, in the world's order.
/// `None` when the drawn chunks must be asked for again.
fn chunks_since<W: Resource>(
    drawn: &mut DrawnChunks<W>,
    shown: &impl DrawnWorld,
) -> Option<Vec<IVec2>> {
    let known = drawn.shown.as_mut()?;
    if shown.drawn_layout() != Some(known.layout) {
        return None;
    }
    let latest = shown.latest_stamp()?;
    let restamped = shown.restamped_since(known.stamp)?;
    known.stamp = latest;
    let mut chunks: Vec<(usize, IVec2)> = restamped
        .into_iter()
        .chain(std::mem::take(&mut known.waiting))
        .filter_map(|chunk| known.order.get(&chunk).map(|place| (*place, chunk)))
        .collect();
    chunks.sort_unstable_by_key(|(place, _)| *place);
    chunks.dedup();
    Some(chunks.into_iter().map(|(_, chunk)| chunk).collect())
}

/// Every chunk the world draws, asked of it: the meshes of the chunks no
/// longer drawn are taken away, and so are the faces of chunks the world
/// no longer keeps them for (issue #676). Where the world tells when they
/// change, they are kept for the next frames.
fn all_chunks<W: DrawnWorld>(drawer: &mut Drawer<W>, shown: &W) -> Vec<IVec2> {
    let wanted = shown.drawn_chunks();
    let kept: HashSet<IVec2> = wanted.iter().copied().collect();
    let gone: Vec<IVec2> = drawer
        .drawn
        .chunks
        .keys()
        .filter(|chunk| !kept.contains(chunk))
        .copied()
        .collect();
    drawer
        .drawn
        .under_way
        .retain(|chunk, _| kept.contains(chunk));
    for chunk in gone {
        if let Some(Drawn { meshes, .. }) = drawer.drawn.chunks.remove(&chunk) {
            for (mesh, _) in meshes.into_values() {
                drawer.commands.entity(mesh).try_despawn();
            }
        }
    }
    for (chunk, drawn) in &mut drawer.drawn.chunks {
        if drawn.faces.is_some() && !shown.keeps_faces(*chunk) {
            drawn.faces = None;
            drawn.surroundings = None;
        }
    }
    drawer.drawn.shown = shown
        .drawn_layout()
        .zip(shown.latest_stamp())
        .map(|(layout, stamp)| ShownChunks {
            layout,
            stamp,
            order: wanted
                .iter()
                .enumerate()
                .map(|(place, chunk)| (*chunk, place))
                .collect(),
            waiting: Vec::new(),
        });
    wanted
}

/// Draws one chunk of `shown` again, in place of its old meshes. Where only
/// the faces around a change were drawn again, the meshes of the looks
/// whose faces did not change stay as they are (issue #723).
fn draw_chunk<W: DrawnWorld>(drawer: &mut Drawer<W>, shown: &W, chunk: IVec2) {
    #[cfg(test)]
    {
        drawer.drawn.drawn_in_frame += 1;
    }
    let shading = chunk_shading(
        drawer.drawn.shading,
        chunk,
        drawer.drawn.depth_centre,
        *drawer.gap_reach,
    );
    let mut old = drawer.drawn.chunks.remove(&chunk);
    // The places that changed since the chunk was drawn, where they are all
    // that changed.
    let places = old
        .as_ref()
        .filter(|old| !old.again)
        .and_then(|old| changed_places(shown, chunk, old.stamp));
    let before = old.as_mut().and_then(|old| old.surroundings.take());
    let (surroundings, stayed) = match (before, &places) {
        (Some(before), Some(places)) => {
            let (now, stayed) = before.after(shown, chunk, places);
            (now, Some(stayed))
        }
        _ => (Surroundings::of(shown, chunk), None),
    };
    let (caves, light_mark) = surroundings.marks();
    let (mut old_meshes, old) = match old {
        // Faces of another shading are of no use, and a chunk whose faces
        // were not kept is drawn anew too.
        Some(old) => {
            // Which places sight from the sky reaches (issue #719). Where
            // that changed since the chunk was drawn, a change may have opened
            // or closed a cave: the chunks around it, whose caves it may
            // reach, are drawn whole, and so is the chunk, unless only the
            // changed places themselves differ: the faces that look into
            // them are drawn again anyway.
            if old.caves != caves {
                draw_whole_again(&mut drawer.drawn, chunk, places.as_deref());
            }
            let same_caves = stayed.map_or(old.caves == caves, |stayed| stayed.sight);
            // The light at its faces (issue #219). Where that changed since
            // the chunk was drawn, a change near it moved a light or what
            // light passes: the chunk is drawn whole, and the chunks around
            // it, which the same light may reach, are lit again; unless only
            // the changed places themselves have another light.
            let same_light = stayed.map_or(old.light == light_mark, |stayed| stayed.light);
            if !same_light && !only_relit(&old, shown, chunk) {
                light_again_around(&mut drawer.drawn, chunk);
            }
            let faces = old
                .faces
                .filter(|_| old.shading == shading && same_caves && same_light);
            (old.meshes, faces.map(|faces| (old.stamp, faces)))
        }
        None => (BTreeMap::new(), None),
    };
    let (faces, changed) = redrawn_faces(
        shown,
        chunk,
        old,
        shading,
        surroundings.sky.clone(),
        surroundings.light.clone(),
    );
    let near = in_depth_reach(chunk, drawer.drawn.depth_centre, *drawer.depth_reach);
    let mut meshes = BTreeMap::new();
    for (look, kind) in &faces {
        let kept = changed
            .as_ref()
            .is_some_and(|changed| !changed.contains(look));
        if let Some((entity, material)) = old_meshes.remove(look) {
            if kept {
                meshes.insert(look.clone(), (entity, material));
                continue;
            }
            drawer.commands.entity(entity).try_despawn();
        }
        // Neighbouring faces of one look are joined (issue #672).
        let mesh = kind.joined().mesh().map_err(|error| error.to_string());
        if let Some(shown_mesh) = show_mesh(drawer, look, mesh, near) {
            meshes.insert(look.clone(), shown_mesh);
        }
    }
    for (entity, _) in old_meshes.into_values() {
        drawer.commands.entity(entity).try_despawn();
    }
    let keep = shown.keeps_faces(chunk);
    drawer.drawn.chunks.insert(
        chunk,
        Drawn {
            stamp: shown.chunk_stamp(chunk),
            block_stamp: shown.chunk_block_stamp(chunk),
            meshes,
            near,
            caves,
            light: light_mark,
            relight: false,
            again: false,
            faces: keep.then_some(faces),
            surroundings: keep.then_some(surroundings),
            shading,
        },
    );
}

/// Whether the drawn chunk `old` of `shown` is drawn again only because a
/// change in a chunk around it may have changed its light (issue #219),
/// while none of its own blocks changed. A change reaches no farther with
/// its light than the chunks around its own, so such a chunk does not light
/// the chunks around it again.
fn only_relit(old: &Drawn, shown: &impl DrawnWorld, chunk: IVec2) -> bool {
    old.relight
        && old.stamp == shown.chunk_stamp(chunk)
        && old.block_stamp == shown.chunk_block_stamp(chunk)
}

/// Has the drawn chunks around `chunk` drawn whole again from the next
/// frame on (on other cores where the world gives copies, issue #839),
/// with their light worked out anew: a change in `chunk` changed the light
/// there, and the same light may reach them (issue #219). The brightest light
/// reaches fewer blocks sideways than a chunk is wide, so it reaches no chunk
/// beyond them.
fn light_again_around<W: Resource>(drawn: &mut DrawnChunks<W>, chunk: IVec2) {
    for dz in -1..=1 {
        for dx in -1..=1 {
            let Some(beside) = chunk.checked_add(IVec2::new(dx, dz)) else {
                continue;
            };
            if beside == chunk {
                continue;
            }
            if let Some(other) = drawn.chunks.get_mut(&beside) {
                other.relight = true;
                draw_whole(drawn, beside);
            }
        }
    }
}

/// Shows `mesh`, the faces of `look` in one chunk, with the material of
/// `look`, in the depth pass where `near` (issue #720); `None`, with an
/// error logged, where the mesh could not be built.
fn show_mesh<W: DrawnWorld>(
    drawer: &mut Drawer<W>,
    look: &Look,
    mesh: Result<Mesh, String>,
    near: bool,
) -> Option<(Entity, LookMaterial)> {
    let mesh = match mesh {
        Ok(mesh) => mesh,
        Err(error) => {
            error!(
                "the mesh of {} in the drawn world could not be built: {error}",
                look.id
            );
            return None;
        }
    };
    let material = drawer
        .looks
        .material(look, &mut drawer.stores, &drawer.lookup);
    let mut entity = drawer.commands.spawn((
        WorldMesh::<W>(PhantomData),
        DespawnOnExit(drawer.drawn_in.state),
        Mesh3d(drawer.stores.meshes.add(mesh)),
    ));
    material.put_on(&mut entity, near);
    if look.seen == Seen::Above {
        entity.insert((WaterLayer, Visibility::Inherited));
    }
    if look.deep {
        let visibility = if drawer.caves_shown.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        entity.insert((CaveLayer, visibility));
    }
    Some((entity.id(), material))
}

/// Works out the faces of `chunk` of `shown`, a copy of the world, on
/// another core (issue #750): the whole chunk, shaded as `shading` says,
/// with the mesh of each look, and its faces where `keep` says they are
/// kept ([`DrawnWorld::keeps_faces`]).
fn work_out_faces<W: DrawnWorld>(
    shown: &W,
    chunk: IVec2,
    shading: Shading,
    keep: bool,
) -> WorkedFaces {
    let surroundings = Surroundings::of(shown, chunk);
    let (caves, light) = surroundings.marks();
    let faces = chunk_faces_with(
        shown,
        chunk,
        shading,
        surroundings.sky.clone(),
        surroundings.light.clone(),
    );
    // Neighbouring faces of one look are joined (issue #672).
    let meshes = faces
        .iter()
        .map(|(look, kind)| {
            let mesh = kind.joined().mesh().map_err(|error| error.to_string());
            (look.clone(), mesh)
        })
        .collect();
    WorkedFaces {
        caves,
        light,
        faces: keep.then_some(faces),
        surroundings: keep.then_some(surroundings),
        meshes,
    }
}

/// Shows the chunks whose faces were worked out on other cores and are
/// done (issue #750), each in place of its old meshes, where the world
/// still holds the blocks they were worked out from and the chunk is still
/// to be drawn with their shading. Otherwise they are dropped, and the
/// chunk, which still waits, is worked out again.
fn show_worked_faces<W: DrawnWorld>(drawer: &mut Drawer<W>, shown: &W) {
    let done: Vec<IVec2> = drawer
        .drawn
        .under_way
        .iter()
        .filter(|(_, under_way)| under_way.task.is_finished())
        .map(|(chunk, _)| *chunk)
        .collect();
    for chunk in done {
        let Some(under_way) = drawer.drawn.under_way.remove(&chunk) else {
            continue;
        };
        let worked = bevy::tasks::block_on(under_way.task);
        let shading = chunk_shading(
            drawer.drawn.shading,
            chunk,
            drawer.drawn.depth_centre,
            *drawer.gap_reach,
        );
        if under_way.stamp != shown.chunk_stamp(chunk)
            || under_way.block_stamp != shown.chunk_block_stamp(chunk)
            || under_way.shading != shading
        {
            continue;
        }
        if let Some(old) = drawer.drawn.chunks.remove(&chunk) {
            // A change opened or closed a cave the chunks around may reach
            // (issue #719), as in [`draw_chunk`].
            if old.caves != worked.caves {
                draw_whole_again(&mut drawer.drawn, chunk, None);
            }
            // The light changed, as in [`draw_chunk`].
            if old.light != worked.light && !only_relit(&old, shown, chunk) {
                light_again_around(&mut drawer.drawn, chunk);
            }
            for (entity, _) in old.meshes.into_values() {
                drawer.commands.entity(entity).try_despawn();
            }
        }
        let near = in_depth_reach(chunk, drawer.drawn.depth_centre, *drawer.depth_reach);
        let keep = shown.keeps_faces(chunk);
        let mut meshes = BTreeMap::new();
        for (look, mesh) in worked.meshes {
            if let Some(shown_mesh) = show_mesh(drawer, &look, mesh, near) {
                meshes.insert(look, shown_mesh);
            }
        }
        drawer.drawn.chunks.insert(
            chunk,
            Drawn {
                stamp: under_way.stamp,
                block_stamp: under_way.block_stamp,
                meshes,
                near,
                caves: worked.caves,
                light: worked.light,
                relight: false,
                again: false,
                faces: worked.faces.filter(|_| keep),
                surroundings: worked.surroundings.filter(|_| keep && !under_way.outdated),
                shading,
            },
        );
    }
}

/// Has the drawn chunks around `chunk` drawn whole again from the next
/// frame on (on other cores where the world gives copies, issue #839): a
/// change in `chunk` may have opened or closed a cave they reach (issue #719).
/// Where the changed places are known, the chunks whose caves none of them can
/// touch are left as they are, and so are those that followed the change
/// ([`follow_around`]).
fn draw_whole_again<W: Resource>(
    drawn: &mut DrawnChunks<W>,
    chunk: IVec2,
    places: Option<&[IVec3]>,
) {
    for (dx, dz) in (-1..=1).flat_map(|dz| (-1..=1).map(move |dx| (dx, dz))) {
        let Some(beside) = chunk.checked_add(IVec2::new(dx, dz)) else {
            continue;
        };
        let followed = |places: &[IVec3]| {
            let other = drawn.chunks.get(&beside);
            other.is_some_and(|other| other.surroundings.is_some())
                || !places.iter().any(|pos| caves::looks_at(beside, *pos))
        };
        if beside != chunk && !places.is_some_and(followed) {
            draw_whole(drawn, beside);
        }
    }
}

/// The places whose changes gave `chunk` a new stamp after `stamp`, each once,
/// in a fixed order, where the world knows them all.
fn changed_places(shown: &impl DrawnWorld, chunk: IVec2, stamp: u64) -> Option<Vec<IVec3>> {
    let mut places = shown.changed_since(chunk, stamp)?;
    places.sort_unstable_by_key(|pos| (pos.x, pos.y, pos.z));
    places.dedup();
    Some(places)
}

/// Brings the [`Surroundings`] of the chunks around `chunk`, whose blocks
/// changed, up to date with the changed places that lie in what they were
/// worked out from. A chunk whose faces look into another place that sight
/// from the sky now reaches or no longer does is drawn whole again. Where the
/// changed places are not known, or their light may have changed, the
/// surroundings are forgotten instead, and `draw_chunk` tells which chunks are
/// drawn again.
fn follow_around<W: DrawnWorld>(drawn: &mut DrawnChunks<W>, shown: &W, chunk: IVec2) {
    let old = drawn.chunks.get(&chunk);
    let places = old.and_then(|old| changed_places(shown, chunk, old.stamp));
    // The light at the changed places now, where it is as before at every
    // other place.
    let lights = old
        .filter(|old| !old.again)
        .and_then(|old| old.surroundings.as_ref())
        .and_then(|before| before.light.as_ref())
        .zip(places.as_ref())
        .and_then(|(light, places)| light.lights_after(shown, places));
    for (dx, dz) in (-1..=1).flat_map(|dz| (-1..=1).map(move |dx| (dx, dz))) {
        let Some(beside) = chunk.checked_add(IVec2::new(dx, dz)) else {
            continue;
        };
        if beside == chunk {
            continue;
        }
        let touches = |looks_at: fn(IVec2, IVec3) -> bool, own: &[IVec3]| {
            places.as_ref().is_none_or(|places| {
                let mut others = places.iter().filter(|pos| !own.contains(pos));
                others.any(|pos| looks_at(beside, *pos))
            })
        };
        if let Some(under_way) = drawn.under_way.get_mut(&beside) {
            under_way.outdated |=
                touches(caves::looks_at, &[]) || touches(chunk_light::looks_at, &[]);
        }
        let Some(other) = drawn.chunks.get_mut(&beside) else {
            continue;
        };
        let Some(before) = &mut other.surroundings else {
            continue;
        };
        // The changes the world names as the chunk's own are looked at when
        // it is drawn, but the others can only be followed together with them.
        let mut own = changed_places(shown, beside, other.stamp).unwrap_or_default();
        let sight = touches(caves::looks_at, &own);
        let (Some(lights), Some(places)) = (&lights, &places) else {
            if sight || touches(chunk_light::looks_at, &own) {
                other.surroundings = None;
            }
            continue;
        };
        if touches(|chunk, pos| chunk_light::lies_around(chunk, pos, 1), &own) {
            // Its faces look at a block diagonally across its corner, which
            // the world does not name as a change of the chunk's own.
            draw_whole(drawn, beside);
            continue;
        }
        // Kept right for the next change near them.
        if let Some(light) = &mut before.light
            && places.iter().any(|pos| chunk_light::keeps(beside, *pos))
        {
            Arc::make_mut(light).take_over(shown, beside, places, lights);
            other.light = ChunkLight::mark_of(Some(light));
        }
        let (true, Some(sky)) = (sight, &mut before.sky) else {
            continue;
        };
        own.extend(places.iter().filter(|pos| caves::looks_at(beside, **pos)));
        match SkyReach::clone(sky).after(shown, &own) {
            Some((now, false)) => *sky = Arc::new(now),
            _ => draw_whole(drawn, beside),
        }
    }
}

/// Has the drawn chunk `chunk` drawn whole again from the next frame on.
fn draw_whole<W: Resource>(drawn: &mut DrawnChunks<W>, chunk: IVec2) {
    let Some(other) = drawn.chunks.get_mut(&chunk) else {
        return;
    };
    // Without its faces it is drawn whole.
    other.again = true;
    other.faces = None;
    other.surroundings = None;
    // Worked out from the blocks before the change.
    drawn.under_way.remove(&chunk);
    drawn.waiting = true;
    if let Some(known) = &mut drawn.shown {
        known.waiting.push(chunk);
    }
}

/// The faces of `chunk` now, given the stamp it was last drawn at and the
/// faces it was drawn with, if it was drawn before. When the world tells
/// which places changed since, only the blocks next to them are drawn
/// again, so a fluid step that changes a few blocks costs a few blocks, not
/// whole chunks (issue #499); otherwise the whole chunk is. With the
/// faces, the looks whose faces changed, where only the faces around a
/// change were drawn again; `None` where the whole chunk was.
fn redrawn_faces<W: DrawnWorld>(
    shown: &W,
    chunk: IVec2,
    old: Option<(u64, BTreeMap<Look, Faces>)>,
    shading: Shading,
    sky: Option<Arc<SkyReach>>,
    light: Option<Arc<ChunkLight>>,
) -> (BTreeMap<Look, Faces>, Option<BTreeSet<Look>>) {
    let whole = || {
        let faces = chunk_faces_with(shown, chunk, shading, sky.clone(), light.clone());
        (faces, None)
    };
    let Some((stamp, mut faces)) = old else {
        return whole();
    };
    let Some(places) = changed_places(shown, chunk, stamp) else {
        return whole();
    };
    let Some(low) = chunk.checked_mul(IVec2::splat(CHUNK_SIDE)) else {
        return whole();
    };
    // The blocks a drawing of the whole chunk would draw.
    let highest = shown.chunk_highest(chunk);
    let inside = |pos: IVec3| {
        let at = pos.xz() - low;
        at.cmpge(IVec2::ZERO).all()
            && at.cmplt(IVec2::splat(CHUNK_SIDE)).all()
            && (0..=highest).contains(&pos.y)
    };
    // Each changed place with what the faces of the
    // blocks around it look at: one block more on every side. The blocks
    // of all places are numbered alike, so their faces join the same looks.
    let palette = Rc::new(RefCell::new(Palette::new()));
    let places: Vec<(IVec3, Snapshot<W>)> = places
        .into_iter()
        .map(|place| {
            let mut snapshot = Snapshot::sharing(
                shown,
                place.saturating_sub(IVec3::splat(2)),
                place.saturating_add(IVec3::splat(2)),
                Rc::clone(&palette),
            );
            snapshot.solid_leaves = shading.solid_leaves;
            snapshot.sky = sky.clone();
            snapshot.light = light.clone();
            (place, snapshot)
        })
        .collect();
    let touched = |place: IVec3, snapshot: &Snapshot<W>| {
        let mut blocks: Vec<IVec3> = around(place).collect();
        blocks.extend(water_above(snapshot, place, highest));
        blocks.extend(leaves_beyond(snapshot, place));
        blocks
    };
    let changed: HashSet<IVec3> = places
        .iter()
        .flat_map(|(place, snapshot)| touched(*place, snapshot))
        .filter(|pos| inside(*pos))
        .collect();
    if changed.is_empty() {
        return (faces, Some(BTreeSet::new()));
    }
    // The looks that lose faces, and below the ones that gain faces.
    let mut looks = BTreeSet::new();
    for (look, kind) in &mut faces {
        let before = kind.blocks.len();
        kind.retain_blocks(|block| !changed.contains(&block));
        if kind.blocks.len() != before {
            looks.insert(look.clone());
        }
    }
    let mut groups = Groups::of(faces, shown, &palette);
    let mut drawn = HashSet::new();
    for (place, snapshot) in &places {
        for pos in touched(*place, snapshot) {
            if changed.contains(&pos) && drawn.insert(pos) {
                add_block_faces(&mut groups, snapshot, pos, shading);
            }
        }
    }
    let (faces, gained) = groups.into_looks_and_gained(&palette);
    looks.extend(gained.into_iter().map(|look| shaded_look(look, shading)));
    let mut faces = with_whole_leaves(faces, shading);
    faces.retain(|_, kind| !kind.positions.is_empty());
    (faces, Some(looks))
}

/// The leaves two blocks from `place` straight along an axis, behind leaves
/// next to it: whether the leaves next to it lie inside a crown follows
/// `place`, and with it whether the face of the leaves beyond that touches
/// them is drawn (issue #671).
fn leaves_beyond(shown: &Snapshot<impl DrawnWorld>, place: IVec3) -> Vec<IVec3> {
    let is_leaves = |at: IVec3| shown.kind(shown.block(at).kind).leaves;
    CUBE_FACES
        .iter()
        .map(|(normal, _)| *normal)
        .filter(|normal| is_leaves(place.saturating_add(*normal)))
        .map(|normal| place.saturating_add(normal * 2))
        .filter(|beyond| is_leaves(*beyond))
        .collect()
}

/// The water above `place`, up to `highest`, whose surface counts the
/// water below it, so a change at `place` can change it (issue #670).
fn water_above(shown: &Snapshot<impl DrawnWorld>, place: IVec3, highest: i32) -> Vec<IVec3> {
    let mut blocks = Vec::new();
    let mut at = place.saturating_add(IVec3::Y);
    while at.y <= highest && is_water(shown, at) {
        blocks.push(at);
        at = at.saturating_add(IVec3::Y);
    }
    blocks
}

/// The blocks whose faces a change at `pos` can change: `pos` and the 26
/// blocks around it, whose faces and water corners look at it.
fn around(pos: IVec3) -> impl Iterator<Item = IVec3> {
    (-1..=1).flat_map(move |dy| {
        (-1..=1)
            .flat_map(move |dz| (-1..=1).map(move |dx| pos.saturating_add(IVec3::new(dx, dy, dz))))
    })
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

/// The faces of one block kind, ready to become a mesh. The direction and
/// the colour of each corner are kept packed, as the graphics chip reads
/// them (issue #707): a direction is one of a few, and a colour is shown in
/// a few hundred steps, so a byte for each of their parts says all.
#[derive(Default, Clone)]
pub(super) struct Faces {
    pub(super) positions: Vec<[f32; 3]>,
    /// The outward direction of each corner, as [`pack_normal`] keeps it.
    pub(super) normals: Vec<[i8; 4]>,
    pub(super) uvs: Vec<[f32; 2]>,
    /// The brightness of each corner as a colour, where the faces are
    /// shaded ([`Shading`]), as [`pack_colour`] keeps it; empty where they
    /// are not.
    pub(super) colors: Vec<[u8; 4]>,
    /// The light at each corner, as [`pack_light`] keeps it (issue #219);
    /// empty while every face lies in the open and none is lit by a block.
    pub(super) lights: Vec<[u16; 2]>,
    pub(super) indices: Vec<u32>,
    /// The block each face belongs to, one per face, where the faces of
    /// the drawn world note it, so that the faces of a few blocks can be
    /// drawn again (issue #499).
    blocks: Vec<IVec3>,
}

impl Faces {
    /// Adds the face of the block at `block` with the corners `corners`, in
    /// counter-clockwise order seen from the side it faces, its outward
    /// direction `normal`, the texture coordinates `uvs` of its corners, their
    /// colours, where the faces are coloured, its cut into two triangles,
    /// `order`, as [`quad_order`] gives it, and the light on it, `light`.
    #[allow(
        clippy::too_many_arguments,
        reason = "each argument is one part of the face"
    )]
    fn push_face(
        &mut self,
        block: IVec3,
        corners: [[f32; 3]; 4],
        normal: IVec3,
        uvs: [[f32; 2]; 4],
        colours: Option<[[f32; 4]; 4]>,
        order: [u32; 6],
        light: Lit,
    ) {
        let Ok(first) = u32::try_from(self.positions.len()) else {
            return;
        };
        self.positions.extend(corners);
        self.normals.extend([pack_normal(normal); 4]);
        self.uvs.extend(uvs);
        if let Some(colours) = colours {
            self.colors.extend(colours.map(pack_colour));
        }
        self.push_light(pack_light(light), 4);
        self.indices.extend(order.map(|i| first + i));
        self.blocks.push(block);
    }

    /// Gives the last `corners` corners the light `packed`, as
    /// [`pack_light`] keeps it. The lights are kept only once a face does not
    /// lie in the open without light from blocks: then every corner before has
    /// its own, open and unlit.
    pub(super) fn push_light(&mut self, packed: [u16; 2], corners: usize) {
        if packed == [0; 2] && self.lights.is_empty() {
            return;
        }
        let before = self.positions.len().saturating_sub(corners);
        self.lights.resize(before, [0; 2]);
        self.lights
            .extend(std::iter::repeat_n(packed, self.positions.len() - before));
    }

    /// The light at the corner `corner`, as [`pack_light`] keeps it.
    pub(super) fn light_of(&self, corner: usize) -> [u16; 2] {
        self.lights.get(corner).copied().unwrap_or_default()
    }

    /// Keeps only the faces of the blocks `keep` accepts.
    fn retain_blocks(&mut self, keep: impl Fn(IVec3) -> bool) {
        let mut kept = 0;
        for quad in 0..self.blocks.len() {
            if !keep(self.blocks[quad]) {
                continue;
            }
            self.blocks[kept] = self.blocks[quad];
            for (to, from) in (kept * 4..kept * 4 + 4).zip(quad * 4..quad * 4 + 4) {
                self.positions[to] = self.positions[from];
                self.normals[to] = self.normals[from];
                self.uvs[to] = self.uvs[from];
                if let Some(colour) = self.colors.get(from).copied() {
                    self.colors[to] = colour;
                }
                if let Some(light) = self.lights.get(from).copied() {
                    self.lights[to] = light;
                }
            }
            // The two triangles keep the cut of their face (`quad_order`).
            let (Ok(old_first), Ok(new_first)) = (u32::try_from(quad * 4), u32::try_from(kept * 4))
            else {
                break;
            };
            for (to, from) in (kept * 6..kept * 6 + 6).zip(quad * 6..quad * 6 + 6) {
                let corner = self
                    .indices
                    .get(from)
                    .map_or(0, |i| i.saturating_sub(old_first));
                self.indices[to] = new_first + corner;
            }
            kept += 1;
        }
        self.blocks.truncate(kept);
        self.positions.truncate(kept * 4);
        self.normals.truncate(kept * 4);
        self.uvs.truncate(kept * 4);
        self.colors.truncate(kept * 4);
        self.lights.truncate(kept * 4);
        self.indices.truncate(kept * 6);
    }

    /// The mesh of the faces, for the graphics chip: the directions and
    /// colours packed as they are kept (issue #707), and the corners
    /// counted in two bytes where there are few enough of them.
    pub(super) fn mesh(self) -> Result<Mesh, impl std::fmt::Display> {
        let indices = if self.positions.len() <= usize::from(u16::MAX) + 1 {
            Indices::U16(
                self.indices
                    .iter()
                    .map(|&i| u16::try_from(i).unwrap_or(u16::MAX))
                    .collect(),
            )
        } else {
            Indices::U32(self.indices)
        };
        let corners = self.positions.len();
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .try_with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .and_then(|mesh| {
            mesh.try_with_inserted_attribute(
                PACKED_NORMAL,
                VertexAttributeValues::Snorm8x4(self.normals),
            )
        })
        .and_then(|mesh| mesh.try_with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs))
        .and_then(|mesh| {
            if self.colors.is_empty() {
                Ok(mesh)
            } else {
                mesh.try_with_inserted_attribute(
                    PACKED_COLOUR,
                    VertexAttributeValues::Unorm8x4(self.colors),
                )
            }
        })
        .and_then(|mesh| {
            if self.lights.is_empty() {
                Ok(mesh)
            } else {
                let mut lights = self.lights;
                lights.resize(corners, [0; 2]);
                mesh.try_with_inserted_attribute(
                    PACKED_LIGHT,
                    VertexAttributeValues::Unorm16x2(lights),
                )
            }
        })
        .and_then(|mesh| mesh.try_with_inserted_indices(indices))
    }
}

/// The engine's direction of a corner, in four signed bytes, each part from
/// -1 to 1 in steps of a 127th: the engine's shaders read it as they read
/// its own (issue #707).
pub(super) const PACKED_NORMAL: MeshVertexAttribute = MeshVertexAttribute {
    format: VertexFormat::Snorm8x4,
    ..Mesh::ATTRIBUTE_NORMAL
};

/// The engine's colour of a corner, in four bytes, each part from 0 to 1
/// in steps of a 255th: the engine's shaders read it as they read its own
/// (issue #707).
pub(super) const PACKED_COLOUR: MeshVertexAttribute = MeshVertexAttribute {
    format: VertexFormat::Unorm8x4,
    ..Mesh::ATTRIBUTE_COLOR
};

/// The light at a corner, in the engine's second texture coordinates, which
/// the block material uses for nothing else: how bright the light from blocks
/// shows (issue #219), and how much of the light of the sky by day is lost on
/// the way to the face (issue #189), as [`pack_light`] keeps them, in two
/// bytes each. The lighting step of blocks reads it (`super::block_light`).
pub(super) const PACKED_LIGHT: MeshVertexAttribute = MeshVertexAttribute {
    format: VertexFormat::Unorm16x2,
    ..Mesh::ATTRIBUTE_UV_1
};

/// The share of full daylight the brightest block light shows with
/// (`game-mechanics/LIGHT.md`, Light sources): 9 tenths.
const BRIGHTEST_BLOCK_LIGHT_SHARE: f32 = 0.9;

/// The light `lit` as [`PACKED_LIGHT`] keeps it, from 0 to 1 in steps of the
/// highest number. First how bright a face lit by its light from blocks
/// shows, as a share of full daylight: the levels show in even steps, and the
/// brightest level shows at [`BRIGHTEST_BLOCK_LIGHT_SHARE`] of full daylight
/// (`game-mechanics/LIGHT.md`, Light sources). Then the levels of light from
/// the sky it lacks, as a share of all levels: 0 in the open.
pub(super) fn pack_light(lit: Lit) -> [u16; 2] {
    let brightest = crate::light::BRIGHTEST;
    let level = u16::from(lit.blocks.min(brightest));
    let lost = u16::from(lit.lost.min(brightest)) * (u16::MAX / u16::from(brightest));
    // One level's step, whole, so that every step is the same.
    let step = (f32::from(u16::MAX) * BRIGHTEST_BLOCK_LIGHT_SHARE / f32::from(brightest)).round();
    [level * step as u16, lost]
}

/// The share of full daylight the light from blocks has that [`pack_light`]
/// kept as `packed`, as the lighting step of blocks reads it.
#[cfg(test)]
pub(super) fn unpack_light(packed: [u16; 2]) -> f32 {
    f32::from(packed[0]) / f32::from(u16::MAX)
}

/// The direction `normal`, whose parts are -1, 0 or 1, as [`PACKED_NORMAL`]
/// keeps it: each part exactly.
pub(super) fn pack_normal(normal: IVec3) -> [i8; 4] {
    let part = |n: i32| match n.signum() {
        1 => i8::MAX,
        -1 => -i8::MAX,
        _ => 0,
    };
    [part(normal.x), part(normal.y), part(normal.z), 0]
}

/// The direction [`pack_normal`] kept as `packed`.
pub(super) fn unpack_normal(packed: [i8; 4]) -> IVec3 {
    IVec3::new(
        i32::from(packed[0].signum()),
        i32::from(packed[1].signum()),
        i32::from(packed[2].signum()),
    )
}

/// The colour `colour`, whose parts lie from 0 to 1, as [`PACKED_COLOUR`]
/// keeps it: each part to the nearest 255th.
pub(super) fn pack_colour(colour: [f32; 4]) -> [u8; 4] {
    colour.map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// The colour [`pack_colour`] kept as `packed`, as the shaders read it.
#[cfg(test)]
pub(super) fn unpack_colour(packed: [u8; 4]) -> [f32; 4] {
    packed.map(|part| f32::from(part) / 255.0)
}

#[cfg(test)]
impl Faces {
    /// The outward direction of the corner `corner`.
    pub(super) fn normal_at(&self, corner: usize) -> IVec3 {
        unpack_normal(self.normals[corner])
    }

    /// The colour of the corner `corner`, where the faces have colours, as
    /// the shaders read it.
    pub(super) fn colour_at(&self, corner: usize) -> Option<[f32; 4]> {
        self.colors.get(corner).map(|colour| unpack_colour(*colour))
    }
}

/// How a block face looks: its kind's full id, the texture it shows,
/// whether it is a flowing fluid rather than a still one, whether it is
/// water that falls straight down, and from which side it is seen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) struct Look {
    pub(super) id: String,
    pub(super) texture: Option<String>,
    pub(super) flowing: bool,
    pub(super) falling: bool,
    pub(super) seen: Seen,
    /// Whether a cut-out look is drawn whole, without the gaps of its
    /// texture: leaves of a crown drawn solid (issue #721).
    pub(super) whole: bool,
    /// Whether the faces look into a cave closed to the sky (issue #719).
    pub(super) deep: bool,
}

/// From which side a face is seen. Every face but the surface of water is
/// seen from its outside, or from both sides where its material says so;
/// the surface of water is two faces, one for each side (issue #670).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum Seen {
    /// As every face: as its material says.
    #[default]
    Both,
    /// The surface of water seen from above.
    Above,
    /// The surface of water seen from below.
    Below,
}

/// Whether the block at `pos` is water.
fn is_water(shown: &Snapshot<impl DrawnWorld>, pos: IVec3) -> bool {
    shown.kind(shown.block(pos).kind).water
}

/// How high the water at `pos` reaches within its block, from 0 to 1, or
/// `None` where there is no water. Still water, falling water and water
/// under water fill their block; flowing water is shallower the higher its
/// level, the farther it is from its still water.
fn water_height(shown: &Snapshot<impl DrawnWorld>, pos: IVec3) -> Option<f32> {
    water_height_of(
        |at| {
            let block = shown.block(at);
            shown.kind(block.kind).water.then_some(block.level)
        },
        pos,
    )
}

/// Whether the eye at `eye` is under water: inside a water block and below
/// the height its water reaches there (`specification/FLUIDS.md`, The
/// player and water). Feet in water with the eye above it are not.
pub fn eye_in_water(shown: &impl DrawnWorld, eye: Vec3) -> bool {
    if !eye.is_finite() {
        return false;
    }
    let pos = eye.floor().as_ivec3();
    water_height_of(
        |at| {
            let cell = shown.cell(at);
            (cell.id == Some(WATER_ID)).then_some(cell.level)
        },
        pos,
    )
    .is_some_and(|height| eye.y - pos.y as f32 <= height)
}

/// [`water_height`], with the water of each block told by `water`: `None`
/// where a block holds no water, otherwise the water's fluid level.
pub(crate) fn water_height_of(
    water: impl Fn(IVec3) -> Option<Option<u8>>,
    pos: IVec3,
) -> Option<f32> {
    let level = water(pos)?;
    if water(pos.saturating_add(IVec3::Y)).is_some() {
        return Some(1.0);
    }
    Some(match level {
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
fn water_corner(
    shown: &Snapshot<impl DrawnWorld>,
    pos: IVec3,
    corner_x: i32,
    corner_z: i32,
) -> f32 {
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

/// Whether a block of the kind `kind` that can be seen through hides the
/// faces of a block of its own kind that touches it. Water does: two water
/// blocks show one surface. Leaves do not always: through the gaps of a
/// leaves block on the outside of a crown the player sees the leaves behind
/// it, so a crown is not hollow (see [`inner_leaves`]).
fn hides_its_own_kind(kind: &KindInfo) -> bool {
    !kind.leaves
}

/// Whether the block at `pos` stops sight into a crown of leaves: a block
/// that cannot be seen through, or leaves.
fn closes_a_crown(shown: &Snapshot<impl DrawnWorld>, pos: IVec3) -> bool {
    let block = shown.block(pos);
    block.solid() && (!block.see_through() || shown.kind(block.kind).leaves)
}

/// Whether the leaves block at `pos` lies inside a crown, with leaves or
/// blocks that cannot be seen through on all six sides, as `closes` tells
/// ([`closes_a_crown`]). No eye looks into it, so the faces of the leaves
/// beside it that touch it are hidden (issue #671); the faces that touch a
/// leaves block on the outside of the crown stay, so its gaps show the
/// leaves behind it.
fn inner_leaves(closes: impl Fn(IVec3) -> bool, pos: IVec3) -> bool {
    CUBE_FACES
        .iter()
        .all(|(normal, _)| closes(pos.saturating_add(*normal)))
}

/// Whether the face of a block of the kind `kind` that touches the block at
/// `beside` is hidden: a block hides it, unless that block can be seen
/// through and is of another kind (water does not hide the ground under
/// it, but does hide water), or of a kind that does not hide its own:
/// leaves hide leaves only inside a crown ([`inner_leaves`]).
fn covered_by(shown: &Snapshot<impl DrawnWorld>, beside: IVec3, kind: u32) -> bool {
    let block = shown.block(beside);
    if !block.solid() {
        return false;
    }
    if !block.see_through() {
        return true;
    }
    if block.kind != kind {
        return false;
    }
    hides_its_own_kind(&shown.kind(kind))
        || shown.solid_leaves
        || inner_leaves(|at| closes_a_crown(shown, at), beside)
}

/// Whether the face of the block at `pos` that touches `beside` is hidden,
/// as [`covered_by`] tells.
pub(super) fn hidden(shown: &impl DrawnWorld, pos: IVec3, beside: IVec3) -> bool {
    // The block beside and the six around it, which tell whether it lies
    // inside a crown of leaves; `pos` is one of them.
    let around = Snapshot::of(
        shown,
        beside.saturating_sub(IVec3::ONE),
        beside.saturating_add(IVec3::ONE),
    );
    around.hidden(around.block(pos).kind, beside)
}

/// The faces of the shown square, by look, with a face only where a block
/// borders air, the edge of the square or a block it can be seen through.
pub(super) fn block_faces(shown: &impl DrawnWorld) -> BTreeMap<Look, Faces> {
    let width = shown.width();
    faces_in(
        shown,
        0..width,
        0..width,
        shown.highest_level(),
        Shading::NONE,
        None,
        None,
    )
}

/// The faces of the blocks of one chunk, by look, as [`block_faces`] gives
/// them, unshaded.
#[cfg(test)]
pub(super) fn chunk_faces(shown: &impl DrawnWorld, chunk: IVec2) -> BTreeMap<Look, Faces> {
    shaded_chunk_faces(shown, chunk, Shading::NONE)
}

/// The faces of the blocks of one chunk, by look, shaded as `shading` says.
#[cfg(test)]
fn shaded_chunk_faces(
    shown: &impl DrawnWorld,
    chunk: IVec2,
    shading: Shading,
) -> BTreeMap<Look, Faces> {
    let sky = closed_caves(shown, chunk);
    let light = ChunkLight::of(shown, chunk).map(Arc::new);
    chunk_faces_with(shown, chunk, shading, sky, light)
}

/// Where `shown` hides caves closed to the sky (issue #719), which places
/// of `chunk` and around it sight from the sky reaches.
fn closed_caves(shown: &impl DrawnWorld, chunk: IVec2) -> Option<Arc<SkyReach>> {
    if !shown.hides_caves() {
        return None;
    }
    SkyReach::of(shown, chunk).map(Arc::new)
}

/// [`shaded_chunk_faces`], with the faces that look into a place `sky`
/// does not reach in looks of their own, lit by `light`.
fn chunk_faces_with(
    shown: &impl DrawnWorld,
    chunk: IVec2,
    shading: Shading,
    sky: Option<Arc<SkyReach>>,
    light: Option<Arc<ChunkLight>>,
) -> BTreeMap<Look, Faces> {
    let Some(corner) = chunk
        .x
        .checked_mul(CHUNK_SIDE)
        .zip(chunk.y.checked_mul(CHUNK_SIDE))
    else {
        return BTreeMap::new();
    };
    let xs = corner.0..corner.0.saturating_add(CHUNK_SIDE);
    let zs = corner.1..corner.1.saturating_add(CHUNK_SIDE);
    let highest = shown.chunk_highest(chunk);
    faces_in(shown, xs, zs, highest, shading, sky, light)
}

/// What drawing needs of one block: whether it is drawn, its id, whether it
/// can be seen through and its fluid level.
#[derive(Clone, Copy, Default)]
pub struct Cell<'a> {
    /// Whether the block is drawn; air is not.
    pub solid: bool,
    /// The block's full id; `None` for air.
    pub id: Option<&'a str>,
    /// Whether the faces behind the block stay visible.
    pub see_through: bool,
    /// The block's fluid level, if it holds a fluid with a level.
    pub level: Option<u8>,
}

/// What drawing asks of one kind of block, worked out once for each kind a
/// drawing meets, so that drawing a chunk compares numbers instead of ids
/// (issue #722).
#[derive(Clone, Copy, Default)]
struct KindInfo {
    water: bool,
    leaves: bool,
    plant: Option<Plant>,
    /// Water, lava and fire keep their own look and are never shaded.
    keeps_its_look: bool,
    grass_block: bool,
    torch: bool,
    /// The wooden door, drawn as a thin panel.
    door: bool,
    /// The fence, the fence gate, stairs, the bed and the chest, drawn as the boxes
    /// they are built of.
    boxes: bool,
    /// The fence and the fence gate, whose posts and rails leave most of the
    /// ground around them open.
    fence: bool,
    /// The bed, whose picture is as high as its model.
    bed: bool,
    /// Snow, drawn as high as its layers.
    snow: bool,
    /// Whether the look of its faces follows the block's states as well
    /// as its id ([`DrawnWorld::look_follows_states`]).
    follows_states: bool,
}

impl KindInfo {
    /// What drawing asks of the kind `id`; `follows_states` as the world
    /// tells.
    fn of(id: &str, follows_states: bool) -> Self {
        Self {
            water: id == WATER_ID,
            leaves: id == leaves::ID,
            plant: Plant::from_id(id),
            keeps_its_look: keeps_its_look(id),
            grass_block: id == GRASS_BLOCK_ID,
            snow: id == SNOW_ID,
            torch: id == torch::ID,
            door: id == door::ID,
            boxes: shape::is_built_of_boxes(id),
            fence: fence::fence(id).is_some(),
            bed: id == BED.id,
            follows_states,
        }
    }
}

/// A block as drawing keeps it: the number of its kind in the drawing's
/// [`Palette`] (0 for a block without an id), what it is ([`Block::SOLID`]
/// and the other bits) and its fluid level.
#[derive(Clone, Copy, Default)]
struct Block {
    kind: u32,
    bits: u8,
    level: Option<u8>,
}

impl Block {
    /// The block is drawn; air is not.
    const SOLID: u8 = 1;
    /// The faces behind the block stay visible.
    const SEE_THROUGH: u8 = 2;
    /// The block darkens the face corners next to it ([`corner_level`]).
    const DARKENS: u8 = 4;

    fn solid(self) -> bool {
        self.bits & Self::SOLID != 0
    }

    fn see_through(self) -> bool {
        self.bits & Self::SEE_THROUGH != 0
    }

    /// Drawn and cannot be seen through.
    fn opaque(self) -> bool {
        self.bits & (Self::SOLID | Self::SEE_THROUGH) == Self::SOLID
    }

    fn darkens(self) -> bool {
        self.bits & Self::DARKENS != 0
    }
}

/// The texture a face shows, as the number of its name in the drawing's
/// [`Palette`], and the direction its up-down must run along
/// ([`DrawnWorld::face_look`]).
type FaceLook = (u32, Option<IVec3>);

/// The kinds of block and the textures one drawing meets, each numbered the
/// first time it is met, with what drawing asks of each kind and the look of
/// its faces (issue #722).
struct Palette<'a> {
    /// The id of each kind; the first, 0, stands for a block without one.
    names: Vec<Cow<'a, str>>,
    kinds: Vec<KindInfo>,
    /// Each id as the world gave it, by where its text lies, with its
    /// number: the same id is found again without comparing its text.
    met: Vec<(usize, usize, u32)>,
    /// The id met last, as in `met`: neighbouring blocks are mostly of one
    /// kind.
    last: (usize, usize, u32),
    /// The block made last by [`Palette::block`], with where the text of
    /// its id lies, (0, 0) for none, and whether it is solid and can be
    /// seen through.
    last_block: ((usize, usize), bool, bool, Block),
    /// The texture names; the first, 0, stands for none.
    textures: Vec<Option<String>>,
    /// For each kind, the looks of its faces asked of the world so far: by
    /// the number for the states they follow ([`DrawnWorld::look_state`]),
    /// for each direction of [`CUBE_FACES`].
    looks: Vec<Vec<(u32, [Option<FaceLook>; 6])>>,
}

impl<'a> Palette<'a> {
    fn new() -> Self {
        Self {
            names: vec![Cow::Borrowed("")],
            kinds: vec![KindInfo::default()],
            met: Vec::new(),
            last: (0, 0, 0),
            last_block: ((0, 0), false, false, Block::default()),
            textures: vec![None],
            looks: vec![Vec::new()],
        }
    }

    /// The number of the kind `id`, as the world gave it.
    fn kind_of(&mut self, id: &'a str, follows_states: impl Fn(&str) -> bool) -> u32 {
        let at = (id.as_ptr() as usize, id.len());
        if (self.last.0, self.last.1) == at {
            return self.last.2;
        }
        let kind = match self.met.iter().find(|met| (met.0, met.1) == at) {
            Some(met) => met.2,
            None => {
                let kind = self.named(Cow::Borrowed(id), follows_states);
                self.met.push((at.0, at.1, kind));
                kind
            }
        };
        self.last = (at.0, at.1, kind);
        kind
    }

    /// The number of the kind `id`, compared by its text.
    fn named(&mut self, id: Cow<'a, str>, follows_states: impl Fn(&str) -> bool) -> u32 {
        if let Some(kind) = self.names.iter().skip(1).position(|name| *name == id) {
            return kind as u32 + 1;
        }
        self.kinds.push(KindInfo::of(&id, follows_states(&id)));
        self.names.push(id);
        self.looks.push(Vec::new());
        (self.names.len() - 1) as u32
    }

    /// The number of the texture `name`.
    fn texture(&mut self, name: Option<String>) -> u32 {
        match self.textures.iter().position(|known| *known == name) {
            Some(texture) => texture as u32,
            None => {
                self.textures.push(name);
                (self.textures.len() - 1) as u32
            }
        }
    }

    /// `cell` as drawing keeps it.
    fn block(&mut self, cell: Cell<'a>, follows_states: impl Fn(&str) -> bool) -> Block {
        // Neighbouring blocks are mostly of one kind: a block like the one
        // before is that block, with its own fluid level.
        let at = cell
            .id
            .map_or((0, 0), |id| (id.as_ptr() as usize, id.len()));
        let (known, solid, see_through, block) = self.last_block;
        if known == at && solid == cell.solid && see_through == cell.see_through {
            return Block {
                level: cell.level,
                ..block
            };
        }
        let block = self.new_block(cell, follows_states);
        self.last_block = (at, cell.solid, cell.see_through, block);
        block
    }

    /// [`Palette::block`] for a block unlike the one before.
    fn new_block(&mut self, cell: Cell<'a>, follows_states: impl Fn(&str) -> bool) -> Block {
        let kind = cell.id.map_or(0, |id| self.kind_of(id, follows_states));
        let info = self.kinds[kind as usize];
        let mut bits = 0;
        if cell.solid {
            bits |= Block::SOLID;
            // Water, lava, fire, plants and the torch let the light pass
            // (`game-mechanics/BLOCKS.md`, Blocks: plants; Blocks:
            // properties); a door's thin panel and a fence's posts
            // and rails darken no corner.
            let passes_light = kind != 0
                && (info.keeps_its_look
                    || (cell.see_through
                        && (info.plant.is_some() || info.torch || info.door || info.fence)));
            if !passes_light {
                bits |= Block::DARKENS;
            }
        }
        if cell.see_through {
            bits |= Block::SEE_THROUGH;
        }
        Block {
            kind,
            bits,
            level: cell.level,
        }
    }
}

/// The blocks of a box of the world, each read from the world once and
/// kept as numbers, so that drawing the faces of a chunk, which looks at
/// every block and its six neighbours, asks the world for each block only
/// once (issue #492) and compares no ids (issue #722). A place outside the
/// box is read from the world.
struct Snapshot<'a, W> {
    world: &'a W,
    /// The lowest corner of the box.
    min: IVec3,
    /// The size of the box.
    size: IVec3,
    /// The blocks of the box, x fastest, then z, then y.
    blocks: Vec<Block>,
    /// The numbers of the kinds and textures met, which snapshots of one
    /// drawing share.
    palette: Rc<RefCell<Palette<'a>>>,
    /// Whether the world's looks follow the ids
    /// ([`DrawnWorld::looks_follow_ids`]), so that the looks of faces are
    /// asked of it once for each kind, states and direction.
    looks_follow_ids: bool,
    /// Which places sight from the open sky reaches, where the world hides
    /// caves closed to the sky (issue #719).
    sky: Option<Arc<SkyReach>>,
    /// The light at the places the faces look at (issue #219).
    light: Option<Arc<ChunkLight>>,
    /// Where nothing lies below the world's lowest level and no eye looks
    /// up from there, that level: the space below it hides the faces that
    /// point down into it, as a block would (issue #678).
    floor: Option<i32>,
    /// Whether crowns of leaves are drawn solid: leaves then hide the
    /// leaves beside them (issue #721).
    solid_leaves: bool,
}

impl<'a, W: DrawnWorld> Snapshot<'a, W> {
    /// The blocks of `world` from `min` to `max`, both included.
    fn of(world: &'a W, min: IVec3, max: IVec3) -> Self {
        Self::sharing(world, min, max, Rc::new(RefCell::new(Palette::new())))
    }

    /// [`Snapshot::of`], with the kinds and textures numbered in `palette`.
    fn sharing(world: &'a W, min: IVec3, max: IVec3, palette: Rc<RefCell<Palette<'a>>>) -> Self {
        let size = (max - min + IVec3::ONE).max(IVec3::ZERO);
        let count = size
            .to_array()
            .into_iter()
            .map(|side| usize::try_from(side).unwrap_or(0))
            .fold(1, usize::saturating_mul);
        let mut blocks = Vec::with_capacity(count);
        {
            let mut palette = palette.borrow_mut();
            let follows = |id: &str| world.looks_follow_ids() && world.look_follows_states(id);
            world.each_cell(min, max, |cell| blocks.push(palette.block(cell, follows)));
        }
        // A world that gave too few or too many blocks is read block by
        // block.
        let (size, blocks) = if blocks.len() == count {
            (size, blocks)
        } else {
            (IVec3::ZERO, Vec::new())
        };
        Self {
            world,
            min,
            size,
            blocks,
            palette,
            sky: None,
            light: None,
            looks_follow_ids: world.looks_follow_ids(),
            floor: world.closed_below().then(|| world.lowest_level()),
            solid_leaves: false,
        }
    }

    /// Whether `pos` lies in a cave closed to the sky, where the world hides
    /// such caves (issue #719).
    fn in_closed_cave(&self, pos: IVec3) -> bool {
        self.sky.as_ref().is_some_and(|sky| !sky.reaches(pos))
    }

    /// The light at `pos` (issue #219): that of the open where it is not
    /// known.
    fn light_at(&self, pos: IVec3) -> Lit {
        let light = self.light.as_ref();
        light.map_or_else(Lit::default, |light| light.at(pos))
    }

    /// The light on a face of the block at `pos` that looks towards `normal`
    /// ([`ChunkLight::before`]).
    fn light_before(&self, pos: IVec3, normal: IVec3) -> Lit {
        let light = self.light.as_ref();
        light.map_or_else(Lit::default, |light| light.before(pos, normal))
    }

    /// What drawing asks of the kind numbered `kind`.
    fn kind(&self, kind: u32) -> KindInfo {
        self.palette
            .borrow()
            .kinds
            .get(kind as usize)
            .copied()
            .unwrap_or_default()
    }

    /// The block at `pos`.
    fn block(&self, pos: IVec3) -> Block {
        match self.held(pos) {
            Some(block) => *block,
            None => {
                let world = self.world;
                let follows = |id: &str| world.looks_follow_ids() && world.look_follows_states(id);
                self.palette.borrow_mut().block(world.cell(pos), follows)
            }
        }
    }

    /// The block at `pos` if it lies in the box. Drawing a chunk asks this
    /// about a hundred thousand times, so it is plain arithmetic on the
    /// coordinates and copies nothing.
    fn held(&self, pos: IVec3) -> Option<&Block> {
        let x = i64::from(pos.x) - i64::from(self.min.x);
        let y = i64::from(pos.y) - i64::from(self.min.y);
        let z = i64::from(pos.z) - i64::from(self.min.z);
        let (sx, sy, sz) = (
            i64::from(self.size.x),
            i64::from(self.size.y),
            i64::from(self.size.z),
        );
        if x < 0 || y < 0 || z < 0 || x >= sx || y >= sy || z >= sz {
            return None;
        }
        usize::try_from((y * sz + z) * sx + x)
            .ok()
            .and_then(|index| self.blocks.get(index))
    }

    /// The texture of the face of the block of the kind `kind` at `pos`
    /// whose outward direction is `CUBE_FACES[face]`, as
    /// [`DrawnWorld::face_look`] tells. Where the looks follow the ids, it
    /// is asked of the world once for each kind, number for its states
    /// (`state`, [`DrawnWorld::look_state`]) and direction: a chunk shows
    /// thousands of faces of a handful of kinds.
    fn face_look(&self, pos: IVec3, kind: u32, state: u32, face: usize) -> FaceLook {
        let normal = CUBE_FACES[face].0;
        if !self.looks_follow_ids {
            let (texture, along) = self.world.face_look(pos, normal);
            return (self.palette.borrow_mut().texture(texture), along);
        }
        let known = self
            .palette
            .borrow()
            .looks
            .get(kind as usize)
            .and_then(|looks| looks.iter().find(|(known, _)| *known == state))
            .and_then(|(_, faces)| faces[face]);
        if let Some(look) = known {
            return look;
        }
        let (texture, along) = self.world.face_look(pos, normal);
        let mut palette = self.palette.borrow_mut();
        let look = (palette.texture(texture), along);
        if let Some(looks) = palette.looks.get_mut(kind as usize) {
            match looks.iter_mut().find(|(known, _)| *known == state) {
                Some((_, faces)) => faces[face] = Some(look),
                None => {
                    let mut faces = [None; 6];
                    faces[face] = Some(look);
                    looks.push((state, faces));
                }
            }
        }
        look
    }

    /// The looks of the faces of the kind `kind` with the number `state`
    /// for its states, by direction, as far as they are known: each is
    /// asked of the world through [`Snapshot::face_look`] the first time.
    /// None are known where the looks do not follow the ids.
    fn known_looks(&self, kind: u32, state: u32) -> [Option<FaceLook>; 6] {
        if !self.looks_follow_ids {
            return [None; 6];
        }
        self.palette
            .borrow()
            .looks
            .get(kind as usize)
            .and_then(|looks| looks.iter().find(|(known, _)| *known == state))
            .map_or([None; 6], |(_, faces)| *faces)
    }

    /// The number for the states the look of the block of the kind `kind`
    /// at `pos` follows; 0 where it follows none.
    fn look_state(&self, pos: IVec3, kind: u32) -> u32 {
        if self.looks_follow_ids && self.kind(kind).follows_states {
            self.world.look_state(pos)
        } else {
            0
        }
    }

    /// Whether the face of a block of the kind `kind` that touches `beside`
    /// is hidden, as [`hidden`] tells.
    fn hidden(&self, kind: u32, beside: IVec3) -> bool {
        if self.floor.is_some_and(|floor| beside.y < floor) {
            return true;
        }
        covered_by(self, beside, kind)
    }
}

/// The faces of one drawing, by look: each look as the numbers of its kind
/// and texture in the drawing's [`Palette`], so that finding the faces a
/// face joins copies and compares no text (issue #722).
#[derive(Default)]
struct Groups {
    keys: Vec<GroupKey>,
    faces: Vec<Faces>,
    /// Whether each group gained faces since it was made or taken over.
    gained: Vec<bool>,
    /// The group found last: the faces of one block mostly go together.
    last: usize,
}

/// A [`Look`] by the numbers of its kind and texture.
#[derive(Clone, Copy, PartialEq, Eq)]
struct GroupKey {
    kind: u32,
    texture: u32,
    flowing: bool,
    falling: bool,
    seen: Seen,
    deep: bool,
}

impl Groups {
    /// The faces `faces` of an earlier drawing of `world`, numbered in
    /// `palette`.
    fn of<'a>(
        faces: BTreeMap<Look, Faces>,
        world: &impl DrawnWorld,
        palette: &RefCell<Palette<'a>>,
    ) -> Self {
        let mut groups = Self::default();
        let follows = |id: &str| world.looks_follow_ids() && world.look_follows_states(id);
        let mut palette = palette.borrow_mut();
        for (look, faces) in faces {
            groups.keys.push(GroupKey {
                kind: palette.named(Cow::Owned(look.id), follows),
                texture: palette.texture(look.texture),
                flowing: look.flowing,
                falling: look.falling,
                seen: look.seen,
                deep: look.deep,
            });
            groups.faces.push(faces);
            groups.gained.push(false);
        }
        groups
    }

    /// The faces of the look `key`.
    fn entry(&mut self, key: GroupKey) -> &mut Faces {
        if self.keys.get(self.last) != Some(&key) {
            self.last = match self.keys.iter().position(|known| *known == key) {
                Some(found) => found,
                None => {
                    self.keys.push(key);
                    self.faces.push(Faces::default());
                    self.gained.push(false);
                    self.keys.len() - 1
                }
            };
        }
        self.gained[self.last] = true;
        &mut self.faces[self.last]
    }

    /// The faces by look, with the names of their kinds and textures from
    /// `palette`.
    fn into_looks(self, palette: &RefCell<Palette>) -> BTreeMap<Look, Faces> {
        self.into_looks_and_gained(palette).0
    }

    /// [`Groups::into_looks`], and the looks that gained faces.
    fn into_looks_and_gained(
        self,
        palette: &RefCell<Palette>,
    ) -> (BTreeMap<Look, Faces>, Vec<Look>) {
        let palette = palette.borrow();
        let mut looks = BTreeMap::new();
        let mut gained = Vec::new();
        for ((key, faces), grew) in self.keys.into_iter().zip(self.faces).zip(self.gained) {
            let look = Look {
                id: palette.names[key.kind as usize].to_string(),
                texture: palette.textures[key.texture as usize].clone(),
                flowing: key.flowing,
                falling: key.falling,
                seen: key.seen,
                whole: false,
                deep: key.deep,
            };
            if grew {
                gained.push(look.clone());
            }
            looks.insert(look, faces);
        }
        (looks, gained)
    }
}

fn faces_in(
    world: &impl DrawnWorld,
    xs: std::ops::Range<i32>,
    zs: std::ops::Range<i32>,
    highest: i32,
    shading: Shading,
    sky: Option<Arc<SkyReach>>,
    light: Option<Arc<ChunkLight>>,
) -> BTreeMap<Look, Faces> {
    with_whole_leaves(
        faces_of_blocks_in(world, xs, zs, highest, shading, sky, light),
        shading,
    )
}

/// `look` as `shading` draws it: the leaves of a crown drawn solid show
/// whole (issue #721).
fn shaded_look(look: Look, shading: Shading) -> Look {
    let whole = shading.solid_leaves && look.id == leaves::ID;
    Look { whole, ..look }
}

/// `faces` by their looks as `shading` draws them ([`shaded_look`]).
fn with_whole_leaves(faces: BTreeMap<Look, Faces>, shading: Shading) -> BTreeMap<Look, Faces> {
    if !shading.solid_leaves {
        return faces;
    }
    faces
        .into_iter()
        .map(|(look, faces)| (shaded_look(look, shading), faces))
        .collect()
}

/// The faces of the blocks in the box of `xs`, `zs` and the levels up to
/// `highest`, by look, as [`faces_in`] gives them, before crowns drawn
/// solid get their whole look.
fn faces_of_blocks_in(
    world: &impl DrawnWorld,
    xs: std::ops::Range<i32>,
    zs: std::ops::Range<i32>,
    highest: i32,
    shading: Shading,
    sky: Option<Arc<SkyReach>>,
    light: Option<Arc<ChunkLight>>,
) -> BTreeMap<Look, Faces> {
    if xs.is_empty() || zs.is_empty() || highest < 0 {
        return BTreeMap::new();
    }
    // The faces of a block depend on the blocks beside it and on the water
    // around and above them: one block more on every side.
    // Nothing lies below the world's lowest level, so nothing below it is
    // read.
    let lowest = world.lowest_level().max(0);
    let mut snapshot = Snapshot::of(
        world,
        IVec3::new(xs.start - 1, lowest - 1, zs.start - 1),
        IVec3::new(xs.end, highest.saturating_add(2), zs.end),
    );
    snapshot.solid_leaves = shading.solid_leaves;
    snapshot.sky = sky;
    snapshot.light = light;
    let shown = &snapshot;
    let mut groups = Groups::default();
    // Most blocks of a chunk are air or lie deep in the ground, where every
    // face is hidden: they are passed over at once, by plain indexing into
    // the box, which holds every block below and one more on every side
    // (issue #722).
    let (sx, sz) = (shown.size.x as usize, shown.size.z as usize);
    let layer = sx * sz;
    let blocks: &[Block] = &shown.blocks;
    if blocks.len() != layer * shown.size.y as usize {
        // A world that gave too few or too many blocks: each is asked of it.
        for x in xs {
            for z in zs.clone() {
                for y in lowest..=highest {
                    add_block_faces(&mut groups, shown, IVec3::new(x, y, z), shading);
                }
            }
        }
        return groups.into_looks(&shown.palette);
    }
    let enclosed = |i: usize| {
        blocks[i].opaque()
            && blocks[i - 1].opaque()
            && blocks[i + 1].opaque()
            && blocks[i - sx].opaque()
            && blocks[i + sx].opaque()
            && blocks[i - layer].opaque()
            && blocks[i + layer].opaque()
    };
    for x in xs {
        for z in zs.clone() {
            // The box starts one block before the first x, z and level.
            let column = (z - shown.min.z) as usize * sx + (x - shown.min.x) as usize;
            for y in lowest..=highest {
                let i = (y - shown.min.y) as usize * layer + column;
                if blocks[i].solid() && !enclosed(i) {
                    add_block_faces(&mut groups, shown, IVec3::new(x, y, z), shading);
                }
            }
        }
    }
    groups.into_looks(&shown.palette)
}

/// Whether the faces of blocks of `id` keep their own look and are never
/// shaded: water, lava and fire.
fn keeps_its_look(id: &str) -> bool {
    id == WATER_ID || id == LAVA_ID || id == FIRE_ID
}

/// Whether the block at `pos` darkens the face corners next to it: every
/// drawn block but water, lava, fire, plants and the torch, which light
/// passes (`game-mechanics/BLOCKS.md`, Blocks: plants; Blocks: properties).
fn darkens_corners(shown: &Snapshot<impl DrawnWorld>, pos: IVec3) -> bool {
    shown.block(pos).darkens()
}

/// How far below the bottom of its square the torch's picture starts: the
/// picture leaves its lowest row clear, so the stick's foot stands on the
/// bottom of the square, where the torch's shape starts
/// (`game-mechanics/BLOCKS.md`, Blocks: shapes).
const TORCH_PICTURE_DROP: f32 = 1.0 / 16.0;

/// The place of the upward direction in [`CUBE_FACES`].
const UP: usize = 2;

/// Adds the faces of the plant `plant` of the kind `kind` at `pos` to
/// `groups`: moved a little off the middle of its square, and in play,
/// grass and high grass take the colour of the grass top under them. See
/// [`add_crossed_faces`].
fn add_plant_faces<W: DrawnWorld>(
    groups: &mut Groups,
    shown: &Snapshot<W>,
    pos: IVec3,
    kind: u32,
    plant: Plant,
    shading: Shading,
) {
    let tint = if plant.takes_grass_colour() {
        grass_tint(pos - IVec3::Y)
    } else {
        [1.0; 3]
    };
    add_crossed_faces(groups, shown, pos, kind, plant_faces(pos), tint, shading);
}

/// Adds the faces of the torch of the kind `kind` at `pos` to `groups`:
/// upright in the middle of its square, or, set on a side of a block, with
/// its foot against that block and leaning away from it, as its shape is
/// (`game-mechanics/BLOCKS.md`, Blocks: shapes). See [`add_crossed_faces`].
fn add_torch_faces<W: DrawnWorld>(
    groups: &mut Groups,
    shown: &Snapshot<W>,
    pos: IVec3,
    kind: u32,
    shading: Shading,
) {
    let side = shown.world.support_side(pos);
    let mount = torch::Mount::from_face(-side).unwrap_or(torch::Mount::Top);
    let (foot, lean) = torch::foot_and_lean(mount);
    let offset = foot - Vec3::new(0.5, TORCH_PICTURE_DROP, 0.5);
    let shear = lean / torch::HEIGHT;
    let crossed = crossed_faces(pos, offset, shear);
    add_crossed_faces(groups, shown, pos, kind, crossed, [1.0; 3], shading);
}

/// The faces of the wooden door at `pos`: those of the box of its panel, thin,
/// along one edge of its square ([`door::Door::panel`]). Each is given by its
/// place in [`CUBE_FACES`], its direction and its corners, counted from the
/// lowest corner of the square. The face between the two halves and the one on
/// the block under the door are never seen, so of the two flat faces there is
/// only the upper half's top.
pub(super) fn door_faces(
    world: &impl DrawnWorld,
    pos: IVec3,
) -> impl Iterator<Item = (usize, IVec3, [Vec3; 4])> {
    let door = world.door(pos).unwrap_or(door::Door {
        facing: crate::blocks::kinds::stairs::Facing::North,
        half: door::Half::Lower,
        open: false,
        hinge: door::Hinge::Left,
    });
    let (low, high) = door.panel();
    CUBE_FACES
        .into_iter()
        .enumerate()
        .filter(move |(_, (normal, _))| match door.half {
            door::Half::Lower => normal.y == 0,
            door::Half::Upper => normal.y >= 0,
        })
        .map(move |(face, (normal, corners))| {
            let corners = corners.map(|corner| low + Vec3::from_array(corner) * (high - low));
            (face, normal, corners)
        })
}

/// Adds the faces of the wooden door of the kind `kind` at `pos` to
/// `groups` ([`door_faces`]), each showing the texture of its half.
fn add_door_faces<W: DrawnWorld>(
    groups: &mut Groups,
    shown: &Snapshot<W>,
    pos: IVec3,
    kind: u32,
    shading: Shading,
) {
    let state = shown.look_state(pos, kind);
    let deep = shown.in_closed_cave(pos);
    for (face, normal, corners) in door_faces(shown.world, pos) {
        let (texture, along) = shown.face_look(pos, kind, state, face);
        let at = corners.map(|corner| (pos.as_vec3() + corner).to_array());
        let colours = shading.faces.then(|| {
            let brightness = face_brightness(normal);
            [[brightness, brightness, brightness, 1.0]; 4]
        });
        // The door dims the light that passes it, so in its own place there is
        // less than falls on it: a face takes the light in front of it where
        // that is brighter.
        let lit = shown.light_at(pos).or(shown.light_before(pos, normal));
        let faces = groups.entry(GroupKey {
            kind,
            texture,
            flowing: false,
            falling: false,
            seen: Seen::Both,
            deep,
        });
        faces.push_face(
            pos,
            at,
            normal,
            face_uvs(corners.map(|corner| corner.to_array()), along),
            colours,
            quad_order([OPEN_CORNER; 4]),
            lit,
        );
    }
}

/// Adds the faces of the fence, the fence gate, the stairs, the bed or the chest
/// of the kind numbered `kind` at `pos` to `groups`: those of the boxes it is
/// built of (`game-mechanics/BLOCKS.md`, Blocks: shapes), but for those on a side of
/// its square that the block beside it covers.
fn add_boxes_faces<W: DrawnWorld>(
    groups: &mut Groups,
    shown: &Snapshot<W>,
    pos: IVec3,
    kind: u32,
    shading: Shading,
) {
    let picture_height = if shown.kind(kind).bed {
        BED.model_height
    } else {
        1.0
    };
    let state = shown.look_state(pos, kind);
    let deep = shown.in_closed_cave(pos);
    let square = pos.as_vec3();
    for part in box_faces(&shown.world.block_boxes(pos), picture_height) {
        let beside = pos.saturating_add(part.normal);
        if part.on_edge && shown.block(beside).opaque() {
            continue;
        }
        let (texture, _) = shown.face_look(pos, kind, state, part.face);
        let colours = shading.faces.then(|| {
            let brightness = face_brightness(part.normal);
            [[brightness, brightness, brightness, 1.0]; 4]
        });
        // A face takes the light in front of it, so that the inner side of
        // stairs in the wall of a dark house stays dark. Where a full block
        // stands there, only the block's own place is left to look at.
        let lit = if shown.block(beside).opaque() {
            shown.light_at(pos)
        } else {
            shown.light_before(pos, part.normal)
        };
        let faces = groups.entry(GroupKey {
            kind,
            texture,
            flowing: false,
            falling: false,
            seen: Seen::Both,
            deep,
        });
        faces.push_face(
            pos,
            part.corners.map(|corner| (square + corner).to_array()),
            part.normal,
            part.uvs,
            colours,
            quad_order([OPEN_CORNER; 4]),
            lit,
        );
    }
}

/// Adds the two upright faces `crossed` ([`crossed_faces`]) of the block at
/// `pos` to `groups`, each showing the whole picture of the kind `kind`, seen
/// from both sides (`game-mechanics/BLOCKS.md`, Blocks: plants). In play the
/// faces are lit as from above and take the colour `tint`.
fn add_crossed_faces<W: DrawnWorld>(
    groups: &mut Groups,
    shown: &Snapshot<W>,
    pos: IVec3,
    kind: u32,
    crossed: [[Vec3; 4]; 2],
    tint: [f32; 3],
    shading: Shading,
) {
    let (texture, _) = shown.face_look(pos, kind, shown.look_state(pos, kind), UP);
    let faces = groups.entry(GroupKey {
        kind,
        texture,
        flowing: false,
        falling: false,
        seen: Seen::Both,
        // Seen from the place the plant stands in.
        deep: shown.in_closed_cave(pos),
    });
    // Lit by the light in its own place (issue #219).
    let lit = pack_light(shown.light_at(pos));
    let colour = shading.faces.then(|| {
        let brightness = face_brightness(IVec3::Z);
        let [r, g, b] = tint.map(|channel| channel * brightness);
        [r, g, b, 1.0]
    });
    // The corners are in the order of [`CUBE_FACES`], so each face takes the
    // texture as [`FACE_UVS`] lays it.
    for corners in crossed {
        let Ok(first) = u32::try_from(faces.positions.len()) else {
            return;
        };
        for corner in corners {
            faces.positions.push(corner.to_array());
            // Lit as from above, the same on both sides and both faces.
            faces.normals.push(pack_normal(IVec3::Y));
        }
        faces.push_light(lit, 4);
        faces.uvs.extend(FACE_UVS);
        if let Some(colour) = colour {
            faces.colors.extend([pack_colour(colour); 4]);
        }
        faces
            .indices
            .extend(quad_order([OPEN_CORNER; 4]).map(|i| first + i));
        faces.blocks.push(pos);
    }
}

/// How bright the corner `corner` (as in [`CUBE_FACES`]) of the face of the
/// block at `pos` whose outward direction is `normal` is, as
/// [`corner_level`] tells from the three blocks around it in front of the
/// face.
fn corner_level_at(
    shown: &Snapshot<impl DrawnWorld>,
    pos: IVec3,
    normal: IVec3,
    corner: [f32; 3],
) -> u8 {
    let front = pos.saturating_add(normal);
    // Towards the corner along each of the two directions across the face.
    let towards = |axis: usize| {
        let mut step = IVec3::ZERO;
        step[axis] = if corner[axis] > 0.5 { 1 } else { -1 };
        step
    };
    // The two axes across the face: the ones the normal does not run along.
    let (a, b) = match (normal.x, normal.y) {
        (0, 0) => (towards(0), towards(1)),
        (0, _) => (towards(0), towards(2)),
        _ => (towards(1), towards(2)),
    };
    corner_level(
        darkens_corners(shown, front.saturating_add(a)),
        darkens_corners(shown, front.saturating_add(b)),
        darkens_corners(shown, front.saturating_add(a).saturating_add(b)),
    )
}

/// Adds the faces of the block at `pos` to `groups`, by look: a face only
/// where the block borders air or a block it can be seen through.
fn add_block_faces<W: DrawnWorld>(
    groups: &mut Groups,
    shown: &Snapshot<W>,
    pos: IVec3,
    shading: Shading,
) {
    let block = shown.block(pos);
    if !block.solid() || block.kind == 0 {
        return;
    }
    let kind = block.kind;
    let info = shown.kind(kind);
    if let Some(plant) = info.plant {
        add_plant_faces(groups, shown, pos, kind, plant, shading);
        return;
    }
    if info.torch {
        add_torch_faces(groups, shown, pos, kind, shading);
        return;
    }
    if info.door {
        add_door_faces(groups, shown, pos, kind, shading);
        return;
    }
    if info.boxes {
        add_boxes_faces(groups, shown, pos, kind, shading);
        return;
    }
    let level = block.level;
    let water = info.water;
    // Water, lava and fire keep their own look (`specification/WORLD.md`,
    // Shading of blocks).
    let shaded = shading.faces && !info.keeps_its_look;
    let shading = if shaded { shading } else { Shading::NONE };
    let falling = water && level == Some(FALLING_WATER_LEVEL);
    let flowing = !falling && level.is_some_and(|level| level > 0);
    // The top corners of water, lowered to the height of the
    // water there.
    let tops = water
        .then(|| [[0, 0], [0, 1], [1, 0], [1, 1]].map(|[cx, cz]| water_corner(shown, pos, cx, cz)))
        .or_else(|| info.snow.then(|| [shown.world.top_height(pos); 4]));
    // The number for the states the block's look follows, asked of the
    // world once, at its first drawn face.
    // The looks of its faces known so far, taken once for the block.
    let mut looks: Option<(u32, [Option<FaceLook>; 6])> = None;
    for (face, (normal, corners)) in CUBE_FACES.into_iter().enumerate() {
        if shown.hidden(kind, pos + normal) {
            continue;
        }
        let (state, known) = *looks.get_or_insert_with(|| {
            let state = shown.look_state(pos, kind);
            (state, shown.known_looks(kind, state))
        });
        let (texture, along) = match known[face] {
            Some(look) => look,
            None => shown.face_look(pos, kind, state, face),
        };
        // How bright each corner of the face is, where it is shaded.
        let levels = corners.map(|corner| {
            if shading.corners {
                corner_level_at(shown, pos, normal, corner)
            } else {
                OPEN_CORNER
            }
        });
        let at = corners.map(|corner| {
            let height = match tops {
                Some(tops) if corner[1] == 1.0 => {
                    let index = usize::from(corner[0] == 1.0) * 2 + usize::from(corner[2] == 1.0);
                    tops[index]
                }
                _ => corner[1],
            };
            [
                corner[0] + pos.x as f32,
                height + pos.y as f32,
                corner[2] + pos.z as f32,
            ]
        });
        // A face is seen from the place in front of it. The surface of
        // water seen from above is hidden under water already
        // (`super::underwater`), so it is never a cave's.
        let deep = shown.in_closed_cave(pos + normal);
        // It is lit by the light there too (issue #219), or by that of its own
        // place where the block there closes off the side towards it.
        let lit = shown.light_before(pos, normal);
        let look = |seen| GroupKey {
            kind,
            texture,
            flowing,
            falling,
            seen,
            deep: deep && seen != Seen::Above,
        };
        let uvs = face_uvs(corners, along);
        let order = quad_order(levels);
        if water && normal == IVec3::Y {
            // The surface of water is drawn once for each side (issue
            // #670). Seen from above, it is as opaque as the water under
            // it is deep, so deeper water looks darker
            // (`specification/FLUIDS.md`, Water and the world) without a
            // face for each block of depth; seen from below, it has the
            // water's own tint.
            let colour = surface_colour(water_tint(falling, flowing), water_depth(shown, pos));
            let above = groups.entry(look(Seen::Above));
            above.push_face(pos, at, normal, uvs, Some([colour; 4]), order, lit);
            let mut under = at;
            under.reverse();
            let mut under_uvs = uvs;
            under_uvs.reverse();
            let below = groups.entry(look(Seen::Below));
            below.push_face(pos, under, -normal, under_uvs, None, order, lit);
            continue;
        }
        // In play, each grass top is turned and shaded its own way, chosen
        // from its place (issue #574).
        let grass_top = shaded && info.grass_block && normal == IVec3::Y;
        let uvs = if grass_top {
            turned_uvs(uvs, grass_turn(pos))
        } else {
            uvs
        };
        let colours = shaded.then(|| {
            let face = face_brightness(normal);
            let tint = if grass_top { grass_tint(pos) } else { [1.0; 3] };
            levels.map(|level| {
                let brightness = face * corner_brightness(level);
                let [r, g, b] = tint.map(|channel| channel * brightness);
                [r, g, b, 1.0]
            })
        });
        let faces = groups.entry(look(Seen::Both));
        faces.push_face(pos, at, normal, uvs, colours, order, lit);
    }
}

/// The corners of the drawn faces of the block at `pos` of `world`, each with
/// the texture its face shows.
#[cfg(test)]
pub(crate) fn drawn_corners(world: &impl DrawnWorld, pos: IVec3) -> Vec<(Option<String>, Vec3)> {
    let shown = Snapshot::of(world, pos - IVec3::ONE, pos + IVec3::ONE);
    let mut groups = Groups::default();
    add_block_faces(&mut groups, &shown, pos, Shading::NONE);
    let looks = groups.into_looks(&shown.palette);
    let corners = looks.into_iter().flat_map(|(look, faces)| {
        let corner = move |at| (look.texture.clone(), Vec3::from_array(at));
        faces.positions.into_iter().map(corner)
    });
    corners.collect()
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashSet};
    use std::ops::Range;

    use super::*;
    use crate::blocks::kinds::chest::CHEST_ID;
    use crate::blocks::kinds::fence::{FENCE_GATE_ID, FENCE_ID};
    use crate::blocks::kinds::snow;
    use crate::blocks::kinds::stairs::Stairs;
    use bevy::ecs::system::RunSystemOnce;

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

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            match (pos.x, pos.y, pos.z) {
                (0, 0, 0) => Some("wanderlands:block:dirt"),
                (0, 1, 0) => Some("wanderlands:block:stone"),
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
        assert_eq!(faces("wanderlands:block:dirt"), 5, "dirt");
        assert_eq!(
            faces("wanderlands:block:stone"),
            5,
            "stone, above the surface"
        );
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

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            match (pos.x, pos.y, pos.z) {
                (0..=1, 0, 0) => Some("wanderlands:block:dirt"),
                (0..=1, 1, 0) => Some(WATER_ID),
                _ => None,
            }
        }

        fn see_through(&self, pos: IVec3) -> bool {
            self.block_id(pos) == Some(WATER_ID)
        }
    }

    #[test]
    fn the_ground_shows_through_water_but_water_hides_water() {
        let kinds = block_faces(&Pond);
        // The surface seen from below doubles the surface seen from above.
        let faces = |id: &str| {
            kinds
                .iter()
                .filter(|(look, _)| look.id == id && look.seen != Seen::Below)
                .map(|(_, faces)| faces.positions.len() / 4)
                .sum::<usize>()
        };
        // Each dirt block hides one side of the other; its top stays, under the water.
        assert_eq!(
            faces("wanderlands:block:dirt"),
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

    /// A drawn world of a row along x at level 0: leaves at x = 0 and 1,
    /// dirt at x = 2 and 3.
    #[derive(Resource)]
    struct Hedge;

    impl DrawnWorld for Hedge {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn width(&self) -> i32 {
            4
        }

        fn highest_level(&self) -> i32 {
            0
        }

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            match (pos.x, pos.y, pos.z) {
                (0..=1, 0, 0) => Some(leaves::ID),
                (2..=3, 0, 0) => Some("wanderlands:block:dirt"),
                _ => None,
            }
        }

        fn see_through(&self, pos: IVec3) -> bool {
            self.block_id(pos) == Some(leaves::ID)
        }
    }

    /// The faces of the looks of block `id` in `world`, each as its
    /// outward direction and the corner of its block (its smallest corner).
    /// The block of each face of the leaves of `world`, drawn with
    /// `shading`.
    fn faces_of_shaded(world: &impl DrawnWorld, shading: Shading) -> Vec<IVec3> {
        let width = world.width();
        faces_in(
            world,
            0..width,
            0..width,
            world.highest_level(),
            shading,
            None,
            None,
        )
        .into_iter()
        .filter(|(look, _)| look.id == leaves::ID)
        .flat_map(|(_, faces)| faces.blocks.clone())
        .collect()
    }

    /// Whether the material of `look` is cut out, and whether its texture
    /// has a clear pixel; `None` if it could not be made.
    fn look_cut_and_clear(look: &Look) -> Option<(bool, bool)> {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .init_asset::<BlockMaterial>()
            .init_asset::<WaterMaterial>()
            .init_asset::<OutOfDepthMaterial>()
            .init_resource::<AssetLookup>()
            .init_resource::<BlockLooks>();
        let look = look.clone();
        let material = app
            .world_mut()
            .run_system_once(
                move |mut stores: DrawStores,
                      mut looks: ResMut<BlockLooks>,
                      lookup: Res<AssetLookup>| {
                    looks.material(&look, &mut stores, &lookup)
                },
            )
            .ok()?;
        let base = match material {
            LookMaterial::Whole(handle) => app
                .world()
                .resource::<Assets<StandardMaterial>>()
                .get(&handle)?
                .clone(),
            LookMaterial::Water(handle) => app
                .world()
                .resource::<Assets<WaterMaterial>>()
                .get(&handle)?
                .base
                .clone(),
            LookMaterial::Solid { far, .. } | LookMaterial::CutOut(far) => app
                .world()
                .resource::<Assets<OutOfDepthMaterial>>()
                .get(&far)?
                .base
                .clone(),
        };
        let image = app
            .world()
            .resource::<Assets<Image>>()
            .get(base.base_color_texture.as_ref()?)?;
        let data = image.data.as_ref()?;
        Some((
            matches!(base.alpha_mode, AlphaMode::Mask(_)),
            data.as_chunks::<4>().0.iter().any(|pixel| pixel[3] < 128),
        ))
    }

    fn faces_of(world: &impl DrawnWorld, id: &str) -> Vec<(IVec3, IVec3)> {
        block_faces(world)
            .into_iter()
            .filter(|(look, _)| look.id == id)
            .flat_map(|(_, faces)| {
                (0..faces.positions.len() / 4)
                    .map(|i| {
                        let normal = faces.normal_at(i * 4);
                        let corner = (0..4)
                            .map(|c| Vec3::from_array(faces.positions[i * 4 + c]))
                            .fold(Vec3::splat(f32::MAX), Vec3::min);
                        // The corner of the block the face belongs to.
                        let block = corner - normal.max(IVec3::ZERO).as_vec3();
                        (normal, block.round().as_ivec3())
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn through_the_gaps_of_leaves_the_leaves_behind_them_show() {
        // Issue #562; specification/BLOCKS.md: sight passes through leaves
        // in part. The faces between two leaves blocks are seen through the
        // gaps of the other, so both are drawn.
        let leaves = faces_of(&Hedge, leaves::ID);
        assert!(
            leaves.contains(&(IVec3::X, IVec3::new(0, 0, 0))),
            "the first leaves block shows its face to the second: {leaves:?}"
        );
        assert!(
            leaves.contains(&(IVec3::NEG_X, IVec3::new(1, 0, 0))),
            "the second leaves block shows its face to the first: {leaves:?}"
        );
    }

    /// A drawn world of one crown: a cube of leaves, five blocks on each
    /// side, from (1, 1, 1), with the blocks in `gone` taken out.
    #[derive(Resource, Default)]
    struct Crown {
        gone: HashSet<IVec3>,
    }

    impl Crown {
        const LOW: i32 = 1;
        const HIGH: i32 = 5;

        fn holds(pos: IVec3) -> bool {
            [pos.x, pos.y, pos.z]
                .iter()
                .all(|c| (Self::LOW..=Self::HIGH).contains(c))
        }
    }

    impl DrawnWorld for Crown {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn width(&self) -> i32 {
            8
        }

        fn highest_level(&self) -> i32 {
            7
        }

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            (Self::holds(pos) && !self.gone.contains(&pos)).then_some(leaves::ID)
        }

        fn see_through(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }
    }

    #[test]
    fn faces_of_leaves_that_touch_leaves_deep_inside_a_crown_are_hidden() {
        // Issue #671: no eye looks into the middle of a crown, and the
        // faces there made forests slow.
        let crown = Crown::default();
        let leaves = faces_of(&crown, leaves::ID);
        // (3, 3, 3) has leaves on every side, and so do the blocks beside
        // it: none of their faces that touch it, nor its own, are drawn.
        let middle = IVec3::splat(3);
        for (normal, _) in CUBE_FACES {
            assert!(
                !leaves.contains(&(normal, middle)),
                "the middle shows no face {normal}"
            );
            assert!(
                !leaves.contains(&(-normal, middle + normal)),
                "no face of the leaves beside the middle touches it: {normal}"
            );
        }
    }

    /// Whether the leaves block at `pos` of `world` has a side that is not
    /// leaves: it lies on the outside of its crown.
    fn on_the_outside(world: &impl DrawnWorld, pos: IVec3) -> bool {
        CUBE_FACES
            .iter()
            .any(|(normal, _)| world.block_id(pos + *normal) != Some(leaves::ID))
    }

    #[test]
    fn through_the_gaps_of_the_outer_leaves_the_leaves_behind_them_show() {
        // Issue #562 and #671: a crown does not look hollow up close. Every
        // face of leaves that touches a leaves block on the outside of the
        // crown is drawn, also after a block was taken out of the crown.
        let mut crown = Crown::default();
        for gone in [Vec::new(), vec![IVec3::new(3, 5, 3), IVec3::new(3, 4, 3)]] {
            crown.gone = gone.into_iter().collect();
            let leaves = faces_of(&crown, leaves::ID);
            let mut checked = 0;
            for x in Crown::LOW..=Crown::HIGH {
                for y in Crown::LOW..=Crown::HIGH {
                    for z in Crown::LOW..=Crown::HIGH {
                        let outer = IVec3::new(x, y, z);
                        if crown.block_id(outer).is_none() || !on_the_outside(&crown, outer) {
                            continue;
                        }
                        for (normal, _) in CUBE_FACES {
                            let behind = outer + normal;
                            if crown.block_id(behind) == Some(leaves::ID) {
                                checked += 1;
                                assert!(
                                    leaves.contains(&(-normal, behind)),
                                    "{behind} shows its face to {outer}"
                                );
                            }
                        }
                    }
                }
            }
            assert!(checked > 0, "the crown has outer leaves with leaves behind");
        }
    }

    #[test]
    fn a_far_crown_is_drawn_as_its_outer_faces_only() {
        // Issue #721: far away a gap of a leaf is smaller than a pixel, so a
        // crown is drawn as solid faces: only those on its outside.
        let crown = Crown::default();
        let side = (Crown::HIGH - Crown::LOW + 1) as usize;
        let solid = Shading::NONE.with_solid_leaves(true);
        let faces = faces_in(
            &crown,
            0..crown.width(),
            0..crown.width(),
            7,
            solid,
            None,
            None,
        );
        let count: usize = faces
            .iter()
            .filter(|(look, _)| look.id == leaves::ID)
            .map(|(_, faces)| faces.blocks.len())
            .sum();
        // Each face of a block is one block's worth of a joined face.
        let open: usize = block_faces(&crown)
            .iter()
            .filter(|(look, _)| look.id == leaves::ID)
            .map(|(_, faces)| faces.blocks.len())
            .sum();
        assert!(count < open, "{count} faces drawn solid, {open} with gaps");
        assert_eq!(
            faces_of_shaded(&crown, solid).len(),
            6 * side * side,
            "the outer faces of the crown"
        );
    }

    #[test]
    fn leaves_shown_whole_have_no_gaps() {
        // Issue #721: the look of a crown drawn solid is not cut out, and
        // its texture has no clear pixel.
        let whole = Look {
            whole: true,
            ..plain_look(leaves::ID, "wanderlands:block/oak_leaves")
        };
        let open = plain_look(leaves::ID, "wanderlands:block/oak_leaves");
        assert_eq!(look_cut_and_clear(&whole), Some((false, false)), "whole");
        assert_eq!(look_cut_and_clear(&open), Some((true, true)), "with gaps");
    }

    #[test]
    fn crowns_far_from_the_camera_of_play_are_drawn_solid() {
        // Issue #721: up close a crown keeps its gaps; beyond the reach of
        // the gaps it is solid; behind the main menu, with no camera of
        // play, every crown keeps its gaps.
        let reach = LeafGapReach(4);
        let at = |chunk, centre| chunk_shading(Shading::NONE, chunk, centre, reach).solid_leaves;
        assert!(!at(IVec2::new(4, -4), Some(IVec2::ZERO)), "at the reach");
        assert!(at(IVec2::new(5, 0), Some(IVec2::ZERO)), "beyond it");
        assert!(!at(IVec2::new(40, 0), None), "with no camera of play");
    }

    #[test]
    fn leaves_changed_block_by_block_look_as_if_drawn_anew() {
        // Issue #671: whether leaves lie inside a crown follows the blocks
        // around them, so a change draws again the leaves two blocks away.
        use crate::fluids::FluidWorld;
        use crate::world::streaming::MadeWorld;
        use crate::worldgen::WorldSeed;

        let chunk = IVec2::new(1, -1);
        let mut world = MadeWorld::new(WorldSeed::chosen(31));
        let around = (-1..=1)
            .flat_map(|dz| (-1..=1).map(move |dx| chunk + IVec2::new(dx, dz)))
            .collect();
        world.follow(&around);
        let corner = chunk * CHUNK_SIDE;
        let base = IVec3::new(
            corner.x + 4,
            DrawnWorld::chunk_highest(&world, chunk) + 3,
            corner.y + 4,
        );
        for x in 0..5 {
            for y in 0..5 {
                for z in 0..5 {
                    let pos = base + IVec3::new(x, y, z);
                    assert!(FluidWorld::replace(&mut world, pos, Some(leaves::ID), None));
                }
            }
        }
        let mut stamp = world.chunk_stamp(chunk);
        let mut faces = chunk_faces(&world, chunk);
        let steps: [(IVec3, Option<&str>); 5] = [
            (IVec3::new(2, 4, 2), None),
            (IVec3::new(2, 3, 2), None),
            (IVec3::new(2, 3, 2), Some(leaves::ID)),
            (IVec3::new(0, 2, 2), None),
            (IVec3::new(2, 4, 2), Some(leaves::ID)),
        ];
        for (at, block) in steps {
            assert!(FluidWorld::replace(&mut world, base + at, block, None));
            faces = redrawn_faces(
                &world,
                chunk,
                Some((stamp, faces)),
                Shading::NONE,
                None,
                None,
            )
            .0;
            stamp = world.chunk_stamp(chunk);
            assert_eq!(
                face_set(&faces),
                face_set(&chunk_faces(&world, chunk)),
                "after {block:?} at {at}"
            );
        }
    }

    #[test]
    fn beside_leaves_a_solid_block_shows_its_face_and_hides_the_leaves_face() {
        // A block that cannot be seen through hides the face behind it, also
        // a face of leaves; through leaves its own face is seen.
        let leaves = faces_of(&Hedge, leaves::ID);
        let dirt = faces_of(&Hedge, "wanderlands:block:dirt");
        assert!(
            dirt.contains(&(IVec3::NEG_X, IVec3::new(2, 0, 0))),
            "the dirt shows its face to the leaves: {dirt:?}"
        );
        assert!(
            !leaves.contains(&(IVec3::X, IVec3::new(1, 0, 0))),
            "the leaves face against the dirt is hidden: {leaves:?}"
        );
        assert!(
            !dirt.contains(&(IVec3::X, IVec3::new(2, 0, 0)))
                && !dirt.contains(&(IVec3::NEG_X, IVec3::new(3, 0, 0))),
            "no face between the two dirt blocks: {dirt:?}"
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

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            (pos == IVec3::ZERO).then_some("wanderlands:block:grass_block")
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
                .flat_map(|(_, faces)| {
                    (0..faces.normals.len())
                        .step_by(4)
                        .map(|corner| faces.normal_at(corner).as_vec3().to_array())
                })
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

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            (pos.y == 0 && pos.z == 0 && (0..=1).contains(&pos.x)).then_some(LAVA_ID)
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
            seen: Seen::Both,
            whole: false,
            deep: false,
        };
        let water = colour(&water);
        assert_ne!(still[0], flowing[0], "still and flowing lava");
        assert_ne!(still[0], water, "still lava and water");
        assert_ne!(flowing[0], water, "flowing lava and water");
    }

    #[test]
    fn leaves_are_drawn_cut_out_at_the_gaps_of_their_texture() {
        // specification/BLOCKS.md: sight passes through leaves in part,
        // through the clear gaps of their texture; the rest of the face is
        // drawn whole, never half see-through.
        let look = Look {
            id: leaves::ID.to_owned(),
            texture: Some("wanderlands:block/oak_leaves".to_owned()),
            flowing: false,
            falling: false,
            seen: Seen::Both,
            whole: false,
            deep: false,
        };
        let material = block_material(&look, |_| Handle::default());
        assert!(
            matches!(material.alpha_mode, AlphaMode::Mask(_)),
            "leaves are cut out, not blended: {:?}",
            material.alpha_mode
        );
        assert!(material.base_color_texture.is_some(), "with their texture");
    }

    #[test]
    fn glass_is_drawn_cut_out_so_its_clear_inside_shows_what_is_behind() {
        // specification/BLOCKS.md, Glass block: a clear block, with a visible
        // edge (issue #147). The clear pixels of its texture are fully clear
        // and the edge fully covered, so the face is cut out, not blended.
        let look = Look {
            id: glass::ID.to_owned(),
            texture: Some(glass::TEXTURE.to_owned()),
            flowing: false,
            falling: false,
            seen: Seen::Both,
            whole: false,
            deep: false,
        };
        let material = block_material(&look, |_| Handle::default());
        assert!(
            matches!(material.alpha_mode, AlphaMode::Mask(_)),
            "glass is cut out, not opaque: {:?}",
            material.alpha_mode
        );
        assert!(material.base_color_texture.is_some(), "with its texture");
    }

    /// The look `id` with the texture `texture`, seen from both sides.
    fn plain_look(id: &str, texture: &str) -> Look {
        Look {
            id: id.to_owned(),
            texture: Some(texture.to_owned()),
            flowing: false,
            falling: false,
            seen: Seen::Both,
            whole: false,
            deep: false,
        }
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

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            if pos.y == 0 {
                return Some("wanderlands:block:dirt");
            }
            self.0.contains_key(&pos).then_some(WATER_ID)
        }

        fn see_through(&self, pos: IVec3) -> bool {
            self.0.contains_key(&pos)
        }

        fn fluid_level(&self, pos: IVec3) -> Option<u8> {
            self.0.get(&pos).copied().flatten()
        }
    }

    #[test]
    fn from_under_water_the_faces_where_the_water_meets_the_air_are_seen() {
        // Issue #584: an eye under water sees the water around it from
        // inside: the surface above it and the column's sides, not only
        // the water below it.
        let column = [1, 2, 3].map(|y| (IVec3::new(1, y, 1), None));
        let world = Waters::of(&column);
        let eye = Vec3::new(1.5, 2.5, 1.5);
        let mut surfaces = 0;
        let mut unseen = Vec::new();
        for (look, faces) in block_faces(&world) {
            // The surface seen from above is hidden while the eye is under
            // water (`super::underwater`).
            if look.id != WATER_ID || look.seen == Seen::Above {
                continue;
            }
            let material = block_material(&look, |_| Handle::default());
            for i in 0..faces.positions.len() / 4 {
                let normal = faces.normal_at(i * 4).as_vec3();
                let middle = (0..4)
                    .map(|c| Vec3::from_array(faces.positions[i * 4 + c]))
                    .sum::<Vec3>()
                    / 4.0;
                if normal.y != 0.0 && middle.y == 4.0 {
                    surfaces += 1;
                }
                let facing_the_eye = normal.dot(eye - middle) > 0.0;
                if !facing_the_eye && material.cull_mode.is_some() {
                    unseen.push((normal, middle));
                }
            }
        }
        assert_eq!(surfaces, 1, "the column has one surface, above the eye");
        assert!(
            unseen.is_empty(),
            "faces of the water hidden from the eye inside it: {unseen:?}"
        );
    }

    #[test]
    fn deep_water_shows_no_faces_inside_it() {
        // Issue #670: a face for each block of depth made deep sea slow.
        let column = [1, 2, 3, 4, 5].map(|y| (IVec3::new(1, y, 1), None));
        let inside: Vec<f32> = block_faces(&Waters::of(&column))
            .into_iter()
            .filter(|(look, _)| look.id == WATER_ID)
            .flat_map(|(_, faces)| {
                (0..faces.positions.len() / 4)
                    .filter(|&i| faces.normal_at(i * 4).y != 0)
                    .map(|i| faces.positions[i * 4][1])
                    .collect::<Vec<_>>()
            })
            .filter(|&y| y > 1.0 && y < 6.0)
            .collect();
        assert!(
            inside.is_empty(),
            "level faces inside the water: {inside:?}"
        );
    }

    /// Columns of still water on the dirt, the column at x `d` `d` blocks
    /// deep, for `d` from 1 to 5.
    fn water_columns() -> Waters {
        let water: Vec<(IVec3, Option<u8>)> = (1..=5)
            .flat_map(|depth| (1..=depth).map(move |y| (IVec3::new(depth, y, 1), None)))
            .collect();
        Waters::of(&water)
    }

    /// The faces of the surface of the column at `x` seen from `seen`, each
    /// as its normal and the opacity of its four corners: the tint's times
    /// the corner's colour, where the corners are coloured.
    fn surfaces(world: &impl DrawnWorld, x: i32, seen: Seen) -> Vec<(Vec3, [f32; 4])> {
        block_faces(world)
            .into_iter()
            .filter(|(look, _)| look.id == WATER_ID && look.seen == seen)
            .flat_map(|(look, faces)| {
                let alpha = block_material(&look, |_| Handle::default())
                    .base_color
                    .alpha();
                (0..faces.positions.len() / 4)
                    .filter(|&i| {
                        let west = (0..4)
                            .map(|c| faces.positions[i * 4 + c][0])
                            .fold(f32::MAX, f32::min);
                        west.floor() as i32 == x
                    })
                    .map(|i| {
                        let share = |c: usize| faces.colour_at(i * 4 + c).map_or(1.0, |c| c[3]);
                        let normal = faces.normal_at(i * 4).as_vec3();
                        (normal, [0, 1, 2, 3].map(|c| alpha * share(c)))
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn the_surface_of_water_is_one_face_seen_from_above_and_one_seen_from_below() {
        let world = water_columns();
        for depth in 1..=5 {
            let above = surfaces(&world, depth, Seen::Above);
            let below = surfaces(&world, depth, Seen::Below);
            assert_eq!(above.len(), 1, "{depth} deep");
            assert_eq!(below.len(), 1, "{depth} deep");
            assert_eq!(above[0].0, Vec3::Y, "faces up");
            assert_eq!(below[0].0, Vec3::NEG_Y, "faces down");
            let material = |seen| {
                let look = Look {
                    id: WATER_ID.to_owned(),
                    texture: None,
                    flowing: false,
                    falling: false,
                    seen,
                    whole: false,
                    deep: false,
                };
                block_material(&look, |_| Handle::default())
            };
            for seen in [Seen::Above, Seen::Below] {
                assert!(
                    material(seen).cull_mode.is_some(),
                    "{seen:?}: seen from its own side only, so the two never show together"
                );
            }
        }
    }

    #[test]
    fn deeper_water_looks_darker_from_above() {
        // specification/FLUIDS.md, Water and the world: the deeper the
        // player looks into water, the darker it gets.
        let world = water_columns();
        let opacity = |depth| surfaces(&world, depth, Seen::Above)[0].1[0];
        for depth in 2..=5 {
            assert!(opacity(depth) > opacity(depth - 1), "{depth} deep");
        }
        assert!(opacity(5) <= 1.0, "never more than opaque");
    }

    #[test]
    fn deep_water_changed_block_by_block_looks_as_if_drawn_anew() {
        // Issue #670: the layer of a column counts the water under it, so a
        // change deep down or at the top draws the layer again too.
        use crate::fluids::FluidWorld;
        use crate::world::streaming::MadeWorld;
        use crate::worldgen::WorldSeed;

        let chunk = IVec2::new(1, -1);
        let mut world = MadeWorld::new(WorldSeed::chosen(31));
        let around = (-1..=1)
            .flat_map(|dz| (-1..=1).map(move |dx| chunk + IVec2::new(dx, dz)))
            .collect();
        world.follow(&around);
        let corner = chunk * CHUNK_SIDE;
        let top = DrawnWorld::chunk_highest(&world, chunk);
        let column = |y: i32| IVec3::new(corner.x + 3, top + 2 + y, corner.y + 3);
        // A pillar of stone under the water, so it stands.
        assert!(FluidWorld::replace(
            &mut world,
            column(0),
            Some("wanderlands:block:stone"),
            None
        ));
        for y in 1..=6 {
            assert!(FluidWorld::replace(
                &mut world,
                column(y),
                Some(WATER_ID),
                None
            ));
        }
        let mut stamp = world.chunk_stamp(chunk);
        let mut faces = chunk_faces(&world, chunk);
        let steps: [(i32, Option<&str>); 6] = [
            (1, None),
            (1, Some(WATER_ID)),
            (3, Some("wanderlands:block:stone")),
            (6, None),
            (7, Some(WATER_ID)),
            (8, Some(WATER_ID)),
        ];
        for (y, block) in steps {
            assert!(FluidWorld::replace(&mut world, column(y), block, None));
            faces = redrawn_faces(
                &world,
                chunk,
                Some((stamp, faces)),
                Shading::NONE,
                None,
                None,
            )
            .0;
            stamp = world.chunk_stamp(chunk);
            assert_eq!(
                face_set(&faces),
                face_set(&chunk_faces(&world, chunk)),
                "after {block:?} at {y}"
            );
        }
    }

    /// The upward water faces of `world`, each as its four corners.
    fn water_tops(world: &impl DrawnWorld) -> Vec<[Vec3; 4]> {
        block_faces(world)
            .into_iter()
            .filter(|(look, _)| look.id == WATER_ID)
            .flat_map(|(_, faces)| {
                (0..faces.positions.len() / 4)
                    .filter(|&i| faces.normal_at(i * 4) == IVec3::Y)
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
            .filter(|look| look.id == WATER_ID && look.seen == Seen::Both)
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

    /// A drawn world of a floor of stone, levels 0 to 2, over a square of
    /// two by two chunks, with the places the tests took a block away. Like
    /// the played world, a change gives a new stamp to its chunk and to the
    /// chunk across a border it sits on, and the world knows which places
    /// changed, and which chunks it gave new stamps.
    #[derive(Resource, Default, Clone)]
    struct Floor {
        /// Whether it hides caves closed to the sky.
        caves: bool,
        /// Whether it gives copies of itself, so that the faces of its
        /// chunks can be worked out on other cores (issue #750).
        copies: bool,
        removed: HashSet<IVec3>,
        stamps: HashMap<IVec2, u64>,
        changes: u64,
        /// Each change with the stamp it gave.
        log: Vec<(u64, IVec3)>,
        /// The one chunk that keeps its faces, where only one does.
        keep: Option<IVec2>,
        /// The blocks the tests set, by their places: in the floor in place of
        /// its stone, or above it.
        blocks: HashMap<IVec3, &'static str>,
        /// How many layers all its snow has; 0 counts as 1.
        snow_layers: u8,
    }

    impl Floor {
        /// The chunks whose faces a change at `pos` touches.
        fn touched_chunks(pos: IVec3) -> BTreeSet<(i32, i32)> {
            let beside = [IVec2::ZERO, IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y];
            beside
                .map(|side| (pos.xz() + side).div_euclid(IVec2::splat(CHUNK_SIDE)))
                .map(<(i32, i32)>::from)
                .into()
        }

        fn remove(&mut self, pos: IVec3) {
            self.removed.insert(pos);
            self.blocks.remove(&pos);
            self.changed(pos);
        }

        /// Puts the block at `pos` back.
        fn put_back(&mut self, pos: IVec3) {
            self.removed.remove(&pos);
            self.blocks.remove(&pos);
            self.changed(pos);
        }

        /// Sets a torch in place of the block at `pos`.
        fn set_torch(&mut self, pos: IVec3) {
            self.set(pos, torch::ID);
        }

        /// Sets a block of the kind `id` at `pos`.
        fn set(&mut self, pos: IVec3, id: &'static str) {
            self.blocks.insert(pos, id);
            self.changed(pos);
        }

        /// Gives new stamps for a change at `pos`.
        fn changed(&mut self, pos: IVec3) {
            self.changes += 1;
            self.log.push((self.changes, pos));
            for (x, z) in Self::touched_chunks(pos) {
                self.stamps.insert(IVec2::new(x, z), self.changes);
            }
        }
    }

    impl DrawnWorld for Floor {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn width(&self) -> i32 {
            2 * CHUNK_SIDE
        }

        fn highest_level(&self) -> i32 {
            self.blocks.keys().map(|pos| pos.y).fold(2, i32::max)
        }

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            let inside = (0..self.width()).contains(&pos.x)
                && (0..self.width()).contains(&pos.z)
                && (0..=2).contains(&pos.y);
            if let Some(id) = self.blocks.get(&pos) {
                return Some(id);
            }
            if !inside || self.removed.contains(&pos) {
                return None;
            }
            Some("wanderlands:block:stone")
        }

        /// As the made world says.
        fn see_through(&self, pos: IVec3) -> bool {
            let block = self.blocks.get(&pos);
            block.is_some_and(|id| crate::blocks::family::is_see_through(id))
        }

        fn top_height(&self, pos: IVec3) -> f32 {
            if self.block_id(pos) == Some(SNOW_ID) {
                snow::height(self.snow_layers)
            } else {
                1.0
            }
        }

        fn chunk_stamp(&self, chunk: IVec2) -> u64 {
            self.stamps.get(&chunk).copied().unwrap_or(0)
        }

        fn chunk_block_stamp(&self, chunk: IVec2) -> u64 {
            self.chunk_stamp(chunk)
        }

        fn drawn_chunks(&self) -> Vec<IVec2> {
            let side = self.width() / CHUNK_SIDE;
            (0..side)
                .flat_map(|z| (0..side).map(move |x| IVec2::new(x, z)))
                .collect()
        }

        /// Which chunks keep their faces is all that changes the drawn
        /// chunks.
        fn drawn_layout(&self) -> Option<u64> {
            Some(self.keep.map_or(0, |keep| {
                1 + (u64::from(keep.x as u32) << 32 | u64::from(keep.y as u32))
            }))
        }

        fn latest_stamp(&self) -> Option<u64> {
            Some(self.changes)
        }

        fn hides_caves(&self) -> bool {
            self.caves
        }

        fn restamped_since(&self, stamp: u64) -> Option<Vec<IVec2>> {
            Some(
                self.log
                    .iter()
                    .filter(|(at, _)| *at > stamp)
                    .flat_map(|(_, pos)| Self::touched_chunks(*pos))
                    .map(|(x, z)| IVec2::new(x, z))
                    .collect(),
            )
        }

        fn keeps_faces(&self, chunk: IVec2) -> bool {
            self.keep.is_none_or(|keep| keep == chunk)
        }

        fn copy_around(&self, _chunk: IVec2) -> Option<Self> {
            self.copies.then(|| self.clone())
        }

        fn changed_since(&self, chunk: IVec2, stamp: u64) -> Option<Vec<IVec3>> {
            Some(
                self.log
                    .iter()
                    .filter(|(at, pos)| {
                        *at > stamp && Self::touched_chunks(*pos).contains(&(chunk.x, chunk.y))
                    })
                    .map(|(_, pos)| *pos)
                    .collect(),
            )
        }
    }

    /// An app that draws the [`Floor`] on the main menu, after its first
    /// draw.
    fn floor_app() -> App {
        floor_app_drawn(FlatWorldPlugin::<Floor>::shown_in(AppState::MainMenu))
    }

    /// An app that draws the [`Floor`] with `plugin`, after its first draw.
    fn floor_app_drawn(plugin: FlatWorldPlugin<Floor>) -> App {
        floor_app_in(App::new(), plugin)
    }

    /// [`floor_app_drawn`], in `app`, which may hold its own [`Floor`].
    fn floor_app_in(mut app: App, plugin: FlatWorldPlugin<Floor>) -> App {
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
        .init_resource::<Floor>()
        .add_plugins(plugin);
        app.update();
        app.update();
        app
    }

    /// The world meshes of the floor app.
    fn floor_meshes(app: &mut App) -> Vec<(Entity, Handle<Mesh>)> {
        app.world_mut()
            .query_filtered::<(Entity, &Mesh3d), With<WorldMesh<Floor>>>()
            .iter(app.world())
            .map(|(entity, mesh)| (entity, mesh.0.clone()))
            .collect()
    }

    /// The direction of each corner of `mesh`, as the shaders read it: each
    /// part of the packed direction a 127th of its byte.
    fn mesh_normals(mesh: &Mesh) -> Vec<Vec3> {
        match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
            Some(bevy::mesh::VertexAttributeValues::Snorm8x4(normals)) => normals
                .iter()
                .map(|n| Vec3::new(n[0].into(), n[1].into(), n[2].into()) / 127.0)
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The colour of each corner of `mesh`, as the shaders read it: each
    /// part of the packed colour a 255th of its byte; `None` for a mesh
    /// without colours.
    fn mesh_colours(mesh: &Mesh) -> Option<Vec<[f32; 4]>> {
        match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
            Some(bevy::mesh::VertexAttributeValues::Unorm8x4(colours)) => {
                Some(colours.iter().map(|c| unpack_colour(*c)).collect())
            }
            _ => None,
        }
    }

    /// The chunks, as (x, z) of chunk positions, whose blocks have faces in
    /// the meshes the update after `change` draws anew.
    fn chunks_drawn_after(change: impl FnOnce(&mut Floor)) -> BTreeSet<(i32, i32)> {
        let mut app = floor_app();
        let before: HashSet<Entity> = floor_meshes(&mut app).into_iter().map(|(e, _)| e).collect();
        change(&mut app.world_mut().resource_mut::<Floor>());
        app.update();
        let new: Vec<Handle<Mesh>> = floor_meshes(&mut app)
            .into_iter()
            .filter(|(entity, _)| !before.contains(entity))
            .map(|(_, mesh)| mesh)
            .collect();
        let meshes = app.world().resource::<Assets<Mesh>>();
        let mut chunks = BTreeSet::new();
        for handle in new {
            let Some(mesh) = meshes.get(&handle) else {
                continue;
            };
            let positions = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .and_then(|a| a.as_float3())
                .unwrap_or_default();
            let normals = mesh_normals(mesh);
            for (quad, normal) in positions.chunks(4).zip(normals.chunks(4)) {
                // The middle of the block the face belongs to.
                let middle =
                    quad.iter().map(|c| Vec3::from_array(*c)).sum::<Vec3>() / 4.0 - normal[0] * 0.5;
                chunks.insert((
                    (middle.x.floor() as i32).div_euclid(CHUNK_SIDE),
                    (middle.z.floor() as i32).div_euclid(CHUNK_SIDE),
                ));
            }
        }
        chunks
    }

    #[test]
    fn a_block_change_on_a_chunk_border_redraws_the_chunk_across_it_too() {
        // Issue #492: a block on a chunk border also changes the faces of
        // the block across the border, in the neighbouring chunk.
        let last = CHUNK_SIDE - 1;
        let chunks = chunks_drawn_after(|floor| floor.remove(IVec3::new(last, 2, 6)));
        assert_eq!(chunks, BTreeSet::from([(0, 0), (1, 0)]));
    }

    /// A drawn world of fields: chunks with a floor of stone, levels 0 to
    /// 2, drawn in the order they are listed. Like the played world, a new
    /// chunk gives its made neighbours a new stamp but not a new block
    /// stamp, and a block change gives its chunk both.
    #[derive(Resource, Default, Clone)]
    struct Fields {
        chunks: Vec<IVec2>,
        stamps: HashMap<IVec2, u64>,
        block_stamps: HashMap<IVec2, u64>,
        changes: u64,
        /// Whether it gives copies of itself, so that the faces of its
        /// chunks are worked out on other cores (issue #750).
        copies: bool,
    }

    impl Fields {
        fn add(&mut self, chunk: IVec2) {
            self.changes += 1;
            for side in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
                if self.chunks.contains(&(chunk + side)) {
                    self.stamps.insert(chunk + side, self.changes);
                }
            }
            self.chunks.push(chunk);
            self.stamps.insert(chunk, self.changes);
            self.block_stamps.insert(chunk, self.changes);
        }

        fn change_a_block_in(&mut self, chunk: IVec2) {
            self.changes += 1;
            self.stamps.insert(chunk, self.changes);
            self.block_stamps.insert(chunk, self.changes);
        }
    }

    impl DrawnWorld for Fields {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn width(&self) -> i32 {
            0
        }

        fn highest_level(&self) -> i32 {
            2
        }

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            let chunk = IVec2::new(pos.x, pos.z).div_euclid(IVec2::splat(CHUNK_SIDE));
            ((0..=2).contains(&pos.y) && self.chunks.contains(&chunk))
                .then_some("wanderlands:block:stone")
        }

        fn drawn_chunks(&self) -> Vec<IVec2> {
            self.chunks.clone()
        }

        fn chunk_stamp(&self, chunk: IVec2) -> u64 {
            self.stamps.get(&chunk).copied().unwrap_or(0)
        }

        fn chunk_block_stamp(&self, chunk: IVec2) -> u64 {
            self.block_stamps.get(&chunk).copied().unwrap_or(0)
        }

        fn copy_around(&self, _chunk: IVec2) -> Option<Self> {
            self.copies.then(|| self.clone())
        }
    }

    /// An app that draws a row of three [`Fields`] chunks on the main menu,
    /// drawing at most two more chunks a frame, after its first draw.
    fn fields_app() -> App {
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
        .insert_resource(ChunkDrawBudget {
            chunks: 2,
            time: Duration::MAX,
        })
        .init_resource::<Fields>()
        .add_plugins(FlatWorldPlugin::<Fields>::shown_in(AppState::MainMenu));
        {
            let mut fields = app.world_mut().resource_mut::<Fields>();
            for x in 0..3 {
                fields.add(IVec2::new(x, 0));
            }
        }
        app.update();
        app.update();
        app
    }

    /// The meshes of each drawn chunk of the fields app.
    fn fields_drawn(app: &App) -> HashMap<IVec2, Vec<Entity>> {
        app.world()
            .resource::<DrawnChunks<Fields>>()
            .chunks
            .iter()
            .map(|(chunk, drawn)| {
                (
                    *chunk,
                    drawn.meshes.values().map(|(mesh, _)| *mesh).collect(),
                )
            })
            .collect()
    }

    /// The chunks one more update of the fields app draws, new or again.
    fn drawn_in_next_frame(app: &mut App) -> BTreeSet<(i32, i32)> {
        let before = fields_drawn(app);
        app.update();
        fields_drawn(app)
            .into_iter()
            .filter(|(chunk, meshes)| before.get(chunk) != Some(meshes))
            .map(|(chunk, _)| (chunk.x, chunk.y))
            .collect()
    }

    // Issue #498: a block change is drawn in the frame it happens, however
    // many new chunks wait (issue #492, breaking and placing show at once).
    #[test]
    fn a_block_change_is_drawn_at_once_while_new_chunks_wait() {
        let mut app = fields_app();
        {
            let mut fields = app.world_mut().resource_mut::<Fields>();
            for x in 3..8 {
                fields.add(IVec2::new(x, 0));
            }
            fields.change_a_block_in(IVec2::ZERO);
        }
        let first = drawn_in_next_frame(&mut app);
        assert!(first.contains(&(0, 0)), "drawn at once: {first:?}");
    }

    /// [`fields_app`] with fields that give copies of themselves, so that
    /// the faces of their chunks are worked out on other cores (issue
    /// #750).
    fn fields_app_with_copies() -> App {
        let mut app = fields_app();
        app.world_mut().resource_mut::<Fields>().copies = true;
        app
    }

    /// Runs the fields app until no chunk waits to be drawn, up to a bound
    /// far above what it takes; no clock is looked at.
    fn settle_fields(app: &mut App) {
        let waiting = |app: &App| app.world().resource::<DrawnChunks<Fields>>().waiting;
        for _ in 0..100_000 {
            if !waiting(app) {
                break;
            }
            app.update();
        }
        assert!(!waiting(app), "chunks still wait to be drawn");
    }

    /// Asserts that every chunk of the fields is drawn at the stamps the
    /// fields give it now, with the faces drawing it in the frame gives.
    fn assert_fields_drawn_as_they_are(app: &App) {
        let fields = app.world().resource::<Fields>();
        let drawn = app.world().resource::<DrawnChunks<Fields>>();
        for &chunk in &fields.chunks {
            let found = drawn.chunks.get(&chunk);
            assert!(found.is_some(), "chunk {chunk} drawn");
            let Some(found) = found else { continue };
            assert_eq!(
                (found.stamp, found.block_stamp),
                (fields.chunk_stamp(chunk), fields.chunk_block_stamp(chunk)),
                "chunk {chunk} drawn as it is now"
            );
            assert!(found.faces.is_some(), "chunk {chunk} keeps its faces");
            let Some(kept) = &found.faces else { continue };
            assert_eq!(
                face_set(kept),
                face_set(&chunk_faces(fields, chunk)),
                "chunk {chunk}"
            );
        }
    }

    // Issue #750: a chunk whose blocks change while its faces are worked
    // out on other cores is worked out again there, not in the frame, and
    // is drawn as its blocks are now.
    #[test]
    fn a_chunk_changed_while_it_is_worked_out_is_worked_out_again() {
        let mut app = fields_app_with_copies();
        app.world_mut()
            .resource_mut::<Fields>()
            .add(IVec2::new(3, 0));
        app.update();
        assert!(
            app.world()
                .resource::<DrawnChunks<Fields>>()
                .under_way
                .contains_key(&IVec2::new(3, 0)),
            "worked out on other cores"
        );
        app.world_mut()
            .resource_mut::<Fields>()
            .change_a_block_in(IVec2::new(3, 0));
        let before = app.world().resource::<DrawnChunks<Fields>>().drawn_in_frame;
        settle_fields(&mut app);
        let after = app.world().resource::<DrawnChunks<Fields>>().drawn_in_frame;
        assert_eq!(after, before, "no chunk worked out in a frame");
        assert_fields_drawn_as_they_are(&app);
    }

    // Issue #750: breaking and placing still show in the frame they happen
    // while new chunks are worked out on other cores.
    #[test]
    fn a_block_change_is_drawn_at_once_while_new_chunks_are_worked_out() {
        let mut app = fields_app_with_copies();
        {
            let mut fields = app.world_mut().resource_mut::<Fields>();
            for x in 3..8 {
                fields.add(IVec2::new(x, 0));
            }
        }
        app.update();
        app.world_mut()
            .resource_mut::<Fields>()
            .change_a_block_in(IVec2::ZERO);
        let next = drawn_in_next_frame(&mut app);
        assert!(next.contains(&(0, 0)), "drawn at once: {next:?}");
    }

    // Issue #750: the faces of a chunk worked out from a copy of the made
    // world around it are the faces the world itself gives, at its edges,
    // with the states and fluid levels of its blocks and with every
    // shading.
    #[test]
    fn a_copy_of_the_world_around_a_chunk_draws_the_same_faces() {
        use crate::blocks::kinds::wood::WoodKind;
        use crate::blocks::state::tree_states;
        use crate::fluids::FluidWorld;
        use crate::world::streaming::MadeWorld;
        use crate::worldgen::WorldSeed;

        let mut world = MadeWorld::new(WorldSeed::chosen(31));
        let all: HashSet<IVec2> = (-2..=2)
            .flat_map(|z| (-2..=2).map(move |x| IVec2::new(x, z)))
            .collect();
        world.follow(&all);
        // A birch log and flowing water on a chunk's edge, above the land.
        let high = world.chunk_top(IVec2::ZERO) + 2;
        assert!(
            world
                .set_block_with_states(
                    IVec3::new(0, high, 3),
                    WoodKind::Log.id(),
                    &tree_states("birch")
                )
                .is_ok()
        );
        assert!(FluidWorld::replace(
            &mut world,
            IVec3::new(15, high, 3),
            Some(WATER_ID),
            Some(3)
        ));
        let shadings = [
            Shading::NONE,
            Shading::in_play(true),
            Shading::in_play(true).with_solid_leaves(true),
        ];
        for chunk in [IVec2::ZERO, IVec2::new(-1, 1), IVec2::new(1, 0)] {
            let copy = DrawnWorld::copy_around(&world, chunk);
            assert!(copy.is_some(), "the made world gives a copy");
            let Some(copy) = copy else { continue };
            for shading in shadings {
                assert_eq!(
                    face_set(&shaded_chunk_faces(&copy, chunk, shading)),
                    face_set(&shaded_chunk_faces(&world, chunk, shading)),
                    "chunk {chunk}, {shading:?}"
                );
            }
        }
    }

    /// The faces of each look, each face as the bits of its corners, normals
    /// and texture coordinates, in a fixed order, so that two drawings of the
    /// same blocks compare equal whatever order they made their faces in.
    fn face_set(faces: &BTreeMap<Look, Faces>) -> BTreeMap<Look, Vec<Vec<u32>>> {
        faces
            .iter()
            .filter(|(_, faces)| !faces.positions.is_empty())
            .map(|(look, faces)| {
                let mut quads: Vec<Vec<u32>> = (0..faces.positions.len() / 4)
                    .map(|quad| {
                        let mut quad_bits: Vec<u32> = (quad * 4..quad * 4 + 4)
                            .flat_map(|i| {
                                faces.positions[i]
                                    .iter()
                                    .chain(&faces.uvs[i])
                                    .map(|f| f.to_bits())
                                    .chain(faces.normals[i].iter().map(|&n| n as u32))
                                    .chain(
                                        faces
                                            .colors
                                            .get(i)
                                            .into_iter()
                                            .flatten()
                                            .map(|&c| u32::from(c)),
                                    )
                                    .collect::<Vec<_>>()
                            })
                            .collect();
                        // The cut of the face into its two triangles.
                        let first = quad as u32 * 4;
                        quad_bits.extend(
                            faces.indices[quad * 6..quad * 6 + 6]
                                .iter()
                                .map(|i| i.wrapping_sub(first)),
                        );
                        quad_bits
                    })
                    .collect();
                quads.sort();
                (look.clone(), quads)
            })
            .collect()
    }

    /// The corners of the meshes of `chunk` in the floor app.
    fn floor_mesh_corners(app: &App, chunk: IVec2) -> usize {
        let drawn = app.world().resource::<DrawnChunks<Floor>>();
        let meshes = app.world().resource::<Assets<Mesh>>();
        drawn.chunks[&chunk]
            .meshes
            .values()
            .filter_map(|(entity, _)| app.world().get::<Mesh3d>(*entity))
            .filter_map(|mesh| meshes.get(&mesh.0))
            .map(Mesh::count_vertices)
            .sum()
    }

    #[test]
    fn a_change_that_opens_a_cave_draws_its_faces_as_open() {
        // Issue #719: breaking into a closed cave shows its faces from the
        // open at once.
        let mut app = App::new();
        app.insert_resource(Floor {
            caves: true,
            ..default()
        });
        let mut app = floor_app_in(app, FlatWorldPlugin::<Floor>::shown_in(AppState::MainMenu));
        let deep_looks = |app: &App| -> usize {
            app.world().resource::<DrawnChunks<Floor>>().chunks[&IVec2::ZERO]
                .meshes
                .keys()
                .filter(|look| look.deep)
                .count()
        };
        assert_eq!(deep_looks(&app), 0, "no cave yet");
        // A tunnel under the top, longer than the blocks around one change.
        for x in 5..=10 {
            app.world_mut()
                .resource_mut::<Floor>()
                .remove(IVec3::new(x, 1, 6));
        }
        app.update();
        assert!(
            deep_looks(&app) > 0,
            "a tunnel under the top is a closed cave"
        );
        app.world_mut()
            .resource_mut::<Floor>()
            .remove(IVec3::new(5, 2, 6));
        app.update();
        assert_eq!(deep_looks(&app), 0, "the tunnel is open to the sky");
    }

    #[test]
    fn breaking_a_block_draws_only_its_own_chunk_in_the_frames_after_it() {
        // Issue #839: breaking a block opens its place to the sky, which may
        // change the caves of the chunks around it. Where the world gives
        // copies, those chunks are worked out on other cores, not in a
        // frame, so the game does not stall; then they are drawn as their
        // blocks are now.
        let mut app = App::new();
        app.insert_resource(Floor {
            caves: true,
            copies: true,
            ..default()
        });
        let mut app = floor_app_in(app, FlatWorldPlugin::<Floor>::shown_in(AppState::MainMenu));
        let settle = |app: &mut App| {
            let busy = |app: &App| {
                let drawn = app.world().resource::<DrawnChunks<Floor>>();
                drawn.waiting || !drawn.under_way.is_empty()
            };
            app.update();
            for _ in 0..100_000 {
                if !busy(app) {
                    break;
                }
                app.update();
            }
            assert!(!busy(app), "chunks still wait to be drawn");
        };
        settle(&mut app);
        let before = app.world().resource::<DrawnChunks<Floor>>().drawn_in_frame;
        // Away from the borders of its chunk: only its own chunk's blocks
        // change.
        app.world_mut()
            .resource_mut::<Floor>()
            .remove(IVec3::new(5, 2, 6));
        settle(&mut app);
        let after = app.world().resource::<DrawnChunks<Floor>>().drawn_in_frame;
        assert_eq!(
            after - before,
            1,
            "only the chunk of the broken block is drawn in a frame"
        );
        let floor = app.world().resource::<Floor>();
        let drawn = app.world().resource::<DrawnChunks<Floor>>();
        for chunk in floor.drawn_chunks() {
            let kept = drawn.chunks.get(&chunk).and_then(|d| d.faces.as_ref());
            assert!(kept.is_some(), "chunk {chunk} drawn with its faces");
            let Some(kept) = kept else { continue };
            assert_eq!(
                face_set(kept),
                face_set(&shaded_chunk_faces(floor, chunk, Shading::NONE)),
                "chunk {chunk} drawn as it is now"
            );
        }
    }

    /// The light on each face, by its block and its direction, in a fixed
    /// order.
    fn face_lights(faces: &BTreeMap<Look, Faces>) -> Vec<([i32; 3], [i8; 4], [u16; 2])> {
        let mut lights: Vec<_> = faces
            .values()
            .flat_map(|faces| {
                let blocks = faces.blocks.iter().enumerate();
                blocks.map(|(quad, block)| {
                    let corner = quad * 4;
                    let light = faces.light_of(corner);
                    (block.to_array(), faces.normals[corner], light)
                })
            })
            .collect();
        lights.sort_unstable();
        lights
    }

    /// Lets frames pass until no chunk of the floor waits to be drawn.
    fn settle_floor(app: &mut App) {
        for _ in 0..100_000 {
            app.update();
            let drawn = app.world().resource::<DrawnChunks<Floor>>();
            if !drawn.waiting && drawn.under_way.is_empty() {
                return;
            }
        }
        assert!(
            !app.world().resource::<DrawnChunks<Floor>>().waiting,
            "chunks still wait to be drawn"
        );
    }

    #[test]
    fn a_block_broken_in_the_open_leaves_the_chunks_around_it_as_they_are() {
        // Breaking a block of the open ground, three blocks from the chunk
        // beside it, opens no cave there: that chunk is not drawn again.
        let mut app = App::new();
        app.insert_resource(Floor {
            caves: true,
            ..default()
        });
        let mut app = floor_app_in(app, FlatWorldPlugin::<Floor>::shown_in(AppState::MainMenu));
        settle_floor(&mut app);
        let meshes = |app: &App, chunk: IVec2| -> Vec<Entity> {
            let drawn = app.world().resource::<DrawnChunks<Floor>>();
            let meshes = drawn.chunks[&chunk].meshes.values();
            meshes.map(|(entity, _)| *entity).collect()
        };
        let beside = IVec2::new(1, 0);
        let before = (meshes(&app, IVec2::ZERO), meshes(&app, beside));
        app.world_mut()
            .resource_mut::<Floor>()
            .remove(IVec3::new(CHUNK_SIDE - 3, 2, 6));
        settle_floor(&mut app);
        assert_ne!(meshes(&app, IVec2::ZERO), before.0, "its own chunk is");
        assert_eq!(meshes(&app, beside), before.1, "the chunk beside it is not");
    }

    #[test]
    fn a_block_broken_at_a_chunk_corner_shades_the_chunk_diagonally_across_it() {
        // The corner of the face at the bottom of a pit is shaded by the block
        // diagonally above it, which lies in the chunk across the corner. The
        // blocks at the pit's two sides are broken too: they alone would
        // darken the corner.
        let mut app = App::new();
        app.insert_resource(Floor {
            caves: true,
            ..default()
        });
        let plugin = FlatWorldPlugin::<Floor>::shown_in(AppState::MainMenu).shaded();
        let mut app = floor_app_in(app, plugin);
        settle_floor(&mut app);
        let (here, across) = (CHUNK_SIDE, CHUNK_SIDE - 1);
        for (x, z) in [
            (here, here),
            (across, here),
            (here, across),
            (across, across),
        ] {
            app.world_mut()
                .resource_mut::<Floor>()
                .remove(IVec3::new(x, 2, z));
            settle_floor(&mut app);
        }
        let floor = app.world().resource::<Floor>();
        let drawn = app.world().resource::<DrawnChunks<Floor>>();
        let kept = drawn.chunks[&IVec2::ONE].faces.clone().unwrap_or_default();
        let anew = shaded_chunk_faces(floor, IVec2::ONE, drawn.shading);
        assert!(face_set(&kept) == face_set(&anew), "shaded as it is now");
    }

    #[test]
    fn caves_and_lights_changed_block_by_block_look_as_if_drawn_anew() {
        // Blocks broken and put back, torches, and roofs of stone, leaves and
        // glass set around the corner where four chunks meet, up to three in a
        // frame, so that tunnels open and close and light comes and goes
        // across the borders.
        let stone = "wanderlands:block:stone";
        assert_changes_look_as_if_drawn_anew(3..6, [leaves::ID, glass::ID, stone, stone]);
    }

    #[test]
    fn blocks_that_fill_part_of_their_place_change_the_light_around_them_as_if_drawn_anew() {
        // Light passes some of them and not others, and those show the light
        // beside them: that changes with blocks two places away, across the
        // borders.
        let ids = [FENCE_ID, Stairs::STONE_ID, SNOW_ID, CHEST_ID];
        assert_changes_look_as_if_drawn_anew(1..5, ids);
    }

    #[test]
    fn snow_that_grows_to_a_full_block_and_shrinks_again_is_lit_as_if_drawn_anew() {
        // game-mechanics/LIGHT.md, Light sources: snow of up to 7 layers lets
        // light pass and snow of 8 does not. The snow lies over a pit, on the
        // border to the next chunk, and stays snow all the while.
        let at = IVec3::new(CHUNK_SIDE - 1, 2, 8);
        let mut floor = Floor::default();
        floor.set(at, SNOW_ID);
        floor.remove(at - IVec3::Y);
        let mut app = App::new();
        app.insert_resource(floor);
        let plugin = FlatWorldPlugin::<Floor>::shown_in(AppState::MainMenu).shaded();
        let mut app = floor_app_in(app, plugin);
        settle_floor(&mut app);
        for (step, layers) in (0..).zip([7, 8, 7]) {
            let mut floor = app.world_mut().resource_mut::<Floor>();
            floor.snow_layers = layers;
            floor.changed(at);
            settle_floor(&mut app);
            assert_as_if_drawn_anew(&app, step);
        }
    }

    #[test]
    fn blocks_that_fill_part_of_their_place_brighten_with_the_place_beside_them() {
        // Stairs in the ground are dark until the block above or beside them
        // is broken. Then the block behind them is lit too, two places from
        // the broken one, and in the second pit in the next chunk.
        let (edge, z) = (CHUNK_SIDE - 1, 8);
        let above = [IVec3::new(4, 2, z)];
        let before = [IVec3::new(edge, 2, z), IVec3::new(edge, 1, z)];
        let pits = [
            (IVec3::new(4, 1, z), above.as_slice()),
            (IVec3::new(edge + 1, 1, z), before.as_slice()),
        ];
        for (stairs, broken) in pits {
            let mut app = App::new();
            let mut floor = Floor::default();
            floor.set(stairs, Stairs::STONE_ID);
            app.insert_resource(floor);
            let plugin = FlatWorldPlugin::<Floor>::shown_in(AppState::MainMenu).shaded();
            let mut app = floor_app_in(app, plugin);
            settle_floor(&mut app);
            for (step, at) in (0..).zip(broken) {
                app.world_mut().resource_mut::<Floor>().remove(*at);
                settle_floor(&mut app);
                assert_as_if_drawn_anew(&app, step);
            }
        }
    }

    #[test]
    fn stairs_in_the_wall_of_a_closed_room_are_dark_inside_and_bright_outside() {
        // game-mechanics/LIGHT.md, Light sources: a face shows the light that
        // reaches it, and none of the open reaches a room in the ground with
        // stairs in its roof or in one of its walls, a pit behind them.
        let dark = u16::MAX / 15 * 15;
        for room in [IVec3::NEG_Y, IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
            let stairs = IVec3::new(8, if room.y == 0 { 1 } else { 2 }, 8);
            let mut floor = Floor::default();
            floor.set(stairs, Stairs::STONE_ID);
            floor.remove(stairs + room);
            floor.remove(stairs - room);
            floor.remove(stairs - room + IVec3::Y);
            let faces = shaded_chunk_faces(&floor, IVec2::ZERO, Shading::NONE);
            let lost = |block: IVec3, towards: IVec3| -> BTreeSet<u16> {
                let lights = face_lights(&faces).into_iter();
                lights
                    .filter(|(at, normal, _)| {
                        *at == block.to_array() && *normal == pack_normal(towards)
                    })
                    .map(|(_, _, light)| light[1])
                    .collect()
            };
            assert_eq!(lost(stairs, room), [dark].into(), "towards {room}");
            assert_eq!(lost(stairs, -room), [0].into(), "away from {room}");
            // The stairs face north and close off the south and the place
            // below them: what lies around the gap over their tread, itself
            // and the full blocks above and beside it, opens to the room in
            // the north or to the open.
            let around = match (room.y, room.z) {
                (0, -1) => dark,
                (0, 0) => continue,
                _ => 0,
            };
            assert_eq!(lost(stairs, IVec3::Y), [around].into(), "tread, {room}");
            let lying = Lit::in_place(&floor, stairs).lost;
            assert_eq!(
                u16::from(lying) * (u16::MAX / 15),
                around,
                "lying there, {room}"
            );
            for side in [IVec3::X, IVec3::NEG_X, IVec3::Y] {
                if side.y == 0 || room.y == 0 {
                    let found = lost(stairs + side, -side);
                    assert_eq!(found, [around].into(), "beside at {side}, {room}");
                }
            }
        }
    }

    #[test]
    fn a_face_before_the_closed_side_of_stairs_shows_the_light_of_its_own_place() {
        // The top of a chest in a closed room, under stairs in the roof, is
        // dark; the side of a fence in the open, at the back of stairs that
        // face into a closed room, is not.
        let dark = u16::MAX / 15 * 15;
        let under = (CHEST_ID, IVec3::new(8, 1, 8), IVec3::Y, dark);
        let behind = (FENCE_ID, IVec3::new(8, 1, 8), IVec3::NEG_Z, 0);
        for (id, at, towards, lost) in [under, behind] {
            let mut floor = Floor::default();
            floor.set(at, id);
            floor.set(at + towards, Stairs::STONE_ID);
            let open = if towards == IVec3::Y {
                at + IVec3::X
            } else {
                floor.remove(at + 2 * towards);
                at + IVec3::Y
            };
            floor.remove(open);
            let faces = shaded_chunk_faces(&floor, IVec2::ZERO, Shading::NONE);
            let found: BTreeSet<u16> = face_lights(&faces)
                .into_iter()
                .filter(|(block, normal, _)| {
                    *block == at.to_array() && *normal == pack_normal(towards)
                })
                .map(|(_, _, light)| light[1])
                .collect();
            assert_eq!(found, [lost].into(), "{id}");
        }
    }

    #[test]
    fn stairs_set_into_the_wall_of_a_closed_room_look_as_if_drawn_anew() {
        // They face north into the room, a pit behind them. The room
        // stays dark around them.
        let stairs = IVec3::new(8, 1, 8);
        let mut app = App::new();
        let mut floor = Floor::default();
        for at in [IVec3::NEG_Z, IVec3::Z, IVec3::new(0, 1, 1)] {
            floor.remove(stairs + at);
        }
        app.insert_resource(floor);
        let plugin = FlatWorldPlugin::<Floor>::shown_in(AppState::MainMenu).shaded();
        let mut app = floor_app_in(app, plugin);
        settle_floor(&mut app);
        let mut floor = app.world_mut().resource_mut::<Floor>();
        floor.set(stairs, Stairs::STONE_ID);
        settle_floor(&mut app);
        assert_as_if_drawn_anew(&app, 0);
    }

    #[test]
    fn a_row_of_stairs_in_the_wall_of_a_closed_room_is_dark_inside() {
        // As above, with three stairs side by side, which face north into a
        // room as long as they are.
        let mut floor = Floor::default();
        for x in 7..10 {
            floor.set(IVec3::new(x, 1, 8), Stairs::STONE_ID);
            floor.remove(IVec3::new(x, 1, 7));
            floor.remove(IVec3::new(x, 1, 9));
            floor.remove(IVec3::new(x, 2, 9));
        }
        let faces = shaded_chunk_faces(&floor, IVec2::ZERO, Shading::NONE);
        let up = pack_normal(IVec3::Y);
        let treads: Vec<_> = face_lights(&faces)
            .into_iter()
            .filter(|([_, y, z], normal, _)| (*y, *z) == (1, 8) && *normal == up)
            .map(|(_, _, light)| light[1] / (u16::MAX / 15))
            .collect();
        assert_eq!(treads, [15; 3]);
    }

    /// Breaks blocks of the floor around the corner where four chunks meet,
    /// puts them back, and sets torches there and blocks of the kinds `ids`,
    /// these at `levels`, and checks after each step that every chunk looks as
    /// if drawn anew. A few steps only, as every chunk is drawn anew at each.
    fn assert_changes_look_as_if_drawn_anew(levels: Range<i32>, ids: [&'static str; 4]) {
        let mut app = App::new();
        app.insert_resource(Floor {
            caves: true,
            ..default()
        });
        let plugin = FlatWorldPlugin::<Floor>::shown_in(AppState::MainMenu).shaded();
        let mut app = floor_app_in(app, plugin);
        settle_floor(&mut app);
        let mut draws = crate::worldgen::seed::SplitMix64(1038);
        let mut draw = |below: u64| (draws.next_u64() % below) as i32;
        for step in 0..24 {
            for _ in 0..=draw(3) {
                let mut at =
                    IVec3::new(CHUNK_SIDE - 4 + draw(8), draw(3), CHUNK_SIDE - 4 + draw(8));
                let what = draw(16);
                if what > 11 {
                    at.y = levels.start + draw(levels.len() as u64);
                }
                let mut floor = app.world_mut().resource_mut::<Floor>();
                match what {
                    0 => floor.set_torch(at),
                    1..=6 => floor.remove(at),
                    12..=15 => floor.set(at, ids[what as usize - 12]),
                    _ => floor.put_back(at),
                }
            }
            settle_floor(&mut app);
            assert_as_if_drawn_anew(&app, step);
        }
    }

    /// Checks that every chunk has the faces and the light it would have
    /// drawn anew, after `step`.
    fn assert_as_if_drawn_anew(app: &App, step: i32) {
        let floor = app.world().resource::<Floor>();
        let drawn = app.world().resource::<DrawnChunks<Floor>>();
        for chunk in floor.drawn_chunks() {
            let kept = drawn.chunks[&chunk].faces.clone().unwrap_or_default();
            let anew = shaded_chunk_faces(floor, chunk, drawn.shading);
            assert!(
                face_set(&kept) == face_set(&anew),
                "step {step}: chunk {chunk} looks as if drawn anew"
            );
            assert!(
                face_lights(&kept) == face_lights(&anew),
                "step {step}: chunk {chunk} is lit as if drawn anew"
            );
        }
    }

    #[test]
    fn a_tunnel_dug_block_by_block_into_the_next_chunk_is_lit_as_if_drawn_anew() {
        // The light at a block dug before the border reaches the next chunk
        // only with the blocks dug after it.
        let mut app = App::new();
        app.insert_resource(Floor::default());
        let plugin = FlatWorldPlugin::<Floor>::shown_in(AppState::MainMenu).shaded();
        let mut app = floor_app_in(app, plugin);
        settle_floor(&mut app);
        let (from, z) = (CHUNK_SIDE - 6, 8);
        let shaft = [IVec3::new(from, 2, z), IVec3::new(from, 1, z)];
        let tunnel = (from + 1..CHUNK_SIDE + 4).map(|x| IVec3::new(x, 1, z));
        for (step, at) in (0..).zip(shaft.into_iter().chain(tunnel)) {
            app.world_mut().resource_mut::<Floor>().remove(at);
            settle_floor(&mut app);
            assert_as_if_drawn_anew(&app, step);
        }
    }

    /// The levels of light from the sky the top of the floor lacks at `x`, in
    /// the middle of the world, where `floor` lies.
    fn lost_on_top(floor: &Floor, x: i32) -> Option<u16> {
        let chunk = IVec2::new(x, CHUNK_SIDE).div_euclid(IVec2::splat(CHUNK_SIDE));
        let faces = shaded_chunk_faces(floor, chunk, Shading::NONE);
        let lights = face_lights(&faces);
        let top = pack_normal(IVec3::Y);
        let mut lights = lights.iter();
        let (_, _, light) =
            lights.find(|(block, normal, _)| *block == [x, 2, CHUNK_SIDE] && *normal == top)?;
        Some(light[1] / (u16::MAX / 15))
    }

    #[test]
    fn blocks_that_fill_part_of_their_place_stand_in_the_light_around_them() {
        // Light passes through some of these blocks and not through stairs and
        // chests, but the ground and the walls beside them are seen: in the
        // open nothing there is dark. Only a bed takes 1 level of the light in
        // its own place (game-mechanics/LIGHT.md, Light sources), so the faces
        // that look into that place, of the wall behind it and of the bed
        // beside it, show 1 level less.
        for id in [
            FENCE_ID,
            FENCE_GATE_ID,
            Stairs::STONE_ID,
            BED.id,
            CHEST_ID,
            SNOW_ID,
        ] {
            let mut floor = Floor::default();
            // A row of three, so that the middle one stands between two of
            // its kind, with a wall behind it.
            let middle = IVec3::new(24, 3, 24);
            for along in -1..=1 {
                floor.set(middle + IVec3::X * along, id);
                floor.set(middle + IVec3::new(along, 0, 1), "wanderlands:block:stone");
            }
            let faces = shaded_chunk_faces(&floor, IVec2::ONE, Shading::NONE);
            let near = |block: &[i32; 3]| {
                let away = (IVec3::from_array(*block) - middle).abs();
                away.max_element() <= 2 && block[1] >= 2
            };
            // Stairs and beds lie flat on the ground, stairs also on the wall
            // behind them: nobody sees the faces there.
            let covered = |block: &[i32; 3], normal: [i8; 4]| {
                let hides = |towards: IVec3| {
                    let away = IVec3::from_array(*block) + towards - middle;
                    normal == pack_normal(towards)
                        && away.abs().max_element() <= 1
                        && away.yz() == IVec2::ZERO
                };
                let stairs = id == Stairs::STONE_ID;
                (stairs || id == BED.id) && hides(IVec3::Y) || stairs && hides(IVec3::NEG_Z)
            };
            let taken = |block: &[i32; 3], normal: [i8; 4]| {
                let front = ALL_DIRECTIONS
                    .into_iter()
                    .find(|side| pack_normal(*side) == normal)
                    .map(|side| IVec3::from_array(*block) + side);
                let in_bed = front.is_some_and(|at| floor.block_id(at) == Some(BED.id));
                if in_bed { u16::MAX / 15 } else { 0 }
            };
            let lights = face_lights(&faces).into_iter();
            let dark: Vec<_> = lights
                .filter(|(block, normal, light)| {
                    near(block) && light[1] > taken(block, *normal) && !covered(block, *normal)
                })
                .collect();
            assert_eq!(dark, [], "faces that lack light around {id}");
            assert!(
                faces.keys().any(|look| look.id == id),
                "{id} is drawn itself"
            );
        }
    }

    #[test]
    fn a_door_in_the_open_is_as_bright_as_the_walls_beside_it() {
        // game-mechanics/LIGHT.md, Light passing through blocks: a door dims
        // the light that passes it, not the light that falls on it.
        let mut floor = Floor::default();
        let at = IVec3::new(24, 3, 24);
        floor.set(at, door::ID);
        let faces = shaded_chunk_faces(&floor, IVec2::ONE, Shading::NONE);
        let lights = face_lights(&faces).into_iter();
        let lost: Vec<u16> = lights
            .filter(|(block, ..)| *block == at.to_array())
            .map(|(_, _, light)| light[1])
            .collect();
        assert_eq!(lost, [0; 4], "the four sides of the door");
    }

    #[test]
    fn water_is_drawn_as_bright_as_light_reaches_it() {
        // Its material is the one whose lighting step knows the light of its
        // place; the engine's own shows full daylight in every cave.
        let mut floor = Floor::default();
        floor.set(IVec3::new(24, 3, 24), WATER_ID);
        let mut app = App::new();
        app.insert_resource(floor);
        let plugin = FlatWorldPlugin::<Floor>::shown_in(AppState::MainMenu).shaded();
        let mut app = floor_app_in(app, plugin);
        settle_floor(&mut app);
        let mut water = app.world_mut().query::<(
            &MeshMaterial3d<WaterMaterial>,
            Option<&MeshMaterial3d<StandardMaterial>>,
        )>();
        let drawn: Vec<bool> = water
            .iter(app.world())
            .map(|(_, engines)| engines.is_none())
            .collect();
        assert!(!drawn.is_empty(), "the water has its own material");
        assert!(drawn.iter().all(|own| *own), "and no other");
    }

    /// The light on the meshes of the falling block and the loose blocks of
    /// `app`: that from blocks and the levels from the sky they lack.
    fn loose_lights(app: &mut App) -> Vec<Option<(u32, u32)>> {
        let mut meshes = app
            .world_mut()
            .query_filtered::<Option<&bevy::mesh::MeshTag>, (With<Mesh3d>, Without<WorldMesh<Floor>>)>();
        let [blocks, lost] = pack_light(Lit { blocks: 1, lost: 1 }).map(u32::from);
        meshes
            .iter(app.world())
            .map(|tag| tag.map(|tag| ((tag.value & 0xFFFF) / blocks, (tag.value >> 16) / lost)))
            .collect()
    }

    #[test]
    fn a_falling_block_shows_the_light_of_the_place_it_is_in() {
        use crate::falling::{FallingBlock, FallingBlocks};
        // In the chunk that keeps its light, and in one far from the players
        // that keeps none.
        for keep in [IVec2::ZERO, IVec2::ONE] {
            let mut app = App::new();
            app.insert_resource(Floor {
                keep: Some(keep),
                ..default()
            });
            let plugin = FlatWorldPlugin::<Floor>::shown_in(AppState::MainMenu).shaded();
            let mut app = floor_app_in(app, plugin);
            app.init_resource::<FallingBlocks>()
                .add_systems(Update, crate::render::falling::draw_falling);
            let cave = IVec3::new(5, 1, 5);
            app.world_mut().resource_mut::<Floor>().remove(cave);
            let sand = |pos| FallingBlock::starting(0, "wanderlands:block:sand", pos);
            let put = |app: &mut App, pos| {
                app.world_mut().resource_mut::<FallingBlocks>().blocks = vec![sand(pos)];
                settle_floor(app);
                app.update();
                loose_lights(app)
            };
            let lights = put(&mut app, cave);
            assert_eq!(lights, [Some((0, 15))], "in a closed cave");
            let lights = put(&mut app, cave + IVec3::Y * 3);
            assert_eq!(lights, [Some((0, 0))], "in the open");
            assert_eq!(put(&mut app, cave), [Some((0, 15))], "in the cave again");
            let mut floor = app.world_mut().resource_mut::<Floor>();
            floor.remove(cave + IVec3::X);
            floor.set_torch(cave + IVec3::X * 2);
            assert_eq!(put(&mut app, cave), [Some((12, 15))], "near a torch");
            app.world_mut()
                .resource_mut::<Floor>()
                .remove(cave + IVec3::Y);
            assert_eq!(put(&mut app, cave), [Some((12, 0))], "in a shaft");
        }
    }

    #[test]
    fn the_ground_under_a_roof_gets_less_light_from_the_sky_as_the_roof_tells() {
        // game-mechanics/LIGHT.md, Sky light and time of day: under a roof
        // that lets no light through, 1 less for each block in from the open;
        // leaves take 1, glass none.
        let under = |id: &'static str| {
            let mut floor = Floor::default();
            for x in 8..2 * CHUNK_SIDE {
                for z in 0..2 * CHUNK_SIDE {
                    floor.set(IVec3::new(x, 5, z), id);
                }
            }
            [7, 8, 11, 17].map(|x| lost_on_top(&floor, x))
        };
        assert_eq!(
            under("wanderlands:block:stone"),
            [Some(0), Some(1), Some(4), Some(10)],
            "stone"
        );
        assert_eq!(
            under(leaves::ID),
            [Some(0), Some(1), Some(1), Some(1)],
            "leaves"
        );
        assert_eq!(under(glass::ID), [Some(0); 4], "glass");
    }

    #[test]
    fn a_face_in_a_closed_cave_gets_no_light_from_the_sky() {
        // game-mechanics/LIGHT.md, Light: with no light from the sky or from
        // blocks the level is 0, by day as by night.
        let cave = IVec3::new(8, 1, 8);
        let mut floor = Floor::default();
        floor.remove(cave);
        let faces = shaded_chunk_faces(&floor, IVec2::ZERO, Shading::NONE);
        let below = (cave - IVec3::Y).to_array();
        let up = pack_normal(IVec3::Y);
        let lights = face_lights(&faces);
        let mut inside = lights
            .iter()
            .filter(|(block, normal, _)| *block == below && *normal == up);
        assert_eq!(
            inside.next().map(|(_, _, light)| *light),
            Some([0, u16::MAX])
        );
    }

    #[test]
    fn a_torch_set_near_a_chunk_border_lights_the_chunk_across_it() {
        // game-mechanics/LIGHT.md, Light sources: a torch's light reaches 13
        // blocks, across the border of its chunk. The torch stands in a pit
        // 3 blocks from the border; the top of the floor 1 block beyond the
        // border is 6 blocks from it along the axes, and so lit.
        let mut app = floor_app();
        let lit_in = |app: &App, chunk: IVec2| -> bool {
            let drawn = app.world().resource::<DrawnChunks<Floor>>();
            let meshes = app.world().resource::<Assets<Mesh>>();
            drawn.chunks[&chunk]
                .meshes
                .values()
                .filter_map(|(entity, _)| app.world().get::<Mesh3d>(*entity))
                .filter_map(|mesh| meshes.get(&mesh.0))
                .any(|mesh| match mesh.attribute(PACKED_LIGHT) {
                    Some(VertexAttributeValues::Unorm16x2(lights)) => {
                        lights.iter().any(|light| light[0] > 0)
                    }
                    _ => false,
                })
        };
        let across = IVec2::new(1, 0);
        assert!(!lit_in(&app, across), "no light before the torch");
        app.world_mut()
            .resource_mut::<Floor>()
            .set_torch(IVec3::new(CHUNK_SIDE - 3, 2, 6));
        app.update();
        app.update();
        assert!(lit_in(&app, IVec2::ZERO), "the torch's own chunk is lit");
        assert!(lit_in(&app, across), "the chunk across the border is lit");
    }

    #[test]
    fn a_change_in_a_chunk_without_its_faces_draws_it_whole_and_right() {
        let mut app = floor_app();
        app.world_mut().resource_mut::<Floor>().keep = Some(IVec2::ZERO);
        app.update();
        let far = IVec2::new(1, 1);
        let pos = IVec3::new(CHUNK_SIDE + 5, 2, CHUNK_SIDE + 6);
        app.world_mut().resource_mut::<Floor>().remove(pos);
        app.update();
        let floor = app.world().resource::<Floor>();
        let fresh: usize = shaded_chunk_faces(floor, far, Shading::NONE)
            .values()
            .map(|kind| kind.joined().positions.len())
            .sum();
        assert!(fresh > 0, "the chunk shows faces");
        assert_eq!(floor_mesh_corners(&app, far), fresh, "drawn as anew");
        let drawn = app.world().resource::<DrawnChunks<Floor>>();
        assert_eq!(
            drawn.chunks[&far].block_stamp,
            floor.chunk_block_stamp(far),
            "drawn after the change"
        );
        assert!(
            drawn.chunks[&far].faces.is_none(),
            "still without its faces"
        );
    }

    #[test]
    fn a_chunk_drawn_again_in_part_looks_as_if_drawn_anew() {
        // Issue #499: drawing only the faces around a change gives the same
        // faces as drawing the whole chunk again.
        drawn_again_in_part_looks_as_if_drawn_anew(floor_app(), Shading::NONE);
    }

    #[test]
    fn a_shaded_chunk_drawn_again_in_part_looks_as_if_drawn_anew() {
        // Issue #566: the shaded corners around a change follow it at once,
        // as a drawing of the whole chunk shows them.
        let mut app =
            floor_app_drawn(FlatWorldPlugin::<Floor>::shown_in(AppState::MainMenu).shaded());
        app.insert_resource(Settings::default());
        app.update();
        drawn_again_in_part_looks_as_if_drawn_anew(app, Shading::in_play(true));
    }

    /// Takes blocks out of the floor of `app`, drawn with `shading`, step by
    /// step, and checks after each step that every chunk shows at once as many
    /// corners as a drawing of the whole chunk would show, and the same faces
    /// when the chunks around the change have been lit again.
    fn drawn_again_in_part_looks_as_if_drawn_anew(mut app: App, shading: Shading) {
        let last = CHUNK_SIDE - 1;
        let steps: [&[IVec3]; 5] = [
            &[IVec3::new(5, 2, 6)],
            &[IVec3::new(last, 2, 6), IVec3::new(last, 1, 6)],
            &[
                IVec3::new(last, 2, last),
                IVec3::new(CHUNK_SIDE, 2, CHUNK_SIDE),
            ],
            &[
                IVec3::new(5, 1, 6),
                IVec3::new(5, 0, 6),
                IVec3::new(6, 2, 6),
            ],
            &[IVec3::new(0, 2, 0), IVec3::new(20, 2, 3)],
        ];
        for changes in steps {
            for pos in changes {
                app.world_mut().resource_mut::<Floor>().remove(*pos);
            }
            app.update();
            let floor = app.world().resource::<Floor>();
            for chunk in floor.drawn_chunks() {
                let fresh: usize = shaded_chunk_faces(floor, chunk, shading)
                    .values()
                    .map(|kind| kind.joined().positions.len())
                    .sum();
                assert_eq!(
                    floor_mesh_corners(&app, chunk),
                    fresh,
                    "chunk {chunk} at once after {changes:?}"
                );
            }
            settle_floor(&mut app);
            let floor = app.world().resource::<Floor>();
            let drawn = app.world().resource::<DrawnChunks<Floor>>();
            for chunk in floor.drawn_chunks() {
                let kept = drawn.chunks[&chunk].faces.clone().unwrap_or_default();
                assert_eq!(
                    face_set(&kept),
                    face_set(&shaded_chunk_faces(floor, chunk, shading)),
                    "chunk {chunk} after {changes:?}"
                );
            }
        }
    }

    #[test]
    fn flowing_water_drawn_step_by_step_looks_as_if_drawn_anew() {
        // Issue #499: water spreading from a source across a chunk corner,
        // each step drawn as it comes, ends up drawn as a fresh drawing of
        // the world would draw it.
        use crate::fluids::lava::{Lava, LavaRules};
        use crate::fluids::water::Water;
        use crate::fluids::{FluidWorld, tick};
        use crate::world::streaming::MadeWorld;
        use crate::worldgen::WorldSeed;

        // The chunk where this seed's player started before the start moved
        // to the plains (issue #555), and the chunks around it, as a new
        // world made them: the test keeps the same land.
        let chunk = IVec2::new(24, -13).div_euclid(IVec2::splat(CHUNK_SIDE));
        let mut world = MadeWorld::new(WorldSeed::chosen(31));
        let around = (-1..=1)
            .flat_map(|dz| (-1..=1).map(move |dx| chunk + IVec2::new(dx, dz)))
            .collect();
        world.follow(&around);
        // Over the corner of that chunk, high in the air.
        let corner = chunk * CHUNK_SIDE;
        let top = (-1..=0)
            .flat_map(|dx| (-1..=0).map(move |dz| IVec2::new(dx, dz)))
            .map(|d| DrawnWorld::chunk_highest(&world, chunk + d))
            .max()
            .unwrap_or(HIGHEST_TEST_LEVEL);
        let source = IVec3::new(corner.x, top + 2, corner.y);
        assert!(FluidWorld::replace(
            &mut world,
            source,
            Some(WATER_ID),
            None
        ));
        let mut drawn: HashMap<IVec2, (u64, BTreeMap<Look, Faces>)> = world
            .drawn_chunks()
            .into_iter()
            .map(|chunk| {
                (
                    chunk,
                    (world.chunk_stamp(chunk), chunk_faces(&world, chunk)),
                )
            })
            .collect();
        let (mut lava, mut water) = (Lava::default(), Water::default());
        for step in 1..=160 {
            tick(&mut world, &mut lava, &mut water, LavaRules::SURFACE);
            for chunk in world.drawn_chunks() {
                let stamp = world.chunk_stamp(chunk);
                let Some((at, faces)) = drawn.remove(&chunk) else {
                    continue;
                };
                let faces = if at == stamp {
                    faces
                } else {
                    redrawn_faces(&world, chunk, Some((at, faces)), Shading::NONE, None, None).0
                };
                drawn.insert(chunk, (stamp, faces));
            }
            if step % 40 == 0 {
                for (chunk, (_, faces)) in &drawn {
                    assert_eq!(
                        face_set(faces),
                        face_set(&chunk_faces(&world, *chunk)),
                        "chunk {chunk} after {step} ticks"
                    );
                }
            }
        }
    }

    /// Where the water starts if no chunk tells its highest block.
    const HIGHEST_TEST_LEVEL: i32 = 120;

    /// The made world, drawn as a world that tells drawing each block by
    /// itself: it keeps every default of [`DrawnWorld`] that drawing a
    /// chunk speeds up with.
    #[derive(Resource)]
    struct PlaceByPlace(crate::world::streaming::MadeWorld);

    impl DrawnWorld for PlaceByPlace {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.0.block_id(pos).is_some()
        }

        fn width(&self) -> i32 {
            0
        }

        fn highest_level(&self) -> i32 {
            DrawnWorld::highest_level(&self.0)
        }

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            self.0.block_id(pos)
        }

        fn see_through(&self, pos: IVec3) -> bool {
            DrawnWorld::see_through(&self.0, pos)
        }

        fn face_look(&self, pos: IVec3, normal: IVec3) -> (Option<String>, Option<IVec3>) {
            DrawnWorld::face_look(&self.0, pos, normal)
        }

        fn fluid_level(&self, pos: IVec3) -> Option<u8> {
            self.0.fluid_level(pos)
        }

        fn chunk_highest(&self, chunk: IVec2) -> i32 {
            self.0.chunk_top(chunk)
        }

        fn closed_below(&self) -> bool {
            DrawnWorld::closed_below(&self.0)
        }
    }

    /// Each face of `faces` cut into the squares of single blocks it
    /// covers, each square as its look, its corners with the texture
    /// coordinates there (moved by whole textures to start at 0) and their
    /// colours, as bits. A face that is no square in an axis plane is kept
    /// whole.
    fn unit_squares(faces: &BTreeMap<Look, Faces>) -> Vec<(Look, Vec<u32>)> {
        let mut out = Vec::new();
        for (look, kind) in faces {
            for quad in 0..kind.positions.len() / 4 {
                let at = |c: usize| Vec3::from_array(kind.positions[quad * 4 + c]);
                let uv = |c: usize| Vec2::from_array(kind.uvs[quad * 4 + c]);
                let colour = |c: usize| kind.colour_at(quad * 4 + c).unwrap_or([1.0; 4]);
                let low = (0..4).map(at).fold(Vec3::splat(f32::MAX), Vec3::min);
                let high = (0..4).map(at).fold(Vec3::splat(f32::MIN), Vec3::max);
                let size = high - low;
                let flat = size.to_array().iter().filter(|s| **s == 0.0).count() == 1;
                let whole = low.fract() == Vec3::ZERO && size.fract() == Vec3::ZERO;
                if !flat || !whole {
                    let mut bits = Vec::new();
                    for c in 0..4 {
                        bits.extend(at(c).to_array().map(f32::to_bits));
                        bits.extend(uv(c).to_array().map(f32::to_bits));
                        bits.extend(colour(c).map(f32::to_bits));
                    }
                    out.push((look.clone(), bits));
                    continue;
                }
                // The texture coordinates as an affine map of the place.
                let place_uv = |p: Vec3| {
                    // Barycentric on the rectangle: corners 0, 1 and 3 span it.
                    let (o, e1, e2) = (at(0), at(1) - at(0), at(3) - at(0));
                    let s = (p - o).dot(e1) / e1.length_squared();
                    let t = (p - o).dot(e2) / e2.length_squared();
                    // Texture coordinates of the squares are whole or half
                    // numbers; rounding takes away the error of the sums.
                    ((uv(0) + (uv(1) - uv(0)) * s + (uv(3) - uv(0)) * t) * 64.0).round() / 64.0
                };
                let steps = size.max(Vec3::ONE).as_ivec3();
                let axes: Vec<usize> = (0..3).filter(|k| size[*k] != 0.0).collect();
                for i in 0..steps[axes[0]] {
                    for j in 0..steps[axes[1]] {
                        let mut offset = Vec3::ZERO;
                        offset[axes[0]] = i as f32;
                        offset[axes[1]] = j as f32;
                        // The square's corners in the order of the face's own.
                        let corners: Vec<Vec3> = (0..4)
                            .map(|c| {
                                let mut p = low + offset;
                                for k in &axes {
                                    if at(c)[*k] > low[*k] {
                                        p[*k] += 1.0;
                                    }
                                }
                                p
                            })
                            .collect();
                        let uvs: Vec<Vec2> = corners.iter().map(|p| place_uv(*p)).collect();
                        let shift = uvs
                            .iter()
                            .copied()
                            .fold(Vec2::splat(f32::MAX), Vec2::min)
                            .floor();
                        let mut bits = Vec::new();
                        for c in 0..4 {
                            bits.extend(corners[c].to_array().map(f32::to_bits));
                            bits.extend((uvs[c] - shift).to_array().map(f32::to_bits));
                            bits.extend(colour(c).map(f32::to_bits));
                        }
                        out.push((look.clone(), bits));
                    }
                }
            }
        }
        out.sort();
        out
    }

    #[test]
    fn joined_faces_cover_the_same_squares_with_the_same_look() {
        // Issue #672: the land looks the same up close, with fewer faces.
        use crate::world::streaming::MadeWorld;
        use crate::worldgen::WorldSeed;

        let world = MadeWorld::new_world(WorldSeed::chosen(31));
        let feet = world.start_feet().floor().as_ivec3();
        let chunk = IVec2::new(feet.x.div_euclid(CHUNK_SIDE), feet.z.div_euclid(CHUNK_SIDE));
        for shading in [
            Shading::NONE,
            Shading::in_play(true),
            Shading::in_play(false),
        ] {
            let faces = shaded_chunk_faces(&world, chunk, shading);
            let joined: BTreeMap<Look, Faces> = faces
                .iter()
                .map(|(look, kind)| (look.clone(), kind.joined()))
                .collect();
            assert_eq!(unit_squares(&joined), unit_squares(&faces), "{shading:?}");
            let count = |faces: &BTreeMap<Look, Faces>| -> usize {
                faces.values().map(|kind| kind.positions.len()).sum()
            };
            assert!(
                count(&joined) < count(&faces),
                "{shading:?}: {} corners joined from {}",
                count(&joined),
                count(&faces)
            );
        }
    }

    // Drawing a chunk of the made world reads its blocks a chunk at a time,
    // asks the look of each kind's faces once and passes over the blocks
    // buried in the ground: it draws the very faces that asking for every
    // block, and every face, by itself draws, on land and around water.
    #[test]
    fn a_chunk_drawn_the_quick_way_shows_the_same_faces() {
        use crate::fluids::FluidWorld;
        use crate::world::streaming::MadeWorld;
        use crate::worldgen::WorldSeed;

        let mut world = MadeWorld::new_world(WorldSeed::chosen(31));
        let feet = world.start_feet().floor().as_ivec3();
        let chunk = IVec2::new(feet.x.div_euclid(CHUNK_SIDE), feet.z.div_euclid(CHUNK_SIDE));
        // A pool across the chunk's west edge, still and flowing, and a
        // column of falling water.
        let edge = chunk.x * CHUNK_SIDE;
        for (i, dx) in (-2..=2).enumerate() {
            for dz in 0..3 {
                let pos = IVec3::new(edge + dx, feet.y + 1, feet.z + dz);
                let level = u8::try_from(i).ok();
                assert!(FluidWorld::replace(&mut world, pos, Some(WATER_ID), level));
            }
        }
        for dy in 2..5 {
            let pos = IVec3::new(edge + 1, feet.y + dy, feet.z);
            let level = Some(FALLING_WATER_LEVEL);
            assert!(FluidWorld::replace(&mut world, pos, Some(WATER_ID), level));
        }
        let quick = chunk_faces(&world, chunk);
        let slow_world = PlaceByPlace(world.clone());
        let corner = chunk * CHUNK_SIDE;
        let highest = slow_world.chunk_highest(chunk);
        let mut snapshot = Snapshot::of(
            &slow_world,
            IVec3::new(corner.x - 1, -1, corner.y - 1),
            IVec3::new(corner.x + CHUNK_SIDE, highest + 2, corner.y + CHUNK_SIDE),
        );
        // The same caves closed to the sky (issue #719).
        snapshot.sky = closed_caves(&world, chunk);
        let mut slow = Groups::default();
        for x in corner.x..corner.x + CHUNK_SIDE {
            for z in corner.y..corner.y + CHUNK_SIDE {
                for y in 0..=highest {
                    add_block_faces(&mut slow, &snapshot, IVec3::new(x, y, z), Shading::NONE);
                }
            }
        }
        let slow = slow.into_looks(&snapshot.palette);
        assert!(
            slow.keys().any(|look| look.id == WATER_ID),
            "the chunk shows water"
        );
        assert_eq!(
            quick.keys().collect::<Vec<_>>(),
            slow.keys().collect::<Vec<_>>(),
            "looks"
        );
        for (look, faces) in &slow {
            let fast = &quick[look];
            assert_eq!(fast.positions, faces.positions, "{look:?}");
            assert_eq!(fast.normals, faces.normals, "{look:?}");
            assert_eq!(fast.uvs, faces.uvs, "{look:?}");
            assert_eq!(fast.indices, faces.indices, "{look:?}");
            assert_eq!(fast.blocks, faces.blocks, "{look:?}");
        }
    }

    /// A drawn world for shading: a floor of stone at level 0 from 0 to 4
    /// in x and z, one stone block on it at (2, 1, 2), one stone block
    /// floating alone at (8, 3, 8), and water on the floor at (0, 1, 0).
    #[derive(Resource)]
    struct Yard;

    impl DrawnWorld for Yard {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn width(&self) -> i32 {
            CHUNK_SIDE
        }

        fn highest_level(&self) -> i32 {
            3
        }

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            match (pos.x, pos.y, pos.z) {
                (0..=4, 0, 0..=4) | (2, 1, 2) | (8, 3, 8) => Some("wanderlands:block:stone"),
                (0, 1, 0) => Some(WATER_ID),
                _ => None,
            }
        }

        fn see_through(&self, pos: IVec3) -> bool {
            self.block_id(pos) == Some(WATER_ID)
        }
    }

    /// The face of the stone block at `block` whose outward direction is
    /// `normal`, drawn with `shading`: its corners and their colours.
    fn yard_face(block: IVec3, normal: IVec3, shading: Shading) -> Option<Vec<(Vec3, [f32; 4])>> {
        let kinds = shaded_chunk_faces(&Yard, IVec2::ZERO, shading);
        kinds
            .iter()
            .filter(|(look, _)| look.id == "wanderlands:block:stone")
            .find_map(|(_, faces)| {
                (0..faces.blocks.len()).find_map(|quad| {
                    let facing = faces.normal_at(quad * 4);
                    (faces.blocks[quad] == block && facing == normal).then(|| {
                        (quad * 4..quad * 4 + 4)
                            .map(|i| {
                                let colour = faces.colour_at(i).unwrap_or([1.0; 4]);
                                (Vec3::from_array(faces.positions[i]), colour)
                            })
                            .collect()
                    })
                })
            })
    }

    const ALL_DIRECTIONS: [IVec3; 6] = [
        IVec3::Y,
        IVec3::NEG_Y,
        IVec3::X,
        IVec3::NEG_X,
        IVec3::Z,
        IVec3::NEG_Z,
    ];

    #[test]
    fn in_play_each_face_has_the_brightness_of_its_direction() {
        // Issue #566: the faces of a block in the open show the brightness
        // of the direction they face (game-mechanics/LIGHT.md, Face
        // shading), the same at every corner.
        let alone = IVec3::new(8, 3, 8);
        for corners in [false, true] {
            for normal in ALL_DIRECTIONS {
                let face = yard_face(alone, normal, Shading::in_play(corners));
                let face = face.unwrap_or_default();
                assert_eq!(face.len(), 4, "the {normal} face is drawn");
                for (_, colour) in face {
                    let wanted = face_brightness(normal);
                    // Shown to the nearest 255th (issue #707).
                    let shown = unpack_colour(pack_colour([wanted, wanted, wanted, 1.0]));
                    assert_eq!(colour, shown, "{normal}");
                }
            }
        }
    }

    #[test]
    fn a_face_beside_a_block_is_darker_at_the_corners_towards_it() {
        // Issue #566: the top of the floor beside the block on it is darker
        // at the corners next to that block, and only there.
        let floor = IVec3::new(3, 0, 2);
        let face = yard_face(floor, IVec3::Y, Shading::in_play(true)).unwrap_or_default();
        assert_eq!(face.len(), 4);
        for (corner, colour) in face {
            let towards_the_block = corner.x == 3.0;
            if towards_the_block {
                assert!(colour[0] < face_brightness(IVec3::Y), "{corner} darker");
            } else {
                assert_eq!(colour[0], face_brightness(IVec3::Y), "{corner} open");
            }
        }
    }

    #[test]
    fn water_is_not_shaded() {
        // Issue #566: water, lava and fire keep their look.
        let kinds = shaded_chunk_faces(&Yard, IVec2::ZERO, Shading::in_play(true));
        let water: Vec<&Faces> = kinds
            .iter()
            .filter(|(look, _)| look.id == WATER_ID)
            .map(|(_, faces)| faces)
            .collect();
        assert!(!water.is_empty(), "the water is drawn");
        // Only the surface seen from above has colours: white, so its tint
        // keeps its colour, with the opacity of its depth (issue #670).
        assert!(water.iter().all(|faces| {
            faces
                .colors
                .iter()
                .all(|colour| colour[..3] == [u8::MAX; 3])
        }));
    }

    /// Whether every world mesh of the floor app has corner colours.
    fn floor_meshes_have_colours(app: &mut App) -> Vec<bool> {
        let handles: Vec<Handle<Mesh>> = floor_meshes(app).into_iter().map(|(_, m)| m).collect();
        let meshes = app.world().resource::<Assets<Mesh>>();
        handles
            .iter()
            .filter_map(|handle| meshes.get(handle))
            .map(|mesh| mesh.attribute(Mesh::ATTRIBUTE_COLOR).is_some())
            .collect()
    }

    /// The corner colours of all the floor app's meshes, each with the
    /// place of its corner, in a fixed order, so that two drawings compare
    /// equal whatever order they made their faces in.
    fn floor_colours(app: &mut App) -> Vec<[u32; 7]> {
        let handles: Vec<Handle<Mesh>> = floor_meshes(app).into_iter().map(|(_, m)| m).collect();
        let meshes = app.world().resource::<Assets<Mesh>>();
        let mut all = Vec::new();
        for mesh in handles.iter().filter_map(|handle| meshes.get(handle)) {
            let places = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .and_then(|a| a.as_float3())
                .unwrap_or_default();
            let Some(colours) = mesh_colours(mesh) else {
                continue;
            };
            for (place, colour) in places.iter().zip(colours) {
                let [x, y, z] = place.map(f32::to_bits);
                let [r, g, b, a] = colour.map(f32::to_bits);
                all.push([x, y, z, r, g, b, a]);
            }
        }
        all.sort_unstable();
        all
    }

    #[test]
    fn turning_corner_shading_over_draws_the_world_again_with_it() {
        // Issue #566: the setting applies at once, without leaving the
        // world. Taking a block out of the floor makes corners to shade.
        let mut app =
            floor_app_drawn(FlatWorldPlugin::<Floor>::shown_in(AppState::MainMenu).shaded());
        app.insert_resource(Settings::default());
        app.world_mut()
            .resource_mut::<Floor>()
            .remove(IVec3::new(5, 2, 6));
        for _ in 0..4 {
            app.update();
        }
        let on = floor_colours(&mut app);
        app.world_mut().resource_mut::<Settings>().corner_shading = false;
        for _ in 0..4 {
            app.update();
        }
        let off = floor_colours(&mut app);
        assert!(floor_meshes_have_colours(&mut app).iter().all(|has| *has));
        assert_ne!(on, off, "the corners changed");
        app.world_mut().resource_mut::<Settings>().corner_shading = true;
        for _ in 0..4 {
            app.update();
        }
        assert_eq!(floor_colours(&mut app), on, "and back");
    }

    /// A drawn world of a meadow: grass blocks at level 0 from 0 to 7 in x
    /// and z, with one stone block among them at (3, 0, 3).
    #[derive(Resource)]
    struct Meadow;

    impl DrawnWorld for Meadow {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn width(&self) -> i32 {
            CHUNK_SIDE
        }

        fn highest_level(&self) -> i32 {
            0
        }

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            match (pos.x, pos.y, pos.z) {
                (3, 0, 3) => Some("wanderlands:block:stone"),
                (0..=7, 0, 0..=7) => Some(GRASS_BLOCK_ID),
                _ => None,
            }
        }
    }

    /// One drawn face: its block, the texture coordinates and the colours
    /// of its corners, if it has colours.
    type DrawnFace = (IVec3, [[f32; 2]; 4], Option<[[f32; 4]; 4]>);

    /// The faces of block `id` in the meadow drawn with `shading` whose
    /// outward direction is `normal`.
    fn meadow_faces(shading: Shading, id: &str, normal: IVec3) -> Vec<DrawnFace> {
        let kinds = shaded_chunk_faces(&Meadow, IVec2::ZERO, shading);
        kinds
            .iter()
            .filter(|(look, _)| look.id == id)
            .flat_map(|(_, faces)| {
                (0..faces.blocks.len())
                    .filter(|&quad| faces.normal_at(quad * 4) == normal)
                    .map(|quad| {
                        let uvs = std::array::from_fn(|c| faces.uvs[quad * 4 + c]);
                        let colours = (!faces.colors.is_empty()).then(|| {
                            std::array::from_fn(|c| {
                                faces.colour_at(quad * 4 + c).unwrap_or([1.0; 4])
                            })
                        });
                        (faces.blocks[quad], uvs, colours)
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn in_play_neighbouring_grass_tops_are_turned_and_shaded_differently() {
        // Issue #574: no repeating grid of the grass picture in a meadow.
        let tops = meadow_faces(Shading::in_play(false), GRASS_BLOCK_ID, IVec3::Y);
        assert!(tops.len() > 32, "the meadow is drawn");
        let turns: BTreeSet<Vec<u32>> = tops
            .iter()
            .map(|(_, uvs, _)| uvs.iter().flatten().map(|f| f.to_bits()).collect())
            .collect();
        assert!(turns.len() > 1, "the tops are turned in more than one way");
        let shades: BTreeSet<u32> = tops
            .iter()
            .filter_map(|(_, _, colours)| colours.map(|c| c[0][0].to_bits()))
            .collect();
        assert!(shades.len() > 1, "the tops have more than one shade");
    }

    /// A drawn world of one dirt block at (1, 0, 1) with a poppy on top of
    /// it, and stone beside the poppy at (2, 1, 1). The poppy can be seen
    /// through, as the made world says of plants.
    #[derive(Resource)]
    struct Bloom;

    const POPPY: &str = "wanderlands:block:poppy";

    impl DrawnWorld for Bloom {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn width(&self) -> i32 {
            4
        }

        fn highest_level(&self) -> i32 {
            1
        }

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            match (pos.x, pos.y, pos.z) {
                (1, 0, 1) => Some("wanderlands:block:dirt"),
                (1, 1, 1) => Some(POPPY),
                (2, 1, 1) => Some("wanderlands:block:stone"),
                _ => None,
            }
        }

        fn see_through(&self, pos: IVec3) -> bool {
            self.block_id(pos) == Some(POPPY)
        }
    }

    /// The faces of `id` in the bloom world, drawn with `shading`.
    fn bloom_faces(shading: Shading, id: &str) -> Vec<(Look, Faces)> {
        shaded_chunk_faces(&Bloom, IVec2::ZERO, shading)
            .into_iter()
            .filter(|(look, _)| look.id == id)
            .collect()
    }

    #[test]
    fn a_plant_is_two_crossed_faces_inside_its_square_showing_its_picture() {
        // game-mechanics/BLOCKS.md, Blocks: plants: two upright pictures that
        // cross in the middle of the square; not a cube.
        let looks = bloom_faces(Shading::NONE, POPPY);
        assert_eq!(looks.len(), 1, "one look");
        let (look, faces) = &looks[0];
        assert_eq!(look.texture.as_deref(), Some("wanderlands:block/poppy"));
        assert_eq!(faces.blocks.len(), 2, "two faces");
        for [x, y, z] in &faces.positions {
            assert!(
                (1.0..=2.0).contains(x) && (1.0..=2.0).contains(z),
                "{x} {z}"
            );
            assert!((1.0..=2.0).contains(y), "{y}");
        }
        // Each face runs from one foot corner to the opposite one: across
        // the square, not along a side.
        for quad in faces.positions.chunks(4) {
            let (a, b) = (Vec3::from_array(quad[0]), Vec3::from_array(quad[3]));
            assert!(
                (a.x - b.x).abs() > 0.5 && (a.z - b.z).abs() > 0.5,
                "{quad:?}"
            );
        }
    }

    #[test]
    fn a_plant_does_not_darken_the_corners_of_the_ground_beside_it() {
        // game-mechanics/BLOCKS.md, Blocks: plants: light passes through
        // plants, so they do not darken the corners of the ground. Two dirt
        // blocks side by side; a poppy on one leaves the corners of the
        // other's top as bright as with no poppy at all.
        #[derive(Resource)]
        struct Field(bool);
        impl DrawnWorld for Field {
            fn is_solid(&self, pos: IVec3) -> bool {
                self.block_id(pos).is_some()
            }
            fn width(&self) -> i32 {
                4
            }
            fn highest_level(&self) -> i32 {
                1
            }
            fn block_id(&self, pos: IVec3) -> Option<&str> {
                match (pos.x, pos.y, pos.z) {
                    (1..=2, 0, 1) => Some("wanderlands:block:dirt"),
                    (2, 1, 1) if self.0 => Some(POPPY),
                    _ => None,
                }
            }
            fn see_through(&self, pos: IVec3) -> bool {
                self.block_id(pos) == Some(POPPY)
            }
        }
        let top_colours = |world: &Field| {
            shaded_chunk_faces(world, IVec2::ZERO, Shading::in_play(true))
                .into_iter()
                .filter(|(look, _)| look.id == "wanderlands:block:dirt")
                .flat_map(|(_, faces)| {
                    (0..faces.blocks.len())
                        .filter(|&q| {
                            faces.blocks[q] == IVec3::new(1, 0, 1)
                                && faces.normal_at(q * 4) == IVec3::Y
                        })
                        .flat_map(|q| faces.colors[q * 4..q * 4 + 4].to_vec())
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        };
        let bare = top_colours(&Field(false));
        assert_eq!(bare.len(), 4, "the top of the dirt beside the poppy");
        assert_eq!(top_colours(&Field(true)), bare);
    }

    /// A drawn world of one dirt block at (1, 0, 1) with a torch at
    /// (1, 1, 1) that is set against the block at `.0` from it (zero: stands
    /// on top of it). The torch can be seen through, as the made world says.
    #[derive(Resource)]
    struct Lamp(IVec3);

    impl DrawnWorld for Lamp {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn width(&self) -> i32 {
            4
        }

        fn highest_level(&self) -> i32 {
            1
        }

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            match (pos.x, pos.y, pos.z) {
                (1, 0, 1) => Some("wanderlands:block:dirt"),
                (1, 1, 1) => Some(torch::ID),
                _ => None,
            }
        }

        fn see_through(&self, pos: IVec3) -> bool {
            self.block_id(pos) == Some(torch::ID)
        }

        fn support_side(&self, _pos: IVec3) -> IVec3 {
            self.0
        }
    }

    /// The faces of the torch in the lamp world.
    fn lamp_faces(world: &Lamp) -> Vec<(Look, Faces)> {
        shaded_chunk_faces(world, IVec2::ZERO, Shading::NONE)
            .into_iter()
            .filter(|(look, _)| look.id == torch::ID)
            .collect()
    }

    #[test]
    fn a_torch_on_a_side_is_drawn_nearer_the_block_it_is_set_against() {
        // game-mechanics/BLOCKS.md, Blocks: the side it is set on is a state
        // of the torch; the picture leans that way. The support lies at
        // lower x of the torch here, so the torch is drawn nearer low x, and
        // its picture stays centred inside its square.
        let middle = |world: &Lamp| {
            let looks = lamp_faces(world);
            let positions = &looks[0].1.positions;
            let sum: f32 = positions.iter().map(|[x, _, _]| x).sum();
            sum / positions.len() as f32
        };
        let upright = middle(&Lamp(IVec3::ZERO));
        let leaning = middle(&Lamp(IVec3::NEG_X));
        assert!(leaning < upright - 0.1, "{leaning} against {upright}");
        assert!(leaning > 1.0, "inside its square");
    }

    #[test]
    fn the_faces_beside_a_torch_are_lit_more_brightly_the_nearer_they_are() {
        // game-mechanics/LIGHT.md, Light sources: a torch gives 14 in its
        // own place, and 1 less for each block of distance along the axes.
        // The top of the block under the torch looks into the torch's
        // place; its side towards +x looks into a place 2 blocks from it.
        let faces = shaded_chunk_faces(&Lamp(IVec3::ZERO), IVec2::ZERO, Shading::NONE);
        let dirt = faces
            .iter()
            .find(|(look, _)| look.id == "wanderlands:block:dirt")
            .map(|(_, faces)| faces.joined());
        let light_towards = |normal: IVec3| {
            dirt.as_ref().and_then(|dirt| {
                (0..dirt.positions.len())
                    .find(|corner| dirt.normal_at(*corner) == normal)
                    .map(|corner| dirt.light_of(corner))
            })
        };
        assert_eq!(light_towards(IVec3::Y), Some(by_blocks(14)), "the top");
        assert_eq!(light_towards(IVec3::X), Some(by_blocks(12)), "a side");
        let mesh = dirt.map(|dirt| {
            dirt.mesh()
                .map(|mesh| mesh.contains_attribute(PACKED_LIGHT))
        });
        assert!(
            matches!(mesh, Some(Ok(true))),
            "the mesh carries the light to the lighting step"
        );
    }

    /// A grove: leaves in a checker pattern, so that most of their faces
    /// are drawn, of two tree types by the column, on a floor of stone, with
    /// the look of every face told by the id, the tree type and the
    /// direction.
    #[derive(Resource)]
    struct Grove;

    impl Grove {
        const SIDE: i32 = CHUNK_SIDE;

        /// The tree type of the leaves at `pos`, 1 or 2.
        fn tree(pos: IVec3) -> u32 {
            1 + (pos.x.rem_euclid(2) as u32)
        }
    }

    impl DrawnWorld for Grove {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn width(&self) -> i32 {
            Self::SIDE
        }

        fn highest_level(&self) -> i32 {
            4
        }

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            let inside = (0..Self::SIDE).contains(&pos.x) && (0..Self::SIDE).contains(&pos.z);
            match pos.y {
                0 if inside => Some("wanderlands:block:stone"),
                1..=4 if inside && (pos.x + pos.y + pos.z) % 2 == 0 => Some(leaves::ID),
                _ => None,
            }
        }

        fn see_through(&self, pos: IVec3) -> bool {
            self.block_id(pos) == Some(leaves::ID)
        }

        fn face_look(&self, pos: IVec3, normal: IVec3) -> (Option<String>, Option<IVec3>) {
            let texture = match self.block_id(pos) {
                Some(id) if id == leaves::ID => format!("leaves {} {normal}", Self::tree(pos)),
                Some(id) => format!("{id} {normal}"),
                None => return (None, None),
            };
            (Some(texture), None)
        }

        fn looks_follow_ids(&self) -> bool {
            true
        }

        fn look_follows_states(&self, id: &str) -> bool {
            id == leaves::ID
        }

        fn look_state(&self, pos: IVec3) -> u32 {
            if self.block_id(pos) == Some(leaves::ID) {
                Self::tree(pos)
            } else {
                0
            }
        }
    }

    #[test]
    fn every_face_shows_the_look_of_its_own_block() {
        // Issue #722: the looks asked once stand for every block of the
        // same kind and states, and for no other.
        let faces = chunk_faces(&Grove, IVec2::ZERO);
        let mut checked = 0;
        for (look, kind) in &faces {
            for (quad, block) in kind.blocks.iter().enumerate() {
                let normal = kind.normal_at(quad * 4);
                let (texture, _) = Grove.face_look(*block, normal);
                assert_eq!(
                    look.texture, texture,
                    "the face of {block} towards {normal}"
                );
                checked += 1;
            }
        }
        assert!(checked > 0, "faces were drawn");
    }

    /// A face in the open lit by blocks with the light level `level`, as the
    /// mesh keeps it.
    fn by_blocks(level: u8) -> [u16; 2] {
        pack_light(Lit {
            blocks: level,
            lost: 0,
        })
    }

    // game-mechanics/LIGHT.md, Light sources: a face lit by block light of
    // level n shows n over 15 of the brightest block light, so the levels
    // are even steps from dark, and the brightest (level 15) shows at 9
    // tenths of full daylight, to within a ten-thousandth.
    #[test]
    fn block_light_shows_in_even_steps_up_to_nine_tenths_of_full_daylight() {
        let shown: Vec<u16> = (0..=15u8).map(|level| by_blocks(level)[0]).collect();
        let step = shown[1];
        for (level, packed) in shown.iter().enumerate() {
            assert_eq!(
                u32::from(*packed),
                level as u32 * u32::from(step),
                "level {level} is not {level} even steps"
            );
        }
        let brightest = unpack_light(by_blocks(15));
        assert!(
            (brightest - 0.9).abs() <= 1e-4,
            "the brightest block light shows {brightest} of full daylight"
        );
    }

    // Issue #707: a direction kept packed reads back as the very same
    // direction, and so does the direction the shaders read from it, a
    // 127th of each byte; a colour reads back to the nearest 255th, the
    // step in which a screen shows it.
    #[test]
    fn packed_directions_and_colours_read_back_as_they_were() {
        for x in -1..=1 {
            for y in -1..=1 {
                for z in -1..=1 {
                    let normal = IVec3::new(x, y, z);
                    let packed = pack_normal(normal);
                    assert_eq!(unpack_normal(packed), normal);
                    let read =
                        Vec3::new(packed[0].into(), packed[1].into(), packed[2].into()) / 127.0;
                    assert_eq!(read, normal.as_vec3(), "as the shaders read it");
                }
            }
        }
        for step in 0..=1000 {
            let part = step as f32 / 1000.0;
            let colour = [part, 1.0 - part, part * part, 1.0];
            let read = unpack_colour(pack_colour(colour));
            for (got, wanted) in read.into_iter().zip(colour) {
                assert!(
                    (got - wanted).abs() <= 0.5 / 255.0 + 1e-6,
                    "{wanted}: {got}"
                );
            }
        }
    }
    /// The smallest view distance the player can choose, in chunks, and the
    /// side of its square (`game-mechanics/WORLD.md`, Simulation distance:
    /// 9 chunks, 3 by 3), and the width of a chunk in blocks (Chunks).
    const SMALLEST_VIEW: u32 = 9;
    const SMALLEST_VIEW_SIDE: i32 = 3;
    const CHUNK_BLOCKS: f32 = 16.0;

    /// An app in play in a world made from a seed, at the smallest view
    /// distance (the smallest sample that shows the world around the
    /// player), with the camera of play at the eyes of the player where
    /// the world starts them, after the world is drawn; and the chunk the
    /// player stands in.
    fn entered_world() -> (App, IVec2) {
        use crate::world::simulation::DistanceSettings;
        use crate::world::streaming::{MadeWorld, chunk_of_feet, chunks_around};
        use crate::worldgen::WorldSeed;

        let mut settings = Settings::default();
        settings.set_view_distance(SMALLEST_VIEW);
        let mut world = MadeWorld::new(WorldSeed::chosen(31));
        let feet = world.start_feet();
        let centre = chunk_of_feet(feet);
        let made = chunks_around(centre, DistanceSettings::of(&settings));
        world.follow(&made.into_iter().collect());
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
        .insert_resource(settings)
        .insert_resource(world)
        .add_plugins(FlatWorldPlugin::<MadeWorld>::default());
        app.world_mut().spawn((
            Camera3d::default(),
            super::super::view_fog::edge_fog(Color::WHITE),
            Transform::from_translation(feet + Vec3::Y * 1.62),
        ));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        // Up to a bound far above what it takes; no clock is looked at.
        for _ in 0..100_000 {
            app.update();
            let drawn = app.world().resource::<DrawnChunks<MadeWorld>>();
            if !drawn.chunks.is_empty() && !drawn.waiting && drawn.under_way.is_empty() {
                break;
            }
        }
        (app, centre)
    }

    #[test]
    fn entering_a_world_draws_the_chunks_within_the_view_distance_around_the_player() {
        // game-mechanics/WORLD.md, Simulation distance: the view distance
        // is how far from the player the world is shown; at the smallest
        // one, the square of 3 by 3 chunks around the player's chunk.
        use crate::world::streaming::MadeWorld;

        let (app, centre) = entered_world();
        let drawn = app.world().resource::<DrawnChunks<MadeWorld>>();
        let meshes = app.world().resource::<Assets<Mesh>>();
        let half = SMALLEST_VIEW_SIDE / 2;
        for dz in -half..=half {
            for dx in -half..=half {
                let chunk = centre + IVec2::new(dx, dz);
                let corners: usize = drawn
                    .chunks
                    .get(&chunk)
                    .into_iter()
                    .flat_map(|drawn| drawn.meshes.values())
                    .filter_map(|(entity, _)| app.world().get::<Mesh3d>(*entity))
                    .filter_map(|mesh| meshes.get(&mesh.0))
                    .map(Mesh::count_vertices)
                    .sum();
                assert!(corners > 0, "chunk {chunk} shows no faces");
            }
        }
    }

    #[test]
    fn the_camera_of_play_sees_the_drawn_world_as_far_as_it_is_shown() {
        // game-mechanics/WORLD.md, Distance fog: the land fades into the
        // sky before the edge of the shown world, the nearest place where
        // no chunk is shown. From the middle chunk of 3 by 3 shown chunks
        // that edge lies one to two chunks away, so the land in between is
        // seen.
        use crate::world::streaming::MadeWorld;

        let (mut app, _) = entered_world();
        let mut shown = app
            .world_mut()
            .query_filtered::<&Visibility, (With<WorldMesh<MadeWorld>>, With<Mesh3d>)>();
        let seen = shown
            .iter(app.world())
            .filter(|visibility| **visibility != Visibility::Hidden)
            .count();
        assert!(seen > 0, "no mesh of the world is shown");
        let mut fogs = app.world_mut().query_filtered::<&DistanceFog, (
            With<Camera3d>,
            With<super::super::view_fog::EdgeFog>,
        )>();
        let ends: Vec<f32> = fogs
            .iter(app.world())
            .filter_map(|fog| match fog.falloff {
                FogFalloff::Linear { end, .. } => Some(end),
                _ => None,
            })
            .collect();
        assert_eq!(ends.len(), 1, "one camera of play with its fog");
        assert!(
            (CHUNK_BLOCKS..=2.0 * CHUNK_BLOCKS).contains(&ends[0]),
            "the fog is whole {} blocks away",
            ends[0]
        );
    }
}

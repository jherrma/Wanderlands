//! The block highlight: the block the player points at gets a light outline
//! along its edges, a thin dark line just outside it and a faint light wash on
//! its faces, drawn only on the faces of the block that the player can see
//! (`specification/CONTROLS.md`, Block highlight and crosshair;
//! `specification/INTERFACE.md`, Crosshair and block highlight; issues #44 and
//! #881). A creature the player points at gets the same close around the parts it
//! is drawn with (`specification/MOBS.md`, Pointing at a creature; issues #46 and
//! #1417; `creature_outline.rs`). A block
//! that does not fill its square gets the highlight of its own shape
//! ([`Shape`]; issues #857 and #937): a door's thin panel over its two blocks,
//! a torch's stick, a plant's blades (`shape_outline.rs`). Nothing is drawn
//! when nothing is pointed at.
//!
//! What is pointed at comes from the shared pointing result, [`PointedAt`] in
//! `src/player/pointing.rs`. The reach for blocks and the reach for hitting
//! are the ones used there (`game-mechanics/PLAYER.md`, Reach); this module
//! has no reach of its own.
//!
//! The lines are flat strips that face the player, made anew for every frame
//! from where the camera is ([`View`]), so that they have the same width on
//! screen at every distance and every angle.

use std::cell::RefCell;
use std::marker::PhantomData;
use std::sync::Arc;

use bevy::asset::{AssetEventSystems, RenderAssetUsages};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::ecs::system::SystemParam;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::math::ops;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::transform::TransformSystems;
use bevy::window::PrimaryWindow;

use crate::app_state::AppState;
use crate::blocks::blades::{Blades, PlantPictures};
use crate::blocks::crossed_faces::plant_faces;
use crate::blocks::kinds::torch::{self, Mount};
use crate::blocks::shape::Shape;
use crate::creatures::Creature;
use crate::faces::FACES;
use crate::player::ground::Ground;
use crate::player::local::LocalPlayer;
use crate::player::pointing::{Pointed, PointedAt};

use super::creature_outline::{Piece, creature_outline, pieces};
use super::shape_outline::{blades_outline, boxes_faces};

/// The width of the light outline on screen, in interface units
/// (`game-mechanics/INTERFACE.md`, Interface: HUD).
const LINE_WIDTH: f32 = 2.0;
/// The width of the dark line on screen, and the colours and opacities of the
/// two lines and of the wash. Placeholders, after the approved mockups: the game spec gives no numbers.
const DARK_WIDTH: f32 = 1.0;
const LIGHT: LinearRgba = LinearRgba::new(WHITE, WHITE, WHITE, 0.9);
const DARK: LinearRgba = LinearRgba::new(0.0, 0.0, 0.0, 0.73);
const WASH: LinearRgba = LinearRgba::new(WHITE, WHITE, WHITE, 0.03);
/// How bright the white of the highlight is: far more than 1, as the engine
/// darkens the bright parts of the world, and white would come out grey.
const WHITE: f32 = 8.0;
/// How far the highlight sits outside the block's faces, in blocks, so the
/// faces do not cover it. Template value: the spec gives no number; this is far
/// below anything a player sees.
const BORDER_GAP: f32 = 0.002;
/// How much nearer to the eye the lines are drawn than they lie, as a share of
/// their distance. They stay where they are on screen, but the ground beside
/// the block does not cover the part of a line that is outside the block.
const LINES_NEARER: f32 = 0.01;
/// How much nearer to the eye the wash is drawn than the faces lie, as a share
/// of their distance, so the block does not cover it.
const WASH_NEARER: f32 = 0.005;
/// How alike the directions of two faces are, as the cosine between them, for
/// the faces to lie flat side by side.
const FLAT: f32 = 0.999;
/// The nearest a line is drawn in front of the eye, in blocks.
pub(super) const NEAREST: f32 = 0.02;

/// Draws the highlight in the world `G`, whose blocks hide the faces they
/// cover. The start adds it for the world it shows.
pub struct BlockHighlightPlugin<G>(PhantomData<fn() -> G>);

impl<G> Default for BlockHighlightPlugin<G> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<G: Ground> Plugin for BlockHighlightPlugin<G> {
    fn build(&self, app: &mut App) {
        // After `Update`, where the camera is placed and the pointing result
        // is updated for this frame.
        app.add_systems(
            PostUpdate,
            draw_highlight::<G>
                .before(AssetEventSystems)
                // The parts of a creature are where they are drawn.
                .after(TransformSystems::Propagate)
                .run_if(in_state(AppState::InGame)),
        );
    }
}

/// The mesh of the highlight.
#[derive(Component)]
struct Highlight;

/// Where the player looks from and how large one interface unit is there.
#[derive(Debug, Clone, Copy)]
pub(super) struct View {
    pub(super) eye: Vec3,
    pub(super) forward: Vec3,
    /// How long one interface unit is at a depth of 1 block, in blocks.
    pub(super) unit: f32,
}

/// The pieces of meshes.
type KnownPieces = HashMap<AssetId<Mesh>, Arc<Vec<Piece>>>;

/// The creatures as they are drawn: the parts that hang on them.
#[derive(SystemParam)]
struct DrawnCreatures<'w, 's> {
    creatures: Query<'w, 's, (), With<Creature>>,
    children: Query<'w, 's, &'static Children>,
    parts: Query<'w, 's, (&'static Mesh3d, &'static GlobalTransform)>,
    /// The pieces of the meshes seen so far, which creatures of a kind share and
    /// which do not change.
    known: Local<'s, RefCell<KnownPieces>>,
}

impl DrawnCreatures<'_, '_> {
    /// The highlight of `creature`, seen as `view` says, close around the parts it
    /// is drawn with.
    fn outline(
        &self,
        creature: Entity,
        meshes: &Assets<Mesh>,
        view: View,
    ) -> (Vec<Face>, Vec<Edge>) {
        if !self.creatures.contains(creature) {
            return default();
        }
        let mut known = self.known.borrow_mut();
        let parts: Vec<_> = (self.children.iter_descendants(creature))
            .filter_map(|part| self.parts.get(part).ok())
            .filter_map(|(mesh, place)| {
                let found = match known.get(&mesh.id()) {
                    Some(found) => found.clone(),
                    None => {
                        let found = Arc::new(pieces(meshes.get(&mesh.0)?));
                        known.insert(mesh.id(), found.clone());
                        found
                    }
                };
                Some((place.affine(), found))
            })
            .collect();
        let all = (parts.iter()).flat_map(|(place, pieces)| pieces.iter().map(|it| (*place, it)));
        creature_outline(all, view)
    }
}

/// One face of the highlight: its corners, one after the other around it.
pub(super) type Face = [Vec3; 4];

#[allow(
    clippy::too_many_arguments,
    reason = "a system: each argument is one thing it reads"
)]
fn draw_highlight<G: Ground>(
    mut commands: Commands,
    shown: Res<G>,
    players: Query<(&Transform, &Projection, &PointedAt), With<LocalPlayer>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    ui_scale: Option<Res<UiScale>>,
    creatures: DrawnCreatures,
    pictures: PlantPictures,
    highlights: Query<(Entity, &Mesh3d), With<Highlight>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else {
        return;
    };
    let mut strips = Strips::default();
    if let (Some((place, Projection::Perspective(lens), pointed)), Ok(window)) =
        (players.iter().next(), windows.single())
    {
        let height = window.height() / ui_scale.map_or(1.0, |scale| scale.0);
        let view = View {
            eye: place.translation,
            forward: *place.forward(),
            unit: 2.0 * ops::tan(lens.fov / 2.0) / height.max(1.0),
        };
        let (faces, edges) = highlight_outline(
            &pointed.0,
            view.eye,
            |pos| shown.is_solid(pos),
            |pos| shown.shape(pos),
            |name| pictures.blades(name),
            |creature| creatures.outline(*creature, &meshes, view),
        );
        strips = highlight_strips(&faces, &edges, view);
    }
    match (highlights.iter().next(), strips.positions.is_empty()) {
        (None, true) => {}
        (Some((entity, _)), true) => commands.entity(entity).despawn(),
        (Some((_, mesh)), false) => {
            if let Some(mut mesh) = meshes.get_mut(&mesh.0) {
                *mesh = strips.mesh();
            }
        }
        (None, false) => {
            commands.spawn((
                Highlight,
                DespawnOnExit(AppState::InGame),
                Mesh3d(meshes.add(strips.mesh())),
                MeshMaterial3d(materials.add(StandardMaterial {
                    unlit: true,
                    fog_enabled: false,
                    alpha_mode: AlphaMode::Blend,
                    cull_mode: None,
                    ..default()
                })),
                // It is always where the player looks.
                NoFrustumCulling,
                NotShadowCaster,
                NotShadowReceiver,
            ));
        }
    }
}

/// The flat four-cornered pieces the highlight is drawn with.
#[derive(Default)]
struct Strips {
    positions: Vec<Vec3>,
    colours: Vec<[f32; 4]>,
}

impl Strips {
    fn add(&mut self, corners: Face, colour: LinearRgba) {
        self.positions.extend(corners);
        self.colours.extend([colour.to_f32_array(); 4]);
    }

    fn mesh(self) -> Mesh {
        let indices = (0..self.positions.len() as u32)
            .step_by(4)
            .flat_map(|first| [0, 1, 2, 0, 2, 3].map(|corner| first + corner))
            .collect();
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_NORMAL,
            vec![[0.0, 1.0, 0.0]; self.positions.len()],
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colours)
        .with_inserted_indices(Indices::U32(indices))
    }
}

/// What is drawn for the seen `faces` of what is pointed at and their `edges`:
/// the wash on each face, the dark line outside the edges around them all and,
/// over it, the light line along each edge.
fn highlight_strips(faces: &[Face], edges: &[Edge], view: View) -> Strips {
    let mut strips = Strips::default();
    for face in faces {
        strips.add(face.map(|corner| corner.lerp(view.eye, WASH_NEARER)), WASH);
    }
    // Longer by half the light line's width at both ends, so that the corners
    // are full.
    let half = LINE_WIDTH / 2.0;
    for edge in edges.iter().filter(|edge| edge.inside.is_some()) {
        let sides = [half, half + DARK_WIDTH];
        if let Some(strip) = strip(edge, view, sides, half) {
            strips.add(strip, DARK);
        }
    }
    for edge in edges {
        if let Some(strip) = strip(edge, view, [-half, half], half) {
            strips.add(strip, LIGHT);
        }
    }
    strips
}

/// An edge of the seen faces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Edge {
    pub(super) start: Vec3,
    pub(super) end: Vec3,
    /// The middle of the one face the edge belongs to; `None` for an edge
    /// between two seen faces, which has no outer side.
    pub(super) inside: Option<Vec3>,
}

/// The edges of `faces`, each once. Where two faces lie flat side by side,
/// there is no edge between them.
pub(super) fn edges(faces: &[Face]) -> Vec<Edge> {
    let mut edges: Vec<(Edge, Vec3)> = Vec::new();
    for face in faces {
        let middle = face.iter().sum::<Vec3>() / 4.0;
        let normal = (face[1] - face[0])
            .cross(face[3] - face[0])
            .normalize_or_zero();
        for corner in 0..4 {
            let (start, end) = (face[corner], face[(corner + 1) % 4]);
            let known = edges.iter().position(|(edge, _)| {
                (edge.start, edge.end) == (start, end) || (edge.start, edge.end) == (end, start)
            });
            match known {
                Some(at) if edges[at].1.dot(normal).abs() > FLAT => {
                    edges.remove(at);
                }
                Some(at) => edges[at].0.inside = None,
                None => {
                    let inside = Some(middle);
                    edges.push((Edge { start, end, inside }, normal));
                }
            }
        }
    }
    edges.into_iter().map(|(edge, _)| edge).collect()
}

/// The strip along `edge` between the two distances `sides` from it on screen,
/// in interface units, counted outwards where the edge has an outer side, and
/// longer than the edge by `longer` at both ends. `None` for an edge behind the
/// eye or seen from its end.
fn strip(edge: &Edge, view: View, sides: [f32; 2], longer: f32) -> Option<Face> {
    let depth = |point: Vec3| (point - view.eye).dot(view.forward);
    let (mut start, mut end) = (edge.start, edge.end);
    // Cut off what lies behind the eye.
    if depth(start) < depth(end) {
        (start, end) = (end, start);
    }
    if depth(start) <= NEAREST {
        return None;
    }
    if depth(end) < NEAREST {
        let kept = (depth(start) - NEAREST) / (depth(start) - depth(end));
        end = start.lerp(end, kept);
    }
    // The edge and the eye span a plane; its normal, laid flat on the screen,
    // points straight across the line the edge is on screen.
    let across = (end - start).cross(start - view.eye);
    let mut across = across
        .reject_from_normalized(view.forward)
        .try_normalize()?;
    let along = across.cross(view.forward);
    if let Some(inside) = edge.inside {
        // On screen: how far the face's middle is to the side of the line.
        let on_screen = |point: Vec3| (point - view.eye) / depth(point).max(NEAREST);
        if (on_screen(inside) - on_screen(start)).dot(across) > 0.0 {
            across = -across;
        }
    }
    let on_screen_way = (end - view.eye) / depth(end) - (start - view.eye) / depth(start);
    let along = if on_screen_way.dot(along) < 0.0 {
        -along
    } else {
        along
    };
    let corner = |point: Vec3, side: f32, further: f32| {
        let moved = point + (across * side + along * further) * view.unit * depth(point);
        view.eye + (moved - view.eye) * (1.0 - LINES_NEARER)
    };
    let corners = [
        corner(start, sides[0], -longer),
        corner(end, sides[0], longer),
        corner(end, sides[1], longer),
        corner(start, sides[1], -longer),
    ];
    corners
        .iter()
        .all(|corner| corner.is_finite())
        .then_some(corners)
}

/// What to highlight for what the player points at, seen from `eye`: the faces
/// of the block's own shape or of the creature, and the edges around
/// them; none when nothing is pointed at. `shape` gives the shape of a block;
/// `blades` gives what the picture with a logical name shows of a plant;
/// `creature` gives the faces and edges of a creature, none for a creature that
/// is no longer there.
fn highlight_outline<T>(
    pointed: &Pointed<T>,
    eye: Vec3,
    solid: impl Fn(IVec3) -> bool,
    shape: impl Fn(IVec3) -> Shape,
    blades: impl FnOnce(&str) -> Arc<Blades>,
    creature: impl FnOnce(&T) -> (Vec<Face>, Vec<Edge>),
) -> (Vec<Face>, Vec<Edge>) {
    let faces = match pointed {
        Pointed::Block(block) => match shape(*block) {
            Shape::Full => block_faces(*block, eye, solid),
            Shape::Boxes(boxes) => {
                let square = block.as_vec3();
                let boxes: Vec<_> = boxes
                    .into_iter()
                    .map(|(low, high)| (square + low, square + high))
                    .collect();
                boxes_faces(&boxes, eye, |pos| solid(pos) && shape(pos) == Shape::Full)
            }
            Shape::Stick(mount) => torch_faces(*block, mount, eye),
            Shape::Crossed(picture) => {
                return blades_outline(plant_faces(*block), &blades(&picture), eye);
            }
        },
        Pointed::Creature(pointed) => return creature(pointed),
        Pointed::Nothing => Vec::new(),
    };
    let edges = edges(&faces);
    (faces, edges)
}

/// The faces of `block` that a player whose eyes are at `eye` can see, each
/// just outside the block.
fn block_faces(block: IVec3, eye: Vec3, solid: impl Fn(IVec3) -> bool) -> Vec<Face> {
    let min = block.as_vec3();
    box_faces(min, min + Vec3::ONE, eye, |face| !solid(block + face))
}

/// The faces of the torch at `block`, set as `mount` says, that a player whose
/// eyes are at `eye` can see: those of the torch's thin, perhaps leaning,
/// shape, each just outside it (`specification/CONTROLS.md`;
/// `game-mechanics/BLOCKS.md`, Blocks: shapes). The torch is too thin for a
/// block beside it to cover a face.
fn torch_faces(block: IVec3, mount: Mount, eye: Vec3) -> Vec<Face> {
    shape_faces(
        |unit| torch::shape_corner(block, mount, unit),
        eye,
        |_| true,
    )
}

/// The faces of the box from `min` to `max` that the player at `eye` can see,
/// each just outside the box. `uncovered` says nothing covers a face.
fn box_faces(min: Vec3, max: Vec3, eye: Vec3, uncovered: impl Fn(IVec3) -> bool) -> Vec<Face> {
    let size = max - min;
    shape_faces(|unit| min + unit.as_vec3() * size, eye, uncovered)
}

/// The faces of a shape with the six sides of a block that the player at `eye`
/// can see: the eye is on the outer side of the face, and `uncovered` says
/// nothing covers it. `corner` gives where the shape has each corner of a
/// block. Each face is moved just outside the shape.
fn shape_faces(
    corner: impl Fn(IVec3) -> Vec3,
    eye: Vec3,
    uncovered: impl Fn(IVec3) -> bool,
) -> Vec<Face> {
    let centre = (corner(IVec3::ZERO) + corner(IVec3::ONE)) / 2.0;
    let outside = |point: Vec3| point + (point - centre).signum() * BORDER_GAP;
    let mut faces = Vec::new();
    for face in FACES {
        let corners = face_corners(face).map(&corner);
        // The face's outward direction, from the two edges that leave its
        // first corner.
        let origin = corners[0];
        let mut normal = (corners[1] - origin).cross(corners[3] - origin);
        if normal.dot(origin - centre) < 0.0 {
            normal = -normal;
        }
        if (eye - origin).dot(normal) > 0.0 && uncovered(face) {
            faces.push(corners.map(outside));
        }
    }
    faces
}

/// The corners of one face of the block at the origin, one after the other
/// around it.
pub(super) fn face_corners(face: IVec3) -> [IVec3; 4] {
    // The face's own axis, fixed at 0 or 1, and the two axes it spans.
    let axis = face.abs();
    let level = if face.max_element() > 0 {
        axis
    } else {
        IVec3::ZERO
    };
    let (u, v) = if axis == IVec3::X {
        (IVec3::Y, IVec3::Z)
    } else if axis == IVec3::Y {
        (IVec3::X, IVec3::Z)
    } else {
        (IVec3::X, IVec3::Y)
    };
    [level, level + u, level + u + v, level + v]
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::assets::lookup::AssetLookup;
    use crate::blocks::kinds::crops;
    use crate::blocks::kinds::plants::Plant;
    use crate::blocks::kinds::sapling::{SAPLING_ID, Sapling};
    use crate::blocks::kinds::snow;
    use crate::blocks::state::{BlockStates, tree_states};
    use crate::blocks::tree_type::TreeType;
    use crate::player::movement::Body;
    use crate::world::streaming::MadeWorld;
    use crate::worldgen::WorldSeed;

    /// Ground: every block at level 0 or below.
    fn ground(pos: IVec3) -> bool {
        pos.y <= 0
    }

    /// One block on its own at the origin.
    fn lone_block(pos: IVec3) -> bool {
        pos == IVec3::ZERO
    }

    /// The edges of `faces`, as pairs of points.
    fn outline_of(faces: &[Face]) -> Vec<(Vec3, Vec3)> {
        edges(faces)
            .into_iter()
            .map(|edge| (edge.start, edge.end))
            .collect()
    }

    /// The edges of the seen faces of a block alone, by block corners.
    fn border_edges(block: IVec3, eye: Vec3) -> Vec<(IVec3, IVec3)> {
        outline_of(&block_faces(block, eye, |pos| pos == block))
            .into_iter()
            .map(|(a, b)| (a.round().as_ivec3(), b.round().as_ivec3()))
            .collect()
    }

    /// The four edges of one face of `block`, as unordered corner pairs.
    fn face_edges(block: IVec3, face: IVec3) -> Vec<(IVec3, IVec3)> {
        let mut edges = Vec::new();
        for a in 0..2 {
            for b in 0..2 {
                for c in 0..2 {
                    let corner = IVec3::new(a, b, c);
                    for step in [IVec3::X, IVec3::Y, IVec3::Z] {
                        let other = corner + step;
                        if other.max_element() > 1 {
                            continue;
                        }
                        let on_face = |p: IVec3| {
                            let along = p.dot(face.abs());
                            if face.max_element() > 0 {
                                along == 1
                            } else {
                                along == 0
                            }
                        };
                        if on_face(corner) && on_face(other) {
                            edges.push(sorted(block + corner, block + other));
                        }
                    }
                }
            }
        }
        edges
    }

    fn sorted(a: IVec3, b: IVec3) -> (IVec3, IVec3) {
        if a.to_array() <= b.to_array() {
            (a, b)
        } else {
            (b, a)
        }
    }

    fn edge_set(edges: Vec<(IVec3, IVec3)>) -> Vec<(IVec3, IVec3)> {
        let mut edges: Vec<_> = edges.into_iter().map(|(a, b)| sorted(a, b)).collect();
        edges.sort_by_key(|(a, b)| (a.to_array(), b.to_array()));
        edges
    }

    /// No creature is there.
    fn no_creature(_: &u32) -> (Vec<Face>, Vec<Edge>) {
        default()
    }

    /// A world of full blocks.
    fn full(_: IVec3) -> Shape {
        Shape::Full
    }

    /// The highlight of what is pointed at in a world without pictures.
    fn outlined(
        pointed: &Pointed<u32>,
        eye: Vec3,
        solid: impl Fn(IVec3) -> bool,
        shape: impl Fn(IVec3) -> Shape,
        creature: impl FnOnce(&u32) -> (Vec<Face>, Vec<Edge>),
    ) -> (Vec<Face>, Vec<(Vec3, Vec3)>) {
        let whole = |_: &str| Arc::new(Blades::whole());
        let (faces, edges) = highlight_outline(pointed, eye, solid, shape, whole, creature);
        let lines = edges.iter().map(|edge| (edge.start, edge.end)).collect();
        (faces, lines)
    }

    /// How high above the bottom of its square the highlight of the block `id`
    /// in the states `states` reaches in the made world.
    fn highlighted_height(world: &mut MadeWorld, id: &str, states: &BlockStates) -> f32 {
        let pos = world.start_feet().floor().as_ivec3() + IVec3::Y * 6;
        assert!(world.set_block_with_states(pos, id, states).is_ok(), "{id}");
        let mut app = App::new();
        app.insert_resource(std::mem::replace(
            world,
            MadeWorld::new(WorldSeed::chosen(31)),
        ))
        .init_resource::<AssetLookup>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>();
        let feet = pos.as_vec3() + Vec3::new(0.5, 0.0, 2.5);
        let eye = feet + Vec3::Y * 0.5;
        app.world_mut().spawn((
            LocalPlayer,
            Body::at(feet, 0.0),
            Transform::from_translation(eye),
            Projection::Perspective(PerspectiveProjection::default()),
            PointedAt(Pointed::Block(pos)),
        ));
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        let drawn = app.world_mut().run_system_once(draw_highlight::<MadeWorld>);
        assert!(drawn.is_ok(), "{id}");
        let positions: Vec<[f32; 3]> = app
            .world()
            .resource::<Assets<Mesh>>()
            .iter()
            .filter_map(|(_, mesh)| mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3())
            .flatten()
            .copied()
            .collect();
        if let Some(back) = app.world_mut().remove_resource::<MadeWorld>() {
            *world = back;
        }
        positions
            .iter()
            .map(|at| at[1] - pos.y as f32)
            .fold(f32::MIN, f32::max)
    }

    #[test]
    fn every_block_smaller_than_its_square_is_outlined_as_high_as_it_is() {
        // specification/CONTROLS.md, Block highlight and crosshair: torches,
        // grass, flowers, saplings, crops and every other block that does not
        // fill its square. A plant is as high as the picture it shows; snow
        // as its layers (game-mechanics/BLOCKS.md, Blocks: snow).
        let lookup = AssetLookup::default();
        let picture_height = |name: &str| {
            let picture = lookup.texture(name);
            let (wide, high) = (picture.width(), picture.height());
            let clear = (0..high)
                .take_while(|row| {
                    (0..wide).all(|column| {
                        picture
                            .get_color_at(column, *row)
                            .is_ok_and(|colour| colour.alpha() < 0.5)
                    })
                })
                .count();
            1.0 - clear as f32 / high as f32
        };
        let mut kinds: Vec<(&str, BlockStates, f32)> = Vec::new();
        for plant in Plant::ALL {
            if let Plant::Crop(crop) = plant {
                kinds.extend((0..=crops::GROWN_STAGE).map(|stage| {
                    let height = picture_height(crop.texture(stage));
                    (plant.id(), crops::stage_states(stage), height)
                }));
            } else {
                let height = picture_height(plant.texture());
                kinds.push((plant.id(), BlockStates::new(), height));
            }
        }
        for tree in TreeType::ALL {
            let height = picture_height(Sapling { tree }.texture());
            kinds.push((SAPLING_ID, tree_states(tree.state_value()), height));
        }
        for layers in 1..=snow::MOST_LAYERS {
            let height = f32::from(layers) / 8.0;
            kinds.push((snow::SNOW_ID, snow::layer_states(layers), height));
        }
        kinds.push((torch::ID, BlockStates::new(), 7.0 / 8.0));
        kinds.push(("wanderlands:block:stone", BlockStates::new(), 1.0));
        let mut world = MadeWorld::new_world(WorldSeed::chosen(31));
        for (id, states, height) in kinds {
            let got = highlighted_height(&mut world, id, &states);
            // The lines lie around the shape and are drawn a little nearer to
            // the eye: less than a pixel of a block's picture.
            assert!(
                (got - height).abs() < 1.0 / 32.0,
                "{id} {states:?} is {height} high, its highlight {got}"
            );
        }
    }

    #[test]
    fn a_pointed_door_is_outlined_around_its_thin_panel_closed_and_open() {
        // game-mechanics/BLOCKS.md, Blocks: shapes: the block highlight of a
        // wooden door is the border of its panel, where the panel stands
        // closed or open, not of its whole square; the panel is 1/8 block
        // thick and as high as the door's two blocks.
        use crate::blocks::kinds::door::{Door, Half, Hinge};
        use crate::blocks::kinds::stairs::Facing;
        let (lower, upper) = (IVec3::new(0, 1, 0), IVec3::new(0, 2, 0));
        let eye = Vec3::new(2.5, 2.62, 3.5);
        for open in [false, true] {
            let door = Door {
                facing: Facing::South,
                half: Half::Lower,
                open,
                hinge: Hinge::Left,
            };
            let (low, high) = door.panel();
            let (_, lines) = outlined(
                &Pointed::<u32>::Block(lower),
                eye,
                |pos| ground(pos) || pos == lower || pos == upper,
                |pos| {
                    let half = if pos == lower {
                        Half::Lower
                    } else {
                        Half::Upper
                    };
                    if pos != lower && pos != upper {
                        return Shape::Full;
                    }
                    let (low, high) = Door { half, ..door }.panel_in_world(pos, true);
                    let square = pos.as_vec3();
                    Shape::Boxes(vec![(low - square, high - square)])
                },
                no_creature,
            );
            assert!(!lines.is_empty(), "the door is outlined, open: {open}");
            let slack = BORDER_GAP + 1.0e-4;
            let mut top = f32::MIN;
            for (start, end) in lines {
                for point in [start, end] {
                    assert!(
                        point.x >= low.x - slack
                            && point.x <= high.x + slack
                            && point.z >= low.z - slack
                            && point.z <= high.z + slack,
                        "the border hugs the panel across, open: {open}, got {point}"
                    );
                    top = top.max(point.y);
                }
            }
            assert!(
                (top - 3.0).abs() <= slack,
                "the border reaches the top of the upper block, open: {open}, got {top}"
            );
        }
    }

    #[test]
    fn a_pointed_torch_is_outlined_around_its_own_thin_shape_not_its_square() {
        // specification/CONTROLS.md: a torch gets the border around its own
        // thin shape; game-mechanics/BLOCKS.md, Blocks: shapes (proposed
        // values): a stick 1/8 wide and deep, 7/8 high, upright in the
        // middle of its square when set on top of a block.
        let torch = IVec3::new(0, 1, 0);
        let eye = Vec3::new(2.5, 2.62, 1.5);
        let (_, lines) = outlined(
            &Pointed::<u32>::Block(torch),
            eye,
            |pos| ground(pos) || pos == torch,
            |pos| {
                if pos == torch {
                    Shape::Stick(Mount::Top)
                } else {
                    Shape::Full
                }
            },
            no_creature,
        );
        assert!(!lines.is_empty(), "the torch is outlined");
        let slack = BORDER_GAP + 1.0e-4;
        for (start, end) in lines {
            for point in [start, end] {
                assert!(
                    (point.x - 0.5).abs() <= 1.0 / 16.0 + slack
                        && (point.z - 0.5).abs() <= 1.0 / 16.0 + slack,
                    "the border hugs the stick across, got {point}"
                );
                assert!(
                    point.y >= 1.0 - slack && point.y <= 1.0 + 7.0 / 8.0 + slack,
                    "the border spans the torch's height, got {point}"
                );
            }
        }
    }

    #[test]
    fn nothing_is_drawn_when_nothing_is_pointed_at() {
        let eye = Vec3::new(0.5, 2.62, 0.5);
        assert!(
            outlined(&Pointed::<u32>::Nothing, eye, ground, full, no_creature)
                .0
                .is_empty()
        );
    }

    #[test]
    fn the_pointed_block_is_drawn_with_its_border() {
        let eye = Vec3::new(0.5, 2.62, 0.5);
        assert_eq!(
            outlined(
                &Pointed::<u32>::Block(IVec3::ZERO),
                eye,
                ground,
                full,
                no_creature
            )
            .0,
            block_faces(IVec3::ZERO, eye, ground)
        );
        assert!(
            !block_faces(IVec3::ZERO, eye, ground).is_empty(),
            "the top face of the ground block is seen from above"
        );
    }

    /// Where the highlight is drawn of a creature with the hit box of a cow that is
    /// drawn as one box with the size and place `looks`, if it has a look.
    fn highlight_of_a_creature(looks: Option<(Vec3, Vec3)>) -> Vec<Vec3> {
        use crate::creatures::{creature, kinds::COW};
        let mut app = App::new();
        app.insert_resource(MadeWorld::new(WorldSeed::chosen(31)))
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>();
        let world = app.world_mut();
        let cow = world.spawn(creature(&COW, false, Vec3::ZERO, 0.0)).id();
        if let Some((size, place)) = looks {
            let mut meshes = world.resource_mut::<Assets<Mesh>>();
            let mesh = Mesh3d(meshes.add(Cuboid::from_size(size)));
            world.spawn((ChildOf(cow), mesh, GlobalTransform::from_translation(place)));
        }
        let lens = PerspectiveProjection::default();
        world.spawn((
            LocalPlayer,
            Transform::from_xyz(0.0, 1.0, 3.0),
            Projection::Perspective(lens),
            PointedAt(Pointed::Creature(cow)),
        ));
        world.spawn((Window::default(), PrimaryWindow));
        let drawn = world.run_system_once(draw_highlight::<MadeWorld>);
        assert!(drawn.is_ok());
        let highlights = world.query_filtered::<&Mesh3d, With<Highlight>>();
        let mesh = { highlights }.iter(world).next().map(|mesh| mesh.id());
        mesh.and_then(|mesh| world.resource::<Assets<Mesh>>().get(mesh))
            .and_then(|mesh| mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3())
            .unwrap_or_default()
            .iter()
            .map(|at| Vec3::from(*at))
            .collect()
    }

    // Issue #1417; specification/CONTROLS.md, Block highlight and crosshair: it lies
    // close around the creature as it is seen, never as a box around it with empty
    // room inside.
    #[test]
    fn the_highlight_of_a_creature_goes_around_what_is_drawn_of_it() {
        let (size, place) = (Vec3::splat(0.4), Vec3::new(0.1, 0.6, 0.2));
        let points = highlight_of_a_creature(Some((size, place)));
        assert!(!points.is_empty());
        for point in points {
            let beyond = ((point - place).abs() - size / 2.0).max_element();
            assert!(beyond < 0.05, "{point} is {beyond} away from it");
        }
    }

    #[test]
    fn a_creature_of_which_nothing_is_drawn_gets_no_highlight() {
        assert_eq!(highlight_of_a_creature(None), Vec::<Vec3>::new());
    }

    #[test]
    fn a_border_is_drawn_around_the_pointed_block() {
        let eye = Vec3::new(0.5, 2.62, 0.5);
        let lines = outline_of(&block_faces(IVec3::ZERO, eye, ground));
        assert_eq!(lines.len(), 4, "the four edges of the top face");
        for (start, end) in lines {
            for point in [start, end] {
                assert!(
                    (point.y - 1.0).abs() < 0.01,
                    "the border lies on the top face of the ground block, got {point}"
                );
                assert!(
                    point.x.abs() < 0.01 || (point.x - 1.0).abs() < 0.01,
                    "the border runs along the block's edges, got {point}"
                );
            }
        }
    }

    #[test]
    fn an_eye_that_is_not_a_number_gets_no_border() {
        let eye = Vec3::splat(f32::NAN);
        assert!(block_faces(IVec3::ZERO, eye, lone_block).is_empty());
    }

    #[test]
    fn the_border_follows_the_edges_of_the_seen_faces_once_each() {
        let eye = Vec3::new(2.0, 2.0, 0.5);
        // Seen: the top face and the +X face; the eye is level with the
        // block's depth, so neither Z face is seen.
        let mut expected = face_edges(IVec3::ZERO, IVec3::Y);
        expected.extend(face_edges(IVec3::ZERO, IVec3::X));
        expected = edge_set(expected);
        expected.dedup();
        assert_eq!(edge_set(border_edges(IVec3::ZERO, eye)), expected);
    }

    /// The strips drawn in the colour `wanted`, as an eye that looks along
    /// `view` sees them: each corner's place on screen, in interface units.
    fn on_screen(faces: &[Face], view: View, wanted: LinearRgba) -> Vec<[Vec2; 4]> {
        let right = view.forward.cross(Vec3::Y).normalize();
        let up = right.cross(view.forward);
        let strips = highlight_strips(faces, &edges(faces), view);
        strips
            .positions
            .chunks(4)
            .zip(strips.colours.chunks(4))
            .filter(|(_, colours)| colours[0] == wanted.to_f32_array())
            .map(|(corners, _)| {
                [0, 1, 2, 3].map(|corner| {
                    let away = corners[corner] - view.eye;
                    Vec2::new(away.dot(right), away.dot(up)) / away.dot(view.forward) / view.unit
                })
            })
            .collect()
    }

    /// A player who looks from `eye` at the middle of the block at the origin.
    fn view_from(eye: Vec3) -> View {
        View {
            eye,
            forward: (Vec3::splat(0.5) - eye).normalize(),
            unit: 0.002,
        }
    }

    #[test]
    fn the_outline_is_as_wide_on_screen_at_every_distance_and_the_dark_line_outside_it() {
        // game-mechanics/INTERFACE.md, Interface: HUD: a light outline 2 thick
        // on screen at every distance, along the block's edges, and a thin dark
        // line just outside it.
        for distance in [1.2, 2.5, 5.0, 40.0] {
            let view = view_from(Vec3::splat(0.5) + Vec3::new(0.7, 0.6, 0.5) * distance);
            let faces = block_faces(IVec3::ZERO, view.eye, lone_block);
            let light = on_screen(&faces, view, LIGHT);
            assert_eq!(light.len(), 9, "three seen faces have nine edges");
            for [a, b, _, d] in light {
                let along = (b - a).normalize();
                let width = (d - a).perp_dot(along).abs();
                assert!(
                    (width - 2.0).abs() < 0.05,
                    "{width} wide at a distance of {distance}"
                );
            }
            let dark = on_screen(&faces, view, DARK);
            assert_eq!(dark.len(), 6, "the six edges around the block");
            let reach = |strips: &[[Vec2; 4]]| {
                strips
                    .iter()
                    .flatten()
                    .map(|corner| corner.length())
                    .fold(0.0, f32::max)
            };
            assert!(
                reach(&dark) > reach(&on_screen(&faces, view, LIGHT)),
                "the dark line is around the light one at a distance of {distance}"
            );
            for [a, b, c, d] in dark {
                let near = (a + b) / 2.0;
                let far = (c + d) / 2.0;
                assert!(
                    far.length() > near.length(),
                    "the dark line grows away from the block at a distance of {distance}"
                );
            }
        }
    }
}

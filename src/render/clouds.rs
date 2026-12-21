//! The clouds of play (`specification/WORLD.md`, Sky and clouds;
//! `game-mechanics/WORLD.md`, Sky and clouds): one layer of white clouds
//! above the highest land, made of cloud blocks. Their shapes are random
//! from the world's seed, so a world shows the same clouds after a save and
//! a load, and they drift slowly westward with the game's ticks.
//!
//! The clouds are not among the world's blocks: nothing stands on them,
//! bumps into them or breaks them. They are drawn around the camera up to a
//! distance of their own, whatever the view distance, and fade into the sky
//! towards it. Neither the distance fog nor the view under water hides
//! them, so they take no fog; they fade into the sky by themselves.
//!
//! The layer is a grid of squares; each square is cloud or open sky. A
//! cloud square is a box of cloud blocks the square's width and the layer's
//! height, and neighbouring cloud squares join into one formation.

use std::marker::PhantomData;

use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::transform::TransformSystems;

use super::sky::sky_colour;
use super::sun::daylight;
use super::view_fog::EdgeFog;
use crate::app_state::AppState;
use crate::assets::lookup::AssetLookup;
use crate::blocks::kinds::cloud::CLOUD;
use crate::day_night::PlayTime;
use crate::worldgen::WorldSeed;
use crate::worldgen::noise::Noise;

/// The lowest level of the cloud layer (`game-mechanics/WORLD.md`, Sky and
/// clouds).
pub const CLOUD_BOTTOM: i32 = 208;

/// How many blocks high the cloud layer is (`game-mechanics/WORLD.md`, Sky
/// and clouds).
pub const CLOUD_HEIGHT: i32 = 4;

/// The side of one square of the cloud layer, in blocks: each square is
/// cloud or open sky (`game-mechanics/WORLD.md`, Sky and clouds).
pub const CLOUD_SQUARE: i32 = 8;

/// How far from the camera, measured level, clouds are drawn, in blocks
/// (`game-mechanics/WORLD.md`, Sky and clouds).
pub const CLOUD_REACH: f32 = 512.0;

/// From how far from the camera, measured level, the clouds fade into the
/// sky, in blocks; at [`CLOUD_REACH`] they have its colour
/// (`game-mechanics/WORLD.md`, Sky and clouds).
pub const CLOUD_FADE_FROM: f32 = 256.0;

/// How many game ticks the clouds take to drift one block westward
/// (`game-mechanics/WORLD.md`, Sky and clouds: one block a second).
pub const TICKS_PER_BLOCK: u64 = 20;

/// How many squares one cycle of the noise that shapes the clouds spans:
/// about the size of the largest formations. Placeholder art: no spec sets
/// it.
const FORMATION_CYCLE: u32 = 16;

/// The noise value above which a square is cloud: chosen by eye so that
/// clouds cover about a third of the layer (`game-mechanics/WORLD.md`, Sky
/// and clouds).
const CLOUD_ABOVE: f64 = 0.15;

/// How bright each face of a cloud is drawn, as a share of its colour: the
/// top brightest, the bottom darkest (`game-mechanics/WORLD.md`, Sky and
/// clouds).
const TOP_SHADE: f32 = 1.0;
const SIDE_SHADE: f32 = 0.85;
const BOTTOM_SHADE: f32 = 0.7;

/// The white of the clouds by day, before the engine's tone mapping, which
/// dims a white of 1. Placeholder art, matched by eye on screenshots.
const DAY_CLOUD: f32 = 6.0;

/// How bright the clouds are by night, as a share of their white by day,
/// before tone mapping: a dark grey, a little brighter than the night sky
/// (`game-mechanics/WORLD.md`, Sky and clouds). Placeholder art, matched by
/// eye on screenshots.
const NIGHT_CLOUD_SHARE: f32 = 0.02;

/// The world the clouds are drawn over: its seed shapes them.
pub trait CloudWorld: Resource {
    /// The world's seed.
    fn seed(&self) -> WorldSeed;
}

/// Which squares of the cloud layer of a world are cloud.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloudField {
    noise: Noise,
}

impl CloudField {
    /// The cloud layer of the world with the seed `seed`.
    pub fn new(seed: WorldSeed) -> Self {
        Self {
            noise: Noise::new(seed, "clouds", FORMATION_CYCLE),
        }
    }

    /// Whether the square `square` of the layer, counted in squares as the
    /// clouds stood when the world's time began, is cloud.
    pub fn is_cloud(&self, square: IVec2) -> bool {
        self.noise.at(square) > CLOUD_ABOVE
    }
}

/// Which squares of the layer around one square are cloud, each worked out
/// from the noise once (issue #677): the squares whose middle can lie within
/// [`CLOUD_REACH`] of the anchor's, and one more on every side, whose cloud
/// hides a face. When the layer moves on, the squares already known are
/// kept and only those that came into reach are worked out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudGrid {
    /// The lowest square of the grid.
    low: IVec2,
    /// How many squares the grid has along each side.
    side: i32,
    /// Whether each square is cloud, x fastest.
    cells: Vec<bool>,
}

impl CloudGrid {
    /// How many squares the grid reaches from its anchor on each side.
    fn span() -> i32 {
        (CLOUD_REACH / CLOUD_SQUARE as f32).ceil() as i32 + 1
    }

    /// The squares of `field` around `anchor`, taken from `known` where it
    /// holds them and worked out from the noise otherwise.
    pub fn around(field: &CloudField, anchor: IVec2, known: Option<&CloudGrid>) -> Self {
        let span = Self::span();
        let low = anchor.saturating_sub(IVec2::splat(span));
        let side = 2 * span + 1;
        let mut cells = Vec::with_capacity((side * side) as usize);
        for z in 0..side {
            for x in 0..side {
                let square = low.saturating_add(IVec2::new(x, z));
                let cloud = known
                    .and_then(|known| known.get(square))
                    .unwrap_or_else(|| field.is_cloud(square));
                cells.push(cloud);
            }
        }
        Self { low, side, cells }
    }

    /// Whether `square` is cloud, if the grid holds it.
    fn get(&self, square: IVec2) -> Option<bool> {
        let at = square.as_i64vec2() - self.low.as_i64vec2();
        let side = i64::from(self.side);
        if at.x < 0 || at.y < 0 || at.x >= side || at.y >= side {
            return None;
        }
        usize::try_from(at.y * side + at.x)
            .ok()
            .and_then(|index| self.cells.get(index).copied())
    }

    /// Whether `square` is cloud: from the grid, or from `field` beyond it.
    fn is_cloud(&self, field: &CloudField, square: IVec2) -> bool {
        self.get(square).unwrap_or_else(|| field.is_cloud(square))
    }
}

/// How far the clouds have drifted westward, in blocks, after `ticks` game
/// ticks of the world's time.
pub fn drift(ticks: u64) -> f64 {
    ticks as f64 / TICKS_PER_BLOCK as f64
}

/// The world's time the clouds follow: the time of day of play, counted on
/// from the time of day the world was saved at, so the clouds stand the same
/// after a save and a load at the same time of day.
fn world_ticks(time: Option<&PlayTime>) -> u64 {
    time.map_or(0, |time| u64::from(time.start).saturating_add(time.ticks))
}

/// The square of the layer, counted as the clouds stood when the world's
/// time began, above the level place `at` after a drift of `drift` blocks.
pub fn square_above(at: Vec2, drift: f64) -> IVec2 {
    let x = (f64::from(at.x) + drift) / f64::from(CLOUD_SQUARE);
    let z = f64::from(at.y) / f64::from(CLOUD_SQUARE);
    IVec2::new(x.floor() as i32, z.floor() as i32)
}

/// The mesh data of the cloud squares around one square, the anchor, and for
/// each corner how it is shaded and how far it has faded into the sky, so it
/// can be coloured again as the time of day changes.
#[derive(Debug, Clone, Default)]
pub struct CloudShapes {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
    /// How bright each corner's face is, as a share of the cloud colour.
    shades: Vec<f32>,
    /// How far each corner has faded into the sky, from 0 to 1.
    fades: Vec<f32>,
}

/// The four corners of each face of a box from (0, 0, 0) to (1, 1, 1), in
/// the order that turns the face towards its outside, and the face's normal.
const FACES: [([[f32; 3]; 4], [f32; 3]); 6] = [
    // Top.
    (
        [[0., 1., 0.], [0., 1., 1.], [1., 1., 1.], [1., 1., 0.]],
        [0., 1., 0.],
    ),
    // Bottom.
    (
        [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.], [0., 0., 1.]],
        [0., -1., 0.],
    ),
    // East, positive x.
    (
        [[1., 0., 0.], [1., 1., 0.], [1., 1., 1.], [1., 0., 1.]],
        [1., 0., 0.],
    ),
    // West, negative x.
    (
        [[0., 0., 0.], [0., 0., 1.], [0., 1., 1.], [0., 1., 0.]],
        [-1., 0., 0.],
    ),
    // South, positive z.
    (
        [[0., 0., 1.], [1., 0., 1.], [1., 1., 1.], [0., 1., 1.]],
        [0., 0., 1.],
    ),
    // North, negative z.
    (
        [[0., 0., 0.], [0., 1., 0.], [1., 1., 0.], [1., 0., 0.]],
        [0., 0., -1.],
    ),
];

impl CloudShapes {
    /// The cloud squares of `field` whose middle lies within
    /// [`CLOUD_REACH`] of the middle of the square `anchor`, placed from the
    /// anchor's lowest corner: the anchor's square starts at (0, 0, 0).
    /// Faces between two cloud squares are left out.
    pub fn around(field: &CloudField, anchor: IVec2) -> Self {
        Self::of_grid(field, &CloudGrid::around(field, anchor, None), anchor)
    }

    /// The cloud squares around the square `anchor`, as [`CloudShapes::around`]
    /// gives them, read from `grid`, which holds the squares around `anchor`.
    pub fn of_grid(field: &CloudField, grid: &CloudGrid, anchor: IVec2) -> Self {
        let mut shapes = Self::default();
        let side = CLOUD_SQUARE as f32;
        let reach = (CLOUD_REACH / side).ceil() as i32;
        let middle = Vec2::splat(side / 2.0);
        let size = Vec3::new(side, CLOUD_HEIGHT as f32, side);
        for dz in -reach..=reach {
            for dx in -reach..=reach {
                let offset = IVec2::new(dx, dz);
                if (offset.as_vec2() * side).length() > CLOUD_REACH {
                    continue;
                }
                let square = anchor.saturating_add(offset);
                if !grid.is_cloud(field, square) {
                    continue;
                }
                let corner = Vec3::new(offset.x as f32 * side, 0.0, offset.y as f32 * side);
                for (index, (corners, normal)) in FACES.iter().enumerate() {
                    let beside = match index {
                        2 => Some(IVec2::X),
                        3 => Some(IVec2::NEG_X),
                        4 => Some(IVec2::Y),
                        5 => Some(IVec2::NEG_Y),
                        _ => None,
                    };
                    if beside
                        .is_some_and(|beside| grid.is_cloud(field, square.saturating_add(beside)))
                    {
                        continue;
                    }
                    let shade = match index {
                        0 => TOP_SHADE,
                        1 => BOTTOM_SHADE,
                        _ => SIDE_SHADE,
                    };
                    let first = shapes.positions.len() as u32;
                    for (n, unit) in corners.iter().enumerate() {
                        let at = corner + Vec3::from_array(*unit) * size;
                        let level = (at.xz() - middle).length();
                        let fade = ((level - CLOUD_FADE_FROM) / (CLOUD_REACH - CLOUD_FADE_FROM))
                            .clamp(0.0, 1.0);
                        shapes.positions.push(at.to_array());
                        shapes.normals.push(*normal);
                        shapes.uvs.push([[0., 0.], [1., 0.], [1., 1.], [0., 1.]][n]);
                        shapes.shades.push(shade);
                        shapes.fades.push(fade);
                    }
                    shapes
                        .indices
                        .extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
                }
            }
        }
        shapes
    }

    /// Whether there is no cloud to draw.
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// The shade of each corner's face and how far the corner has faded
    /// into the sky, in the order of the corners.
    pub fn corners(&self) -> impl Iterator<Item = (f32, f32)> + '_ {
        self.shades.iter().copied().zip(self.fades.iter().copied())
    }

    /// The mesh of the clouds: each corner carries the shade of its face
    /// and how far it has faded into the sky, and the look of the clouds
    /// colours it from them (issue #704), so a change of colour leaves the
    /// mesh as it is.
    fn mesh(&self) -> Result<Mesh, impl std::fmt::Display> {
        let corners: Vec<[f32; 2]> = self.corners().map(|(shade, fade)| [shade, fade]).collect();
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .try_with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions.clone())
        .and_then(|mesh| {
            mesh.try_with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals.clone())
        })
        .and_then(|mesh| mesh.try_with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs.clone()))
        .and_then(|mesh| mesh.try_with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, corners))
        .and_then(|mesh| mesh.try_with_inserted_indices(Indices::U32(self.indices.clone())))
    }
}

/// The colours the look of the clouds draws them in: each corner shows the
/// cloud colour times the shade of its face, mixed into the sky colour by
/// how far it has faded (issue #704).
#[derive(Debug, Clone, Copy, PartialEq, Default, ShaderType)]
pub struct CloudColours {
    pub cloud: Vec4,
    pub sky: Vec4,
}

impl CloudColours {
    /// Clouds of the colour `cloud` in a sky of the colour `sky`.
    pub fn of(cloud: LinearRgba, sky: LinearRgba) -> Self {
        Self {
            cloud: cloud.to_vec4(),
            sky: sky.to_vec4(),
        }
    }
}

/// The look of the clouds: their texture, not lit and not fogged, in the
/// colours of the time of day, which are values of the look rather than of
/// the corners (issue #704).
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
pub struct CloudLook {
    #[uniform(100)]
    pub colours: CloudColours,
}

impl MaterialExtension for CloudLook {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Handle(CLOUD_LOOK)
    }
}

/// The material of the clouds.
pub type CloudMaterial = ExtendedMaterial<StandardMaterial, CloudLook>;

/// The shader of the look of the clouds, in the engine's shader language.
const CLOUD_LOOK_SOURCE: &str = r#"
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
};

struct CloudColours {
    cloud: vec4<f32>,
    sky: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> colours: CloudColours;

// The shade of a corner's face and how far it has faded into the sky.
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let input = pbr_input_from_standard_material(in, is_front);
    let shade = in.uv_b.x;
    let fade = in.uv_b.y;
    let colour = mix(colours.cloud.rgb * shade, colours.sky.rgb, fade);
    let texture = input.material.base_color;
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(input, vec4<f32>(texture.rgb * colour, texture.a));
    return out;
}
"#;

/// The handle the shader of the look of the clouds is kept under.
const CLOUD_LOOK: Handle<Shader> = uuid_handle!("0c6f2a7e-3b9d-4e15-8a42-7d1c5e9f3b60");

/// Adds the look of the clouds. The render area adds it.
pub struct CloudLookPlugin;

impl Plugin for CloudLookPlugin {
    fn build(&self, app: &mut App) {
        if let Some(mut shaders) = app.world_mut().get_resource_mut::<Assets<Shader>>() {
            let shader = Shader::from_wesl(CLOUD_LOOK_SOURCE, "wanderlands/render/cloud_look");
            if let Err(error) = shaders.insert(&CLOUD_LOOK, shader) {
                error!("the look of the clouds could not be kept: {error}");
            }
        }
        app.add_plugins(MaterialPlugin::<CloudMaterial>::default());
    }
}

/// The colour of the clouds at the tick of the day `tick`, before their
/// faces are shaded: white by day, dimmed by night as the sky around.
pub fn cloud_colour(tick: u32) -> LinearRgba {
    let share = NIGHT_CLOUD_SHARE + (1.0 - NIGHT_CLOUD_SHARE) * daylight(tick);
    let white = DAY_CLOUD * share;
    LinearRgba::rgb(white, white, white)
}

/// The cloud layer of play, drawn around the square `anchor`, with the
/// shapes it holds and the colours they were last drawn in.
#[derive(Component, Debug)]
pub struct CloudLayer {
    field: CloudField,
    anchor: IVec2,
    /// The squares around the anchor, kept so that a move works out only
    /// the squares that came into reach (issue #677).
    grid: CloudGrid,
    shapes: CloudShapes,
    coloured: (LinearRgba, LinearRgba),
}

/// The clouds over the world `W` in play.
pub struct CloudsPlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for CloudsPlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: CloudWorld> Plugin for CloudsPlugin<W> {
    fn build(&self, app: &mut App) {
        app.add_systems(
            PostUpdate,
            draw_clouds::<W>
                .before(TransformSystems::Propagate)
                .run_if(in_state(AppState::InGame)),
        );
    }
}

/// Whether two colours differ by enough to colour the clouds again: a step
/// too small to see is left, so the clouds are not drawn again every frame
/// at dawn and dusk.
fn differ(a: LinearRgba, b: LinearRgba) -> bool {
    let apart = (a.red - b.red)
        .abs()
        .max((a.green - b.green).abs())
        .max((a.blue - b.blue).abs());
    apart > 1.0 / 512.0
}

/// Draws the clouds around the camera of play, where the drift has moved
/// them, in the colours of the time of day.
#[allow(
    clippy::too_many_arguments,
    reason = "a system names every resource it uses"
)]
fn draw_clouds<W: CloudWorld>(
    mut commands: Commands,
    world: Option<Res<W>>,
    time: Option<Res<PlayTime>>,
    lookup: Option<Res<AssetLookup>>,
    cameras: Query<&Transform, (With<EdgeFog>, Without<CloudLayer>)>,
    mut layers: Query<(
        Entity,
        &mut CloudLayer,
        &mut Transform,
        &mut Mesh3d,
        &mut Visibility,
    )>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<CloudMaterial>>>,
    images: Option<ResMut<Assets<Image>>>,
    looks: Query<&MeshMaterial3d<CloudMaterial>, With<CloudLayer>>,
) {
    let (Some(world), Some(meshes)) = (world, meshes.as_deref_mut()) else {
        return;
    };
    let Some(camera) = cameras.iter().next() else {
        return;
    };
    let ticks = world_ticks(time.as_deref());
    let tick = time.as_deref().map_or(0, PlayTime::time_of_day);
    let drift = drift(ticks);
    let anchor = square_above(camera.translation.xz(), drift);
    let colours = (cloud_colour(tick), sky_colour(tick).to_linear());
    let side = f64::from(CLOUD_SQUARE);
    let place = Vec3::new(
        (f64::from(anchor.x) * side - drift) as f32,
        CLOUD_BOTTOM as f32,
        (f64::from(anchor.y) * side) as f32,
    );

    let Ok((layer_entity, mut layer, mut transform, mut mesh, mut visibility)) =
        layers.single_mut()
    else {
        let field = CloudField::new(world.seed());
        let grid = CloudGrid::around(&field, anchor, None);
        let shapes = CloudShapes::of_grid(&field, &grid, anchor);
        let Some(handle) = cloud_mesh(&shapes, meshes) else {
            return;
        };
        let (Some(mut materials), Some(mut images)) = (materials, images) else {
            return;
        };
        let texture = lookup.map(|lookup| images.add(lookup.texture(CLOUD.texture)));
        let material = materials.add(CloudMaterial {
            base: StandardMaterial {
                base_color_texture: texture,
                unlit: true,
                fog_enabled: false,
                ..default()
            },
            extension: CloudLook {
                colours: CloudColours::of(colours.0, colours.1),
            },
        });
        commands.spawn((
            DespawnOnExit(AppState::InGame),
            CloudLayer {
                field,
                anchor,
                grid,
                shapes: shapes.clone(),
                coloured: colours,
            },
            Mesh3d(handle),
            MeshMaterial3d(material),
            NotShadowCaster,
            NotShadowReceiver,
            Transform::from_translation(place),
            if shapes.is_empty() {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            },
        ));
        return;
    };

    transform.translation = place;
    // A change of colour changes the look, not the mesh (issue #704).
    let recolour = differ(layer.coloured.0, colours.0) || differ(layer.coloured.1, colours.1);
    if recolour
        && let Some(mut materials) = materials
        && let Some(mut look) = looks
            .get(layer_entity)
            .ok()
            .and_then(|look| materials.get_mut(&look.0))
    {
        layer.coloured = colours;
        look.extension.colours = CloudColours::of(colours.0, colours.1);
    }
    if layer.anchor == anchor {
        return;
    }
    layer.anchor = anchor;
    let grid = CloudGrid::around(&layer.field, anchor, Some(&layer.grid));
    layer.shapes = CloudShapes::of_grid(&layer.field, &grid, anchor);
    layer.grid = grid;
    let empty = layer.shapes.is_empty();
    visibility.set_if_neq(if empty {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    });
    if empty {
        return;
    }
    if let Some(handle) = cloud_mesh(&layer.shapes, meshes) {
        mesh.0 = handle;
    }
}

/// The mesh of `shapes`, added to `meshes`. An empty layer still gets a
/// mesh, with no corners, so the layer has one to hold until clouds come
/// into reach.
fn cloud_mesh(shapes: &CloudShapes, meshes: &mut Assets<Mesh>) -> Option<Handle<Mesh>> {
    match shapes.mesh() {
        Ok(mesh) => Some(meshes.add(mesh)),
        Err(error) => {
            error!("the mesh of the clouds could not be built: {error}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::sky::DAY_SKY;
    use crate::render::view_fog::edge_fog;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// The highest level the land reaches, and the highest level of the
    /// world (`game-mechanics/WORLD.md`, World height, Terrain height).
    const HIGHEST_LAND: i32 = 192;
    const HIGHEST_LEVEL: i32 = 255;

    /// Noon and midnight (`game-mechanics/LIGHT.md`, Sky light and time of
    /// day).
    const NOON: u32 = 6_000;
    const MIDNIGHT: u32 = 18_000;

    /// The cloud squares of a box of squares `-reach..reach` on both sides.
    fn squares(field: &CloudField, reach: i32) -> Vec<IVec2> {
        (-reach..reach)
            .flat_map(|z| (-reach..reach).map(move |x| IVec2::new(x, z)))
            .filter(|&square| field.is_cloud(square))
            .collect()
    }

    #[test]
    fn the_cloud_layer_lies_above_the_highest_land_and_in_the_world() {
        const { assert!(CLOUD_BOTTOM > HIGHEST_LAND) };
        const { assert!(CLOUD_BOTTOM + CLOUD_HEIGHT - 1 <= HIGHEST_LEVEL) };
    }

    #[test]
    fn the_same_seed_gives_the_same_clouds() {
        // specification/WORLD.md, Sky and clouds: the shapes come from the
        // seed, so a world shows the same clouds after a save and a load.
        let seed = WorldSeed::chosen(42);
        assert_eq!(
            squares(&CloudField::new(seed), 64),
            squares(&CloudField::new(seed), 64)
        );
    }

    #[test]
    fn another_seed_gives_other_clouds() {
        let a = squares(&CloudField::new(WorldSeed::chosen(1)), 64);
        let b = squares(&CloudField::new(WorldSeed::chosen(2)), 64);
        assert_ne!(a, b);
    }

    #[test]
    fn clouds_cover_part_of_the_sky_and_leave_the_rest_open() {
        // game-mechanics/WORLD.md, Sky and clouds: about a third of the layer.
        for seed in 0..8 {
            let field = CloudField::new(WorldSeed::chosen(seed));
            let share = squares(&field, 64).len() as f32 / (128.0 * 128.0);
            assert!((0.2..0.5).contains(&share), "seed {seed}: {share}");
        }
    }

    #[test]
    fn the_clouds_drift_slowly() {
        // game-mechanics/WORLD.md, Sky and clouds: one block a second, 20
        // ticks.
        assert_eq!(drift(20), 1.0);
    }

    #[test]
    fn clouds_are_white_by_day_and_dimmer_by_night() {
        let day = cloud_colour(NOON);
        let night = cloud_colour(MIDNIGHT);
        assert!(
            day.red == day.green && day.green == day.blue,
            "white: {day:?}"
        );
        assert!(night.red < day.red, "{night:?} by night, {day:?} by day");
        assert!(night.red > 0.0, "still seen by night");
    }

    /// The world of the clouds in the tests.
    #[derive(Resource)]
    struct Sky(WorldSeed);

    impl CloudWorld for Sky {
        fn seed(&self) -> WorldSeed {
            self.0
        }
    }

    /// A test app in play, with a camera of play at `at` and the clouds of
    /// the seed 11.
    fn app_with_clouds(at: Vec3) -> App {
        use bevy::state::app::StatesPlugin;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<CloudMaterial>()
            .init_asset::<Image>()
            .init_state::<AppState>()
            .insert_resource(Sky(WorldSeed::chosen(11)))
            .insert_resource(PlayTime::default())
            .add_plugins(CloudsPlugin::<Sky>::default());
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.world_mut()
            .spawn((Transform::from_translation(at), edge_fog(DAY_SKY)));
        app.update();
        app
    }

    /// The cloud layer's square, place and material of the one layer.
    fn layer(app: &mut App) -> (IVec2, Vec3, CloudMaterial) {
        let mut layers = app
            .world_mut()
            .query::<(&CloudLayer, &Transform, &MeshMaterial3d<CloudMaterial>)>();
        let found: Vec<_> = layers
            .iter(app.world())
            .map(|(layer, transform, material)| {
                (layer.anchor, transform.translation, material.0.clone())
            })
            .collect();
        assert_eq!(found.len(), 1, "one cloud layer");
        let (anchor, place, material) = found[0].clone();
        let material = app
            .world()
            .resource::<Assets<CloudMaterial>>()
            .get(&material)
            .cloned();
        (anchor, place, material.unwrap_or_default())
    }

    #[test]
    fn the_clouds_are_drawn_in_the_cloud_layer_over_the_player() {
        let mut app = app_with_clouds(Vec3::new(30.0, 70.0, -20.0));
        let (_, place, _) = layer(&mut app);
        assert_eq!(place.y, CLOUD_BOTTOM as f32);
        assert!(
            (place.xz() - Vec2::new(30.0, -20.0)).length() <= CLOUD_SQUARE as f32 * 2.0,
            "the layer is drawn around the player, at {place}"
        );
    }

    #[test]
    fn the_clouds_take_no_fog_and_cast_no_shadow() {
        // specification/FLUIDS.md: the view under water does not hide the
        // clouds; specification/WORLD.md, Sky and clouds: nor does the
        // distance fog.
        let mut app = app_with_clouds(Vec3::ZERO);
        let (_, _, material) = layer(&mut app);
        assert!(!material.base.fog_enabled);
        let mut casters = app
            .world_mut()
            .query_filtered::<(), (With<CloudLayer>, With<NotShadowCaster>)>();
        assert_eq!(casters.iter(app.world()).count(), 1);
    }

    #[test]
    fn the_clouds_go_with_the_player() {
        let mut app = app_with_clouds(Vec3::ZERO);
        let (start, _, _) = layer(&mut app);
        let far = Vec3::new(2_000.0, 70.0, 0.0);
        let mut cameras = app
            .world_mut()
            .query_filtered::<&mut Transform, With<EdgeFog>>();
        for mut transform in cameras.iter_mut(app.world_mut()) {
            transform.translation = far;
        }
        app.update();
        let (moved, place, _) = layer(&mut app);
        assert_ne!(start, moved);
        assert!(
            (place.xz() - far.xz()).length() <= CLOUD_SQUARE as f32 * 2.0,
            "{place}"
        );
        let mut layers = app.world_mut().query::<&CloudLayer>();
        let drawn: Vec<_> = layers
            .iter(app.world())
            .map(|layer| layer.shapes.positions.clone())
            .collect();
        let field = CloudField::new(WorldSeed::chosen(11));
        assert_eq!(
            drawn,
            vec![CloudShapes::around(&field, moved).positions],
            "the clouds drawn are those around the player's new place"
        );
    }

    #[test]
    fn the_clouds_move_west_as_the_game_ticks() {
        let mut app = app_with_clouds(Vec3::ZERO);
        let (_, before, _) = layer(&mut app);
        // Less than a square, so the layer keeps its square and only moves.
        app.world_mut().resource_mut::<PlayTime>().ticks = TICKS_PER_BLOCK * 2;
        app.update();
        let (_, after, _) = layer(&mut app);
        assert!(after.x < before.x, "{before} then {after}");
        assert_eq!(after.z, before.z);
    }

    #[test]
    fn a_moved_layer_shows_the_clouds_a_new_layer_would_show() {
        let field = CloudField::new(WorldSeed::chosen(11));
        let mut grid = CloudGrid::around(&field, IVec2::ZERO, None);
        for anchor in [
            IVec2::X,
            IVec2::new(2, 1),
            IVec2::new(-5, 3),
            IVec2::new(200, 0),
        ] {
            grid = CloudGrid::around(&field, anchor, Some(&grid));
            let fresh = CloudGrid::around(&field, anchor, None);
            assert_eq!(grid.cells, fresh.cells, "{anchor}");
            assert_eq!((grid.low, grid.side), (fresh.low, fresh.side), "{anchor}");
            assert_eq!(
                CloudShapes::of_grid(&field, &grid, anchor).positions,
                CloudShapes::around(&field, anchor).positions,
                "{anchor}"
            );
        }
    }
}

//! The distance fog of play (`game-mechanics/WORLD.md`, Distance fog): the
//! land fades into the colour of the sky before the edge of the shown
//! world, so the edge is never seen as a line, at every view distance and
//! while chunks are still being drawn.
//!
//! The edge is the nearest chunk, measured level from the camera, that is
//! not drawn: one beyond the view distance or one within it that still
//! waits. The fog is whole there and begins at a share of that distance,
//! so it follows the drawn land as it grows, and as the player walks.
//!
//! This fog touches only the camera that carries [`EdgeFog`].

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use super::flat_world::{CHUNK_SIDE, DrawnChunks, DrawnWorld};
use super::sky::DAY_SKY;
use super::underwater::{Immersion, WATER_FOG, water_fog_end};
use crate::player::local::LocalPlayer;

/// Where the fog begins, as a share of the distance to the edge
/// (`game-mechanics/WORLD.md`, Distance fog: 3/5).
pub const FOG_BEGINS: f32 = 0.6;

/// The nearest the fog may be whole, in blocks, so that it always begins
/// before it ends, even before the chunk the player stands in is drawn.
const NEAREST_END: f32 = 1.0;

/// How many rings of chunks around the camera's chunk are looked at for
/// the edge: more than the widest view distance reaches (12 rings,
/// `game-mechanics/WORLD.md`, Simulation distance). Should every one of them
/// be drawn, the edge is taken to lie just beyond them.
const RINGS_LOOKED_AT: i32 = 32;

/// The camera of play, whose fog follows the edge of the drawn land, in the
/// colour of the sky `sky`, and closes in under water
/// ([`super::underwater`]).
#[derive(Component, Debug, Clone, Copy, Default)]
#[require(Immersion)]
pub struct EdgeFog {
    /// The colour of the sky, which the fog takes above water.
    pub sky: Color,
}

/// The fog of the camera of play, in the colour of the sky `sky`. Until the
/// first frame finds the edge it hides everything, as nothing is drawn yet.
pub fn edge_fog(sky: Color) -> (EdgeFog, DistanceFog) {
    (
        EdgeFog { sky },
        DistanceFog {
            color: sky,
            falloff: falloff(0.0),
            ..default()
        },
    )
}

/// Gives the camera of the player at this computer its sky and the fog that goes
/// with it, both in the day's blue, as soon as that player is there: their
/// camera comes with [`LocalPlayer`], which may be after their [`Body`]. The sky
/// then follows the time of day ([`super::sky`]).
///
/// [`Body`]: crate::player::movement::Body
pub(super) fn give_the_sky(
    entered: On<Add<LocalPlayer>>,
    mut commands: Commands,
    mut cameras: Query<&mut Camera>,
) {
    if let Ok(mut camera) = cameras.get_mut(entered.entity) {
        camera.clear_color = ClearColorConfig::Custom(DAY_SKY);
        commands.entity(entered.entity).insert(edge_fog(DAY_SKY));
    }
}

/// How far from the camera the sky of play is drawn, in blocks: beyond the
/// farthest the fog can end ([`RINGS_LOOKED_AT`]), so the sky is always
/// wholly in the fog, and within the distance the camera draws.
pub const SKY_RADIUS: f32 = 900.0;

/// The sky of play, a ball around the camera `SkyDome(radius)` blocks wide
/// that is always wholly in the fog. The colour of the sky would otherwise
/// be the camera's clear colour, which the screen shows as it is, while the
/// land and its fog are tone mapped: whole fog would then not look like the
/// sky. Drawn as the land is, the sky looks exactly as whole fog.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct SkyDome(pub f32);

/// Gives each new camera of play its sky.
pub(super) fn dress_the_sky(
    mut commands: Commands,
    cameras: Query<(Entity, &DistanceFog), Added<EdgeFog>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else {
        return;
    };
    for (camera, fog) in &cameras {
        let dome = commands
            .spawn((
                SkyDome(SKY_RADIUS),
                NotShadowCaster,
                Mesh3d(meshes.add(Sphere::new(SKY_RADIUS).mesh().uv(32, 16))),
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: fog.color,
                    unlit: true,
                    cull_mode: None,
                    ..default()
                })),
                Transform::default(),
            ))
            .id();
        commands.entity(camera).add_child(dome);
    }
}

/// The fog for an edge `edge` blocks away: whole at the edge, beginning at
/// [`FOG_BEGINS`] of the distance.
fn falloff(edge: f32) -> FogFalloff {
    let end = edge.max(NEAREST_END);
    FogFalloff::Linear {
        start: end * FOG_BEGINS,
        end,
    }
}

/// How far from `at`, a place given by its x and z in blocks, the nearest
/// chunk lies that `shown` says is not shown: the level distance to the
/// nearest point of that chunk, 0 when `at` lies in it.
pub fn distance_to_edge(at: Vec2, shown: impl Fn(IVec2) -> bool) -> f32 {
    let side = CHUNK_SIDE as f32;
    let centre = (at / side).floor().as_ivec2();
    let mut nearest = (RINGS_LOOKED_AT + 1) as f32 * side;
    for ring in 0..=RINGS_LOOKED_AT {
        // Every chunk of this ring lies at least this far away, as `at`
        // lies in the middle chunk: no nearer one can come after.
        if (ring - 1) as f32 * side >= nearest {
            break;
        }
        for chunk in ring_around(centre, ring) {
            if shown(chunk) {
                continue;
            }
            let low = chunk.as_vec2() * side;
            let high = low + side;
            let apart = (low - at).max(at - high).max(Vec2::ZERO);
            nearest = nearest.min(apart.length());
        }
    }
    nearest
}

/// The chunks that lie `ring` chunks from `centre` along x or z, whichever
/// is more: the chunk itself for ring 0.
fn ring_around(centre: IVec2, ring: i32) -> impl Iterator<Item = IVec2> {
    (-ring..=ring)
        .flat_map(move |dz| (-ring..=ring).map(move |dx| IVec2::new(dx, dz)))
        .filter(move |offset| offset.x.abs().max(offset.y.abs()) == ring)
        .map(move |offset| centre.saturating_add(offset))
}

/// The fog under water after `ticks` game ticks under it, with the edge of
/// the drawn land `edge` blocks away: in the colour of water, thickening
/// from the eye on and whole where [`water_fog_end`] says, or at the edge
/// if that is nearer, so the edge stays hidden.
fn water_falloff(ticks: u32, edge: f32) -> FogFalloff {
    FogFalloff::Linear {
        start: 0.0,
        end: water_fog_end(ticks).min(edge.max(NEAREST_END)),
    }
}

/// Sets the fog of the camera of play by the edge of the drawn chunks of
/// the world `W`, and by whether its eye is under water. The flat world
/// plugin adds it after its drawing.
pub(super) fn follow_the_edge<W: DrawnWorld>(
    drawn: Res<DrawnChunks<W>>,
    mut cameras: Query<(&Transform, &EdgeFog, &Immersion, &mut DistanceFog)>,
) {
    for (transform, edge_fog, immersion, mut fog) in &mut cameras {
        let edge = distance_to_edge(transform.translation.xz(), |chunk| drawn.holds(chunk));
        let (colour, wanted) = match immersion.ticks_under() {
            Some(ticks) => (WATER_FOG, water_falloff(ticks, edge)),
            None => (edge_fog.sky, falloff(edge)),
        };
        let same = matches!(
            (&fog.falloff, &wanted),
            (FogFalloff::Linear { start: a, end: b }, FogFalloff::Linear { start: c, end: d })
                if a == c && b == d
        );
        if !same {
            fog.falloff = wanted;
        }
        if fog.color != colour {
            fog.color = colour;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::time::Duration;

    use bevy::state::app::StatesPlugin;

    use super::*;
    use crate::app_state::AppState;
    use crate::assets::lookup::AssetLookup;
    use crate::light::world::LitWorld;
    use crate::render::flat_world::{ChunkDrawBudget, FlatWorldPlugin};

    /// The chunk width (`game-mechanics/WORLD.md`, Chunks).
    const CHUNK_WIDTH: f32 = 16.0;

    /// The level distance from `at` to the nearest chunk of the box of
    /// chunks `-reach..=reach` that is not in `shown`, or that lies just
    /// outside the box: the plain reference for [`distance_to_edge`].
    fn reference_distance(at: Vec2, shown: &HashSet<IVec2>, reach: i32) -> f32 {
        let mut nearest = f32::MAX;
        for z in -reach - 1..=reach + 1 {
            for x in -reach - 1..=reach + 1 {
                let chunk = IVec2::new(x, z);
                if shown.contains(&chunk) {
                    continue;
                }
                let (x0, z0) = (x as f32 * CHUNK_WIDTH, z as f32 * CHUNK_WIDTH);
                let dx = (x0 - at.x).max(at.x - (x0 + CHUNK_WIDTH)).max(0.0);
                let dz = (z0 - at.y).max(at.y - (z0 + CHUNK_WIDTH)).max(0.0);
                nearest = nearest.min((dx * dx + dz * dz).sqrt());
            }
        }
        nearest
    }

    /// A small seeded generator, so the differential test is the same on
    /// every run.
    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self) -> u32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) as u32
        }

        fn below(&mut self, n: u32) -> u32 {
            self.next() % n
        }
    }

    #[test]
    fn the_edge_is_the_nearest_chunk_that_is_not_shown() {
        let mut random = Lcg(571);
        for _ in 0..300 {
            let reach = 1 + random.below(6) as i32;
            let shown: HashSet<IVec2> = (-reach..=reach)
                .flat_map(|z| (-reach..=reach).map(move |x| IVec2::new(x, z)))
                .filter(|_| random.below(10) < 9)
                .collect();
            // A place in the middle chunk or one of its neighbours.
            let at = Vec2::new(
                random.below(48 * 64) as f32 / 64.0 - 16.0,
                random.below(48 * 64) as f32 / 64.0 - 16.0,
            );
            let found = distance_to_edge(at, |chunk| shown.contains(&chunk));
            let expected = reference_distance(at, &shown, reach);
            assert!(
                (found - expected).abs() < 1e-3,
                "at {at}: found {found}, the nearest chunk not shown is {expected} away"
            );
        }
    }

    /// A drawn world of flat chunks: every chunk in `chunks` is a layer of
    /// stone, and only those chunks are drawn.
    #[derive(Resource, Default)]
    struct Patch {
        chunks: Vec<IVec2>,
    }

    impl Patch {
        /// The square of chunks `half` chunks around chunk (0, 0), the
        /// shown area of a view distance of `2 * half + 1` by as many
        /// chunks, nearest first.
        fn square(half: i32) -> Self {
            let mut chunks: Vec<IVec2> = (-half..=half)
                .flat_map(|z| (-half..=half).map(move |x| IVec2::new(x, z)))
                .collect();
            chunks.sort_by_key(|chunk| (chunk.x.abs().max(chunk.y.abs()), chunk.length_squared()));
            Self { chunks }
        }
    }

    impl LitWorld for Patch {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn highest_level(&self) -> i32 {
            0
        }

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            let chunk = IVec2::new(pos.x, pos.z).div_euclid(IVec2::splat(CHUNK_SIDE));
            (pos.y == 0 && self.chunks.contains(&chunk)).then_some("wanderlands:block:stone")
        }
    }

    impl DrawnWorld for Patch {
        fn width(&self) -> i32 {
            0
        }

        fn drawn_chunks(&self) -> Vec<IVec2> {
            self.chunks.clone()
        }
    }

    /// The colour of the sky of the test camera.
    const SKY: Color = Color::srgb(0.5, 0.7, 0.9);

    /// An app in play that draws `patch`, `budget` chunks a frame, and its
    /// camera of play at the place `at` (x and z in blocks), its eyes above
    /// the land.
    fn play_app(patch: Patch, budget: usize, at: Vec2) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<crate::render::block_light::BlockMaterial>()
            .init_asset::<crate::render::block_light::WaterMaterial>()
            .init_asset::<crate::render::flat_world::OutOfDepthMaterial>()
            .init_asset::<Image>()
            .init_resource::<AssetLookup>()
            .init_state::<AppState>()
            .insert_resource(ChunkDrawBudget {
                chunks: budget,
                time: Duration::MAX,
            })
            .insert_resource(patch)
            .add_plugins(FlatWorldPlugin::<Patch>::shown_in(AppState::InGame));
        app.world_mut().spawn((
            Camera3d::default(),
            edge_fog(SKY),
            Transform::from_xyz(at.x, 1.62, at.y),
        ));
        app.update();
        app
    }

    fn enter_play(app: &mut App) {
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
    }

    /// Where the fog of the camera begins and where it is whole.
    fn fog(app: &mut App) -> Option<(f32, f32)> {
        let mut fogs = app
            .world_mut()
            .query_filtered::<&DistanceFog, With<EdgeFog>>();
        fogs.iter(app.world())
            .next()
            .and_then(|fog| match fog.falloff {
                FogFalloff::Linear { start, end } => Some((start, end)),
                _ => None,
            })
    }

    #[test]
    fn the_fog_of_play_has_the_colour_of_the_sky() {
        // game-mechanics/WORLD.md, Distance fog: the fog is always the colour
        // of the sky, so the land fades into the sky.
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default()))
            .init_state::<AppState>()
            .add_plugins(FlatWorldPlugin::<Patch>::shown_in(AppState::InGame));
        app.world_mut().spawn((Camera3d::default(), LocalPlayer));
        let mut cameras = app
            .world_mut()
            .query_filtered::<(&Camera, &DistanceFog), (With<LocalPlayer>, With<EdgeFog>)>();
        let found: Vec<_> = cameras
            .iter(app.world())
            .map(|(camera, fog)| (camera.clear_color, fog.color))
            .collect();
        assert_eq!(found.len(), 1, "the player's camera has the fog of play");
        let (sky, fog) = found[0];
        assert!(
            matches!(sky, ClearColorConfig::Custom(sky) if sky == fog),
            "the fog {fog:?} is not the sky {sky:?}"
        );
    }

    #[test]
    fn the_edge_of_the_shown_land_is_found_at_every_view_distance() {
        // The sides of the view distances, 3 to 25 chunks
        // (game-mechanics/WORLD.md, Simulation distance).
        for half in 1..=12 {
            // At the corner of the middle chunk, the nearest edge of the
            // square lies `half` whole chunks away.
            let shown: HashSet<IVec2> = Patch::square(half).chunks.into_iter().collect();
            let edge = half as f32 * CHUNK_WIDTH;
            let found = distance_to_edge(Vec2::ZERO, |chunk| shown.contains(&chunk));
            assert!(
                (found - edge).abs() < 1e-3,
                "at a view distance of {half} rings the edge is found {found} blocks away, not {edge}"
            );
        }
    }

    // The fog of the camera in play, for three of the twelve view distances:
    // drawing the widest takes seconds, and the edge itself is checked at
    // every view distance above.
    #[test]
    fn in_play_the_fog_is_whole_at_the_edge_of_the_shown_land() {
        for half in [1, 2, 4] {
            let mut app = play_app(Patch::square(half), 1000, Vec2::ZERO);
            enter_play(&mut app);
            let edge = half as f32 * CHUNK_WIDTH;
            let found = fog(&mut app);
            assert!(
                matches!(found, Some((_, end)) if (end - edge).abs() < 1e-3),
                "at a view distance of {half} rings the fog is {found:?}, the edge {edge} blocks away"
            );
        }
    }

    #[test]
    fn while_chunks_are_still_drawn_the_fog_is_whole_before_the_first_missing_one() {
        // One chunk a frame, so the view fills over many frames.
        let mut app = play_app(Patch::default(), 1, Vec2::new(3.0, 11.0));
        enter_play(&mut app);
        app.world_mut().insert_resource(Patch::square(3));
        let full = Patch::square(3).chunks.len();
        let mut frames = 0;
        loop {
            app.update();
            frames += 1;
            let drawn: HashSet<IVec2> = app
                .world()
                .resource::<DrawnChunks<Patch>>()
                .chunks()
                .collect();
            let edge = reference_distance(Vec2::new(3.0, 11.0), &drawn, 4);
            let found = fog(&mut app);
            assert!(
                matches!(found, Some((_, end)) if end <= edge.max(NEAREST_END) + 1e-3),
                "after {frames} frames with {} chunks drawn the fog is {found:?}, the first missing chunk {edge} blocks away",
                drawn.len()
            );
            if drawn.len() == full || frames > 2 * full {
                break;
            }
        }
        assert!(frames > 1, "the chunks were drawn over several frames");
    }

    #[test]
    fn the_sky_of_play_lies_beyond_the_farthest_fog_and_casts_no_shadow() {
        // The sky is drawn as the land is, so where the fog is whole the land
        // looks exactly as the sky (game-mechanics/WORLD.md, Distance fog).
        let mut app = play_app(Patch::square(2), 1000, Vec2::ZERO);
        enter_play(&mut app);
        app.update();
        let mut domes = app
            .world_mut()
            .query_filtered::<(&ChildOf, &SkyDome, Has<NotShadowCaster>), Without<EdgeFog>>();
        let found: Vec<_> = domes
            .iter(app.world())
            .map(|(parent, dome, no_shadow)| (parent.parent(), dome.0, no_shadow))
            .collect();
        let mut cameras = app.world_mut().query_filtered::<Entity, With<EdgeFog>>();
        let camera = cameras.iter(app.world()).next();
        assert_eq!(found.len(), 1, "one sky for the camera of play");
        let (parent, radius, no_shadow) = found[0];
        assert_eq!(Some(parent), camera, "the sky goes with the camera");
        let farthest_fog = (RINGS_LOOKED_AT + 1) as f32 * CHUNK_WIDTH;
        assert!(
            radius > farthest_fog,
            "the sky at {radius} blocks lies beyond the fog"
        );
        assert!(no_shadow, "the sky casts no shadow");
    }

    #[test]
    fn a_camera_without_the_edge_fog_keeps_its_own_fog() {
        // As the main menu's camera, whose haze is its own.
        let mut app = play_app(Patch::square(2), 1000, Vec2::ZERO);
        let own = FogFalloff::Linear {
            start: 64.0,
            end: 112.0,
        };
        let camera = app
            .world_mut()
            .spawn((
                Camera3d::default(),
                DistanceFog {
                    color: SKY,
                    falloff: own.clone(),
                    ..default()
                },
                Transform::default(),
            ))
            .id();
        enter_play(&mut app);
        app.update();
        let kept = app
            .world()
            .get::<DistanceFog>(camera)
            .map(|fog| fog.falloff.clone());
        assert!(
            matches!(kept, Some(FogFalloff::Linear { start, end }) if start == 64.0 && end == 112.0),
            "{kept:?}"
        );
    }
}

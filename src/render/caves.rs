//! The faces of caves that no eye on the surface can see (issue #719).
//!
//! When a chunk is drawn, the places that sight from the open sky can reach
//! are worked out for the chunk and the blocks around it: every place above
//! the highest block that cannot be seen through in its column, and every
//! place that can be seen through and joins such a place across the sides
//! of blocks. A face that looks into a place sight cannot reach belongs to
//! a cave closed to the sky there; its faces are drawn as pieces of their
//! own, which are hidden while the eye of the camera of play stands in the
//! open, with nothing that cannot be seen through above it. In a cave, under
//! an overhang and at a cave opening the eye is under cover or the cave is
//! open to the sky, so the world looks as before.

use std::collections::VecDeque;

use bevy::prelude::*;

use super::flat_world::{CHUNK_SIDE, DrawnWorld};
use super::view_fog::EdgeFog;

/// How many blocks beyond each side of a chunk sight from the sky is
/// followed: a cave whose way to the sky leaves the chunk and this many
/// blocks around it counts as closed. Placeholder number; no spec sets it.
const REACH_AROUND: i32 = 8;

/// Which places of a chunk and the blocks around it sight from the open sky
/// can reach.
pub(super) struct SkyReach {
    /// The lowest corner of the box.
    min: IVec3,
    /// The size of the box.
    size: IVec3,
    /// For each place of the box, x fastest, then z, then y: whether sight
    /// from the sky reaches it.
    reached: Vec<bool>,
}

impl SkyReach {
    /// The places of `chunk` of `world` and the blocks around it that sight
    /// from the open sky reaches. `None` where the box would leave the range
    /// of block coordinates.
    pub(super) fn of(world: &impl DrawnWorld, chunk: IVec2) -> Option<Self> {
        let corner = chunk.checked_mul(IVec2::splat(CHUNK_SIDE))?;
        let low = corner.checked_sub(IVec2::splat(REACH_AROUND))?;
        let high = corner.checked_add(IVec2::splat(CHUNK_SIDE + REACH_AROUND - 1))?;
        let first = low.div_euclid(IVec2::splat(CHUNK_SIDE));
        let last = high.div_euclid(IVec2::splat(CHUNK_SIDE));
        // One level above the highest block of every chunk the box touches
        // is open sky.
        let top = (first.y..=last.y)
            .flat_map(|z| (first.x..=last.x).map(move |x| IVec2::new(x, z)))
            .map(|chunk| world.chunk_highest(chunk))
            .max()?
            .checked_add(1)?;
        let lowest = world.lowest_level().max(0);
        if top < lowest {
            return None;
        }
        let min = IVec3::new(low.x, lowest, low.y);
        let max = IVec3::new(high.x, top, high.y);
        let size = max - min + IVec3::ONE;
        let (sx, sy, sz) = (size.x as usize, size.y as usize, size.z as usize);
        let layer = sx * sz;
        let mut passable = Vec::with_capacity(layer * sy);
        world.each_cell(min, max, |cell| {
            passable.push(!(cell.solid && !cell.see_through));
        });
        if passable.len() != layer * sy {
            return None;
        }
        // In each column, every place above its highest block that cannot
        // be seen through is open sky.
        let mut reached = vec![false; layer * sy];
        let mut height = vec![0usize; layer];
        for (column, height) in height.iter_mut().enumerate() {
            let mut y = sy;
            while y > 0 && passable[(y - 1) * layer + column] {
                y -= 1;
                reached[y * layer + column] = true;
            }
            *height = y;
        }
        // From the open sky, sight goes sideways and down into every place
        // that can be seen through: it starts beside each column at the
        // levels where a lower neighbour column is open.
        let mut queue = VecDeque::new();
        for z in 0..sz {
            for x in 0..sx {
                let column = z * sx + x;
                let mut highest_beside = height[column];
                for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let (nx, nz) = (x as i64 + dx, z as i64 + dz);
                    if (0..sx as i64).contains(&nx) && (0..sz as i64).contains(&nz) {
                        highest_beside = highest_beside.max(height[nz as usize * sx + nx as usize]);
                    }
                }
                for y in height[column]..highest_beside {
                    queue.push_back(y * layer + column);
                }
            }
        }
        while let Some(at) = queue.pop_front() {
            let (y, column) = (at / layer, at % layer);
            let (z, x) = (column / sx, column % sx);
            let mut beside = [None; 6];
            if x > 0 {
                beside[0] = Some(at - 1);
            }
            if x + 1 < sx {
                beside[1] = Some(at + 1);
            }
            if z > 0 {
                beside[2] = Some(at - sx);
            }
            if z + 1 < sz {
                beside[3] = Some(at + sx);
            }
            if y > 0 {
                beside[4] = Some(at - layer);
            }
            if y + 1 < sy {
                beside[5] = Some(at + layer);
            }
            for next in beside.into_iter().flatten() {
                if passable[next] && !reached[next] {
                    reached[next] = true;
                    queue.push_back(next);
                }
            }
        }
        Some(Self { min, size, reached })
    }

    /// Whether sight from the open sky reaches `pos`. A place outside the
    /// box counts as reached: nothing is known of it.
    pub(super) fn reaches(&self, pos: IVec3) -> bool {
        let at = pos.as_i64vec3() - self.min.as_i64vec3();
        let size = self.size.as_i64vec3();
        if at.cmplt(bevy::math::I64Vec3::ZERO).any() || at.cmpge(size).any() {
            return true;
        }
        let index = (at.y * size.z + at.z) * size.x + at.x;
        usize::try_from(index)
            .ok()
            .and_then(|index| self.reached.get(index))
            .is_none_or(|reached| *reached)
    }

    /// A number for which places of `chunk` sight reaches: two drawings of
    /// a chunk with the same number hide the same faces, so a change that
    /// keeps it can be drawn in part.
    pub(super) fn mark(&self, chunk: IVec2) -> u64 {
        let mut mark: u64 = 0xcbf2_9ce4_8422_2325;
        let Some(corner) = chunk.checked_mul(IVec2::splat(CHUNK_SIDE)) else {
            return mark;
        };
        for y in self.min.y..self.min.y + self.size.y {
            for z in corner.y..corner.y.saturating_add(CHUNK_SIDE) {
                for x in corner.x..corner.x.saturating_add(CHUNK_SIDE) {
                    let reached = self.reaches(IVec3::new(x, y, z));
                    mark = (mark ^ u64::from(reached)).wrapping_mul(0x0000_0100_0000_01b3);
                }
            }
        }
        mark
    }
}

/// A mesh of the faces of a cave closed to the sky (issue #719).
#[derive(Component)]
pub(super) struct CaveLayer;

/// Whether the faces of caves closed to the sky are shown: while the eye
/// of the camera of play is under cover, or no such camera is there.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CavesShown(pub(super) bool);

impl Default for CavesShown {
    fn default() -> Self {
        Self(true)
    }
}

/// Whether a block that cannot be seen through lies above the eye at
/// `eye`, in its column: then the eye is under ground, in a cave or under
/// a roof or a crown of leaves, and may look into caves.
pub(super) fn under_cover(world: &impl DrawnWorld, eye: Vec3) -> bool {
    if !eye.is_finite() {
        return true;
    }
    let pos = eye.floor().as_ivec3();
    (pos.y.saturating_add(1)..=world.highest_level()).any(|y| {
        let cell = world.cell(IVec3::new(pos.x, y, pos.z));
        cell.solid && !cell.see_through
    })
}

/// Shows the faces of caves closed to the sky while the eye of the camera
/// of play is under cover, and hides them while it stands in the open.
pub(super) fn hide_caves_in_the_open<W: DrawnWorld>(
    shown: Option<Res<W>>,
    cameras: Query<&Transform, With<EdgeFog>>,
    mut caves_shown: ResMut<CavesShown>,
    mut caves: Query<&mut Visibility, With<CaveLayer>>,
) {
    let wanted = match (shown.as_deref(), cameras.iter().next()) {
        (Some(world), Some(camera)) => {
            !world.hides_caves() || under_cover(world, camera.translation)
        }
        _ => true,
    };
    if caves_shown.0 == wanted {
        return;
    }
    caves_shown.0 = wanted;
    let visibility = if wanted {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut cave in &mut caves {
        cave.set_if_neq(visibility);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::AppState;
    use crate::assets::lookup::AssetLookup;
    use crate::render::flat_world::{
        Cell, ChunkDrawBudget, FlatWorldPlugin, OutOfDepthMaterial, chunk_faces,
    };
    use crate::render::view_fog::edge_fog;
    use bevy::state::app::StatesPlugin;
    use std::time::Duration;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// Stone from level 0 to 9 over one chunk and the blocks around it,
    /// with a closed pocket of air, a pit open to the sky with a tunnel off
    /// its bottom, and a pond of water whose bottom opens into a hollow.
    #[derive(Resource, Default)]
    struct Ground;

    impl Ground {
        const POCKET: IVec3 = IVec3::new(4, 3, 4);
        const PIT_TOP: IVec3 = IVec3::new(10, 9, 10);
        const TUNNEL_END: IVec3 = IVec3::new(13, 5, 10);
        const HOLLOW: IVec3 = IVec3::new(4, 6, 12);

        fn air(pos: IVec3) -> bool {
            let pocket = pos == Self::POCKET || pos == Self::POCKET + IVec3::X;
            let pit = pos.x == 10 && pos.z == 10 && (5..=9).contains(&pos.y);
            let tunnel = pos.y == 5 && pos.z == 10 && (10..=13).contains(&pos.x);
            pocket || pit || tunnel || pos == Self::HOLLOW
        }
    }

    impl DrawnWorld for Ground {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn width(&self) -> i32 {
            CHUNK_SIDE
        }

        fn highest_level(&self) -> i32 {
            9
        }

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            if !(0..=9).contains(&pos.y) || Self::air(pos) {
                return None;
            }
            if pos.x == 4 && pos.z == 12 && (7..=9).contains(&pos.y) {
                return Some("wanderlands:water");
            }
            Some("wanderlands:stone")
        }

        fn see_through(&self, pos: IVec3) -> bool {
            self.block_id(pos) == Some("wanderlands:water")
        }

        fn hides_caves(&self) -> bool {
            true
        }

        fn cell(&self, pos: IVec3) -> Cell<'_> {
            match self.block_id(pos) {
                None => Cell::default(),
                Some(id) => Cell {
                    solid: true,
                    id: Some(id),
                    see_through: self.see_through(pos),
                    level: None,
                },
            }
        }
    }

    /// Whether sight from the sky reaches `pos` of the ground; `None` if no
    /// box could be made.
    fn reaches(pos: IVec3) -> Option<bool> {
        SkyReach::of(&Ground, IVec2::ZERO).map(|reach| reach.reaches(pos))
    }

    #[test]
    fn sight_from_the_sky_does_not_reach_a_closed_pocket() {
        assert_eq!(reaches(Ground::POCKET), Some(false));
        assert_eq!(reaches(Ground::POCKET + IVec3::X), Some(false));
    }

    #[test]
    fn sight_from_the_sky_reaches_down_a_pit_and_along_its_tunnel() {
        assert_eq!(reaches(Ground::PIT_TOP + IVec3::Y), Some(true), "the sky");
        assert_eq!(
            reaches(IVec3::new(10, 5, 10)),
            Some(true),
            "the bottom of the pit"
        );
        assert_eq!(reaches(Ground::TUNNEL_END), Some(true), "the tunnel");
    }

    #[test]
    fn sight_from_the_sky_passes_through_water() {
        assert_eq!(reaches(Ground::HOLLOW), Some(true), "under the pond");
    }

    /// Whether the face of the block at `block` towards `normal` is drawn,
    /// and if so whether it is drawn as a face of a closed cave.
    fn drawn_deep(block: IVec3, normal: IVec3) -> Option<bool> {
        let faces = chunk_faces(&Ground, IVec2::ZERO);
        faces.iter().find_map(|(look, kind)| {
            (0..kind.positions.len() / 4)
                .any(|quad| {
                    kind.normals[quad * 4] == normal.as_vec3().to_array()
                        && face_block(&kind.positions[quad * 4..quad * 4 + 4], normal) == block
                })
                .then_some(look.deep)
        })
    }

    /// The block a face with these corners and outward direction belongs to.
    fn face_block(corners: &[[f32; 3]], normal: IVec3) -> IVec3 {
        let low = corners
            .iter()
            .map(|corner| Vec3::from_array(*corner))
            .reduce(Vec3::min)
            .unwrap_or(Vec3::ZERO);
        // The face lies on the side of its block towards `normal`.
        let side = normal.max(IVec3::ZERO).as_vec3();
        (low - side).round().as_ivec3()
    }

    #[test]
    fn the_faces_of_a_closed_cave_are_drawn_as_pieces_of_their_own() {
        // Issue #719: the walls of a pocket no sight from the sky reaches
        // are a cave's; the walls of an open pit and the ground are not.
        let wall = Ground::POCKET - IVec3::X;
        assert_eq!(drawn_deep(wall, IVec3::X), Some(true), "the pocket's wall");
        let pit_wall = IVec3::new(9, 7, 10);
        assert_eq!(
            drawn_deep(pit_wall, IVec3::X),
            Some(false),
            "the pit's wall"
        );
        assert_eq!(
            drawn_deep(IVec3::new(2, 9, 2), IVec3::Y),
            Some(false),
            "the top of the ground"
        );
    }

    /// An app in play that draws the ground, with its camera of play at
    /// `eye`.
    fn ground_app(eye: Vec3) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<crate::render::block_light::BlockMaterial>()
            .init_asset::<OutOfDepthMaterial>()
            .init_asset::<Image>()
            .init_resource::<AssetLookup>()
            .init_state::<AppState>()
            .insert_resource(ChunkDrawBudget {
                chunks: 1000,
                time: Duration::MAX,
            })
            .init_resource::<Ground>()
            .add_plugins(FlatWorldPlugin::<Ground>::shown_in(AppState::InGame));
        app.world_mut().spawn((
            Camera3d::default(),
            edge_fog(Color::WHITE),
            Transform::from_translation(eye),
        ));
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.update();
        app.update();
        app
    }

    /// The visibility of every mesh of closed caves.
    fn caves(app: &mut App) -> Vec<Visibility> {
        let mut caves = app
            .world_mut()
            .query_filtered::<&Visibility, With<CaveLayer>>();
        caves.iter(app.world()).copied().collect()
    }

    /// Moves the camera of play to `eye` and lets one frame pass.
    fn move_eye(app: &mut App, eye: Vec3) {
        let mut cameras = app
            .world_mut()
            .query_filtered::<&mut Transform, With<EdgeFog>>();
        for mut transform in cameras.iter_mut(app.world_mut()) {
            transform.translation = eye;
        }
        app.update();
    }

    #[test]
    fn closed_caves_are_hidden_while_the_eye_is_in_the_open() {
        // Issue #719: standing on the surface the caves under it are not
        // drawn; in a cave they are.
        let open = Vec3::new(2.5, 11.6, 2.5);
        let mut app = ground_app(open);
        let seen = caves(&mut app);
        assert!(!seen.is_empty(), "the ground has a closed cave");
        assert!(
            seen.iter().all(|v| *v == Visibility::Hidden),
            "in the open: {seen:?}"
        );
        move_eye(&mut app, Ground::POCKET.as_vec3() + Vec3::splat(0.5));
        let inside = caves(&mut app);
        assert!(
            inside.iter().all(|v| *v != Visibility::Hidden),
            "in the cave: {inside:?}"
        );
        move_eye(&mut app, open);
        let again = caves(&mut app);
        assert!(
            again.iter().all(|v| *v == Visibility::Hidden),
            "in the open again: {again:?}"
        );
    }

    #[test]
    fn a_roof_over_the_eye_puts_it_under_cover() {
        let eye = |pos: IVec3| pos.as_vec3() + Vec3::splat(0.5);
        assert!(under_cover(&Ground, eye(Ground::POCKET)), "in the pocket");
        assert!(
            !under_cover(&Ground, eye(IVec3::new(2, 11, 2))),
            "in the open"
        );
        assert!(
            !under_cover(&Ground, eye(IVec3::new(10, 6, 10))),
            "at the bottom of the open pit"
        );
    }
}

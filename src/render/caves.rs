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

use super::chunk_light::{box_around, lies_around, place_mark};
use super::flat_world::DrawnWorld;
use super::view_fog::EdgeFog;
use crate::faces::FACES;

/// How many blocks beyond each side of a chunk sight from the sky is
/// followed: a cave whose way to the sky leaves the chunk and this many
/// blocks around it counts as closed. Placeholder number; no spec sets it.
const REACH_AROUND: i32 = 8;

/// Whether what sight from the sky reaches is worked out for `chunk` from the
/// block at `pos`, among others: whether it lies in the chunk or at most
/// [`REACH_AROUND`] blocks beside it.
pub(super) fn looks_at(chunk: IVec2, pos: IVec3) -> bool {
    lies_around(chunk, pos, REACH_AROUND)
}

/// Which places of a chunk and the blocks around it sight from the open sky
/// can reach.
#[derive(Clone)]
pub(super) struct SkyReach {
    chunk: IVec2,
    /// The lowest corner of the box.
    min: IVec3,
    /// The size of the box.
    size: IVec3,
    /// For each place of the box, x fastest, then z, then y: whether sight
    /// from the sky reaches it.
    reached: Vec<bool>,
    /// A number for the places of the chunk that sight does not reach.
    mark: u64,
}

/// Whether sight passes through the place at `pos`.
fn is_passable(world: &impl DrawnWorld, pos: IVec3) -> bool {
    let cell = world.cell(pos);
    !cell.solid || cell.see_through
}

impl SkyReach {
    /// The places of `chunk` of `world` and the blocks around it that sight
    /// from the open sky reaches. `None` where the box would leave the range
    /// of block coordinates.
    pub(super) fn of(world: &impl DrawnWorld, chunk: IVec2) -> Option<Self> {
        let (min, max) = box_around(world, chunk, REACH_AROUND)?;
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
        let mut sky = Self {
            chunk,
            min,
            size,
            reached,
            mark: 0,
        };
        sky.mark = sky.marked();
        Some(sky)
    }

    /// What sight reaches after the blocks at `places` changed, worked out
    /// from what it reached before, and whether it now reaches another place
    /// the faces of the chunk look into than those: the same as
    /// [`SkyReach::of`] finds in the whole box. `None` where the change may
    /// reach further than can be told from the blocks around it.
    pub(super) fn after(
        mut self,
        world: &impl DrawnWorld,
        places: &[IVec3],
    ) -> Option<(Self, bool)> {
        let (mut closed, mut opened) = (Vec::new(), Vec::new());
        for &pos in places {
            let at = self.index(pos)?;
            match (is_passable(world, pos), self.reached[at]) {
                (true, false) => opened.push(pos),
                (false, true) => closed.push(pos),
                _ => {}
            }
        }
        match closed.as_slice() {
            [] => {}
            &[pos] => {
                self.flip(pos);
                if !self.joined_around(world, pos) {
                    return None;
                }
            }
            _ => return None,
        }
        let mut others = false;
        for pos in opened {
            let mut queue = VecDeque::new();
            if FACES.iter().any(|face| self.reaches_through(pos + face)) {
                queue.push_back(pos);
            }
            while let Some(pos) = queue.pop_front() {
                if self.index(pos).is_none_or(|at| self.reached[at]) {
                    continue;
                }
                self.flip(pos);
                others |= lies_around(self.chunk, pos, 1) && !places.contains(&pos);
                let beside = FACES.iter().map(|face| pos + face);
                queue.extend(beside.filter(|pos| is_passable(world, *pos)));
            }
        }
        Some((self, others))
    }

    /// Whether `other`, of the same chunk, reaches the same places the faces
    /// of the chunk look into, but for `places`.
    pub(super) fn is_as(&self, other: &Self, places: &[IVec3]) -> bool {
        (self.min, self.size) == (other.min, other.size)
            && self
                .reached
                .iter()
                .zip(&other.reached)
                .enumerate()
                .filter(|(_, (now, before))| now != before)
                .map(|(at, _)| self.place(at))
                .all(|pos| !lies_around(self.chunk, pos, 1) || places.contains(&pos))
    }

    /// The index of the place `pos` of the box.
    fn index(&self, pos: IVec3) -> Option<usize> {
        let at = pos.as_i64vec3() - self.min.as_i64vec3();
        let size = self.size.as_i64vec3();
        if at.cmplt(bevy::math::I64Vec3::ZERO).any() || at.cmpge(size).any() {
            return None;
        }
        usize::try_from((at.y * size.z + at.z) * size.x + at.x)
            .ok()
            .filter(|at| *at < self.reached.len())
    }

    /// The place with the index `at` of the box.
    fn place(&self, at: usize) -> IVec3 {
        let (sx, layer) = (self.size.x as usize, (self.size.x * self.size.z) as usize);
        let (y, column) = (at / layer, at % layer);
        self.min + IVec3::new((column % sx) as i32, y as i32, (column / sx) as i32)
    }

    /// Whether sight comes from the place `pos` into those beside it: it
    /// reaches it, or it is the sky above the box.
    fn reaches_through(&self, pos: IVec3) -> bool {
        match self.index(pos) {
            Some(at) => self.reached[at],
            None => {
                let top = self.min.y + self.size.y;
                pos.y >= top && self.index(IVec3::new(pos.x, top - 1, pos.z)).is_some()
            }
        }
    }

    /// Whether the places sight reaches beside `pos`, which it no longer
    /// passes, are joined through places around `pos` that it still passes:
    /// then every way that led through `pos` leads around it.
    fn joined_around(&self, world: &impl DrawnWorld, pos: IVec3) -> bool {
        let open = |at: IVec3| self.reaches_through(at) && is_passable(world, at);
        let beside: Vec<IVec3> = FACES
            .iter()
            .map(|face| pos + face)
            .filter(|at| open(*at))
            .collect();
        let Some(&first) = beside.first() else {
            return true;
        };
        let mut seen = vec![first];
        let mut next = 0;
        while let Some(&at) = seen.get(next) {
            next += 1;
            for to in FACES.iter().map(|face| at + face) {
                let near = (to - pos).abs().max_element() <= 1;
                if near && to != pos && !seen.contains(&to) && open(to) {
                    seen.push(to);
                }
            }
        }
        beside.iter().all(|at| seen.contains(at))
    }

    /// Notes that sight now reaches the place `pos` of the box, or no longer
    /// does.
    fn flip(&mut self, pos: IVec3) {
        if let Some(at) = self.index(pos) {
            self.reached[at] = !self.reached[at];
            if lies_around(self.chunk, pos, 0) {
                self.mark ^= place_mark(pos);
            }
        }
    }

    /// Whether sight from the open sky reaches `pos`. A place outside the
    /// box counts as reached: nothing is known of it.
    pub(super) fn reaches(&self, pos: IVec3) -> bool {
        self.index(pos).is_none_or(|at| self.reached[at])
    }

    /// A number for which places of the chunk sight reaches: two drawings of
    /// a chunk with the same number hide the same faces, so a change that
    /// keeps it can be drawn in part.
    pub(super) fn mark(&self) -> u64 {
        self.mark
    }

    /// [`SkyReach::mark`], worked out from every place.
    fn marked(&self) -> u64 {
        self.reached
            .iter()
            .enumerate()
            .filter(|(_, reached)| !**reached)
            .map(|(at, _)| self.place(at))
            .filter(|pos| lies_around(self.chunk, *pos, 0))
            .fold(0, |mark, pos| mark ^ place_mark(pos))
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
    use crate::light::world::{Cell, LitWorld};
    use crate::render::flat_world::CHUNK_SIDE;
    use crate::render::flat_world::{
        ChunkDrawBudget, FlatWorldPlugin, OutOfDepthMaterial, chunk_faces,
    };
    use crate::render::view_fog::edge_fog;
    use bevy::state::app::StatesPlugin;
    use std::time::Duration;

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

    impl LitWorld for Ground {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn highest_level(&self) -> i32 {
            9
        }

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            if !(0..=9).contains(&pos.y) || Self::air(pos) {
                return None;
            }
            if pos.x == 4 && pos.z == 12 && (7..=9).contains(&pos.y) {
                return Some("wanderlands:fluid:water");
            }
            Some("wanderlands:block:stone")
        }

        fn see_through(&self, pos: IVec3) -> bool {
            self.block_id(pos) == Some("wanderlands:fluid:water")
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

    impl DrawnWorld for Ground {
        fn width(&self) -> i32 {
            CHUNK_SIDE
        }

        fn hides_caves(&self) -> bool {
            true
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
                    kind.normal_at(quad * 4) == normal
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
            .init_asset::<crate::render::block_light::WaterMaterial>()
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

    /// Stone with places taken out, for one chunk and the blocks around it.
    #[derive(Resource, Default)]
    struct Dug(std::collections::HashSet<IVec3>);

    impl LitWorld for Dug {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.block_id(pos).is_some()
        }

        fn highest_level(&self) -> i32 {
            5
        }

        fn block_id(&self, pos: IVec3) -> Option<&str> {
            let stone = (0..=5).contains(&pos.y) && !self.0.contains(&pos);
            stone.then_some("wanderlands:block:stone")
        }
    }

    impl DrawnWorld for Dug {
        fn width(&self) -> i32 {
            CHUNK_SIDE
        }

        fn hides_caves(&self) -> bool {
            true
        }
    }

    #[test]
    fn sight_followed_through_changes_reaches_what_it_reaches_worked_out_anew() {
        let mut world = Dug::default();
        let mut draws = crate::worldgen::seed::SplitMix64(719);
        let mut draw = |below: u64| (draws.next_u64() % below) as i32;
        let mut sky = SkyReach::of(&world, IVec2::ZERO);
        let mut followed = 0;
        for step in 0..200 {
            // A few places near the chunk's corner, inside it and beside it.
            let places: Vec<IVec3> = (0..=draw(2))
                .map(|_| IVec3::new(draw(6) - 3, draw(6), draw(6) - 3))
                .collect();
            for pos in &places {
                if !world.0.remove(pos) {
                    world.0.insert(*pos);
                }
            }
            let anew = SkyReach::of(&world, IVec2::ZERO);
            let (Some(before), Some(anew)) = (sky.take(), anew) else {
                unreachable!("the box lies in the world");
            };
            let same = anew.is_as(&before, &places);
            if let Some((now, others)) = before.after(&world, &places) {
                followed += 1;
                assert!(now.reached == anew.reached, "step {step}: {places:?}");
                assert_eq!(now.mark, anew.mark, "step {step}: the number");
                assert_eq!(others, !same, "step {step}: whether others changed");
            }
            sky = Some(anew);
        }
        assert!(followed > 100, "most changes can be followed: {followed}");
    }
}

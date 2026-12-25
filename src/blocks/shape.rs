//! The shape of each block within its square (`specification/BLOCKS.md`, Shape
//! and collision; `game-mechanics/BLOCKS.md`, Blocks: shapes). The block
//! highlight goes around it (`specification/CONTROLS.md`, Block highlight and
//! crosshair; issue #937): a block kind gives its shape here, and the
//! highlight needs nothing else to follow it.

use bevy::math::{IVec3, Vec3};

use crate::blocks::access::BlockAccess;
use crate::blocks::breaking::block_face_texture;
use crate::blocks::def::Face;
use crate::blocks::family::{Family, family};
use crate::blocks::kinds::bed::{self, BED};
use crate::blocks::kinds::chest::{self, CHEST_ID};
use crate::blocks::kinds::door::{self, Door};
use crate::blocks::kinds::fence::{self, FENCE_ID, GateState, Joins, Neighbour};
use crate::blocks::kinds::snow;
use crate::blocks::kinds::stairs::{self, Facing, Stairs};
use crate::blocks::kinds::torch::{self, Mount};
use crate::blocks::state::BlockStates;
use crate::player::ground::Collision;
use crate::world::block_kinds::collision_of;

/// The shape of a block. Places are counted from the lowest corner of the
/// block's square, in blocks.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// It fills its whole square.
    Full,
    /// These boxes together, each from its lowest corner to its highest. They
    /// may touch or overlap, and reach into the square beside, as a door's
    /// panel does.
    Boxes(Vec<(Vec3, Vec3)>),
    /// The torch's thin stick, set as the mount says
    /// ([`torch::shape_corner`]).
    Stick(Mount),
    /// The picture with this logical name on two upright faces that cross in
    /// the middle of the square; only its drawn parts are the shape.
    Crossed(String),
}

/// The shape of a block of the kind `id` in the states `states`, on its own.
pub fn shape_in(id: &str, states: &BlockStates) -> Shape {
    // Every family is named, so that a new one has to say its shape.
    match family(id) {
        Family::Plant(_) => {
            block_face_texture(id, states, Face::Side).map_or(Shape::Full, Shape::Crossed)
        }
        Family::Torch => torch::mount_of(states).map_or(Shape::Full, Shape::Stick),
        Family::Door => Shape::Boxes(vec![Door::from_states(states).panel()]),
        Family::Snow => {
            let height = snow::height(snow::layers(states));
            Shape::Boxes(vec![(Vec3::ZERO, Vec3::new(1.0, height, 1.0))])
        }
        Family::Fence(_)
        | Family::Bed
        | Family::Chest
        | Family::WoodenStairs
        | Family::StoneStairs => Shape::Boxes(boxes(id, states, Joins::default())),
        Family::Table(_)
        | Family::Stone(_)
        | Family::Furnace
        | Family::Glass
        | Family::SnowBlock
        | Family::Wood(_)
        | Family::Leaves
        | Family::Bedrock
        | Family::Cloud
        | Family::Water
        | Family::Lava
        | Family::Fire
        | Family::Air
        | Family::Other => Shape::Full,
    }
}

/// Whether a block of the kind `id` is drawn as the boxes it is built of
/// ([`boxes_at`]): the fence, the fence gate, stairs, the bed and the chest.
pub fn is_built_of_boxes(id: &str) -> bool {
    id == FENCE_ID
        || id == fence::FENCE_GATE_ID
        || id == Stairs::WOODEN_ID
        || id == Stairs::STONE_ID
        || id == BED.id
        || id == CHEST_ID
}

/// The boxes a block of the kind `id` in the states `states` is built of,
/// where a fence in its place would join on the sides `joins`; none for a
/// kind that is not built of boxes ([`is_built_of_boxes`]).
pub fn boxes(id: &str, states: &BlockStates, joins: Joins) -> Vec<(Vec3, Vec3)> {
    match family(id) {
        Family::Fence(def) if def.id == FENCE_ID => fence::fence_boxes(joins),
        Family::Fence(_) => fence::gate_boxes(
            fence::gate_runs_along_z(joins),
            GateState::from_states(states),
        ),
        Family::WoodenStairs | Family::StoneStairs => {
            stairs::boxes(Facing::from_states(states)).to_vec()
        }
        // Each of the bed's two squares holds its half of the bed.
        Family::Bed => vec![(Vec3::ZERO, Vec3::new(1.0, BED.model_height, 1.0))],
        Family::Chest => vec![chest::box_in(states)],
        _ => Vec::new(),
    }
}

/// The boxes the block at `pos` is built of, as [`boxes`], with a fence
/// joined to the blocks beside it.
pub fn boxes_at(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> Vec<(Vec3, Vec3)> {
    let Some(id) = world.block_id(pos) else {
        return Vec::new();
    };
    let joins = if matches!(family(id), Family::Fence(_)) {
        fence::joins_at(pos.x, pos.y, pos.z, |x, y, z| {
            neighbour(world.block_id(IVec3::new(x, y, z)))
        })
    } else {
        Joins::default()
    };
    boxes(id, &world.block_states(pos), joins)
}

/// What a block of the kind `id`, `None` for air, is to a fence beside it. A
/// fence joins to no door and no chest, which count as not solid here
/// (`specification/BLOCKS.md`, Fence).
fn neighbour(id: Option<&str>) -> Neighbour {
    match id {
        Some(FENCE_ID) => Neighbour::Fence,
        Some(door::ID | CHEST_ID) => Neighbour::NotSolid,
        Some(id) if collision_of(id) != Collision::Passable => Neighbour::Solid,
        _ => Neighbour::NotSolid,
    }
}

/// The shape of the block at `pos`: as [`shape_in`], a door's panel over both
/// of the door's blocks, a large chest's box over both of its halves and a
/// bed's over both of its squares, whichever of them is at `pos`, and a fence
/// joined to the blocks beside it.
pub fn shape_at(world: &(impl BlockAccess + ?Sized), pos: IVec3) -> Shape {
    if let Some((low, high)) = door::panel_at(world, pos) {
        let square = pos.as_vec3();
        return Shape::Boxes(vec![(low - square, high - square)]);
    }
    if let Some(whole) = chest::whole_box(world, pos).or_else(|| bed::whole_box(world, pos)) {
        return Shape::Boxes(vec![whole]);
    }
    if world.block_id(pos).is_some_and(is_built_of_boxes) {
        return Shape::Boxes(boxes_at(world, pos));
    }
    world
        .block_id(pos)
        .map_or(Shape::Full, |id| shape_in(id, &world.block_states(pos)))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::blocks::kinds::fence::FENCE_GATE_ID;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::blocks::state::{FACING, NO, OPEN, YES};
    use crate::items::stack::ItemStack;

    /// The blocks at some places, with their states; air everywhere else.
    struct Yard(HashMap<IVec3, (&'static str, BlockStates)>);

    impl Yard {
        fn of(blocks: &[(IVec3, &'static str)]) -> Yard {
            let placed = blocks.iter().map(|&(pos, id)| {
                let states = BlockStates::new();
                (pos, (id, states))
            });
            Yard(placed.collect())
        }
    }

    impl BlockAccess for Yard {
        fn block_id(&self, pos: IVec3) -> Option<&str> {
            self.0.get(&pos).map(|(id, _)| *id)
        }
        fn block_states(&self, pos: IVec3) -> BlockStates {
            self.0
                .get(&pos)
                .map_or_else(BlockStates::new, |(_, states)| states.clone())
        }
        fn holds(&self, _pos: IVec3) -> bool {
            true
        }
        fn remove_block(&mut self, pos: IVec3) -> bool {
            self.0.remove(&pos).is_some()
        }
        fn put_block(&mut self, _pos: IVec3, _id: &str) -> bool {
            false
        }
        fn drop_item(&mut self, _pos: IVec3, _stack: ItemStack) {}
    }

    /// Whether the shape of the block at `pos` fills the point `at`, counted
    /// from the lowest corner of its square.
    fn fills(world: &Yard, pos: IVec3, at: Vec3) -> bool {
        match shape_at(world, pos) {
            Shape::Boxes(boxes) => boxes
                .iter()
                .any(|(low, high)| at.cmpge(*low).all() && at.cmple(*high).all()),
            _ => true,
        }
    }

    /// The point `out` blocks from the middle of a square towards `side`, at
    /// the height `y`.
    fn towards(side: IVec3, out: f32, y: f32) -> Vec3 {
        Vec3::new(0.5, y, 0.5) + side.as_vec3() * out
    }

    #[test]
    fn a_fence_reaches_with_two_rails_to_the_solid_blocks_beside_it_only() {
        // specification/BLOCKS.md, Fence: it joins to fences and other solid
        // blocks, not to a torch or a door; game-mechanics/BLOCKS.md, Blocks:
        // shapes: the tops of the rails are at 15/16 and 9/16, each 3/16 high.
        let at = IVec3::new(4, 5, 6);
        let world = Yard::of(&[
            (at, FENCE_ID),
            (at + IVec3::X, FENCE_ID),
            (at + IVec3::Z, STONE_ID),
            (at + IVec3::NEG_X, torch::ID),
            (at + IVec3::NEG_Z, door::ID),
        ]);
        let (upper, lower) = (14.0 / 16.0, 8.0 / 16.0);
        for side in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
            let joined = [IVec3::X, IVec3::Z].contains(&side);
            for rail in [upper, lower] {
                let end = towards(side, 0.5, rail);
                assert_eq!(fills(&world, at, end), joined, "rail at {rail} to {side}");
            }
            let between = towards(side, 0.4, 0.65);
            assert!(!fills(&world, at, between), "a gap between the rails");
            // The post is 1/4 block wide.
            assert!(fills(&world, at, towards(side, 0.12, 0.65)), "the post");
            assert!(!fills(&world, at, towards(side, 0.13, 0.65)), "beside it");
        }
    }

    #[test]
    fn a_fence_joins_to_no_chest() {
        // specification/BLOCKS.md, Fence: it does not join to doors or chests.
        let at = IVec3::new(4, 5, 6);
        let world = Yard::of(&[(at, FENCE_ID), (at + IVec3::X, CHEST_ID)]);
        for rail in [14.0 / 16.0, 8.0 / 16.0] {
            assert!(!fills(&world, at, towards(IVec3::X, 0.5, rail)), "{rail}");
        }
    }

    #[test]
    fn a_chest_is_drawn_a_little_smaller_than_its_square() {
        // game-mechanics/BLOCKS.md, Blocks: properties, Chest: 14 of 16 wide,
        // deep and high.
        let at = IVec3::new(4, 5, 6);
        let world = Yard::of(&[(at, CHEST_ID)]);
        for side in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
            assert!(fills(&world, at, towards(side, 0.43, 0.5)), "{side}");
            assert!(!fills(&world, at, towards(side, 0.45, 0.5)), "{side}");
        }
        assert!(fills(&world, at, Vec3::new(0.5, 0.87, 0.5)), "the lid");
        assert!(!fills(&world, at, Vec3::new(0.5, 0.88, 0.5)), "above it");
    }

    #[test]
    fn a_large_chest_is_one_box_over_both_its_places() {
        // game-mechanics/BLOCKS.md, Blocks: properties, Chest: a large chest is
        // one box over both places; Blocks: ids and states: joined is left or
        // right. Each half is on that side as seen from the front.
        use crate::blocks::kinds::door::right_of;
        use crate::blocks::state::JOINED;
        for facing in Facing::ALL {
            let half = |joined: &str| {
                let states = BlockStates::new()
                    .with(FACING, facing.state_value())
                    .and_then(|states| states.with(JOINED, joined));
                (CHEST_ID, states.unwrap_or_default())
            };
            let right = right_of(facing);
            let world = Yard([(IVec3::ZERO, half("left")), (right, half("right"))].into());
            for (at, other) in [(IVec3::ZERO, right), (right, -right)] {
                for (out, inside) in [(0.43, true), (0.5, true), (1.43, true), (1.45, false)] {
                    let point = towards(other, out, 0.5);
                    assert_eq!(fills(&world, at, point), inside, "{facing:?} {at} {out}");
                }
                assert!(!fills(&world, at, towards(-other, 0.45, 0.5)));
                assert!(!fills(&world, at, towards(facing.normal(), 0.45, 0.5)));
                let Shape::Boxes(boxes) = shape_at(&world, at) else {
                    unreachable!("a chest is drawn as boxes");
                };
                assert_eq!(boxes.len(), 1, "one box");
            }
        }
    }

    #[test]
    fn a_bed_is_one_box_half_a_block_high_over_both_its_squares() {
        // game-mechanics/BLOCKS.md, Blocks: shapes: a footprint of 2 by 1
        // squares and a model 0.5 blocks high.
        use crate::blocks::kinds::bed::{Bed, Half};
        for facing in Facing::ALL {
            let square = |half| (BED.id, Bed { facing, half }.states());
            let step = facing.normal();
            let near = (IVec3::ZERO, square(Half::Near));
            let world = Yard([near, (step, square(Half::Far))].into());
            for (at, other) in [(IVec3::ZERO, step), (step, -step)] {
                for (out, up, inside) in [
                    (0.0, 0.45, true),
                    (1.45, 0.45, true),
                    (1.55, 0.45, false),
                    (1.45, 0.55, false),
                ] {
                    let point = towards(other, out, up);
                    assert_eq!(
                        fills(&world, at, point),
                        inside,
                        "{facing:?} {at} {out} {up}"
                    );
                }
                assert!(!fills(&world, at, towards(-other, 0.55, 0.45)));
            }
        }
    }

    #[test]
    fn a_stair_is_high_on_the_half_further_from_the_player_who_placed_it() {
        // game-mechanics/BLOCKS.md, Blocks: shapes; specification/BLOCKS.md,
        // Stairs: a placed stair faces the player.
        for id in [Stairs::WOODEN_ID, Stairs::STONE_ID] {
            for facing in Facing::ALL {
                let states = BlockStates::new().with(FACING, facing.state_value());
                let world = Yard([(IVec3::ZERO, (id, states.unwrap_or_default()))].into());
                let near = facing.normal();
                for (side, upper) in [(near, false), (-near, true)] {
                    let low = fills(&world, IVec3::ZERO, towards(side, 0.25, 0.49));
                    let high = fills(&world, IVec3::ZERO, towards(side, 0.25, 0.75));
                    assert_eq!((low, high), (true, upper), "{id} {facing:?} {side}");
                }
            }
        }
    }

    #[test]
    fn a_gate_stands_in_the_line_of_its_fences_and_opens_between_its_posts() {
        // game-mechanics/BLOCKS.md, Blocks: shapes: two posts at the ends of
        // its line with two rails between them; open, the rails swing aside.
        for along in [IVec3::X, IVec3::Z] {
            for (open, value) in [(false, NO), (true, YES)] {
                let mut world = Yard::of(&[(along, FENCE_ID), (-along, FENCE_ID)]);
                let states = BlockStates::new().with(OPEN, value).unwrap_or_default();
                world.0.insert(IVec3::ZERO, (FENCE_GATE_ID, states));
                for end in [along, -along] {
                    let post = towards(end, 0.49, 0.1);
                    assert!(fills(&world, IVec3::ZERO, post), "a post at {end}");
                }
                let middle = Vec3::new(0.5, 14.0 / 16.0, 0.5);
                assert_eq!(
                    fills(&world, IVec3::ZERO, middle),
                    !open,
                    "the way through along {along}, open: {open}"
                );
            }
        }
    }

    #[test]
    fn a_bed_is_half_a_block_high() {
        // game-mechanics/BLOCKS.md, Blocks: shapes.
        let world = Yard::of(&[(IVec3::ZERO, BED.id)]);
        for corner in [0.01, 0.99] {
            for (y, filled) in [(0.49, true), (0.51, false)] {
                let at = Vec3::new(corner, y, corner);
                assert_eq!(fills(&world, IVec3::ZERO, at), filled, "at {at}");
            }
        }
    }
}

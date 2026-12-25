//! Where a player who returns after death comes back at their bed
//! (`specification/PLAYER.md`, Spawn point): in a square around the bed, on
//! top of the bed when every such square is blocked or has a drop below it,
//! and inside the blocks on the bed only when there is no room at all.
//!
//! The land around the bed has to be made before a place is picked
//! (`super::death`).

use bevy::prelude::*;

use super::ground::Ground;
use super::movement::{Body, WIDTH, covered, in_fire, in_lava, overlaps_block};

/// The squares around a square: the four at its sides, then the four at its
/// corners.
const AROUND: [IVec3; 8] = [
    IVec3::X,
    IVec3::Z,
    IVec3::NEG_X,
    IVec3::NEG_Z,
    IVec3::new(1, 0, 1),
    IVec3::new(-1, 0, 1),
    IVec3::new(-1, 0, -1),
    IVec3::new(1, 0, -1),
];

/// Where a player comes back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Arrival {
    pub body: Body,
    /// The body is inside blocks, which hurt it: there was no room.
    pub inside: bool,
}

/// Where the player comes back at the bed with the squares `bed`, the one
/// they used first; `None` for no bed.
///
/// Of several squares around the bed that would do, one without lava and fire
/// goes first, then one with room to stand: which of them it is, the spec
/// leaves open.
pub(super) fn at_bed(world: &impl Ground, bed: &[IVec3]) -> Option<Arrival> {
    let used = *bed.first()?;
    let beside = bed
        .iter()
        .flat_map(|&square| AROUND.map(|step| square + step))
        .filter(|square| !bed.contains(square))
        .filter_map(|square| body_at(world, square))
        .min_by_key(|body| {
            let hot = in_lava(body, |pos| world.lava_level(pos))
                || in_fire(body, |pos| world.is_fire(pos));
            (hot, body.ducking)
        });
    let on_top = || bed.iter().find_map(|&half| body_at(world, half + IVec3::Y));
    let free = beside.or_else(on_top).map(|body| Arrival {
        body,
        inside: false,
    });
    Some(free.unwrap_or_else(|| Arrival {
        body: Body::at(used.as_vec3() + Vec3::new(0.5, 1.0, 0.5), 0.0),
        inside: true,
    }))
}

/// The body of a player in the middle of `square`, on the ground right under
/// it: standing, or ducked where there is only room for that. `None` where
/// there is no ground or no room.
fn body_at(world: &impl Ground, square: IVec3) -> Option<Body> {
    let feet = ground_under(world, square)?;
    let standing = Body::at(feet, 0.0);
    let ducked = Body {
        ducking: true,
        ..standing
    };
    [standing, ducked]
        .into_iter()
        .find(|body| fits(world, body))
}

/// Where the feet of a player in the middle of `square` rest: on the top of
/// the block right under it. `None` where that block does not carry them, or
/// reaches up into the square as a fence does.
pub(super) fn ground_under(world: &impl Ground, square: IVec3) -> Option<Vec3> {
    let (from, to) = (0.5 - WIDTH / 2.0, 0.5 + WIDTH / 2.0);
    let below = square - IVec3::Y;
    let top = world
        .collision(below)
        .boxes()
        .filter(|(low, high)| low.x < to && high.x > from && low.z < to && high.z > from)
        .map(|(_, high)| high.y)
        .reduce(f32::max)?;
    (top > 0.0 && top <= 1.0).then(|| below.as_vec3() + Vec3::new(0.5, top, 0.5))
}

/// Whether no block is in the way of `body`.
pub(super) fn fits(world: &impl Ground, body: &Body) -> bool {
    in_the_way(world, body).next().is_none()
}

/// The places of the blocks that are in the way of `body`.
pub(super) fn in_the_way(world: &impl Ground, body: &Body) -> impl Iterator<Item = IVec3> {
    // From one square under the body: what a block there fills, as a fence
    // does, may reach up into it.
    covered(body.feet - Vec3::Y, body.height() + 1.0)
        .filter(|&pos| overlaps_block(body, pos, world.collision(pos)))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::player::ground::Collision;

    /// The near and the far square of the bed in these tests.
    const NEAR: IVec3 = IVec3::new(0, 65, 0);
    const FAR: IVec3 = IVec3::new(1, 65, 0);
    const BED: [IVec3; 2] = [NEAR, FAR];

    /// A test world: full blocks at level 64 and below, the bed on them, and
    /// what a test puts there.
    #[derive(Resource, Default)]
    struct Room {
        put: HashMap<IVec3, Collision>,
        lava: Vec<IVec3>,
        fire: Vec<IVec3>,
    }

    impl Ground for Room {
        fn is_solid(&self, pos: IVec3) -> bool {
            self.collision(pos) != Collision::Passable
        }

        fn collision(&self, pos: IVec3) -> Collision {
            if let Some(&put) = self.put.get(&pos) {
                put
            } else if pos.y <= 64 || BED.contains(&pos) {
                Collision::FULL
            } else {
                Collision::Passable
            }
        }

        fn lava_level(&self, pos: IVec3) -> Option<u8> {
            self.lava.contains(&pos).then_some(0)
        }

        fn is_fire(&self, pos: IVec3) -> bool {
            self.fire.contains(&pos)
        }

        fn start_feet(&self) -> Vec3 {
            Vec3::ZERO
        }
    }

    /// The ten squares around the bed.
    fn around_the_bed() -> Vec<IVec3> {
        (-1..=2)
            .flat_map(|x| (-1..=1).map(move |z| IVec3::new(x, 65, z)))
            .filter(|square| !BED.contains(square))
            .collect()
    }

    /// A room with full blocks in the squares around the bed but `free`.
    fn walled_but(free: &[IVec3]) -> Room {
        let mut room = Room::default();
        for square in around_the_bed() {
            if !free.contains(&square) {
                room.put.insert(square, Collision::FULL);
            }
        }
        room
    }

    /// A box in the upper square that hangs down to 1.6 blocks over the
    /// ground: room to duck under it, not to stand.
    const HANGING: Collision = Collision::Part {
        low: Vec3::new(0.0, 0.6, 0.0),
        high: Vec3::ONE,
    };

    fn arrival(room: &Room) -> Arrival {
        let Some(arrival) = at_bed(room, &BED) else {
            unreachable!("a bed gives an arrival")
        };
        arrival
    }

    /// Standing or ducked in the middle of `square`, on its bottom.
    fn free_at(square: IVec3, ducking: bool) -> Arrival {
        Arrival {
            body: Body {
                ducking,
                ..Body::at(square.as_vec3() + Vec3::new(0.5, 0.0, 0.5), 0.0)
            },
            inside: false,
        }
    }

    // specification/PLAYER.md, Spawn point: the player returns beside the
    // bed, in one of the squares around it.
    #[test]
    fn beside_a_free_bed() {
        let place = arrival(&Room::default());
        let square = place.body.feet.floor().as_ivec3();
        assert!(around_the_bed().contains(&square), "{square}");
        assert_eq!(place, free_at(square, false));
    }

    // The same rule: every square around the bed counts, its corners too.
    #[test]
    fn any_square_around_the_bed_will_do() {
        for free in around_the_bed() {
            assert_eq!(arrival(&walled_but(&[free])), free_at(free, false));
        }
    }

    // The same rule: room to duck is enough.
    #[test]
    fn ducked_where_there_is_only_room_to_duck() {
        let free = IVec3::new(0, 65, 1);
        let mut room = walled_but(&[free]);
        room.put.insert(free + IVec3::Y, HANGING);
        assert_eq!(arrival(&room), free_at(free, true));
    }

    // The same rule: lava or fire on a square does not count as blocked.
    #[test]
    fn a_square_with_lava_or_fire_is_not_blocked() {
        let free = IVec3::new(2, 65, -1);
        let mut room = walled_but(&[free]);
        room.lava.push(free);
        assert_eq!(arrival(&room), free_at(free, false), "lava");
        let mut room = walled_but(&[free]);
        room.fire.push(free);
        assert_eq!(arrival(&room), free_at(free, false), "fire");
    }

    // Our choice where the spec leaves the square open: one without lava and
    // fire goes first, even if the player has to duck there.
    #[test]
    fn a_square_without_lava_and_fire_goes_first() {
        let free = IVec3::new(2, 65, 1);
        let mut room = Room::default();
        for (i, square) in around_the_bed().into_iter().enumerate() {
            if square != free {
                let hot = if i % 2 == 0 {
                    &mut room.lava
                } else {
                    &mut room.fire
                };
                hot.push(square);
            }
        }
        room.put.insert(free + IVec3::Y, HANGING);
        assert_eq!(arrival(&room), free_at(free, true));
    }

    // The same rule: when every square is blocked, the player returns on top
    // of the bed.
    #[test]
    fn on_top_of_a_bed_with_every_square_blocked() {
        assert_eq!(arrival(&walled_but(&[])), free_at(NEAR + IVec3::Y, false));
    }

    // The same rule: a square with a drop below it is no place to return.
    #[test]
    fn on_top_of_a_bed_with_a_drop_all_around() {
        let mut room = Room::default();
        for square in around_the_bed() {
            room.put.insert(square - IVec3::Y, Collision::Passable);
        }
        assert_eq!(arrival(&room), free_at(NEAR + IVec3::Y, false));
    }

    // A fence reaches up into the square over it (game-mechanics/BLOCKS.md,
    // Blocks: shapes), so that square is blocked at the bed's height.
    #[test]
    fn a_square_over_a_fence_is_blocked() {
        let mut room = Room::default();
        for square in around_the_bed() {
            room.put
                .insert(square - IVec3::Y, Collision::Box { height: 1.5 });
        }
        assert_eq!(arrival(&room), free_at(NEAR + IVec3::Y, false));
    }

    // The same rule: on top of the bed over whichever half has free space.
    #[test]
    fn over_the_half_that_is_free() {
        let mut room = walled_but(&[]);
        room.put.insert(NEAR + IVec3::Y, Collision::FULL);
        assert_eq!(arrival(&room), free_at(FAR + IVec3::Y, false));
    }

    // The same rule: when only ducked height is free over the bed, the player
    // returns there ducked.
    #[test]
    fn ducked_on_top_of_the_bed() {
        let mut room = walled_but(&[]);
        let hanging = Collision::Part {
            low: Vec3::new(0.0, 0.6, 0.0),
            high: Vec3::ONE,
        };
        for half in BED {
            room.put.insert(half + IVec3::Y * 2, hanging);
        }
        assert_eq!(arrival(&room), free_at(NEAR + IVec3::Y, true));
    }

    // The same rule: only when the space over both halves is blocked too
    // does the player return inside a block, on the bed.
    #[test]
    fn inside_the_blocks_only_without_any_room() {
        let mut room = walled_but(&[]);
        for half in BED {
            room.put.insert(half + IVec3::Y, Collision::FULL);
        }
        let on_the_bed = free_at(NEAR + IVec3::Y, false);
        assert_eq!(
            arrival(&room),
            Arrival {
                inside: true,
                ..on_the_bed
            }
        );
    }

    #[test]
    fn no_bed_gives_no_place() {
        assert_eq!(at_bed(&Room::default(), &[]), None);
    }
}

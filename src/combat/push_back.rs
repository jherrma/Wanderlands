//! The push back of a hit (`specification/TOOLS-AND-WEAPONS.md`, Being hit):
//! what is hit moves a little away from what hit it, along the ground, and
//! never through a block.
//!
//! It is for every living thing, the player and creatures alike.

use bevy::math::ops;
use bevy::prelude::*;

use crate::player::ground::Collision;
use crate::player::movement::move_across;

/// How far a hit pushes its target back, in blocks
/// (`game-mechanics/TOOLS-AND-WEAPONS.md`, Short protection and push back).
pub const PUSH_BACK: f32 = 1.0;

/// Where a body of this `width` and `height` standing at `feet` stands after
/// a hit from something standing at `from` and looking along `yaw`: pushed
/// away from it by [`PUSH_BACK`], or less where a block of `collision` stops
/// it. Straight above or below what hit it, it is pushed the way that looks.
pub fn pushed_back(
    feet: Vec3,
    size: (f32, f32),
    from: Vec3,
    yaw: f32,
    collision: impl Fn(IVec3) -> Collision,
) -> Vec3 {
    pushed_by(PUSH_BACK, feet, size, from, yaw, collision)
}

/// [`pushed_back`] by `distance` blocks.
pub fn pushed_by(
    distance: f32,
    feet: Vec3,
    (width, height): (f32, f32),
    from: Vec3,
    yaw: f32,
    collision: impl Fn(IVec3) -> Collision,
) -> Vec3 {
    let apart = Vec2::new(feet.x - from.x, feet.z - from.z);
    let away = apart.try_normalize().unwrap_or_else(|| {
        let (sin, cos) = ops::sin_cos(yaw);
        Vec2::new(-sin, -cos)
    });
    move_across(feet, width, height, away * distance, collision)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEET: Vec3 = Vec3::new(0.5, 65.0, 0.5);
    /// As wide as a block, wider than the player.
    const SIZE: (f32, f32) = (1.0, 1.0);

    /// Ground up to level 64, and the blocks at `walls` on it.
    fn ground_and(walls: &[IVec3]) -> impl Fn(IVec3) -> Collision {
        move |pos| {
            if pos.y <= 64 || walls.contains(&pos) {
                Collision::FULL
            } else {
                Collision::Passable
            }
        }
    }

    #[test]
    fn a_hit_pushes_one_block_away_from_what_hit_along_the_ground() {
        // game-mechanics/TOOLS-AND-WEAPONS.md, Short protection and push
        // back: 1 block. From every side, and from above and below.
        for from in [
            Vec3::new(3.0, 0.0, 0.0),
            Vec3::new(-2.0, 1.0, 0.0),
            Vec3::new(1.0, -1.0, 2.0),
            Vec3::new(-0.5, 2.0, -1.5),
        ] {
            let pushed = pushed_back(FEET, SIZE, FEET + from, 0.0, ground_and(&[])) - FEET;
            let across = Vec2::new(from.x, from.z).normalize();
            let expected = Vec3::new(-across.x, 0.0, -across.y);
            assert!(
                (pushed - expected).length() < 1.0e-4,
                "hit from {from}: pushed by {pushed}"
            );
        }
    }

    #[test]
    fn hit_from_straight_above_it_is_still_pushed_one_block() {
        // No spec states the direction here; the distance is the spec's.
        let pushed = pushed_back(FEET, SIZE, FEET + Vec3::Y, 0.3, ground_and(&[])) - FEET;
        assert!((pushed.length() - 1.0).abs() < 1.0e-4, "pushed by {pushed}");
        assert_eq!(pushed.y, 0.0, "along the ground");
    }

    #[test]
    fn a_block_behind_the_target_stops_the_push() {
        // specification/TOOLS-AND-WEAPONS.md, Being hit: the push never moves
        // it through a block. The wall is half a block behind it.
        let feet = FEET - Vec3::X * 0.5;
        let wall = [IVec3::new(1, 65, 0)];
        let pushed = pushed_back(feet, SIZE, feet - Vec3::X * 2.0, 0.0, ground_and(&wall));
        assert!(
            (pushed - FEET).length() < 1.0e-3,
            "it stops with its side at the wall, at {pushed}"
        );
    }
}

//! Falls from a height hurt the player (`specification/TOOLS-AND-WEAPONS.md`,
//! The damage rule; `game-mechanics/PLAYER.md`, Player: falls, air and
//! drowning). A fall counts from the highest point since the player last
//! landed or flew, down to where they land, and it hurts by the
//! damage rule: the same on every difficulty, and not at all in creative
//! mode.
//!
//! Not here yet: a fall into deep enough water hurts less or not at all
//! (`specification/FLUIDS.md`, The player and water), but how deep is open
//! (`game-mechanics/PLAYER.md`, Player: swimming); a tick in lava halves the
//! fall (`game-mechanics/FLUIDS.md`, Lava), but the player does not move in
//! water or lava yet. Creatures do not move yet, so they cannot fall.

use bevy::prelude::*;

use crate::combat::damage::{Damage, Health, Source, Target};
use crate::modes::GameMode;

use super::movement::Body;

/// The highest fall that does no damage, in blocks (`game-mechanics/PLAYER.md`,
/// Player: falls, air and drowning).
pub const SAFE_FALL: f32 = 3.0;

/// The damage of a fall of `fallen` blocks: 1 point for each block beyond
/// [`SAFE_FALL`], rounded down, and none for a shorter fall
/// (`game-mechanics/PLAYER.md`, Player: falls, air and drowning).
pub fn fall_damage(fallen: f32) -> f32 {
    (fallen - SAFE_FALL).floor().max(0.0)
}

/// How high a fall began: the highest level the player's feet reached since
/// the player last landed or flew.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Fall {
    top: f32,
}

impl Fall {
    /// No fall yet, with the feet at the level `feet_y`.
    pub fn at(feet_y: f32) -> Self {
        Self { top: feet_y }
    }

    /// Follows the feet, now at the level `feet_y`, through one tick, and
    /// gives how many blocks the player fell if they landed in this tick
    /// without flying, else 0. Landing or flying starts the next fall where
    /// the feet are.
    pub fn follow(&mut self, feet_y: f32, landed: bool, flying: bool) -> f32 {
        if !(landed || flying) {
            self.top = self.top.max(feet_y);
            return 0.0;
        }
        let fallen = if flying { 0.0 } else { self.top - feet_y };
        self.top = feet_y;
        fallen
    }
}

/// After a tick of the body, a player who landed in it, at the feet level
/// `landed` that the tick gave, takes the damage of their fall. The fall ends
/// at that level, not where a walk of the same tick left the feet.
pub(super) fn hurt_by_fall(
    fall: &mut Fall,
    health: &mut Health,
    mode: GameMode,
    body: &Body,
    landed: Option<f32>,
) {
    let feet_y = landed.unwrap_or(body.feet.y);
    let amount = fall_damage(fall.follow(feet_y, landed.is_some(), body.flying));
    if amount > 0.0 {
        health.take(
            Target::Player(mode),
            Damage {
                source: Source::Fall,
                amount,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::player::ground::Collision;
    use crate::player::health::{MAX_HEALTH, full_health};
    use crate::player::movement::{MoveInput, WIDTH, stands_on_something, tick};

    #[test]
    fn a_landing_on_the_edge_of_a_block_counts_though_the_walk_leaves_it() {
        // No spec states this: the landing is the tick's own, so a walk of
        // the same tick off the block it landed on does not hide it. A pillar
        // with its top at level 10 over ground with its top at level 1; the
        // player walks over it from level 13, so falls 3 blocks, then 9.
        let blocks = |pos: IVec3| {
            if pos.y < 1 || (pos.y == 9 && pos.x == 0 && pos.z == 0) {
                Collision::FULL
            } else {
                Collision::Passable
            }
        };
        let walking = MoveInput {
            forward: true,
            ..MoveInput::default()
        };
        let mut walked_off = 0;
        for start in 0..200 {
            let mut body = Body::at(Vec3::new(0.5, 13.0, start as f32 * 0.01), 0.0);
            let mut fall = Fall::at(body.feet.y);
            let mut health = full_health();
            let mut reached_the_pillar = false;
            for _ in 0..60 {
                let landed = tick(&mut body, walking, blocks);
                if body.feet.y == 10.0 {
                    reached_the_pillar = true;
                    walked_off += i32::from(!stands_on_something(body.feet, body.height(), blocks));
                }
                hurt_by_fall(&mut fall, &mut health, GameMode::Survival, &body, landed);
            }
            if reached_the_pillar {
                assert_eq!(
                    MAX_HEALTH - health.points,
                    6.0,
                    "from z {start} hundredths: 3 blocks, then 9"
                );
            }
        }
        assert!(
            walked_off > 0,
            "some landing was walked off in its own tick"
        );
    }

    #[test]
    fn a_landing_counts_though_the_walk_lifts_the_feet_onto_a_stair() {
        // game-mechanics/PLAYER.md: 4 blocks give 1 point. Ground with its
        // top at level 1, a stair with its top at level 2 in the column ahead;
        // the player falls 4 blocks from level 5, walking at the stair.
        let blocks = |pos: IVec3| {
            if pos.y < 1 {
                Collision::FULL
            } else if pos.y == 1 && pos.z == -1 {
                Collision::Stairs
            } else {
                Collision::Passable
            }
        };
        let walking = MoveInput {
            forward: true,
            ..MoveInput::default()
        };
        // A body whose footprint is clear of the stair's column when its
        // move down first stops can only have stopped on the ground.
        let clear_of_the_stair = |body: &Body| body.feet.z - WIDTH / 2.0 >= 0.0;
        let mut lifted_starts = 0;
        for start in 0..300 {
            let mut body = Body::at(Vec3::new(0.5, 5.0, 3.0 - start as f32 * 0.005), 0.0);
            let mut fall = Fall::at(body.feet.y);
            let mut health = full_health();
            let mut on_the_ground_first = None;
            for _ in 0..40 {
                let clear = clear_of_the_stair(&body);
                let landed = tick(&mut body, walking, blocks);
                if on_the_ground_first.is_none() && body.vertical_speed == 0.0 {
                    on_the_ground_first = Some(clear);
                    lifted_starts += i32::from(clear && body.feet.y > 1.0);
                }
                hurt_by_fall(&mut fall, &mut health, GameMode::Survival, &body, landed);
            }
            if on_the_ground_first == Some(true) {
                assert_eq!(
                    MAX_HEALTH - health.points,
                    1.0,
                    "from z {start} two-hundredths: 4 blocks"
                );
            }
        }
        assert!(
            lifted_starts > 0,
            "some landing was lifted onto the stair in its own tick"
        );
    }

    #[test]
    fn a_fall_of_up_to_three_blocks_does_no_damage() {
        // game-mechanics/PLAYER.md: a fall of up to 3 blocks does no damage.
        for fallen in [0.0, 1.0, 2.0, 2.5, 3.0] {
            assert_eq!(fall_damage(fallen), 0.0, "a fall of {fallen} blocks");
        }
    }

    #[test]
    fn each_block_fallen_beyond_three_takes_one_point() {
        // Issue #55: 4 blocks give 1 point, 10 blocks give 7.
        assert_eq!(fall_damage(4.0), 1.0);
        assert_eq!(fall_damage(10.0), 7.0);
    }

    #[test]
    fn the_damage_of_every_fall_matches_whole_blocks_beyond_three() {
        // game-mechanics/PLAYER.md: 1 point for each whole block fallen
        // beyond 3. Every tenth of a block up to 300 blocks, against a count
        // in whole tenths.
        for tenths in 0..=3000_u32 {
            let whole_blocks_beyond_three = tenths.saturating_sub(30) / 10;
            assert_eq!(
                fall_damage(tenths as f32 / 10.0),
                whole_blocks_beyond_three as f32,
                "a fall of {tenths} tenths of a block"
            );
        }
    }

    #[test]
    fn part_of_a_block_beyond_three_is_rounded_down() {
        // game-mechanics/PLAYER.md: 1 point for each block beyond 3, rounded
        // down.
        assert_eq!(fall_damage(4.5), 1.0);
        assert_eq!(fall_damage(3.5), 0.0);
    }

    #[test]
    fn a_fall_counts_from_the_highest_point_since_landing() {
        let mut fall = Fall::at(65.0);
        assert_eq!(fall.follow(65.0, true, false), 0.0);
        for feet_y in [66.0, 70.0, 68.0, 63.0] {
            assert_eq!(fall.follow(feet_y, false, false), 0.0, "in the air");
        }
        assert_eq!(
            fall.follow(60.0, true, false),
            10.0,
            "70 down to 60. No spec states where a fall starts: from the highest point since the last landing"
        );
    }

    #[test]
    fn landing_starts_the_next_fall_where_the_feet_are() {
        let mut fall = Fall::at(80.0);
        fall.follow(70.0, true, false);
        fall.follow(68.0, false, false);
        assert_eq!(
            fall.follow(66.0, true, false),
            4.0,
            "70 down to 66. No spec states where a fall starts: from where the last landing was"
        );
    }

    #[test]
    fn landing_while_flying_is_no_fall() {
        let mut fall = Fall::at(80.0);
        assert_eq!(
            fall.follow(65.0, true, true),
            0.0,
            "No spec states this: a flight is no fall"
        );
    }

    #[test]
    fn a_fall_after_flying_counts_from_where_the_flight_ended() {
        let mut fall = Fall::at(90.0);
        fall.follow(80.0, false, true);
        fall.follow(75.0, false, false);
        assert_eq!(
            fall.follow(65.0, true, false),
            15.0,
            "80 down to 65. No spec states this: a fall after flying starts where the flight ended"
        );
    }
}

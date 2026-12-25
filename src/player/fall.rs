//! Falls from a height hurt the player (`specification/TOOLS-AND-WEAPONS.md`,
//! The damage rule; `game-mechanics/PLAYER.md`, Player: falls, air and
//! drowning). A fall counts from the highest point since the player last
//! landed, flew or was in water, down to where they land, and it hurts by
//! the damage rule: the same on every difficulty, and not at all in creative
//! mode. Water ends a fall (`specification/FLUIDS.md`, The player and
//! water): a player in water falls no further, so a fall that ends in water
//! does no damage, and the fall counts again from where the player leaves
//! the water. Lava shortens a fall: each tick in it halves the fall so far
//! (`game-mechanics/FLUIDS.md`, Lava), also the tick that lands in it.
//! How much a fall hurts and what lava leaves of it is in the script
//! `data/scripts/core/falls.lua` ([`FallsScript`]). Where a fall starts and ends is
//! followed here, with the move of the body.

use bevy::prelude::*;

use crate::combat::burning::Touching;
use crate::combat::damage::{Damage, Health, Source, Target};
use crate::messages::MessageLog;
use crate::modes::GameMode;
use crate::scripting::falls::FallsScript;
use crate::scripting::stopped::answer;

use super::movement::Body;

/// The level a fall counts from: the highest level the player's feet reached
/// since the player last landed, flew or was in water, brought nearer to the
/// feet by each tick in lava.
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
    /// without flying and out of water, else 0. Landing, flying or being in
    /// water (`held`) starts the next fall where the feet are.
    pub fn follow(&mut self, feet_y: f32, landed: bool, held: bool) -> f32 {
        if !(landed || held) {
            self.top = self.top.max(feet_y);
            return 0.0;
        }
        let fallen = if held { 0.0 } else { self.top - feet_y };
        self.top = feet_y;
        fallen
    }

    /// How many blocks it is so far, with the feet at the level `feet_y`.
    fn so_far(&self, feet_y: f32) -> f32 {
        (self.top - feet_y).max(0.0)
    }
}

/// The script of falls, and where its error is told.
pub struct Falls<'a, 'w> {
    pub script: &'a mut FallsScript,
    pub messages: &'a mut Option<ResMut<'w, MessageLog>>,
}

impl Falls<'_, '_> {
    /// Hurts `target`, whose `health` it is and who landed after a fall of
    /// `fallen` blocks, by the damage rule.
    pub fn hurt(&mut self, fallen: f32, target: Target, health: &mut Health) {
        if fallen <= 0.0 {
            return;
        }
        let Some(amount) = answer(self.script.fall(fallen), self.messages) else {
            return;
        };
        let source = Source::Fall;
        health.take(target, Damage { source, amount });
    }

    /// Shortens `fall` by a tick in lava, with the feet now at the level
    /// `feet_y` (`game-mechanics/FLUIDS.md`, Lava).
    fn in_lava(&mut self, fall: &mut Fall, feet_y: f32) {
        let left = self.script.fall_in_lava(fall.so_far(feet_y));
        if let Some(left) = answer(left, self.messages) {
            fall.top = feet_y + left;
        }
    }
}

/// After a tick of the body, a player who landed in it, at the feet level
/// `landed` that the tick gave, takes the damage of their fall. The fall ends
/// at that level, not where a walk of the same tick left the feet. A body
/// that touches water after the tick falls no further: its fall ends with no
/// damage. One that touches lava has its fall shortened first.
/// Gives how many blocks the player fell if they landed, else 0.
pub(super) fn hurt_by_fall(
    fall: &mut Fall,
    health: &mut Health,
    mode: GameMode,
    body: &Body,
    landed: Option<f32>,
    touching: Touching,
    falls: &mut Falls,
) -> f32 {
    let feet_y = landed.unwrap_or(body.feet.y);
    if touching.lava {
        falls.in_lava(fall, feet_y);
    }
    let held = body.flying || touching.water;
    let fallen = fall.follow(feet_y, landed.is_some(), held);
    falls.hurt(fallen, Target::Player(mode), health);
    fallen
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::blocks::kinds::stairs::Facing;
    use crate::player::ground::Collision;
    use crate::player::health::{MAX_HEALTH, full_health};
    use crate::player::movement::{
        MoveInput, WIDTH, in_water, stands_on_something, tick, tick_in_fluids,
    };

    /// A body that touches neither fire nor lava nor water.
    const DRY: Touching = Touching {
        fire: false,
        lava: false,
        water: false,
    };

    /// The damage of a fall of `blocks` blocks.
    fn fall_damage(script: &mut FallsScript, blocks: f32) -> Option<f32> {
        script.fall(blocks).ok().flatten()
    }

    #[test]
    fn each_tick_in_lava_halves_the_fall_also_the_one_that_lands() {
        // game-mechanics/FLUIDS.md, Lava: each tick in lava halves the fall
        // distance that counts. A fall of 32 blocks spends one tick in lava
        // above the floor and lands in the next: 8 blocks count, 5 points.
        let lava = Touching { lava: true, ..DRY };
        let body = Body::at(Vec3::new(0.5, 65.0, 0.5), 0.0);
        let mut fall = Fall::at(97.0);
        let mut health = full_health();
        let (mut script, mut messages) = (FallsScript::default(), None);
        let mut falls = Falls {
            script: &mut script,
            messages: &mut messages,
        };
        let mut tick = |landed, touching| {
            hurt_by_fall(
                &mut fall,
                &mut health,
                GameMode::Survival,
                &body,
                landed,
                touching,
                &mut falls,
            )
        };
        assert_eq!(tick(None, lava), 0.0, "still falling");
        assert_eq!(tick(Some(65.0), lava), 8.0, "landed");
        assert_eq!(MAX_HEALTH - health.points, 5.0);
    }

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
        let (mut script, mut messages) = (FallsScript::default(), None);
        let mut falls = Falls {
            script: &mut script,
            messages: &mut messages,
        };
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
                hurt_by_fall(
                    &mut fall,
                    &mut health,
                    GameMode::Survival,
                    &body,
                    landed,
                    DRY,
                    &mut falls,
                );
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
                Collision::Stairs {
                    facing: Facing::South,
                }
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
        let (mut script, mut messages) = (FallsScript::default(), None);
        let mut falls = Falls {
            script: &mut script,
            messages: &mut messages,
        };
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
                hurt_by_fall(
                    &mut fall,
                    &mut health,
                    GameMode::Survival,
                    &body,
                    landed,
                    DRY,
                    &mut falls,
                );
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
        let mut script = FallsScript::default();
        for fallen in [0.0, 1.0, 2.0, 2.5, 3.0] {
            let damage = fall_damage(&mut script, fallen);
            assert_eq!(damage, Some(0.0), "a fall of {fallen} blocks");
        }
    }

    #[test]
    fn the_damage_of_every_fall_matches_whole_blocks_beyond_three() {
        // game-mechanics/PLAYER.md: 1 point for each whole block fallen
        // beyond 3. Every tenth of a block up to 300 blocks, against a count
        // in whole tenths.
        let mut script = FallsScript::default();
        for tenths in 0..=3000_u32 {
            let whole_blocks_beyond_three = tenths.saturating_sub(30) / 10;
            assert_eq!(
                fall_damage(&mut script, tenths as f32 / 10.0),
                Some(whole_blocks_beyond_three as f32),
                "a fall of {tenths} tenths of a block"
            );
        }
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

    /// A pool of still water from level 1 up to level `top`, over stone with
    /// its top at level 1, around the column x = 0, z = 0.
    fn pool(top: i32) -> (impl Fn(IVec3) -> Collision, impl Fn(IVec3) -> Option<u8>) {
        let blocks = |pos: IVec3| {
            if pos.y < 1 {
                Collision::FULL
            } else {
                Collision::Passable
            }
        };
        let water = move |pos: IVec3| (pos.y >= 1 && pos.y < top).then_some(0);
        (blocks, water)
    }

    /// Runs `ticks` ticks of `body` with `input` in the pool, taking fall
    /// damage, and gives the damage taken.
    fn damage_in_pool(
        body: &mut Body,
        fall: &mut Fall,
        input: MoveInput,
        top: i32,
        ticks: u32,
    ) -> f32 {
        let (blocks, water) = pool(top);
        let mut health = full_health();
        let (mut script, mut messages) = (FallsScript::default(), None);
        let mut falls = Falls {
            script: &mut script,
            messages: &mut messages,
        };
        for _ in 0..ticks {
            let landed = tick_in_fluids(body, input, &blocks, &water, |_| false, |_| None);
            let touching = Touching {
                water: in_water(body, &water),
                ..DRY
            };
            hurt_by_fall(
                fall,
                &mut health,
                GameMode::Survival,
                body,
                landed,
                touching,
                &mut falls,
            );
        }
        MAX_HEALTH - health.points
    }

    #[test]
    fn a_fall_that_ends_in_water_does_no_damage() {
        // specification/FLUIDS.md, The player and water: water ends a fall.
        // A fall of 40 blocks into water one block deep, down to its floor.
        let mut body = Body::at(Vec3::new(0.5, 41.0, 0.5), 0.0);
        let mut fall = Fall::at(body.feet.y);
        let damage = damage_in_pool(&mut body, &mut fall, MoveInput::default(), 2, 200);
        assert!(body.feet.y < 2.0, "the player reached the water");
        assert_eq!(damage, 0.0, "a fall into water does no damage");
    }

    #[test]
    fn a_fall_counts_again_from_where_the_player_leaves_the_water() {
        // specification/FLUIDS.md, The player and water: swimming up and
        // sinking back down does no damage; the fall counts again from the
        // moment the player leaves the water. game-mechanics/PLAYER.md: a fall
        // of 3 blocks or less does no damage, so the fall from the top of
        // the water, 2 blocks above the ground once it is gone, does none,
        // while a fall from where the player swam up to does.
        let mut body = Body::at(Vec3::new(0.5, 1.0, 0.5), 0.0);
        let mut fall = Fall::at(body.feet.y);
        let swim_up = MoveInput {
            jump: true,
            ..MoveInput::default()
        };
        // Swimming up through water 8 blocks deep and sinking back.
        let mut damage = damage_in_pool(&mut body, &mut fall, swim_up, 9, 160);
        damage += damage_in_pool(&mut body, &mut fall, MoveInput::default(), 9, 400);
        assert_eq!(damage, 0.0, "swimming up and sinking back does no damage");
        // A player who came into the water from level 20 is in it at about
        // level 7 when the water goes: the fall counts from there, not 20.
        let mut body = Body::at(Vec3::new(0.5, 7.0, 0.5), 0.0);
        let mut fall = Fall::at(20.0);
        damage_in_pool(&mut body, &mut fall, MoveInput::default(), 9, 1);
        let left_the_water = body.feet.y;
        let damage = damage_in_pool(&mut body, &mut fall, MoveInput::default(), 1, 200);
        assert_eq!(body.feet.y, 1.0, "landed on the ground");
        assert_eq!(
            Some(damage),
            fall_damage(&mut FallsScript::default(), left_the_water - 1.0),
            "the fall counts from where the water ended, level {left_the_water}"
        );
    }
}

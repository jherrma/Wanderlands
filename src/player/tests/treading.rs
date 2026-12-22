//! Falling onto, running across and walking on tilled dirt
//! (`specification/BLOCKS.md`, Tilled dirt, A crop and its tilled dirt).
//! Each update of the test world is one tick; the player starts on
//! `UNDER_FEET` and looks along -Z.

use super::*;
use crate::blocks::kinds::crops::{self, DIRT_ID, GROWN_STAGE, TILLED_DIRT_ID, WHEAT_ID};
use crate::blocks::kinds::plants::WHEAT_SEEDS_ID;
use crate::blocks::kinds::stairs::Facing;
use crate::player::treading::block_under;

const WHEAT_CROP: &str = "wanderlands:block:wheat_crop";

/// A yard whose top layer is tilled dirt around the player and ahead.
fn field() -> Yard {
    let mut yard = Yard::default();
    for x in -2..=2 {
        for z in -20..=2 {
            yard.set(IVec3::new(x, 64, z), Some(TILLED_DIRT_ID));
        }
    }
    yard
}

fn update(app: &mut App, ticks: u32) {
    for _ in 0..ticks {
        app.update();
    }
}

/// One jump from standing, and time to land.
fn jump(app: &mut App) {
    press_for_a_frame(app, KeyCode::Space);
    keys(app).release(KeyCode::Space);
    update(app, 2);
    assert!(player_body(app).feet.y > 65.0, "the player is in the air");
    update(app, 20);
    assert_eq!(player_body(app).feet.y, 65.0, "the player landed");
}

/// Holds W for a second, running or walking, and gives the blocks ahead that
/// the middle of the player passed over whole.
fn go_ahead(app: &mut App, running: bool) -> Vec<IVec3> {
    keys(app).press(KeyCode::KeyW);
    let mut bodies = app.world_mut().query::<&mut Body>();
    for mut body in bodies.iter_mut(app.world_mut()) {
        body.running = running;
    }
    update(app, 20);
    let body = player_body(app);
    assert_eq!(body.running, running);
    let reached = body.feet.z.floor() as i32;
    let passed: Vec<_> = (reached + 1..0).map(|z| IVec3::new(0, 64, z)).collect();
    assert!(passed.len() >= 3, "the player got ahead: {passed:?}");
    passed
}

#[test]
fn landing_from_a_jump_turns_the_tilled_dirt_landed_on_into_dirt() {
    // Issue #149: it holds for dry and wet tilled dirt.
    for wet in [false, true] {
        let mut yard = field();
        let states = crops::with_wet(&BlockStates::new(), wet);
        yard.states.insert(UNDER_FEET, states);
        let mut app = app_in_the_yard(GameMode::Survival, yard);
        jump(&mut app);
        assert_eq!(block(&app, UNDER_FEET).as_deref(), Some(DIRT_ID));
        for beside in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
            assert_eq!(
                block(&app, UNDER_FEET + beside).as_deref(),
                Some(TILLED_DIRT_ID),
                "only the block landed on changes"
            );
        }
    }
}

#[test]
fn stepping_off_a_ledge_onto_tilled_dirt_turns_it_into_dirt() {
    let mut yard = Yard::default();
    for x in -1..=1 {
        for z in -20..0 {
            yard.set(IVec3::new(x, 64, z), None);
            yard.set(IVec3::new(x, 63, z), Some(TILLED_DIRT_ID));
        }
    }
    let mut app = app_in_the_yard(GameMode::Survival, yard);
    keys(&mut app).press(KeyCode::KeyW);
    let mut before = player_body(&mut app).feet;
    for _ in 0..40 {
        app.update();
        let feet = player_body(&mut app).feet;
        if feet.y == 64.0 {
            break;
        }
        before = feet;
    }
    update(&mut app, 10);
    assert_eq!(player_body(&mut app).feet.y, 64.0, "the player is down");
    let trodden: Vec<_> = (-20..0)
        .map(|z| IVec3::new(0, 63, z))
        .filter(|&pos| block(&app, pos).as_deref() == Some(DIRT_ID))
        .collect();
    let landed_on = IVec3::new(0, 63, before.z.floor() as i32);
    assert_eq!(trodden, [landed_on], "only the block landed on changes");
}

#[test]
fn running_across_tilled_dirt_turns_each_block_run_over_into_dirt() {
    let mut app = app_in_the_yard(GameMode::Survival, field());
    for passed in go_ahead(&mut app, true) {
        assert_eq!(block(&app, passed).as_deref(), Some(DIRT_ID), "{passed}");
        assert_eq!(
            block(&app, passed + IVec3::X).as_deref(),
            Some(TILLED_DIRT_ID),
            "the row beside is not run over"
        );
    }
}

#[test]
fn running_through_shallow_water_treads_the_tilled_dirt_under_it() {
    // specification/FLUIDS.md, The player and water: the player can run in
    // water, as on land.
    let mut yard = field();
    for x in -2..=2 {
        for z in -20..=2 {
            yard.set(
                IVec3::new(x, 65, z),
                Some(crate::blocks::breaking::WATER_ID),
            );
        }
    }
    let mut app = app_in_the_yard(GameMode::Survival, yard);
    for passed in go_ahead(&mut app, true) {
        assert_eq!(block(&app, passed).as_deref(), Some(DIRT_ID), "{passed}");
    }
}

#[test]
fn flying_or_swimming_fast_along_tilled_dirt_leaves_it_as_it_is() {
    // Low over the ground, with the feet on it, but not running across it.
    for swimming in [false, true] {
        let mut yard = field();
        if swimming {
            for x in -2..=2 {
                for z in -20..=2 {
                    for y in 65..=67 {
                        yard.set(IVec3::new(x, y, z), Some(crate::blocks::breaking::WATER_ID));
                    }
                }
            }
        }
        let mut app = app_in_the_yard(GameMode::Creative, yard);
        let mut bodies = app.world_mut().query::<&mut Body>();
        for mut body in bodies.iter_mut(app.world_mut()) {
            body.flying = !swimming;
        }
        // Flying is fast enough to leave the field, which ends at -20.
        let passed = go_ahead(&mut app, true);
        for passed in passed.into_iter().filter(|pos| pos.z >= -20) {
            assert_eq!(block(&app, passed).as_deref(), Some(TILLED_DIRT_ID));
        }
        let body = player_body(&mut app);
        assert_eq!((body.flying, body.swimming_pose), (!swimming, swimming));
        assert_eq!(body.feet.y, 65.0, "the feet are on the ground");
    }
}

#[test]
fn walking_and_standing_on_tilled_dirt_leaves_it_as_it_is() {
    let mut app = app_in_the_yard(GameMode::Survival, field());
    update(&mut app, 20);
    for passed in go_ahead(&mut app, false) {
        assert_eq!(block(&app, passed).as_deref(), Some(TILLED_DIRT_ID));
    }
    assert_eq!(block(&app, UNDER_FEET).as_deref(), Some(TILLED_DIRT_ID));
}

#[test]
fn a_crop_on_trodden_tilled_dirt_breaks_and_gives_its_harvest() {
    // game-mechanics/CROPS.md, Crops: grown wheat gives 2 to 3 wheat seeds
    // and 2 to 3 wheat.
    let above = UNDER_FEET + IVec3::Y;
    let mut yard = field();
    yard.set(above, Some(WHEAT_CROP));
    yard.states.insert(above, crops::stage_states(GROWN_STAGE));
    let mut app = app_in_the_yard(GameMode::Survival, yard);
    jump(&mut app);
    assert_eq!(block(&app, above), None, "the crop is gone");
    assert_eq!(block(&app, UNDER_FEET).as_deref(), Some(DIRT_ID));
    let dropped = &app.world().resource::<Yard>().dropped;
    for id in [WHEAT_SEEDS_ID, WHEAT_ID] {
        let count: u32 = dropped
            .iter()
            .filter(|(_, stack)| stack.id == id)
            .map(|(_, stack)| stack.count)
            .sum();
        assert!((2..=3).contains(&count), "{count} of {id}");
    }
}

#[test]
fn the_block_under_a_player_is_the_nearest_one_that_holds_them() {
    let solid_at = |solid: &'static [IVec3]| {
        move |pos: IVec3| match solid.contains(&pos) {
            true => Collision::FULL,
            false => Collision::Passable,
        }
    };
    const NEAR: IVec3 = IVec3::new(0, 64, 0);
    const FAR: IVec3 = IVec3::new(1, 64, 0);
    let feet = Vec3::new(0.9, 65.0, 0.5);
    assert_eq!(block_under(feet, solid_at(&[NEAR, FAR])), Some(NEAR));
    assert_eq!(
        block_under(feet, solid_at(&[FAR])),
        Some(FAR),
        "standing over an edge"
    );
    assert_eq!(block_under(feet, solid_at(&[])), None);
    let in_the_air = feet + Vec3::Y * 0.5;
    assert_eq!(block_under(in_the_air, solid_at(&[NEAR, FAR])), None);
}

#[test]
fn a_block_under_the_feet_that_does_not_hold_them_is_not_stood_on() {
    const DIRT: IVec3 = IVec3::new(0, 64, 0);
    const OTHER: IVec3 = IVec3::new(1, 64, 0);
    let beside = |other: Collision| {
        move |pos: IVec3| match pos {
            DIRT => Collision::FULL,
            OTHER => other,
            _ => Collision::Passable,
        }
    };
    // The middle of the feet is over the low half of stairs.
    let stairs = Collision::Stairs {
        facing: Facing::North,
    };
    let feet = Vec3::new(1.2, 65.0, 0.1);
    assert_eq!(block_under(feet, beside(stairs)), Some(DIRT));
}

#[test]
fn a_wall_the_player_only_touches_is_not_stood_on_in_the_air() {
    let wall = |pos: IVec3| match pos.x {
        0 => Collision::FULL,
        _ => Collision::Passable,
    };
    // 1.3 - 0.3 rounds to just below 1, inside the wall's column.
    let feet = Vec3::new(1.3, 64.5, 0.5);
    assert_eq!(block_under(feet, wall), None);
}

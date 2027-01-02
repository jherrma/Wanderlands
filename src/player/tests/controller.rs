//! Play with a simulated controller (`specification/CONTROLS.md`, Controller).
//! Each update of the test world is one tick.

use bevy::input::InputPlugin;

use super::*;
use crate::controls::bindings::{Bindings, Trigger};
use crate::controls::simulated::{connect, push_stick, set_button, set_key, set_mouse_button, tap};

const LEFT: bool = true;
const RIGHT: bool = false;
const STONE: &str = "wanderlands:block:stone";

/// A test world with a controller connected, and the player standing still.
fn play(mode: GameMode, yard: Yard) -> (App, Entity) {
    let mut app = app_in_the_yard_with(mode, yard, InputPlugin);
    let pad = connect(&mut app);
    (app, pad)
}

fn update(app: &mut App, ticks: u32) {
    for _ in 0..ticks {
        app.update();
    }
}

/// How far the player gets in one second with the input held now, over the
/// ground.
fn moved_in_a_second(app: &mut App) -> Vec3 {
    // One update for the input to be seen.
    app.update();
    let from = player_body(app).feet;
    update(app, 20);
    (player_body(app).feet - from).with_y(0.0)
}

fn degrees_turned_in_a_second(app: &mut App) -> Vec2 {
    let before = player_body(app);
    update(app, 20);
    let after = player_body(app);
    // To the right and up.
    Vec2::new(before.yaw - after.yaw, after.pitch - before.pitch) * 180.0 / std::f32::consts::PI
}

#[test]
fn the_left_stick_walks_wherever_it_is_pushed_as_fast_as_it_is_pushed() {
    // specification/CONTROLS.md, Controller: half pushed is half the walking
    // speed. The player looks along -Z, so a push up walks to -Z and one to the
    // right to +X. The last one is a corner, which not every stick reaches: no
    // spec names it, and nothing walks faster than W.
    let (mut app, pad) = play(GameMode::Survival, Yard::default());
    set_key(&mut app, KeyCode::KeyW, true);
    let by_key = moved_in_a_second(&mut app).length();
    set_key(&mut app, KeyCode::KeyW, false);
    for push in [
        Vec2::Y,
        Vec2::X,
        Vec2::NEG_Y,
        Vec2::NEG_X,
        Vec2::new(0.6, 0.8),
        Vec2::Y * 0.5,
        Vec2::new(-0.3, 0.4),
        Vec2::X * 0.2,
        Vec2::ONE,
    ] {
        push_stick(&mut app, pad, LEFT, push);
        let moved = moved_in_a_second(&mut app);
        let part = push.clamp_length_max(1.0);
        let expected = Vec3::new(part.x, 0.0, -part.y) * by_key;
        assert!(
            moved.distance(expected) < 0.01,
            "pushed to {push}: moved {moved}, not {expected}"
        );
    }
    // The keys work again after the stick, with nothing to set.
    push_stick(&mut app, pad, LEFT, Vec2::ZERO);
    assert_eq!(moved_in_a_second(&mut app), Vec3::ZERO, "the stick let go");
    set_key(&mut app, KeyCode::KeyS, true);
    assert!(moved_in_a_second(&mut app).z > 0.0, "S after the stick");
    // Both at once, against each other: the key walks at its full speed.
    push_stick(&mut app, pad, LEFT, Vec2::Y * 0.3);
    let both = moved_in_a_second(&mut app).length();
    assert!((both - by_key).abs() < 0.01, "S and the stick: {both}");
}

#[test]
fn a_stick_less_than_15_percent_off_its_centre_is_at_rest() {
    // game-mechanics/CONTROLLER.md, Dead zone: in every direction, both sticks.
    let (mut app, pad) = play(GameMode::Survival, Yard::default());
    for (off, at_rest) in [(0.14, true), (0.17, false)] {
        for direction in [Vec2::X, Vec2::NEG_Y, Vec2::splat(0.5_f32.sqrt())] {
            push_stick(&mut app, pad, RIGHT, Vec2::ZERO);
            push_stick(&mut app, pad, LEFT, direction * off);
            let still = moved_in_a_second(&mut app) == Vec3::ZERO;
            assert_eq!(still, at_rest, "the left stick {off} off along {direction}");
            push_stick(&mut app, pad, LEFT, Vec2::ZERO);
            push_stick(&mut app, pad, RIGHT, direction * off);
            let still = degrees_turned_in_a_second(&mut app) == Vec2::ZERO;
            assert_eq!(
                still, at_rest,
                "the right stick {off} off along {direction}"
            );
        }
    }
}

#[test]
fn the_right_stick_turns_the_view_faster_the_further_it_is_pushed() {
    // game-mechanics/CONTROLLER.md: 180 degrees per second at full push.
    // Pushed for a quarter of a second, so no turn goes past straight up.
    let (mut app, pad) = play(GameMode::Survival, Yard::default());
    let mut turned = |push: Vec2| {
        face(&mut app, 0.0, 0.0);
        push_stick(&mut app, pad, RIGHT, push);
        update(&mut app, 5);
        let body = player_body(&mut app);
        push_stick(&mut app, pad, RIGHT, Vec2::ZERO);
        app.update();
        Vec2::new(-body.yaw, body.pitch) * 180.0 / std::f32::consts::PI
    };
    let right = turned(Vec2::X);
    assert!(right.distance(Vec2::new(45.0, 0.0)) < 0.1, "right: {right}");
    let up = turned(Vec2::Y);
    assert!(up.distance(Vec2::new(0.0, 45.0)) < 0.1, "up: {up}");
    let (less, more) = (turned(Vec2::X * 0.4), turned(Vec2::X * 0.7));
    assert!(
        0.0 < less.x && less.x < more.x && more.x < right.x,
        "{less}, {more} and {right}"
    );
}

#[test]
fn the_turn_speed_setting_sets_how_fast_the_right_stick_turns_the_view_at_once() {
    // specification/CONTROLS.md, Looking and aiming; game-mechanics/CONTROLLER.md:
    // degrees per second at full push, 60 at the slowest and 360 at the fastest.
    let (mut app, pad) = play(GameMode::Survival, Yard::default());
    push_stick(&mut app, pad, RIGHT, Vec2::X);
    app.update();
    for speed in [60, 360] {
        app.insert_resource(TurnSpeeds {
            stick: (speed as f32).to_radians(),
            ..default()
        });
        // A quarter of a second, with the stick held all the while.
        let before = player_body(&mut app).yaw;
        update(&mut app, 5);
        let turned = (before - player_body(&mut app).yaw).to_degrees();
        let wanted = speed as f32 / 4.0;
        assert!(
            (turned - wanted).abs() < 0.1,
            "{speed}: {turned}, not {wanted}"
        );
    }
}

#[test]
fn pressing_the_left_stick_in_runs_until_the_stick_no_longer_points_ahead() {
    let (mut app, pad) = play(GameMode::Survival, Yard::default());
    push_stick(&mut app, pad, LEFT, Vec2::Y);
    let walked = moved_in_a_second(&mut app).length();
    tap(&mut app, pad, GamepadButton::LeftThumb);
    let ran = moved_in_a_second(&mut app).length();
    assert!(ran > 1.2 * walked, "ran {ran}, walked {walked}");
    push_stick(&mut app, pad, LEFT, Vec2::Y * 0.5);
    let half = moved_in_a_second(&mut app).length();
    assert!(
        (half - ran / 2.0).abs() < 0.01,
        "half pushed it runs half as fast: {half}, not half of {ran}"
    );
    push_stick(&mut app, pad, LEFT, Vec2::X);
    let aside = moved_in_a_second(&mut app).length();
    assert!(
        (aside - walked).abs() < 0.01,
        "to the side it walks: {aside}"
    );
}

#[test]
fn the_bottom_face_button_jumps_and_the_right_one_ducks() {
    let (mut app, pad) = play(GameMode::Survival, Yard::default());
    let ground = player_body(&mut app).feet.y;
    tap(&mut app, pad, GamepadButton::South);
    assert!(player_body(&mut app).feet.y > ground, "in the air");
    wait_a_second(&mut app);
    set_button(&mut app, pad, GamepadButton::East, true);
    update(&mut app, 2);
    assert!(player_body(&mut app).ducking, "ducks while it is held");
    set_button(&mut app, pad, GamepadButton::East, false);
    update(&mut app, 2);
    assert!(!player_body(&mut app).ducking, "stands up again");
}

#[test]
fn in_creative_the_bottom_face_button_twice_quickly_flies_and_then_it_rises() {
    let (mut app, pad) = play(GameMode::Creative, Yard::default());
    let twice = |app: &mut App| {
        for _ in 0..2 {
            tap(app, pad, GamepadButton::South);
        }
        app.update();
    };
    twice(&mut app);
    assert!(player_body(&mut app).flying, "it starts flying");
    for (button, up) in [(GamepadButton::South, true), (GamepadButton::East, false)] {
        wait_a_second(&mut app);
        let from = player_body(&mut app).feet.y;
        set_button(&mut app, pad, button, true);
        update(&mut app, 3);
        set_button(&mut app, pad, button, false);
        update(&mut app, 2);
        let rose = player_body(&mut app).feet.y - from;
        assert!(if up { rose > 0.0 } else { rose < 0.0 }, "{button:?}");
    }
    wait_a_second(&mut app);
    twice(&mut app);
    assert!(!player_body(&mut app).flying, "it stops flying");
}

#[test]
fn holding_d_pad_left_keeps_the_player_from_walking_off_an_edge() {
    let mut yard = Yard::default();
    for x in -1..=1 {
        for z in -9..=-2 {
            for y in 60..=64 {
                yard.set(IVec3::new(x, y, z), None);
            }
        }
    }
    let (mut app, pad) = play(GameMode::Survival, yard);
    let ground = player_body(&mut app).feet.y;
    set_button(&mut app, pad, GamepadButton::DPadLeft, true);
    push_stick(&mut app, pad, LEFT, Vec2::Y);
    update(&mut app, 20);
    assert_eq!(player_body(&mut app).feet.y, ground, "stopped at the edge");
    set_button(&mut app, pad, GamepadButton::DPadLeft, false);
    update(&mut app, 20);
    assert!(
        player_body(&mut app).feet.y < ground,
        "walks off without it"
    );
}

#[test]
fn holding_the_right_trigger_breaks_one_block_after_the_other() {
    let mut yard = Yard::default();
    for x in [3, 4] {
        yard.set(IVec3::new(x, 66, 0), Some("wanderlands:block:dirt"));
    }
    let (mut app, pad) = play(GameMode::Survival, yard);
    look_east(&mut app);
    set_button(&mut app, pad, GamepadButton::RightTrigger2, true);
    // Twice the 15 ticks dirt takes by hand, the pause of 6 ticks between them
    // (game-mechanics/BREAKING-TIMES.md, Pause and slowdown), and a few to turn to the next.
    update(&mut app, 41);
    let places: Vec<_> = broken(&app).iter().map(|block| block.pos.x).collect();
    assert_eq!(places, [3, 4]);
}

#[test]
fn the_right_trigger_hits_the_pointed_creature() {
    let (mut app, pad) = play(GameMode::Survival, Yard::default());
    let creature = creature_ahead(&mut app, 2.0);
    app.update();
    let before = health(&app, creature);
    tap(&mut app, pad, GamepadButton::RightTrigger2);
    assert!(health(&app, creature) < before);
}

#[test]
fn holding_the_button_hits_at_once_and_then_every_10_ticks() {
    // game-mechanics/CONTROLLER.md: every 10 ticks, for the right trigger and
    // the left mouse button alike.
    for trigger in [true, false] {
        let (mut app, pad) = play(GameMode::Survival, Yard::default());
        // Near enough that it stays in reach when hits push it back.
        let creature = creature_ahead(&mut app, 0.5);
        set_health(&mut app, creature, 100.0);
        app.update();
        if trigger {
            set_button(&mut app, pad, GamepadButton::RightTrigger2, true);
        } else {
            set_mouse_button(&mut app, MouseButton::Left, true);
        }
        let mut before = health(&app, creature);
        let mut hits = Vec::new();
        for tick in 0..=25 {
            app.update();
            let now = health(&app, creature);
            if now < before {
                hits.push(tick);
            }
            before = now;
        }
        assert_eq!(hits, [0, 10, 20], "trigger: {trigger}");
    }
}

/// Holds the left trigger, or the right mouse button, or lets go of it.
fn set_use(app: &mut App, pad: Entity, trigger: bool, held: bool) {
    if trigger {
        set_button(app, pad, GamepadButton::LeftTrigger2, held);
    } else {
        set_mouse_button(app, MouseButton::Right, held);
    }
}

#[test]
fn holding_the_button_places_at_once_and_then_every_4_ticks() {
    // game-mechanics/CONTROLLER.md: every 4 ticks, for the left trigger and
    // the right mouse button alike. A row grows from the block looked at
    // toward the player.
    for trigger in [true, false] {
        let end = IVec3::new(4, 66, 0);
        let (mut app, pad) = play(GameMode::Creative, yard_with(end, STONE));
        holding(&mut app, &[(0, ItemStack::of_block(STONE, 1))], 0);
        look_east(&mut app);
        let placed = |app: &App| {
            (1..4)
                .filter(|&x| block(app, IVec3::new(x, 66, 0)).is_some())
                .count()
        };
        set_use(&mut app, pad, trigger, true);
        app.update();
        let mut row = vec![placed(&app)];
        for _ in 0..8 {
            app.update();
            row.push(placed(&app));
        }
        assert_eq!(row, [1, 1, 1, 1, 2, 2, 2, 2, 3], "trigger: {trigger}");
    }
}

#[test]
fn a_door_reacts_once_for_each_press_however_long_it_is_held() {
    // specification/CONTROLS.md, Controller: for the left trigger and the
    // right mouse button alike.
    for trigger in [true, false] {
        let (mut app, pad) = play(GameMode::Creative, door_yard(true));
        for open in [true, false] {
            look_at(&mut app, DOOR);
            set_use(&mut app, pad, trigger, true);
            for tick in 0..20 {
                app.update();
                assert_eq!(
                    door_at(&app, DOOR).map(|door| door.open),
                    Some(open),
                    "trigger: {trigger}, held for {tick} ticks"
                );
            }
            set_use(&mut app, pad, trigger, false);
            app.update();
        }
    }
}

#[test]
fn a_button_held_since_it_placed_a_door_does_not_open_it() {
    // specification/CONTROLS.md, Controller: a usable block reacts to a press,
    // and this press has placed the door.
    let (mut app, pad) = play(GameMode::Creative, door_yard(false));
    let door = ItemStack::new(crate::blocks::kinds::door::ITEM_ID, 1);
    holding(&mut app, &[(0, door)], 0);
    look_at(&mut app, AHEAD);
    set_use(&mut app, pad, true, true);
    app.update();
    // The door just placed is what the player points at now.
    look_at(&mut app, DOOR);
    update(&mut app, 20);
    assert_eq!(door_at(&app, DOOR).map(|door| door.open), Some(false));
}

#[test]
fn a_button_still_held_when_a_screen_closes_does_not_open_it_again() {
    // No spec states this: without it, a player who holds the button a moment
    // too long could not leave the workbench.
    let (mut app, pad) = play(GameMode::Survival, yard_with(AHEAD, WORKBENCH));
    look_east(&mut app);
    set_use(&mut app, pad, true, true);
    update(&mut app, 2);
    let overlay = |app: &App| *app.world().resource::<State<InGameOverlay>>().get();
    assert_eq!(overlay(&app), InGameOverlay::Workbench);
    app.world_mut()
        .resource_mut::<NextState<InGameOverlay>>()
        .set(InGameOverlay::None);
    update(&mut app, 20);
    assert_eq!(overlay(&app), InGameOverlay::None);
}

#[test]
fn holding_the_left_trigger_eats_and_plants_nothing_meanwhile() {
    // specification/FOOD-AND-HUNGER.md, Eating: held for its time, one item is
    // eaten. The repeats of the held button neither start it over nor plant
    // the potato when the player looks at tilled dirt meanwhile.
    let (mut app, pad) = play(GameMode::Survival, yard_with(AHEAD, TILLED_DIRT));
    set_hunger(&mut app, 10);
    let potato = |count| ItemStack::new("wanderlands:item:potato", count);
    holding(&mut app, &[(0, potato(3))], 0);
    face(&mut app, 0.0, 0.0);
    set_use(&mut app, pad, true, true);
    app.update();
    assert!(is_eating(&mut app));
    look_east(&mut app);
    update(&mut app, eating::EATING_TICKS);
    assert_eq!(hotbar_slot(&app, 0), Some(potato(2)), "one eaten");
    assert_eq!(block(&app, AHEAD + IVec3::Y), None, "none planted");
}

#[test]
fn the_button_that_closes_a_screen_does_not_also_jump() {
    // specification/CONTROLS.md, Default layout: on a screen the bottom face
    // button confirms; it jumps in play. That it needs a new press after the
    // screen closed is our own choice.
    let (mut app, pad) = play(GameMode::Survival, Yard::default());
    let set_overlay = |app: &mut App, overlay| {
        app.world_mut()
            .resource_mut::<NextState<InGameOverlay>>()
            .set(overlay);
        app.update();
    };
    set_overlay(&mut app, InGameOverlay::Inventory);
    let ground = player_body(&mut app).feet.y;
    set_button(&mut app, pad, GamepadButton::South, true);
    app.update();
    set_overlay(&mut app, InGameOverlay::None);
    update(&mut app, 4);
    assert_eq!(player_body(&mut app).feet.y, ground, "still held");
    set_button(&mut app, pad, GamepadButton::South, false);
    app.update();
    set_button(&mut app, pad, GamepadButton::South, true);
    update(&mut app, 4);
    assert!(player_body(&mut app).feet.y > ground, "pressed anew");
}

#[test]
fn changed_keys_and_buttons_work_in_play_at_once() {
    // specification/CONTROLS.md, Changing the keys: running follows the key that
    // moves forwards.
    let (mut app, pad) = play(GameMode::Survival, Yard::default());
    set_key(&mut app, KeyCode::KeyW, true);
    let walked = moved_in_a_second(&mut app).length();
    let mut bindings = app.world_mut().resource_mut::<Bindings>();
    bindings.give_trigger(Action::Forward, Trigger::Key(KeyCode::KeyI), None);
    bindings.give_button(Action::Jump, GamepadButton::DPadUp);
    assert_eq!(moved_in_a_second(&mut app), Vec3::ZERO, "W, still held");
    set_key(&mut app, KeyCode::KeyW, false);
    set_key(&mut app, KeyCode::KeyI, true);
    let by_new_key = moved_in_a_second(&mut app).length();
    assert!((by_new_key - walked).abs() < 0.01, "{by_new_key}");
    for held in [false, true, false, true] {
        set_key(&mut app, KeyCode::KeyI, held);
        app.update();
    }
    let ran = moved_in_a_second(&mut app).length();
    assert!(ran > walked * 1.1, "pressed twice: {ran}");
    let ground = player_body(&mut app).feet.y;
    set_button(&mut app, pad, GamepadButton::DPadUp, true);
    update(&mut app, 4);
    assert!(
        player_body(&mut app).feet.y > ground,
        "the new button jumps"
    );
}

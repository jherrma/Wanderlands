//! What a guest does in the world counts for everyone, and the host decides.

use bevy::math::ops;

use super::slots::{
    all_sand, answer, click, frames, give, open, overlay, put_chest, sand, set_block,
};
use super::*;
use crate::app_state::InGameOverlay;
use crate::blocks::kinds::chest::{CHEST_ID, ChestPlaces};
use crate::blocks::kinds::door::panel_at;
use crate::blocks::kinds::workbench::WORKBENCH_ID;
use crate::controls::Action;
use crate::inventory::Slot;
use crate::inventory::clicks::{Click, ScreenSlot};
use crate::modes::GameMode;
use crate::player::breaking::BreakProgress;
use crate::player::eating::{EATING_TICKS, Eating};
use crate::player::hunger::PlayerHunger;
use crate::player::input::PlayerInput;
use crate::player::pointing::eye_and_view;
use crate::player::screens::OpenScreen;
use crate::player::testing::OwnPlayer;
use crate::protocol::{BlockPlace, BreakStart, BreakStop, DenyCode, Face, Use, UseStop, UseTarget};

const SAND_BLOCK: &str = "wanderlands:block:sand";
const DIRT_BLOCK: &str = "wanderlands:block:dirt";
const BREAD: &str = "wanderlands:item:bread";

pub(super) fn start(app: &App) -> IVec3 {
    let start = app.world().resource::<MadeWorld>().start_feet();
    start.floor().as_ivec3()
}

/// The block at `place`, `None` for air.
pub(super) fn block(app: &App, place: IVec3) -> Option<String> {
    let world = app.world().resource::<MadeWorld>();
    world.block_id(place).map(str::to_owned)
}

/// The player at `app`'s computer looks at `point`.
pub(super) fn look_at(app: &mut App, point: Vec3) {
    let mut body = app.own_mut::<Body>();
    let to = point - eye_and_view(&body).0;
    body.yaw = ops::atan2(-to.x, -to.z);
    body.pitch = ops::atan2(to.y, to.xz().length());
}

/// They hold `action` for `ticks` frames, pressing it in the first.
pub(super) fn hold_for(party: &mut Party, action: Action, ticks: usize) {
    for tick in 0..ticks {
        let mut input = PlayerInput::default();
        input.hold(action);
        if tick == 0 {
            input.trigger(action, 1);
        }
        *party.visitor.own_mut::<PlayerInput>() = input;
        party.frame();
    }
    *party.visitor.own_mut::<PlayerInput>() = PlayerInput::default();
    frames(party, 4);
}

// Issue #1236: breaking, picking up and placing work for a guest, and everyone sees
// the result.
#[test]
fn a_guest_breaks_a_block_picks_it_up_and_places_it() {
    let (mut party, anna) = Party::walking();
    let place = start(&party.app) + IVec3::new(0, 0, -2);
    set_block(&mut party.app, place, SAND_BLOCK);
    frames(&mut party, 3);
    look_at(&mut party.visitor, place.as_vec3() + Vec3::splat(0.5));
    hold_for(&mut party, Action::Break, 40);
    let input = party.app.world().get::<PlayerInput>(anna);
    assert!(input.is_some_and(|input| !input.pressed(Action::Break)));
    for app in [&party.app, &party.visitor] {
        assert_eq!(block(app, place).as_deref(), None);
    }
    // They step onto it.
    let mut entity = party.app.world_mut().entity_mut(anna);
    entity.insert(Body::at(place.as_vec3() + Vec3::new(0.5, 0.0, 0.5), 0.0));
    frames(&mut party, 10);
    assert_eq!(
        party.visitor.own::<Inventory>().item_in_hand(),
        Some(&sand(1))
    );

    let ground = place + IVec3::new(0, -1, -2);
    look_at(
        &mut party.visitor,
        ground.as_vec3() + Vec3::new(0.5, 1.0, 0.5),
    );
    hold_for(&mut party, Action::Use, 2);
    for app in [&party.app, &party.visitor] {
        assert_eq!(block(app, ground + IVec3::Y).as_deref(), Some(SAND_BLOCK));
    }
    assert_eq!(party.visitor.own::<Inventory>().item_in_hand(), None);
}

// game-mechanics/BREAKING-TIMES.md: in creative mode a block breaks at once.
#[test]
fn a_tap_breaks_a_block_in_creative_mode_also_when_it_arrives_as_one() {
    let (mut party, guest, _) = Party::with_guest_by_hand();
    party.app.play_in(GameMode::Creative);
    let place = start(&party.app) + IVec3::new(0, 0, -2);
    set_block(&mut party.app, place, STONE_ID);
    guest.send(&start_break(place));
    guest.send(&ClientMessage::BreakStop(BreakStop { sequence: 2 }));
    frames(&mut party, 3);
    assert_eq!(block(&party.app, place).as_deref(), None);
}

// Issue #1383: placing, opening a chest and clicking in it show without a wait for the
// next tick. No time passes here, so there is none.
#[test]
fn a_guest_sees_what_they_do_before_the_next_tick() {
    let (mut party, anna) = Party::walking();
    give(&mut party, anna, sand(3));
    let places = put_chest(&mut party.app, sand(5));
    let ground = start(&party.app) + IVec3::new(0, -1, -4);
    frames(&mut party, 3);
    party.each_frame_takes(Duration::ZERO);
    look_at(
        &mut party.visitor,
        ground.as_vec3() + Vec3::new(0.5, 1.0, 0.5),
    );
    hold_for(&mut party, Action::Use, 1);
    let placed = block(&party.visitor, ground + IVec3::Y);
    assert_eq!(placed.as_deref(), Some(SAND_BLOCK));
    let left = party.visitor.own::<Inventory>().item_in_hand().cloned();
    assert_eq!(left, Some(sand(2)));

    look_at(
        &mut party.visitor,
        places.upper.as_vec3() + Vec3::splat(0.5),
    );
    hold_for(&mut party, Action::Use, 1);
    assert_eq!(overlay(&party.visitor), InGameOverlay::Chest);
    click(&mut party.visitor, ScreenSlot::Chest(0), Click::Left);
    frames(&mut party, 2);
    assert_eq!(party.visitor.own::<HeldStack>().0, Some(sand(5)));
}

// specification/CONTROLS.md, Controller: holding the button on places again.
#[test]
fn a_guest_places_again_and_again_while_they_hold_the_button() {
    let (mut party, anna) = Party::walking();
    give(&mut party, anna, sand(9));
    let ground = start(&party.app) + IVec3::new(0, -1, -4);
    look_at(
        &mut party.visitor,
        ground.as_vec3() + Vec3::new(0.5, 1.0, 0.5),
    );
    hold_for(&mut party, Action::Use, 7);
    let placed = 9 - all_sand(&mut party.app);
    assert_eq!(placed, 2, "at the press and once from holding on");
}

// specification/CONTROLS.md, Controller: a usable block reacts to the press alone.
#[test]
fn a_door_turns_once_while_a_guest_holds_the_button() {
    let (mut party, anna) = Party::walking();
    give(
        &mut party,
        anna,
        ItemStack::new("wanderlands:item:wooden_door", 2),
    );
    let ground = start(&party.app) + IVec3::new(0, -1, -3);
    look_at(
        &mut party.visitor,
        ground.as_vec3() + Vec3::new(0.5, 1.0, 0.5),
    );
    hold_for(&mut party, Action::Use, 1);
    let door = ground + IVec3::Y;
    let is_open = |app: &App| {
        let world = app.world().resource::<MadeWorld>();
        world.block_states(door).get("open").map(str::to_owned)
    };
    let closed = is_open(&party.app);
    assert!(closed.is_some(), "the door stands");
    look_at(
        &mut party.visitor,
        door.as_vec3() + Vec3::new(0.5, 0.5, 0.95),
    );
    // As long as it takes to use it again by holding on, but not twice.
    hold_for(&mut party, Action::Use, 7);
    let opened = is_open(&party.visitor);
    assert_ne!(opened, closed);
    assert_eq!(opened, is_open(&party.app));
    // Its panel stands elsewhere now that it is open.
    let panel = panel_at(party.visitor.world().resource::<MadeWorld>(), door);
    let Some((low, high)) = panel else {
        unreachable!("the door stands");
    };
    look_at(&mut party.visitor, low.midpoint(high));
    hold_for(&mut party, Action::Use, 1);
    assert_eq!(
        is_open(&party.visitor),
        closed,
        "a new press turns it again"
    );
}

// specification/FOOD-AND-HUNGER.md, Eating.
#[test]
fn a_guest_eats_as_long_as_they_hold_the_button() {
    let (mut party, anna) = Party::walking();
    let hungry = PlayerHunger {
        points: 5,
        ..default()
    };
    party.app.world_mut().entity_mut(anna).insert(hungry);
    give(&mut party, anna, ItemStack::new(BREAD, 1));
    let bread = |party: &Party| {
        let held = party.visitor.own::<Inventory>().item_in_hand();
        held.map_or(0, |held| held.count)
    };
    let lasts = EATING_TICKS as usize;
    hold_for(&mut party, Action::Use, lasts - 5);
    assert_eq!(
        (bread(&party), party.visitor.own::<PlayerHunger>().points),
        (1, 5)
    );
    assert!(party.visitor.own_if_any::<Eating>().is_none());

    let mut seen = Vec::new();
    for tick in 0..lasts + 5 {
        let mut input = PlayerInput::default();
        input.hold(Action::Use);
        input.trigger(Action::Use, i32::from(tick == 0));
        *party.visitor.own_mut::<PlayerInput>() = input;
        party.frame();
        seen.extend(party.visitor.own_if_any::<Eating>().map(|it| it.ticks));
    }
    assert!(
        seen.len() > lasts / 2 && seen.is_sorted(),
        "they see it: {seen:?}"
    );
    *party.visitor.own_mut::<PlayerInput>() = PlayerInput::default();
    frames(&mut party, 8);
    assert_eq!(bread(&party), 0);
    assert!(party.visitor.own::<PlayerHunger>().points > 5);
}

// PROTOCOL.md, Playing: a screen of a block needs reach for as long as it is open.
#[test]
fn a_guest_opens_a_chest_and_it_closes_when_they_get_out_of_reach() {
    let (mut party, anna) = Party::walking();
    let places = put_chest(&mut party.app, sand(10));
    frames(&mut party, 3);
    look_at(
        &mut party.visitor,
        places.upper.as_vec3() + Vec3::splat(0.5),
    );
    hold_for(&mut party, Action::Use, 1);
    assert_eq!(overlay(&party.visitor), InGameOverlay::Chest);
    if let Some(mut body) = party.app.world_mut().get_mut::<Body>(anna) {
        body.feet.x -= 6.0;
    }
    frames(&mut party, 5);
    assert_eq!(overlay(&party.visitor), InGameOverlay::None);
    let open = party.app.world().get::<OpenScreen>(anna);
    assert!(open.is_some_and(OpenScreen::acts));
}

// specification/INTERFACE.md, Screens with slots; issue #1371: it closes for the
// host too, and as at any other closing the grid goes back and the pointer drops.
#[test]
fn a_hosts_workbench_out_of_reach_closes_as_when_they_close_it() {
    let (mut party, anna) = Party::walking();
    let host = party.app.own_entity();
    let place = start(&party.app) + IVec3::X * 2;
    set_block(&mut party.app, place, WORKBENCH_ID);
    let places = ChestPlaces::single(place);
    open(&mut party.app, host, InGameOverlay::Workbench, places);
    frames(&mut party, 3);
    assert_eq!(overlay(&party.app), InGameOverlay::Workbench);
    let mut inventory = party.app.own_mut::<Inventory>();
    inventory.show(Slot::Craft(8), Some(sand(3)));
    party.app.own_mut::<HeldStack>().0 = Some(sand(2));
    // Anna stays beside the host: an item that a player is further from can be
    // picked up by everyone.
    for player in [host, anna] {
        if let Some(mut body) = party.app.world_mut().get_mut::<Body>(player) {
            body.feet.x -= 6.0;
        }
    }
    frames(&mut party, 3);
    assert_eq!(overlay(&party.app), InGameOverlay::None);
    let inventory = party.app.own::<Inventory>();
    assert_eq!(inventory.get(Slot::Hotbar(0)), Some(&sand(3)), "given back");
    assert_eq!(party.app.own::<HeldStack>().0, None);
    let lying = party.app.world().resource::<MadeWorld>().items();
    let lying: Vec<_> = lying.iter().map(|item| &item.stack).collect();
    assert_eq!(lying, [&sand(2)], "dropped");
}

// specification/MULTIPLAYER.md, Playing together: when two players want the same
// place, one gets it.
#[test]
fn two_players_who_place_at_one_place_use_up_one_item() {
    let (mut party, anna) = Party::walking();
    let ground = start(&party.app) + IVec3::new(0, -1, -3);
    let host = party.app.own_entity();
    for player in [host, anna] {
        give(&mut party, player, sand(3));
    }
    let point = ground.as_vec3() + Vec3::new(0.5, 1.0, 0.5);
    look_at(&mut party.app, point);
    look_at(&mut party.visitor, point);
    let mut press = PlayerInput::default();
    press.trigger(Action::Use, 1);
    for app in [&mut party.visitor, &mut party.app] {
        *app.own_mut::<PlayerInput>() = press.clone();
    }
    party.frame();
    for app in [&mut party.visitor, &mut party.app] {
        app.own_mut::<PlayerInput>().end_frame();
    }
    frames(&mut party, 4);
    let placed = |y| block(&party.app, ground + IVec3::Y * y).as_deref() == Some(SAND_BLOCK);
    let placed = (1..4).filter(|y| placed(*y)).count() as u32;
    assert!(placed > 0);
    assert_eq!(all_sand(&mut party.app) + placed, 6);
}

fn start_break(place: IVec3) -> ClientMessage {
    ClientMessage::BreakStart(BreakStart {
        sequence: 1,
        place: BlockPlace::new(place).unwrap_or_else(|| unreachable!("{place}")),
        face: Face::South,
    })
}

fn use_on(place: IVec3) -> ClientMessage {
    let place = BlockPlace::new(place).unwrap_or_else(|| unreachable!("{place}"));
    let face = Face::South;
    ClientMessage::Use(Use {
        sequence: 1,
        target: UseTarget::Block { place, face },
        slot: Within::new(0).unwrap_or_else(|| unreachable!("it is the first")),
    })
}

// PROTOCOL.md, Playing: reach, sight, and that the player acts at all. AGENTS.md rule
// 35.
#[test]
fn a_guest_does_nothing_beyond_their_reach_or_through_a_wall() {
    let (mut party, mut guest, ben) = Party::with_guest_by_hand();
    give(&mut party, ben, sand(3));
    let start = start(&party.app);
    let (near, behind) = (start + IVec3::new(0, 1, -2), start + IVec3::new(0, 1, -3));
    let far = start + IVec3::new(0, 1, -7);
    for place in [near, behind, far] {
        set_block(&mut party.app, place, CHEST_ID);
    }
    let none = InGameOverlay::None;
    for (case, place, screen, code) in [
        ("too far", far, none, DenyCode::Reach),
        ("behind another", behind, none, DenyCode::Reach),
        ("nothing there", near + IVec3::Y * 3, none, DenyCode::Reach),
        ("no such land", IVec3::MAX.with_y(3), none, DenyCode::Reach),
        ("while dead", near, InGameOverlay::Death, DenyCode::NotNow),
        (
            "with a screen",
            near,
            InGameOverlay::Inventory,
            DenyCode::NotNow,
        ),
    ] {
        open(&mut party.app, ben, screen, ChestPlaces::single(near));
        frames(&mut party, 2);
        for wish in [start_break(place), use_on(place)] {
            guest.send(&wish);
            frames(&mut party, 1);
            assert_eq!(answer(&mut guest, 1), Some(Err(code)), "{case}");
        }
        frames(&mut party, 40);
        for place in [near, behind, far] {
            assert_eq!(
                block(&party.app, place).as_deref(),
                Some(CHEST_ID),
                "{case}"
            );
        }
        assert_eq!(all_sand(&mut party.app), 3, "{case}");
        guest.send(&ClientMessage::UseStop(UseStop { sequence: 2 }));
    }
}

// PROTOCOL.md, Playing: the server counts the breaking time.
#[test]
fn a_guest_who_begins_again_and_again_breaks_no_faster() {
    let (mut party, guest, _) = Party::with_guest_by_hand();
    let place = start(&party.app) + IVec3::new(0, 1, -2);
    set_block(&mut party.app, place, STONE_ID);
    set_block(
        &mut party.app,
        place + IVec3::Y,
        "wanderlands:block:bedrock",
    );
    guest.send(&start_break(place + IVec3::Y));
    // game-mechanics/BREAKING-TIMES.md: stone takes 7.5 s by hand.
    for _ in 0..145 {
        guest.send(&start_break(place));
        party.frame();
    }
    assert_eq!(block(&party.app, place).as_deref(), Some(STONE_ID));
    frames(&mut party, 15);
    assert_eq!(block(&party.app, place).as_deref(), None);
}

// PROTOCOL.md, Playing: a denied `BreakStart` ends the break before it, as its player
// has turned away from that block.
#[test]
fn a_guest_who_turns_to_a_block_they_cannot_break_leaves_the_one_before() {
    let (mut party, mut guest, _) = Party::with_guest_by_hand();
    let place = start(&party.app) + IVec3::new(0, 0, -2);
    set_block(&mut party.app, place, SAND_BLOCK);
    guest.send(&start_break(place));
    frames(&mut party, 3);
    guest.send(&start_break(place + IVec3::Z * -9));
    frames(&mut party, 1);
    assert_eq!(answer(&mut guest, 1), Some(Err(DenyCode::Reach)));
    // game-mechanics/BREAKING-TIMES.md: sand takes less than a second by hand.
    frames(&mut party, 40);
    assert_eq!(block(&party.app, place).as_deref(), Some(SAND_BLOCK));
}

// PROTOCOL.md, Playing: where a player is comes to the host apart from what they do, so
// it can deny at first what it would do a moment later. The host has a screen open for
// them here, which their game does not show.
#[test]
fn a_guest_who_holds_the_button_on_breaks_a_block_that_was_denied_at_first() {
    let (mut party, anna) = Party::walking();
    let place = start(&party.app) + IVec3::new(0, 0, -2);
    set_block(&mut party.app, place, SAND_BLOCK);
    let nowhere = ChestPlaces::single(place);
    open(&mut party.app, anna, InGameOverlay::Inventory, nowhere);
    frames(&mut party, 3);
    look_at(&mut party.visitor, place.as_vec3() + Vec3::splat(0.5));
    let mut input = PlayerInput::default();
    input.hold(Action::Break);
    *party.visitor.own_mut::<PlayerInput>() = input;
    frames(&mut party, 5);
    open(&mut party.app, anna, InGameOverlay::None, nowhere);
    frames(&mut party, 40);
    assert_eq!(block(&party.app, place).as_deref(), None);
}

// game-mechanics/BREAKING-TIMES.md, Pause and slowdown: the host and the game of the guest
// count the same, with the pause after a block and while the guest jumps, so the cracks the
// guest sees are right and no block that broke for them is still there for the host.
#[test]
fn the_host_and_a_guest_agree_on_how_far_a_break_is() {
    for jumps in [false, true] {
        let (mut party, anna) = Party::walking();
        // Away from the host, whom they would point at from above. They dig straight down, so
        // that they look at the same block all through a jump.
        let feet = start(&party.app).as_vec3() + Vec3::new(4.5, 0.0, 0.5);
        let mut entity = party.app.world_mut().entity_mut(anna);
        entity.insert(Body::at(feet, 0.0));
        frames(&mut party, 10);
        assert!(
            party.visitor.own::<Body>().feet.distance(feet) < 0.1,
            "there"
        );
        let first = feet.floor().as_ivec3() - IVec3::Y;
        let blocks = [first, first - IVec3::Y];
        for place in blocks {
            set_block(&mut party.app, place, DIRT_BLOCK);
        }
        frames(&mut party, 3);
        look_at(&mut party.visitor, feet - Vec3::Y);
        let mut input = PlayerInput::default();
        input.hold(Action::Break);
        if jumps {
            input.hold(Action::Jump);
        }
        let mut broke = [Vec::new(), Vec::new()];
        for tick in 0..400_u32 {
            *party.visitor.own_mut::<PlayerInput>() = input.clone();
            party.frame();
            let guests = party.visitor.own::<BreakProgress>().stage();
            let hosts = party.app.world().get::<BreakProgress>(anna);
            let hosts = hosts.and_then(BreakProgress::stage);
            if let (Some((at, seen)), Some((place, counted))) = (guests, hosts)
                && at == place
            {
                assert!(
                    seen.abs_diff(counted) <= 1,
                    "stage {seen} and {counted} at {tick}"
                );
            }
            for (broke, app) in broke.iter_mut().zip([&party.app, &party.visitor]) {
                if blocks
                    .get(broke.len())
                    .is_some_and(|at| block(app, *at).is_none())
                {
                    broke.push(tick);
                }
            }
        }
        // Dirt takes 15 ticks by hand, and a tick or so more until the host hears of it.
        let [hosts, guests] = broke;
        assert_eq!((hosts.len(), guests.len()), (2, 2), "jumps: {jumps}");
        let between = hosts[1] - hosts[0];
        if jumps {
            assert!(hosts[0] > 20 && between > 30, "slower: {hosts:?}");
        } else {
            // The pause, and a little more for falling onto the second one.
            assert!((21..=27).contains(&between), "the pause: {hosts:?}");
        }
        assert!(guests[1] - hosts[1] <= 2, "{hosts:?} {guests:?}");
    }
}

// PROTOCOL.md, Playing: a block is broken only while it is in reach.
#[test]
fn a_guest_who_walks_away_from_a_block_does_not_break_it() {
    let (mut party, guest, ben) = Party::with_guest_by_hand();
    let place = start(&party.app) + IVec3::new(0, 1, -2);
    set_block(&mut party.app, place, STONE_ID);
    guest.send(&start_break(place));
    frames(&mut party, 20);
    if let Some(mut body) = party.app.world_mut().get_mut::<Body>(ben) {
        body.feet.z += 6.0;
    }
    frames(&mut party, 160);
    assert_eq!(block(&party.app, place).as_deref(), Some(STONE_ID));
}

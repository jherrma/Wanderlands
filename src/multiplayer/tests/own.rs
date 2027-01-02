//! The player whose own game has the world, alone or with others who can come: the same
//! rules hold for them as for a guest, and nothing they do waits.

use super::deeds::{block, look_at, start};
use super::slots::{click, open, put_chest, sand};
use super::*;
use crate::app_state::InGameOverlay;
use crate::combat::damage::Health;
use crate::controls::Action;
use crate::creatures::creature;
use crate::creatures::kinds::COW;
use crate::inventory::clicks::{Click, ScreenSlot};
use crate::player::input::PlayerInput;
use crate::player::testing::OwnPlayer;

const SAND_BLOCK: &str = "wanderlands:block:sand";

/// The game of somebody who plays alone, and that of one whose world others can come to.
/// No time passes in their frames, so there are no ticks.
fn worlds() -> [App; 2] {
    [false, true].map(|open| {
        let mut party = Party::start_with(RulesPlugins::<ChunkStore>::default());
        if !open {
            party.app.world_mut().remove_resource::<Host>();
        }
        party.app.update();
        party.each_frame_takes(Duration::ZERO);
        party.app
    })
}

/// The own player does `action` in one frame.
fn press(app: &mut App, action: Action) {
    let mut input = PlayerInput::default();
    input.hold(action);
    input.trigger(action, 1);
    *app.own_mut::<PlayerInput>() = input;
    app.update();
}

// Issue #1382: what the player does shows as quickly as when nobody could come.
#[test]
fn a_block_the_own_player_places_is_there_in_the_same_frame() {
    for mut app in worlds() {
        app.own_mut::<Inventory>().add(&sand(3));
        let ground = start(&app) + IVec3::new(0, -1, -3);
        look_at(&mut app, ground.as_vec3() + Vec3::new(0.5, 1.0, 0.5));
        press(&mut app, Action::Use);
        let placed = block(&app, ground + IVec3::Y);
        assert_eq!(placed.as_deref(), Some(SAND_BLOCK));
        assert_eq!(app.own::<Inventory>().item_in_hand(), Some(&sand(2)));
    }
}

// Issue #1382.
#[test]
fn a_creature_the_own_player_hits_is_hurt_in_the_same_frame() {
    for mut app in worlds() {
        let before = app.own::<Body>().feet + Vec3::NEG_Z * 2.0;
        let cow = app.world_mut().spawn(creature(&COW, false, before, 1.0));
        let cow = cow.id();
        look_at(&mut app, before + Vec3::Y * 0.7);
        press(&mut app, Action::Break);
        let health = app.world().get::<Health>(cow).map(|health| health.points);
        assert_eq!(health, Some(COW.health - 1.0), "a bare hand takes 1 point");
    }
}

// Issue #1382.
#[test]
fn what_the_own_player_takes_and_drops_moves_in_the_same_frame() {
    for mut app in worlds() {
        let player = app.own_entity();
        let places = put_chest(&mut app, sand(5));
        open(&mut app, player, InGameOverlay::Chest, places);
        app.update();
        click(&mut app, ScreenSlot::Chest(0), Click::Left);
        app.update();
        assert_eq!(app.own::<HeldStack>().0, Some(sand(5)));

        app.own_mut::<Inventory>().add(&sand(3));
        press(&mut app, Action::Drop);
        assert_eq!(app.own::<Inventory>().item_in_hand(), Some(&sand(2)));
        let lying = app.world().resource::<MadeWorld>().items();
        let lying: Vec<_> = lying.iter().map(|item| &item.stack).collect();
        assert_eq!(lying, [&sand(1)]);
    }
}

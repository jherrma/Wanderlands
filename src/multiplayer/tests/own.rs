//! The player whose own game has the world, alone or with others who can come: the same
//! rules hold for them as for a guest, and nothing they do waits.

use super::deeds::{block, look_at, start};
use super::slots::sand;
use super::*;
use crate::controls::Action;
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

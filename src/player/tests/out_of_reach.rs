//! A block's screen closes when its player gets out of reach of the block
//! (`specification/INTERFACE.md`, Screens with slots; the reach:
//! `game-mechanics/PLAYER.md`, Reach).

use super::*;
use crate::blocks::kinds::furnace::FURNACE_ID;

/// The screen of a player alone who opened the block at [`AHEAD`] in `yard` and was
/// then moved so that their eyes are `away` blocks from its near side.
fn screen_after_a_move(mode: GameMode, yard: Yard, away: f32) -> InGameOverlay {
    let mut app = app_in_the_yard(mode, yard);
    look_east(&mut app);
    right_click(&mut app);
    let screen = |app: &App| *app.world().resource::<State<InGameOverlay>>().get();
    assert_ne!(screen(&app), InGameOverlay::None, "it opened");
    app.own_mut::<Body>().feet.x = AHEAD.x as f32 - away;
    for _ in 0..3 {
        app.update();
    }
    screen(&app)
}

#[test]
fn a_block_screen_closes_only_out_of_reach_when_playing_alone() {
    for (block, open) in [
        (WORKBENCH, InGameOverlay::Workbench),
        (FURNACE_ID, InGameOverlay::Furnace),
        (CHEST, InGameOverlay::Chest),
    ] {
        for (mode, away, wanted) in [
            (GameMode::Survival, 4.3, open),
            (GameMode::Survival, 4.7, InGameOverlay::None),
            (GameMode::Creative, 4.7, open),
            (GameMode::Creative, 5.2, InGameOverlay::None),
        ] {
            let screen = screen_after_a_move(mode, yard_with(AHEAD, block), away);
            assert_eq!(screen, wanted, "{block}, {mode:?}, {away} away");
        }
    }
}

//! Placing: a right click puts a block against the side of the pointed block
//! that the player looks at, within the reach for blocks, never where the
//! player or a creature stands (`specification/PLAYER.md`, Breaking and
//! placing blocks; `specification/BLOCKS.md`, Placeable).
//!
//! The block placed is the block in hand. There is no inventory yet, so the
//! block in hand is a placeholder ([`PLACEHOLDER_BLOCK`]), and placing works
//! only in creative mode, where it uses up no item
//! (`specification/GAME-MODES.md`). In survival mode placing uses up one item
//! of the block, so it waits for the inventory.
//!
//! A right click on a usable block uses it instead, in every game mode, and
//! places nothing, whatever is in hand (`specification/CONTROLS.md`). Of the
//! usable blocks, only the workbench is written yet: it opens its screen.

use bevy::prelude::*;

use crate::app_state::InGameOverlay;
use crate::blocks::breaking;
use crate::blocks::kinds::stone::STONE_ID;
use crate::blocks::kinds::workbench;
use crate::creatures::body::{CreatureBody, CreatureBox};
use crate::modes::GameMode;
use crate::player::ground::BlockEditor;
use crate::player::movement::{Body, WIDTH};
use crate::player::pointing::{Pointed, PointedAt, entered_face, eye_and_view};

/// The block in hand. Placeholder until the inventory exists: stone, a
/// placeable block (`game-mechanics/BLOCKS.md`, Blocks: properties).
pub const PLACEHOLDER_BLOCK: &str = STONE_ID;

/// The box the player's body fills.
fn body_box(body: &Body) -> CreatureBox {
    let half = Vec3::new(WIDTH / 2.0, 0.0, WIDTH / 2.0);
    CreatureBox {
        min: body.feet - half,
        max: body.feet + half + Vec3::Y * body.height(),
    }
}

/// Whether `area` reaches into the block place `pos`. Touching its side is
/// not reaching into it.
fn fills_part_of(area: CreatureBox, pos: IVec3) -> bool {
    let low = pos.as_vec3();
    let high = low + Vec3::ONE;
    (0..3).all(|axis| area.min[axis] < high[axis] && area.max[axis] > low[axis])
}

/// The place a block goes when the player with `body` places it against
/// `pointed`: the place next to it through the side the player looks at.
/// `None` if no side is looked at, or if the player or one of `others` (the
/// boxes of the creatures) fills part of that place.
pub fn place_target(
    body: &Body,
    pointed: IVec3,
    others: impl IntoIterator<Item = CreatureBox>,
) -> Option<IVec3> {
    let (eye, view) = eye_and_view(body);
    let target = pointed + entered_face(eye, view, pointed)?;
    let free = !fills_part_of(body_box(body), target)
        && others.into_iter().all(|area| !fills_part_of(area, target));
    free.then_some(target)
}

/// When the right mouse button is pressed, uses the pointed block if it is
/// usable, and otherwise places the block in hand, in the world `G`.
pub(super) fn place_pointed<G: BlockEditor>(
    mouse: Res<ButtonInput<MouseButton>>,
    pointed: Res<PointedAt>,
    mode: Option<Res<GameMode>>,
    players: Query<&Body>,
    creatures: Query<&CreatureBody>,
    overlay: Option<ResMut<NextState<InGameOverlay>>>,
    mut world: ResMut<G>,
) {
    if !mouse.just_pressed(MouseButton::Right) {
        return;
    }
    let (Pointed::Block(block), Some(body)) = (pointed.0, players.iter().next()) else {
        return;
    };
    if let Some(screen) = world
        .block_id(block)
        .as_deref()
        .and_then(workbench::use_block)
    {
        if let Some(mut overlay) = overlay {
            overlay.set(screen);
        }
        return;
    }
    // Survival placing uses up an item, and there are no items yet.
    if mode.map_or_else(GameMode::default, |mode| *mode) != GameMode::Creative {
        return;
    }
    if !breaking::is_placeable(PLACEHOLDER_BLOCK) {
        return;
    }
    if let Some(target) = place_target(body, block, creatures.iter().map(|c| c.creature_box())) {
        world.put_block(target, PLACEHOLDER_BLOCK);
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn the_placeholder_block_is_placeable() {
        assert!(breaking::is_placeable(PLACEHOLDER_BLOCK));
    }

    /// A player standing on top of the block below their feet, looking
    /// straight down at it.
    fn looking_down() -> (Body, IVec3) {
        let mut body = Body::at(Vec3::new(0.5, 65.0, 0.5), 0.0);
        body.pitch = -std::f32::consts::FRAC_PI_2;
        (body, IVec3::new(0, 64, 0))
    }

    #[test]
    fn a_block_is_not_placed_where_the_player_stands() {
        // Looking down at the block under the feet, the place above it is
        // where the player stands.
        let (body, below) = looking_down();
        assert_eq!(place_target(&body, below, []), None);
    }

    #[test]
    fn a_block_is_placed_against_the_side_looked_at() {
        // Looking east (yaw -90 degrees turns from -Z to +X) at a block two
        // places away: the block goes on its west side.
        let body = Body::at(Vec3::new(0.5, 65.0, 0.5), -std::f32::consts::FRAC_PI_2);
        let pointed = IVec3::new(3, 66, 0);
        assert_eq!(place_target(&body, pointed, []), Some(IVec3::new(2, 66, 0)));
    }

    #[test]
    fn a_block_is_not_placed_where_a_creature_stands() {
        let body = Body::at(Vec3::new(0.5, 65.0, 0.5), -std::f32::consts::FRAC_PI_2);
        let pointed = IVec3::new(3, 66, 0);
        let creature = CreatureBox {
            min: Vec3::new(2.2, 65.0, 0.2),
            max: Vec3::new(2.8, 66.5, 0.8),
        };
        assert_eq!(place_target(&body, pointed, [creature]), None);
    }
}

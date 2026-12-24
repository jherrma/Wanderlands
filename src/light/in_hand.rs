//! The torch in the player's hand as a source of light
//! (`specification/PLAYER.md`, Light in hand): where it gives its light, for
//! what is drawn ([`crate::render`]) as for what follows the light level, such
//! as crops ([`crate::blocks::crop_growth`]).

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::place::standing_place;
use super::world::LitWorld;
use crate::blocks::kinds::torch;
use crate::fluids::water::eye_in_water;
use crate::inventory::Inventory;
use crate::player::movement::Body;

/// What tells whether the player has a torch in hand, and where they are.
#[derive(SystemParam)]
pub struct TorchInHand<'w, 's> {
    players: Query<'w, 's, &'static Body>,
    inventory: Option<Res<'w, Inventory>>,
}

impl TorchInHand<'_, '_> {
    /// The place in `world` where the torch in the player's hand gives the
    /// light of a placed torch: the one they stand in. `None` while they have
    /// no torch in hand or their eyes are under water.
    pub fn place(&self, world: &impl LitWorld) -> Option<IVec3> {
        let in_hand = self
            .inventory
            .as_ref()
            .and_then(|inventory| inventory.item_in_hand())
            .is_some_and(|item| item.id == torch::ITEM_ID);
        self.players
            .iter()
            .next()
            .filter(|_| in_hand)
            .filter(|body| {
                !eye_in_water(
                    |at| world.water(at),
                    body.feet + Vec3::Y * body.eye_height(),
                )
            })
            .map(|body| standing_place(world, body.feet))
    }
}

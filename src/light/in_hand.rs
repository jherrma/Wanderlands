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
use crate::player::local::LocalPlayer;
use crate::player::movement::Body;

/// What tells which players have a torch in hand, and where they are.
#[derive(SystemParam)]
pub struct TorchInHand<'w, 's> {
    players: Query<'w, 's, (&'static Body, &'static Inventory, Has<LocalPlayer>)>,
}

impl TorchInHand<'_, '_> {
    /// The place in `world` where the torch in the hand of the player at this
    /// computer gives its light ([`TorchInHand::places`]), for what is shown to
    /// them.
    pub fn own_place(&self, world: &impl LitWorld) -> Option<IVec3> {
        (self.players.iter())
            .filter(|(.., own)| *own)
            .find_map(|(body, inventory, _)| place(world, body, inventory))
    }

    /// The places in `world` where the torches in the players' hands give the
    /// light of a placed torch: the one each of these players stands in. A
    /// player whose eyes are under water gives none.
    pub fn places(&self, world: &impl LitWorld) -> Vec<IVec3> {
        (self.players.iter())
            .filter_map(|(body, inventory, _)| place(world, body, inventory))
            .collect()
    }
}

/// The place where the torch in hand of the player with `body` and `inventory`
/// gives its light. `None` while they have no torch in hand or their eyes are
/// under water.
fn place(world: &impl LitWorld, body: &Body, inventory: &Inventory) -> Option<IVec3> {
    let in_hand = (inventory.item_in_hand()).is_some_and(|item| item.id == torch::ITEM_ID);
    let eye = body.feet + Vec3::Y * body.eye_height();
    (in_hand && !eye_in_water(|at| world.water(at), eye)).then(|| standing_place(world, body.feet))
}

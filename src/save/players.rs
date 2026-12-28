//! The players of a save who are not the one at this computer
//! (`specification/WORLD.md`, Saves; `specification/MULTIPLAYER.md`, Who a
//! player is). The player at this computer is in the metadata: they keep their
//! character whatever their username.
//!
//! Each is one entry of the save, so a damaged one costs nobody else anything.
//! A save made before there were others has none, and an older game passes over
//! them. Unpacked, the entry is the JSON of [`PlayerEntry`].

use std::collections::BTreeMap;

use bevy::ecs::query::ROQueryItem;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::combat::burning::Burning;
use crate::combat::damage::Health;
use crate::falling::hurt::Buried;
use crate::inventory::Inventory;
use crate::player::Vitals;
use crate::player::air::PlayerAir;
use crate::player::hunger::PlayerHunger;
use crate::player::local::LocalPlayer;
use crate::player::movement::Body;
use crate::player::poisoning::Poisoning;
use crate::player::spawn::BedSpawn;
use crate::player::username::Username;

use super::metadata::{InventoryJson, PlayerJson, PlayerPlace, VitalsJson};

/// What a save keeps of a player.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedPlayer {
    /// Where they stood; `None` for a damaged save that puts them where nobody
    /// can stand: they start at the world's start.
    pub place: Option<PlayerPlace>,
    pub inventory: Inventory,
    pub vitals: Vitals,
}

/// The players who have been in the open world, by [`Username::key`], as they
/// last left it or were saved. Those in the world now are saved as they are
/// now.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct SavedPlayers(pub BTreeMap<String, SavedPlayer>);

/// What a save reads of a player: the body, the inventory, and the health,
/// hunger, air, poisoning and burning that a player in play always has, the bed
/// that holds their spawn point, and the blocks they are hurt inside.
pub(super) type Kept = (
    &'static Body,
    &'static Inventory,
    Option<&'static Health>,
    Option<&'static PlayerHunger>,
    Option<&'static PlayerAir>,
    Option<&'static Poisoning>,
    Option<&'static Burning>,
    Option<&'static BedSpawn>,
    Option<&'static Buried>,
);

pub(super) fn place_and_vitals(
    (body, _, health, hunger, air, poisoning, burning, bed, buried): ROQueryItem<'_, '_, Kept>,
) -> (PlayerPlace, Option<Vitals>) {
    let vitals = || {
        Some(Vitals {
            health: *health?,
            hunger: *hunger?,
            air: *air?,
            poisoning: *poisoning?,
            burning: *burning?,
            bed: bed.copied().unwrap_or_default(),
            buried: buried.and_then(Buried::since_hit),
        })
    };
    let place = PlayerPlace {
        feet: body.feet,
        yaw: body.yaw,
        pitch: body.pitch,
    };
    (place, vitals())
}

/// The players in the world who are not at this computer.
pub(super) type Guests<'w, 's> = Query<'w, 's, (&'static Username, Kept), Without<LocalPlayer>>;

pub(super) fn saved_guest(
    (name, kept): ROQueryItem<'_, '_, (&'static Username, Kept)>,
) -> Option<(String, SavedPlayer)> {
    let (place, vitals) = place_and_vitals(kept);
    // A save has no crafting grid: its items go back into the inventory.
    let mut inventory = kept.1.clone();
    inventory.close_crafting();
    let player = SavedPlayer {
        place: Some(place),
        inventory,
        vitals: vitals?,
    };
    Some((name.key(), player))
}

/// A player who leaves the world is kept as they are.
pub(super) fn keep_leaving(
    left: On<Remove<Username>>,
    guests: Guests,
    players: Option<ResMut<SavedPlayers>>,
) {
    if let (Some(mut players), Ok(guest)) = (players, guests.get(left.entity)) {
        players.0.extend(saved_guest(guest));
    }
}

/// The JSON form of a [`SavedPlayer`].
#[derive(Serialize, Deserialize)]
struct PlayerEntry {
    place: Option<PlayerJson>,
    inventory: InventoryJson,
    vitals: VitalsJson,
}

/// The bytes of a player's entry, before compression. A place that would not
/// read back is left out.
pub(super) fn encode(player: &SavedPlayer) -> serde_json::Result<Vec<u8>> {
    let place = player.place.as_ref().map(PlayerJson::of);
    serde_json::to_vec(&PlayerEntry {
        place: place.filter(|place| place.place().is_ok()),
        inventory: InventoryJson::of(&player.inventory),
        vitals: VitalsJson::of(&player.vitals),
    })
}

/// Reads the bytes of a player's entry. What is out of range is brought within
/// what play can reach, as in the metadata, and an impossible place is left out.
pub(super) fn decode(bytes: &[u8]) -> Option<SavedPlayer> {
    let entry: PlayerEntry = serde_json::from_slice(bytes).ok()?;
    Some(SavedPlayer {
        place: entry.place.and_then(|place| place.place().ok().flatten()),
        inventory: entry.inventory.inventory(),
        vitals: entry.vitals.vitals(),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::items::stack::ItemStack;

    /// A player with nothing like a new player's.
    pub(crate) fn some_player(feet: Vec3, points: u32) -> SavedPlayer {
        let mut hotbar: [Option<ItemStack>; 9] = Default::default();
        hotbar[3] = Some(ItemStack::new("wanderlands:item:dirt", points));
        SavedPlayer {
            place: Some(PlayerPlace {
                feet,
                yaw: 0.5,
                pitch: -0.25,
            }),
            inventory: Inventory::from_slots(hotbar, Default::default(), 3),
            vitals: Vitals {
                health: Health::of(points as f32),
                bed: BedSpawn::At(IVec3::new(3, 70, points as i32)),
                ..default()
            },
        }
    }
}

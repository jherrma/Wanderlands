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
use crate::inventory::pointer::HeldStack;
use crate::items::stack::ItemStack;
use crate::player::Vitals;
use crate::player::air::PlayerAir;
use crate::player::hunger::PlayerHunger;
use crate::player::local::LocalPlayer;
use crate::player::movement::Body;
use crate::player::poisoning::Poisoning;
use crate::player::spawn::BedSpawn;
use crate::player::username::Username;

use crate::world::streaming::MadeWorld;

use super::metadata::{InventoryJson, PlayerJson, PlayerPlace, VitalsJson};
use super::stack::StackJson;

/// What a save keeps of a player.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SavedPlayer {
    /// Where they stood; `None` for a damaged save that puts them where nobody
    /// can stand: they start at the world's start.
    pub place: Option<PlayerPlace>,
    pub inventory: Inventory,
    /// What was on the pointer and in the crafting grid and has no room in the
    /// inventory: what [`Rest`] holds when they come back.
    pub rest: Vec<ItemStack>,
    pub vitals: Vitals,
}

/// What a player came back with that has no room in their inventory. It is
/// dropped at their feet, as when a screen closes, once the world holds the land
/// there: land put back from the save loses what lay in it.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct Rest(pub Vec<ItemStack>);

/// Drops the [`Rest`] of each player who stands on land that is there.
pub(super) fn drop_rest(world: Option<ResMut<MadeWorld>>, mut players: Query<(&Body, &mut Rest)>) {
    let Some(mut world) = world else { return };
    for (body, mut rest) in &mut players {
        if !rest.0.is_empty() && world.holds(body.feet.floor().as_ivec3()) {
            for stack in rest.0.drain(..) {
                // The land is not marked changed: lying items are no blocks.
                let world = world.bypass_change_detection();
                world.put_item(body.feet, stack, false);
            }
        }
    }
}

/// What the character of a player is kept under, where that is not their [`Username::key`]:
/// with sign-in they keep it when they change the name.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct SavedAs(pub String);

/// The players who have been in the open world, by [`SavedAs`] or [`Username::key`], as they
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
    (PlayerPlace::of(body), vitals())
}

/// What a save reads of a player who is not at this computer.
type Guest = (
    (&'static Username, Option<&'static SavedAs>),
    &'static HeldStack,
    Option<&'static Rest>,
    Kept,
);

/// The players in the world who are not at this computer.
pub(super) type Guests<'w, 's> = Query<'w, 's, Guest, Without<LocalPlayer>>;

pub(super) fn saved_guest(
    ((name, saved_as), held, rest, kept): ROQueryItem<'_, '_, Guest>,
) -> Option<(String, SavedPlayer)> {
    let (place, vitals) = place_and_vitals(kept);
    // A save has no crafting grid and no pointer: their items go back into the
    // inventory.
    let mut inventory = kept.1.clone();
    let mut rest = rest.map(|rest| rest.0.clone()).unwrap_or_default();
    rest.extend(inventory.close_crafting());
    let mut held = held.0.clone();
    inventory.take_from(&mut held);
    rest.extend(held);
    let player = SavedPlayer {
        place: Some(place),
        inventory,
        rest,
        vitals: vitals?,
    };
    let key = saved_as.map_or_else(|| name.key(), |it| it.0.clone());
    Some((key, player))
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
    /// Missing in a save made before it was kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rest: Vec<StackJson>,
    vitals: VitalsJson,
}

/// The bytes of a player's entry, before compression. A place that would not
/// read back is left out.
pub(super) fn encode(player: &SavedPlayer) -> serde_json::Result<Vec<u8>> {
    let place = player.place.as_ref().map(PlayerJson::of);
    serde_json::to_vec(&PlayerEntry {
        place: place.filter(|place| place.place().is_ok()),
        inventory: InventoryJson::of(&player.inventory),
        rest: player.rest.iter().map(StackJson::of).collect(),
        vitals: VitalsJson::of(&player.vitals),
    })
}

/// Reads the bytes of a player's entry. What is out of range is brought within
/// what play can reach, as in the metadata, and an impossible place is left out.
pub(super) fn decode(bytes: &[u8]) -> Option<SavedPlayer> {
    let entry: PlayerEntry = serde_json::from_slice(bytes).ok()?;
    let rest = entry.rest.into_iter().filter_map(StackJson::stack);
    Some(SavedPlayer {
        place: entry.place.and_then(|place| place.place().ok().flatten()),
        inventory: entry.inventory.inventory(),
        rest: rest.filter_map(ItemStack::fit).collect(),
        vitals: entry.vitals.vitals(),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::inventory::STACK_LIMIT;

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
            rest: Vec::new(),
            vitals: Vitals {
                health: Health::of(points as f32),
                bed: BedSpawn::At(IVec3::new(3, 70, points as i32)),
                ..default()
            },
        }
    }

    // AGENTS.md rule 28; game-mechanics/MISC.md, Stacking and inventory.
    #[test]
    fn a_stack_of_an_impossible_size_beside_the_inventory_is_left_out_or_cut() {
        let stack = |count| ItemStack::new("wanderlands:item:dirt", count);
        let mut player = some_player(Vec3::ZERO, 1);
        player.rest = vec![stack(0), stack(u32::MAX)];
        let read = decode(&encode(&player).unwrap_or_default());
        player.rest = vec![stack(STACK_LIMIT)];
        assert_eq!(read, Some(player));
    }
}

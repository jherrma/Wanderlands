//! The items that lie around a guest (`PROTOCOL.md`, Playing): what the host tells of
//! them, and how a guest's game keeps them. There they lie in the guest's world as
//! in that of the host, but nothing moves them or picks them up.

use std::collections::HashMap;

use bevy::prelude::*;

use super::forms::{item, stack};
use super::land::{Arrivals, Kinds};
use super::others::positions;
use crate::inventory::drops::LyingItem;
use crate::protocol::{
    Appear, BadMessage, Bearing, Change, EntityId, EntityLook, Moved, Point, Positions,
    ServerMessage, Turn, Vanish,
};
use crate::world::streaming::{MadeWorld, chunk_of_feet};

/// The most lying items a guest is told of. Of more, the newest are.
const MOST: usize = 1024;
/// How many of them may appear in a tick.
const A_TICK: usize = 64;
/// For how many ticks after an item has moved its place is told, as a message that
/// tells it can be lost.
const REPEATS: u32 = 20;
/// After how many ticks the place of any item is told again, for a guest whose game
/// got none of the messages for a while.
const AGAIN: u64 = 100;

const LIES: Bearing = Bearing {
    hurt: false,
    dying: false,
    ducking: false,
    swimming: false,
    keeps_footing: false,
};

/// What a guest was told of a lying item.
#[derive(Debug)]
pub(super) struct Told {
    count: u32,
    position: Vec3,
    /// How often its place is still to be told.
    repeats: u32,
}

/// The number of a lying item in the messages, far from those of the players, which
/// are entities.
fn entity(item: &LyingItem) -> EntityId {
    EntityId(!item.key)
}

/// The messages that turn what a guest `knows` of the lying items into what is
/// there among `items` now, where `sees` says that they have the land.
pub(super) fn tell(
    knows: &mut HashMap<EntityId, Told>,
    items: &[LyingItem],
    sees: impl Fn(IVec2) -> bool,
    kinds: &mut Kinds,
    tick: u64,
) -> Vec<ServerMessage> {
    let near = items.iter().rev();
    let near = near.filter(|item| sees(chunk_of_feet(item.position)));
    let near: HashMap<EntityId, &LyingItem> =
        near.take(MOST).map(|item| (entity(item), item)).collect();
    let mut says = Vec::new();
    knows.retain(|&entity, _| {
        let stays = near.contains_key(&entity);
        if !stays {
            says.push(ServerMessage::Vanish(Vanish { entity }));
        }
        stays
    });
    let mut moved = Vec::new();
    let mut new = 0;
    for (entity, lies) in near {
        let (Some(position), Some(turn)) = (Point::new(lies.position), Turn::new(0.0, 0.0)) else {
            continue;
        };
        let look = |kinds| stack(&lies.stack, kinds).map(EntityLook::LyingItem);
        let Some(told) = knows.get_mut(&entity) else {
            if new < A_TICK
                && let Some(look) = look(kinds)
            {
                new += 1;
                says.push(ServerMessage::Appear(Appear {
                    entity,
                    look,
                    bearing: LIES,
                    position,
                    turn,
                }));
                let told = Told {
                    count: lies.stack.count,
                    position: lies.position,
                    repeats: 0,
                };
                knows.insert(entity, told);
            }
            continue;
        };
        if told.count != lies.stack.count
            && let Some(look) = look(kinds)
        {
            told.count = lies.stack.count;
            says.push(ServerMessage::Change(Change {
                entity,
                look,
                bearing: LIES,
            }));
        }
        if told.position != lies.position {
            told.position = lies.position;
            told.repeats = REPEATS;
        }
        // Not all of them in the same tick.
        let again = tick.wrapping_add(lies.key).is_multiple_of(AGAIN);
        if told.repeats > 0 || again {
            told.repeats = told.repeats.saturating_sub(1);
            moved.push(Moved {
                entity,
                position,
                turn,
            });
        }
    }
    says.extend(positions(tick, &moved));
    says
}

/// The item `entity` in the world of a guest.
fn find(world: &mut MadeWorld, entity: EntityId) -> Option<&mut LyingItem> {
    let mut items = world.items_mut().iter_mut();
    items.find(|item| item.key == entity.0)
}

pub(super) fn appear(
    world: &mut MadeWorld,
    Appear {
        entity,
        look,
        position,
        ..
    }: &Appear,
    arrivals: &Arrivals,
) -> Result<(), BadMessage> {
    let EntityLook::LyingItem(stack) = look else {
        return Err(BadMessage::Damaged);
    };
    if world.items().len() >= MOST || find(world, *entity).is_some() {
        return Err(BadMessage::Damaged);
    }
    let position = position.get();
    world.items_mut().push(LyingItem {
        key: entity.0,
        chunk: chunk_of_feet(position),
        stack: item(stack, arrivals)?,
        position,
        velocity: Vec3::ZERO,
        ticks_lying: 0,
        can_pick_up: false,
    });
    Ok(())
}

/// Changes the item, if it is one that lies there.
pub(super) fn change(
    world: &mut MadeWorld,
    change: &Change,
    arrivals: &Arrivals,
) -> Result<(), BadMessage> {
    if let Some(lies) = find(world, change.entity) {
        let EntityLook::LyingItem(stack) = &change.look else {
            return Err(BadMessage::Damaged);
        };
        lies.stack = item(stack, arrivals)?;
    }
    Ok(())
}

pub(super) fn vanish(world: &mut MadeWorld, vanish: &Vanish) {
    world.items_mut().retain(|item| item.key != vanish.entity.0);
}

pub(super) fn moved(world: &mut MadeWorld, positions: &Positions) {
    for moved in positions.moved.iter() {
        if let Some(item) = find(world, moved.entity) {
            item.position = moved.position.get();
            item.chunk = chunk_of_feet(item.position);
        }
    }
}

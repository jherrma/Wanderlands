//! The other players around a guest (`PROTOCOL.md`, Playing): what the host tells
//! of them, and how a guest's game keeps them. There each is an entity with a
//! [`Body`], as in the world of the host, so both show them the same way.

use std::collections::{HashMap, HashSet};
use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::forms;
use super::land::{Arrivals, Kinds};
use crate::app_state::AppState;
use crate::combat::damage::Health;
use crate::inventory::Inventory;
use crate::items::stack::ItemStack;
use crate::player::KeepsFooting;
use crate::player::health::ShowsHurt;
use crate::player::local::LocalPlayer;
use crate::player::movement::Body;
use crate::player::username::Username;
use crate::player::view::PreviousFeet;
use crate::protocol::{
    Appear, BadMessage, Bearing, Change, EntityId, EntityLook, List, Moved, Point, Positions,
    ServerMessage, Text, Vanish,
};

/// What is told of a player, besides where they are.
pub(super) type Seen = (EntityLook, Bearing);

/// What a guest is told of `player`: how they look and where they are. `None` for
/// one no message can tell of.
pub(super) fn describe(
    name: &Username,
    (player, body, inventory, health, keeps_footing, hurt): (
        Entity,
        &Body,
        &Inventory,
        &Health,
        &KeepsFooting,
        &ShowsHurt,
    ),
    kinds: &mut Kinds,
) -> Option<(Seen, Moved)> {
    let holds = inventory.item_in_hand();
    let look = EntityLook::Player {
        username: Text::new(name.as_str())?,
        holds: holds.map(|holds| kinds.look(&holds.id, &holds.states)),
    };
    let bearing = Bearing {
        hurt: hurt.is_hurt(),
        dying: health.is_gone(),
        ducking: body.ducking,
        swimming: body.swimming_pose,
        keeps_footing: keeps_footing.0,
    };
    let moved = Moved {
        entity: EntityId(player.to_bits()),
        position: Point::new(body.feet)?,
        turn: forms::turn(body.yaw, body.pitch)?,
    };
    Some(((look, bearing), moved))
}

/// The messages that turn what a guest `knows` of the players around them into
/// those that are there `now`.
pub(super) fn tell(
    knows: &mut HashMap<EntityId, Seen>,
    now: &[&(Seen, Moved)],
    tick: u64,
) -> Vec<ServerMessage> {
    let there: HashSet<EntityId> = now.iter().map(|(_, moved)| moved.entity).collect();
    let gone: Vec<EntityId> = (knows.keys().copied())
        .filter(|entity| !there.contains(entity))
        .collect();
    let mut says = Vec::new();
    for entity in gone {
        knows.remove(&entity);
        says.push(ServerMessage::Vanish(Vanish { entity }));
    }
    for (seen, moved) in now {
        let entity = moved.entity;
        let known = knows.get(&entity);
        if known == Some(seen) {
            continue;
        }
        let (look, bearing) = seen.clone();
        says.push(if known.is_some() {
            ServerMessage::Change(Change {
                entity,
                look,
                bearing,
            })
        } else {
            ServerMessage::Appear(Appear {
                entity,
                look,
                bearing,
                position: moved.position,
                turn: moved.turn,
            })
        });
        knows.insert(entity, seen.clone());
    }
    let moved: Vec<Moved> = now.iter().map(|(_, moved)| moved.clone()).collect();
    says.extend(positions(tick, &moved));
    says
}

/// The messages that tell where all of `moved` are.
pub(super) fn positions(tick: u64, moved: &[Moved]) -> impl Iterator<Item = ServerMessage> {
    moved.chunks(MOST_MOVED).map(move |some| {
        let moved = List::new(some.to_vec()).unwrap_or_default();
        ServerMessage::Positions(Positions { tick, moved })
    })
}

/// The most positions in one message.
const MOST_MOVED: usize = 36;
/// The most players a guest's game keeps: as many as `WorldState` can name.
const MOST_OTHERS: usize = 256;
/// A player who is farther than this from where they are said to be, in blocks,
/// did not walk there.
pub(super) const LEAP: f32 = 4.0;

/// Another player as a guest's game keeps them.
#[derive(Debug)]
struct Other {
    entity: Entity,
    /// Where the server had them last, and how they were turned.
    at: (Vec3, f32, f32),
}

/// The other players a guest's game knows of.
#[derive(Debug, Default)]
pub(super) struct Others {
    known: HashMap<EntityId, Other>,
    /// The tick of the newest positions.
    tick: u64,
}

/// Turns the player at `entity` into what `look` and `bearing` say.
fn dress(
    entity: &mut EntityCommands,
    (look, bearing): (&EntityLook, &Bearing),
    arrivals: &Arrivals,
) -> Result<(), BadMessage> {
    let EntityLook::Player { username, holds } = look else {
        return Err(BadMessage::Damaged);
    };
    let name = Username::new(username.as_str()).ok_or(BadMessage::Damaged)?;
    let mut hotbar = <[Option<ItemStack>; _]>::default();
    if let Some(holds) = holds {
        let item = ItemStack::new(arrivals.name(holds.kind)?, 1);
        hotbar[0] = Some(item.with_states(holds.states.0.clone()));
    }
    let (ducking, swimming) = (bearing.ducking, bearing.swimming);
    entity
        .insert((
            name,
            Inventory::from_slots(hotbar, default(), 0),
            KeepsFooting(bearing.keeps_footing),
            ShowsHurt::told(bearing.hurt),
        ))
        .entry::<Body>()
        .and_modify(move |mut body| {
            body.ducking = ducking;
            body.swimming_pose = swimming;
        });
    Ok(())
}

impl Others {
    pub fn appear(
        &mut self,
        commands: &mut Commands,
        appear: &Appear,
        arrivals: &Arrivals,
    ) -> Result<(), BadMessage> {
        if self.known.contains_key(&appear.entity) || self.known.len() >= MOST_OTHERS {
            return Err(BadMessage::Damaged);
        }
        let (feet, turn) = (appear.position.get(), appear.turn);
        let mut body = Body::at(feet, turn.yaw());
        body.pitch = turn.pitch();
        let in_world = DespawnOnExit(AppState::InGame);
        let mut entity = commands.spawn((body, PreviousFeet(feet), in_world));
        let other = Other {
            entity: entity.id(),
            at: (feet, turn.yaw(), turn.pitch()),
        };
        // First of all, so that one who is refused is taken out of the world too.
        self.known.insert(appear.entity, other);
        dress(&mut entity, (&appear.look, &appear.bearing), arrivals)
    }

    pub fn change(
        &self,
        commands: &mut Commands,
        change: &Change,
        arrivals: &Arrivals,
    ) -> Result<(), BadMessage> {
        let Some(other) = self.known.get(&change.entity) else {
            return Ok(());
        };
        let mut entity = commands.entity(other.entity);
        dress(&mut entity, (&change.look, &change.bearing), arrivals)
    }

    pub fn vanish(&mut self, commands: &mut Commands, vanish: &Vanish) {
        if let Some(other) = self.known.remove(&vanish.entity) {
            commands.entity(other.entity).try_despawn();
        }
    }

    /// Takes everybody out of the world.
    pub fn clear(&mut self, commands: &mut Commands) {
        for (_, other) in self.known.drain() {
            commands.entity(other.entity).try_despawn();
        }
    }

    /// Notes where they are. Says whether that is news: a message that was
    /// overtaken tells none.
    pub fn moved(&mut self, positions: &Positions) -> bool {
        if positions.tick < self.tick {
            return false;
        }
        self.tick = positions.tick;
        for moved in positions.moved.iter() {
            if let Some(other) = self.known.get_mut(&moved.entity) {
                other.at = (moved.position.get(), moved.turn.yaw(), moved.turn.pitch());
            }
        }
        true
    }

    /// Moves the bodies by a tick: half of the way to where the server has them.
    /// So they walk evenly although the positions come unevenly.
    pub fn walk(&self, bodies: &mut Query<(&mut Body, &mut PreviousFeet), Without<LocalPlayer>>) {
        for other in self.known.values() {
            let Ok((mut body, mut previous)) = bodies.get_mut(other.entity) else {
                continue;
            };
            let (feet, yaw, pitch) = other.at;
            previous.0 = body.feet;
            let part = if body.feet.distance(feet) > LEAP {
                previous.0 = feet;
                1.0
            } else {
                0.5
            };
            body.feet = body.feet.lerp(feet, part);
            // The shorter way round.
            let turn = (yaw - body.yaw + PI).rem_euclid(TAU) - PI;
            body.yaw += turn * part;
            body.pitch = body.pitch.lerp(pitch, part);
        }
    }
}

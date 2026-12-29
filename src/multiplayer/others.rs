//! Who and what moves around a guest (`PROTOCOL.md`, Playing): the other players, the
//! creatures, arrows and falling blocks. Here is what the host tells of them, and how a
//! guest's game keeps them: as the host does, so both show them the same way.

use std::collections::{HashMap, HashSet};
use std::f32::consts::{PI, TAU};

use bevy::ecs::query::QueryData;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::forms;
use super::land::{Arrivals, Kinds};
use crate::app_state::AppState;
use crate::blocks::state::NO_STATES;
use crate::combat::damage::Health;
use crate::creatures::Asleep;
use crate::creatures::arrows::{self, Arrow};
use crate::creatures::body::CreatureBody;
use crate::creatures::health::Dying;
use crate::creatures::kinds::{CreatureKind, kind};
use crate::creatures::told::{Signs, Told, told};
use crate::falling::{FallingBlock, FallingBlocks};
use crate::inventory::Inventory;
use crate::items::stack::ItemStack;
use crate::player::KeepsFooting;
use crate::player::health::ShowsHurt;
use crate::player::local::LocalPlayer;
use crate::player::movement::Body;
use crate::player::username::Username;
use crate::player::view::PreviousFeet;
use crate::protocol::{
    self, Appear, BadMessage, Bearing, Change, EntityId, EntityLook, List, Moved, Point, Positions,
    ServerMessage, Text, Vanish,
};

/// What is told of somebody or something, besides where they are.
pub(super) type Seen = (EntityLook, Bearing);

/// How something is that is neither hurt nor ducks.
pub(super) const STILL: Bearing = Bearing {
    hurt: false,
    dying: false,
    ducking: false,
    swimming: false,
    keeps_footing: false,
};

fn moved(entity: EntityId, position: Vec3, (yaw, pitch): (f32, f32)) -> Option<Moved> {
    Some(Moved {
        entity,
        position: Point::new(position)?,
        turn: forms::turn(yaw, pitch)?,
    })
}

pub(super) type Player = (
    Entity,
    &'static Body,
    &'static Inventory,
    &'static Health,
    &'static KeepsFooting,
    &'static ShowsHurt,
);

/// What a guest is told of a player: how they look and where they are. `None` for
/// one no message can tell of.
fn player(
    name: &Username,
    (player, body, inventory, health, keeps_footing, hurt): <Player as QueryData>::Item<'_, '_>,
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
    let entity = EntityId(player.to_bits());
    let moved = moved(entity, body.feet, (body.yaw, body.pitch))?;
    Some(((look, bearing), moved))
}

fn creature(told: <Told as QueryData>::Item<'_, '_>, kinds: &mut Kinds) -> Option<(Seen, Moved)> {
    let (entity, creature, body, ..) = told;
    let signs = Signs::of(kind(creature.kind)?, told);
    let look = EntityLook::Creature {
        kind: kinds.look(creature.kind, &NO_STATES).kind,
        young: creature.young,
        fading: signs.fades,
        attacking: signs.attacks,
        upright: signs.upright,
        flying: signs.flies,
        at_ease: signs.at_ease,
    };
    let bearing = Bearing {
        hurt: signs.hurt,
        dying: signs.dying,
        ..STILL
    };
    let entity = EntityId(entity.to_bits());
    let moved = moved(entity, body.feet, (body.yaw, 0.0))?;
    Some(((look, bearing), moved))
}

/// All that moves in the world, but for lying items.
#[derive(SystemParam)]
pub(super) struct Movers<'w, 's> {
    players: Query<'w, 's, (Player, Option<&'static Username>, Has<LocalPlayer>)>,
    creatures: Query<'w, 's, Told, Without<Asleep>>,
    arrows: Query<'w, 's, (Entity, &'static Arrow)>,
    falling: Option<Res<'w, FallingBlocks>>,
}

impl Movers<'_, '_> {
    /// What a guest is told of each of them, whose host is called `host`, if one plays.
    pub fn describe(&self, host: Option<&Username>, kinds: &mut Kinds) -> Vec<(Seen, Moved)> {
        let mut all = Vec::new();
        for (it, name, is_own) in &self.players {
            let name = if is_own { host } else { name };
            all.extend(name.and_then(|name| player(name, it, kinds)));
        }
        all.extend((self.creatures.iter()).filter_map(|it| creature(it, kinds)));
        all.extend(self.arrows.iter().filter_map(|(entity, arrow)| {
            let entity = EntityId(entity.to_bits());
            let moved = moved(entity, arrow.place, arrow.turn())?;
            Some(((EntityLook::Arrow, STILL), moved))
        }));
        let falling = self.falling.iter().flat_map(|falling| &falling.blocks);
        all.extend(falling.filter_map(|block| {
            // Far from the numbers of entities and of lying items.
            let entity = EntityId((u64::MAX >> 1) - block.serial);
            let corner = Vec3::new(block.column.x as f32, block.bottom, block.column.y as f32);
            let look = EntityLook::FallingBlock(kinds.look(&block.id, &NO_STATES));
            Some(((look, STILL), moved(entity, corner, (0.0, 0.0))?))
        }));
        all
    }
}

/// What a guest was told of one of them.
#[derive(Debug)]
pub(super) struct Known {
    seen: Seen,
    moved: Moved,
    /// How often its place is still to be told.
    repeats: u32,
}

/// For how many ticks after somebody has moved their place is told, as a message that
/// tells it can be lost.
pub(super) const REPEATS: u32 = 20;
/// After how many ticks the place of each is told again, for a guest whose game got none
/// of the messages for a while.
pub(super) const AGAIN: u64 = 100;
/// The most of them a guest is told of. Of more, the nearest are.
const MOST: usize = 1024;

/// The messages that turn what a guest at `feet` `knows` of those around them into
/// what is there `now`.
pub(super) fn tell(
    knows: &mut HashMap<EntityId, Known>,
    mut now: Vec<&(Seen, Moved)>,
    feet: Vec3,
    tick: u64,
) -> Vec<ServerMessage> {
    if now.len() > MOST {
        let apart = |of: &(Seen, Moved)| of.1.position.get().distance_squared(feet);
        now.sort_by(|a, b| apart(a).total_cmp(&apart(b)));
        now.truncate(MOST);
    }
    let there: HashSet<EntityId> = now.iter().map(|(_, moved)| moved.entity).collect();
    let mut says = Vec::new();
    knows.retain(|&entity, _| {
        let stays = there.contains(&entity);
        if !stays {
            says.push(ServerMessage::Vanish(Vanish { entity }));
        }
        stays
    });
    let mut all_moved = Vec::new();
    for (seen, moved) in now {
        let entity = moved.entity;
        let (look, bearing) = seen;
        let Some(known) = knows.get_mut(&entity) else {
            says.push(ServerMessage::Appear(Appear {
                entity,
                look: look.clone(),
                bearing: bearing.clone(),
                position: moved.position,
                turn: moved.turn,
            }));
            let known = Known {
                seen: seen.clone(),
                moved: moved.clone(),
                repeats: 0,
            };
            knows.insert(entity, known);
            continue;
        };
        if known.seen != *seen {
            says.push(ServerMessage::Change(Change {
                entity,
                look: look.clone(),
                bearing: bearing.clone(),
            }));
            known.seen = seen.clone();
        }
        if known.moved != *moved {
            known.moved = moved.clone();
            known.repeats = REPEATS;
        }
        // Not all of them in the same tick.
        let again = tick.wrapping_add(entity.0).is_multiple_of(AGAIN);
        if known.repeats > 0 || again {
            known.repeats = known.repeats.saturating_sub(1);
            all_moved.push(moved.clone());
        }
    }
    says.extend(positions(tick, &all_moved));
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
/// Who is farther than this from where they are said to be, in blocks, did not walk
/// there.
pub(super) const LEAP: f32 = 4.0;

/// Somebody or something as a guest's game keeps them.
#[derive(Debug)]
struct Other {
    is: Is,
    /// Where the server had them last, and how they were turned.
    at: (Vec3, f32, f32),
}

#[derive(Debug)]
enum Is {
    /// A player, and whether they are dead.
    Player(Entity, bool),
    Creature(Entity, &'static CreatureKind, Signs),
    Arrow(Entity),
    /// In [`FallingBlocks`], with this serial.
    Falling(u64),
}

/// The bodies of the others in the world of a guest.
#[derive(SystemParam)]
pub(super) struct Bodies<'w, 's> {
    players: Query<'w, 's, (&'static mut Body, &'static mut PreviousFeet), Without<LocalPlayer>>,
    creatures: Query<'w, 's, &'static mut CreatureBody>,
    arrows: Query<'w, 's, &'static mut Arrow>,
    falling: ResMut<'w, FallingBlocks>,
}

/// All that a guest's game knows of but the lying items.
#[derive(Debug, Default)]
pub(super) struct Others {
    known: HashMap<EntityId, Other>,
    /// The tick of the newest positions.
    tick: u64,
}

/// Turns the player at `entity` into what `username`, `holds` and `bearing` say. They
/// lay dead before if `dies`.
fn dress(
    entity: &mut EntityCommands,
    dies: &mut bool,
    (username, holds, bearing): (&Text<64>, &Option<protocol::Look>, &Bearing),
    arrivals: &Arrivals,
) -> Result<(), BadMessage> {
    let name = Username::new(username.as_str()).ok_or(BadMessage::Damaged)?;
    let mut hotbar = <[Option<ItemStack>; _]>::default();
    if let Some(holds) = holds {
        let item = ItemStack::new(arrivals.name(holds.kind)?, 1);
        hotbar[0] = Some(item.with_states(holds.states.0.clone()));
    }
    let (ducking, swimming) = (bearing.ducking, bearing.swimming);
    entity.insert((
        name,
        Inventory::from_slots(hotbar, default(), 0),
        KeepsFooting(bearing.keeps_footing),
        ShowsHurt::told(bearing.hurt),
    ));
    if !bearing.dying {
        entity.remove::<Dying>();
    } else if !*dies {
        entity.insert(Dying::default());
    }
    *dies = bearing.dying;
    entity.entry::<Body>().and_modify(move |mut body| {
        body.ducking = ducking;
        body.swimming_pose = swimming;
    });
    Ok(())
}

impl Is {
    /// Turns it into what `look` and `bearing` say, which is no other sort of thing.
    fn dress(
        &mut self,
        commands: &mut Commands,
        (look, bearing): (&EntityLook, &Bearing),
        arrivals: &Arrivals,
    ) -> Result<(), BadMessage> {
        match (self, look) {
            (Self::Player(entity, dies), EntityLook::Player { username, holds }) => {
                let looks = (username, holds, bearing);
                dress(&mut commands.entity(*entity), dies, looks, arrivals)
            }
            (
                Self::Creature(entity, is, before),
                &EntityLook::Creature {
                    kind,
                    young,
                    fading,
                    attacking,
                    upright,
                    flying,
                    at_ease,
                },
            ) if arrivals.name(kind)? == is.id => {
                let signs = Signs {
                    hurt: bearing.hurt,
                    dying: bearing.dying,
                    fades: fading,
                    attacks: attacking,
                    upright,
                    flies: flying,
                    at_ease,
                };
                signs.show(&mut commands.entity(*entity), is, young, *before);
                *before = signs;
                Ok(())
            }
            (Self::Arrow(_), EntityLook::Arrow)
            | (Self::Falling(_), EntityLook::FallingBlock(_)) => Ok(()),
            _ => Err(BadMessage::Damaged),
        }
    }

    fn take_away(self, commands: &mut Commands) {
        match self {
            Self::Player(entity, _) | Self::Creature(entity, ..) | Self::Arrow(entity) => {
                commands.entity(entity).try_despawn();
            }
            Self::Falling(serial) => commands.queue(move |world: &mut World| {
                if let Some(mut falling) = world.get_resource_mut::<FallingBlocks>() {
                    falling.blocks.retain(|block| block.serial != serial);
                }
            }),
        }
    }
}

impl Others {
    pub fn appear(
        &mut self,
        commands: &mut Commands,
        appear: &Appear,
        arrivals: &Arrivals,
    ) -> Result<(), BadMessage> {
        if self.known.contains_key(&appear.entity) || self.known.len() >= MOST {
            return Err(BadMessage::Damaged);
        }
        let (place, yaw, pitch) = at(appear.position, appear.turn);
        let is = match &appear.look {
            EntityLook::Player { .. } => {
                let mut body = Body::at(place, yaw);
                body.pitch = pitch;
                let in_world = DespawnOnExit(AppState::InGame);
                let player = commands.spawn((body, PreviousFeet(place), in_world));
                Is::Player(player.id(), false)
            }
            EntityLook::Creature {
                kind: is, young, ..
            } => {
                let is = kind(arrivals.name(*is)?).ok_or(BadMessage::Damaged)?;
                let entity = commands.spawn(told(is, *young, place, yaw)).id();
                Is::Creature(entity, is, Signs::default())
            }
            EntityLook::Arrow => {
                let arrow = arrows::told(place, (yaw, pitch)).ok_or(BadMessage::Damaged)?;
                Is::Arrow(commands.spawn(arrow).id())
            }
            EntityLook::FallingBlock(look) => {
                let (serial, corner) = (appear.entity.0, place.floor().as_ivec3());
                let mut block = FallingBlock::starting(serial, arrivals.name(look.kind)?, corner);
                (block.bottom, block.previous) = (place.y, place.y);
                commands.queue(move |world: &mut World| {
                    if let Some(mut falling) = world.get_resource_mut::<FallingBlocks>() {
                        falling.blocks.push(block);
                    }
                });
                Is::Falling(serial)
            }
            EntityLook::LyingItem(_) => return Err(BadMessage::Damaged),
        };
        let at = (place, yaw, pitch);
        // First of all, so that one who is refused is taken out of the world too.
        let other = self.known.entry(appear.entity).or_insert(Other { is, at });
        (other.is).dress(commands, (&appear.look, &appear.bearing), arrivals)
    }

    /// The number of the creature `entity` in the messages.
    pub fn number_of(&self, entity: Entity) -> Option<EntityId> {
        let is = |other: &Other| matches!(other.is, Is::Creature(its, ..) | Is::Player(its, _) if its == entity);
        let mut found = self.known.iter().filter(|(_, other)| is(other));
        found.next().map(|(number, _)| *number)
    }

    pub fn change(
        &mut self,
        commands: &mut Commands,
        change: &Change,
        arrivals: &Arrivals,
    ) -> Result<(), BadMessage> {
        let Some(other) = self.known.get_mut(&change.entity) else {
            return Ok(());
        };
        (other.is).dress(commands, (&change.look, &change.bearing), arrivals)
    }

    pub fn vanish(&mut self, commands: &mut Commands, vanish: &Vanish) {
        if let Some(other) = self.known.remove(&vanish.entity) {
            other.is.take_away(commands);
        }
    }

    /// Takes everybody out of the world.
    pub fn clear(&mut self, commands: &mut Commands) {
        for (_, other) in self.known.drain() {
            other.is.take_away(commands);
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
                other.at = at(moved.position, moved.turn);
            }
        }
        true
    }

    /// Moves them by a tick: half of the way to where the server has them. So they
    /// move evenly although the positions come unevenly.
    pub fn walk(&self, bodies: &mut Bodies) {
        for other in self.known.values() {
            let (to, yaw, pitch) = other.at;
            match &other.is {
                Is::Player(entity, _) => {
                    let Ok((mut body, mut previous)) = bodies.players.get_mut(*entity) else {
                        continue;
                    };
                    let part;
                    (previous.0, body.feet, part) = nearer(body.feet, to);
                    body.yaw += turn_towards(body.yaw, yaw) * part;
                    body.pitch = body.pitch.lerp(pitch, part);
                }
                Is::Creature(entity, ..) => {
                    let Ok(mut body) = bodies.creatures.get_mut(*entity) else {
                        continue;
                    };
                    let part;
                    (body.before, body.feet, part) = nearer(body.feet, to);
                    body.yaw_before = body.yaw;
                    body.yaw += turn_towards(body.yaw, yaw) * part;
                }
                Is::Arrow(entity) => {
                    if let Ok(mut arrow) = bodies.arrows.get_mut(*entity) {
                        let (before, place, _) = nearer(arrow.place, to);
                        arrow.go_to(before, place, (yaw, pitch));
                    }
                }
                Is::Falling(serial) => {
                    let mut blocks = bodies.falling.blocks.iter_mut();
                    if let Some(block) = blocks.find(|block| block.serial == *serial) {
                        let at = |level| Vec3::Y * level;
                        let (before, now, _) = nearer(at(block.bottom), at(to.y));
                        (block.previous, block.bottom) = (before.y, now.y);
                    }
                }
            }
        }
    }
}

fn at(position: Point, turn: protocol::Turn) -> (Vec3, f32, f32) {
    (position.get(), turn.yaw(), turn.pitch())
}

/// Where somebody at `from`, whom the server has at `to`, is drawn from and is after a
/// tick, and the part of the way that is.
fn nearer(from: Vec3, to: Vec3) -> (Vec3, Vec3, f32) {
    if from.distance(to) > LEAP {
        (to, to, 1.0)
    } else {
        (from, from.lerp(to, 0.5), 0.5)
    }
}

/// How far it is from the turn `from` to the turn `to`, the shorter way round.
fn turn_towards(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

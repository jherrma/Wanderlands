//! What the messages say of players and items, made from what the game knows of
//! them and turned back into it (`PROTOCOL.md`, Values).

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::math::{IVec3, Vec2};

use super::land::{Arrivals, Kinds};
use crate::combat::damage::Health;
use crate::faces::FACES;
use crate::inventory::Inventory;
use crate::items::stack::ItemStack;
use crate::player::Moves;
use crate::player::air::PlayerAir;
use crate::player::health::MAX_HEALTH;
use crate::player::hunger::PlayerHunger;
use crate::player::movement::{Body, MoveInput};
use crate::protocol::{
    self, BadMessage, BodyState, Face, Finite, HealthPoints, Point, SlotContent, SlotContents,
    SlotPlace, Stack, Stick, Turn, Within,
};

/// `body` as a message says it; `None` for one no world can hold.
pub(super) fn body_state(body: &Body) -> Option<BodyState> {
    Some(BodyState {
        feet: Point::new(body.feet)?,
        vertical_speed: Finite::new(body.vertical_speed)?,
        turn: turn(body.yaw, body.pitch)?,
        ducking: body.ducking,
        running: body.running,
        flying: body.flying,
        jumped: body.jumped,
        swimming: body.swimming,
        swimming_pose: body.swimming_pose,
    })
}

/// Where somebody looks, within the range of a message.
pub(super) fn turn(yaw: f32, pitch: f32) -> Option<Turn> {
    Turn::new(yaw % TAU, pitch.clamp(-FRAC_PI_2, FRAC_PI_2))
}

/// `moves` as a message says them; `None` for a stick no controller has.
pub(super) fn sent_moves(moves: &Moves) -> Option<protocol::Moves> {
    let input = moves.input;
    Some(protocol::Moves {
        forward: input.forward,
        back: input.back,
        left: input.left,
        right: input.right,
        stick: Stick::new(input.stick.clamp(Vec2::NEG_ONE, Vec2::ONE))?,
        keep_footing: input.keep_footing,
        jump: input.jump,
        duck: input.duck,
        run: input.start_running,
        fly: moves.fly,
        turn: turn(moves.yaw, moves.pitch)?,
    })
}

pub(super) fn moves(sent: &protocol::Moves) -> Moves {
    Moves {
        input: MoveInput {
            forward: sent.forward,
            back: sent.back,
            left: sent.left,
            right: sent.right,
            stick: sent.stick.get(),
            keep_footing: sent.keep_footing,
            jump: sent.jump,
            duck: sent.duck,
            start_running: sent.run,
            too_hungry_to_run: false,
        },
        fly: sent.fly,
        yaw: sent.turn.yaw(),
        pitch: sent.turn.pitch(),
    }
}

pub(super) fn body(state: &BodyState) -> Body {
    Body {
        feet: state.feet.get(),
        vertical_speed: state.vertical_speed.get(),
        yaw: state.turn.yaw(),
        pitch: state.turn.pitch(),
        ducking: state.ducking,
        running: state.running,
        flying: state.flying,
        jumped: state.jumped,
        swimming: state.swimming,
        swimming_pose: state.swimming_pose,
    }
}

/// The health, hunger and air a message tells of, brought within what play can
/// reach.
pub(super) fn vitals(
    health: HealthPoints,
    points: u32,
    saturation: u32,
    units: u32,
) -> (Health, PlayerHunger, PlayerAir) {
    let hunger = PlayerHunger {
        points,
        saturation,
        ..Default::default()
    };
    let air = PlayerAir {
        units,
        ..Default::default()
    };
    let health = Health::of(health.get().min(MAX_HEALTH));
    (health, hunger.within_limits(), air.within_limits())
}

/// `holds` as a message says it; `None` for a count no slot holds.
pub(super) fn stack(holds: &ItemStack, kinds: &mut Kinds) -> Option<Stack> {
    let look = kinds.look(&holds.id, &holds.states);
    Some(Stack {
        kind: look.kind,
        count: Within::new(holds.count)?,
        states: look.states,
        wear: holds.wear,
    })
}

pub(super) fn item(stack: &Stack, arrivals: &Arrivals) -> Result<ItemStack, BadMessage> {
    Ok(ItemStack {
        id: arrivals.name(stack.kind)?.to_owned(),
        count: stack.count.get(),
        states: stack.states.0.clone(),
        wear: stack.wear,
    })
}

/// Every slot of `inventory` but those of crafting, and what it holds.
pub(super) fn own_slots(
    inventory: &Inventory,
) -> impl Iterator<Item = (SlotPlace, Option<&ItemStack>)> {
    let hotbar = (inventory.hotbar().iter().zip(0..))
        .filter_map(|(holds, slot)| Some((SlotPlace::Hotbar(Within::new(slot)?), holds)));
    let backpack = (inventory.grid().iter().zip(0..))
        .filter_map(|(holds, slot)| Some((SlotPlace::Backpack(Within::new(slot)?), holds)));
    let slots = hotbar.chain(backpack);
    slots.map(|(slot, holds)| (slot, holds.as_ref()))
}

/// The slots of `inventory` that hold something.
pub(super) fn slots(inventory: &Inventory, kinds: &mut Kinds) -> SlotContents {
    let slots = own_slots(inventory).filter_map(|(slot, holds)| {
        let holds = Some(stack(holds?, kinds)?);
        Some(SlotContent { slot, holds })
    });
    SlotContents::new(slots.collect()).unwrap_or_default()
}

/// The inventory with these `slots` and the hotbar slot `selected` in hand.
pub(super) fn inventory(
    slots: &SlotContents,
    selected: usize,
    arrivals: &Arrivals,
) -> Result<Inventory, BadMessage> {
    let (mut hotbar, mut backpack) = <([_; _], [_; _])>::default();
    for SlotContent { slot, holds } in slots.iter() {
        let place: &mut Option<ItemStack> = match slot {
            SlotPlace::Hotbar(slot) => &mut hotbar[slot.get() as usize],
            SlotPlace::Backpack(slot) => &mut backpack[slot.get() as usize],
            _ => return Err(BadMessage::Damaged),
        };
        let holds = holds.as_ref();
        *place = holds.map(|stack| item(stack, arrivals)).transpose()?;
    }
    Ok(Inventory::from_slots(hotbar, backpack, selected))
}

/// The faces of a block in the order of [`FACES`].
const SIDES: [Face; 6] = [
    Face::East,
    Face::West,
    Face::Up,
    Face::Down,
    Face::South,
    Face::North,
];

/// The face of a block that is in the direction `out` of it.
pub(super) fn face(out: IVec3) -> Option<Face> {
    let at = FACES.iter().position(|face| *face == out)?;
    SIDES.get(at).copied()
}

/// The direction out of a block through `face`.
pub(super) fn out_of(face: Face) -> IVec3 {
    let sides = SIDES.iter().zip(FACES);
    let mut found = sides.filter(|(side, _)| **side == face);
    found.next().map_or(IVec3::Y, |(_, out)| out)
}

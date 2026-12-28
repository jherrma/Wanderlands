//! What the messages say of players and items, made from what the game knows of
//! them and turned back into it (`PROTOCOL.md`, Values).

use std::f32::consts::{FRAC_PI_2, TAU};

use super::land::{Arrivals, Kinds};
use crate::inventory::Inventory;
use crate::items::stack::ItemStack;
use crate::player::movement::Body;
use crate::protocol::{
    BadMessage, BodyState, Finite, Point, SlotContent, SlotContents, SlotPlace, Stack, Turn, Within,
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

/// The slots of `inventory` that hold something.
pub(super) fn slots(inventory: &Inventory, kinds: &mut Kinds) -> SlotContents {
    let hotbar = (inventory.hotbar().iter().zip(0..))
        .filter_map(|(holds, slot)| Some((SlotPlace::Hotbar(Within::new(slot)?), holds)));
    let backpack = (inventory.grid().iter().zip(0..))
        .filter_map(|(holds, slot)| Some((SlotPlace::Backpack(Within::new(slot)?), holds)));
    let slots = hotbar.chain(backpack).filter_map(|(slot, holds)| {
        let holds = holds.as_ref()?;
        let look = kinds.look(&holds.id, &holds.states);
        let holds = Some(Stack {
            kind: look.kind,
            count: Within::new(holds.count)?,
            states: look.states,
            wear: holds.wear,
        });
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
        *place = match holds {
            Some(stack) => Some(ItemStack {
                id: arrivals.name(stack.kind)?.to_owned(),
                count: stack.count.get(),
                states: stack.states.0.clone(),
                wear: stack.wear,
            }),
            None => None,
        };
    }
    Ok(Inventory::from_slots(hotbar, backpack, selected))
}

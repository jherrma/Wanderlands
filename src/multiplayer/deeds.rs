//! What a guest asks for in the world (`PROTOCOL.md`, Playing). The host checks each
//! wish, does it by the rules its own player has, and answers.

use bevy::prelude::*;

use super::host::Host;
use super::slots::{self, screen_slot};
use crate::app_state::InGameOverlay;
use crate::inventory::clicks::{AllSlots, Click, ScreenSlot, SlotClicked};
use crate::inventory::drops::{drop_from_selected, drop_held};
use crate::inventory::pointer::HeldStack;
use crate::inventory::{Inventory, Slot};
use crate::items::list::every_item;
use crate::items::stack::ItemStack;
use crate::modes::GameMode;
use crate::player::movement::Body;
use crate::player::screens::{OpenScreen, Screens};
use crate::protocol::{
    self, ClientMessage, Denied, DenyCode, Done, Drop, Look, ScreenClose, ScreenOpen, SelectSlot,
    ServerMessage, SlotClick, SlotPlace,
};
use crate::scripting::content::active;
use crate::world::streaming::MadeWorld;

/// Whether a wish was done, or why not.
type Answer = Result<(), DenyCode>;

/// Does what the guest who is `player` asks for with `message`, if it can be done,
/// and answers them.
pub(super) fn answer(world: &mut World, player: Entity, message: ClientMessage) {
    let (sequence, done) = match message {
        ClientMessage::SelectSlot(SelectSlot { sequence, slot }) => {
            let inventory = world.get_mut::<Inventory>(player);
            let selected = inventory.map(|mut it| it.select(slot.get() as usize));
            (sequence, selected.map(|_| ()).ok_or(DenyCode::NotNow))
        }
        ClientMessage::ScreenOpen(ScreenOpen { sequence }) => {
            (sequence, open_inventory(world, player))
        }
        ClientMessage::ScreenClose(ScreenClose { sequence }) => (sequence, close(world, player)),
        ClientMessage::SlotClick(asked) => (asked.sequence, click(world, player, &asked)),
        ClientMessage::Drop(Drop {
            sequence,
            slot,
            all,
        }) => (sequence, run(world, drop_from, (player, slot, all))),
        // The rest comes later (#1237, #1239).
        _ => return,
    };
    let Some(mut host) = world.get_resource_mut::<Host>() else {
        return;
    };
    if let Some(guest) = host.guest_mut(player) {
        guest.link.send(&match done {
            Ok(()) => ServerMessage::Done(Done { sequence }),
            Err(code) => ServerMessage::Denied(Denied { sequence, code }),
        });
    }
}

/// Runs `system` once.
fn run<T: 'static, M, S: IntoSystem<In<T>, Answer, M> + 'static>(
    world: &mut World,
    system: S,
    input: T,
) -> Answer {
    let done = world.run_system_cached_with(system, input);
    done.unwrap_or(Err(DenyCode::NotNow))
}

/// The screen with slots that `player` has open, once it has turned as asked: they may
/// have asked for another in this frame.
fn screen_with_slots(world: &World, player: Entity) -> Result<InGameOverlay, DenyCode> {
    let screen = world.get::<OpenScreen>(player).map(OpenScreen::coming);
    let screen = screen.filter(|screen| InGameOverlay::WITH_SLOTS.contains(screen));
    screen.ok_or(DenyCode::NotNow)
}

fn turn(In((player, to)): In<(Entity, InGameOverlay)>, mut screens: Screens) -> Answer {
    screens.open(player, to);
    Ok(())
}

fn open_inventory(world: &mut World, player: Entity) -> Answer {
    let open = world.get::<OpenScreen>(player);
    if !open.is_some_and(OpenScreen::will_act) {
        return Err(DenyCode::NotNow);
    }
    run(world, turn, (player, InGameOverlay::Inventory))
}

fn close(world: &mut World, player: Entity) -> Answer {
    screen_with_slots(world, player)?;
    if let Some(guest) = world.resource_mut::<Host>().guest_mut(player) {
        guest.slots.close();
    }
    run(world, turn, (player, InGameOverlay::None))
}

fn click(world: &mut World, player: Entity, asked: &SlotClick) -> Answer {
    let screen = screen_with_slots(world, player)?;
    // Until it has turned, the slots are still those of the one before.
    let open = world.get::<OpenScreen>(player).map(OpenScreen::screen);
    if open != Some(screen) {
        return Err(DenyCode::NotNow);
    }
    slots::tell(world, player, false);
    let guest = world.resource_mut::<Host>().into_inner().guest_mut(player);
    guest.ok_or(DenyCode::NotNow)?.slots.check(asked)?;
    let slot = match &asked.slot {
        SlotPlace::ItemList(look) if screen == InGameOverlay::Inventory => {
            ScreenSlot::Listed(listed(world, player, look)?)
        }
        slot => screen_slot(slot).ok_or(DenyCode::Gone)?,
    };
    let click = match asked.click {
        protocol::Click::Left => Click::Left,
        protocol::Click::Right => Click::Right,
        protocol::Click::Most => Click::Most,
        protocol::Click::Across => Click::Across,
    };
    // They may still be known to have used a chest that is closed now.
    let into_chest = matches!(slot, ScreenSlot::Own(slot) if slot != Slot::Output);
    if click == Click::Most && into_chest && screen != InGameOverlay::Chest {
        return Err(DenyCode::NotNow);
    }
    let clicked = SlotClicked {
        player,
        slot,
        click,
    };
    let done = run(world, do_click, clicked);
    slots::tell(world, player, true);
    done
}

fn do_click(In(clicked): In<SlotClicked>, mut slots: AllSlots) -> Answer {
    (slots.click(&clicked)).then_some(()).ok_or(DenyCode::Gone)
}

/// The item of the item list that `look` names.
fn listed(world: &World, player: Entity, look: &Look) -> Result<ItemStack, DenyCode> {
    let mode = world.get::<GameMode>(player);
    if !mode.is_some_and(|mode| mode.is_creative()) {
        return Err(DenyCode::Mode);
    }
    let ids = world.resource::<Host>().kinds.ids();
    let id = ids.get(usize::from(look.kind.0)).ok_or(DenyCode::Gone)?;
    let item = ItemStack::new(id.as_str(), 1).with_states(look.states.0.clone());
    let is_listed = every_item(active()).contains(&item);
    is_listed.then_some(item).ok_or(DenyCode::Gone)
}

fn drop_from(
    In((player, slot, all)): In<(Entity, SlotPlace, bool)>,
    mut world: ResMut<MadeWorld>,
    mut players: Query<(&Body, &mut Inventory, &mut HeldStack)>,
) -> Answer {
    let players = players.get_mut(player);
    let (body, mut inventory, mut held) = players.map_err(|_| DenyCode::NotNow)?;
    // Lying items are no blocks, so the land is not marked changed.
    let world = world.bypass_change_detection();
    let dropped = match slot {
        SlotPlace::Hotbar(slot) => {
            inventory.select(slot.get() as usize);
            drop_from_selected(&mut inventory, world, body.feet, all)
        }
        SlotPlace::Pointer => drop_held(world, body, &mut held),
        _ => false,
    };
    dropped.then_some(()).ok_or(DenyCode::NoItem)
}

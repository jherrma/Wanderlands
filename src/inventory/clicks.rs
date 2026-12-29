//! What a click on a slot of an open screen does (`specification/ITEMS.md`, The
//! inventory screen). The screen only asks for it with [`SlotClicked`], as in the
//! world of another game that game decides (`specification/MULTIPLAYER.md`,
//! Playing together).

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::pointer::{HeldStack, pick_item};
use super::{Inventory, Slot};
use crate::app_state::{UsedBlock, rules_run_here};
use crate::blocks::contents::BlockContents;
use crate::blocks::kinds::chest::{self, CHEST_ID, UsedChest};
use crate::blocks::kinds::furnace::{FURNACE_ID, FurnaceSlot};
use crate::items::stack::ItemStack;
use crate::modes::GameMode;
use crate::world::streaming::MadeWorld;

/// One slot of a screen, or what stands for one.
#[derive(Debug, Clone, PartialEq)]
pub enum ScreenSlot {
    /// Of the player's own.
    Own(Slot),
    /// Of the chest that is open, counted over both halves of a large one.
    Chest(usize),
    /// Of the furnace that is open.
    Furnace(FurnaceSlot),
    /// An item of the item list.
    Listed(ItemStack),
}

/// The ways to click on a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Left,
    Right,
    /// Crafts as often as possible, takes a full stack from the item list, or
    /// moves the stack to or from the chest that is open.
    Most,
    /// Moves the stack between the backpack and the hotbar.
    Across,
}

/// `player` clicks on a slot of the screen they have open.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct SlotClicked {
    pub player: Entity,
    pub slot: ScreenSlot,
    pub click: Click,
}

/// Who clicks, and into what they look.
type Clicking = (
    Option<&'static GameMode>,
    &'static mut Inventory,
    &'static mut HeldStack,
    Option<&'static UsedBlock>,
    Option<&'static UsedChest>,
);

/// The slots of all players, chests and furnaces.
#[derive(SystemParam)]
pub(crate) struct AllSlots<'w, 's> {
    contents: Option<ResMut<'w, BlockContents>>,
    land: Option<Res<'w, MadeWorld>>,
    players: Query<'w, 's, Clicking>,
}

impl AllSlots<'_, '_> {
    /// Does what the click of a player does. The slot must be one of the screen
    /// they have open. Says whether it is still there: another player may have
    /// broken the chest or the furnace in this frame.
    pub(crate) fn click(
        &mut self,
        SlotClicked {
            player,
            slot,
            click,
        }: &SlotClicked,
    ) -> bool {
        let Ok((mode, mut inventory, mut held, used, chest)) = self.players.get_mut(*player) else {
            return false;
        };
        let mode = mode.copied().unwrap_or_default();
        let is_there = |place, id| {
            let land = self.land.as_ref();
            land.is_none_or(|land| land.block_id(place) == Some(id))
        };
        let contents = self.contents.as_deref_mut();
        let button = match click {
            Click::Left => Some(MouseButton::Left),
            Click::Right => Some(MouseButton::Right),
            Click::Most | Click::Across => None,
        };
        match (slot, button) {
            (ScreenSlot::Own(slot), Some(button)) => {
                inventory.click(*slot, &mut held.0, button, mode);
            }
            (ScreenSlot::Own(slot), None) if *click == Click::Across => {
                inventory.move_across(*slot);
            }
            (ScreenSlot::Own(Slot::Output), None) => {
                inventory.shift_click_output(&mut held.0, mode);
            }
            (ScreenSlot::Own(_) | ScreenSlot::Chest(_), _) => {
                let chest = chest.filter(|chest| chest.0.iter().all(|at| is_there(at, CHEST_ID)));
                let Some((contents, chest)) = contents.zip(chest) else {
                    return false;
                };
                contents.change_chest(chest.0, |slots| match (slot, button) {
                    (ScreenSlot::Chest(slot), Some(button)) => {
                        chest::click(slots, *slot, &mut held.0, button);
                    }
                    (ScreenSlot::Chest(slot), None) if *click == Click::Most => {
                        chest::give(slots, *slot, &mut inventory);
                    }
                    (ScreenSlot::Own(slot), _) => chest::take(slots, *slot, &mut inventory),
                    _ => {}
                });
            }
            (ScreenSlot::Furnace(slot), Some(button)) => {
                let used = used.filter(|used| is_there(used.0, FURNACE_ID));
                let furnace = (contents.zip(used)).and_then(|(all, used)| all.furnace_mut(used.0));
                let Some(furnace) = furnace else {
                    return false;
                };
                furnace.click(*slot, &mut held.0, button);
            }
            (ScreenSlot::Listed(item), _) if mode.is_creative() => match click {
                Click::Left => pick_item(item, &mut held.0, false),
                Click::Most => pick_item(item, &mut held.0, true),
                Click::Right | Click::Across => {}
            },
            (ScreenSlot::Furnace(_) | ScreenSlot::Listed(_), _) => {}
        }
        true
    }
}

/// Does the clicks of the frame in the order they were asked for.
pub(crate) fn click_slots(mut asked: MessageReader<SlotClicked>, mut slots: AllSlots) {
    for clicked in asked.read() {
        slots.click(clicked);
    }
}

struct ClicksPlugin;

impl Plugin for ClicksPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<SlotClicked>()
            .add_systems(Update, click_slots.run_if(rules_run_here));
    }
}

/// Lets the clicks on slots do something in `app`, once however often it is asked.
pub(crate) fn add_clicks(app: &mut App) {
    if !app.is_plugin_added::<ClicksPlugin>() {
        app.add_plugins(ClicksPlugin);
    }
}

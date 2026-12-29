//! What a guest's game asks the server for (`PROTOCOL.md`, Playing). It looks in
//! every frame at what the player does and asks in every tick, so that no player is
//! ever too fast for the server, however fast their hands or their wheel are.

use std::collections::VecDeque;

use bevy::prelude::*;

use super::slots::slot_place;
use super::visit::Visit;
use crate::app_state::InGameOverlay;
use crate::controls::Action;
use crate::inventory::Inventory;
use crate::inventory::clicks::{Click, ScreenSlot, SlotClicked};
use crate::inventory::pointer::DropHeldStack;
use crate::player::input::PlayerInput;
use crate::player::local::LocalPlayer;
use crate::player::screens::OpenScreen;
use crate::protocol::{
    self, ClientMessage, Drop, Look, ScreenClose, ScreenOpen, SelectSlot, SlotClick, SlotPlace,
    States, Within,
};

/// How many wishes are sent in a tick: 60 a second, and the server listens to 64.
const A_TICK: usize = 3;
/// The most wishes that wait. What the player does beyond them is lost.
const MOST: usize = 32;

/// What the server knows of the player's wishes, and those it is still to be told.
#[derive(Debug, Default)]
pub(super) struct Asks {
    waiting: VecDeque<ClientMessage>,
    /// The number of the last wish.
    sequence: u32,
    /// The hotbar slot in hand.
    pub selected: usize,
    /// The screen with slots that is open.
    pub open: InGameOverlay,
}

impl Asks {
    /// Asks for what `wish` makes with its number, unless too many wait. Says
    /// whether it does.
    fn ask(&mut self, wish: impl FnOnce(u32) -> ClientMessage) -> bool {
        if self.waiting.len() >= MOST {
            return false;
        }
        self.sequence = self.sequence.wrapping_add(1);
        self.waiting.push_back(wish(self.sequence));
        true
    }

    fn drop(&mut self, slot: SlotPlace, all: bool) {
        self.ask(|sequence| {
            ClientMessage::Drop(Drop {
                sequence,
                slot,
                all,
            })
        });
    }
}

type Asking = (
    &'static PlayerInput,
    &'static Inventory,
    &'static OpenScreen,
);

/// Notes what the player clicks on and drops.
pub(super) fn note(
    mut visit: ResMut<Visit>,
    own: Option<Single<Asking, With<LocalPlayer>>>,
    mut clicks: MessageReader<SlotClicked>,
    mut drops: MessageReader<DropHeldStack>,
) {
    let Some(own) = own else { return };
    let (input, inventory, _) = *own;
    let Visit {
        asks, shown, land, ..
    } = &mut *visit;
    if input.just_pressed(Action::Drop)
        && let Some(slot) = Within::new(inventory.selected() as u32)
    {
        let all = input.pressed(Action::WholeStack);
        asks.drop(SlotPlace::Hotbar(slot), all);
    }
    for clicked in clicks.read() {
        let slot = match &clicked.slot {
            ScreenSlot::Listed(item) => land.kind(&item.id).map(|kind| {
                let states = States(item.states.clone());
                SlotPlace::ItemList(Look { kind, states })
            }),
            slot => slot_place(slot),
        };
        let Some(slot) = slot else { continue };
        asks.ask(|sequence| {
            ClientMessage::SlotClick(SlotClick {
                sequence,
                screen: shown.screen,
                revision: shown.revision,
                slot,
                click: match clicked.click {
                    Click::Left => protocol::Click::Left,
                    Click::Right => protocol::Click::Right,
                    Click::Most => protocol::Click::Most,
                    Click::Across => protocol::Click::Across,
                },
            })
        });
    }
    for _ in drops.read() {
        asks.drop(SlotPlace::Pointer, true);
    }
}

/// Tells the server which hotbar slot is in hand and whether a screen is open, when
/// that has changed, and what the player has asked for.
pub(super) fn send(mut visit: ResMut<Visit>, own: Option<Single<Asking, With<LocalPlayer>>>) {
    let Some(own) = own else { return };
    let (_, inventory, open) = *own;
    let asks = &mut visit.asks;
    let selected = inventory.selected();
    if selected != asks.selected
        && let Some(slot) = Within::new(selected as u32)
        && asks.ask(|sequence| ClientMessage::SelectSlot(SelectSlot { sequence, slot }))
    {
        asks.selected = selected;
    }
    let screen = open.screen();
    if asks.open != InGameOverlay::None
        && asks.open != screen
        && asks.ask(|sequence| ClientMessage::ScreenClose(ScreenClose { sequence }))
    {
        asks.open = InGameOverlay::None;
    }
    // The screens of blocks open when the server says so.
    if asks.open == InGameOverlay::None
        && screen == InGameOverlay::Inventory
        && asks.ask(|sequence| ClientMessage::ScreenOpen(ScreenOpen { sequence }))
    {
        asks.open = screen;
    }
    for _ in 0..A_TICK {
        let Some(wish) = visit.asks.waiting.pop_front() else {
            break;
        };
        visit.link.send(&wish);
    }
}

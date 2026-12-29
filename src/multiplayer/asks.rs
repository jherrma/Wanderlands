//! What a guest's game asks the server for (`PROTOCOL.md`, Playing). It looks in
//! every frame at what the player does and asks in every tick, so that no player is
//! ever too fast for the server, however fast their hands or their wheel are.

use std::collections::VecDeque;

use bevy::prelude::*;

use super::forms::face;
use super::slots::slot_place;
use super::visit::Visit;
use crate::app_state::InGameOverlay;
use crate::controls::Action;
use crate::inventory::Inventory;
use crate::inventory::clicks::{Click, ScreenSlot, SlotClicked};
use crate::inventory::pointer::DropHeldStack;
use crate::player::death::{ReturnTo, ReturnToWorld};
use crate::player::hitting::Hitting;
use crate::player::input::PlayerInput;
use crate::player::local::LocalPlayer;
use crate::player::movement::Body;
use crate::player::pointing::{Pointed, PointedAt, entered_face, eye_and_view};
use crate::player::screens::OpenScreen;
use crate::player::using::Using;
use crate::protocol::{
    self, BlockPlace, BreakStart, BreakStop, ClientMessage, Drop, Face, Hit, Look, Return,
    ReturnPlace, ScreenClose, ScreenOpen, SelectSlot, SlotClick, SlotPlace, States, Use, UseStop,
    UseTarget, Within,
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
    /// The block they break.
    breaks: Option<IVec3>,
    /// The number of the wish that said so.
    break_wish: u32,
    /// Whether they hold the use button.
    uses: bool,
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

    /// The server has denied the wish `sequence`. A block it did not let the player
    /// break yet, as it has them a little behind, is asked for again.
    pub fn denied(&mut self, sequence: u32) {
        if self.breaks.is_some() && sequence == self.break_wish {
            self.breaks = None;
        }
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
    &'static Using,
    &'static PointedAt,
    &'static Body,
    &'static Hitting,
);

/// The block that a player with `body` points at, and the face of it they see. From
/// inside a block any face will do.
fn block_and_face(pointed: &PointedAt, body: &Body) -> Option<(BlockPlace, Face)> {
    let Pointed::Block(block) = pointed.0 else {
        return None;
    };
    let (eye, view) = eye_and_view(body);
    let face = entered_face(eye, view, block).and_then(face);
    Some((BlockPlace::new(block)?, face.unwrap_or(Face::Up)))
}

/// Notes what the player clicks on, drops, uses and hits, and that they return after
/// death.
pub(super) fn note(
    mut visit: ResMut<Visit>,
    own: Option<Single<Asking, With<LocalPlayer>>>,
    mut clicks: MessageReader<SlotClicked>,
    mut drops: MessageReader<DropHeldStack>,
    mut returns: MessageReader<ReturnToWorld>,
) {
    let Some(own) = own else { return };
    let (input, inventory, _, using, pointed, body, hitting) = *own;
    let Visit {
        asks,
        shown,
        land,
        others,
        ..
    } = &mut *visit;
    if hitting.now()
        && let Pointed::Creature(creature) = pointed.0
        && let Some(entity) = others.number_of(creature)
    {
        asks.ask(|sequence| ClientMessage::Hit(Hit { sequence, entity }));
    }
    if using.now()
        && let Some(slot) = Within::new(inventory.selected() as u32)
    {
        if asks.uses && !using.repeated() {
            // They let go and pressed again within a tick.
            asks.ask(|sequence| ClientMessage::UseStop(UseStop { sequence }));
        }
        let target = block_and_face(pointed, body);
        let target = target.map_or(UseTarget::Nothing, |(place, face)| UseTarget::Block {
            place,
            face,
        });
        asks.uses |= asks.ask(|sequence| {
            ClientMessage::Use(Use {
                sequence,
                target,
                slot,
            })
        });
    }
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
    for back in returns.read() {
        let to = match back.to {
            ReturnTo::AtSpawnPoint => ReturnPlace::SpawnPoint,
            ReturnTo::AtWorldStart => ReturnPlace::WorldStart,
        };
        asks.ask(|sequence| ClientMessage::Return(Return { sequence, to }));
    }
    for _ in drops.read() {
        asks.drop(SlotPlace::Pointer, true);
    }
}

/// Tells the server which hotbar slot is in hand, whether a screen is open and what
/// the player breaks, when that has changed, and what they have asked for.
pub(super) fn send(mut visit: ResMut<Visit>, own: Option<Single<Asking, With<LocalPlayer>>>) {
    let Some(own) = own else { return };
    let (input, inventory, open, _, pointed, body, _) = *own;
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
    let holds = |action| input.pressed(action) && open.acts();
    if asks.uses && !holds(Action::Use) {
        asks.uses = !asks.ask(|sequence| ClientMessage::UseStop(UseStop { sequence }));
    }
    let at = block_and_face(pointed, body).filter(|_| holds(Action::Break));
    let breaks = at.map(|(place, _)| place.get());
    if breaks != asks.breaks
        && asks.ask(|sequence| match at {
            Some((place, face)) => ClientMessage::BreakStart(BreakStart {
                sequence,
                place,
                face,
            }),
            None => ClientMessage::BreakStop(BreakStop { sequence }),
        })
    {
        asks.breaks = breaks;
        asks.break_wish = asks.sequence;
    }
    for _ in 0..A_TICK {
        let Some(wish) = visit.asks.waiting.pop_front() else {
            break;
        };
        visit.link.send(&wish);
    }
}

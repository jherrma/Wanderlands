//! What a guest's game asks the server for (`PROTOCOL.md`, Playing). It looks in
//! every frame at what the player does and asks at once, but never faster than the
//! server listens, however fast their hands or their wheel are.

use std::collections::VecDeque;

use bevy::ecs::query::ROQueryItem;
use bevy::prelude::*;

use super::forms::face;
use super::land::Arrivals;
use super::slots::slot_place;
use super::visit::Visit;
use crate::app_state::InGameOverlay;
use crate::controls::Action;
use crate::inventory::Inventory;
use crate::inventory::clicks::{Click, ScreenSlot, SlotClicked};
use crate::inventory::pointer::DropHeldStack;
use crate::messages::Said;
use crate::player::death::{ReturnTo, ReturnToWorld};
use crate::player::hitting::Hitting;
use crate::player::input::PlayerInput;
use crate::player::local::LocalPlayer;
use crate::player::movement::Body;
use crate::player::pointing::{Pointed, PointedAt, entered_face, eye_and_view};
use crate::player::screens::OpenScreen;
use crate::player::using::Using;
use crate::protocol::{
    self, BlockPlace, BreakStart, BreakStop, Chat, ChatText, ClientMessage, Drop, Face, Hit, Look,
    Return, ReturnPlace, ScreenClose, ScreenOpen, SelectSlot, SlotClick, SlotPlace, States, Use,
    UseStop, UseTarget, ViewDistance, Within,
};
use crate::world::simulation::DistanceSettings;

/// How many wishes are sent in a second, as the server listens to 64.
const RATE: f32 = 60.0;
/// The most that are sent at once.
const BURST: f32 = 8.0;
/// The most wishes that wait. What the player does beyond them is lost.
const MOST: usize = 32;

/// What the server knows of the player's wishes, and those it is still to be told.
#[derive(Debug, Default)]
pub(super) struct Asks {
    waiting: VecDeque<ClientMessage>,
    /// How many may be sent now.
    allowed: f32,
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
    /// How far the player wishes to see, in chunks.
    pub view_distance: u16,
}

impl Asks {
    pub fn with_view_distance(view_distance: u16) -> Self {
        Self {
            view_distance,
            ..default()
        }
    }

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

    /// Tells which hotbar slot is in hand, if the server does not know it yet.
    fn note_slot(&mut self, inventory: &Inventory) {
        let selected = inventory.selected();
        if selected != self.selected
            && let Some(slot) = Within::new(selected as u32)
            && self.ask(|sequence| ClientMessage::SelectSlot(SelectSlot { sequence, slot }))
        {
            self.selected = selected;
        }
    }

    /// Asks for another view distance once the player has chosen one.
    fn note_view_distance(&mut self, chunks: u16, land: &mut Arrivals) {
        if chunks != self.view_distance
            && self.ask(|sequence| ClientMessage::ViewDistance(ViewDistance { sequence, chunks }))
        {
            self.view_distance = chunks;
            land.expect(chunks);
        }
    }

    /// Asks for what the server does not know yet of the slot in hand, the open screen
    /// and what the player breaks and uses.
    fn note_state(&mut self, (input, inventory, open, _, pointed, body, _): ROQueryItem<Asking>) {
        self.note_slot(inventory);
        let screen = open.screen();
        if self.open != InGameOverlay::None
            && self.open != screen
            && self.ask(|sequence| ClientMessage::ScreenClose(ScreenClose { sequence }))
        {
            self.open = InGameOverlay::None;
        }
        // The screens of blocks open when the server says so.
        if self.open == InGameOverlay::None
            && screen == InGameOverlay::Inventory
            && self.ask(|sequence| ClientMessage::ScreenOpen(ScreenOpen { sequence }))
        {
            self.open = screen;
        }
        let holds = |action| input.pressed(action) && open.acts();
        if self.uses && !holds(Action::Use) {
            self.uses = !self.ask(|sequence| ClientMessage::UseStop(UseStop { sequence }));
        }
        let at = block_and_face(pointed, body).filter(|_| holds(Action::Break));
        let breaks = at.map(|(place, _)| place.get());
        if breaks != self.breaks
            && self.ask(|sequence| match at {
                Some((place, face)) => ClientMessage::BreakStart(BreakStart {
                    sequence,
                    place,
                    face,
                }),
                None => ClientMessage::BreakStop(BreakStop { sequence }),
            })
        {
            self.breaks = breaks;
            self.break_wish = self.sequence;
        }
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

/// Notes what the player clicks on, drops, uses, hits and writes, and that they return
/// after death.
pub(super) fn note(
    mut visit: ResMut<Visit>,
    own: Option<Single<Asking, With<LocalPlayer>>>,
    mut clicks: MessageReader<SlotClicked>,
    mut drops: MessageReader<DropHeldStack>,
    mut returns: MessageReader<ReturnToWorld>,
    mut says: MessageReader<Said>,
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
        // They hit with what they have in hand by now.
        asks.note_slot(inventory);
        asks.ask(|sequence| ClientMessage::Hit(Hit { sequence, entity }));
    }
    if using.now()
        && let Some(slot) = Within::new(inventory.selected() as u32)
    {
        if asks.uses && !using.repeated() {
            // They let go and pressed again before the server was told.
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
    for text in says.read().filter_map(|Said(text)| ChatText::new(text)) {
        asks.ask(|sequence| ClientMessage::Chat(Chat { sequence, text }));
    }
    for _ in drops.read() {
        asks.drop(SlotPlace::Pointer, true);
    }
}

/// Tells the server which hotbar slot is in hand, whether a screen is open, what the
/// player breaks and how far they wish to see, when that has changed, and what they have asked for.
pub(super) fn send(
    mut visit: ResMut<Visit>,
    time: Res<Time<Real>>,
    own: Option<Single<Asking, With<LocalPlayer>>>,
    distances: Res<DistanceSettings>,
) {
    let Some(own) = own else { return };
    let Visit {
        asks, link, land, ..
    } = &mut *visit;
    asks.allowed = (asks.allowed + RATE * time.delta_secs()).min(BURST);
    // What passes while the server cannot be told, as on a fast wheel, is left out.
    if (asks.waiting.len() as f32) < asks.allowed.floor() {
        asks.note_state(*own);
        asks.note_view_distance(distances.view.chunks() as u16, land);
    }
    while asks.allowed >= 1.0
        && let Some(wish) = asks.waiting.pop_front()
    {
        asks.allowed -= 1.0;
        link.send(&wish);
    }
}

//! The slots of a guest and the screen they have open (`PROTOCOL.md`, Playing):
//! what the host tells of them, and how a guest's game shows them. That game never
//! changes them itself, so they are always as the host has them.

use bevy::ecs::query::ROQueryItem;
use bevy::prelude::*;

use super::forms::{item, own_slots, stack};
use super::host::Host;
use super::land::{Arrivals, Kinds};
use crate::app_state::{InGameOverlay, PauseState, UsedBlock};
use crate::blocks::contents::BlockContents;
use crate::blocks::kinds::chest::{ChestPlaces, UsedChest};
use crate::blocks::kinds::furnace::{Furnace, FurnaceSlot, FurnaceSlots};
use crate::inventory::clicks::ScreenSlot;
use crate::inventory::pointer::HeldStack;
use crate::inventory::{Inventory, Slot};
use crate::items::stack::ItemStack;
use crate::player::local::LocalPlayer;
use crate::player::screens::OpenScreen;
use crate::protocol::{
    BadMessage, BlockPlace, DenyCode, FurnaceState, Screen, ScreenKind, ServerMessage, SlotClick,
    SlotContent, SlotContents, SlotPlace, Slots, Within,
};
use crate::scripting::content::active;

/// A slot of a guest, or none for what only stands for one.
pub(super) fn screen_slot(place: &SlotPlace) -> Option<ScreenSlot> {
    let at = |slot: u32| slot as usize;
    Some(match place {
        SlotPlace::Hotbar(slot) => ScreenSlot::Own(Slot::Hotbar(at(slot.get()))),
        SlotPlace::Backpack(slot) => ScreenSlot::Own(Slot::Grid(at(slot.get()))),
        SlotPlace::Crafting(slot) => ScreenSlot::Own(Slot::Craft(at(slot.get()))),
        SlotPlace::CraftingOutput => ScreenSlot::Own(Slot::Output),
        SlotPlace::FurnaceInput => ScreenSlot::Furnace(FurnaceSlot::Input),
        SlotPlace::FurnaceFuel => ScreenSlot::Furnace(FurnaceSlot::Fuel),
        SlotPlace::FurnaceOutput => ScreenSlot::Furnace(FurnaceSlot::Output),
        SlotPlace::Chest(slot) => ScreenSlot::Chest(at(slot.get())),
        SlotPlace::Pointer | SlotPlace::ItemList(_) => return None,
    })
}

/// The place `slot` has in a message; `None` for one beyond every screen and for an
/// item of the item list.
pub(super) fn slot_place(slot: &ScreenSlot) -> Option<SlotPlace> {
    Some(match slot {
        ScreenSlot::Own(Slot::Hotbar(at)) => SlotPlace::Hotbar(Within::new(*at as u32)?),
        ScreenSlot::Own(Slot::Grid(at)) => SlotPlace::Backpack(Within::new(*at as u32)?),
        ScreenSlot::Own(Slot::Craft(at)) => SlotPlace::Crafting(Within::new(*at as u32)?),
        ScreenSlot::Own(Slot::Output) => SlotPlace::CraftingOutput,
        ScreenSlot::Furnace(FurnaceSlot::Input) => SlotPlace::FurnaceInput,
        ScreenSlot::Furnace(FurnaceSlot::Fuel) => SlotPlace::FurnaceFuel,
        ScreenSlot::Furnace(FurnaceSlot::Output) => SlotPlace::FurnaceOutput,
        ScreenSlot::Chest(at) => SlotPlace::Chest(Within::new(*at as u32)?),
        ScreenSlot::Listed(_) => return None,
    })
}

/// What the host reads of a guest to tell them of their slots.
pub(super) type Slotted = (
    &'static OpenScreen,
    &'static Inventory,
    &'static HeldStack,
    Option<&'static UsedBlock>,
    Option<&'static UsedChest>,
);

/// What a guest has before them.
struct View<'a> {
    kind: ScreenKind,
    block: Option<IVec3>,
    slots: Vec<(SlotPlace, Option<&'a ItemStack>)>,
    progress: Option<FurnaceState>,
}

impl<'a> View<'a> {
    fn of(
        (open, inventory, _, used, chest): ROQueryItem<'a, '_, Slotted>,
        contents: &'a BlockContents,
    ) -> Self {
        let used = used.map(|used| used.0);
        let (kind, block) = match open.screen() {
            InGameOverlay::Inventory => (ScreenKind::Inventory, None),
            InGameOverlay::Workbench => (ScreenKind::Workbench, used),
            InGameOverlay::Furnace => (ScreenKind::Furnace, used),
            InGameOverlay::Chest => match chest.map(|chest| chest.0) {
                Some(ChestPlaces { upper, lower: None }) => (ScreenKind::Chest, Some(upper)),
                large => (ScreenKind::LargeChest, large.map(|large| large.upper)),
            },
            _ => (ScreenKind::Nothing, None),
        };
        let mut slots: Vec<_> = own_slots(inventory).collect();
        let mut progress = None;
        match (kind, block, chest) {
            (ScreenKind::Inventory | ScreenKind::Workbench, ..) => {
                let grid = (0..inventory.crafting_slots()).filter_map(|slot| {
                    let place = SlotPlace::Crafting(Within::new(slot as u32)?);
                    Some((place, inventory.get(Slot::Craft(slot))))
                });
                slots.extend(grid);
                slots.push((SlotPlace::CraftingOutput, inventory.get(Slot::Output)));
            }
            (ScreenKind::Furnace, Some(block), _) => {
                let furnace = contents.furnace(block);
                let holds = |slot: fn(&FurnaceSlots) -> &Option<ItemStack>| {
                    furnace.and_then(|furnace| slot(&furnace.slots).as_ref())
                };
                slots.extend([
                    (SlotPlace::FurnaceInput, holds(|slots| &slots.input)),
                    (SlotPlace::FurnaceFuel, holds(|slots| &slots.fuel)),
                    (SlotPlace::FurnaceOutput, holds(|slots| &slots.output)),
                ]);
                let done = furnace.map_or(0.0, Furnace::progress_fraction);
                progress = Within::new((done * 1000.0) as u32).map(|thousandths| FurnaceState {
                    thousandths,
                    burning: furnace.is_some_and(Furnace::burning),
                });
            }
            (ScreenKind::Chest | ScreenKind::LargeChest, _, Some(chest)) => {
                slots.extend((0..chest.0.slots()).filter_map(|slot| {
                    let place = SlotPlace::Chest(Within::new(slot as u32)?);
                    Some((place, contents.chest_slot(chest.0, slot)))
                }));
            }
            _ => {}
        }
        Self {
            kind,
            block,
            slots,
            progress,
        }
    }
}

/// A slot as a guest was told of it.
#[derive(Debug)]
struct ToldSlot {
    slot: SlotPlace,
    holds: Option<ItemStack>,
    /// The revision in which it last changed by anything but the guest's clicks.
    changed: u32,
}

/// What a guest was told of their slots.
#[derive(Debug, Default)]
pub(super) struct Told {
    /// The number of the screen: 0 for that of no block.
    screen: u32,
    /// How many screens of blocks they were told of.
    screens: u32,
    open: Option<(ScreenKind, Option<IVec3>)>,
    revision: u32,
    slots: Vec<ToldSlot>,
    held: Option<ItemStack>,
    /// As [`ToldSlot::changed`], for the stack on the pointer.
    held_changed: u32,
    progress: Option<FurnaceState>,
}

impl Told {
    /// The guest closes their screen, so the next one is told from anew, also when
    /// it is the same.
    pub fn close(&mut self) {
        self.open = None;
    }

    /// Whether what the guest clicks on is still as they saw it. What only their
    /// earlier clicks have changed is, as the answers may be on their way.
    pub fn check(&self, click: &SlotClick) -> Result<(), DenyCode> {
        if click.screen != self.screen {
            return Err(DenyCode::NotNow);
        }
        let slot = self.slots.iter().find(|told| told.slot == click.slot);
        let changed = match (&click.slot, slot) {
            (SlotPlace::ItemList(_), _) => 0,
            (_, slot) => slot.ok_or(DenyCode::Gone)?.changed,
        };
        if changed.max(self.held_changed) > click.revision {
            return Err(DenyCode::Gone);
        }
        Ok(())
    }

    /// What is new to the guest, if anything is. `by_guest` says that only their own
    /// click can have changed it.
    pub fn tell(
        &mut self,
        guest: ROQueryItem<Slotted>,
        contents: &BlockContents,
        by_guest: bool,
        kinds: &mut Kinds,
    ) -> Option<ServerMessage> {
        let held = guest.2.0.as_ref();
        let view = View::of(guest, contents);
        let turned = self.open != Some((view.kind, view.block));
        let revision = self.revision + 1;
        let mut news = Vec::new();
        let mut told = std::mem::take(&mut self.slots).into_iter();
        for (slot, holds) in view.slots {
            let before = told.next().filter(|told| told.slot == slot);
            let same = (before.as_ref()).is_some_and(|told| told.holds.as_ref() == holds);
            // A screen that turned starts empty.
            if (turned && holds.is_some()) || (!turned && !same) {
                news.push(SlotContent {
                    slot: slot.clone(),
                    holds: holds.and_then(|holds| stack(holds, kinds)),
                });
            }
            let changed = match &before {
                Some(told) if same || by_guest => told.changed,
                // A slot that has just come and is empty, as those for crafting are.
                None if holds.is_none() => 0,
                _ => revision,
            };
            self.slots.push(match before {
                Some(told) if same => told,
                _ => ToldSlot {
                    slot,
                    holds: holds.cloned(),
                    changed,
                },
            });
        }
        let held_same = self.held.as_ref() == held;
        if !turned && news.is_empty() && held_same && self.progress == view.progress {
            return None;
        }
        self.revision = revision;
        if !held_same {
            self.held = held.cloned();
            if !by_guest {
                self.held_changed = revision;
            }
        }
        self.progress.clone_from(&view.progress);
        let slots = SlotContents::new(news).unwrap_or_default();
        let held = held.and_then(|held| stack(held, kinds));
        if !turned {
            return Some(ServerMessage::Slots(Slots {
                screen: self.screen,
                revision,
                slots,
                held,
                progress: view.progress,
            }));
        }
        self.open = Some((view.kind, view.block));
        self.screen = 0;
        if view.block.is_some() {
            self.screens += 1;
            self.screen = self.screens;
        }
        Some(ServerMessage::Screen(Screen {
            screen: self.screen,
            revision,
            kind: view.kind,
            block: view.block.and_then(BlockPlace::new),
            slots,
            held,
            progress: view.progress,
        }))
    }
}

/// Tells the guests what is new in their slots; with `whose` only that guest, and
/// whether but for their own clicks nothing can have changed.
pub(super) fn tell_slots(
    In(whose): In<Option<(Entity, bool)>>,
    mut host: ResMut<Host>,
    contents: Res<BlockContents>,
    players: Query<Slotted>,
) {
    let Host { guests, kinds, .. } = &mut *host;
    for guest in guests {
        let by_guest = whose.is_some_and(|(_, by_guest)| by_guest);
        let player = guest.entity().filter(|player| {
            let only = whose.map(|(only, _)| only);
            only.is_none_or(|only| only == *player)
        });
        let Some(Ok(player)) = player.map(|player| players.get(player)) else {
            continue;
        };
        // They may just have closed the screen that is still open in this frame.
        if player.0.coming() != player.0.screen() {
            continue;
        }
        if let Some(news) = guest.slots.tell(player, &contents, by_guest, kinds) {
            guest.tell(kinds, &news);
        }
    }
}

/// Tells the guest who is `player` what is new in their slots now.
pub(super) fn tell(world: &mut World, player: Entity, by_guest: bool) {
    if let Err(error) = world.run_system_cached_with(tell_slots, Some((player, by_guest))) {
        error!("a guest is not told of their slots: {error}");
    }
}

/// The screen a guest's game was told of last.
#[derive(Debug, Default)]
pub(super) struct Shown {
    pub screen: u32,
    pub revision: u32,
    kind: Option<ScreenKind>,
    block: IVec3,
    /// What came before the player was in the world.
    early: Option<News>,
}

/// What is new in the slots of the player.
#[derive(Debug)]
pub(super) struct News {
    /// They all are new, those that are not named hold nothing.
    pub turned: bool,
    pub kind: ScreenKind,
    block: IVec3,
    slots: Vec<(ScreenSlot, Option<ItemStack>)>,
    held: Option<ItemStack>,
    progress: Option<FurnaceState>,
}

/// The screen over the world that `kind` is, if it is that of a block.
pub(super) fn block_screen(kind: ScreenKind) -> Option<InGameOverlay> {
    match kind {
        ScreenKind::Workbench => Some(InGameOverlay::Workbench),
        ScreenKind::Furnace => Some(InGameOverlay::Furnace),
        ScreenKind::Chest | ScreenKind::LargeChest => Some(InGameOverlay::Chest),
        ScreenKind::Inventory | ScreenKind::Nothing => None,
    }
}

impl Shown {
    /// Keeps `news` until the player is in the world.
    pub fn keep(&mut self, news: News) {
        match &mut self.early {
            Some(early) if !news.turned => {
                for (slot, holds) in news.slots {
                    early.slots.retain(|(before, _)| *before != slot);
                    early.slots.push((slot, holds));
                }
                (early.held, early.progress) = (news.held, news.progress);
            }
            early => *early = Some(news),
        }
    }

    /// What was kept.
    pub fn take_early(&mut self) -> Option<News> {
        self.early.take()
    }

    pub fn screen(&mut self, screen: Screen, arrivals: &Arrivals) -> Result<News, BadMessage> {
        if block_screen(screen.kind).is_some() != screen.block.is_some() {
            return Err(BadMessage::Damaged);
        }
        self.screen = screen.screen;
        self.kind = Some(screen.kind);
        self.block = screen.block.map_or(IVec3::ZERO, BlockPlace::get);
        let slots = Slots {
            screen: screen.screen,
            revision: screen.revision,
            slots: screen.slots,
            held: screen.held,
            progress: screen.progress,
        };
        let news = self.slots(slots, arrivals)?;
        Ok(News {
            turned: true,
            ..news
        })
    }

    pub fn slots(&mut self, slots: Slots, arrivals: &Arrivals) -> Result<News, BadMessage> {
        let kind = self.kind.filter(|_| slots.screen == self.screen);
        let kind = kind.ok_or(BadMessage::Damaged)?;
        self.revision = slots.revision;
        let read = |content: &SlotContent| {
            let slot = screen_slot(&content.slot).ok_or(BadMessage::Damaged)?;
            let holds = content.holds.as_ref();
            Ok((slot, holds.map(|holds| item(holds, arrivals)).transpose()?))
        };
        Ok(News {
            turned: false,
            kind,
            block: self.block,
            slots: slots.slots.iter().map(read).collect::<Result<_, _>>()?,
            held: (slots.held.as_ref())
                .map(|held| item(held, arrivals))
                .transpose()?,
            progress: slots.progress,
        })
    }
}

type Carrying = (Entity, &'static mut Inventory, &'static mut HeldStack);

/// Gives the player at this computer what is new in their slots, and opens or closes
/// the screen of a block when the host does.
pub(super) fn show(
    In(news): In<News>,
    mut commands: Commands,
    own: Option<Single<Carrying, With<LocalPlayer>>>,
    mut contents: ResMut<BlockContents>,
    overlay: Res<State<InGameOverlay>>,
    pause: Res<State<PauseState>>,
    mut next: ResMut<NextState<InGameOverlay>>,
) {
    let Some(own) = own else { return };
    let (player, mut inventory, mut held) = own.into_inner();
    let chest = ChestPlaces {
        upper: news.block,
        // Which of the places beside it does not matter: only the screen asks.
        lower: (news.kind == ScreenKind::LargeChest)
            .then(|| news.block.with_x(news.block.x.wrapping_add(1))),
    };
    if news.turned {
        inventory.show_nothing(news.kind == ScreenKind::Workbench);
        // Only the block of the open screen holds anything here.
        *contents = BlockContents::default();
        let opens = block_screen(news.kind);
        if opens == Some(InGameOverlay::Chest) {
            commands.entity(player).insert(UsedChest(chest));
        } else if opens.is_some() {
            commands.entity(player).insert(UsedBlock(news.block));
        }
        let is_of_block = matches!(
            overlay.get(),
            InGameOverlay::Workbench | InGameOverlay::Furnace | InGameOverlay::Chest
        );
        match opens {
            // Their player has opened the menu meanwhile.
            Some(_) if *pause.get() == PauseState::Paused => {}
            Some(screen) => next.set(screen),
            None if is_of_block && news.kind == ScreenKind::Nothing => {
                next.set(InGameOverlay::None);
            }
            None => {}
        }
    }
    held.set_if_neq(HeldStack(news.held));
    for (slot, holds) in news.slots {
        match slot {
            ScreenSlot::Own(slot) => inventory.show(slot, holds),
            ScreenSlot::Chest(slot) => contents.change_chest(chest, |slots| {
                if let Some(slot) = slots.get_mut(slot) {
                    *slot = holds;
                }
            }),
            ScreenSlot::Furnace(slot) => {
                let Some(furnace) = contents.furnace_mut(news.block) else {
                    continue;
                };
                *match slot {
                    FurnaceSlot::Input => &mut furnace.slots.input,
                    FurnaceSlot::Fuel => &mut furnace.slots.fuel,
                    FurnaceSlot::Output => &mut furnace.slots.output,
                } = holds;
            }
            ScreenSlot::Listed(_) => {}
        }
    }
    if let Some(progress) = news.progress
        && let Some(furnace) = contents.furnace_mut(news.block)
    {
        furnace.burn_left = progress.burning.into();
        furnace.progress = progress.thousandths.get() * active().smelting().time / 1000;
    }
}

//! What a guest asks for in the world (`PROTOCOL.md`, Playing). The host checks each
//! wish, does it by the rules its own player has, and answers.

use bevy::ecs::component::Mutable;
use bevy::prelude::*;

use super::forms::out_of;
use super::host::Host;
use super::slots::{self, screen_slot};
use crate::app_state::{InGameOverlay, UsedBlock};
use crate::blocks::kinds::chest::UsedChest;
use crate::controls::Action;
use crate::creatures::body::CreatureBody;
use crate::creatures::health::Dying;
use crate::inventory::clicks::{AllSlots, Click, ScreenSlot, SlotClicked};
use crate::inventory::drops::{drop_from_selected, drop_held};
use crate::inventory::pointer::HeldStack;
use crate::inventory::{Inventory, Slot};
use crate::items::list::every_item;
use crate::items::stack::ItemStack;
use crate::modes::GameMode;
use crate::player::SentMoves;
use crate::player::death::{ReturnTo, ReturnToWorld};
use crate::player::eating::start_eating_for;
use crate::player::hitting::hit_by;
use crate::player::input::PlayerInput;
use crate::player::movement::Body;
use crate::player::placing::place_for;
use crate::player::pointing::{
    Breaks, Pointed, PointedAt, block_reach, eye_and_view, reaches_to_hit, sight_in, turned_to,
};
use crate::player::screens::{OpenScreen, Screens};
use crate::player::using::Using;
use crate::protocol::{
    self, BreakStart, BreakStop, ClientMessage, Denied, DenyCode, Done, Drop, EntityId, Hit,
    HotbarSlot, Look, Return, ReturnPlace, ScreenClose, ScreenOpen, SelectSlot, ServerMessage,
    SlotClick, SlotPlace, Use, UseStop, UseTarget,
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
            (sequence, select(world, player, slot))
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
        ClientMessage::BreakStart(BreakStart {
            sequence,
            place,
            face,
        }) => {
            let at = (place.get(), out_of(face));
            (sequence, start_break(world, player, at))
        }
        ClientMessage::BreakStop(BreakStop { sequence }) => (sequence, stop_break(world, player)),
        ClientMessage::Use(Use {
            sequence,
            target,
            slot,
        }) => (sequence, use_on(world, player, target, slot)),
        ClientMessage::Hit(Hit { sequence, entity }) => (sequence, hit(world, player, entity)),
        ClientMessage::UseStop(UseStop { sequence }) => {
            let stop = |input: &mut PlayerInput| input.release(Action::Use);
            (sequence, change(world, player, stop))
        }
        ClientMessage::Return(Return { sequence, to }) => (sequence, come_back(world, player, to)),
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

/// Changes what `player` has of `T`.
fn change<T: Component<Mutability = Mutable>, R>(
    world: &mut World,
    player: Entity,
    change: impl FnOnce(&mut T) -> R,
) -> Result<R, DenyCode> {
    let its = world.get_mut::<T>(player);
    its.map(|mut its| change(&mut its)).ok_or(DenyCode::NotNow)
}

fn select(world: &mut World, player: Entity, slot: HotbarSlot) -> Answer {
    change(world, player, |inventory: &mut Inventory| {
        inventory.select(slot.get() as usize);
    })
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
    acts(world, player)?;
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

/// Whether what `player` does acts in the world.
fn acts(world: &World, player: Entity) -> Answer {
    let open = world.get::<OpenScreen>(player);
    let acts = open.is_some_and(OpenScreen::will_act);
    acts.then_some(()).ok_or(DenyCode::NotNow)
}

/// The body of `player` as it looks at the face of the block `at`, if they can.
fn looks_at(world: &World, player: Entity, at: (IVec3, IVec3)) -> Result<Body, DenyCode> {
    let guest = world
        .entity(player)
        .get_components::<(&Body, &GameMode, &Inventory)>();
    let (body, mode, inventory) = guest.map_err(|_| DenyCode::NotNow)?;
    let land = world.get_resource::<MadeWorld>().ok_or(DenyCode::NotNow)?;
    turned_to(body, *mode, at, sight_in(land, inventory)).ok_or(DenyCode::Reach)
}

fn stop_break(world: &mut World, player: Entity) -> Answer {
    let stop = |breaks: &mut Breaks| breaks.lets_go = true;
    change(world, player, stop)
}

fn start_break(world: &mut World, player: Entity, at: (IVec3, IVec3)) -> Answer {
    let can = acts(world, player).and_then(|()| looks_at(world, player, at));
    if let Err(code) = can {
        // They have turned away from what they broke before, if anything.
        _ = stop_break(world, player);
        return Err(code);
    }
    let breaks = Breaks {
        block: Some(at),
        lets_go: false,
    };
    let there = PointedAt(Pointed::Block(at.0));
    world.entity_mut(player).insert((breaks, there));
    change(world, player, |input: &mut PlayerInput| {
        input.hold(Action::Break);
    })
}

/// The guests who have let go of a block do not break it any more. They have broken
/// it for a tick at least, which is all it takes in creative mode.
pub(super) fn let_go(mut guests: Query<(&mut Breaks, &mut PlayerInput)>) {
    for (mut breaks, mut input) in &mut guests {
        if breaks.lets_go {
            *breaks = Breaks::default();
            input.release(Action::Break);
        }
    }
}

fn use_on(world: &mut World, player: Entity, target: UseTarget, slot: HotbarSlot) -> Answer {
    acts(world, player)?;
    select(world, player, slot)?;
    let holds_on = change(world, player, |input: &mut PlayerInput| {
        let held = input.pressed(Action::Use);
        input.hold(Action::Use);
        held
    })?;
    change(world, player, |using: &mut Using| using.once(holds_on))?;
    let done = use_now(world, player, target);
    change(world, player, Using::rest)?;
    done
}

/// `player` uses what they have in hand, on a block or on nothing.
fn use_now(world: &mut World, player: Entity, target: UseTarget) -> Answer {
    if let UseTarget::Block { place, face } = target {
        let place = place.get();
        let looks = looks_at(world, player, (place, out_of(face)))?;
        change(world, player, |pointed: &mut PointedAt| {
            pointed.0 = Pointed::Block(place);
        })?;
        // The rule asks the body where the player looks.
        let turn = |to: Body| move |body: &mut Body| std::mem::replace(body, to);
        let before = change(world, player, turn(looks))?;
        let used = world.run_system_cached_with(place_for::<MadeWorld>, player);
        change(world, player, turn(before))?;
        used.map_err(|_| DenyCode::NotNow)?;
    }
    let ate = world.run_system_cached_with(start_eating_for, player);
    ate.map_err(|_| DenyCode::NotNow)
}

fn hit(world: &mut World, player: Entity, entity: EntityId) -> Answer {
    acts(world, player)?;
    let hit = Entity::try_from_bits(entity.0).ok_or(DenyCode::Gone)?;
    // At first players cannot hurt each other (`specification/MULTIPLAYER.md`, Playing
    // together). Nothing sets the rule of the world that lets them yet.
    if world.get::<Body>(hit).is_some() {
        return Err(DenyCode::Permission);
    }
    let area = world
        .get::<CreatureBody>(hit)
        .filter(|_| world.get::<Dying>(hit).is_none())
        .ok_or(DenyCode::Gone)?;
    let guest = world
        .entity(player)
        .get_components::<(&Body, &GameMode, &Inventory)>();
    let (body, mode, inventory) = guest.map_err(|_| DenyCode::NotNow)?;
    let land = world.get_resource::<MadeWorld>().ok_or(DenyCode::NotNow)?;
    if !reaches_to_hit(body, *mode, area.hit_box(), sight_in(land, inventory)) {
        return Err(DenyCode::Reach);
    }
    let done = world.run_system_cached_with(hit_by::<MadeWorld>, (player, hit));
    done.map_err(|_| DenyCode::NotNow)
}

type LooksInto = (
    Entity,
    &'static Body,
    &'static GameMode,
    Option<&'static UsedBlock>,
    Option<&'static UsedChest>,
);

/// Closes the screen of a block that a guest cannot reach any more.
pub(super) fn close_out_of_reach(guests: Query<LooksInto, With<SentMoves>>, mut screens: Screens) {
    for (player, body, mode, used, chest) in &guests {
        let places: Vec<IVec3> = match screens.screen(player) {
            InGameOverlay::Workbench | InGameOverlay::Furnace => {
                used.iter().map(|used| used.0).collect()
            }
            InGameOverlay::Chest => chest.iter().flat_map(|chest| chest.0.iter()).collect(),
            _ => continue,
        };
        let (eye, _) = eye_and_view(body);
        let reaches = |place: &IVec3| {
            let low = place.as_vec3();
            eye.distance(eye.clamp(low, low + Vec3::ONE)) <= block_reach(*mode)
        };
        if !places.iter().any(reaches) {
            screens.open(player, InGameOverlay::None);
        }
    }
}

fn come_back(world: &mut World, player: Entity, to: ReturnPlace) -> Answer {
    let screen = world.get::<OpenScreen>(player).map(OpenScreen::screen);
    if screen != Some(InGameOverlay::Death) {
        return Err(DenyCode::NotNow);
    }
    let to = match to {
        ReturnPlace::SpawnPoint => ReturnTo::AtSpawnPoint,
        ReturnPlace::WorldStart => ReturnTo::AtWorldStart,
    };
    world.write_message(ReturnToWorld { player, to });
    Ok(())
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

//! A guest's items and screens are as the host has them.

use super::land::{content, look, world_state};
use super::*;
use crate::app_state::{InGameOverlay, UsedBlock};
use crate::blocks::contents::BlockContents;
use crate::blocks::kinds::air::AIR_ID;
use crate::blocks::kinds::chest::{CHEST_ID, ChestPlaces, UsedChest};
use crate::blocks::kinds::furnace::{FURNACE_ID, FurnaceSlot};
use crate::blocks::state::tree_states;
use crate::controls::Action;
use crate::inventory::Slot;
use crate::inventory::clicks::{Click, ScreenSlot, SlotClicked};
use crate::multiplayer::land::content_digest;
use crate::player::breaking::BlockBroken;
use crate::player::input::PlayerInput;
use crate::player::screens::{OpenScreen, Screens};
use crate::player::testing::OwnPlayer;
use crate::protocol::{
    self, BlockPlace, DenyCode, Drop, Look, Screen, ScreenClose, ScreenKind, ScreenOpen, SlotClick,
    SlotContent, SlotPlace, Slots, Stack,
};

const SAND: &str = "wanderlands:item:sand";
const LOG: &str = "wanderlands:item:log";

pub(super) fn sand(count: u32) -> ItemStack {
    ItemStack::new(SAND, count)
}

fn logs(count: u32) -> ItemStack {
    ItemStack::new(LOG, count).with_states(tree_states("birch"))
}

/// Where the chest or the furnace of a test stands.
fn beside(app: &App) -> IVec3 {
    let start = app.world().resource::<MadeWorld>().start_feet();
    start.floor().as_ivec3() + IVec3::X * 2
}

pub(super) fn set_block(app: &mut App, place: IVec3, id: &str) {
    let mut world = app.world_mut().resource_mut::<MadeWorld>();
    assert_eq!(world.set_block(place, id), Ok(()));
}

/// A chest with `stack` in its first slot.
pub(super) fn put_chest(app: &mut App, stack: ItemStack) -> ChestPlaces {
    let place = beside(app);
    set_block(app, place, CHEST_ID);
    let places = ChestPlaces::single(place);
    let mut contents = app.world_mut().resource_mut::<BlockContents>();
    contents.change_chest(places, |slots| slots[0] = Some(stack));
    places
}

/// `player` uses a block with the screen `screen`.
pub(super) fn open(app: &mut App, player: Entity, screen: InGameOverlay, places: ChestPlaces) {
    let mut entity = app.world_mut().entity_mut(player);
    entity.insert((UsedChest(places), UsedBlock(places.upper)));
    let opened = app.world_mut().run_system_cached_with(
        |In((player, screen)), mut screens: Screens| screens.open(player, screen),
        (player, screen),
    );
    assert!(opened.is_ok());
}

/// The player at `app`'s computer clicks.
pub(super) fn click(app: &mut App, slot: ScreenSlot, click: Click) {
    let player = app.own_entity();
    app.world_mut().write_message(SlotClicked {
        player,
        slot,
        click,
    });
}

pub(super) fn give(party: &mut Party, player: Entity, stack: ItemStack) {
    let inventory = party.app.world_mut().get_mut::<Inventory>(player);
    assert_eq!(inventory.map(|mut it| it.add(&stack)), Some(stack.count));
}

pub(super) fn frames(party: &mut Party, count: usize) {
    (0..count).for_each(|_| party.frame());
}

pub(super) fn overlay(app: &App) -> InGameOverlay {
    *app.world()
        .resource::<bevy::prelude::State<InGameOverlay>>()
        .get()
}

fn in_chest(app: &App, slot: usize) -> Option<ItemStack> {
    let mut world = app.world().try_query::<&UsedChest>();
    let used = world.as_mut().and_then(|it| it.iter(app.world()).next())?;
    let contents = app.world().resource::<BlockContents>();
    contents.chest_slot(used.0, slot).cloned()
}

/// How much sand there is in the world, wherever it is.
pub(super) fn all_sand(app: &mut App) -> u32 {
    let world = app.world_mut();
    let of = |stack: Option<&ItemStack>| stack.filter(|it| it.id == SAND).map_or(0, |it| it.count);
    let mut players = world.query::<(&Inventory, &HeldStack)>();
    let carried = players.iter(world).map(|(inventory, held)| {
        let craft = (0..9).map(Slot::Craft).map(|slot| of(inventory.get(slot)));
        let own = inventory.hotbar().iter().chain(inventory.grid());
        own.map(|it| of(it.as_ref())).sum::<u32>() + craft.sum::<u32>() + of(held.0.as_ref())
    });
    let mut sum = carried.sum::<u32>();
    let land = world.resource::<MadeWorld>();
    sum += (land.items().iter())
        .map(|item| of(Some(&item.stack)))
        .sum::<u32>();
    let contents = world.resource::<BlockContents>();
    let stores = land.made_chunks().filter_map(|chunk| contents.chunk(chunk));
    for store in stores {
        let chests = store.chests.iter().flat_map(|(_, chest)| chest.stacks());
        sum += chests.map(|it| of(Some(it))).sum::<u32>();
    }
    sum
}

// specification/MULTIPLAYER.md, Playing together: the server decides the
// inventories.
#[test]
fn a_guests_items_are_as_the_host_has_them() {
    let (mut party, anna) = Party::walking();
    let pick = ItemStack::new("wanderlands:item:stone_pickaxe", 1).with_wear(7);
    give(&mut party, anna, pick.clone());
    give(&mut party, anna, sand(5));
    frames(&mut party, 3);
    let own = party.visitor.own::<Inventory>();
    assert_eq!(own.get(Slot::Hotbar(0)), Some(&pick));
    assert_eq!(own.get(Slot::Hotbar(1)), Some(&sand(5)));
    if let Some(mut inventory) = party.app.world_mut().get_mut::<Inventory>(anna) {
        inventory.take_all();
    }
    frames(&mut party, 3);
    assert_eq!(party.visitor.own::<Inventory>(), &Inventory::default());
}

// Issue #1236: crafting works for a guest. specification/RECIPES.md, Crafting.
#[test]
fn a_guest_crafts_and_gets_back_what_is_left_in_the_grid() {
    let (mut party, anna) = Party::walking();
    give(&mut party, anna, logs(3));
    frames(&mut party, 3);
    let mut input = PlayerInput::default();
    input.trigger(Action::Inventory, 1);
    *party.visitor.own_mut::<PlayerInput>() = input;
    party.frame();
    party.visitor.own_mut::<PlayerInput>().end_frame();
    party.frame();
    let of_anna = |party: &Party| {
        party
            .app
            .world()
            .get::<OpenScreen>(anna)
            .map(|it| it.screen())
    };
    let own = |slot| ScreenSlot::Own(slot);
    // Quickly: they wait neither for what the host says to the screen nor to the
    // clicks before.
    click(&mut party.visitor, own(Slot::Hotbar(0)), Click::Left);
    click(&mut party.visitor, own(Slot::Craft(0)), Click::Left);
    click(&mut party.visitor, own(Slot::Output), Click::Left);
    frames(&mut party, 5);
    assert_eq!(of_anna(&party), Some(InGameOverlay::Inventory));
    let held = party.visitor.own::<HeldStack>().0.clone();
    assert_eq!(
        held.as_ref().map(|it| it.id.as_str()),
        Some("wanderlands:item:planks")
    );
    let grid = party
        .visitor
        .own::<Inventory>()
        .get(Slot::Craft(0))
        .cloned();
    assert_eq!(grid, Some(logs(2)));

    let mut next = party
        .visitor
        .world_mut()
        .resource_mut::<NextState<InGameOverlay>>();
    next.set(InGameOverlay::None);
    frames(&mut party, 5);
    assert_eq!(of_anna(&party), Some(InGameOverlay::None));
    assert_eq!(party.visitor.own::<HeldStack>().0, None, "dropped");
    let lying = party.visitor.world().resource::<MadeWorld>().items();
    assert_eq!(lying.len(), 1, "only the host drops something");
    let own = party.visitor.own::<Inventory>();
    assert_eq!(Some(own), party.app.world().get::<Inventory>(anna));
    let logs = own.hotbar().iter().flatten().filter(|it| it.id == LOG);
    assert_eq!(logs.map(|it| it.count).sum::<u32>(), 2);
}

// specification/MULTIPLAYER.md, Playing together: several players can use one chest
// at once, and each sees the others' changes.
#[test]
fn two_players_at_one_chest_see_each_others_changes() {
    let (mut party, anna) = Party::walking();
    let places = put_chest(&mut party.app, sand(10));
    let host = party.app.own_entity();
    for player in [host, anna] {
        open(&mut party.app, player, InGameOverlay::Chest, places);
    }
    frames(&mut party, 4);
    assert_eq!(overlay(&party.visitor), InGameOverlay::Chest);
    assert_eq!(in_chest(&party.visitor, 0), Some(sand(10)));

    click(&mut party.app, ScreenSlot::Chest(0), Click::Right);
    frames(&mut party, 3);
    assert_eq!(in_chest(&party.visitor, 0), Some(sand(5)));
    click(&mut party.visitor, ScreenSlot::Chest(0), Click::Most);
    frames(&mut party, 3);
    assert_eq!(in_chest(&party.app, 0), None);
    assert_eq!(
        party.visitor.own::<Inventory>().get(Slot::Hotbar(0)),
        Some(&sand(5))
    );
    assert_eq!(all_sand(&mut party.app), 10);
}

// specification/MULTIPLAYER.md, Playing together: when two players want the same
// item, one gets it, and both see the same result.
#[test]
fn a_click_on_what_another_player_has_just_changed_does_nothing() {
    let (mut party, anna) = Party::walking();
    let places = put_chest(&mut party.app, sand(10));
    let host = party.app.own_entity();
    for player in [host, anna] {
        open(&mut party.app, player, InGameOverlay::Chest, places);
    }
    frames(&mut party, 4);
    // Both click before either sees what the other does; the host's half counts.
    click(&mut party.visitor, ScreenSlot::Chest(0), Click::Left);
    party.visitor.update();
    party.visitor.update();
    click(&mut party.app, ScreenSlot::Chest(0), Click::Right);
    party.app.update();
    frames(&mut party, 3);
    assert_eq!(party.app.own::<HeldStack>().0, Some(sand(5)));
    assert_eq!(party.visitor.own::<HeldStack>().0, None);
    assert_eq!(in_chest(&party.visitor, 0), Some(sand(5)));
    assert_eq!(all_sand(&mut party.app), 10);
}

// specification/RECIPES.md, The furnace; issue #1236.
#[test]
fn a_guest_uses_a_furnace() {
    let (mut party, anna) = Party::walking();
    let place = beside(&party.app);
    set_block(&mut party.app, place, FURNACE_ID);
    give(&mut party, anna, sand(1));
    give(&mut party, anna, ItemStack::new("wanderlands:item:coal", 1));
    open(
        &mut party.app,
        anna,
        InGameOverlay::Furnace,
        ChestPlaces::single(place),
    );
    frames(&mut party, 4);
    for (own, slot) in [(0, FurnaceSlot::Input), (1, FurnaceSlot::Fuel)] {
        click(
            &mut party.visitor,
            ScreenSlot::Own(Slot::Hotbar(own)),
            Click::Left,
        );
        click(&mut party.visitor, ScreenSlot::Furnace(slot), Click::Left);
        frames(&mut party, 3);
    }
    frames(&mut party, 50);
    let furnace = |app: &App| {
        let used = app.world().try_query::<&UsedBlock>();
        let used = used.and_then(|mut it| it.iter(app.world()).next().copied())?;
        app.world()
            .resource::<BlockContents>()
            .furnace(used.0)
            .cloned()
    };
    let shown = furnace(&party.visitor).unwrap_or_default();
    assert_eq!(shown.slots.input, Some(sand(1)));
    assert!(shown.burning() && shown.progress > 10, "{shown:?}");
    // game-mechanics/RECIPES.md: an item takes 200 ticks.
    frames(&mut party, 170);
    let output = furnace(&party.visitor).and_then(|it| it.slots.output);
    assert_eq!(
        output.map(|it| it.id).as_deref(),
        Some("wanderlands:item:glass")
    );
}

// Another player can break a chest while somebody looks into it. Nothing can be put
// into a chest that is gone.
#[test]
fn a_chest_that_is_broken_closes_and_takes_nothing() {
    let (mut party, anna) = Party::walking();
    let places = put_chest(&mut party.app, sand(10));
    open(&mut party.app, anna, InGameOverlay::Chest, places);
    give(&mut party, anna, sand(3));
    frames(&mut party, 4);
    // The click arrives in the frame in which the chest breaks.
    click(
        &mut party.visitor,
        ScreenSlot::Own(Slot::Hotbar(0)),
        Click::Most,
    );
    party.visitor.update();
    set_block(&mut party.app, places.upper, AIR_ID);
    party.app.world_mut().write_message(BlockBroken {
        pos: places.upper,
        id: CHEST_ID.to_owned(),
        drops: vec![],
    });
    frames(&mut party, 5);
    let contents = party.app.world().resource::<BlockContents>();
    assert_eq!(contents.chest(places.upper), None, "nothing is in no chest");
    assert_eq!(overlay(&party.visitor), InGameOverlay::None);
    assert_eq!(all_sand(&mut party.app), 13);
}

// specification/MULTIPLAYER.md, Joining: when the connection breaks, nothing they
// had is lost.
#[test]
fn a_guest_who_leaves_with_a_stack_from_a_chest_on_the_pointer_keeps_it() {
    let (mut party, anna) = Party::walking();
    let places = put_chest(&mut party.app, sand(10));
    open(&mut party.app, anna, InGameOverlay::Chest, places);
    frames(&mut party, 4);
    click(&mut party.visitor, ScreenSlot::Chest(0), Click::Right);
    frames(&mut party, 2);
    party.end_visit();
    frames(&mut party, 1);
    let saved = &party.app.world().resource::<SavedPlayers>().0["anna"];
    let kept = saved.inventory.hotbar().iter().flatten().map(|it| it.count);
    assert_eq!(kept.sum::<u32>(), 5);
    assert_eq!(all_sand(&mut party.app), 5);
}

// PROTOCOL.md, Limits: keys pressed faster than a guest may ask do not get them sent
// away.
#[test]
fn a_guest_who_drops_in_every_frame_stays() {
    let (mut party, anna) = Party::walking();
    give(&mut party, anna, sand(9));
    frames(&mut party, 3);
    let mut input = PlayerInput::default();
    input.trigger(Action::Drop, 1);
    *party.visitor.own_mut::<PlayerInput>() = input;
    party.each_frame_takes(Duration::from_millis(1));
    frames(&mut party, 800);
    party.visitor.own_mut::<PlayerInput>().end_frame();
    party.each_frame_takes(FRAME);
    frames(&mut party, 20);
    assert_eq!(party.visit_state(), Some(State::Playing));
    assert_eq!(all_sand(&mut party.app), 9);
    let lying = party.app.world().resource::<MadeWorld>().items().len();
    assert_eq!(lying, 9);
}

/// What the host answers to the wish `sequence` of `guest`.
pub(super) fn answer(guest: &mut GuestLink, wanted: u32) -> Option<Result<(), DenyCode>> {
    let mut answer = None;
    while let Some(Ok(message)) = guest.receive(State::Playing) {
        match message {
            ServerMessage::Done(done) if done.sequence == wanted => answer = Some(Ok(())),
            ServerMessage::Denied(denied) if denied.sequence == wanted => {
                answer = Some(Err(denied.code));
            }
            _ => {}
        }
    }
    answer
}

// PROTOCOL.md, Playing: the checks of the server. AGENTS.md rule 35.
#[test]
fn a_guest_who_asks_for_what_is_not_theirs_gets_nothing() {
    let (mut party, mut guest, ben) = Party::with_guest_by_hand();
    let places = put_chest(&mut party.app, sand(10));
    give(&mut party, ben, sand(3));
    let at = |slot: u32| SlotPlace::Chest(Within::new(slot).unwrap_or_else(|| unreachable!()));
    let hotbar = SlotPlace::Hotbar(Within::new(0).unwrap_or_else(|| unreachable!()));
    let item = SlotPlace::ItemList(look(1));
    let click = |screen, slot: &SlotPlace, click| {
        ClientMessage::SlotClick(SlotClick {
            sequence: 1,
            screen,
            revision: u32::MAX,
            slot: slot.clone(),
            click,
        })
    };
    let drop = |slot: &SlotPlace| {
        ClientMessage::Drop(Drop {
            sequence: 1,
            slot: slot.clone(),
            all: true,
        })
    };
    let own = ClientMessage::ScreenOpen(ScreenOpen { sequence: 1 });
    let close = ClientMessage::ScreenClose(ScreenClose { sequence: 1 });
    let pointer = SlotPlace::Pointer;
    use DenyCode::{Gone, Mode, NoItem, NotNow};
    use InGameOverlay as Open;
    use protocol::Click::{Left, Most};
    for (case, screen, wish, code) in [
        ("beyond a chest", Open::Chest, click(1, &at(27), Left), Gone),
        (
            "another screen",
            Open::Chest,
            click(9, &at(0), Left),
            NotNow,
        ),
        ("a second screen", Open::Chest, own.clone(), NotNow),
        ("no stack", Open::Chest, drop(&pointer), NoItem),
        ("out of the chest", Open::Chest, drop(&at(0)), NoItem),
        ("no screen", Open::None, click(0, &hotbar, Left), NotNow),
        ("nothing to close", Open::None, close.clone(), NotNow),
        ("no chest", Open::Inventory, click(0, &at(0), Left), Gone),
        (
            "a closed chest",
            Open::Inventory,
            click(0, &hotbar, Most),
            NotNow,
        ),
        ("for nothing", Open::Inventory, click(0, &item, Left), Mode),
        ("no slot", Open::Inventory, click(0, &pointer, Left), Gone),
        ("while dead", Open::Death, own, NotNow),
        ("the death screen", Open::Death, close, NotNow),
    ] {
        let mut entity = party.app.world_mut().entity_mut(ben);
        entity.insert(OpenScreen::default());
        party.frame();
        open(&mut party.app, ben, screen, places);
        frames(&mut party, 2);
        guest.send(&wish);
        party.frame();
        assert_eq!(answer(&mut guest, 1), Some(Err(code)), "{case}");
        let world = party.app.world();
        if screen != Open::Death {
            let inventory = world.get::<Inventory>(ben);
            let has = inventory.and_then(|it| it.get(Slot::Hotbar(0)));
            assert_eq!(has, Some(&sand(3)), "{case}");
        }
        assert_eq!(
            world.get::<HeldStack>(ben),
            Some(&HeldStack(None)),
            "{case}"
        );
        assert_eq!(all_sand(&mut party.app), 13, "{case}");
    }
}

// PROTOCOL.md, Playing: `Screen` says what is open. Actions sent one after another can
// arrive together.
#[test]
fn a_screen_opened_and_closed_at_once_is_closed() {
    let (mut party, guest, ben) = Party::with_guest_by_hand();
    guest.send(&ClientMessage::ScreenOpen(ScreenOpen { sequence: 1 }));
    guest.send(&ClientMessage::ScreenClose(ScreenClose { sequence: 2 }));
    frames(&mut party, 3);
    let open = party.app.world().get::<OpenScreen>(ben);
    assert!(open.is_some_and(OpenScreen::acts), "{open:?}");
}

// As above: a chest that its guest has closed is not told of again, which would open
// it in their game.
#[test]
fn a_click_right_after_closing_a_chest_does_not_open_it_again() {
    let (mut party, mut guest, ben) = Party::with_guest_by_hand();
    let places = put_chest(&mut party.app, sand(10));
    open(&mut party.app, ben, InGameOverlay::Chest, places);
    frames(&mut party, 3);
    let screens = |guest: &mut GuestLink| {
        let mut kinds = vec![];
        while let Some(Ok(message)) = guest.receive(State::Playing) {
            if let ServerMessage::Screen(screen) = message {
                kinds.push(screen.kind);
            }
        }
        kinds
    };
    assert_eq!(screens(&mut guest).last(), Some(&ScreenKind::Chest));
    guest.send(&ClientMessage::ScreenClose(ScreenClose { sequence: 1 }));
    guest.send(&ClientMessage::ScreenOpen(ScreenOpen { sequence: 2 }));
    guest.send(&ClientMessage::SlotClick(SlotClick {
        sequence: 3,
        screen: 0,
        revision: u32::MAX,
        slot: SlotPlace::CraftingOutput,
        click: protocol::Click::Left,
    }));
    frames(&mut party, 3);
    assert_eq!(screens(&mut guest), [ScreenKind::Inventory]);
}

// specification/ITEMS.md, The item list. A guest in creative mode names an item, and
// only one of the list.
#[test]
fn a_guest_in_creative_mode_takes_only_items_of_the_list() {
    let (mut party, mut guest, ben) = Party::with_guest_by_hand();
    party.app.play_in(crate::modes::GameMode::Creative);
    let wish = ScreenOpen { sequence: 1 };
    guest.send(&ClientMessage::ScreenOpen(wish));
    frames(&mut party, 2);
    let mut host = party.app.world_mut().resource_mut::<Host>();
    let kind = |id: &str, host: &mut Host| host.kinds.number(id);
    let sand_kind = kind(SAND, &mut host);
    let bedrock = kind("wanderlands:block:bedrock", &mut host);
    let odd = crate::blocks::state::BlockStates::new().with("odd", "state");
    for (kind, states, code) in [
        (bedrock, default(), Err(DenyCode::Gone)),
        (sand_kind, odd.unwrap_or_default(), Err(DenyCode::Gone)),
        (
            Some(protocol::Kind(u16::MAX)),
            default(),
            Err(DenyCode::Gone),
        ),
        (sand_kind, default(), Ok(())),
    ] {
        let kind = kind.unwrap_or_else(|| unreachable!("it is an id"));
        let states = protocol::States(states);
        guest.send(&ClientMessage::SlotClick(SlotClick {
            sequence: 2,
            screen: 0,
            revision: u32::MAX,
            slot: SlotPlace::ItemList(Look { kind, states }),
            click: protocol::Click::Most,
        }));
        party.frame();
        assert_eq!(answer(&mut guest, 2), Some(code), "{kind:?}");
        let held = party.app.world().get::<HeldStack>(ben).cloned();
        let expected = code.ok().map(|()| sand(STACK_LIMIT));
        assert_eq!(held, Some(HeldStack(expected)), "{kind:?}");
    }
}

// AGENTS.md rules 28 and 35: a bad server must not crash a game.
#[test]
fn impossible_screens_end_the_visit() {
    let screen = |kind, x: Option<i32>, slots: Vec<(SlotPlace, u16)>| {
        let holds = |kind| Stack {
            kind: protocol::Kind(kind),
            count: Within::new(1).unwrap_or_else(|| unreachable!()),
            states: default(),
            wear: u32::MAX,
        };
        let slots = slots.into_iter().map(|(slot, kind)| SlotContent {
            slot,
            holds: Some(holds(kind)),
        });
        ServerMessage::Screen(Screen {
            screen: 1,
            revision: 1,
            kind,
            block: x.and_then(|x| BlockPlace::new(IVec3::new(x, 1, i32::MIN))),
            slots: List::new(slots.collect()).unwrap_or_default(),
            held: None,
            progress: None,
        })
    };
    let slots = |screen| {
        ServerMessage::Slots(Slots {
            screen,
            revision: 0,
            slots: default(),
            held: None,
            progress: None,
        })
    };
    let chest = |at| SlotPlace::Chest(Within::new(at).unwrap_or_else(|| unreachable!()));
    let craft = SlotPlace::Crafting(Within::new(8).unwrap_or_else(|| unreachable!()));
    use ScreenKind::*;
    for (case, says, stays) in [
        (
            "at the edge",
            vec![screen(LargeChest, Some(i32::MAX), vec![(chest(53), 1)])],
            true,
        ),
        (
            "slots it has not",
            vec![screen(
                Inventory,
                None,
                vec![(craft, 1), (chest(1), 1), (SlotPlace::FurnaceFuel, 1)],
            )],
            true,
        ),
        (
            "one chest after another",
            vec![
                screen(Chest, Some(1), vec![(chest(1), 1)]),
                screen(Chest, Some(90), vec![]),
            ],
            true,
        ),
        ("no place", vec![screen(Chest, None, vec![])], false),
        (
            "a place for nothing",
            vec![screen(Nothing, Some(1), vec![])],
            false,
        ),
        (
            "the pointer",
            vec![screen(Inventory, None, vec![(SlotPlace::Pointer, 1)])],
            false,
        ),
        (
            "an unknown item",
            vec![screen(Chest, Some(1), vec![(chest(1), 9)])],
            false,
        ),
        (
            "another screen",
            vec![screen(Chest, Some(1), vec![]), slots(2)],
            false,
        ),
        ("no screen yet", vec![slots(0)], false),
    ] {
        let mut party = Party::start();
        let mut start = vec![content(content_digest()), world_state(vec![])];
        start.extend(super::land::flat_land());
        let host = party.server_says(start);
        frames(&mut party, 20);
        assert_eq!(party.visit_state(), Some(State::Playing), "{case}");
        says.iter().for_each(|message| host.send(message));
        frames(&mut party, 4);
        assert_eq!(party.visit_state().is_some(), stays, "{case}");
        let contents = party.visitor.world().resource::<BlockContents>();
        let first = contents.chest(IVec3::new(1, 1, i32::MIN));
        assert_eq!(first, None, "a chest that was open is not kept: {case}");
    }
}

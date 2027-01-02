//! The player whose own game has the world, alone or with others who can come: the same
//! rules hold for them as for a guest, and nothing they do waits.

use super::deeds::{block, look_at, start};
use super::slots::{click, frames, give, open, put_chest, sand};
use super::*;
use crate::app_state::InGameOverlay;
use crate::blocks::contents::BlockContents;
use crate::combat::damage::Health;
use crate::controls::Action;
use crate::creatures::creature;
use crate::creatures::kinds::COW;
use crate::inventory::Slot;
use crate::inventory::clicks::{Click, ScreenSlot};
use crate::modes::GameMode;
use crate::player::input::PlayerInput;
use crate::player::testing::OwnPlayer;

const SAND_BLOCK: &str = "wanderlands:block:sand";

/// The game of somebody who plays alone, and that of one whose world others can come to.
/// No time passes in their frames, so there are no ticks.
fn worlds() -> [App; 2] {
    [false, true].map(|open| {
        let mut party = Party::start_with(RulesPlugins::<ChunkStore>::default());
        if !open {
            party.app.world_mut().remove_resource::<Host>();
        }
        party.app.update();
        party.each_frame_takes(Duration::ZERO);
        party.app
    })
}

/// The own player does `action` in one frame.
fn press(app: &mut App, action: Action) {
    let mut input = PlayerInput::default();
    input.hold(action);
    input.trigger(action, 1);
    *app.own_mut::<PlayerInput>() = input;
    app.update();
}

// Issue #1382: what the player does shows as quickly as when nobody could come.
#[test]
fn a_block_the_own_player_places_is_there_in_the_same_frame() {
    for mut app in worlds() {
        app.own_mut::<Inventory>().add(&sand(3));
        let ground = start(&app) + IVec3::new(0, -1, -3);
        look_at(&mut app, ground.as_vec3() + Vec3::new(0.5, 1.0, 0.5));
        press(&mut app, Action::Use);
        let placed = block(&app, ground + IVec3::Y);
        assert_eq!(placed.as_deref(), Some(SAND_BLOCK));
        assert_eq!(app.own::<Inventory>().item_in_hand(), Some(&sand(2)));
    }
}

// Issue #1382.
#[test]
fn a_creature_the_own_player_hits_is_hurt_in_the_same_frame() {
    for mut app in worlds() {
        let before = app.own::<Body>().feet + Vec3::NEG_Z * 2.0;
        let cow = app.world_mut().spawn(creature(&COW, false, before, 1.0));
        let cow = cow.id();
        look_at(&mut app, before + Vec3::Y * 0.7);
        press(&mut app, Action::Break);
        let health = app.world().get::<Health>(cow).map(|health| health.points);
        assert_eq!(health, Some(COW.health - 1.0), "a bare hand takes 1 point");
    }
}

// Issue #1382.
#[test]
fn what_the_own_player_takes_and_drops_moves_in_the_same_frame() {
    for mut app in worlds() {
        let player = app.own_entity();
        let places = put_chest(&mut app, sand(5));
        open(&mut app, player, InGameOverlay::Chest, places);
        app.update();
        click(&mut app, ScreenSlot::Chest(0), Click::Left);
        app.update();
        assert_eq!(app.own::<HeldStack>().0, Some(sand(5)));

        app.own_mut::<Inventory>().add(&sand(3));
        press(&mut app, Action::Drop);
        assert_eq!(app.own::<Inventory>().item_in_hand(), Some(&sand(2)));
        let lying = app.world().resource::<MadeWorld>().items();
        let lying: Vec<_> = lying.iter().map(|item| &item.stack).collect();
        assert_eq!(lying, [&sand(1)]);
    }
}

// Issue #1382: what goes on in ticks begins with the first one after the press.
#[test]
fn the_own_player_digs_and_walks_in_the_first_tick() {
    for mut app in worlds() {
        app.play_in(GameMode::Creative);
        let ground = start(&app) + IVec3::new(0, -1, -3);
        look_at(&mut app, ground.as_vec3() + Vec3::new(0.5, 1.0, 0.5));
        app.update();
        let before = app.own::<Body>().feet;
        app.insert_resource(TimeUpdateStrategy::ManualDuration(FRAME));
        let mut input = PlayerInput::default();
        for action in [Action::Break, Action::Forward] {
            input.hold(action);
            input.trigger(action, 1);
        }
        *app.own_mut::<PlayerInput>() = input;
        app.update();
        assert_eq!(block(&app, ground), None);
        assert!(app.own::<Body>().feet.z < before.z, "they walk ahead");
    }
}

/// Who does something in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Who {
    /// The only player of a world nobody can come to.
    Alone,
    /// The player whose game lets others in.
    Host,
    Guest,
}

/// What came of the same deeds: the block they placed, what was there once they broke it,
/// what they carry, and what is left in the chest.
type Outcome = (Option<String>, Option<String>, Inventory, Option<ItemStack>);

/// `who` places sand and breaks it, and takes sand from a chest.
fn deeds_of(who: Who) -> Outcome {
    let (mut party, anna) = Party::walking();
    let player = match who {
        Who::Guest => anna,
        Who::Alone | Who::Host => party.app.own_entity(),
    };
    if who == Who::Alone {
        party.app.world_mut().remove_resource::<Host>();
    }
    give(&mut party, player, sand(3));
    let places = put_chest(&mut party.app, sand(5));
    frames(&mut party, 3);
    let game = |party: &mut Party, act: &dyn Fn(&mut App)| {
        act(match who {
            Who::Guest => &mut party.visitor,
            Who::Alone | Who::Host => &mut party.app,
        });
    };
    // Holds `action` for some frames, pressing it in the first, and lets go.
    let hold = |party: &mut Party, action, count| {
        for frame in 0..count {
            let mut input = PlayerInput::default();
            input.hold(action);
            input.trigger(action, i32::from(frame == 0));
            game(party, &|app| *app.own_mut::<PlayerInput>() = input.clone());
            party.frame();
        }
        game(party, &|app| *app.own_mut::<PlayerInput>() = default());
        frames(party, 4);
    };

    let ground = start(&party.app) + IVec3::new(0, -1, -3);
    let top = ground.as_vec3() + Vec3::new(0.5, 1.0, 0.5);
    game(&mut party, &|app| look_at(app, top));
    hold(&mut party, Action::Use, 1);
    let placed = block(&party.app, ground + IVec3::Y);

    game(&mut party, &|app| look_at(app, top + Vec3::Y * 0.5));
    frames(&mut party, 1);
    hold(&mut party, Action::Break, 40);
    let broken = block(&party.app, ground + IVec3::Y);

    let chest = places.upper.as_vec3() + Vec3::splat(0.5);
    game(&mut party, &|app| look_at(app, chest));
    hold(&mut party, Action::Use, 1);
    game(&mut party, &|app| {
        click(app, ScreenSlot::Chest(0), Click::Right)
    });
    frames(&mut party, 4);
    let into = ScreenSlot::Own(Slot::Grid(4));
    game(&mut party, &|app| click(app, into.clone(), Click::Left));
    frames(&mut party, 4);

    let world = party.app.world();
    let carries = world.get::<Inventory>(player).cloned().unwrap_or_default();
    let left = world.resource::<BlockContents>().chest_slot(places, 0);
    (placed, broken, carries, left.cloned())
}

// Issue #1382; specification/MULTIPLAYER.md, Ways to play: the same rules hold alone, for
// the host and for a guest.
#[test]
fn the_same_deeds_come_to_the_same_alone_as_host_and_as_guest() {
    for who in [Who::Alone, Who::Host, Who::Guest] {
        let (placed, broken, carries, left) = deeds_of(who);
        assert_eq!(placed.as_deref(), Some(SAND_BLOCK), "{who:?}");
        assert_eq!(broken, None, "{who:?}");
        assert_eq!(carries.item_in_hand(), Some(&sand(2)), "{who:?}");
        // Half of 5, rounded up, as specification/ITEMS.md, The inventory screen says.
        assert_eq!(carries.get(Slot::Grid(4)), Some(&sand(3)), "{who:?}");
        assert_eq!(left, Some(sand(2)), "{who:?}");
    }
}

// specification/MULTIPLAYER.md, Ways to play: nobody else can join or see the world.
#[test]
fn a_world_played_alone_is_not_open_to_the_network() {
    let [mut app, _] = worlds();
    for _ in 0..3 {
        app.update();
    }
    let host = app.world().get_resource::<Host>();
    assert_eq!(host.and_then(Host::address), None);
}

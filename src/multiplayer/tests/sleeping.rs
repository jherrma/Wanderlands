//! The night passes when all living players sleep.

use super::deeds::{look_at, start};
use super::slots::{frames, overlay};
use super::*;
use crate::app_state::InGameOverlay;
use crate::blocks::kinds::bed::{BED, Bed, Half};
use crate::blocks::kinds::stairs::Facing;
use crate::combat::damage::{Damage, Health, Source, Target};
use crate::controls::Action;
use crate::creatures::creature;
use crate::creatures::draws::CreatureDraws;
use crate::creatures::kinds::GLOOMER;
use crate::difficulty::Difficulty;
use crate::modes::GameMode;
use crate::player::input::PlayerInput;
use crate::player::sleeping::Sleeping;
use crate::player::testing::OwnPlayer;

/// game-mechanics/MISC.md, Sleeping: 10 seconds.
const SLEEP: usize = 200;

/// Puts a bed near the start of the world, in which it is `time` of the day, and gives
/// one of its squares.
fn put_bed(app: &mut App, time: u32) -> IVec3 {
    let at = start(app) + IVec3::new(2, 0, 0);
    let world = app.world_mut();
    world.remove_resource::<CreatureDraws>();
    let now = world.resource::<PlayTime>().time_of_day();
    world.resource_mut::<PlayTime>().start += 24_000 + time - now;
    let mut land = world.resource_mut::<MadeWorld>();
    let facing = Facing::North;
    for (half, at) in [(Half::Near, at), (Half::Far, at + facing.normal())] {
        let states = Bed { facing, half }.states();
        assert_eq!(land.set_block_with_states(at, BED.id, &states), Ok(()));
    }
    at
}

/// The player at the computer of `app` clicks on the bed at `bed`; the click counts in
/// the next frame.
fn use_bed(app: &mut App, bed: IVec3) {
    // The bed is half a block high (game-mechanics/BLOCKS.md, Blocks: shapes).
    look_at(app, bed.as_vec3() + Vec3::new(0.3, 0.45, 0.5));
    let mut input = PlayerInput::default();
    input.trigger(Action::Use, 1);
    *app.own_mut::<PlayerInput>() = input;
}

fn click_bed(party: &mut Party, by_guest: bool, bed: IVec3) {
    use_bed(party.game(by_guest), bed);
    party.frame();
    *party.game(by_guest).own_mut::<PlayerInput>() = PlayerInput::default();
    frames(party, 4);
}

impl Party {
    fn game(&mut self, of_guest: bool) -> &mut App {
        if of_guest {
            &mut self.visitor
        } else {
            &mut self.app
        }
    }
}

fn sleeps(app: &App) -> bool {
    let sleeping = app.own_if_any::<Sleeping>().is_some();
    assert_eq!(sleeping, overlay(app) == InGameOverlay::Sleep);
    sleeping
}

fn time(app: &App) -> PlayTime {
    *app.world().resource::<PlayTime>()
}

/// A world with nobody but its host, in which it is `at` in the day, and a bed.
fn alone(at: u32) -> (Party, IVec3) {
    let mut party = Party::start_with(RulesPlugins::<ChunkStore>::default());
    party.app.insert_resource(Difficulty::Easy);
    let bed = put_bed(&mut party.app, at);
    frames(&mut party, 2);
    (party, bed)
}

// specification/PLAYER.md, Sleeping. Issue #190.
#[test]
fn a_player_alone_sleeps_through_the_night_and_nothing_hurts_them() {
    for mode in [GameMode::Survival, GameMode::Creative] {
        let (mut party, bed) = alone(15_000);
        party.app.play_in(mode);
        click_bed(&mut party, false, bed);
        assert!(sleeps(&party.app), "{mode:?}");
        let before = time(&party.app);
        let mut dark: Vec<f32> = Vec::new();
        for _ in 0..SLEEP - 10 {
            let hit = Damage {
                source: Source::Hit,
                amount: 5.0,
            };
            let target = Target::Player(GameMode::Survival);
            assert!(!party.app.own_mut::<Health>().take(target, hit));
            party.frame();
            dark.push(party.app.own::<Sleeping>().darkness());
        }
        let blackest = dark.iter().copied().fold(0.0, f32::max);
        assert!(blackest > 0.99, "{blackest}");
        assert!(dark[0] < 0.1 && dark[dark.len() - 1] < 0.1, "{dark:?}");
        // A player who quits now has not slept yet.
        let now = time(&party.app);
        assert_eq!(now.awake(), before.awake() + (SLEEP - 10) as u32);
        assert!(now.time_of_day() > 23_800, "{now:?}");

        let mut woke = None;
        for _ in 0..20 {
            party.frame();
            // The screen closes in the frame after.
            if woke.is_none() && party.app.own_if_any::<Sleeping>().is_none() {
                woke = Some(time(&party.app).time_of_day());
            }
        }
        assert!(!sleeps(&party.app));
        // game-mechanics/MISC.md, Sleeping: at the first tick of the next day.
        assert_eq!(woke, Some(0));
        let after = time(&party.app);
        assert_eq!(after.awake(), after.time_of_day());
        let ticks = after.now() - before.now();
        assert_eq!(
            ticks,
            SLEEP as u64 + 10,
            "only the time of day has moved on"
        );
    }
}

// specification/PLAYER.md, Sleeping; game-mechanics/MISC.md, Sleeping: from tick 12,000
// to 23,000, and not with a hostile creature within 3 blocks of the bed.
#[test]
fn nobody_sleeps_by_day_or_beside_a_hostile_creature() {
    for (at, sleeps_then) in [
        (6_000, false),
        (11_900, false),
        (12_000, true),
        (22_900, true),
        (23_000, false),
    ] {
        let (mut party, bed) = alone(at);
        click_bed(&mut party, false, bed);
        assert_eq!(sleeps(&party.app), sleeps_then, "at {at}");
    }
    for (apart, sleeps_then) in [(2.5, false), (4.0, true)] {
        let (mut party, bed) = alone(15_000);
        // It is only near: it hunts nobody in creative mode.
        party.app.play_in(GameMode::Creative);
        let feet = bed.as_vec3() + Vec3::new(1.3 + apart, 0.0, 0.5);
        let gloomer = creature(&GLOOMER, false, feet, 0.0);
        party.app.world_mut().spawn(gloomer);
        click_bed(&mut party, false, bed);
        assert_eq!(sleeps(&party.app), sleeps_then, "{apart} blocks away");
    }
}

// Issue #1237: the night passes when all living players sleep.
#[test]
fn the_night_passes_once_every_living_player_is_in_a_bed() {
    let (mut party, _) = Party::walking();
    let bed = put_bed(&mut party.app, 15_000);
    frames(&mut party, 4);
    click_bed(&mut party, true, bed);
    frames(&mut party, 30);
    assert!(!sleeps(&party.app) && !sleeps(&party.visitor), "one waits");

    click_bed(&mut party, false, bed);
    assert!(sleeps(&party.app) && sleeps(&party.visitor));
    frames(&mut party, SLEEP / 2);
    let dark = party.visitor.own::<Sleeping>().darkness();
    assert!(dark > 0.9, "{dark}");
    frames(&mut party, SLEEP / 2 + 5);
    assert!(!sleeps(&party.app) && !sleeps(&party.visitor));
    for app in [&party.app, &party.visitor] {
        let now = time(app).time_of_day();
        assert!(now < 40, "{now}");
    }
}

#[test]
fn who_is_dead_or_has_walked_away_from_their_bed_does_not_count() {
    let (mut party, anna) = Party::walking();
    let bed = put_bed(&mut party.app, 15_000);
    frames(&mut party, 4);
    click_bed(&mut party, true, bed);
    if let Some(mut body) = party.app.world_mut().get_mut::<Body>(anna) {
        body.feet.z += 2.0;
    }
    click_bed(&mut party, false, bed);
    assert!(!sleeps(&party.app), "the guest has walked away");

    let mut entity = party.app.world_mut().entity_mut(anna);
    entity.insert(Health::of(0.0));
    frames(&mut party, 4);
    assert!(sleeps(&party.app), "the guest is dead");
    assert!(!sleeps(&party.visitor));
}

// specification/PLAYER.md, Sleeping: nothing stops the player before the fade is over.
#[test]
fn a_screen_that_closes_as_a_player_falls_asleep_does_not_wake_them() {
    let (mut party, _) = Party::walking();
    let bed = put_bed(&mut party.app, 15_000);
    frames(&mut party, 4);
    click_bed(&mut party, true, bed);
    click_bed(&mut party, false, bed);
    for by_guest in [false, true] {
        let app = party.game(by_guest);
        assert!(sleeps(app));
        app.insert_resource(NextState::Pending(InGameOverlay::None));
        frames(&mut party, 4);
        assert!(sleeps(party.game(by_guest)), "a guest: {by_guest}");
    }
}

// specification/PLAYER.md, Sleeping: the fade is all there is.
#[test]
fn a_player_who_sleeps_drops_nothing() {
    use super::slots::{give, sand};
    use crate::inventory::Inventory;
    use crate::protocol::{Drop, HotbarSlot, SlotPlace, Within};

    let (mut party, anna) = Party::walking();
    let bed = put_bed(&mut party.app, 15_000);
    let host = party.app.own_entity();
    for player in [host, anna] {
        give(&mut party, player, sand(3));
    }
    frames(&mut party, 4);
    click_bed(&mut party, true, bed);
    click_bed(&mut party, false, bed);
    assert!(sleeps(&party.app) && sleeps(&party.visitor));

    let slot: Option<HotbarSlot> = Within::new(0);
    let slot = SlotPlace::Hotbar(slot.unwrap_or_else(|| unreachable!()));
    let (sequence, all) = (1_000, true);
    let wish = ClientMessage::Drop(Drop {
        sequence,
        slot,
        all,
    });
    super::super::deeds::answer(party.app.world_mut(), anna, wish);
    let inventory = party.app.world().get::<Inventory>(anna);
    let has = inventory.map(|inventory| inventory.hotbar()[0].clone());
    assert_eq!(has, Some(Some(sand(3))));
}

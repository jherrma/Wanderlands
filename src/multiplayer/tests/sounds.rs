//! Everyone hears what happens near them, once.

use super::deeds::{look_at, start};
use super::living::kill;
use super::moving::with;
use super::slots::{frames, give, sand, set_block};
use super::*;
use crate::blocks::material::Material;
use crate::combat::damage::Health;
use crate::controls::Action;
use crate::creatures::body::CreatureBody;
use crate::creatures::events::{CreatureDid, CreatureEvent};
use crate::creatures::kinds::{COW, ROBIN};
use crate::multiplayer::others::STILL;
use crate::player::death::ReturnTo;
use crate::player::events::{PlayerDid, PlayerEvent};
use crate::player::input::PlayerInput;
use crate::player::testing::OwnPlayer;
use crate::protocol::{Appear, EntityLook, Point};
use crate::sound::play::{BlockEvent, BlockSound, Sound, ToldSound, UseSound, UseSoundAt};
use crate::sound::{BlockSoundsPlugin, CreatureSoundsPlugin};

const GLASS: &str = "wanderlands:block:glass";

/// A world with a guest in which both games make sounds.
fn party() -> (Party, Entity) {
    let (mut party, anna) = Party::walking();
    make_heard(&mut party);
    (party, anna)
}

pub(super) fn make_heard(party: &mut Party) {
    for app in [&mut party.app, &mut party.visitor] {
        app.add_plugins((
            BlockSoundsPlugin::<MadeWorld>::default(),
            CreatureSoundsPlugin::<MadeWorld>::default(),
        ));
    }
}

/// The messages since the last look.
fn all<M: Message>(world: &mut World) -> Vec<M> {
    world.resource_mut::<Messages<M>>().drain().collect()
}

/// Every sound of the world the visitor's game would play since the last look, those of
/// feet left out, and what the player at it hears as their own.
fn heard(party: &mut Party) -> (Vec<Sound>, Vec<PlayerEvent>) {
    let own = party.visitor.own_entity();
    let world = party.visitor.world_mut();
    let sounds = all::<ToldSound>(world);
    let mut told: Vec<Sound> = sounds.iter().map(|it| it.sound).collect();
    let feet = [BlockEvent::Step, BlockEvent::Land];
    let blocks = all::<BlockSound>(world).into_iter();
    told.extend(
        blocks
            .filter(|it| !feet.contains(&it.event))
            .map(|it| Sound::Block(it.material, it.event)),
    );
    let uses = all::<UseSoundAt>(world).into_iter();
    told.extend(uses.map(|it| Sound::Use(it.sound)));
    let did = all::<PlayerDid>(world).into_iter();
    let own = did.filter(|did| did.player == own).map(|did| did.event);
    (told, own.collect())
}

/// [`heard`] in all of `count` frames.
fn listen(party: &mut Party, count: usize) -> (Vec<Sound>, Vec<PlayerEvent>) {
    let (mut told, mut own) = heard(party);
    for _ in 0..count {
        party.frame();
        let (more, more_own) = heard(party);
        told.extend(more);
        own.extend(more_own);
    }
    (told, own)
}

fn tell<M: Message>(party: &mut Party, message: M) {
    party.app.world_mut().write_message(message);
}

// Issue #1237: sounds are the same for all players. specification/SOUND.md, Which
// events make a sound.
#[test]
fn a_guest_hears_what_happens_near_them_and_nothing_far_away() {
    let (mut party, anna) = party();
    frames(&mut party, 3);
    let host = party.app.own_entity();
    let near = party.app.own::<Body>().feet + Vec3::X * 3.0;
    listen(&mut party, 3);
    for at in [near, near + Vec3::X * 30.0] {
        for event in [BlockEvent::Break, BlockEvent::Step] {
            let (material, by) = (Material::Glass, None);
            tell(
                &mut party,
                BlockSound {
                    material,
                    event,
                    by,
                    at,
                },
            );
        }
        let (kind, event) = (COW.id, CreatureEvent::Call);
        tell(&mut party, CreatureDid { kind, event, at });
    }
    // game-mechanics/SOUND.md, Reach and timing: the call of a bird carries 48 blocks.
    for away in [30.0, 60.0] {
        let (kind, event, at) = (ROBIN.id, CreatureEvent::Call, near + Vec3::X * away);
        tell(&mut party, CreatureDid { kind, event, at });
    }
    for (player, sound) in [(host, UseSound::ChestOpens), (anna, UseSound::ChestCloses)] {
        // The guest's own game makes that of the chest its player uses.
        let (by, at) = (Some(player), near);
        tell(&mut party, UseSoundAt { sound, by, at });
        for event in PlayerEvent::ALL {
            tell(&mut party, PlayerDid { player, event });
        }
    }
    let (mut told, own) = listen(&mut party, 4);
    let mut expected = vec![
        Sound::Block(Material::Glass, BlockEvent::Break),
        Sound::Creature(COW.id, CreatureEvent::Call),
        Sound::Creature(ROBIN.id, CreatureEvent::Call),
        Sound::Use(UseSound::ChestOpens),
        Sound::Player(PlayerEvent::Bite),
        Sound::Player(PlayerEvent::ToolBreaks),
    ];
    for sounds in [&mut told, &mut expected] {
        sounds.sort_by_key(|sound| sound.group());
    }
    assert_eq!(told, expected, "each once");
    let expected = [
        PlayerEvent::Bite,
        PlayerEvent::ToolBreaks,
        PlayerEvent::Pickup,
    ];
    assert_eq!(own, expected);
}

// specification/SOUND.md, Blocks: digging taps, breaking and placing are each heard once.
#[test]
fn a_guest_hears_themselves_and_the_host_dig_break_and_place() {
    let (mut party, anna) = party();
    give(&mut party, anna, sand(3));
    let block = start(&party.app) + IVec3::new(0, 0, -2);
    let at = block.as_vec3() + Vec3::splat(0.5);
    let count = |sounds: &[Sound], event| {
        let of = |sound: &&Sound| matches!(sound, Sound::Block(_, its) if *its == event);
        sounds.iter().filter(of).count()
    };
    set_block(&mut party.app, block, GLASS);
    frames(&mut party, 3);
    heard(&mut party);
    look_at(&mut party.visitor, at);
    let mut told = Vec::new();
    let mut input = PlayerInput::default();
    input.hold(Action::Break);
    *party.visitor.own_mut::<PlayerInput>() = input.clone();
    told.extend(listen(&mut party, 14).0);
    *party.visitor.own_mut::<PlayerInput>() = default();
    told.extend(listen(&mut party, 4).0);
    assert_eq!(count(&told, BlockEvent::Break), 1, "{told:?}");
    // game-mechanics/SOUND.md: every 4 ticks; glass takes 9 ticks by hand.
    let own_taps = count(&told, BlockEvent::Dig);
    assert!((2..=4).contains(&own_taps), "{told:?}");

    let ground = block + IVec3::new(0, -1, -2);
    look_at(
        &mut party.visitor,
        ground.as_vec3() + Vec3::new(0.5, 1.0, 0.5),
    );
    let mut press = PlayerInput::default();
    press.trigger(Action::Use, 1);
    *party.visitor.own_mut::<PlayerInput>() = press;
    let (mut told, _) = listen(&mut party, 1);
    *party.visitor.own_mut::<PlayerInput>() = default();
    told.extend(listen(&mut party, 4).0);
    assert_eq!(count(&told, BlockEvent::Place), 1, "{told:?}");

    set_block(&mut party.app, block, STONE_ID);
    look_at(&mut party.app, at);
    *party.app.own_mut::<PlayerInput>() = input;
    let (told, _) = listen(&mut party, 20);
    assert!((4..=6).contains(&count(&told, BlockEvent::Dig)), "{told:?}");
}

// specification/SOUND.md, Steps: the creatures' steps.
#[test]
fn a_guest_hears_a_creature_walk() {
    let (mut party, cow) = with(&COW, Vec3::new(3.0, 0.0, 3.0));
    make_heard(&mut party);
    frames(&mut party, 3);
    let steps = |app: &mut App| {
        let sounds = all::<BlockSound>(app.world_mut()).into_iter();
        sounds.filter(|it| it.event == BlockEvent::Step).count()
    };
    let mut heard = 0;
    for _ in 0..60 {
        if let Some(mut body) = party.app.world_mut().get_mut::<CreatureBody>(cow) {
            body.feet.x += 0.1;
        }
        party.frame();
        heard += steps(&mut party.visitor);
    }
    // game-mechanics/SOUND.md, Reach and timing: one for each 1.6 blocks.
    assert!((3..=4).contains(&heard), "{heard}");
}

// specification/SOUND.md, Creatures: a sound when it is hurt.
#[test]
fn a_guest_hears_a_creature_that_is_hurt() {
    let (mut party, cow) = with(&COW, Vec3::new(3.0, 0.0, 3.0));
    make_heard(&mut party);
    heard(&mut party);
    let mut entity = party.app.world_mut().entity_mut(cow);
    entity.insert(Health::of(2.0));
    let (told, _) = listen(&mut party, 4);
    assert_eq!(told, [Sound::Creature(COW.id, CreatureEvent::Hurt)]);
}

// specification/SOUND.md, Which events make a sound, Water: who returns after death has
// not come out of the water.
#[test]
fn a_guest_who_dies_in_water_does_not_hear_themselves_leave_it() {
    let (mut party, anna) = party();
    let in_water = start(&party.app).as_vec3() + Vec3::new(0.5, -4.0, -12.5);
    let mut entity = party.app.world_mut().entity_mut(anna);
    entity.insert(Body::at(in_water, 0.0));
    let (_, own) = listen(&mut party, 10);
    assert_eq!(own, [PlayerEvent::EyesUnder], "they are in the water");
    kill(&mut party, anna);
    frames(&mut party, 5);
    party.visitor.ask_to_return(ReturnTo::AtSpawnPoint);
    let (_, own) = listen(&mut party, 40);
    let health = party.visitor.own::<Health>();
    assert!(!health.is_gone(), "they are back");
    assert_eq!(own, []);
}

// PROTOCOL.md, Playing: one the client does not have is silent. AGENTS.md rules 28 and 35.
#[test]
fn a_guest_does_not_listen_to_nonsense_or_to_too_much() {
    let mut party = Party::start();
    let mut first = vec![
        super::land::content(crate::multiplayer::land::content_digest()),
        super::land::world_state(vec![]),
    ];
    first.extend(super::land::flat_land());
    let host = party.server_says(first);
    frames(&mut party, 20);
    make_heard(&mut party);
    let far = Point::new(Vec3::splat(-2_147_483_648.0));
    let say = |name: &str, place| {
        let name = text(name);
        host.send(&ServerMessage::Sound(crate::protocol::Sound {
            name,
            place,
        }));
    };
    let glass = Sound::Block(Material::Glass, BlockEvent::Break).group();
    say("", far);
    say("wanderlands:sound/block/glass", far);
    say(&glass, None);
    let (told, own) = listen(&mut party, 3);
    assert_eq!((told, own), (vec![], vec![]));

    // Nor to the steps of somebody at the end of all numbers.
    let (Some(position), Some(turn)) = (far, Turn::new(0.0, 0.0)) else {
        unreachable!("both are in range");
    };
    host.send(&ServerMessage::Appear(Appear {
        entity: EntityId(1),
        look: EntityLook::Player {
            username: text("Ben"),
            holds: None,
        },
        bearing: STILL,
        position,
        turn,
    }));
    listen(&mut party, 3);

    (0..60).for_each(|_| say(&glass, far));
    let (told, _) = listen(&mut party, 1);
    assert_eq!(told.len(), 16);
    assert_eq!(party.visit_state(), Some(State::Playing));
}

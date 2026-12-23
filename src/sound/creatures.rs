//! When creatures are heard (`specification/SOUND.md`, Steps and Creatures;
//! `game-mechanics/SOUND.md`): the sound of its own that each kind makes now
//! and then, the murkling's chitter as it hunts, and the steps and landings of
//! creatures on the blocks they walk on. The sounds of being hurt and of dying are written by
//! [`crate::creatures::health`], those of striking by
//! [`crate::creatures::strikes`], and the cackler's laugh by
//! [`crate::creatures::cackling`].

use std::marker::PhantomData;

use bevy::prelude::*;

use super::blocks::{Footing, material_under};
use super::play::BlockSound;
use crate::app_state::playing;
use crate::creatures::birds::Bird;
use crate::creatures::body::CreatureBody;
use crate::creatures::draws::CreatureDraws;
use crate::creatures::ground::CreatureWorld;
use crate::creatures::health::Living;
use crate::creatures::hunting::Hunt;
use crate::creatures::kinds::{ARCHER, CACKLER, KINDS, MURKLING, kind};
use crate::creatures::{Asleep, Creature, move_bodies};
use crate::tick::TICKS_PER_SECOND;

/// How often a creature makes its sound now and then, on average, in seconds
/// (`game-mechanics/SOUND.md`, Reach and timing); a sitting day bird calls as
/// often, with a chance of 1 in 8 in each second (`game-mechanics/BIRDS.md`,
/// Calls).
const CALL_EVERY: f64 = 8.0;
/// The same of a sitting owl: a chance of 1 in 16 in each second.
const OWL_CALLS_EVERY: f64 = 16.0;
/// How often a murkling that hunts chitters, on average, in seconds
/// (`game-mechanics/SOUND.md`, Reach and timing).
const CHITTER_EVERY: f64 = 1.5;

/// What a creature does that makes a sound of its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CreatureEvent {
    /// The sound it makes now and then.
    Call,
    /// It is hurt.
    Hurt,
    /// It dies.
    Death,
    /// It strikes up close; only of the kinds that do.
    Strike,
    /// The cackler laughs before its blast.
    Laugh,
    /// The archer shoots an arrow.
    Shoot,
    /// The murkling chitters while it hunts.
    Chitter,
}

impl CreatureEvent {
    /// Every event that makes a creature sound.
    pub const ALL: [CreatureEvent; 7] = [
        CreatureEvent::Call,
        CreatureEvent::Hurt,
        CreatureEvent::Death,
        CreatureEvent::Strike,
        CreatureEvent::Laugh,
        CreatureEvent::Shoot,
        CreatureEvent::Chitter,
    ];

    /// How many variants each kind has of it (`game-mechanics/SOUND.md`,
    /// Loudness and length).
    pub fn variants(self) -> u32 {
        match self {
            CreatureEvent::Call | CreatureEvent::Chitter => 3,
            CreatureEvent::Death => 1,
            _ => 2,
        }
    }

    /// Its loudness in dB below the loudest sound of play, of the kind with the
    /// full id `kind` (`game-mechanics/SOUND.md`, Loudness and length;
    /// `game-mechanics/BIRDS.md`, Calls).
    pub fn loudness(self, kind: &str) -> f32 {
        match self {
            CreatureEvent::Call if is_owl(kind) => -10.0,
            CreatureEvent::Call if is_bird(kind) => -12.0,
            CreatureEvent::Call | CreatureEvent::Chitter => -8.0,
            CreatureEvent::Strike | CreatureEvent::Shoot => -6.0,
            CreatureEvent::Hurt | CreatureEvent::Death | CreatureEvent::Laugh => -4.0,
        }
    }

    /// The logical name of the variant `variant` of the kind with the full id
    /// `kind`.
    pub fn name(self, kind: &str, variant: u32) -> String {
        let event = match self {
            CreatureEvent::Call => "call",
            CreatureEvent::Hurt => "hurt",
            CreatureEvent::Death => "death",
            CreatureEvent::Strike => "strike",
            CreatureEvent::Laugh => "laugh",
            CreatureEvent::Shoot => "shoot",
            CreatureEvent::Chitter => "chitter",
        };
        let kind = kind.rsplit(':').next().unwrap_or(kind);
        format!("wanderlands:sound/creature/{kind}_{event}_{variant}")
    }
}

/// Whether the kind with the full id `id` is a bird of the trees.
fn is_bird(id: &str) -> bool {
    kind(id).is_some_and(|kind| kind.flies.is_some())
}

/// Whether the kind with the full id `id` is a bird of the night.
fn is_owl(id: &str) -> bool {
    let flier = kind(id).and_then(|kind| kind.flies);
    flier.is_some_and(|flier| flier.by_night)
}

/// A creature's sound to play where the creature is.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct CreatureSound {
    /// The full id of its kind.
    pub kind: &'static str,
    pub event: CreatureEvent,
    /// Where it is, in blocks.
    pub at: Vec3,
}

impl CreatureSound {
    /// Every sound of every kind.
    pub fn all() -> impl Iterator<Item = (&'static str, CreatureEvent)> {
        KINDS.iter().flat_map(|kind| {
            let makes = |event: &CreatureEvent| match event {
                CreatureEvent::Strike => kind.strikes.is_some(),
                CreatureEvent::Laugh => kind.id == CACKLER.id,
                CreatureEvent::Shoot => kind.id == ARCHER.id,
                CreatureEvent::Chitter => kind.id == MURKLING.id,
                _ => true,
            };
            let events = CreatureEvent::ALL.into_iter().filter(makes);
            events.map(|event| (kind.id, event)).collect::<Vec<_>>()
        })
    }
}

/// The creatures of the world `W` are heard. The world area adds it for the
/// world it shows.
pub struct CreatureSoundsPlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for CreatureSoundsPlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: CreatureWorld> Plugin for CreatureSoundsPlugin<W> {
    fn build(&self, app: &mut App) {
        app.add_message::<BlockSound>()
            .add_message::<CreatureSound>()
            .add_systems(
                FixedUpdate,
                (give_footing, steps_and_landings::<W>, calls, chitters)
                    .chain()
                    .after(move_bodies::<W>)
                    .run_if(playing)
                    .run_if(resource_exists::<W>),
            );
    }
}

/// Every creature that is awake and not dying makes its sound at random, on average once
/// every [`CALL_EVERY`] seconds; a bird only as it sits, and an owl more seldom.
fn calls(
    draws: Option<ResMut<CreatureDraws>>,
    creatures: Query<(&Creature, &CreatureBody, Option<&Bird>), Living>,
    mut sounds: MessageWriter<CreatureSound>,
) {
    let Some(mut draws) = draws else { return };
    for (creature, body, bird) in &creatures {
        // A bird is no bird yet in the tick in which it comes.
        let silent = match bird {
            Some(bird) => !bird.sits(),
            None => is_bird(creature.kind),
        };
        if silent {
            continue;
        }
        let every = if is_owl(creature.kind) {
            OWL_CALLS_EVERY
        } else {
            CALL_EVERY
        };
        if draws.calls.one_in((every * TICKS_PER_SECOND) as u32) {
            sounds.write(CreatureSound {
                kind: creature.kind,
                event: CreatureEvent::Call,
                at: body.feet + Vec3::Y * body.form.height,
            });
        }
    }
}

/// Every murkling that hunts chitters at random besides, on average once every
/// [`CHITTER_EVERY`] seconds.
fn chitters(
    draws: Option<ResMut<CreatureDraws>>,
    hunters: Query<(&Creature, &CreatureBody), (Living, With<Hunt>)>,
    mut sounds: MessageWriter<CreatureSound>,
) {
    let Some(mut draws) = draws else { return };
    for (creature, body) in &hunters {
        if creature.kind == MURKLING.id
            && draws
                .calls
                .one_in((CHITTER_EVERY * TICKS_PER_SECOND) as u32)
        {
            sounds.write(CreatureSound {
                kind: creature.kind,
                event: CreatureEvent::Chitter,
                at: body.feet + Vec3::Y * body.form.height,
            });
        }
    }
}

/// Gives every creature a footing to count its steps with.
fn give_footing(
    mut commands: Commands,
    creatures: Query<Entity, (With<Creature>, Without<Footing>)>,
) {
    for creature in &creatures {
        commands.entity(creature).insert(Footing::default());
    }
}

/// One tick of the feet of every creature of the land: a step or a landing
/// makes the sound of the block it stands on.
fn steps_and_landings<W: CreatureWorld>(
    world: Res<W>,
    mut creatures: Query<(&Creature, &CreatureBody, &mut Footing), Without<Asleep>>,
    mut sounds: MessageWriter<BlockSound>,
) {
    for (creature, body, mut footing) in &mut creatures {
        if kind(creature.kind).is_some_and(|kind| kind.swims) {
            continue;
        }
        let Some(event) = footing.tick(body.feet, body.on_ground, body.climbing) else {
            continue;
        };
        if let Some(material) = material_under(&*world, body.feet, body.form.width) {
            sounds.write(BlockSound {
                material,
                event,
                at: body.feet,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::material::Material;
    use super::super::play::{BlockEvent, Sound, SoundBank};
    use super::*;
    use crate::assets::lookup::AssetLookup;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::creatures::body::Steering;
    use crate::creatures::kinds::{COW, FISH, GLOOMER, OWL};
    use crate::creatures::tests::{Meadow, app_in_the_meadow, put};
    use crate::difficulty::Difficulty;
    use crate::modes::GameMode;
    use crate::player::movement::Body;
    use crate::save::OpenWorld;
    use crate::worldgen::WorldSeed;

    #[test]
    fn every_kind_has_its_own_sound_as_long_as_the_spec_says() {
        // specification/SOUND.md, Creatures; game-mechanics/SOUND.md, Loudness
        // and length: now and then 0.3 to 1.2 s, hurt 0.2 to 0.5 s, death
        // 0.4 to 1 s, strike 0.2 to 0.4 s, an
        // arrow shot 0.15 to 0.3 s, a chitter 0.2 to 0.5 s, and the laugh as long as the 1.5 s
        // of game-mechanics/CREATURES.md, The cackler's blast.
        let mut sources = Assets::default();
        let bank = SoundBank::load(&AssetLookup::default(), &mut sources);
        let mut heard = std::collections::HashSet::new();
        for (kind, event) in CreatureSound::all() {
            let (shortest, longest) = match event {
                // game-mechanics/BIRDS.md, Calls.
                CreatureEvent::Call if kind == OWL.id => (0.8, 2.0),
                CreatureEvent::Call => (0.3, 1.2),
                CreatureEvent::Hurt => (0.2, 0.5),
                CreatureEvent::Death => (0.4, 1.0),
                CreatureEvent::Strike => (0.2, 0.4),
                CreatureEvent::Laugh => (1.4, 1.5),
                CreatureEvent::Shoot => (0.15, 0.3),
                CreatureEvent::Chitter => (0.2, 0.5),
            };
            for variant in 1..=event.variants() {
                let name = event.name(kind, variant);
                let sound = (bank.get(Sound::Creature(kind, event), variant))
                    .and_then(|handle| sources.get(handle));
                assert!(sound.is_some(), "{name} is missing");
                let Some(sound) = sound else { continue };
                assert!(heard.insert(sound.bytes.clone()), "{name} is there twice");
                // 16-bit mono at 44.1 kHz after a header of a few bytes.
                let seconds = sound.bytes.len() as f32 / (2.0 * 44_100.0);
                let long_enough = (shortest - 0.01..=longest + 0.01).contains(&seconds);
                assert!(long_enough, "{name}: {seconds} s");
            }
        }
    }

    #[test]
    fn the_calls_of_the_birds_are_as_loud_as_their_spec_says() {
        // game-mechanics/BIRDS.md, Calls.
        let call = |kind: &str| CreatureEvent::Call.loudness(kind);
        for kind in KINDS.iter().filter(|kind| kind.flies.is_some()) {
            let loudness = if kind.id == OWL.id { -10.0 } else { -12.0 };
            assert_eq!(call(kind.id), loudness, "{}", kind.id);
        }
        assert_eq!(call(COW.id), -8.0, "game-mechanics/SOUND.md");
    }

    /// The sounds written during `ticks` ticks.
    fn heard<S: Message + Copy>(app: &mut App, ticks: u32) -> Vec<S> {
        let mut heard = Vec::new();
        for _ in 0..ticks {
            app.update();
            heard.extend(app.world_mut().resource_mut::<Messages<S>>().drain());
        }
        heard
    }

    fn app() -> App {
        let mut app = app_in_the_meadow();
        app.add_plugins(CreatureSoundsPlugin::<Meadow>::default());
        app
    }

    #[test]
    fn a_creature_is_heard_now_and_then_from_where_it_is() {
        // game-mechanics/SOUND.md, Reach and timing: on average once every 8
        // seconds, so about 20 times in 160 seconds.
        let mut app = app();
        app.insert_resource(CreatureDraws::of(WorldSeed::chosen(7)));
        // A place that is not settled, so that no other creature appears.
        app.world_mut().resource_mut::<Meadow>().loaded = 16;
        let cow = put(&mut app, &COW, Vec3::new(0.5, 65.0, 0.5));
        let mut calls = Vec::new();
        for _ in 0..3_200 {
            // It wanders meanwhile.
            for call in heard::<CreatureSound>(&mut app, 1) {
                let cow = app.world().get::<CreatureBody>(cow);
                let apart = cow.map(|cow| call.at.distance(cow.feet));
                assert!(apart.is_some_and(|apart| apart < 2.0), "{apart:?}");
                calls.push(call);
            }
        }
        assert!((8..=36).contains(&calls.len()), "{} calls", calls.len());
        assert!(calls.iter().all(|call| call.kind == COW.id));
    }

    #[test]
    fn a_murkling_chitters_while_it_hunts_and_no_other_creature_does() {
        // game-mechanics/SOUND.md, Reach and timing: on average once every 1.5
        // seconds, so about 40 times in a minute. Nothing hunts a player in
        // creative mode.
        for (kind, mode, times) in [
            (&MURKLING, GameMode::Survival, 20..=65),
            (&MURKLING, GameMode::Creative, 0..=0),
            (&GLOOMER, GameMode::Survival, 0..=0),
        ] {
            let mut app = app();
            app.insert_resource(CreatureDraws::of(WorldSeed::chosen(7)));
            app.insert_resource(mode);
            // Too small for others to appear, and with a roof, under which it
            // does not fade in the daylight.
            let mut meadow = app.world_mut().resource_mut::<Meadow>();
            meadow.loaded = 16;
            for (x, z) in (-15..=15).flat_map(|x| (-15..=15).map(move |z| (x, z))) {
                meadow.put(IVec3::new(x, 75, z), STONE_ID);
            }
            app.world_mut().resource_mut::<OpenWorld>().difficulty = Difficulty::Easy;
            let start = Vec3::new(0.5, 65.0, 0.5);
            app.world_mut()
                .spawn(Body::at(start + Vec3::NEG_Z * 4.0, 0.0));
            let creature = put(&mut app, kind, start);
            let sounds = heard::<CreatureSound>(&mut app, 1_200);
            assert!(app.world().get::<Creature>(creature).is_some(), "it stays");
            let chitters = sounds
                .iter()
                .filter(|it| it.event == CreatureEvent::Chitter);
            let chitters = chitters.count();
            assert!(
                times.contains(&chitters),
                "{} {mode:?}: {chitters}",
                kind.id
            );
        }
    }

    #[test]
    fn a_walking_creature_makes_a_step_every_one_point_six_blocks_on_what_it_walks_on() {
        // game-mechanics/SOUND.md, Reach and timing.
        let mut app = app();
        let cow = put(&mut app, &COW, Vec3::new(0.5, 65.0, 0.5));
        app.world_mut()
            .entity_mut(cow)
            .insert(Steering::walk(Vec2::X, 2.0));
        // 10 blocks: 6 steps of 1.6 blocks.
        let steps = heard::<BlockSound>(&mut app, 100);
        assert_eq!(steps.len(), 6, "{steps:?}");
        let on_grass =
            |step: &BlockSound| step.event == BlockEvent::Step && step.material == Material::Grass;
        assert!(steps.iter().all(on_grass));
    }

    #[test]
    fn a_fish_makes_no_steps() {
        let mut app = app();
        put(&mut app, &FISH, Vec3::new(0.5, 70.0, 0.5));
        assert_eq!(heard::<BlockSound>(&mut app, 60), vec![]);
    }
}

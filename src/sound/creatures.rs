//! How creatures are heard (`specification/SOUND.md`, Steps and Creatures;
//! `game-mechanics/SOUND.md`): the sounds of what each kind does
//! ([`CreatureEvent`]), and the steps and landings of creatures on the blocks
//! they walk on.

use std::marker::PhantomData;

use bevy::prelude::*;

use super::blocks::{Footing, material_under, over_land};
use super::play::BlockSound;
use crate::app_state::moves_on;
use crate::creatures::body::CreatureBody;
use crate::creatures::events::{CreatureDid, CreatureEvent};
use crate::creatures::ground::CreatureWorld;
use crate::creatures::kinds::{all, kind};
use crate::creatures::told::Signs;
use crate::creatures::{self, Asleep, Creature, ToldCreatures, move_bodies};
use crate::ids::{BASE_NAMESPACE, parse_id};
use crate::player::movement::rests_on_something;

impl CreatureEvent {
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
            CreatureEvent::Call => creatures::kinds::kind(kind)
                .and_then(|kind| kind.calls)
                .map_or(0.0, |calls| calls.loudness),
            CreatureEvent::Chitter => -8.0,
            CreatureEvent::Strike | CreatureEvent::Shoot => -6.0,
            CreatureEvent::Hurt | CreatureEvent::Death | CreatureEvent::Laugh => -4.0,
        }
    }

    /// From how many blocks on it is silent, of the kind with the full id `kind`; `None`
    /// where any other sound is (`game-mechanics/SOUND.md`, Reach and timing).
    pub fn reach(self, kind: &str) -> Option<f32> {
        match self {
            CreatureEvent::Call => creatures::kinds::kind(kind)?.calls?.reach,
            _ => None,
        }
    }

    /// What the logical names of its variants of the kind with the full id `kind` begin
    /// with.
    pub fn group(self, kind: &str) -> String {
        let event = match self {
            CreatureEvent::Call => "call",
            CreatureEvent::Hurt => "hurt",
            CreatureEvent::Death => "death",
            CreatureEvent::Strike => "strike",
            CreatureEvent::Laugh => "laugh",
            CreatureEvent::Shoot => "shoot",
            CreatureEvent::Chitter => "chitter",
        };
        let (namespace, kind) =
            parse_id(kind).map_or((BASE_NAMESPACE, kind), |id| (id.namespace, id.descriptor));
        format!("{namespace}:sound/creature/{kind}_{event}")
    }
}

/// Every sound of every kind.
pub fn creature_sounds() -> impl Iterator<Item = (&'static str, CreatureEvent)> {
    all().iter().flat_map(|kind| {
        let makes = |event: &CreatureEvent| match event {
            CreatureEvent::Strike => kind.strikes.is_some(),
            CreatureEvent::Laugh => kind.blasts.is_some(),
            CreatureEvent::Shoot => kind.shoots.is_some(),
            CreatureEvent::Chitter => kind.chitters.is_some(),
            CreatureEvent::Call => kind.calls.is_some(),
            CreatureEvent::Hurt | CreatureEvent::Death => true,
        };
        let events = CreatureEvent::ALL.into_iter().filter(makes);
        events.map(|event| (kind.id, event)).collect::<Vec<_>>()
    })
}

/// The creatures of the world `W` are heard. The start adds it for the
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
            .add_message::<CreatureDid>()
            .add_systems(
                FixedUpdate,
                (give_footing, steps_and_landings::<W>)
                    .chain()
                    .after(move_bodies::<W>)
                    .after(ToldCreatures)
                    .run_if(moves_on)
                    .run_if(resource_exists::<W>),
            );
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

type Walker = (
    &'static Creature,
    &'static CreatureBody,
    Option<&'static Signs>,
    &'static mut Footing,
);

/// One tick of the feet of every creature of the land: a step or a landing
/// makes the sound of the block it stands on.
fn steps_and_landings<W: CreatureWorld>(
    world: Res<W>,
    mut creatures: Query<Walker, Without<Asleep>>,
    mut sounds: MessageWriter<BlockSound>,
) {
    for (creature, body, signs, mut footing) in &mut creatures {
        if kind(creature.kind).is_some_and(|kind| kind.swims) {
            continue;
        }
        // Of the creatures of another game nobody works out whether they stand.
        let (on_ground, climbs) = signs.map_or((body.on_ground, body.climbing), |signs| {
            let (width, height) = (body.form.width, body.form.height);
            let stands = over_land(&*world, body.feet)
                && rests_on_something(body.feet, width, height, |pos| world.collision(pos));
            (stands, signs.upright || signs.flies)
        });
        let Some(event) = footing.tick(body.feet, on_ground, climbs) else {
            continue;
        };
        if let Some(material) = material_under(&*world, body.feet, body.form.width) {
            sounds.write(BlockSound {
                material,
                event,
                by: None,
                at: body.feet,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::play::{BlockEvent, Sound, SoundBank};
    use super::*;
    use crate::assets::lookup::AssetLookup;
    use crate::blocks::material::Material;
    use crate::creatures::body::Steering;
    use crate::creatures::kinds::{COW, FISH, OWL};
    use crate::creatures::tests::{Meadow, app_in_the_meadow, put};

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
        for (kind, event) in creature_sounds() {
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
                let name = Sound::Creature(kind, event).name(variant);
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
    fn every_kind_has_a_sound_for_being_hurt_and_for_dying() {
        // specification/SOUND.md, Creatures; specification/BIRDS.md, What the
        // player hears.
        for kind in all() {
            for event in [CreatureEvent::Hurt, CreatureEvent::Death] {
                let made = creature_sounds().any(|sound| sound == (kind.id, event));
                assert!(made, "{} {event:?}", kind.id);
            }
        }
    }

    #[test]
    fn the_calls_of_the_birds_are_as_loud_as_their_spec_says() {
        // game-mechanics/BIRDS.md, Calls.
        let call = |kind: &str| CreatureEvent::Call.loudness(kind);
        for kind in all().iter().filter(|kind| kind.flies.is_some()) {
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

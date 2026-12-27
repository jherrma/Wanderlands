//! When creatures call (`specification/SOUND.md`, Creatures;
//! `game-mechanics/SOUND.md`, Reach and timing; `game-mechanics/BIRDS.md`,
//! Calls): each kind now and then, and the murkling, which chitters as it
//! hunts. The script `data/scripts/core/calling.lua` says when one may
//! ([`crate::scripting::calling`]) and its kind how often; here it is drawn.

use bevy::prelude::*;

use super::birds::Bird;
use super::body::CreatureBody;
use super::draws::CreatureDraws;
use super::events::{CreatureDid, CreatureEvent};
use super::health::Dying;
use super::hunting::Hunt;
use super::kinds::kind;
use super::{Asleep, Creature, Number};
use crate::scripting::content::active;

/// What is read of a creature that may be heard.
type Heard = (
    &'static Number,
    &'static Creature,
    &'static CreatureBody,
    Option<&'static Bird>,
    Has<Hunt>,
    Has<Dying>,
);

/// Every creature whose surroundings are loaded calls and chitters at random, as often as its
/// kind says, while the script lets it.
pub(super) fn calls(
    draws: Option<Res<CreatureDraws>>,
    creatures: Query<Heard, Without<Asleep>>,
    mut events: MessageWriter<CreatureDid>,
) {
    let Some(draws) = draws else { return };
    let rules = active().calling();
    for (&number, creature, body, bird, hunts, dying) in &creatures {
        let Some(kind) = kind(creature.kind) else {
            continue;
        };
        // A bird is no bird yet in the tick in which it comes: it does not sit.
        let (flies, sits) = (kind.flies.is_some(), bird.is_some_and(Bird::sits));
        let calls = kind.calls.map(|calls| calls.every);
        let calls = calls.filter(|_| rules.calls(flies, sits, dying));
        let chitters = kind.chitters.filter(|_| rules.chitters(hunts, dying));
        for (every, name, event) in [
            (calls, "creatures/calls", CreatureEvent::Call),
            (chitters, "creatures/chitters", CreatureEvent::Chitter),
        ] {
            if every.is_some_and(|every| draws.of_its_own(name, number).one_in(every)) {
                events.write(CreatureDid {
                    kind: creature.kind,
                    event,
                    at: body.feet + Vec3::Y * body.form.height,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::creatures::kinds::{COW, GLOOMER, MURKLING};
    use crate::creatures::tests::{Meadow, app_in_the_meadow, put};
    use crate::difficulty::Difficulty;
    use crate::modes::GameMode;
    use crate::player::movement::Body;
    use crate::player::testing::OwnPlayer;
    use crate::scripting::creature_behaviours::Behaviours;
    use crate::worldgen::WorldSeed;

    /// What creatures do during `ticks` ticks.
    fn happened(app: &mut App, ticks: u32) -> Vec<CreatureDid> {
        let mut events = Vec::new();
        for _ in 0..ticks {
            app.update();
            let mut messages = app.world_mut().resource_mut::<Messages<CreatureDid>>();
            events.extend(messages.drain());
        }
        events
    }

    #[test]
    fn a_creature_calls_now_and_then_from_where_it_is() {
        // game-mechanics/SOUND.md, Reach and timing: on average once every 8
        // seconds, so about 20 times in 160 seconds.
        let mut app = app_in_the_meadow();
        app.insert_resource(CreatureDraws::of(WorldSeed::chosen(7)));
        app.insert_resource(Behaviours::default());
        // A place that is not settled, so that no other creature appears.
        app.world_mut().resource_mut::<Meadow>().loaded = 16;
        let cow = put(&mut app, &COW, Vec3::new(0.5, 65.0, 0.5));
        let mut calls = Vec::new();
        for _ in 0..3_200 {
            // It wanders meanwhile.
            for call in happened(&mut app, 1) {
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
            let mut app = app_in_the_meadow();
            app.insert_resource(CreatureDraws::of(WorldSeed::chosen(7)));
            app.play_in(mode);
            // Too small for others to appear, and with a roof, under which it
            // does not fade in the daylight.
            let mut meadow = app.world_mut().resource_mut::<Meadow>();
            meadow.loaded = 16;
            for (x, z) in (-15..=15).flat_map(|x| (-15..=15).map(move |z| (x, z))) {
                meadow.put(IVec3::new(x, 75, z), STONE_ID);
            }
            app.insert_resource(Difficulty::Easy);
            let start = Vec3::new(0.5, 65.0, 0.5);
            app.world_mut()
                .spawn(Body::at(start + Vec3::NEG_Z * 4.0, 0.0));
            let creature = put(&mut app, kind, start);
            let events = happened(&mut app, 1_200);
            assert!(app.world().get::<Creature>(creature).is_some(), "it stays");
            let chitters = events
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
}

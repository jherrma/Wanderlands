//! The cackler's only attack (`specification/MOBS.md`, The cackler's blast;
//! `game-mechanics/CREATURES.md`, The cackler's blast). One that sees the
//! player and has come close stops and laughs. A player who gets far enough
//! away before the laugh ends calms it, and it hunts again; otherwise it sets
//! off its blast ([`super::blast`]) and is gone.
//!
//! One that dies or vanishes while it laughs sets nothing off. Not here yet:
//! how the laughing and the blast look, and how the blast sounds (issue #892).

use bevy::prelude::*;

use super::Creature;
use super::blast::Blast;
use super::body::CreatureBody;
use super::health::Living;
use super::hunting::Hunt;
use super::kinds::CACKLER;
use super::ways::Goal;
use super::wolves::AttacksPlayer;
use crate::combat::damage::Health;
use crate::modes::GameMode;
use crate::player::movement::Body;
use crate::sound::creatures::{CreatureEvent, CreatureSound};
use crate::tick::TICKS_PER_SECOND;

/// A player this near makes it laugh, in blocks.
const NEAR: f32 = 3.0;
/// With no player this near it calms down, in blocks.
const FAR: f32 = 7.0;
/// How long it laughs: 1.5 seconds.
const LAUGH_TICKS: u32 = 3 * TICKS_PER_SECOND as u32 / 2;

/// A cackler that laughs. It neither walks nor hunts meanwhile.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Laughing {
    /// The ticks it has laughed.
    ticks: u32,
}

/// What laughing reads and changes of a creature.
type Cackler = (
    Entity,
    &'static Creature,
    &'static CreatureBody,
    &'static Health,
    Option<&'static Hunt>,
    Option<&'static mut Laughing>,
);

/// One tick of every cackler that is close to a player it sees, or laughs.
pub(super) fn cackle(
    mut commands: Commands,
    mode: Option<Res<GameMode>>,
    players: Query<(&Body, Option<&Health>), Without<Creature>>,
    mut creatures: Query<Cackler, Living>,
    mut blasts: MessageWriter<Blast>,
    mut sounds: MessageWriter<CreatureSound>,
    mut attacks: MessageWriter<AttacksPlayer>,
) {
    // In creative mode hostile creatures ignore the player.
    let ignored = mode.is_some_and(|mode| *mode == GameMode::Creative);
    let players: Vec<Vec3> = players
        .iter()
        .filter(|(_, health)| !ignored && !health.is_some_and(Health::is_gone))
        .map(|(body, _)| body.feet)
        .collect();
    for (entity, creature, body, health, hunt, laughing) in &mut creatures {
        if creature.kind != CACKLER.id || health.is_gone() {
            continue;
        }
        let is_within = |far: f32| {
            let mut apart = players.iter().map(|feet| feet.distance_squared(body.feet));
            apart.any(|apart| apart <= far * far)
        };
        let Some(mut laughing) = laughing else {
            if hunt.is_some_and(Hunt::sees) && is_within(NEAR) {
                commands
                    .entity(entity)
                    .insert(Laughing::default())
                    .remove::<Goal>();
                attacks.write(AttacksPlayer { creature: entity });
                sounds.write(CreatureSound {
                    kind: creature.kind,
                    event: CreatureEvent::Laugh,
                    at: body.feet + Vec3::Y * body.form.height,
                });
            }
            continue;
        };
        laughing.ticks += 1;
        if !is_within(FAR) {
            commands.entity(entity).remove::<Laughing>();
        } else if laughing.ticks >= LAUGH_TICKS {
            blasts.write(Blast {
                at: body.feet + Vec3::Y * body.form.height / 2.0,
            });
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creatures::kinds::{CreatureKind, GLOOMER};
    use crate::creatures::tests::{app_in_the_meadow, put};
    use crate::difficulty::Difficulty;
    use crate::save::OpenWorld;

    const START: Vec3 = Vec3::new(0.5, 65.0, 0.5);

    /// A test app in a meadow with a `kind` at [`START`] and a player
    /// `far` blocks before it.
    fn app_with(kind: &CreatureKind, far: f32) -> (App, Entity) {
        let mut app = app_in_the_meadow();
        app.world_mut().resource_mut::<OpenWorld>().difficulty = Difficulty::Easy;
        let player = Body::at(START + Vec3::NEG_Z * far, 0.0);
        app.world_mut().spawn((player, Health::of(20.0)));
        let creature = put(&mut app, kind, START);
        (app, creature)
    }

    fn move_player(app: &mut App, far: f32) {
        let mut players = app.world_mut().query::<&mut Body>();
        for mut body in players.iter_mut(app.world_mut()) {
            body.feet = START + Vec3::NEG_Z * far;
        }
    }

    /// The blasts set off and the laughs begun during `ticks` ticks, each with
    /// the tick.
    fn watch(app: &mut App, ticks: u32) -> (Vec<(u32, Vec3)>, Vec<u32>) {
        let (mut blasts, mut laughs) = (Vec::new(), Vec::new());
        for tick in 0..ticks {
            app.update();
            let mut sent = app.world_mut().resource_mut::<Messages<Blast>>();
            blasts.extend(sent.drain().map(|blast| (tick, blast.at)));
            let mut sounds = app.world_mut().resource_mut::<Messages<CreatureSound>>();
            let laughing = sounds.drain().filter(|it| it.event == CreatureEvent::Laugh);
            laughs.extend(laughing.map(|_| tick));
        }
        (blasts, laughs)
    }

    fn feet(app: &App, creature: Entity) -> Option<Vec3> {
        let body = app.world().get::<CreatureBody>(creature);
        body.map(|body| body.feet)
    }

    #[test]
    fn a_cackler_that_has_come_close_stops_laughs_and_blows_itself_up() {
        // game-mechanics/CREATURES.md, The cackler's blast: 3 blocks, 1.5
        // seconds.
        let (mut app, cackler) = app_with(&CACKLER, 10.0);
        let mut ticks = 0;
        while watch(&mut app, 1).1.is_empty() && ticks < 100 {
            ticks += 1;
        }
        let there = feet(&app, cackler);
        let apart = there.map_or(0.0, |feet| 10.0 - (START.z - feet.z));
        assert!(
            (2.5..=3.0).contains(&apart),
            "it laughs {apart} blocks away"
        );
        app.update();
        let stopped = feet(&app, cackler);
        let (blasts, _) = watch(&mut app, 28);
        assert_eq!(feet(&app, cackler), stopped, "it stands still");
        assert!(blasts.is_empty(), "not before the laugh ends");
        let (blasts, laughs) = watch(&mut app, 40);
        assert_eq!(blasts.len(), 1);
        let from = stopped.map_or(f32::MAX, |feet| feet.distance(blasts[0].1));
        assert!(from < 1.0, "{from} blocks from where it stood");
        assert_eq!(blasts[0].0, 0, "as the laugh ends");
        assert!(laughs.is_empty(), "one laugh");
        assert!(feet(&app, cackler).is_none(), "it is gone");
        let mut lying = app
            .world_mut()
            .query_filtered::<(), With<crate::creatures::health::Dying>>();
        assert_eq!(lying.iter(app.world()).count(), 0, "it does not die");
    }

    #[test]
    fn a_player_who_gets_far_enough_away_calms_it_and_it_hunts_again() {
        for (far, calms) in [(6.9, false), (7.2, true)] {
            let (mut app, cackler) = app_with(&CACKLER, 2.9);
            let (_, laughs) = watch(&mut app, 20);
            assert_eq!(laughs.len(), 1);
            let at = feet(&app, cackler).map_or(0.0, |feet| START.z - feet.z);
            move_player(&mut app, at + far);
            let (blasts, laughs) = watch(&mut app, 25);
            assert_eq!(blasts.is_empty(), calms, "{far} blocks away");
            if calms {
                assert_eq!(laughs.len(), 1, "it came close and laughs once more");
            }
        }
    }

    #[test]
    fn a_cackler_killed_or_gone_before_the_laugh_ends_does_not_explode() {
        for vanishes in [false, true] {
            let (mut app, cackler) = app_with(&CACKLER, 2.0);
            assert_eq!(watch(&mut app, 20).1.len(), 1);
            if vanishes {
                app.world_mut().resource_mut::<OpenWorld>().difficulty = Difficulty::Peaceful;
            } else {
                app.world_mut().entity_mut(cackler).insert(Health::of(0.0));
            }
            assert!(watch(&mut app, 60).0.is_empty(), "vanishes: {vanishes}");
        }
    }

    #[test]
    fn only_a_cackler_laughs_and_none_at_a_player_in_creative_mode() {
        for (kind, mode) in [
            (&GLOOMER, GameMode::Survival),
            (&CACKLER, GameMode::Creative),
        ] {
            let (mut app, _) = app_with(kind, 2.0);
            app.insert_resource(mode);
            let (blasts, laughs) = watch(&mut app, 60);
            assert!(blasts.is_empty() && laughs.is_empty(), "{}", kind.id);
        }
    }
}

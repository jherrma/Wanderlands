//! A friendly creature that is attacked runs away from where that came from
//! for a while, then calms down and wanders again (`specification/MOBS.md`,
//! Wandering and fleeing; `game-mechanics/CREATURES.md`, Friendly creatures and
//! wolves, Moving). It never fights back. Difficulty and game mode play no
//! part.
//!
//! Only an attack has a place to run away from: a fall, drowning, fire, lava
//! and burning make no creature flee.

use bevy::math::ops;
use bevy::prelude::*;

use super::Creature;
use super::body::CreatureBody;
use super::ground::CreatureWorld;
use super::health::Living;
use super::hunting::HurtByPlayer;
use super::kinds::kind;
use super::steps::{Squares, column_of};
use super::ways::{Goal, Progress, Way};
use crate::tick::TICKS_PER_SECOND;

/// How long it flees after it was hurt: 4 seconds.
const FLEE_TICKS: u32 = 4 * TICKS_PER_SECOND as u32;

/// The ways it tries to flee, one after the other: by how much they turn from
/// straight away, in radians, first for the whole distance, then for less. No
/// rule of the game: they get it past what stands behind it.
const TURNS: [f32; 7] = [0.0, 0.5, -0.5, 1.0, -1.0, 1.5, -1.5];
const SHARES: [f32; 4] = [1.0, 0.5, 0.25, 0.0];
/// How much farther each of them leads, in blocks, so that it does not get
/// there before it calms down.
const BEYOND: f32 = 1.5;

/// Something other than a player has hurt a creature with an attack.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct HurtBy {
    pub creature: Entity,
    /// The creature that did, if it is still there.
    pub by: Option<Entity>,
    /// Where the attack came from.
    pub from: Vec3,
}

/// A creature that flees. While it does, only this module gives it a [`Goal`].
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Flight {
    /// Where the attack came from.
    from: Vec3,
    /// The ticks until it calms down.
    left: u32,
    /// Which of the ways to flee it takes.
    way: usize,
}

/// `towards` turned by `angle` radians.
fn turned(towards: Vec2, angle: f32) -> Vec2 {
    let (sin, cos) = ops::sin_cos(angle);
    Vec2::new(
        towards.x * cos - towards.y * sin,
        towards.x * sin + towards.y * cos,
    )
}

impl Flight {
    /// Where it runs to get `far` blocks away, along the first way it can take
    /// from its present one on, which becomes its way. `None` where there is
    /// none left.
    fn place<W: CreatureWorld>(
        &mut self,
        squares: &Squares<W>,
        (body, swims): (&CreatureBody, bool),
        far: f32,
    ) -> Option<Vec3> {
        let feet = body.feet;
        // Straight above or below what hurt it, it runs where it looks.
        let away = (feet - self.from).xz().try_normalize();
        let away = away.unwrap_or_else(|| turned(Vec2::NEG_Y, -body.yaw));
        let ways = SHARES
            .into_iter()
            .flat_map(|share| TURNS.map(|turn| turned(away, turn) * (far * share + BEYOND)));
        let (way, place) = ways.enumerate().skip(self.way).find_map(|(way, by)| {
            let to = feet + Vec3::new(by.x, 0.0, by.y);
            let place = squares.standing_near(body.form, swims, to)?;
            (column_of(place) != column_of(feet)).then_some((way, place))
        })?;
        self.way = way;
        Some(place)
    }
}

/// What fleeing reads and changes of a creature.
type Fleeing = (
    Entity,
    &'static Creature,
    &'static CreatureBody,
    Option<&'static mut Flight>,
    Option<&'static Way>,
);

/// One tick of fleeing: a creature that was attacked starts to run, and one
/// that has run for long enough calms down.
pub(super) fn flee<W: CreatureWorld>(
    mut commands: Commands,
    world: Res<W>,
    mut players: MessageReader<HurtByPlayer>,
    mut others: MessageReader<HurtBy>,
    mut creatures: Query<Fleeing, Living>,
) {
    let hits: Vec<(Entity, Vec3)> = players
        .read()
        .map(|hit| (hit.creature, hit.from))
        .chain(others.read().map(|hit| (hit.creature, hit.from)))
        .collect();
    let squares = Squares::of(&*world);
    for (entity, creature, body, flight, way) in &mut creatures {
        let Some((kind, speed)) = kind(creature.kind).and_then(|kind| Some((kind, kind.flees?)))
        else {
            continue;
        };
        let hit = hits.iter().rfind(|(hurt, _)| *hurt == entity);
        let mut next = match (hit, flight.as_deref()) {
            (Some(&(_, from)), _) => Flight {
                from,
                left: FLEE_TICKS,
                way: 0,
            },
            (None, Some(&flight)) => flight,
            (None, None) => continue,
        };
        if next.left == 0 {
            commands.entity(entity).remove::<(Flight, Goal)>();
            continue;
        }
        let far = speed * next.left as f32 / TICKS_PER_SECOND as f32;
        next.left -= 1;
        let progress = way.filter(|_| hit.is_none()).map(Way::progress);
        if progress != Some(Progress::OnTheWay) {
            next.way = match progress {
                Some(Progress::NoWay) => next.way + 1,
                _ => 0,
            };
            match next.place(&squares, (body, kind.swims), far) {
                Some(place) => {
                    let goal = Goal {
                        place,
                        speed,
                        within: 0.0,
                    };
                    commands.entity(entity).insert((goal, Way::default()));
                }
                // It stands, and tries them all again.
                None => {
                    commands.entity(entity).remove::<Goal>();
                }
            }
        }
        match flight {
            Some(mut flight) => *flight = next,
            None => {
                commands.entity(entity).insert(next);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::kinds::stone::STONE_ID;
    use crate::creatures::kinds::{COW, CreatureKind, GLOOMER, WOLF, all};
    use crate::creatures::tests::Meadow;
    use crate::creatures::wandering::tests::{START, app_with, watch};
    use crate::difficulty::Difficulty;
    use crate::modes::GameMode;
    use crate::save::OpenWorld;

    /// The friendly kinds with how fast they wander and flee
    /// (`game-mechanics/CREATURES.md`, Friendly creatures and wolves, Moving).
    fn friendly() -> impl Iterator<Item = (&'static CreatureKind, f32, f32)> {
        all().iter().copied().filter_map(|kind| {
            let (wanders, flees) = match kind.id.rsplit(':').next()? {
                "cow" | "sheep" | "chicken" => (1.0, 3.0),
                "pig" => (1.0, 3.5),
                "horse" => (1.2, 8.0),
                "fish" => (2.0, 4.0),
                _ => return None,
            };
            Some((kind, wanders, flees))
        })
    }

    /// How fast it moves across the ground between each two of `places`, in
    /// blocks per second.
    fn speeds(places: &[Vec3]) -> Vec<f32> {
        let steps = places.windows(2);
        steps
            .map(|two| two[0].xz().distance(two[1].xz()) * TICKS_PER_SECOND as f32)
            .collect()
    }

    fn fastest(places: &[Vec3]) -> f32 {
        speeds(places).into_iter().fold(0.0, f32::max)
    }

    fn hit_by_player(app: &mut App, creature: Entity, from: Vec3) {
        app.world_mut()
            .write_message(HurtByPlayer { creature, from });
    }

    #[test]
    fn a_hurt_friendly_creature_runs_away_for_four_seconds_and_then_wanders_again() {
        // game-mechanics/CREATURES.md, Friendly creatures and wolves, Moving.
        for (kind, wanders, flees) in friendly() {
            for (from, by_player) in [
                (Vec3::new(1.5, 0.0, 0.0), true),
                (Vec3::new(-0.7, 0.0, 1.2), false),
            ] {
                let (mut app, creature) = app_with(kind, 5);
                watch(&mut app, creature, 10);
                if by_player {
                    hit_by_player(&mut app, creature, START + from);
                } else {
                    // As a tamed wolf will tell it (issue #60).
                    let from = START + from;
                    app.world_mut().write_message(HurtBy {
                        creature,
                        by: None,
                        from,
                    });
                }
                let case = format!("{} hit from {from}", kind.id);
                let places = watch(&mut app, creature, 80);
                let fled = (places[80] - START).xz();
                assert!(fled.length() > flees * 4.0 * 0.85, "{case}: {fled}");
                let along = fled.normalize_or_zero().dot(-from.xz().normalize());
                assert!(along > 0.9, "{case}: it ran to {fled}");
                let fast = fastest(&places);
                assert!((fast - flees).abs() < 0.05, "{case}: at {fast}");
                let calm = watch(&mut app, creature, 600);
                assert!(fastest(&calm[2..35]) == 0.0, "{case}: it stands first");
                let slow = fastest(&calm[2..]);
                assert!((slow - wanders).abs() < 0.05, "{case}: at {slow}");
            }
        }
    }

    #[test]
    fn a_creature_with_a_wall_behind_it_flees_along_the_wall() {
        // specification/MOBS.md, How creatures move: around blocks, not
        // against them.
        let (mut app, cow) = app_with(&COW, 5);
        for (x, y) in (-31..=31).flat_map(|x| (65..68).map(move |y| (x, y))) {
            let mut meadow = app.world_mut().resource_mut::<Meadow>();
            meadow.put(IVec3::new(x, y, -2), STONE_ID);
        }
        watch(&mut app, cow, 5);
        let from = START + Vec3::Z * 1.5;
        hit_by_player(&mut app, cow, from);
        let places = watch(&mut app, cow, 80);
        let apart = places[80].distance(from);
        assert!(apart > 6.0, "{apart} blocks from what hurt it");
        let still = speeds(&places).into_iter().filter(|&speed| speed == 0.0);
        let still = still.count();
        assert!(still < 10, "it stood for {still} ticks");
    }

    #[test]
    fn a_penned_creature_that_is_hurt_stays_in_its_pen_and_calms_down() {
        let (mut app, cow) = app_with(&COW, 5);
        for (x, z) in (-2_i32..=2).flat_map(|x| (-2_i32..=2).map(move |z| (x, z))) {
            if x.abs().max(z.abs()) == 2 {
                let mut meadow = app.world_mut().resource_mut::<Meadow>();
                let fence = crate::blocks::kinds::fence::FENCE.id;
                meadow.put(IVec3::new(x, 65, z), fence);
            }
        }
        watch(&mut app, cow, 5);
        hit_by_player(&mut app, cow, START + Vec3::Z * 1.0);
        let places = watch(&mut app, cow, 200);
        let inside = |place: &Vec3| (*place - START).abs().max_element() < 1.5;
        assert!(places.iter().all(inside));
        assert!(app.world().get::<Flight>(cow).is_none(), "it is calm");
    }

    #[test]
    fn only_friendly_creatures_flee() {
        // specification/MOBS.md, Attacking: the others fight back.
        for kind in [&WOLF, &GLOOMER] {
            let (mut app, creature) = app_with(kind, 5);
            let from = START + Vec3::Z;
            app.world_mut().write_message(HurtBy {
                creature,
                by: None,
                from,
            });
            watch(&mut app, creature, 3);
            assert!(app.world().get::<Flight>(creature).is_none(), "{}", kind.id);
        }
    }

    #[test]
    fn friendly_creatures_behave_the_same_on_every_difficulty_and_in_both_modes() {
        // specification/MOBS.md, Kinds of creature, and issue #240.
        let ways: Vec<Vec<Vec3>> = [
            (Difficulty::Peaceful, GameMode::Survival),
            (Difficulty::Hard, GameMode::Survival),
            (Difficulty::Peaceful, GameMode::Creative),
        ]
        .into_iter()
        .map(|(difficulty, mode)| {
            let (mut app, cow) = app_with(&COW, 5);
            app.world_mut().resource_mut::<OpenWorld>().difficulty = difficulty;
            app.insert_resource(mode);
            let mut places = watch(&mut app, cow, 400);
            hit_by_player(&mut app, cow, START);
            places.extend(watch(&mut app, cow, 100));
            places
        })
        .collect();
        assert!(fastest(&ways[0]) > 2.9, "it wandered and fled");
        assert!(ways.iter().all(|way| *way == ways[0]));
    }
}

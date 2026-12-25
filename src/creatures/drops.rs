//! What a creature leaves when it dies (`specification/MOBS.md`, What
//! creatures drop; `game-mechanics/CREATURES.md`, Drops and produce, Hostile
//! creatures: drops): items lying where it died, once it has faded away. The
//! drops are the same whatever killed it, but one that dies while it burns
//! leaves its meat cooked (`specification/FIRE.md`, Fire, the player and
//! creatures). A young creature leaves nothing, and neither does one that
//! vanishes ([`super::vanishing`]), as that is no death. What is left is said by
//! the script `data/scripts/core/creature_life.lua` ([`CreatureLifeScript`]).
//!
//! Not here yet: the leather of the cow and the saddle of the horse, which are
//! no items yet (issue #1086). Every sheep has its wool on, as nothing shears
//! one yet.

use bevy::prelude::*;

use super::body::CreatureBody;
use super::draws::CreatureDraws;
use super::ground::CreatureWorld;
use super::health::Dying;
use super::kinds::kind;
use super::{Creature, Number};
use crate::combat::burning::Burning;
use crate::messages::MessageLog;
use crate::scripting::creature_life::CreatureLifeScript;
use crate::scripting::stopped::answer;

/// Every creature that has faded away after its death leaves its drops where
/// it lies.
pub(super) fn leave_drops<W: CreatureWorld>(
    mut world: ResMut<W>,
    draws: Option<Res<CreatureDraws>>,
    mut script: NonSendMut<CreatureLifeScript>,
    mut messages: Option<ResMut<MessageLog>>,
    dying: Query<(&Number, &Creature, &CreatureBody, &Burning, &Dying)>,
) {
    let Some(draws) = draws else { return };
    for (&number, creature, body, burning, dying) in dying.iter().sort::<&Number>() {
        if !dying.is_over() {
            continue;
        }
        let mut draws = draws.of_its_own("creatures/drops", number);
        let drops = kind(creature.kind).map_or(&[][..], |kind| kind.drops);
        let how = (creature.young, burning.left > 0);
        let left = script.leaves(drops, how, &mut draws);
        for stack in answer(left, &mut messages).unwrap_or_default() {
            world.put_item(body.feet, stack, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::damage::Health;
    use crate::creatures::draws::Draws;
    use crate::creatures::kinds::CreatureKind;
    use crate::creatures::tests::{Meadow, app_in_the_meadow, creatures};
    use crate::creatures::{creature, kinds};
    use crate::food::RAW_BEEF_ID;
    use crate::inventory::drops::ItemWorld;
    use crate::worldgen::WorldSeed;

    /// An item, the least and the most of it, and how many times in 100.
    type Line = (&'static str, u32, u32, u32);

    /// The least and the most of each item that 300 creatures of `kind`
    /// left, and how many of them left it.
    fn seen(kind: &CreatureKind) -> Vec<(String, u32, u32, u32)> {
        let mut draws = Draws::named(WorldSeed::chosen(3), "test");
        let mut script = CreatureLifeScript::default();
        let mut seen: Vec<(String, u32, u32, u32)> = Vec::new();
        for _ in 0..300 {
            let left = script.leaves(kind.drops, (false, false), &mut draws);
            for stack in left.ok().flatten().unwrap_or_default() {
                match seen.iter_mut().find(|line| line.0 == stack.id) {
                    Some((_, least, most, times)) => {
                        *least = stack.count.min(*least);
                        *most = stack.count.max(*most);
                        *times += 1;
                    }
                    None => seen.push((stack.id.clone(), stack.count, stack.count, 1)),
                }
            }
        }
        seen.sort();
        seen
    }

    #[test]
    fn each_kind_leaves_what_the_spec_says_as_often_as_it_says() {
        // game-mechanics/CREATURES.md, Drops and produce, Hostile creatures:
        // drops: item, least, most, percent.
        let bone = "wanderlands:item:bone";
        let table: [(&CreatureKind, &[Line]); 10] = [
            (&kinds::COW, &[("wanderlands:item:raw_beef", 1, 2, 100)]),
            (&kinds::PIG, &[("wanderlands:item:raw_pork", 1, 2, 100)]),
            (
                &kinds::CHICKEN,
                &[("wanderlands:item:raw_chicken", 1, 1, 100)],
            ),
            (
                &kinds::SHEEP,
                &[
                    ("wanderlands:item:raw_mutton", 1, 2, 100),
                    ("wanderlands:item:wool", 1, 1, 100),
                ],
            ),
            (&kinds::FISH, &[("wanderlands:item:fish", 1, 1, 100)]),
            (&kinds::WOLF, &[(bone, 1, 2, 100)]),
            (&kinds::GLOOMER, &[(bone, 1, 2, 50)]),
            (&kinds::MURKLING, &[(bone, 1, 1, 25)]),
            (
                &kinds::ARCHER,
                &[(bone, 1, 1, 25), ("wanderlands:item:string", 1, 2, 50)],
            ),
            (&kinds::CACKLER, &[(bone, 1, 2, 50)]),
        ];
        for (kind, expected) in table {
            let seen = seen(kind);
            assert_eq!(seen.len(), expected.len(), "{}: {seen:?}", kind.id);
            for ((item, least, most, times), wanted) in seen.iter().zip(expected) {
                assert_eq!(
                    (item.as_str(), *least, *most),
                    (wanted.0, wanted.1, wanted.2)
                );
                let percent = times / 3;
                assert!(
                    percent.abs_diff(wanted.3) <= if wanted.3 == 100 { 0 } else { 10 },
                    "{} leaves {item} {percent} times in 100",
                    kind.id
                );
            }
        }
    }

    /// The items lying in the meadow after a cow, `young` or grown, died in it
    /// and `ticks` ticks passed.
    fn left_by_a_cow(young: bool, ticks: u32) -> Vec<(String, Vec3)> {
        left_by(
            &kinds::COW,
            young,
            (Health::of(0.0), Burning::default()),
            ticks,
        )
    }

    /// The items lying in the meadow after `ticks` ticks of a creature of
    /// `kind` with this health and burning.
    fn left_by(
        kind: &CreatureKind,
        young: bool,
        state: (Health, Burning),
        ticks: u32,
    ) -> Vec<(String, Vec3)> {
        let mut app = app_in_the_meadow();
        app.insert_resource(CreatureDraws::of(WorldSeed::chosen(7)));
        // A place that is not settled, so that no other creature appears.
        app.world_mut().resource_mut::<Meadow>().loaded = 16;
        let feet = Vec3::new(2.5, 65.0, 0.5);
        app.world_mut()
            .spawn(creature(kind, young, feet, 0.0))
            .insert(state);
        for _ in 0..ticks {
            app.update();
        }
        if ticks > 40 {
            assert_eq!(creatures(&mut app), 0);
        }
        let meadow = app.world().resource::<Meadow>();
        (meadow.lying_items().iter())
            .map(|item| (item.stack.id.clone(), item.position))
            .collect()
    }

    #[test]
    fn the_drops_lie_where_the_creature_died_once_it_has_faded_away() {
        // specification/MOBS.md, Health and death; game-mechanics/CREATURES.md,
        // Hurt and death.
        assert_eq!(left_by_a_cow(false, 40), [], "it is still seen");
        let beef = (RAW_BEEF_ID.to_owned(), Vec3::new(2.5, 65.0, 0.5));
        assert_eq!(left_by_a_cow(false, 60), [beef], "once, as one stack");
    }

    #[test]
    fn a_creature_that_dies_burning_leaves_its_meat_cooked() {
        // specification/FIRE.md, Fire, the player and creatures. The last hit
        // of the burning takes its last point.
        let burning = (Health::of(1.0), Burning::saved(20));
        let table: [(&CreatureKind, &[&str]); 5] = [
            (&kinds::COW, &["wanderlands:item:cooked_beef"]),
            (&kinds::PIG, &["wanderlands:item:cooked_pork"]),
            (&kinds::CHICKEN, &["wanderlands:item:cooked_chicken"]),
            (
                &kinds::SHEEP,
                &["wanderlands:item:cooked_mutton", "wanderlands:item:wool"],
            ),
            (&kinds::FISH, &["wanderlands:item:cooked_fish"]),
        ];
        for (kind, expected) in table {
            let left = left_by(kind, false, burning, 80);
            let left: Vec<_> = left.iter().map(|(item, _)| item.as_str()).collect();
            assert_eq!(left, expected, "{}", kind.id);
        }
    }

    #[test]
    fn a_young_creature_leaves_nothing() {
        // specification/MOBS.md, Young creatures.
        assert_eq!(left_by_a_cow(true, 60), []);
    }
}

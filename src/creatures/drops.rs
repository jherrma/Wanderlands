//! What a creature leaves when it dies (`specification/MOBS.md`, What
//! creatures drop; `game-mechanics/CREATURES.md`, Drops and produce, Hostile
//! creatures: drops): items lying where it died, once it has faded away. The
//! drops are the same whatever killed it. A young creature leaves nothing, and
//! neither does one that vanishes ([`super::vanishing`]), as that is no death.
//!
//! Not here yet: the leather of the cow and the saddle of the horse, which are
//! no items yet (issue #1086). Every sheep has its wool on, as nothing shears
//! one yet.

use bevy::prelude::*;

use super::body::CreatureBody;
use super::draws::{CreatureDraws, Draws};
use super::ground::CreatureWorld;
use super::health::Dying;
use super::{Creature, kinds};
use crate::crafting::recipes::{BONE_ID, WOOL_ID};
use crate::food::{FISH_ID, RAW_BEEF_ID, RAW_CHICKEN_ID, RAW_MUTTON_ID, RAW_PORK_ID};
use crate::items::materials::STRING_ID;
use crate::items::stack::ItemStack;

/// One line of what a kind drops, rolled on its own.
struct Drop {
    item: &'static str,
    /// How likely it is, in percent.
    chance: u32,
    /// The least and the most of it, each count between them equally likely.
    count: (u32, u32),
}

const fn some(item: &'static str, chance: u32, count: (u32, u32)) -> Drop {
    Drop {
        item,
        chance,
        count,
    }
}

const fn always(item: &'static str, count: (u32, u32)) -> Drop {
    some(item, 100, count)
}

/// What a grown creature of the kind with this full id drops.
fn drops_of(kind: &str) -> &'static [Drop] {
    const COW: &[Drop] = &[always(RAW_BEEF_ID, (1, 2))];
    const PIG: &[Drop] = &[always(RAW_PORK_ID, (1, 2))];
    const CHICKEN: &[Drop] = &[always(RAW_CHICKEN_ID, (1, 1))];
    const SHEEP: &[Drop] = &[always(RAW_MUTTON_ID, (1, 2)), always(WOOL_ID, (1, 1))];
    const FISH: &[Drop] = &[always(FISH_ID, (1, 1))];
    const WOLF: &[Drop] = &[always(BONE_ID, (1, 2))];
    const GLOOMER: &[Drop] = &[some(BONE_ID, 50, (1, 2))];
    const MURKLING: &[Drop] = &[some(BONE_ID, 25, (1, 1))];
    const ARCHER: &[Drop] = &[some(BONE_ID, 25, (1, 1)), some(STRING_ID, 50, (1, 2))];
    const CACKLER: &[Drop] = &[some(BONE_ID, 50, (1, 2))];
    [
        (kinds::COW.id, COW),
        (kinds::PIG.id, PIG),
        (kinds::CHICKEN.id, CHICKEN),
        (kinds::SHEEP.id, SHEEP),
        (kinds::FISH.id, FISH),
        (kinds::WOLF.id, WOLF),
        (kinds::GLOOMER.id, GLOOMER),
        (kinds::MURKLING.id, MURKLING),
        (kinds::ARCHER.id, ARCHER),
        (kinds::CACKLER.id, CACKLER),
    ]
    .into_iter()
    .find_map(|(id, drops)| (id == kind).then_some(drops))
    .unwrap_or_default()
}

/// What `creature` leaves this time.
fn rolled(creature: &Creature, draws: &mut Draws) -> Vec<ItemStack> {
    if creature.young {
        return Vec::new();
    }
    drops_of(creature.kind)
        .iter()
        .filter_map(|drop| {
            if draws.below(100) >= drop.chance {
                return None;
            }
            Some(ItemStack::new(drop.item, draws.between(drop.count)))
        })
        .collect()
}

/// Every creature that has faded away after its death leaves its drops where
/// it lies.
pub(super) fn leave_drops<W: CreatureWorld>(
    mut world: ResMut<W>,
    draws: Option<ResMut<CreatureDraws>>,
    dying: Query<(&Creature, &CreatureBody, &Dying)>,
) {
    let Some(mut draws) = draws else { return };
    for (creature, body, dying) in &dying {
        if !dying.is_over() {
            continue;
        }
        for stack in rolled(creature, &mut draws.drops) {
            world.put_item(body.feet, stack, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::damage::Health;
    use crate::creatures::creature;
    use crate::creatures::tests::{Meadow, app_in_the_meadow, creatures};
    use crate::inventory::drops::ItemWorld;
    use crate::worldgen::WorldSeed;

    /// An item, the least and the most of it, and how many times in 100.
    type Line = (&'static str, u32, u32, u32);

    /// The least and the most of each item that 300 creatures of `kind`
    /// left, and how many of them left it.
    fn seen(kind: &'static str) -> Vec<(String, u32, u32, u32)> {
        let mut draws = CreatureDraws::of(WorldSeed::chosen(3)).drops;
        let mut seen: Vec<(String, u32, u32, u32)> = Vec::new();
        for _ in 0..300 {
            for stack in rolled(&Creature { kind, young: false }, &mut draws) {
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
        let table: [(_, &[Line]); 10] = [
            (kinds::COW, &[("wanderlands:item:raw_beef", 1, 2, 100)]),
            (kinds::PIG, &[("wanderlands:item:raw_pork", 1, 2, 100)]),
            (
                kinds::CHICKEN,
                &[("wanderlands:item:raw_chicken", 1, 1, 100)],
            ),
            (
                kinds::SHEEP,
                &[
                    ("wanderlands:item:raw_mutton", 1, 2, 100),
                    ("wanderlands:item:wool", 1, 1, 100),
                ],
            ),
            (kinds::FISH, &[("wanderlands:item:fish", 1, 1, 100)]),
            (kinds::WOLF, &[(bone, 1, 2, 100)]),
            (kinds::GLOOMER, &[(bone, 1, 2, 50)]),
            (kinds::MURKLING, &[(bone, 1, 1, 25)]),
            (
                kinds::ARCHER,
                &[(bone, 1, 1, 25), ("wanderlands:item:string", 1, 2, 50)],
            ),
            (kinds::CACKLER, &[(bone, 1, 2, 50)]),
        ];
        for (kind, expected) in table {
            let seen = seen(kind.id);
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
        let mut app = app_in_the_meadow();
        app.insert_resource(CreatureDraws::of(WorldSeed::chosen(7)));
        // A place that is not settled, so that no other creature appears.
        app.world_mut().resource_mut::<Meadow>().loaded = 16;
        let feet = Vec3::new(2.5, 65.0, 0.5);
        app.world_mut()
            .spawn(creature(&kinds::COW, young, feet, 0.0))
            .insert(Health::of(0.0));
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
    fn a_young_creature_leaves_nothing() {
        // specification/MOBS.md, Young creatures.
        assert_eq!(left_by_a_cow(true, 60), []);
    }
}

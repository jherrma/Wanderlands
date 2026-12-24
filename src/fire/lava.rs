//! Lava starts fires (`specification/FLUIDS.md`, Lava and fire;
//! `game-mechanics/FIRE.md`, Fire: starting). When it tries and how likely a
//! place catches fire is in the script `data/scripts/core/fire.lua`.

use bevy::prelude::*;

use super::{Done, FIRE_ID, FireWorld, Fires, draws, touches_flammable};
use crate::scripting::ScriptError;
use crate::scripting::fire::FireScript;

/// The 3 by 1 by 3 places above the lava at `pos` where it can start a
/// fire: the place directly above it and the 8 around that one. The world
/// leaves out lava by this area ([`FireWorld::lava_places`]).
fn fire_area(pos: IVec3) -> impl Iterator<Item = IVec3> {
    (-1..=1).flat_map(move |dx| (-1..=1).map(move |dz| pos + IVec3::new(dx, 1, dz)))
}

/// One tick of the lava in `world`: once its wait is over, every lava block
/// tries to start fires. The error of a script that fails is given once; lava
/// then starts no more fires.
pub(super) fn tick(
    world: &mut impl FireWorld,
    fires: &mut Fires,
    script: &mut FireScript,
    done: &mut Done,
) -> Result<(), ScriptError> {
    let left = fires.lava_wait;
    if let Some(left) = left.filter(|&left| left > 1) {
        fires.lava_wait = Some(left - 1);
        return Ok(());
    }
    // The wait is no place's own: the corner of the world stands for it.
    let draw = draws(world.seed(), IVec3::ZERO, fires.ticks)();
    fires.lava_wait = script.lava_wait(draw)?;
    // In a world just entered lava waits first.
    if left.is_some() {
        start_fires(world, fires.ticks, script, done)?;
    }
    Ok(())
}

/// Every lava block, still or flowing, tries to start fires at the tick `now`:
/// each empty place of its area that touches a flammable block catches fire by
/// a chance of its own.
fn start_fires(
    world: &mut impl FireWorld,
    now: u64,
    script: &mut FireScript,
    done: &mut Done,
) -> Result<(), ScriptError> {
    let seed = world.seed();
    let mut lava = world.lava_places();
    // A place that caught fire asks for no further number, so the order counts.
    lava.sort_by_key(|pos| (pos.y, pos.z, pos.x));
    for pos in lava {
        let mut draw = draws(seed, pos, now);
        for place in fire_area(pos) {
            if world.holds(place)
                && world.block_id(place).is_none()
                && touches_flammable(world, place)
                && script.lava_lights(draw())? == Some(true)
            {
                done.changed |= world.put_block(place, FIRE_ID);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::super::tests::Hearth;
    use super::*;
    use crate::blocks::breaking::LAVA_ID;

    const LOG: &str = "wanderlands:block:log";
    /// A place in the middle of the player's chunk, for lava.
    const LAVA: IVec3 = IVec3::new(7, 0, 7);

    /// Lets the lava of `hearth` try once at each of `times`, with nothing
    /// else going on, so that its fires neither spread nor go out.
    fn try_at(hearth: &mut Hearth, times: std::ops::Range<u64>) {
        for now in times {
            let ran = start_fires(&mut hearth.world, now, &mut hearth.script, &mut hearth.done);
            assert_eq!(ran, Ok(()));
        }
    }

    #[test]
    fn lava_starts_fires_in_the_nine_places_one_level_above_it_and_no_others() {
        // game-mechanics/FIRE.md, Fire: starting. Logs in every other place
        // around the lava, so that each empty place touches one; then the
        // other way round.
        let mut caught = BTreeSet::new();
        for parity in [0, 1] {
            let mut hearth = Hearth::with(&[], 0);
            hearth.put(LAVA, LAVA_ID);
            for (x, y, z) in (-3..=3)
                .flat_map(|x| (-3..=4).flat_map(move |y| (-3..=3).map(move |z| (x, y, z))))
                .filter(|(x, y, z)| (x + y + z) & 1 == parity && (*x, *y, *z) != (0, 0, 0))
            {
                hearth.put(LAVA + IVec3::new(x, y, z), LOG);
            }
            try_at(&mut hearth, 0..300);
            caught.append(&mut hearth.burning());
        }
        let above = (-1..=1).flat_map(|x| (-1..=1).map(move |z| LAVA + IVec3::new(x, 1, z)));
        assert_eq!(caught, above.map(<(i32, i32, i32)>::from).collect());
    }

    #[test]
    fn lava_starts_no_fire_in_a_place_that_touches_nothing_flammable() {
        // game-mechanics/FIRE.md, Fire: starting. The log touches one corner
        // of the lava's area.
        let mut hearth = Hearth::with(&[], 0);
        hearth.put(LAVA, LAVA_ID);
        hearth.put(LAVA + IVec3::new(2, 1, 1), LOG);
        try_at(&mut hearth, 0..300);
        assert_eq!(hearth.burning(), BTreeSet::from([(8, 1, 8)]));
    }

    #[test]
    fn at_a_try_each_place_above_lava_catches_fire_with_a_chance_of_one_in_ten() {
        // game-mechanics/FIRE.md, Fire: starting.
        let mut hearth = Hearth::with(&[], 0);
        hearth.put(LAVA, LAVA_ID);
        for (x, z) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
            hearth.put(LAVA + IVec3::new(x, 2, z), LOG);
        }
        let mut caught: BTreeMap<(i32, i32, i32), u32> = BTreeMap::new();
        for now in 0..2000 {
            try_at(&mut hearth, now..now + 1);
            for place in hearth.burning() {
                *caught.entry(place).or_default() += 1;
                hearth.take(place.into());
            }
        }
        assert_eq!(caught.len(), 9);
        for (place, times) in caught {
            assert!(
                (140..=260).contains(&times),
                "{place:?}: {times} of 2000, about 200"
            );
        }
    }

    #[test]
    fn lava_tries_every_one_and_a_half_to_two_seconds_at_random_moments() {
        // game-mechanics/FIRE.md, Fire: starting. So much lava under logs that
        // some of it starts a fire at every try.
        let mut hearth = Hearth::with(&[], 0);
        for (x, z) in (1..=14).flat_map(|x| (1..=14).map(move |z| (x, z))) {
            hearth.put(IVec3::new(x, 0, z), LAVA_ID);
            hearth.put(IVec3::new(x, 2, z), LOG);
        }
        let mut tries = Vec::new();
        for now in 0..4000 {
            hearth.run(1);
            let fires = hearth.burning();
            if !fires.is_empty() {
                tries.push(now);
            }
            for place in fires {
                hearth.take(place.into());
            }
        }
        let waits: BTreeSet<i32> = tries.windows(2).map(|two| two[1] - two[0]).collect();
        let within = waits.iter().all(|wait| (30..=40).contains(wait));
        assert!(within, "{waits:?}");
        assert!(waits.len() > 5, "at no fixed beat: {waits:?}");
    }
}

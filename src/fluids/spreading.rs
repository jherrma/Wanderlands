//! How a fluid takes its level and spreads, the same for water and lava: which places are asked
//! about, in which order. What comes of it is in the rules of the fluid ([`FluidRules`]), which a
//! script gives.

use bevy::math::IVec3;

use crate::blocks::breaking::drop_stacks;
use crate::scripting::fluids::{Below, Enters, FluidRules, Goes};

use super::water::{FALLING, STILL};
use super::{FluidWorld, SIDES, is_fluid, place_draw};

/// The level of the fluid at `pos`; a fluid with no level is still.
pub(super) fn level_at(world: &(impl FluidWorld + ?Sized), pos: IVec3) -> u8 {
    world.fluid_level(pos).unwrap_or(STILL)
}

/// Whether the block at `pos` is the fluid of `rules`.
fn is_same(world: &(impl FluidWorld + ?Sized), pos: IVec3, rules: &FluidRules) -> bool {
    world.block_id(pos) == Some(rules.id)
}

/// What the fluid at `pos` has below it.
fn below(world: &(impl FluidWorld + ?Sized), pos: IVec3, rules: &FluidRules) -> Below {
    let below = pos - IVec3::Y;
    match world.block_id(below) {
        Some(id) if id == rules.id => match level_at(world, below) {
            STILL => Below::Still,
            FALLING => Below::Falling,
            _ => Below::Flowing,
        },
        Some(id) if is_fluid(id) => Below::Other,
        _ if !world.holds(below) => Below::Outside,
        id if rules.enters(id) == Enters::Stop => Below::Blocked,
        _ => Below::Open,
    }
}

/// The level that the flowing fluid at `pos`, of `level`, has from now on. `None` where it dries
/// up.
fn fed_level(
    world: &(impl FluidWorld + ?Sized),
    pos: IVec3,
    level: u8,
    rules: &FluidRules,
) -> Option<u8> {
    let beside = || SIDES.iter().map(|&side| pos + side);
    if rules.ever_turns_still() {
        let still = |&from: &IVec3| is_same(world, from, rules) && level_at(world, from) == STILL;
        if rules.turns_still(beside().filter(still).count(), below(world, pos, rules)) {
            return Some(STILL);
        }
    }
    if is_same(world, pos + IVec3::Y, rules) {
        return rules.level_fed(level, true, None);
    }
    let lowest = beside()
        .filter(|&from| {
            is_same(world, from, rules) && rules.goes(below(world, from, rules)) == Goes::Sides
        })
        .filter_map(|from| rules.level_beside(level_at(world, from)))
        .min();
    rules.level_fed(level, false, lowest)
}

/// The fluid at `pos` takes the level that feeds it, or dries up. Returns its level from now on,
/// `None` where it is gone, and whether a block changed.
pub(super) fn take_level(
    world: &mut (impl FluidWorld + ?Sized),
    pos: IVec3,
    rules: &FluidRules,
) -> (Option<u8>, bool) {
    let level = level_at(world, pos);
    if level == STILL {
        return (Some(level), false);
    }
    let fed = fed_level(world, pos, level, rules);
    let changed = fed != Some(level) && world.replace(pos, fed.map(|_| rules.id), fed);
    (fed, changed)
}

/// The fluid comes to `pos` with `level`. A block that it sweeps away drops the same as when the
/// player breaks it by hand (`specification/FLUIDS.md`), so a crop gives what its growth stage
/// gives. Returns whether the fluid was put there.
fn flow_into(
    world: &mut (impl FluidWorld + ?Sized),
    pos: IVec3,
    level: u8,
    rules: &FluidRules,
    now: u64,
) -> bool {
    if let Some(id) = world.block_id(pos)
        && rules.enters(Some(id)) == Enters::Sweep
    {
        for stack in drop_stacks(id, &world.block_states(pos), None, place_draw(now, pos)) {
            world.drop_item(pos, stack);
        }
    }
    world.replace(pos, Some(rules.id), Some(level))
}

/// The fluid at `pos`, of `level`, spreads at the tick `now`: into the place below it, or to every
/// side that it can enter. Returns whether a block changed.
pub(super) fn spread(
    world: &mut (impl FluidWorld + ?Sized),
    pos: IVec3,
    level: u8,
    rules: &FluidRules,
    now: u64,
) -> bool {
    match rules.goes(below(world, pos, rules)) {
        Goes::Nowhere => false,
        Goes::Down => flow_into(world, pos - IVec3::Y, FALLING, rules, now),
        Goes::Sides => {
            let Some(next) = rules.level_beside(level) else {
                return false;
            };
            let mut changed = false;
            for side in SIDES {
                let to = pos + side;
                if world.holds(to) && rules.enters(world.block_id(to)) != Enters::Stop {
                    changed |= flow_into(world, to, next, rules, now);
                }
            }
            changed
        }
    }
}

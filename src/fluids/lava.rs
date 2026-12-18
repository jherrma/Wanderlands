//! Still lava and flowing lava: how lava spreads, dries up, meets water and
//! starts fires (`specification/FLUIDS.md`, Lava; `game-mechanics/FLUIDS.md`,
//! Lava; `game-mechanics/FIRE.md`, Fire: starting).
//!
//! Every lava block has a level. Still lava is level 0; flowing lava that
//! spreads to the side has one step more for each block it travelled, and
//! lava that falls straight down has the falling level, whatever its
//! distance. Flowing lava keeps the level its neighbours feed it: lava above
//! it, or lava beside it that spreads to the side. When nothing feeds it,
//! its level grows from one update to the next until it is gone, so it dries
//! up step by step and leaves air.
//!
//! Lava moves only where something changed: a place that changes wakes the
//! lava at it and next to it. Woken lava first meets the water next to it at
//! once, then spreads one pace later. A place lava spreads to changes too,
//! so the next block follows one pace after that: lava moves one block per
//! pace, never fills a space at once, and a freshly made world, where no
//! place changed, stays at rest.

use std::collections::BTreeMap;

use bevy::math::IVec3;
use bevy::prelude::Resource;

use crate::blocks::breaking::{LAVA_ID, WATER_ID};
use crate::blocks::kinds::obsidian::OBSIDIAN_ID;
use crate::blocks::kinds::plants::placing_replaces;
use crate::blocks::kinds::stone::{COBBLESTONE_ID, STONE_ID};
use crate::fire::{FIRE_ID, is_flammable};

use super::FluidWorld;

/// The level of still lava (`game-mechanics/FLUIDS.md`, Lava).
pub const STILL: u8 = 0;

/// The level of lava that falls straight down. Lava spreads by the rules of
/// water (`specification/FLUIDS.md`, How lava spreads), so it is the falling
/// level of water (`game-mechanics/FLUIDS.md`, Water).
pub const FALLING: u8 = 8;

/// How far and how fast lava spreads in one world
/// (`game-mechanics/FLUIDS.md`, Lava: Spreading).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LavaRules {
    /// How many blocks to the side lava reaches on flat ground from the
    /// still lava that feeds it.
    pub reach: u8,
    /// Ticks lava takes to spread by one block.
    pub ticks_per_block: u32,
    /// How much the level grows for each block lava travels to the side.
    pub step: u8,
}

impl LavaRules {
    /// The surface world, the only world of the MVP: 3 blocks, one block
    /// every 30 ticks, levels 2, 4 and 6.
    pub const SURFACE: LavaRules = LavaRules {
        reach: 3,
        ticks_per_block: 30,
        step: 2,
    };

    /// The hot underworld (not in the MVP): 7 blocks, one block every 10
    /// ticks. The game spec gives no levels for it; with 7 blocks below the
    /// falling level, the level grows by 1 for each block.
    pub const HOT_UNDERWORLD: LavaRules = LavaRules {
        reach: 7,
        ticks_per_block: 10,
        step: 1,
    };

    /// The world of floating islands (not in the MVP): as the surface world.
    pub const FLOATING_ISLANDS: LavaRules = LavaRules::SURFACE;

    /// The level of flowing lava `reach` blocks from its still lava: the
    /// highest level flowing lava on flat ground can have.
    fn last_level(self) -> u8 {
        self.reach.saturating_mul(self.step).min(FALLING - 1)
    }

    /// The level of lava one block to the side of lava of level `level`, if
    /// lava still reaches that far. Lava that fell counts as fed anew.
    fn next_level(self, level: u8) -> Option<u8> {
        let from = if level == FALLING { STILL } else { level };
        let next = from.saturating_add(self.step.max(1));
        (next <= self.last_level()).then_some(next)
    }
}

/// How often each lava block tries to start a fire, in ticks. Placeholder:
/// the game spec leaves it open (`game-mechanics/FIRE.md`, Fire: open
/// numbers); one try per pace of surface lava.
pub const FIRE_TRY_TICKS: u64 = 30;

/// The four places beside a place, in a fixed order.
const SIDES: [IVec3; 4] = [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z];

/// The six places next to a place.
const NEIGHBOURS: [IVec3; 6] = [
    IVec3::X,
    IVec3::NEG_X,
    IVec3::Y,
    IVec3::NEG_Y,
    IVec3::Z,
    IVec3::NEG_Z,
];

/// How many rounds of reacting to changes one tick allows at most, so that a
/// world that keeps changing cannot hold up a tick.
const MOST_ROUNDS: usize = 64;

/// The lava that waits to spread, and the game tick it waits for.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct Lava {
    /// The ticks counted so far.
    now: u64,
    /// Each lava place that is due to update, with the tick it is due at.
    due: BTreeMap<(i32, i32, i32), u64>,
}

impl Lava {
    /// Each place whose lava is still spreading, with the ticks left until
    /// it spreads, for a save (`specification/FLUIDS.md`, Water and the
    /// world: what is still spreading goes on after loading).
    pub fn spreading(&self) -> Vec<(IVec3, u32)> {
        self.due
            .iter()
            .map(|(&pos, &at)| {
                let left = at.saturating_sub(self.now);
                (IVec3::from(pos), u32::try_from(left).unwrap_or(u32::MAX))
            })
            .collect()
    }

    /// Lava that goes on spreading where a save left it: each place spreads
    /// once its ticks left are over.
    pub fn resume(spreading: &[(IVec3, u32)]) -> Self {
        Self {
            now: 0,
            due: spreading
                .iter()
                .map(|&(pos, left)| (pos.into(), u64::from(left)))
                .collect(),
        }
    }

    /// Wakes the lava at `pos`: it updates `pace` ticks from now, or earlier
    /// if it already waits for an earlier tick.
    fn wake(&mut self, pos: IVec3, pace: u32) {
        let at = self.now + u64::from(pace);
        self.due
            .entry(pos.into())
            .and_modify(|due| *due = (*due).min(at))
            .or_insert(at);
    }

    /// Reacts to the places that changed until no change is left: lava at
    /// or next to one meets the water next to it at once, and is woken to
    /// spread. Returns whether a block changed.
    fn notice(&mut self, world: &mut (impl FluidWorld + ?Sized), rules: LavaRules) -> bool {
        let mut changed = false;
        for _ in 0..MOST_ROUNDS {
            let changes = world.take_fluid_changes();
            if changes.is_empty() {
                break;
            }
            changed |= self.react(world, &changes, rules);
        }
        changed
    }

    /// Reacts to the places in `changes`: lava at or next to one meets the
    /// water next to it at once, and is woken to spread. Returns whether a
    /// block changed.
    pub(super) fn react(
        &mut self,
        world: &mut (impl FluidWorld + ?Sized),
        changes: &[IVec3],
        rules: LavaRules,
    ) -> bool {
        let mut changed = false;
        let mut near = std::collections::BTreeSet::new();
        for &pos in changes {
            near.insert(<(i32, i32, i32)>::from(pos));
            for offset in NEIGHBOURS {
                near.insert((pos + offset).into());
            }
        }
        for pos in near.into_iter().map(IVec3::from) {
            if !is_lava(world, pos) {
                continue;
            }
            if meet_water(world, pos) {
                changed = true;
            } else {
                self.wake(pos, rules.ticks_per_block);
            }
        }
        changed
    }

    /// Counts one more game tick.
    pub(super) fn advance(&mut self) {
        self.now += 1;
    }

    /// Updates the lava due this tick. Returns whether a block changed.
    pub(super) fn run_due(
        &mut self,
        world: &mut (impl FluidWorld + ?Sized),
        rules: LavaRules,
    ) -> bool {
        let now = self.now;
        let due: Vec<IVec3> = self
            .due
            .iter()
            .filter(|&(_, &at)| at <= now)
            .map(|(&pos, _)| IVec3::from(pos))
            .collect();
        let mut changed = false;
        for pos in due {
            self.due.remove(&pos.into());
            changed |= update(world, pos, rules);
        }
        changed
    }

    /// Lets every lava block try to start a fire, when this tick is one of
    /// its tries. Returns whether a fire started.
    pub(super) fn try_fires(&self, world: &mut (impl FluidWorld + ?Sized)) -> bool {
        self.now.is_multiple_of(FIRE_TRY_TICKS) && start_fires(world, self.now)
    }
}

/// Whether the block at `pos` is lava.
fn is_lava(world: &(impl FluidWorld + ?Sized), pos: IVec3) -> bool {
    world.block_id(pos) == Some(LAVA_ID)
}

/// Whether the block at `pos` is water, still or flowing.
fn is_water(world: &(impl FluidWorld + ?Sized), pos: IVec3) -> bool {
    world.block_id(pos) == Some(WATER_ID)
}

/// The level of the lava at `pos`; lava with no level is still.
fn level_at(world: &(impl FluidWorld + ?Sized), pos: IVec3) -> u8 {
    world.fluid_level(pos).unwrap_or(STILL)
}

/// Whether lava can spread into `pos`: a place of the world that holds air
/// or a replaceable block (`specification/FLUIDS.md`, How lava spreads).
/// Glass, panes, obsidian and every other block stop it.
fn is_open(world: &(impl FluidWorld + ?Sized), pos: IVec3) -> bool {
    world.holds(pos) && world.block_id(pos).is_none_or(placing_replaces)
}

/// Whether the lava at `pos` flows down: the place below it is open, or holds
/// flowing lava it can fall into. Lava that flows down does not spread to
/// the sides (`specification/FLUIDS.md`, How water spreads).
fn flows_down(world: &(impl FluidWorld + ?Sized), pos: IVec3) -> bool {
    let below = pos - IVec3::Y;
    is_open(world, below) || (is_lava(world, below) && level_at(world, below) != STILL)
}

/// Lava and water meeting (`game-mechanics/FLUIDS.md`, Lava and water
/// meeting): still lava with water on its top or on one of its sides turns
/// into obsidian, flowing lava with water beside it into cobblestone.
/// Returns whether the lava at `pos` turned into a block.
fn meet_water(world: &mut (impl FluidWorld + ?Sized), pos: IVec3) -> bool {
    let beside = SIDES.iter().any(|&side| is_water(world, pos + side));
    let block = if level_at(world, pos) == STILL {
        (beside || is_water(world, pos + IVec3::Y)).then_some(OBSIDIAN_ID)
    } else {
        beside.then_some(COBBLESTONE_ID)
    };
    block.is_some_and(|block| world.replace(pos, Some(block), None))
}

/// The level that feeds the flowing lava at `pos`: the falling level under
/// lava, otherwise one step more than the lowest lava beside it that spreads
/// to the side. `None` when nothing feeds it.
fn fed_level(world: &(impl FluidWorld + ?Sized), pos: IVec3, rules: LavaRules) -> Option<u8> {
    if is_lava(world, pos + IVec3::Y) {
        return Some(FALLING);
    }
    SIDES
        .iter()
        .map(|&side| pos + side)
        .filter(|&from| is_lava(world, from) && !flows_down(world, from))
        .filter_map(|from| rules.next_level(level_at(world, from)))
        .min()
}

/// Puts lava of `level` at `pos`. Returns whether it was put there.
fn put_lava(world: &mut (impl FluidWorld + ?Sized), pos: IVec3, level: u8) -> bool {
    world.replace(pos, Some(LAVA_ID), Some(level))
}

/// One update of the lava at `pos`: it meets water, flowing lava takes the
/// level that feeds it or dries up, and the lava spreads down, or to the
/// sides where it cannot flow down. Returns whether a block changed.
fn update(world: &mut (impl FluidWorld + ?Sized), pos: IVec3, rules: LavaRules) -> bool {
    if !is_lava(world, pos) {
        return false;
    }
    if meet_water(world, pos) {
        return true;
    }
    let mut changed = false;
    let mut level = level_at(world, pos);
    if level != STILL {
        match fed_level(world, pos, rules) {
            None => return world.replace(pos, None, None),
            Some(fed) if fed != level => {
                changed |= put_lava(world, pos, fed);
                level = fed;
            }
            Some(_) => {}
        }
    }
    changed | spread(world, pos, level, rules)
}

/// The lava at `pos`, of `level`, spreads: down first, into an open place
/// or flowing lava below it, and to every open side where it cannot flow
/// down, evenly. Flowing lava that flows down onto water turns the water
/// into stone. Returns whether a block changed.
fn spread(world: &mut (impl FluidWorld + ?Sized), pos: IVec3, level: u8, rules: LavaRules) -> bool {
    let mut changed = false;
    let below = pos - IVec3::Y;
    if level != STILL && is_water(world, below) {
        changed |= world.replace(below, Some(STONE_ID), None);
    }
    if is_open(world, below)
        || (is_lava(world, below) && !matches!(level_at(world, below), STILL | FALLING))
    {
        changed |= put_lava(world, below, FALLING);
    }
    if flows_down(world, pos) {
        return changed;
    }
    let Some(next) = rules.next_level(level) else {
        return changed;
    };
    for side in SIDES {
        if is_open(world, pos + side) {
            changed |= put_lava(world, pos + side, next);
        }
    }
    changed
}

/// A number from 0 up that depends only on the tick and the place: the
/// seeded generator of the fires lava starts (splitmix64), the same on every
/// platform.
fn fire_draw(now: u64, pos: IVec3) -> u64 {
    let place = (u64::from(pos.x as u32) << 32 | u64::from(pos.z as u32))
        ^ u64::from(pos.y as u32).rotate_left(17);
    let mut z = now
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(place)
        .wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The 3 by 1 by 3 places above the lava at `pos` where it can start a
/// fire: the place directly above it and the 8 around that one
/// (`game-mechanics/FIRE.md`, Fire: starting).
pub fn fire_area(pos: IVec3) -> [IVec3; 9] {
    let mut area = [IVec3::ZERO; 9];
    let mut i = 0;
    for dx in -1..=1 {
        for dz in -1..=1 {
            area[i] = pos + IVec3::new(dx, 1, dz);
            i += 1;
        }
    }
    area
}

/// Whether a fire can start at `pos`: an empty place of the world that
/// touches a flammable block (`specification/FIRE.md`, How fire starts).
fn can_catch_fire(world: &(impl FluidWorld + ?Sized), pos: IVec3) -> bool {
    world.holds(pos)
        && world.block_id(pos).is_none()
        && NEIGHBOURS
            .iter()
            .any(|&n| world.block_id(pos + n).is_some_and(is_flammable))
}

/// Each lava block, still or flowing, tries to start a fire: it picks one
/// place of its fire area, which catches fire if it can. Returns whether a
/// fire started.
fn start_fires(world: &mut (impl FluidWorld + ?Sized), now: u64) -> bool {
    let mut places = world.fluid_places();
    places.sort_by_key(|pos| (pos.y, pos.z, pos.x));
    let mut started = false;
    for pos in places {
        if !is_lava(world, pos) {
            continue;
        }
        let area = fire_area(pos);
        let pick = (fire_draw(now, pos) % area.len() as u64) as usize;
        let place = area[pick];
        if can_catch_fire(world, place) {
            started |= world.replace(place, Some(FIRE_ID), None);
        }
    }
    started
}

/// One game tick of lava in `world`: lava next to changed places meets water
/// and wakes, the lava due this tick updates, and every lava block tries to
/// start a fire at its interval. Returns whether a block changed.
/// The game runs lava together with water (`super::tick`).
pub fn tick(world: &mut (impl FluidWorld + ?Sized), lava: &mut Lava, rules: LavaRules) -> bool {
    lava.advance();
    let mut changed = lava.notice(world, rules);
    changed |= lava.run_due(world, rules);
    // What changed this tick wakes its lava now, so the next block follows
    // one pace after this one.
    changed |= lava.notice(world, rules);
    if lava.try_fires(world) {
        changed = true;
        lava.notice(world, rules);
    }
    changed
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashMap};

    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;
    use crate::blocks::access::BlockAccess;
    use crate::items::stack::ItemStack;

    const STONE: &str = "wanderlands:stone";
    const GLASS: &str = "wanderlands:glass";
    const PANE: &str = "wanderlands:glass_pane";
    const GRASS: &str = "wanderlands:grass";
    const LOG: &str = "wanderlands:log";

    /// The rules of the MVP's surface world.
    const RULES: LavaRules = LavaRules::SURFACE;

    /// A world of a few blocks: levels 0 to 63, x and z from -20 to 20, every
    /// place never set is air.
    #[derive(Debug, Clone, Default, PartialEq)]
    struct TestWorld {
        blocks: HashMap<IVec3, String>,
        levels: HashMap<IVec3, u8>,
        changed: BTreeSet<(i32, i32, i32)>,
    }

    impl TestWorld {
        /// A stone floor at level 0 from -20 to 20, as generation leaves it:
        /// no place changed.
        fn floor() -> Self {
            let mut world = Self::default();
            for x in -20..=20 {
                for z in -20..=20 {
                    world.blocks.insert(IVec3::new(x, 0, z), STONE.to_owned());
                }
            }
            world
        }

        /// Puts a block as world generation does: no place counts as changed.
        fn made(&mut self, pos: IVec3, id: &str, level: Option<u8>) {
            self.blocks.insert(pos, id.to_owned());
            if let Some(level) = level {
                self.levels.insert(pos, level);
            }
        }

        /// Puts a block as the player or another area does: the place changes.
        fn set(&mut self, pos: IVec3, id: Option<&str>) {
            assert!(self.replace(pos, id, None), "{pos} is in the world");
        }

        fn at(&self, pos: IVec3) -> Option<&str> {
            self.blocks.get(&pos).map(String::as_str)
        }

        /// The level of the lava at `pos`; `None` where there is no lava.
        fn lava(&self, pos: IVec3) -> Option<u8> {
            (self.at(pos) == Some(LAVA_ID)).then(|| self.levels.get(&pos).copied().unwrap_or(0))
        }

        fn count(&self, id: &str) -> usize {
            self.blocks.values().filter(|b| *b == id).count()
        }
    }

    impl BlockAccess for TestWorld {
        fn block_id(&self, pos: IVec3) -> Option<&str> {
            self.blocks.get(&pos).map(String::as_str)
        }

        fn holds(&self, pos: IVec3) -> bool {
            (0..64).contains(&pos.y) && pos.x.abs() <= 20 && pos.z.abs() <= 20
        }

        fn remove_block(&mut self, pos: IVec3) -> bool {
            self.replace(pos, None, None)
        }

        fn put_block(&mut self, pos: IVec3, id: &str) -> bool {
            !self.blocks.contains_key(&pos) && self.replace(pos, Some(id), None)
        }

        /// Lava sweeps nothing away, so nothing is dropped here.
        fn drop_item(&mut self, _pos: IVec3, _stack: ItemStack) {}
    }

    impl FluidWorld for TestWorld {
        fn fluid_level(&self, pos: IVec3) -> Option<u8> {
            self.levels.get(&pos).copied()
        }

        fn replace(&mut self, pos: IVec3, id: Option<&str>, level: Option<u8>) -> bool {
            if !self.holds(pos) {
                return false;
            }
            match id {
                Some(id) => self.blocks.insert(pos, id.to_owned()),
                None => self.blocks.remove(&pos),
            };
            match level {
                Some(level) => self.levels.insert(pos, level),
                None => self.levels.remove(&pos),
            };
            self.changed.insert(pos.into());
            true
        }

        fn fluid_places(&self) -> Vec<IVec3> {
            self.levels.keys().copied().collect()
        }

        fn take_fluid_changes(&mut self) -> Vec<IVec3> {
            std::mem::take(&mut self.changed)
                .into_iter()
                .map(IVec3::from)
                .collect()
        }
    }

    /// Runs `ticks` ticks of lava.
    fn run(world: &mut TestWorld, lava: &mut Lava, ticks: u32) {
        for _ in 0..ticks {
            tick(world, lava, RULES);
        }
    }

    /// Still lava put at `pos` on the floor, as if poured there: the place
    /// changes, so the lava wakes.
    fn poured(pos: IVec3) -> TestWorld {
        let mut world = TestWorld::floor();
        assert!(world.replace(pos, Some(LAVA_ID), Some(STILL)));
        world
    }

    /// Enough ticks for surface lava to settle in these small worlds.
    const SETTLE: u32 = 30 * 30;

    #[test]
    fn on_flat_ground_flowing_lava_stops_three_blocks_from_its_still_lava() {
        // game-mechanics/FLUIDS.md, Lava: up to 3 blocks in the surface world;
        // specification/FLUIDS.md: evenly to every side.
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        let mut lava = Lava::default();
        run(&mut world, &mut lava, SETTLE);
        for side in SIDES {
            for distance in 1..=3 {
                let pos = source + side * distance;
                assert!(
                    world.lava(pos).is_some(),
                    "lava {distance} blocks along {side}"
                );
            }
            assert_eq!(
                world.at(source + side * 4),
                None,
                "air 4 blocks along {side}"
            );
        }
    }

    #[test]
    fn the_level_of_flowing_lava_grows_by_two_for_each_block() {
        // game-mechanics/FLUIDS.md, Lava: still 0, then 2, 4 and 6.
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        let mut lava = Lava::default();
        run(&mut world, &mut lava, SETTLE);
        let line: Vec<Option<u8>> = (0..=3).map(|x| world.lava(source + IVec3::X * x)).collect();
        assert_eq!(line, vec![Some(0), Some(2), Some(4), Some(6)]);
    }

    #[test]
    fn flowing_lava_advances_one_block_every_thirty_ticks() {
        // game-mechanics/FLUIDS.md, Lava: one block every 30 ticks (1.5 s).
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        let mut lava = Lava::default();
        let mut reached = [None; 3];
        for t in 1..=200u32 {
            tick(&mut world, &mut lava, RULES);
            for (i, slot) in reached.iter_mut().enumerate() {
                let pos = source + IVec3::X * (i as i32 + 1);
                if slot.is_none() && world.lava(pos).is_some() {
                    *slot = Some(t);
                }
            }
        }
        // The pour is noticed at the first tick; each block follows the one
        // before it 30 ticks later.
        assert_eq!(reached, [Some(1 + 30), Some(1 + 60), Some(1 + 90)]);
    }

    #[test]
    fn lava_that_reaches_a_drop_falls_and_spreads_again_at_the_bottom() {
        // specification/FLUIDS.md, How lava spreads: a fall resets the
        // distance. A ledge at level 5 for x up to 1; below it, the floor.
        let mut world = TestWorld::floor();
        for x in -20..=1 {
            for y in 1..=5 {
                for z in -20..=20 {
                    world.made(IVec3::new(x, y, z), STONE, None);
                }
            }
        }
        let source = IVec3::new(0, 6, 0);
        assert!(world.replace(source, Some(LAVA_ID), Some(STILL)));
        let mut lava = Lava::default();
        run(&mut world, &mut lava, SETTLE);
        assert_eq!(world.lava(IVec3::new(2, 6, 0)), Some(4), "over the edge");
        for y in 1..=5 {
            assert_eq!(
                world.lava(IVec3::new(2, y, 0)),
                Some(FALLING),
                "falls at {y}"
            );
        }
        for x in 3..=5 {
            assert!(
                world.lava(IVec3::new(x, 1, 0)).is_some(),
                "spreads again at the bottom, x {x}"
            );
        }
        assert_eq!(
            world.at(IVec3::new(6, 1, 0)),
            None,
            "3 blocks from the fall"
        );
    }

    #[test]
    fn flowing_lava_never_becomes_still_lava() {
        // specification/FLUIDS.md, How lava spreads: in any arrangement. Two
        // still lava blocks with one place between them on flat ground, the
        // arrangement in which water makes new still water, and a pool.
        let mut world = TestWorld::floor();
        let sources = [
            IVec3::new(-1, 1, 0),
            IVec3::new(1, 1, 0),
            IVec3::new(5, 1, 5),
            IVec3::new(6, 1, 5),
            IVec3::new(5, 1, 6),
        ];
        for pos in sources {
            assert!(world.replace(pos, Some(LAVA_ID), Some(STILL)));
        }
        let mut lava = Lava::default();
        run(&mut world, &mut lava, SETTLE);
        assert_eq!(world.lava(IVec3::new(0, 1, 0)), Some(2), "between the two");
        assert_eq!(
            world.lava(IVec3::new(6, 1, 6)),
            Some(2),
            "in the pool's corner"
        );
        let still: Vec<IVec3> = world
            .blocks
            .keys()
            .copied()
            .filter(|&pos| world.lava(pos) == Some(STILL))
            .collect();
        assert_eq!(still.len(), sources.len(), "only the poured lava is still");
    }

    #[test]
    fn when_its_still_lava_turns_into_obsidian_the_flowing_lava_dries_up_step_by_step() {
        // specification/FLUIDS.md, How lava spreads: unfed lava dries up
        // step by step and leaves air. Water on top of the still lava turns
        // it into obsidian (game-mechanics/FLUIDS.md, Lava and water meeting).
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        let mut lava = Lava::default();
        run(&mut world, &mut lava, SETTLE);
        let flowing = world.count(LAVA_ID) - 1;
        assert_eq!(flowing, 24, "settled: the diamond of 3 blocks");
        world.set(source + IVec3::Y, Some(WATER_ID));
        tick(&mut world, &mut lava, RULES);
        assert_eq!(world.at(source), Some(OBSIDIAN_ID));
        assert_eq!(world.count(LAVA_ID), flowing, "not gone at once");
        let mut left = Vec::new();
        for _ in 0..SETTLE {
            tick(&mut world, &mut lava, RULES);
            left.push(world.count(LAVA_ID));
        }
        assert_eq!(world.count(LAVA_ID), 0, "dried up");
        let steps: BTreeSet<usize> = left.iter().copied().collect();
        assert!(steps.len() > 2, "it went in several steps: {steps:?}");
        assert_eq!(world.count(OBSIDIAN_ID), 1, "only the obsidian is left");
        assert_eq!(world.at(source + IVec3::X), None, "air where it flowed");
    }

    #[test]
    fn lava_never_enters_glass_a_pane_or_obsidian_and_leaves_them_unchanged() {
        // specification/FLUIDS.md, Lava and other blocks.
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        let walls = [
            (IVec3::new(1, 1, 0), GLASS),
            (IVec3::new(-1, 1, 0), PANE),
            (IVec3::new(0, 1, 1), OBSIDIAN_ID),
            (IVec3::new(0, 1, -1), GLASS),
        ];
        for (pos, id) in walls {
            world.made(pos, id, None);
        }
        let mut lava = Lava::default();
        run(&mut world, &mut lava, SETTLE);
        for (pos, id) in walls {
            assert_eq!(world.at(pos), Some(id), "{id} at {pos}");
        }
        assert_eq!(world.count(LAVA_ID), 1, "the lava had no way out");
    }

    #[test]
    fn lava_spreads_into_a_replaceable_block() {
        // specification/FLUIDS.md, How lava spreads: air or a replaceable block.
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        let grass = source + IVec3::X;
        world.made(grass, GRASS, None);
        let mut lava = Lava::default();
        run(&mut world, &mut lava, SETTLE);
        assert_eq!(world.lava(grass), Some(2));
    }

    #[test]
    fn a_freshly_made_world_stays_at_rest() {
        // specification/FLUIDS.md, Water and the world, which lava follows:
        // nothing flows until a block next to it changes.
        let mut world = TestWorld::floor();
        let source = IVec3::new(0, 1, 0);
        world.made(source, LAVA_ID, Some(STILL));
        let before = world.clone();
        let mut lava = Lava::default();
        run(&mut world, &mut lava, 200);
        assert_eq!(world, before, "nothing moved");
        // Breaking the block next to it wakes it.
        world.made(source + IVec3::X, STONE, None);
        world.set(source + IVec3::X, None);
        // Noticed at the next tick, spread 30 ticks later.
        run(&mut world, &mut lava, 1 + 30);
        assert_eq!(world.lava(source + IVec3::X), Some(2), "woken");
    }

    #[test]
    fn lava_still_spreading_goes_on_after_a_save_as_it_would_have() {
        // specification/FLUIDS.md, Water and the world: what is still
        // spreading goes on after loading, and never skips to a different
        // result. The save keeps the blocks, their levels and the ticks
        // left; the tick count itself is not kept.
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        let mut lava = Lava::default();
        run(&mut world, &mut lava, 45);
        assert!(!lava.spreading().is_empty(), "saved while spreading");
        let mut loaded_world = world.clone();
        let mut loaded = Lava::resume(&lava.spreading());
        for t in 0..300 {
            tick(&mut world, &mut lava, RULES);
            tick(&mut loaded_world, &mut loaded, RULES);
            assert_eq!(loaded_world.blocks, world.blocks, "tick {t} after loading");
            assert_eq!(loaded_world.levels, world.levels, "tick {t} after loading");
        }
    }

    #[test]
    fn still_lava_with_water_on_its_top_or_side_turns_into_obsidian() {
        // game-mechanics/FLUIDS.md, Lava and water meeting: rows 1 and 2.
        for water in [IVec3::Y, IVec3::X, IVec3::NEG_Z] {
            let source = IVec3::new(0, 1, 0);
            let mut world = TestWorld::floor();
            world.made(source, LAVA_ID, Some(STILL));
            world.set(source + water, Some(WATER_ID));
            let mut lava = Lava::default();
            tick(&mut world, &mut lava, RULES);
            assert_eq!(world.at(source), Some(OBSIDIAN_ID), "water at {water}");
            assert_eq!(world.at(source + water), Some(WATER_ID), "the water stays");
        }
    }

    #[test]
    fn flowing_lava_with_water_beside_it_turns_into_cobblestone() {
        // game-mechanics/FLUIDS.md, Lava and water meeting: row 3. Flowing
        // lava never turns into obsidian.
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        let mut lava = Lava::default();
        run(&mut world, &mut lava, SETTLE);
        let flowing = source + IVec3::X * 2;
        world.set(flowing + IVec3::Z, Some(WATER_ID));
        tick(&mut world, &mut lava, RULES);
        assert_eq!(world.at(flowing), Some(COBBLESTONE_ID));
        assert_eq!(
            world.at(source),
            Some(LAVA_ID),
            "the still lava is untouched"
        );
    }

    #[test]
    fn flowing_lava_that_flows_down_onto_water_turns_the_water_into_stone() {
        // game-mechanics/FLUIDS.md, Lava and water meeting: row 4. Water at
        // the foot of a one-block ledge, beside the lava's way down.
        let mut world = TestWorld::floor();
        for x in -20..=1 {
            world.made(IVec3::new(x, 1, 0), STONE, None);
        }
        let water = IVec3::new(2, 1, 0);
        world.made(water, WATER_ID, None);
        // Walls so the water touches no lava from the side.
        world.made(IVec3::new(3, 1, 0), STONE, None);
        world.made(IVec3::new(2, 1, 1), STONE, None);
        world.made(IVec3::new(2, 1, -1), STONE, None);
        let source = IVec3::new(0, 2, 0);
        assert!(world.replace(source, Some(LAVA_ID), Some(STILL)));
        let mut lava = Lava::default();
        run(&mut world, &mut lava, SETTLE);
        assert_eq!(world.at(water), Some(STONE_ID), "the water turned to stone");
        assert_eq!(world.count(WATER_ID), 0);
    }

    #[test]
    fn lava_starts_fire_above_it_only_next_to_a_flammable_block() {
        // game-mechanics/FIRE.md, Fire: starting: the 3 by 1 by 3 area above
        // lava, places that touch a flammable block.
        let source = IVec3::new(0, 1, 0);
        let mut world = TestWorld::floor();
        world.made(source, LAVA_ID, Some(STILL));
        // Stone all round the lava, so it does not spread; a log beside the
        // corner of its fire area, at level 2.
        for side in SIDES {
            world.made(source + side, STONE, None);
        }
        let log = IVec3::new(2, 2, 1);
        world.made(log, LOG, None);
        let mut lava = Lava::default();
        run(&mut world, &mut lava, 30 * 200);
        let fires: Vec<IVec3> = world
            .blocks
            .iter()
            .filter(|(_, id)| *id == FIRE_ID)
            .map(|(pos, _)| *pos)
            .collect();
        assert_eq!(
            fires,
            vec![IVec3::new(1, 2, 1)],
            "the one place that touches the log"
        );
        assert_eq!(world.at(log), Some(LOG));
    }

    #[test]
    fn lava_with_no_flammable_block_near_starts_no_fire() {
        // game-mechanics/FIRE.md, Fire: starting: lava alone does not start a
        // fire on blocks that are not flammable.
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        world.made(IVec3::new(1, 2, 1), STONE, None);
        let mut lava = Lava::default();
        run(&mut world, &mut lava, 30 * 100);
        assert_eq!(world.count(FIRE_ID), 0);
    }

    #[test]
    fn the_fire_area_is_the_nine_places_on_the_level_above() {
        let pos = IVec3::new(4, 10, -3);
        let area = fire_area(pos);
        let unique: BTreeSet<(i32, i32, i32)> = area.iter().map(|&p| p.into()).collect();
        assert_eq!(unique.len(), 9);
        for p in area {
            assert_eq!(p.y, pos.y + 1, "{p}");
            assert!((p.x - pos.x).abs() <= 1 && (p.z - pos.z).abs() <= 1, "{p}");
        }
    }

    #[test]
    fn hot_underworld_lava_reaches_seven_blocks_and_moves_every_ten_ticks() {
        // game-mechanics/FLUIDS.md, Lava: Spreading.
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        let mut lava = Lava::default();
        let mut first = None;
        for t in 1..=10 * 20u32 {
            tick(&mut world, &mut lava, LavaRules::HOT_UNDERWORLD);
            if first.is_none() && world.lava(source + IVec3::X).is_some() {
                first = Some(t);
            }
        }
        assert_eq!(
            first,
            Some(1 + 10),
            "noticed at the first tick, 10 ticks later"
        );
        assert!(world.lava(source + IVec3::X * 7).is_some(), "7 blocks");
        assert_eq!(world.at(source + IVec3::X * 8), None, "not 8");
    }

    #[test]
    fn the_last_flowing_level_of_each_world_is_below_the_falling_level() {
        // game-mechanics/FLUIDS.md, Lava: the reach times the step is the
        // level of the last flowing block (6 for 3 blocks of 2), which must
        // stay apart from the falling level, or the reach would be cut.
        for rules in [
            LavaRules::SURFACE,
            LavaRules::HOT_UNDERWORLD,
            LavaRules::FLOATING_ISLANDS,
        ] {
            let last = u32::from(rules.reach) * u32::from(rules.step);
            assert!(last < u32::from(FALLING), "{rules:?}");
            assert_eq!(u32::from(rules.last_level()), last, "{rules:?}");
        }
    }

    #[test]
    fn floating_island_lava_spreads_as_surface_lava() {
        // game-mechanics/FLUIDS.md, Lava: Spreading: 3 blocks, 30 ticks.
        assert_eq!(LavaRules::FLOATING_ISLANDS, LavaRules::SURFACE);
    }
}

//! Still lava and flowing lava: how lava spreads, dries up and meets water
//! (`specification/FLUIDS.md`, Lava; `game-mechanics/FLUIDS.md`, Lava). The
//! fires it starts are in [`crate::fire`]. How far and how fast it spreads and
//! what comes of it when it meets water, the script `data/scripts/core/fluids.lua`
//! decides; [`super::spreading`] carries out how it spreads.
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

use bevy::math::IVec3;
use bevy::prelude::Resource;

use crate::blocks::breaking::LAVA_ID;
use crate::scripting::fluids::Fluids;

use super::schedule::{Schedule, near};
use super::spreading::{level_at, spread, take_level};
use super::water::is_water;
use super::{FluidWorld, SIDES, is_loaded_around};

// Lava spreads by the rules of water (`specification/FLUIDS.md`, How lava
// spreads), so its levels are the levels of water.
pub use super::water::STILL;

/// The lava that waits to spread, and the game tick it waits for.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct Lava(Schedule);

impl Lava {
    /// Takes out the places `wanted` accepts whose lava is still spreading or
    /// drying, each with the ticks left until it updates, for a save or a
    /// part of the world that is unloaded (`specification/FLUIDS.md`, Water
    /// and the world).
    pub(super) fn take_spreading(&mut self, wanted: impl Fn(IVec3) -> bool) -> Vec<(IVec3, u32)> {
        self.0.take_waiting(wanted)
    }

    /// Lets the lava at `pos` go on spreading once `ticks_left` ticks are over.
    pub(super) fn go_on(&mut self, pos: IVec3, ticks_left: u32) {
        self.0.wake(pos, ticks_left);
    }

    /// Reacts to the places in `changes`: lava at or next to one meets the
    /// water next to it at once, and is woken to spread. Returns whether a
    /// block changed.
    pub(super) fn react(
        &mut self,
        world: &mut (impl FluidWorld + ?Sized),
        changes: &[IVec3],
        rules: &Fluids,
    ) -> bool {
        let mut changed = false;
        for pos in near(changes) {
            if !is_lava(world, pos) {
                continue;
            }
            if meet_water(world, pos, rules) {
                changed = true;
            } else {
                self.0.wake(pos, rules.lava.pace);
            }
        }
        changed
    }

    /// Counts one more game tick.
    pub(super) fn advance(&mut self) {
        self.0.advance();
    }

    /// Updates the lava due this tick. Returns whether a block changed.
    pub(super) fn run_due(
        &mut self,
        world: &mut (impl FluidWorld + ?Sized),
        rules: &Fluids,
    ) -> bool {
        let now = self.0.now();
        let mut changed = false;
        for pos in self.0.take_due(|pos| is_loaded_around(world, pos)) {
            changed |= update(world, pos, rules, now);
        }
        changed
    }
}

/// Whether the block at `pos` is lava.
pub(super) fn is_lava(world: &(impl FluidWorld + ?Sized), pos: IVec3) -> bool {
    world.block_id(pos) == Some(LAVA_ID)
}

/// Lava and water meeting: lava with water on its top or on one of its sides can turn into a block.
/// Returns whether the lava at `pos` did.
fn meet_water(world: &mut (impl FluidWorld + ?Sized), pos: IVec3, rules: &Fluids) -> bool {
    let beside = SIDES.iter().any(|&side| is_water(world, pos + side));
    let above = is_water(world, pos + IVec3::Y);
    if !beside && !above {
        return false;
    }
    let block = rules.lava_becomes(level_at(world, pos) == STILL, beside, above);
    block.is_some_and(|block| world.replace(pos, Some(block), None))
}

/// One update of the lava at `pos` at the tick `now`: it meets water, flowing lava takes the level
/// that feeds it or dries up, water below it can turn into a block, and the lava spreads. Returns
/// whether a block changed.
fn update(world: &mut (impl FluidWorld + ?Sized), pos: IVec3, rules: &Fluids, now: u64) -> bool {
    if !is_lava(world, pos) {
        return false;
    }
    if meet_water(world, pos, rules) {
        return true;
    }
    let (level, mut changed) = take_level(world, pos, &rules.lava);
    let Some(level) = level else {
        return changed;
    };
    let below = pos - IVec3::Y;
    if is_water(world, below)
        && let Some(block) = rules.water_under_lava_becomes(level == STILL)
    {
        changed |= world.replace(below, Some(block), None);
    }
    changed | spread(world, pos, level, &rules.lava, now)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashMap};

    use super::*;
    use crate::blocks::breaking::WATER_ID;
    use crate::blocks::kinds::obsidian::OBSIDIAN_ID;
    use crate::blocks::kinds::stone::{COBBLESTONE_ID, STONE_ID};
    use crate::fluids::MOST_ROUNDS;
    use crate::fluids::water::FALLING;
    use crate::scripting::content::active;

    /// Reacts to the places that changed until no change is left: lava at
    /// or next to one meets the water next to it at once, and is woken to
    /// spread. Returns whether a block changed.
    fn notice(world: &mut (impl FluidWorld + ?Sized), lava: &mut Lava, rules: &Fluids) -> bool {
        let mut changed = false;
        for _ in 0..MOST_ROUNDS {
            let changes = world.take_fluid_changes();
            if changes.is_empty() {
                break;
            }
            changed |= lava.react(world, &changes, rules);
        }
        changed
    }

    /// One game tick of lava alone in `world`: lava next to changed places
    /// meets water and wakes, and the lava due this tick updates. Returns
    /// whether a block changed. The game runs lava together with water
    /// (`crate::fluids::tick`).
    fn tick(world: &mut (impl FluidWorld + ?Sized), lava: &mut Lava, rules: &Fluids) -> bool {
        lava.advance();
        let mut changed = notice(world, lava, rules);
        changed |= lava.run_due(world, rules);
        // What changed this tick wakes its lava now, so the next block
        // follows one pace after this one.
        changed |= notice(world, lava, rules);
        changed
    }
    use crate::blocks::access::BlockAccess;
    use crate::items::stack::ItemStack;

    const STONE: &str = "wanderlands:block:stone";
    const GLASS: &str = "wanderlands:block:glass";
    const PANE: &str = "wanderlands:block:glass_pane";
    const GRASS: &str = "wanderlands:block:grass";

    /// The rules of the MVP's surface world.
    fn rules() -> &'static Fluids {
        active().fluids()
    }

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
            tick(world, lava, rules());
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
            tick(&mut world, &mut lava, rules());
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
        tick(&mut world, &mut lava, rules());
        assert_eq!(world.at(source), Some(OBSIDIAN_ID));
        assert_eq!(world.count(LAVA_ID), flowing, "not gone at once");
        let mut left = Vec::new();
        for _ in 0..SETTLE {
            tick(&mut world, &mut lava, rules());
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
        assert!(
            !lava.clone().take_spreading(|_| true).is_empty(),
            "saved while spreading"
        );
        let mut loaded_world = world.clone();
        let mut loaded = Lava::default();
        for (pos, left) in lava.clone().take_spreading(|_| true) {
            loaded.go_on(pos, left);
        }
        for t in 0..300 {
            tick(&mut world, &mut lava, rules());
            tick(&mut loaded_world, &mut loaded, rules());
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
            tick(&mut world, &mut lava, rules());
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
        tick(&mut world, &mut lava, rules());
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
    fn hot_underworld_lava_reaches_seven_blocks_and_moves_every_ten_ticks() {
        // game-mechanics/FLUIDS.md, Lava: Spreading.
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        let mut lava = Lava::default();
        let mut first = None;
        let mut rules = rules().clone();
        rules.lava = rules.hot_lava.clone();
        for t in 1..=10 * 20u32 {
            tick(&mut world, &mut lava, &rules);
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
}

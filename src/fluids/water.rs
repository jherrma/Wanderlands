//! Still water and flowing water: how water spreads, sweeps small blocks
//! away, dries up and makes new still water (`specification/FLUIDS.md`, How
//! water spreads, New still water; `game-mechanics/FLUIDS.md`, Water).
//!
//! Every water block has a level. Still water is level 0 (water world
//! generation made has no level and is still too); flowing water that
//! spreads to the side has one level more for each block it travelled, and
//! water that falls straight down has the falling level, whatever its
//! distance. Flowing water is fed by water above it, or by water beside it
//! that spreads to the side and is nearer its still water. When nothing
//! nearer feeds it any more, it turns into air at its next update; that
//! change wakes the water next to it, which dries one pace later. So cut-off
//! water dries up one block per pace, at the speed it spreads.
//!
//! Water moves only where something changed: a place that changes wakes the
//! water at it and next to it, which updates one pace later. A place water
//! spreads to changes too, so the next block follows one pace after that:
//! water moves one block per pace, never fills a space at once, and a
//! freshly made world, where no place changed, stays at rest.

use bevy::math::{IVec3, Vec3};
use bevy::prelude::Resource;

use crate::blocks::breaking::{LAVA_ID, WATER_ID, drop_stacks};
use crate::blocks::kinds::plants::{is_passable_plant, placing_replaces};
use crate::blocks::kinds::torch;
use crate::blocks::state::BlockStates;
use crate::fire::FIRE_ID;
use crate::items::stack::ItemStack;

use super::schedule::{Schedule, near};
use super::{FluidWorld, SIDES, is_loaded_around, place_draw};

/// The level of still water (`game-mechanics/FLUIDS.md`, Water).
pub const STILL: u8 = 0;

/// The level of water that falls straight down (`game-mechanics/FLUIDS.md`,
/// Water).
pub const FALLING: u8 = 8;

/// How many blocks to the side water reaches on flat ground from the still
/// water that feeds it (`game-mechanics/FLUIDS.md`, Water). It is also the
/// level of the last flowing block.
pub const REACH: u8 = 7;

/// Ticks water takes to spread by one block (`game-mechanics/FLUIDS.md`,
/// Water: one block every 5 ticks).
pub const TICKS_PER_BLOCK: u32 = 5;

/// How high the water at `pos` reaches within its block, from 0 to 1, or
/// `None` where there is no water. Still water, falling water and water under
/// water fill their block; flowing water is shallower the higher its level,
/// the farther it is from its still water. `water` tells the water of each
/// block: `None` where a block holds none, otherwise its fluid level.
pub fn height(water: impl Fn(IVec3) -> Option<Option<u8>>, pos: IVec3) -> Option<f32> {
    let level = water(pos)?;
    if water(pos.saturating_add(IVec3::Y)).is_some() {
        return Some(1.0);
    }
    Some(match level {
        Some(level) if (1..=REACH).contains(&level) => {
            f32::from(REACH + 1 - level) / f32::from(REACH + 1)
        }
        _ => 1.0,
    })
}

/// Whether the eye at `eye` is under water: inside a water block and below
/// the height its water reaches there (`specification/FLUIDS.md`, The
/// player and water), with the water told as for [`height`]. Feet in water
/// with the eye above it are not.
pub fn eye_in_water(water: impl Fn(IVec3) -> Option<Option<u8>>, eye: Vec3) -> bool {
    if !eye.is_finite() {
        return false;
    }
    let pos = eye.floor().as_ivec3();
    height(water, pos).is_some_and(|height| eye.y - pos.y as f32 <= height)
}

/// The water that waits to update, and the game tick it waits for.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct Water(Schedule);

impl Water {
    /// Takes out the places `wanted` accepts whose water is still spreading or
    /// drying, each with the ticks left until it updates, for a save or a
    /// part of the world that is unloaded (`specification/FLUIDS.md`, Water
    /// and the world).
    pub(super) fn take_spreading(&mut self, wanted: impl Fn(IVec3) -> bool) -> Vec<(IVec3, u32)> {
        self.0.take_waiting(wanted)
    }

    /// Lets the water at `pos` go on spreading once `ticks_left` ticks are over.
    pub(super) fn go_on(&mut self, pos: IVec3, ticks_left: u32) {
        self.0.wake(pos, ticks_left);
    }

    /// Counts one more game tick.
    pub(super) fn advance(&mut self) {
        self.0.advance();
    }

    /// Reacts to the places in `changes`: water at or next to one is woken,
    /// to update one pace from now.
    pub(super) fn react(&mut self, world: &(impl FluidWorld + ?Sized), changes: &[IVec3]) {
        for pos in near(changes) {
            if is_water(world, pos) {
                self.0.wake(pos, TICKS_PER_BLOCK);
            }
        }
    }

    /// Updates the water due this tick. Returns whether a block changed.
    pub(super) fn run_due(&mut self, world: &mut (impl FluidWorld + ?Sized)) -> bool {
        let now = self.0.now();
        let mut changed = false;
        for pos in self.0.take_due(|pos| is_loaded_around(world, pos)) {
            changed |= update(world, pos, now);
        }
        changed
    }
}

/// Whether the block at `pos` is water, still or flowing.
pub(super) fn is_water(world: &(impl FluidWorld + ?Sized), pos: IVec3) -> bool {
    world.block_id(pos) == Some(WATER_ID)
}

/// The level of the fluid at `pos`; a fluid with no level is still.
pub(super) fn level_at(world: &(impl FluidWorld + ?Sized), pos: IVec3) -> u8 {
    world.fluid_level(pos).unwrap_or(STILL)
}

/// Whether the water at `pos` is still water.
fn is_still_water(world: &(impl FluidWorld + ?Sized), pos: IVec3) -> bool {
    is_water(world, pos) && level_at(world, pos) == STILL
}

/// Whether flowing water sweeps the block `id` away: a passable block that
/// is not solid, such as grass, high grass, a sapling, a torch or fire
/// (`specification/FLUIDS.md`, Water sweeps small blocks away; Water and
/// fire). Leaves, glass, panes, lava and every other block stop water.
pub fn is_swept_away(id: &str) -> bool {
    placing_replaces(id) || is_passable_plant(id) || id == torch::ID || id == FIRE_ID
}

/// Whether water can flow into `pos`: a place of the world that holds air
/// or a block water sweeps away (`specification/FLUIDS.md`, How water
/// spreads).
fn is_open(world: &(impl FluidWorld + ?Sized), pos: IVec3) -> bool {
    world.holds(pos) && world.block_id(pos).is_none_or(is_swept_away)
}

/// Whether the water at `pos` flows down: the place below it is open, or
/// holds flowing water it can fall into. Water that flows down does not
/// spread to the sides (`specification/FLUIDS.md`, How water spreads).
fn flows_down(world: &(impl FluidWorld + ?Sized), pos: IVec3) -> bool {
    let below = pos - IVec3::Y;
    is_open(world, below) || (is_water(world, below) && level_at(world, below) != STILL)
}

/// The level of water one block to the side of water of level `level`, if
/// water still reaches that far. Water that fell counts as fed anew, so a
/// fall starts the count again.
fn next_level(level: u8) -> Option<u8> {
    let from = if level == FALLING { STILL } else { level };
    let next = from.saturating_add(1);
    (next <= REACH).then_some(next)
}

/// The level that the water beside `pos` feeds it with: one more than the
/// lowest water beside it that spreads to the side. `None` when no water
/// beside it feeds it.
fn side_fed_level(world: &(impl FluidWorld + ?Sized), pos: IVec3) -> Option<u8> {
    SIDES
        .iter()
        .map(|&side| pos + side)
        .filter(|&from| is_water(world, from) && !flows_down(world, from))
        .filter_map(|from| next_level(level_at(world, from)))
        .min()
}

/// Whether the flowing water at `pos` turns into still water: at least two
/// of the four places beside it hold still water, and the place beneath it
/// holds a block water cannot flow into, a block that is not a fluid or
/// still water (`game-mechanics/FLUIDS.md`, Water: New still water). Still
/// water that touches it only at a corner does not count.
fn becomes_still(world: &(impl FluidWorld + ?Sized), pos: IVec3) -> bool {
    let beside = SIDES
        .iter()
        .filter(|&&side| is_still_water(world, pos + side))
        .count();
    let below = pos - IVec3::Y;
    let held = is_still_water(world, below)
        || (world.holds(below)
            && !is_open(world, below)
            && world
                .block_id(below)
                .is_some_and(|id| id != WATER_ID && id != LAVA_ID));
    beside >= 2 && held
}

/// What the block `id` in the states `states` drops when water sweeps it
/// away: the same as when the player breaks it by hand
/// (`specification/FLUIDS.md`), so a crop gives what its growth stage gives.
/// `roll` decides a drop that goes by chance.
fn swept_drops(id: &str, states: &BlockStates, roll: u64) -> Vec<ItemStack> {
    drop_stacks(id, states, None, roll)
}

/// Water of `level` flows into the open place `pos`: a block there is swept
/// away and drops its items. Returns whether the water was put there.
fn flow_into(world: &mut (impl FluidWorld + ?Sized), pos: IVec3, level: u8, now: u64) -> bool {
    if let Some(id) = world.block_id(pos)
        && id != WATER_ID
    {
        for stack in swept_drops(id, &world.block_states(pos), place_draw(now, pos)) {
            world.drop_item(pos, stack);
        }
    }
    world.replace(pos, Some(WATER_ID), Some(level))
}

/// One update of the water at `pos` at the tick `now`: flowing water turns
/// into still water where the rule says so, otherwise takes the level that
/// feeds it or dries up; then the water spreads down, or to the sides where
/// it cannot flow down. Returns whether a block changed.
fn update(world: &mut (impl FluidWorld + ?Sized), pos: IVec3, now: u64) -> bool {
    if !is_water(world, pos) {
        return false;
    }
    let mut changed = false;
    let mut level = level_at(world, pos);
    if level != STILL {
        let fed = if becomes_still(world, pos) {
            Some(STILL)
        } else if is_water(world, pos + IVec3::Y) {
            Some(FALLING)
        } else {
            match side_fed_level(world, pos) {
                // Fed only from farther away than before: what fed it is
                // gone, so it dries up rather than taking a higher level.
                Some(fed) if level == FALLING || fed <= level => Some(fed),
                _ => None,
            }
        };
        match fed {
            None => return world.replace(pos, None, None),
            Some(fed) if fed != level => {
                changed |= world.replace(pos, Some(WATER_ID), Some(fed));
                level = fed;
            }
            Some(_) => {}
        }
    }
    changed | spread(world, pos, level, now)
}

/// The water at `pos`, of `level`, spreads: down first, into an open place
/// or flowing water below it, and to every open side where it cannot flow
/// down, evenly. Returns whether a block changed.
fn spread(world: &mut (impl FluidWorld + ?Sized), pos: IVec3, level: u8, now: u64) -> bool {
    let mut changed = false;
    let below = pos - IVec3::Y;
    if is_open(world, below)
        || (is_water(world, below) && !matches!(level_at(world, below), STILL | FALLING))
    {
        changed |= flow_into(world, below, FALLING, now);
    }
    if flows_down(world, pos) {
        return changed;
    }
    let Some(next) = next_level(level) else {
        return changed;
    };
    for side in SIDES {
        if is_open(world, pos + side) {
            changed |= flow_into(world, pos + side, next, now);
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashMap};

    use super::*;
    use crate::blocks::access::BlockAccess;
    use crate::blocks::kinds::crops::{self, Crop, GROWN_STAGE, WHEAT_ID};
    use crate::blocks::kinds::leaves;
    use crate::blocks::kinds::plants::WHEAT_SEEDS_ID;
    use crate::blocks::kinds::sapling::{SAPLING_ID, SAPLING_ITEM_ID};
    use crate::blocks::state::tree_states;
    use crate::fluids::MOST_ROUNDS;

    /// Wakes the water next to every changed place, until no place is left
    /// unseen.
    fn notice(world: &mut (impl FluidWorld + ?Sized), water: &mut Water) {
        for _ in 0..MOST_ROUNDS {
            let changes = world.take_fluid_changes();
            if changes.is_empty() {
                break;
            }
            water.react(world, &changes);
        }
    }

    /// One game tick of water alone in `world`: water next to changed places
    /// wakes, and the water due this tick updates. Returns whether a block
    /// changed. The game runs water together with lava (`crate::fluids::tick`).
    fn tick(world: &mut (impl FluidWorld + ?Sized), water: &mut Water) -> bool {
        water.advance();
        notice(world, water);
        let changed = water.run_due(world);
        // What changed this tick wakes its water now, so the next block
        // follows one pace after this one.
        notice(world, water);
        changed
    }

    const STONE: &str = "wanderlands:block:stone";
    const GLASS: &str = "wanderlands:block:glass";
    const PANE: &str = "wanderlands:block:glass_pane";
    const GRASS: &str = "wanderlands:block:grass";

    /// A world of a few blocks: levels 0 to 63, x and z from -20 to 20, every
    /// place never set is air. It keeps the items dropped in it.
    #[derive(Debug, Clone, Default, PartialEq)]
    struct TestWorld {
        blocks: HashMap<IVec3, String>,
        levels: HashMap<IVec3, u8>,
        states: HashMap<IVec3, BlockStates>,
        changed: BTreeSet<(i32, i32, i32)>,
        items: Vec<(IVec3, String, u32)>,
        /// The states of each of `items`, in the same order.
        item_states: Vec<BlockStates>,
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

        /// The level of the water at `pos`; `None` where there is no water.
        fn water(&self, pos: IVec3) -> Option<u8> {
            (self.at(pos) == Some(WATER_ID)).then(|| self.levels.get(&pos).copied().unwrap_or(0))
        }

        fn count(&self, id: &str) -> usize {
            self.blocks.values().filter(|b| *b == id).count()
        }
    }

    impl BlockAccess for TestWorld {
        fn block_id(&self, pos: IVec3) -> Option<&str> {
            self.blocks.get(&pos).map(String::as_str)
        }

        fn block_states(&self, pos: IVec3) -> BlockStates {
            self.states.get(&pos).cloned().unwrap_or_default()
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

        fn drop_item(&mut self, pos: IVec3, stack: ItemStack) {
            self.items.push((pos, stack.id, stack.count));
            self.item_states.push(stack.states);
        }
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

        fn lava_places(&self) -> Vec<IVec3> {
            // No test of water alone starts a fire.
            Vec::new()
        }

        fn take_fluid_changes(&mut self) -> Vec<IVec3> {
            std::mem::take(&mut self.changed)
                .into_iter()
                .map(IVec3::from)
                .collect()
        }
    }

    /// Runs `ticks` ticks of water.
    fn run(world: &mut TestWorld, water: &mut Water, ticks: u32) {
        for _ in 0..ticks {
            tick(world, water);
        }
    }

    /// Still water put at `pos` on the floor, as if poured there: the place
    /// changes, so the water wakes.
    fn poured(pos: IVec3) -> TestWorld {
        let mut world = TestWorld::floor();
        assert!(world.replace(pos, Some(WATER_ID), Some(STILL)));
        world
    }

    /// A channel one block wide along +X on the floor, closed at x = -1,
    /// with still water at its closed end, (0, 1, 0), settled: flowing water
    /// fills it up to its reach.
    fn settled_channel() -> (TestWorld, Water) {
        let mut world = TestWorld::floor();
        world.made(IVec3::new(-1, 1, 0), STONE, None);
        for x in -1..=20 {
            world.made(IVec3::new(x, 1, 1), STONE, None);
            world.made(IVec3::new(x, 1, -1), STONE, None);
        }
        assert!(world.replace(IVec3::new(0, 1, 0), Some(WATER_ID), Some(STILL)));
        let mut water = Water::default();
        run(&mut world, &mut water, SETTLE);
        for x in 1..=7 {
            assert_eq!(world.water(IVec3::new(x, 1, 0)), Some(x as u8), "x {x}");
        }
        (world, water)
    }

    /// The tick, counted from now, at which each place of `places` first
    /// holds no water, within `ticks` ticks.
    fn dry_ticks(
        world: &mut TestWorld,
        water: &mut Water,
        places: &[IVec3],
        ticks: u32,
    ) -> Vec<Option<u32>> {
        let mut dry = vec![None; places.len()];
        for t in 1..=ticks {
            tick(world, water);
            for (slot, &pos) in dry.iter_mut().zip(places) {
                if slot.is_none() && world.water(pos).is_none() {
                    *slot = Some(t);
                }
            }
        }
        dry
    }

    /// Enough ticks for water to settle in these small worlds.
    const SETTLE: u32 = 5 * 80;

    #[test]
    fn flowing_water_advances_one_block_every_five_ticks() {
        // game-mechanics/FLUIDS.md, Water: one block every 5 ticks (0.25 s),
        // never filling a space at once.
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        let mut water = Water::default();
        let mut reached = [None; 3];
        for t in 1..=100u32 {
            tick(&mut world, &mut water);
            for (i, slot) in reached.iter_mut().enumerate() {
                let pos = source + IVec3::X * (i as i32 + 1);
                if slot.is_none() && world.water(pos).is_some() {
                    *slot = Some(t);
                }
            }
        }
        // The pour is noticed at the first tick; each block follows the one
        // before it 5 ticks later.
        assert_eq!(reached, [Some(1 + 5), Some(1 + 10), Some(1 + 15)]);
    }

    #[test]
    fn on_flat_ground_water_stops_seven_blocks_from_its_still_water_shallower_each_block() {
        // game-mechanics/FLUIDS.md, Water: up to 7 blocks, levels 1 to 7;
        // specification/FLUIDS.md: evenly to every side.
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        let mut water = Water::default();
        run(&mut world, &mut water, SETTLE);
        for side in SIDES {
            let line: Vec<Option<u8>> = (0..=8).map(|d| world.water(source + side * d)).collect();
            let mut expected: Vec<Option<u8>> = (0..=7).map(Some).collect();
            expected.push(None);
            assert_eq!(line, expected, "along {side}");
        }
    }

    #[test]
    fn water_that_reaches_a_drop_falls_straight_down_and_spreads_again_where_it_lands() {
        // specification/FLUIDS.md, How water spreads: down first, as far as
        // it can, and a fall starts the count again. A ledge up to level 5
        // for x up to 1; below it, the floor.
        let mut world = TestWorld::floor();
        for x in -20..=1 {
            for y in 1..=5 {
                for z in -20..=20 {
                    world.made(IVec3::new(x, y, z), STONE, None);
                }
            }
        }
        let source = IVec3::new(0, 6, 0);
        assert!(world.replace(source, Some(WATER_ID), Some(STILL)));
        let mut water = Water::default();
        run(&mut world, &mut water, SETTLE);
        assert_eq!(world.water(IVec3::new(2, 6, 0)), Some(2), "over the edge");
        assert_eq!(world.water(IVec3::new(3, 6, 0)), None, "it does not go on");
        for y in 1..=5 {
            assert_eq!(
                world.water(IVec3::new(2, y, 0)),
                Some(FALLING),
                "falls at {y}"
            );
        }
        for x in 3..=9 {
            assert_eq!(
                world.water(IVec3::new(x, 1, 0)),
                Some((x - 2) as u8),
                "spreads again at the bottom, x {x}"
            );
        }
        assert_eq!(
            world.at(IVec3::new(10, 1, 0)),
            None,
            "7 blocks from the fall"
        );
    }

    #[test]
    fn water_never_enters_a_solid_block_glass_a_pane_or_leaves() {
        // specification/FLUIDS.md, How water spreads: only solid blocks stop
        // water, glass included; leaves stop it; a pane holds water only
        // where it was placed into water.
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        let walls = [
            (IVec3::new(1, 1, 0), GLASS),
            (IVec3::new(-1, 1, 0), PANE),
            (IVec3::new(0, 1, 1), leaves::ID),
            (IVec3::new(0, 1, -1), STONE),
        ];
        for (pos, id) in walls {
            world.made(pos, id, None);
        }
        let mut water = Water::default();
        run(&mut world, &mut water, SETTLE);
        for (pos, id) in walls {
            assert_eq!(world.at(pos), Some(id), "{id} at {pos}");
        }
        assert_eq!(world.count(WATER_ID), 1, "the water had no way out");
    }

    #[test]
    fn water_never_flows_into_a_door() {
        // specification/FLUIDS.md, How water spreads: water never flows into
        // or through a door, open or closed. Water reads only the kind of a
        // block, which is the same open or closed.
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        let door = IVec3::new(1, 1, 0);
        world.made(door, crate::blocks::kinds::door::ID, None);
        for pos in [
            IVec3::new(-1, 1, 0),
            IVec3::new(0, 1, 1),
            IVec3::new(0, 1, -1),
        ] {
            world.made(pos, STONE, None);
        }
        let mut water = Water::default();
        run(&mut world, &mut water, SETTLE);
        assert_eq!(world.at(door), Some(crate::blocks::kinds::door::ID));
        assert_eq!(world.count(WATER_ID), 1, "the water had no way out");
    }

    #[test]
    fn water_sweeps_away_grass_and_takes_its_place() {
        // specification/FLUIDS.md, Water sweeps small blocks away.
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        let grass = source + IVec3::X * 2;
        world.made(grass, GRASS, None);
        let mut water = Water::default();
        run(&mut world, &mut water, SETTLE);
        assert_eq!(world.water(grass), Some(2));
    }

    #[test]
    fn a_sapling_that_water_reaches_is_swept_away_and_lies_there_as_an_item() {
        // specification/FLUIDS.md, Water sweeps small blocks away: the block
        // drops as when the player breaks it by hand; a sapling gives itself
        // of its own tree type (game-mechanics/BLOCKS.md, Blocks: drops and
        // tools).
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        let sapling = source + IVec3::NEG_Z * 3;
        world.made(sapling, SAPLING_ID, None);
        world.states.insert(sapling, tree_states("birch"));
        let mut water = Water::default();
        run(&mut world, &mut water, SETTLE);
        assert_eq!(world.water(sapling), Some(3));
        assert_eq!(world.items, vec![(sapling, SAPLING_ITEM_ID.to_owned(), 1)]);
        assert_eq!(world.item_states, vec![tree_states("birch")]);
    }

    #[test]
    fn a_crop_that_water_sweeps_away_drops_what_its_stage_gives_by_hand() {
        // specification/FLUIDS.md, Water sweeps small blocks away; the
        // counts are in game-mechanics/CROPS.md, Crops.
        let source = IVec3::new(0, 1, 0);
        let place = source + IVec3::X * 2;
        let swept = |crop: Crop, stage: u8| {
            let mut world = poured(source);
            world.made(place, crop.id(), None);
            world.states.insert(place, crops::stage_states(stage));
            run(&mut world, &mut Water::default(), SETTLE);
            assert_eq!(world.water(place), Some(2), "{crop:?} is swept away");
            world.items
        };
        let count = |items: &[(IVec3, String, u32)], id: &str| -> u32 {
            let of_id = items
                .iter()
                .filter(|(pos, item, _)| *pos == place && item == id);
            of_id.map(|(_, _, count)| count).sum()
        };

        let wheat = swept(Crop::Wheat, GROWN_STAGE);
        assert_eq!(wheat.len(), 2, "{wheat:?}");
        assert!(
            (2..=3).contains(&count(&wheat, WHEAT_SEEDS_ID)),
            "{wheat:?}"
        );
        assert!((2..=3).contains(&count(&wheat, WHEAT_ID)), "{wheat:?}");
        let unripe = swept(Crop::Wheat, GROWN_STAGE - 1);
        assert_eq!(unripe, [(place, WHEAT_SEEDS_ID.to_owned(), 1)]);
        for crop in [Crop::Potato, Crop::Carrot] {
            let grown = swept(crop, GROWN_STAGE);
            assert_eq!(grown.len(), 1, "{grown:?}");
            assert!((3..=4).contains(&count(&grown, crop.planted_item())));
            assert_eq!(swept(crop, GROWN_STAGE - 1), [], "{crop:?} not grown");
        }
    }

    #[test]
    fn water_that_reaches_a_fire_puts_it_out() {
        // specification/FLUIDS.md, Water and fire.
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        let fire = source + IVec3::NEG_X;
        world.made(fire, FIRE_ID, None);
        let mut water = Water::default();
        run(&mut world, &mut water, SETTLE);
        assert_eq!(world.water(fire), Some(1));
        assert!(world.items.is_empty(), "fire drops nothing");
    }

    #[test]
    fn a_block_placed_in_its_path_makes_the_water_behind_it_dry_up_one_block_every_five_ticks() {
        // Issue #198 and specification/FLUIDS.md, How water spreads: the
        // cut-off water dries up step by step, at the speed water spreads,
        // and leaves air.
        let (mut world, mut water) = settled_channel();
        world.set(IVec3::new(2, 1, 0), Some(STONE));
        let behind: Vec<IVec3> = (3..=7).map(|x| IVec3::new(x, 1, 0)).collect();
        let dry = dry_ticks(&mut world, &mut water, &behind, 100);
        // The new block is noticed at the first tick; each block dries one
        // pace after the one before it.
        let expected: Vec<Option<u32>> = (0..5).map(|i| Some(1 + 5 + 5 * i)).collect();
        assert_eq!(dry, expected);
        for pos in behind {
            assert_eq!(world.at(pos), None, "air at {pos}");
        }
        assert_eq!(world.water(IVec3::new(1, 1, 0)), Some(1), "fed water stays");
        assert_eq!(world.at(IVec3::new(2, 1, 0)), Some(STONE));
    }

    #[test]
    fn when_its_still_water_is_removed_the_flowing_water_dries_up_one_block_every_five_ticks() {
        // Issue #198: removing the still water (later with a bucket) leaves
        // the water it fed to dry up one block at a time, at the speed water
        // spreads, leaving air.
        let (mut world, mut water) = settled_channel();
        world.set(IVec3::new(0, 1, 0), None);
        let fed: Vec<IVec3> = (1..=7).map(|x| IVec3::new(x, 1, 0)).collect();
        let dry = dry_ticks(&mut world, &mut water, &fed, 100);
        let expected: Vec<Option<u32>> = (0..7).map(|i| Some(1 + 5 + 5 * i)).collect();
        assert_eq!(dry, expected);
        assert_eq!(world.count(WATER_ID), 0, "only air is left");
    }

    #[test]
    fn a_freshly_made_world_stays_at_rest_until_a_block_next_to_its_water_changes() {
        // specification/FLUIDS.md, Water and the world.
        let mut world = TestWorld::floor();
        let source = IVec3::new(0, 1, 0);
        world.made(source, WATER_ID, None);
        // Flowing water left by generation, too, stays as it is.
        world.made(IVec3::new(5, 1, 5), WATER_ID, Some(3));
        let before = world.clone();
        let mut water = Water::default();
        run(&mut world, &mut water, 200);
        assert_eq!(world, before, "nothing moved");
        // Breaking the block next to the still water wakes it.
        world.made(source + IVec3::X, STONE, None);
        world.set(source + IVec3::X, None);
        // Noticed at the next tick, spread 5 ticks later.
        run(&mut world, &mut water, 1 + 5);
        assert_eq!(world.water(source + IVec3::X), Some(1), "woken");
    }

    #[test]
    fn flowing_water_from_one_still_water_never_becomes_still_water() {
        // Issue #198: however long it runs.
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        let mut water = Water::default();
        run(&mut world, &mut water, SETTLE * 4);
        let still = world
            .blocks
            .keys()
            .filter(|&&pos| world.water(pos) == Some(STILL))
            .count();
        assert_eq!(still, 1, "only the poured water is still");
        assert!(world.count(WATER_ID) > 1, "it did flow");
    }

    #[test]
    fn flowing_water_between_two_still_water_blocks_on_solid_ground_becomes_still() {
        // game-mechanics/FLUIDS.md, Water: New still water, its example.
        let mut world = TestWorld::floor();
        for x in [1, 3] {
            assert!(world.replace(IVec3::new(x, 1, 0), Some(WATER_ID), Some(STILL)));
        }
        let mut water = Water::default();
        run(&mut world, &mut water, SETTLE);
        assert_eq!(world.water(IVec3::new(2, 1, 0)), Some(STILL));
    }

    #[test]
    fn still_water_touching_only_at_the_corners_makes_no_still_water() {
        // game-mechanics/FLUIDS.md, Water: New still water counts the four
        // places beside the flowing water, not its corners.
        let mut world = TestWorld::floor();
        for pos in [IVec3::new(1, 1, 1), IVec3::new(-1, 1, -1)] {
            assert!(world.replace(pos, Some(WATER_ID), Some(STILL)));
        }
        let mut water = Water::default();
        run(&mut world, &mut water, SETTLE);
        assert_eq!(world.water(IVec3::ZERO + IVec3::Y), Some(2));
    }

    #[test]
    fn flowing_water_over_air_does_not_become_still_water() {
        // game-mechanics/FLUIDS.md, Water: New still water needs a block
        // beneath that water cannot flow into. Two still water blocks on
        // pillars with a gap between them over a pit: the water between them
        // falls instead.
        let mut world = TestWorld::floor();
        for x in 0..=4 {
            for y in 1..=3 {
                world.made(IVec3::new(x, y, 0), STONE, None);
            }
        }
        world.blocks.remove(&IVec3::new(2, 3, 0));
        world.blocks.remove(&IVec3::new(2, 2, 0));
        for x in [1, 3] {
            assert!(world.replace(IVec3::new(x, 4, 0), Some(WATER_ID), Some(STILL)));
        }
        let mut water = Water::default();
        run(&mut world, &mut water, SETTLE);
        assert_ne!(world.water(IVec3::new(2, 4, 0)), Some(STILL));
        assert_eq!(world.water(IVec3::new(2, 3, 0)), Some(FALLING), "it falls");
    }

    #[test]
    fn water_still_spreading_goes_on_after_a_save_as_it_would_have() {
        // specification/FLUIDS.md, Water and the world: what is still
        // spreading goes on after loading, and never skips to a different
        // result.
        let source = IVec3::new(0, 1, 0);
        let mut world = poured(source);
        let mut water = Water::default();
        run(&mut world, &mut water, 13);
        assert!(
            !water.clone().take_spreading(|_| true).is_empty(),
            "saved while spreading"
        );
        let mut loaded_world = world.clone();
        let mut loaded = Water::default();
        for (pos, left) in water.clone().take_spreading(|_| true) {
            loaded.go_on(pos, left);
        }
        for t in 0..100 {
            tick(&mut world, &mut water);
            tick(&mut loaded_world, &mut loaded);
            assert_eq!(loaded_world.blocks, world.blocks, "tick {t} after loading");
            assert_eq!(loaded_world.levels, world.levels, "tick {t} after loading");
        }
    }

    #[test]
    fn only_air_and_passable_blocks_that_are_not_solid_are_swept_away() {
        // specification/FLUIDS.md, How water spreads.
        for id in [
            "wanderlands:block:air",
            GRASS,
            "wanderlands:block:high_grass",
            SAPLING_ID,
            FIRE_ID,
            torch::ID,
        ] {
            assert!(is_swept_away(id), "{id}");
        }
        for id in [
            STONE,
            GLASS,
            PANE,
            leaves::ID,
            LAVA_ID,
            WATER_ID,
            "pack:unknown",
        ] {
            assert!(!is_swept_away(id), "{id}");
        }
    }
}

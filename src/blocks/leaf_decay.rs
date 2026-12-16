//! Leaf decay in the running world (issue #542): leaves that are not
//! connected to a log decay at random, one after another, and leave the
//! drops of decayed leaves (`game-mechanics/MISC.md`, Trees: leaves and
//! saplings). The rules themselves (the connection, the chance and the
//! drops) are those of [`crate::blocks::kinds::leaves`]; this area hands
//! them the world's blocks at every tick.
//!
//! Checking the connection of every leaves block at every tick would cost a
//! search through the leaves around each of them, so the area keeps a list
//! of the leaves that may have lost their connection, and keeps the leaves
//! found unconnected apart:
//! - A change in play (a broken log, a broken or placed block) may cut or
//!   join the leaves within the connection distance of its place. Those
//!   leaves are checked again.
//! - A chunk a save put back may hold leaves that were already unconnected
//!   when it was saved. All its leaves are checked once.
//! - Only a few checks run at each tick, so a large chunk of leaves never
//!   holds up a tick.
//! - Each unconnected leaves block draws its decay chance at every tick.
//!   When the draw says it decays, its connection is checked once more, so
//!   leaves joined to a log since they were found unconnected never decay.
//!
//! A place whose chunk is not made could hold a log, so leaves next to one
//! count as connected: leaves at the edge of the made world are kept.
//!
//! The decay area does not know which world it works in: the world area
//! implements [`LeafWorld`] for the world it shows and adds
//! [`LeafDecayPlugin`] for it.

use std::collections::{BTreeSet, HashSet, VecDeque};
use std::marker::PhantomData;

use bevy::ecs::component::Mutable;
use bevy::prelude::*;

use crate::app_state::{AppState, playing};
use crate::blocks::kinds::leaves::{
    self, CONNECTION_DISTANCE, DropDraws, Holds, LeafDrops, Leaves, connected_to_log, decay_tick,
};
use crate::blocks::kinds::sapling::SAPLING_ID;
use crate::blocks::kinds::wood::WoodKind;
use crate::blocks::state::{BlockStates, TREE_TYPE};
use crate::blocks::tree_type::TreeType;
use crate::crafting::recipes::STICK_ID;
use crate::faces::FACES;
use crate::items::stack::ItemStack;
use crate::worldgen::{SeedStream, WorldSeed};

/// The name of the seeded stream the decay draws come from (`AGENTS.md`
/// rule 27).
const DRAWS: &str = "leaves_decay";

/// How many leaves blocks have their connection checked at most in one
/// tick. Leaves waiting beyond it are checked at the next ticks.
const CHECKS_PER_TICK: usize = 128;

/// What leaf decay needs of the world it works in. The world area
/// implements it for the world it shows.
pub trait LeafWorld {
    /// The seed of the world, for the stream of decay draws.
    fn seed(&self) -> WorldSeed;
    /// The full id of the block at `pos`; `None` for air and for a place
    /// whose block is not known.
    fn block_id(&self, pos: IVec3) -> Option<&str>;
    /// Whether the block at `pos` is known: false for a place in a chunk
    /// that is not made, which could hold a log.
    fn known(&self, pos: IVec3) -> bool;
    /// The states of the block at `pos`.
    fn block_states(&self, pos: IVec3) -> BlockStates;
    /// Takes the block at `pos` away, leaving air. Returns whether a block
    /// was taken away.
    fn remove_block(&mut self, pos: IVec3) -> bool;
    /// Leaves `stack` lying at `pos`.
    fn drop_stack(&mut self, pos: IVec3, stack: ItemStack);
    /// The places whose block changed in play since the last call, each
    /// once, and forgets them. A freshly made world has none.
    fn take_leaf_changes(&mut self) -> Vec<IVec3>;
    /// The leaves blocks a save put back since the last call, and forgets
    /// them.
    fn take_loaded_leaves(&mut self) -> Vec<IVec3>;
}

/// The leaves the decay area keeps track of in one world.
#[derive(Resource, Debug, Clone, Default)]
pub struct LeafDecay {
    /// Leaves whose connection is checked at the next ticks, as (x, y, z).
    pending: BTreeSet<(i32, i32, i32)>,
    /// Leaves found unconnected, which draw their decay chance at every
    /// tick, as (x, y, z).
    loose: BTreeSet<(i32, i32, i32)>,
    /// The decay draws; made from the world's seed at the first tick.
    draws: Option<SeedStream>,
}

impl LeafDecay {
    /// The leaves found unconnected, waiting to decay.
    pub fn loose(&self) -> impl Iterator<Item = IVec3> + '_ {
        self.loose.iter().copied().map(IVec3::from)
    }

    /// How many leaves wait for their connection to be checked.
    pub fn pending(&self) -> usize {
        self.pending.len()
    }
}

/// What the place `pos` holds for the connection of leaves. A place whose
/// block is not known counts as a log, so leaves are never lost to a chunk
/// that is not made.
fn holds(world: &(impl LeafWorld + ?Sized), pos: IVec3) -> Holds {
    if !world.known(pos) {
        return Holds::Log;
    }
    match world.block_id(pos) {
        Some(leaves::ID) => Holds::Leaves,
        Some(id) if id == WoodKind::Log.id() => Holds::Log,
        _ => Holds::Other,
    }
}

/// The leaves whose connection a change at `changed` may have cut or
/// joined: every leaves block a path of at most the connection distance
/// through leaves leads to from `changed`, and `changed` itself if it holds
/// leaves.
fn leaves_near(world: &(impl LeafWorld + ?Sized), changed: IVec3) -> Vec<IVec3> {
    let mut found = Vec::new();
    if holds(world, changed) == Holds::Leaves {
        found.push(changed);
    }
    let mut seen = HashSet::from([changed]);
    let mut queue = VecDeque::from([(changed, 0u32)]);
    while let Some((pos, steps)) = queue.pop_front() {
        if steps >= CONNECTION_DISTANCE {
            continue;
        }
        for face in FACES {
            let next = pos + face;
            if holds(world, next) == Holds::Leaves && seen.insert(next) {
                found.push(next);
                queue.push_back((next, steps + 1));
            }
        }
    }
    found
}

/// What one decayed leaves block at `pos` leaves lying there: a sapling of
/// its tree type, sticks, both or nothing (`game-mechanics/MISC.md`, Drops
/// of decayed leaves). Leaves with no known tree type give no sapling.
fn decay_drops(states: &BlockStates, draws: DropDraws) -> Vec<ItemStack> {
    let tree = states.get(TREE_TYPE).and_then(TreeType::from_state_value);
    let LeafDrops { sapling, sticks } = Leaves {
        tree: tree.unwrap_or(TreeType::Oak),
    }
    .decay_drops(draws);
    let mut stacks = Vec::new();
    if let (Some(tree), Some(_)) = (tree, sapling) {
        let stack = ItemStack::new(SAPLING_ID, 1);
        stacks.push(
            match BlockStates::new().with(TREE_TYPE, tree.state_value()) {
                Ok(states) => stack.with_states(states),
                Err(_) => stack,
            },
        );
    }
    if sticks > 0 {
        stacks.push(ItemStack::new(STICK_ID, sticks));
    }
    stacks
}

/// One tick of leaf decay in `world`: the leaves near the places that
/// changed, and the leaves a save put back, wait for a check; a few of them
/// are checked; and every unconnected leaves block draws its decay chance.
/// Returns whether a block changed.
pub fn tick(world: &mut (impl LeafWorld + ?Sized), decay: &mut LeafDecay) -> bool {
    for changed in world.take_leaf_changes() {
        for pos in leaves_near(world, changed) {
            decay.pending.insert(pos.into());
        }
    }
    for pos in world.take_loaded_leaves() {
        decay.pending.insert(pos.into());
    }
    for _ in 0..CHECKS_PER_TICK {
        let Some(place) = decay.pending.pop_first() else {
            break;
        };
        let pos = IVec3::from(place);
        let loose = holds(world, pos) == Holds::Leaves
            && !connected_to_log(pos, CONNECTION_DISTANCE, |at| holds(world, at));
        if loose {
            decay.loose.insert(place);
        } else {
            decay.loose.remove(&place);
        }
    }
    // Leaves broken or swept away since they were found unconnected are
    // no longer waiting.
    decay
        .loose
        .retain(|&place| holds(world, IVec3::from(place)) == Holds::Leaves);
    if decay.loose.is_empty() {
        return false;
    }
    let seed = world.seed();
    let places: Vec<IVec3> = decay.loose().collect();
    let draws = decay.draws.get_or_insert_with(|| seed.stream(DRAWS));
    let gone = decay_tick(&places, |at| holds(world, at), || draws.next_u64());
    let mut changed = false;
    for pos in gone {
        decay.loose.remove(&pos.into());
        let states = world.block_states(pos);
        if !world.remove_block(pos) {
            continue;
        }
        changed = true;
        for stack in decay_drops(&states, DropDraws::take(|| draws.next_u64())) {
            world.drop_stack(pos, stack);
        }
    }
    changed
}

/// Leaf decay in the world `W`. The world area adds it for the world it
/// shows.
pub struct LeafDecayPlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for LeafDecayPlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: LeafWorld + Resource<Mutability = Mutable>> Plugin for LeafDecayPlugin<W> {
    fn build(&self, app: &mut App) {
        app.init_resource::<LeafDecay>()
            .add_systems(FixedUpdate, decay::<W>.run_if(playing))
            .add_systems(OnExit(AppState::InGame), forget);
    }
}

/// One tick of leaf decay. The world counts as changed only when its blocks
/// change, so it is not drawn again on every tick.
fn decay<W: LeafWorld + Resource<Mutability = Mutable>>(
    mut world: ResMut<W>,
    mut decay: ResMut<LeafDecay>,
) {
    if tick(world.bypass_change_detection(), &mut decay) {
        world.set_changed();
    }
}

/// Forgets the leaves of the world the player leaves, so the next world
/// starts with none.
fn forget(mut decay: ResMut<LeafDecay>) {
    *decay = LeafDecay::default();
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;

    const LOG: &str = "wanderlands:log";

    /// A world of a few blocks, every place known unless listed as unknown.
    #[derive(Default)]
    struct TestWorld {
        blocks: HashMap<IVec3, (&'static str, BlockStates)>,
        unknown: HashSet<IVec3>,
        changes: Vec<IVec3>,
        loaded: Vec<IVec3>,
        items: Vec<(IVec3, ItemStack)>,
    }

    impl TestWorld {
        fn put(&mut self, pos: IVec3, id: &'static str) {
            let states = BlockStates::new()
                .with(TREE_TYPE, TreeType::Birch.state_value())
                .unwrap_or_default();
            self.blocks.insert(pos, (id, states));
        }

        /// Breaks the block at `pos`, as the player does.
        fn break_block(&mut self, pos: IVec3) {
            self.blocks.remove(&pos);
            self.changes.push(pos);
        }
    }

    impl LeafWorld for TestWorld {
        fn seed(&self) -> WorldSeed {
            WorldSeed::chosen(542)
        }
        fn block_id(&self, pos: IVec3) -> Option<&str> {
            self.blocks.get(&pos).map(|(id, _)| *id)
        }
        fn known(&self, pos: IVec3) -> bool {
            !self.unknown.contains(&pos)
        }
        fn block_states(&self, pos: IVec3) -> BlockStates {
            self.blocks
                .get(&pos)
                .map(|(_, states)| states.clone())
                .unwrap_or_default()
        }
        fn remove_block(&mut self, pos: IVec3) -> bool {
            self.blocks.remove(&pos).is_some()
        }
        fn drop_stack(&mut self, pos: IVec3, stack: ItemStack) {
            self.items.push((pos, stack));
        }
        fn take_leaf_changes(&mut self) -> Vec<IVec3> {
            std::mem::take(&mut self.changes)
        }
        fn take_loaded_leaves(&mut self) -> Vec<IVec3> {
            std::mem::take(&mut self.loaded)
        }
    }

    /// A trunk of `height` logs at x = z = 0 from level 0, with a 3 by 3
    /// layer of leaves around and above its top.
    fn tree(world: &mut TestWorld, height: i32) -> (Vec<IVec3>, Vec<IVec3>) {
        let logs: Vec<IVec3> = (0..height).map(|y| IVec3::new(0, y, 0)).collect();
        let mut crown = Vec::new();
        for y in [height - 1, height] {
            for x in -1..=1 {
                for z in -1..=1 {
                    let pos = IVec3::new(x, y, z);
                    if !logs.contains(&pos) {
                        crown.push(pos);
                    }
                }
            }
        }
        for &pos in &logs {
            world.put(pos, LOG);
        }
        for &pos in &crown {
            world.put(pos, leaves::ID);
        }
        (logs, crown)
    }

    /// Runs up to `most` ticks, until none of `places` holds leaves.
    fn run_until_gone(
        world: &mut TestWorld,
        decay: &mut LeafDecay,
        places: &[IVec3],
        most: u32,
    ) -> u32 {
        let mut ticks = 0;
        while ticks < most
            && places
                .iter()
                .any(|&p| world.block_id(p) == Some(leaves::ID))
        {
            tick(world, decay);
            ticks += 1;
        }
        ticks
    }

    // 3 in 4096 at each tick: one leaves block outlives 30 000 ticks with a
    // chance of about e^-22, so a crown of a few dozen leaves is gone long
    // before (game-mechanics/MISC.md, Decay).
    const MOST_TICKS: u32 = 30_000;

    #[test]
    fn a_crown_whose_trunk_is_broken_decays_until_none_is_left() {
        let mut world = TestWorld::default();
        let (logs, crown) = tree(&mut world, 4);
        let mut decay = LeafDecay::default();
        for &log in &logs {
            world.break_block(log);
        }
        run_until_gone(&mut world, &mut decay, &crown, MOST_TICKS);
        assert!(
            crown.iter().all(|&p| world.block_id(p).is_none()),
            "every leaves block of the crown decayed"
        );
    }

    #[test]
    fn leaves_still_connected_to_a_log_never_decay() {
        let mut world = TestWorld::default();
        let (logs, crown) = tree(&mut world, 4);
        let mut decay = LeafDecay::default();
        // Breaking the lowest log changes a place near the crown's leaves,
        // but the logs above still hold them.
        world.break_block(logs[0]);
        // Breaking a leaves block of the crown is a change among them too.
        world.break_block(crown[0]);
        for _ in 0..MOST_TICKS {
            tick(&mut world, &mut decay);
        }
        assert!(
            crown[1..]
                .iter()
                .all(|&p| world.block_id(p) == Some(leaves::ID)),
            "the connected leaves stay"
        );
        assert!(world.items.is_empty(), "nothing decayed, nothing dropped");
    }

    #[test]
    fn leaves_joined_to_a_log_again_before_they_decay_stay() {
        let mut world = TestWorld::default();
        let (logs, crown) = tree(&mut world, 4);
        let mut decay = LeafDecay::default();
        let top = logs[logs.len() - 1];
        world.break_block(top);
        tick(&mut world, &mut decay);
        assert!(decay.loose().count() > 0, "the crown lost its log");
        // The player puts a log back where the top log was, before any
        // leaves block decayed.
        world.put(top, LOG);
        world.changes.push(top);
        let joined: Vec<IVec3> = crown
            .iter()
            .copied()
            .filter(|&p| world.block_id(p) == Some(leaves::ID))
            .collect();
        assert!(!joined.is_empty(), "leaves were left to join");
        for _ in 0..MOST_TICKS {
            tick(&mut world, &mut decay);
        }
        assert!(
            joined
                .iter()
                .all(|&p| world.block_id(p) == Some(leaves::ID)),
            "the joined leaves stay"
        );
        assert_eq!(decay.loose().count(), 0, "none waits to decay");
    }

    #[test]
    fn unconnected_leaves_a_save_put_back_decay() {
        // A crown with no trunk, as a save that was made after the trunk was
        // broken holds it: nothing changed in play since it was loaded.
        let mut world = TestWorld::default();
        let (logs, crown) = tree(&mut world, 4);
        for log in logs {
            world.blocks.remove(&log);
        }
        world.loaded = crown.clone();
        let mut decay = LeafDecay::default();
        run_until_gone(&mut world, &mut decay, &crown, MOST_TICKS);
        assert!(
            crown.iter().all(|&p| world.block_id(p).is_none()),
            "the loaded unconnected leaves decayed"
        );
    }

    #[test]
    fn leaves_beside_a_chunk_that_is_not_made_are_kept() {
        let mut world = TestWorld::default();
        let leaves_at = IVec3::new(5, 5, 5);
        world.put(leaves_at, leaves::ID);
        world.unknown.insert(leaves_at + IVec3::X);
        world.changes.push(leaves_at - IVec3::X);
        let mut decay = LeafDecay::default();
        for _ in 0..MOST_TICKS {
            tick(&mut world, &mut decay);
        }
        assert_eq!(
            world.block_id(leaves_at),
            Some(leaves::ID),
            "the unmade chunk could hold its log"
        );
    }

    #[test]
    fn decayed_leaves_give_only_saplings_of_their_tree_type_and_sticks() {
        // game-mechanics/MISC.md: decayed leaves give the scissors' drops, a
        // sapling of their own tree type or 1 or 2 sticks.
        let mut world = TestWorld::default();
        let mut decay = LeafDecay::default();
        let mut crown = Vec::new();
        for x in 0..16 {
            for z in 0..16 {
                let pos = IVec3::new(x, 50, z);
                world.put(pos, leaves::ID);
                crown.push(pos);
            }
        }
        world.loaded = crown.clone();
        run_until_gone(&mut world, &mut decay, &crown, MOST_TICKS * 2);
        assert!(crown.iter().all(|&p| world.block_id(p).is_none()));
        let birch = BlockStates::new()
            .with(TREE_TYPE, TreeType::Birch.state_value())
            .unwrap_or_default();
        for (pos, stack) in &world.items {
            assert!(crown.contains(pos), "{stack:?} lies where leaves decayed");
            let sapling = stack.id == SAPLING_ID && stack.count == 1 && stack.states == birch;
            let sticks = stack.id == STICK_ID && (1..=2).contains(&stack.count);
            assert!(sapling || sticks, "{stack:?}");
        }
    }
}

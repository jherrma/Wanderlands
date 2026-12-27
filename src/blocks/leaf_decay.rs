//! Leaf decay in the running world (issue #542): leaves that are not
//! connected to a log decay at random, one after another, and leave the
//! drops of decayed leaves (`game-mechanics/MISC.md`, Trees: leaves and
//! saplings). The rules themselves (what holds leaves and how far away, the
//! chance and what becomes of leaves that decay) are in the script
//! `data/scripts/core/leaf_decay.lua`. This area finds the leaves that nothing
//! holds and draws for them at every tick, and asks the script only about those
//! that decay.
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
//! - A check that finds a log settles all the leaves that log holds at once,
//!   and the checks of a tick stop after a number of places looked at, so the
//!   many leaves of a loaded world never hold up a tick (issue #1006).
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

use crate::blocks::access::BlockAccess;
use crate::blocks::breaking::drops_by_itself;
use std::cell::Cell;
use std::collections::{BTreeSet, HashSet, VecDeque};
use std::marker::PhantomData;

use bevy::ecs::component::Mutable;
use bevy::prelude::*;

use crate::app_state::{AppState, playing};
use crate::blocks::kinds::leaves::{self, Holds, connected_to_log, log_connected_to};
use crate::day_night::PlayTime;
use crate::faces::FACES;
use crate::messages::MessageLog;
use crate::scripting::ScriptError;
use crate::scripting::block_changes::{Around, Gives};
use crate::scripting::leaf_decay::DecayScript;
use crate::scripting::stopped::answer;
use crate::worldgen::{SeedStream, WorldSeed};

/// The name of the seeded stream the decay draws come from (`AGENTS.md`
/// rule 27).
const DRAWS: &str = "leaves_decay";

/// After how many places looked at no further check starts in a tick. Leaves
/// still waiting are checked at the next ticks. A technical choice: a small
/// part of a frame, even in a debug build.
const LOOKS_PER_TICK: usize = 1024;

/// What leaf decay needs of the world it works in. The world area
/// implements it for the world it shows.
pub trait LeafWorld: BlockAccess {
    /// The seed of the world, for the stream of decay draws.
    fn seed(&self) -> WorldSeed;
    /// Whether the block at `pos` is known: false for a place in a chunk
    /// that is not made, which could hold a log.
    fn known(&self, pos: IVec3) -> bool;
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

/// What the place `pos` holds for the connection of leaves, which `log` holds.
/// A place whose block is not known counts as a log, so leaves are never lost
/// to a chunk that is not made.
fn holds(world: &impl LeafWorld, log: &str, pos: IVec3) -> Holds {
    if !world.known(pos) {
        return Holds::Log;
    }
    match world.block_id(pos) {
        Some(leaves::ID) => Holds::Leaves,
        Some(id) if id == log => Holds::Log,
        _ => Holds::Other,
    }
}

/// Every leaves block that a path of at most `within` steps through leaves
/// leads to from `start`, and `start` itself if it holds leaves: the
/// leaves a log at `start` holds, and those whose connection a change at
/// `start` may have cut or joined.
fn leaves_near(start: IVec3, within: u32, at: impl Fn(IVec3) -> Holds) -> Vec<IVec3> {
    let mut found = Vec::new();
    if at(start) == Holds::Leaves {
        found.push(start);
    }
    let mut seen = HashSet::from([start]);
    let mut queue = VecDeque::from([(start, 0u32)]);
    while let Some((pos, steps)) = queue.pop_front() {
        if steps >= within {
            continue;
        }
        for face in FACES {
            let next = pos + face;
            if at(next) == Holds::Leaves && seen.insert(next) {
                found.push(next);
                queue.push_back((next, steps + 1));
            }
        }
    }
    found
}

/// One tick of leaf decay in `world`: the leaves near the places that
/// changed, and the leaves a save put back, wait for a check; a few of them
/// are checked; and every unconnected leaves block draws its decay chance, by
/// the rule of `script`, which is asked at the tick `now` what becomes of those
/// that decay. Returns whether a block changed. The error of a script that fails
/// is given once; no leaves decay then.
pub fn tick(
    world: &mut impl LeafWorld,
    decay: &mut LeafDecay,
    script: &mut DecayScript,
    now: u64,
) -> Result<bool, ScriptError> {
    // Taken also when no leaves decay, so that they do not pile up.
    let (changes, loaded) = (world.take_leaf_changes(), world.take_loaded_leaves());
    let Some((rule, script)) = script.ready()? else {
        return Ok(false);
    };
    for changed in changes {
        for pos in leaves_near(changed, rule.within, |at| holds(world, rule.held_by, at)) {
            decay.pending.insert(pos.into());
        }
    }
    for pos in loaded {
        decay.pending.insert(pos.into());
    }
    let looks = Cell::new(0);
    let look = |at| {
        looks.set(looks.get() + 1);
        holds(world, rule.held_by, at)
    };
    while looks.get() < LOOKS_PER_TICK {
        let Some(place) = decay.pending.pop_first() else {
            break;
        };
        let pos = IVec3::from(place);
        if look(pos) != Holds::Leaves {
            decay.loose.remove(&place);
        } else if let Some(log) = log_connected_to(pos, rule.within, look) {
            for held in leaves_near(log, rule.within, look) {
                decay.pending.remove(&held.into());
                decay.loose.remove(&held.into());
            }
        } else {
            decay.loose.insert(place);
        }
    }
    // Leaves broken or swept away since they were found unconnected are
    // no longer waiting.
    decay
        .loose
        .retain(|&place| holds(world, rule.held_by, IVec3::from(place)) == Holds::Leaves);
    if decay.loose.is_empty() {
        return Ok(false);
    }
    let seed = world.seed();
    let draws = decay.draws.get_or_insert_with(|| seed.stream(DRAWS));
    let held = |pos| connected_to_log(pos, rule.within, |at| holds(world, rule.held_by, at));
    // Each leaves block takes its own draw, so they go one after another. The
    // connection is searched only for a draw that is a hit: the outcome is the
    // same, and most draws spare the search.
    let decaying: Vec<IVec3> = (decay.loose.iter().copied().map(IVec3::from))
        .filter(|&pos| rule.hit(draws.next_u64()) && !held(pos))
        .collect();
    let around = Around {
        world: &*world,
        seed,
        now,
    };
    let Some(answers) = script.goes(around, decaying.iter().map(|&pos| (pos, ())))? else {
        return Ok(false);
    };
    let mut changed = false;
    // Those left over, and those the script lets stay, draw again.
    for (pos, gives) in decaying.into_iter().zip(answers) {
        let Some(gives) = gives else {
            continue;
        };
        decay.loose.remove(&pos.into());
        let states = world.block_states(pos);
        if !world.remove_block(pos) {
            continue;
        }
        changed = true;
        let drops = match gives {
            Gives::Nothing => Vec::new(),
            Gives::RightTool => drops_by_itself(leaves::ID, &states, || draws.next_u64()),
        };
        for stack in drops {
            world.drop_item(pos, stack);
        }
    }
    Ok(changed)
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
            .init_resource::<DecayScript>()
            .add_systems(FixedUpdate, decay::<W>.run_if(playing))
            .add_systems(OnExit(AppState::InGame), forget);
    }
}

/// One tick of leaf decay. The world counts as changed only when its blocks
/// change, so it is not drawn again on every tick.
fn decay<W: LeafWorld + Resource<Mutability = Mutable>>(
    mut world: ResMut<W>,
    mut decay: ResMut<LeafDecay>,
    mut script: ResMut<DecayScript>,
    time: Option<Res<PlayTime>>,
    mut messages: Option<ResMut<MessageLog>>,
) {
    let now = time.map_or(0, |time| time.now());
    let ran = tick(
        world.bypass_change_detection(),
        &mut decay,
        &mut script,
        now,
    );
    if answer(ran.map(Some), &mut messages) == Some(true) {
        world.set_changed();
    }
}

/// Forgets the leaves of the world the player leaves, so the next world
/// starts with none, and its script starts anew.
fn forget(mut decay: ResMut<LeafDecay>, mut script: ResMut<DecayScript>) {
    *decay = LeafDecay::default();
    *script = DecayScript::default();
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use super::*;
    use crate::blocks::kinds::sapling::SAPLING_ITEM_ID;
    use crate::blocks::state::BlockStates;
    use crate::blocks::state::TREE_TYPE;
    use crate::blocks::tree_type::TreeType;
    use crate::crafting::recipes::STICK_ID;
    use crate::items::stack::ItemStack;

    const LOG: &str = "wanderlands:block:log";

    thread_local! {
        /// The script of the game. It keeps nothing from one call to the next.
        static SCRIPT: RefCell<DecayScript> = RefCell::new(DecayScript::default());
    }

    /// One tick of leaf decay by the script of the game.
    fn tick(world: &mut TestWorld, decay: &mut LeafDecay) {
        let ran = SCRIPT.with_borrow_mut(|script| super::tick(world, decay, script, 0));
        assert!(ran.is_ok(), "{ran:?}");
    }

    /// A world of a few blocks, every place known unless listed as unknown.
    #[derive(Default)]
    struct TestWorld {
        blocks: HashMap<IVec3, (&'static str, BlockStates)>,
        unknown: HashSet<IVec3>,
        changes: Vec<IVec3>,
        loaded: Vec<IVec3>,
        items: Vec<(IVec3, ItemStack)>,
        /// How many places were looked at.
        looks: Cell<usize>,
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

    impl BlockAccess for TestWorld {
        fn block_id(&self, pos: IVec3) -> Option<&str> {
            self.blocks.get(&pos).map(|(id, _)| *id)
        }

        fn block_states(&self, pos: IVec3) -> BlockStates {
            self.blocks
                .get(&pos)
                .map(|(_, states)| states.clone())
                .unwrap_or_default()
        }

        fn holds(&self, pos: IVec3) -> bool {
            !self.unknown.contains(&pos)
        }

        fn remove_block(&mut self, pos: IVec3) -> bool {
            self.blocks.remove(&pos).is_some()
        }

        /// Leaf decay never puts a block.
        fn put_block(&mut self, _pos: IVec3, _id: &str) -> bool {
            false
        }

        fn drop_item(&mut self, pos: IVec3, stack: ItemStack) {
            self.items.push((pos, stack));
        }
    }

    impl LeafWorld for TestWorld {
        fn seed(&self) -> WorldSeed {
            WorldSeed::chosen(542)
        }
        fn known(&self, pos: IVec3) -> bool {
            self.looks.set(self.looks.get() + 1);
            !self.unknown.contains(&pos)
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
    fn the_leaves_of_a_loaded_wood_never_hold_up_a_tick() {
        // Issue #1006: after a saved world was opened, the checks of its
        // leaves made every tick long, and the view stuttered.
        let mut world = TestWorld::default();
        for tree in 0..40 {
            let trunk = IVec3::new(tree * 12, 0, 0);
            for x in -4_i32..=4 {
                for y in -4_i32..=4 {
                    for z in -4_i32..=4 {
                        if x.abs() + y.abs() + z.abs() <= 4 {
                            world.put(trunk + IVec3::new(x, y, z), leaves::ID);
                            world.loaded.push(trunk + IVec3::new(x, y, z));
                        }
                    }
                }
            }
            world.put(trunk, LOG);
        }
        let leaves = world.loaded.len();
        let mut decay = LeafDecay::default();
        let (mut ticks, mut most) = (0, 0);
        while ticks == 0 || decay.pending() > 0 {
            world.looks.set(0);
            tick(&mut world, &mut decay);
            most = most.max(world.looks.get());
            ticks += 1;
        }
        // No spec gives a number: both limits are our own pick, far below what
        // a player notices.
        assert!(most <= 4_000, "a tick looked at {most} places");
        assert!(ticks <= leaves / 100, "{leaves} leaves took {ticks} ticks");
        assert_eq!(decay.loose().count(), 0, "every crown has its log");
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
    fn a_script_that_lets_leaves_stay_or_fails_leaves_them_where_they_are() {
        // AGENTS.md rules 28 and 35: the error is given once.
        let rule = "function decays() return { held_by = 'wanderlands:block:log', within = 6, \
             chance = 1, out_of = 1 } end";
        let at = IVec3::new(5, 5, 5);
        for (becomes, fails, left) in [
            ("return { take = true }", false, false),
            ("return nil", false, true),
            ("return { set = {} }", true, true),
            ("error('no')", true, true),
        ] {
            let mut world = TestWorld::default();
            world.put(at, leaves::ID);
            world.loaded.push(at);
            let source = format!("{rule} function becomes() {becomes} end");
            let mut script = DecayScript::of(("test", &source));
            let mut decay = LeafDecay::default();
            let ran = super::tick(&mut world, &mut decay, &mut script, 0);
            assert_eq!(ran.is_err(), fails, "{becomes}");
            assert_eq!(world.block_id(at).is_some(), left, "{becomes}");
            world.changes.push(at);
            let ran = super::tick(&mut world, &mut decay, &mut script, 1);
            assert_eq!(ran, Ok(false), "{becomes}: nothing more happens");
            assert!(world.changes.is_empty(), "{becomes}: changes pile up");
            assert_eq!(world.block_id(at).is_some(), left, "{becomes}");
            assert!(world.items.is_empty(), "{becomes}: gives nothing");
        }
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
            let sapling = stack.id == SAPLING_ITEM_ID && stack.count == 1 && stack.states == birch;
            let sticks = stack.id == STICK_ID && (1..=2).contains(&stack.count);
            assert!(sapling || sticks, "{stack:?}");
        }
    }
}

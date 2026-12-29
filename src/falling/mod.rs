//! Falling blocks: sand and gravel fall when the place below them lets them
//! (`specification/FALLING-BLOCKS.md`). A block starts to fall when a place
//! at it or next to it changes, so a freshly made world stays at rest. While
//! it falls it is not in the grid: the place it left is air, and nothing can
//! break it. It falls at the speed of `game-mechanics/FALLING-BLOCKS.md`,
//! Fall speed, and becomes a placed block again where it lands.
//!
//! Which blocks fall and what a falling block does to those in its way, and so
//! when it starts to fall and what breaks it, is in the scripts
//! (`data/scripts/core/blocks.lua`, `data/scripts/core/falling.lua`). This area
//! finds the blocks that may fall, moves them, and carries that out.
//!
//! A falling block that lands on the player hurts the player (`hurt`).
//!
//! The falling area does not know which world it works in: the world area
//! implements [`FallingWorld`] for the world it shows and adds
//! [`FallingPlugin`] for it.

pub mod hurt;

use std::collections::BTreeSet;
use std::marker::PhantomData;

use bevy::ecs::component::Mutable;
use bevy::prelude::*;

use crate::app_state::{AppState, playing, rules_run_here};
use crate::blocks::access::BlockAccess;
use crate::blocks::breaking::{drop_roll, drop_stacks};
use crate::blocks::def::falls;
use crate::blocks::place::break_resting_on;
use crate::blocks::state::BlockStates;
use crate::combat::burning::PlayerBurns;
use crate::faces::FACES;
use crate::items::stack::ItemStack;
use crate::player::PlayerSuffers;
use crate::player::movement::Body;
use crate::scripting::content::active;
use crate::scripting::each_world::ScriptsOfEachWorld;
use crate::scripting::falling::Meets;
use crate::scripting::falls::FallsScript;

/// Gravity on a falling block, in blocks per tick squared
/// (`game-mechanics/FALLING-BLOCKS.md`, Fall speed).
pub const GRAVITY: f32 = 0.04;
/// The share of its speed a falling block keeps each tick
/// (`game-mechanics/FALLING-BLOCKS.md`, Fall speed: vertical drag).
pub const DRAG: f32 = 0.98;
/// The fastest a block falls, in blocks per tick
/// (`game-mechanics/FALLING-BLOCKS.md`, Fall speed: terminal speed). It
/// follows from the two above: gravity, then drag, each tick.
pub const TERMINAL_SPEED: f32 = 1.96;

/// What falling needs of the world it works in. The world area implements it
/// for the world it shows.
/// A place the world does not hold holds a block up, as bedrock does at the
/// bottom.
pub trait FallingWorld: BlockAccess {
    /// Whether a place changed since the last [`FallingWorld::take_changed`].
    fn has_changed(&self) -> bool;
    /// The places that changed since the last call, each once, and forgets
    /// them. A freshly made world has no changed places.
    fn take_changed(&mut self) -> Vec<IVec3>;
    /// Whether a block at `place`, a square `body` reaches into, overlaps
    /// the body. A world that knows no shapes has full blocks only, which is
    /// the default.
    fn overlaps(&self, place: IVec3, _body: &Body) -> bool {
        self.block_id(place).is_some()
    }
}

/// One block while it falls: not in the grid, moving down its column.
#[derive(Debug, Clone, PartialEq)]
pub struct FallingBlock {
    /// Tells this falling block apart from the others while it falls.
    pub serial: u64,
    /// The full id of the block.
    pub id: String,
    /// The column it falls in: x and z of its place.
    pub column: IVec2,
    /// The level it started to fall from.
    pub from: i32,
    /// The level of its bottom face now.
    pub bottom: f32,
    /// The level of its bottom face one tick ago, for drawing between ticks.
    pub previous: f32,
    /// How fast it falls, in blocks per tick.
    pub speed: f32,
}

impl FallingBlock {
    /// The block `id` starting to fall from `pos`, at rest.
    pub fn starting(serial: u64, id: &str, pos: IVec3) -> Self {
        let bottom = pos.y as f32;
        Self {
            serial,
            id: id.to_owned(),
            column: IVec2::new(pos.x, pos.z),
            from: pos.y,
            bottom,
            previous: bottom,
            speed: 0.0,
        }
    }

    /// One tick of falling through open space: gravity speeds the block up,
    /// drag slows it, and it moves down by its new speed.
    pub fn step(&mut self) {
        self.previous = self.bottom;
        self.speed = (self.speed + GRAVITY) * DRAG;
        self.bottom -= self.speed;
    }

    /// The place at `level` in its column.
    fn place(&self, level: i32) -> IVec3 {
        IVec3::new(self.column.x, level, self.column.y)
    }

    /// Its bottom drawn `fraction` of the way from the last tick to this one.
    pub fn drawn_bottom(&self, fraction: f32) -> f32 {
        self.previous + (self.bottom - self.previous) * fraction
    }
}

/// The blocks that are falling now.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct FallingBlocks {
    pub blocks: Vec<FallingBlock>,
    /// The serial the next falling block gets.
    next_serial: u64,
}

/// What happens when a falling block comes to the place `pos`. A place outside
/// the world holds it up.
fn meets(world: &(impl FallingWorld + ?Sized), pos: IVec3) -> Meets {
    if !world.holds(pos) {
        return Meets::Land;
    }
    active().meets_falling(world.block_id(pos))
}

/// Whether a falling block can be in the place `pos`: it holds air, water or
/// a replaceable block such as grass (`specification/FALLING-BLOCKS.md`,
/// When a block falls).
pub fn lets_fall(world: &(impl FallingWorld + ?Sized), pos: IVec3) -> bool {
    meets(world, pos).lets_fall()
}

impl FallingBlocks {
    /// Starts the falls that the changed places of `world` cause: every
    /// falling block at or next to a changed place whose place below lets it
    /// fall, together with the falling blocks resting on it, lowest first.
    /// Returns whether a block left the world.
    fn start(&mut self, world: &mut (impl FallingWorld + ?Sized)) -> bool {
        let mut near = BTreeSet::new();
        for pos in world.take_changed() {
            near.insert(<(i32, i32, i32)>::from(pos));
            for offset in FACES {
                near.insert((pos + offset).into());
            }
        }
        let mut started = false;
        for pos in near.into_iter().map(IVec3::from) {
            let falls_here = world.block_id(pos).is_some_and(falls);
            if !falls_here || !lets_fall(world, pos - IVec3::Y) {
                continue;
            }
            let mut place = pos;
            while let Some(id) = world
                .block_id(place)
                .filter(|id| falls(id))
                .map(str::to_owned)
            {
                if !world.remove_block(place) {
                    break;
                }
                // A torch set on it would hang in the air: it breaks into its
                // drop (`game-mechanics/BLOCKS.md`, Blocks: shapes). So does
                // a door standing on it (`specification/BLOCKS.md`, Wooden
                // door).
                break_resting_on(world, place);
                let serial = self.next_serial;
                self.next_serial = self.next_serial.wrapping_add(1);
                self.blocks.push(FallingBlock::starting(serial, &id, place));
                started = true;
                place += IVec3::Y;
            }
        }
        started
    }
}

/// How the fall of one block ended.
#[derive(Debug, Clone, PartialEq)]
pub enum Ending {
    /// It landed at `place` and is a placed block again, `fallen` places
    /// below the place it started from.
    Landed {
        place: IVec3,
        id: String,
        fallen: u32,
    },
    /// The first block it could not pass was a bed, or passable, such as a
    /// sapling or a torch: it did not land but broke at `place`, leaving `drops` as items
    /// (`specification/FALLING-BLOCKS.md`, How a block lands).
    Broke {
        place: IVec3,
        id: String,
        drops: Vec<ItemStack>,
    },
}

/// The fall of one block ended. Written once for each falling block that
/// landed or broke, so that other areas can act on it.
#[derive(Message, Debug, Clone, PartialEq)]
pub struct FallEnded(pub Ending);

/// What a tick of falling did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ticked {
    /// Whether the world's blocks changed.
    pub changed: bool,
    /// The falls that ended, in the order they ended.
    pub endings: Vec<Ending>,
}

/// Moves `block` one tick down. When it reaches a place it cannot pass, it
/// lands in the free place above and becomes a placed block again. Returns
/// how its fall ended, if it did.
fn advance(world: &mut (impl FallingWorld + ?Sized), block: &mut FallingBlock) -> Option<Ending> {
    let from = block.bottom.floor() as i32;
    block.step();
    let to = block.bottom.floor() as i32;
    for level in (to..=from).rev() {
        if let Some(ending) = come_to(world, block, level) {
            return Some(ending);
        }
    }
    None
}

/// `block` comes to `level` of its column. It passes, and what it crushes there
/// is removed, or its fall ends in the place above; then returns how.
fn come_to(
    world: &mut (impl FallingWorld + ?Sized),
    block: &FallingBlock,
    level: i32,
) -> Option<Ending> {
    let pos = block.place(level);
    match meets(world, pos) {
        Meets::Pass => None,
        Meets::Crush => {
            world.remove_block(pos);
            None
        }
        Meets::Break => Some(break_up(world, block, level + 1)),
        Meets::Land => Some(land(world, block, level + 1)),
    }
}

/// Ends the fall of `block` at `level` of its column, above a bed or a passable
/// block, such as a sapling or a torch: it breaks as if the player had broken it
/// by hand (`BLOCKS.md`), and its drop lies where it broke.
fn break_up(world: &mut (impl FallingWorld + ?Sized), block: &FallingBlock, level: i32) -> Ending {
    let place = block.place(level);
    let roll = drop_roll(place, block.serial);
    let drops = drop_stacks(&block.id, &BlockStates::new(), None, roll);
    for stack in &drops {
        world.drop_item(place, stack.clone());
    }
    Ending::Broke {
        place,
        id: block.id.clone(),
        drops,
    }
}

/// Ends the fall of `block` at `level` of its column, the free place above
/// the first block it cannot pass: it is put back in the grid there, removing
/// the water or replaceable block that was there.
fn land(world: &mut (impl FallingWorld + ?Sized), block: &FallingBlock, level: i32) -> Ending {
    let place = block.place(level);
    if world.block_id(place).is_some() {
        world.remove_block(place);
    }
    if !world.put_block(place, &block.id) {
        warn!("a falling {} could not land at {place}", block.id);
    }
    Ending::Landed {
        place,
        id: block.id.clone(),
        fallen: u32::try_from(block.from - level).unwrap_or(0),
    }
}

/// One tick of falling in `world`: blocks at or next to a changed place
/// start to fall, with every falling block resting on them, then every
/// falling block moves, the lowest first, and those that reach a block they
/// cannot pass land or break.
pub fn tick(world: &mut (impl FallingWorld + ?Sized), falling: &mut FallingBlocks) -> Ticked {
    let mut ticked = Ticked {
        changed: falling.start(world),
        endings: Vec::new(),
    };
    // The lowest first, so a block of a column lands on the one below it.
    falling
        .blocks
        .sort_by(|a, b| a.bottom.total_cmp(&b.bottom).then(a.serial.cmp(&b.serial)));
    let mut still = Vec::with_capacity(falling.blocks.len());
    for mut block in std::mem::take(&mut falling.blocks) {
        match advance(world, &mut block) {
            Some(ending) => {
                ticked.changed = true;
                ticked.endings.push(ending);
            }
            None => still.push(block),
        }
    }
    falling.blocks = still;
    ticked
}

/// Lands every falling block at once where it would have landed, so none is
/// lost when the player leaves the world (`specification/FALLING-BLOCKS.md`,
/// Rules).
pub fn settle_all(world: &mut (impl FallingWorld + ?Sized), falling: &mut FallingBlocks) -> Ticked {
    falling
        .blocks
        .sort_by(|a, b| a.bottom.total_cmp(&b.bottom).then(a.serial.cmp(&b.serial)));
    let mut ticked = Ticked {
        changed: !falling.blocks.is_empty(),
        endings: Vec::new(),
    };
    for block in std::mem::take(&mut falling.blocks) {
        let mut level = block.bottom.floor() as i32;
        let ending = loop {
            match come_to(world, &block, level) {
                Some(ending) => break ending,
                None => level -= 1,
            }
        };
        ticked.endings.push(ending);
    }
    ticked
}

/// Falling blocks in the world `W`. The world area adds it for the world it
/// shows.
pub struct FallingPlugin<W>(PhantomData<fn() -> W>);

impl<W> Default for FallingPlugin<W> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<W: FallingWorld + Resource<Mutability = Mutable>> Plugin for FallingPlugin<W> {
    fn build(&self, app: &mut App) {
        app.init_resource::<FallingBlocks>()
            .init_script::<FallsScript>()
            .add_message::<FallEnded>()
            .add_systems(
                FixedUpdate,
                (
                    fall::<W>,
                    hurt::hurt_player::<W>
                        .after(PlayerBurns)
                        .in_set(PlayerSuffers),
                )
                    .chain()
                    .run_if(playing),
            )
            .add_systems(OnExit(AppState::InGame), settle::<W>.run_if(rules_run_here));
    }
}

/// One tick of falling. The world counts as changed only when its blocks
/// change, so it is not drawn again on every tick.
fn fall<W: FallingWorld + Resource<Mutability = Mutable>>(
    mut world: ResMut<W>,
    mut falling: ResMut<FallingBlocks>,
    mut ended: MessageWriter<FallEnded>,
) {
    if !world.has_changed() && falling.blocks.is_empty() {
        return;
    }
    let ticked = tick(world.bypass_change_detection(), &mut falling);
    if ticked.changed {
        world.set_changed();
    }
    ended.write_batch(ticked.endings.into_iter().map(FallEnded));
}

/// Lands every falling block when the player leaves the world.
fn settle<W: FallingWorld + Resource<Mutability = Mutable>>(
    mut world: ResMut<W>,
    mut falling: ResMut<FallingBlocks>,
    mut ended: MessageWriter<FallEnded>,
) {
    let ticked = settle_all(world.bypass_change_detection(), &mut falling);
    if ticked.changed {
        world.set_changed();
    }
    ended.write_batch(ticked.endings.into_iter().map(FallEnded));
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::{BTreeSet, HashMap};

    use super::*;
    use crate::blocks::breaking::WATER_ID;
    use crate::blocks::kinds::bed::BED;
    use crate::blocks::kinds::torch;
    use crate::crafting::recipes::FLINT_ID;

    const SAND: &str = "wanderlands:block:sand";
    /// The item sand drops (`game-mechanics/BLOCKS.md`, Ids).
    const SAND_ITEM: &str = "wanderlands:item:sand";
    const GRAVEL: &str = "wanderlands:block:gravel";
    const GRAVEL_ITEM: &str = "wanderlands:item:gravel";
    const STONE: &str = "wanderlands:block:stone";
    const DIRT: &str = "wanderlands:block:dirt";
    const GRASS: &str = "wanderlands:block:grass";
    const SAPLING: &str = "wanderlands:block:sapling";

    /// A world of a few blocks for the tests: level 0 and up, every place
    /// never set is air. It has no top: the falling area does not know the
    /// world height, and the world's own `holds` keeps a block below its top
    /// (tested in the world area).
    #[derive(Resource, Debug, Default)]
    pub(crate) struct TestWorld {
        blocks: HashMap<IVec3, String>,
        /// The states of the blocks that have any.
        states: HashMap<IVec3, crate::blocks::state::BlockStates>,
        changed: BTreeSet<(i32, i32, i32)>,
        /// The items left lying in the world: place, full id and count.
        pub(crate) items: Vec<(IVec3, String, u32)>,
    }

    impl TestWorld {
        /// A world as world generation leaves it: these blocks, and no place
        /// changed yet.
        pub(crate) fn made(blocks: &[(IVec3, &str)]) -> Self {
            let blocks = blocks
                .iter()
                .map(|&(pos, id)| (pos, id.to_owned()))
                .collect();
            Self {
                blocks,
                states: HashMap::new(),
                changed: BTreeSet::new(),
                items: Vec::new(),
            }
        }

        pub(crate) fn at(&self, pos: IVec3) -> Option<&str> {
            self.blocks.get(&pos).map(String::as_str)
        }

        /// The ids in a column from `low` to `high`, `None` for air.
        fn column(&self, x: i32, z: i32, low: i32, high: i32) -> Vec<Option<&str>> {
            (low..=high).map(|y| self.at(IVec3::new(x, y, z))).collect()
        }

        fn count(&self, id: &str) -> usize {
            self.blocks.values().filter(|kind| *kind == id).count()
        }
    }

    impl BlockAccess for TestWorld {
        fn block_id(&self, pos: IVec3) -> Option<&str> {
            self.blocks.get(&pos).map(String::as_str)
        }

        fn block_states(&self, pos: IVec3) -> crate::blocks::state::BlockStates {
            self.states.get(&pos).cloned().unwrap_or_default()
        }

        fn holds(&self, pos: IVec3) -> bool {
            pos.y >= 0
        }

        fn remove_block(&mut self, pos: IVec3) -> bool {
            self.states.remove(&pos);
            let removed = self.blocks.remove(&pos).is_some();
            if removed {
                self.changed.insert(pos.into());
            }
            removed
        }

        fn drop_item(&mut self, pos: IVec3, stack: ItemStack) {
            self.items.push((pos, stack.id, stack.count));
        }

        fn put_block(&mut self, pos: IVec3, id: &str) -> bool {
            if !self.holds(pos) || self.blocks.contains_key(&pos) {
                return false;
            }
            self.blocks.insert(pos, id.to_owned());
            self.changed.insert(pos.into());
            true
        }
    }

    impl FallingWorld for TestWorld {
        fn has_changed(&self) -> bool {
            !self.changed.is_empty()
        }

        fn take_changed(&mut self) -> Vec<IVec3> {
            std::mem::take(&mut self.changed)
                .into_iter()
                .map(IVec3::from)
                .collect()
        }
    }

    /// Ground: stone from level 0 up to and including `top` in a 3 by 3
    /// square of columns round (0, 0).
    pub(crate) fn ground(top: i32) -> Vec<(IVec3, &'static str)> {
        let mut blocks = Vec::new();
        for x in -1..=1 {
            for z in -1..=1 {
                for y in 0..=top {
                    blocks.push((IVec3::new(x, y, z), STONE));
                }
            }
        }
        blocks
    }

    /// Runs ticks until no block falls, at most `limit` of them. Returns
    /// how many ran.
    fn run_to_rest(world: &mut TestWorld, falling: &mut FallingBlocks, limit: u32) -> u32 {
        for ticks in 1..=limit {
            tick(world, falling);
            if falling.blocks.is_empty() && !world.has_changed() {
                return ticks;
            }
        }
        limit
    }

    #[test]
    fn each_tick_gravity_then_drag_set_the_speed_and_the_block_moves_by_it() {
        // game-mechanics/FALLING-BLOCKS.md, Fall speed: gravity 0.04 blocks
        // per tick squared and drag 0.98 per tick. The terminal speed it
        // states, 1.96 = 0.04 * 0.98 / (1 - 0.98), is the speed that gravity
        // then drag leave unchanged, so that is the order of the two.
        let mut block = FallingBlock::starting(0, SAND, IVec3::new(0, 200, 0));
        let mut speed = 0.0_f32;
        let mut bottom = 200.0_f32;
        for n in 1..=200 {
            block.step();
            speed = (speed + 0.04) * 0.98;
            bottom -= speed;
            assert!(
                (block.speed - speed).abs() < 1e-5,
                "tick {n}: speed {} not {speed}",
                block.speed
            );
            assert!(
                (block.bottom - bottom).abs() < 1e-3,
                "tick {n}: bottom {} not {bottom}",
                block.bottom
            );
        }
    }

    #[test]
    fn a_block_falls_ever_faster_up_to_the_terminal_speed_and_never_beyond() {
        // game-mechanics/FALLING-BLOCKS.md: terminal speed 1.96 blocks per tick.
        let mut block = FallingBlock::starting(0, SAND, IVec3::new(0, 200, 0));
        let mut last = 0.0;
        for n in 1..=400 {
            block.step();
            assert!(
                block.speed > last || block.speed == 1.96,
                "tick {n}: faster"
            );
            assert!(block.speed <= 1.96 + 1e-4, "tick {n}: {}", block.speed);
            last = block.speed;
        }
        assert!((block.speed - 1.96).abs() < 0.01, "near the terminal speed");
    }

    #[test]
    fn breaking_the_block_under_sand_makes_it_fall_smoothly_and_leaves_air() {
        let mut blocks = ground(9);
        blocks.push((IVec3::new(0, 10, 0), SAND));
        let mut world = TestWorld::made(&blocks);
        let mut falling = FallingBlocks::default();
        assert!(world.remove_block(IVec3::new(0, 9, 0)));
        tick(&mut world, &mut falling);
        assert_eq!(
            world.at(IVec3::new(0, 10, 0)),
            None,
            "the place it left is air"
        );
        assert_eq!(falling.blocks.len(), 1, "the sand falls");
        let block = &falling.blocks[0];
        assert_eq!(block.id, SAND);
        assert!(
            block.bottom < 10.0 && block.bottom > 9.0,
            "it moves down by part of a block, smoothly: {}",
            block.bottom
        );
    }

    #[test]
    fn a_falling_block_lands_on_the_first_block_it_cannot_pass() {
        let mut blocks = ground(3);
        blocks.push((IVec3::new(0, 20, 0), SAND));
        blocks.push((IVec3::new(0, 19, 0), DIRT));
        let mut world = TestWorld::made(&blocks);
        let mut falling = FallingBlocks::default();
        assert!(world.remove_block(IVec3::new(0, 19, 0)));
        run_to_rest(&mut world, &mut falling, 200);
        assert_eq!(
            world.at(IVec3::new(0, 4, 0)),
            Some(SAND),
            "lands on the stone"
        );
        assert_eq!(world.count(SAND), 1, "never lost or doubled");
    }

    #[test]
    fn gravel_placed_over_air_falls_at_once() {
        let mut world = TestWorld::made(&ground(3));
        let mut falling = FallingBlocks::default();
        let place = IVec3::new(1, 30, -1);
        assert!(world.put_block(place, GRAVEL));
        tick(&mut world, &mut falling);
        assert_eq!(world.at(place), None, "it left its place in the first tick");
        assert_eq!(falling.blocks.len(), 1, "the gravel falls");
        run_to_rest(&mut world, &mut falling, 200);
        assert_eq!(world.at(IVec3::new(1, 4, -1)), Some(GRAVEL));
    }

    #[test]
    fn a_column_comes_down_whole_in_the_same_order() {
        // specification/FALLING-BLOCKS.md, Columns.
        let order = [SAND, GRAVEL, SAND, SAND, GRAVEL];
        let mut blocks = ground(2);
        blocks.push((IVec3::new(0, 3, 0), DIRT));
        blocks.push((IVec3::new(0, 4, 0), DIRT));
        for (i, id) in order.iter().enumerate() {
            blocks.push((IVec3::new(0, 5 + i as i32, 0), id));
        }
        let mut world = TestWorld::made(&blocks);
        let mut falling = FallingBlocks::default();
        assert!(world.remove_block(IVec3::new(0, 4, 0)));
        assert!(world.remove_block(IVec3::new(0, 3, 0)));
        tick(&mut world, &mut falling);
        assert_eq!(falling.blocks.len(), 5, "the whole column falls together");
        run_to_rest(&mut world, &mut falling, 200);
        let expected: Vec<Option<&str>> = order.iter().map(|id| Some(*id)).collect();
        assert_eq!(world.column(0, 0, 3, 7), expected, "same order, two lower");
        assert_eq!(
            world.column(0, 0, 8, 10),
            vec![None; 3],
            "nothing left above"
        );
        assert_eq!(world.count(SAND) + world.count(GRAVEL), 5, "same number");
    }

    #[test]
    fn sand_the_world_left_over_a_cave_stays_until_a_block_next_to_it_changes() {
        // specification/FALLING-BLOCKS.md, When a block falls: a freshly made
        // world is at rest.
        let mut blocks = ground(3);
        let sand = IVec3::new(0, 10, 0);
        blocks.push((sand, SAND));
        let mut world = TestWorld::made(&blocks);
        let mut falling = FallingBlocks::default();
        for _ in 0..100 {
            tick(&mut world, &mut falling);
        }
        assert_eq!(
            world.at(sand),
            Some(SAND),
            "at rest until something changes"
        );
        assert!(falling.blocks.is_empty());
        assert!(
            world.put_block(sand + IVec3::X, STONE),
            "a block next to it"
        );
        run_to_rest(&mut world, &mut falling, 200);
        assert_eq!(world.at(sand), None, "it fell");
        assert_eq!(world.at(IVec3::new(0, 4, 0)), Some(SAND), "and landed");
    }

    #[test]
    fn sand_falls_into_air_water_and_replaceable_blocks_only() {
        // specification/FALLING-BLOCKS.md, When a block falls.
        let world = TestWorld::made(&[
            (IVec3::new(0, 1, 0), WATER_ID),
            (IVec3::new(0, 2, 0), "wanderlands:block:grass"),
            (IVec3::new(0, 3, 0), STONE),
            (IVec3::new(0, 4, 0), SAND),
            (IVec3::new(0, 6, 0), crate::fire::FIRE_ID),
        ]);
        assert!(lets_fall(&world, IVec3::new(0, 5, 0)), "air");
        assert!(lets_fall(&world, IVec3::new(0, 6, 0)), "fire");
        assert!(lets_fall(&world, IVec3::new(0, 1, 0)), "water");
        assert!(
            lets_fall(&world, IVec3::new(0, 2, 0)),
            "grass is replaceable"
        );
        assert!(!lets_fall(&world, IVec3::new(0, 3, 0)), "stone");
        assert!(!lets_fall(&world, IVec3::new(0, 4, 0)), "sand");
        assert!(!lets_fall(&world, IVec3::new(0, -1, 0)), "below the world");
    }

    #[test]
    fn a_torch_set_on_sand_or_gravel_that_starts_to_fall_breaks_and_drops_its_item() {
        // game-mechanics/BLOCKS.md, Blocks: shapes: a torch set on sand or
        // gravel that starts to fall breaks and gives its drop where it
        // stood; a torch set on another block stays.
        use crate::blocks::state::{BlockStates, FACING};
        for falls in [SAND, GRAVEL] {
            let mut blocks = ground(3);
            let support = IVec3::new(0, 10, 0);
            let on_top = support + IVec3::Y;
            let on_side = support + IVec3::NEG_Z;
            let elsewhere = IVec3::new(1, 4, 1);
            blocks.extend([
                (support - IVec3::Y, DIRT),
                (support, falls),
                (on_top, torch::ID),
                (on_side, torch::ID),
                (elsewhere, torch::ID),
            ]);
            let mut world = TestWorld::made(&blocks);
            let facing = |value: &str| BlockStates::new().with(FACING, value).unwrap_or_default();
            world.states.insert(on_top, facing("up"));
            world.states.insert(on_side, facing("north"));
            world.states.insert(elsewhere, facing("up"));
            let mut falling = FallingBlocks::default();
            assert!(world.remove_block(support - IVec3::Y));
            run_to_rest(&mut world, &mut falling, 200);
            assert_eq!(world.at(IVec3::new(0, 4, 0)), Some(falls), "it fell");
            for torch in [on_top, on_side] {
                assert_eq!(world.at(torch), None, "{falls}: no torch hangs at {torch}");
            }
            let mut dropped: Vec<_> = world
                .items
                .iter()
                .map(|(place, id, count)| (<(i32, i32, i32)>::from(*place), id.as_str(), *count))
                .collect();
            dropped.sort();
            let mut expected = vec![
                (on_top.into(), torch::ITEM_ID, 1),
                (on_side.into(), torch::ITEM_ID, 1),
            ];
            expected.sort();
            assert_eq!(
                dropped, expected,
                "{falls}: each torch drops where it stood"
            );
            assert_eq!(
                world.at(elsewhere),
                Some(torch::ID),
                "a torch on another block stays"
            );
        }
    }

    #[test]
    fn a_plant_on_sand_that_starts_to_fall_breaks_and_drops_its_item() {
        // game-mechanics/BLOCKS.md, Blocks: plants: a plant needs the block under it.
        let mut blocks = ground(3);
        let support = IVec3::new(0, 10, 0);
        let plant = support + IVec3::Y;
        blocks.extend([
            (support - IVec3::Y, DIRT),
            (support, SAND),
            (plant, "wanderlands:block:poppy"),
        ]);
        let mut world = TestWorld::made(&blocks);
        assert!(world.remove_block(support - IVec3::Y));
        run_to_rest(&mut world, &mut FallingBlocks::default(), 200);
        assert_eq!(world.at(plant), None, "it does not hang in the air");
        let poppy = "wanderlands:item:poppy".to_owned();
        assert_eq!(world.items, [(plant, poppy, 1)], "its item lies there");
    }

    #[test]
    fn sand_at_the_bottom_of_the_world_stays() {
        let mut world = TestWorld::made(&[]);
        let mut falling = FallingBlocks::default();
        assert!(world.put_block(IVec3::new(0, 0, 0), SAND));
        run_to_rest(&mut world, &mut falling, 50);
        assert_eq!(world.at(IVec3::new(0, 0, 0)), Some(SAND));
    }

    #[test]
    fn blocks_that_do_not_fall_stay_over_air() {
        let mut world = TestWorld::made(&[]);
        let mut falling = FallingBlocks::default();
        assert!(world.put_block(IVec3::new(0, 40, 0), STONE));
        assert!(world.put_block(IVec3::new(0, 41, 0), SAND));
        run_to_rest(&mut world, &mut falling, 50);
        assert_eq!(world.at(IVec3::new(0, 40, 0)), Some(STONE));
        assert_eq!(
            world.at(IVec3::new(0, 41, 0)),
            Some(SAND),
            "resting on stone"
        );
    }

    #[test]
    fn falling_blocks_land_where_they_would_have_when_the_player_leaves() {
        // specification/FALLING-BLOCKS.md, Rules: never lost or doubled.
        let mut blocks = ground(3);
        blocks.push((IVec3::new(0, 50, 0), GRAVEL));
        blocks.push((IVec3::new(0, 51, 0), SAND));
        let mut world = TestWorld::made(&blocks);
        let mut falling = FallingBlocks::default();
        assert!(world.put_block(IVec3::new(0, 49, 0), STONE));
        assert!(world.remove_block(IVec3::new(0, 49, 0)));
        tick(&mut world, &mut falling);
        assert_eq!(falling.blocks.len(), 2, "both fall");
        settle_all(&mut world, &mut falling);
        assert!(falling.blocks.is_empty());
        assert_eq!(
            world.column(0, 0, 4, 6),
            vec![Some(GRAVEL), Some(SAND), None]
        );
    }

    /// Drops `id` from `high` in column (0, 0) of a world of `blocks`, by
    /// placing it there, and runs until it rests. Returns every ending.
    fn drop_onto(blocks: &[(IVec3, &str)], id: &str, high: i32) -> (TestWorld, Vec<Ending>) {
        let mut world = TestWorld::made(blocks);
        let mut falling = FallingBlocks::default();
        assert!(world.put_block(IVec3::new(0, high, 0), id));
        let mut endings = Vec::new();
        for _ in 0..400 {
            endings.extend(tick(&mut world, &mut falling).endings);
            if falling.blocks.is_empty() && !world.has_changed() {
                break;
            }
        }
        (world, endings)
    }

    #[test]
    fn sand_falling_through_grass_removes_the_grass() {
        // specification/FALLING-BLOCKS.md, How a block lands: it passes
        // through replaceable blocks and removes them.
        let mut blocks = ground(3);
        blocks.push((IVec3::new(0, 4, 0), GRASS));
        blocks.push((IVec3::new(0, 9, 0), GRASS));
        let (world, _) = drop_onto(&blocks, SAND, 20);
        assert_eq!(world.at(IVec3::new(0, 4, 0)), Some(SAND), "in its place");
        assert_eq!(world.at(IVec3::new(0, 9, 0)), None, "passed and removed");
        assert_eq!(world.count(GRASS), 0);
    }

    #[test]
    fn sand_falling_onto_a_sapling_breaks_into_its_drop_and_the_sapling_stays() {
        // specification/FALLING-BLOCKS.md, How a block lands: it does not
        // land but leaves its drop, as if the player had broken it.
        let mut blocks = ground(3);
        let sapling = IVec3::new(0, 4, 0);
        blocks.push((sapling, SAPLING));
        let (world, endings) = drop_onto(&blocks, SAND, 20);
        assert_eq!(world.at(sapling), Some(SAPLING), "the sapling stays");
        assert_eq!(world.count(SAND), 0, "no sand block anywhere");
        assert_eq!(
            endings,
            vec![Ending::Broke {
                place: sapling + IVec3::Y,
                id: SAND.to_owned(),
                drops: vec![ItemStack::new(SAND_ITEM, 1)],
            }],
            "it broke above the sapling into the drop breaking gives"
        );
    }

    #[test]
    fn sand_and_gravel_falling_onto_a_bed_break_and_the_bed_stays() {
        // specification/FALLING-BLOCKS.md, How a block lands; also when the
        // player leaves while the block falls (Rules).
        for id in [SAND, GRAVEL] {
            for leaves in [false, true] {
                let bed = IVec3::new(0, 4, 0);
                let mut blocks = ground(3);
                blocks.push((bed, BED.id));
                let mut world = TestWorld::made(&blocks);
                let mut falling = FallingBlocks::default();
                assert!(world.put_block(bed + IVec3::Y * 10, id));
                tick(&mut world, &mut falling);
                if leaves {
                    settle_all(&mut world, &mut falling);
                } else {
                    for _ in 0..200 {
                        tick(&mut world, &mut falling);
                    }
                }
                assert_eq!(world.at(bed), Some(BED.id), "{id}: the bed stays");
                assert_eq!(world.count(id), 0, "{id}: no block of it anywhere");
                assert_eq!(world.items.len(), 1, "{id}: one item is left");
                assert_eq!(world.items[0].0, bed + IVec3::Y, "{id}: on the bed");
            }
        }
    }

    #[test]
    fn gravel_that_breaks_in_its_fall_now_and_then_leaves_a_flint() {
        // specification/FALLING-BLOCKS.md, How a block lands: as if the player
        // had broken it.
        let mut blocks = ground(3);
        blocks.push((IVec3::new(0, 4, 0), SAPLING));
        let mut world = TestWorld::made(&blocks);
        let mut falling = FallingBlocks::default();
        for _ in 0..100 {
            assert!(world.put_block(IVec3::new(0, 6, 0), GRAVEL));
            tick(&mut world, &mut falling);
            settle_all(&mut world, &mut falling);
        }
        assert_eq!(world.items.len(), 100, "each piece breaks");
        let left: BTreeSet<String> = world.items.into_iter().map(|item| item.1).collect();
        assert_eq!(
            left,
            BTreeSet::from([FLINT_ID, GRAVEL_ITEM].map(str::to_owned))
        );
    }

    #[test]
    fn a_block_settled_over_a_sapling_leaves_its_drop_lying_as_an_item() {
        let mut blocks = ground(3);
        blocks.push((IVec3::new(0, 4, 0), SAPLING));
        blocks.push((IVec3::new(0, 50, 0), SAND));
        let mut world = TestWorld::made(&blocks);
        let mut falling = FallingBlocks::default();
        assert!(world.put_block(IVec3::new(0, 49, 0), STONE));
        assert!(world.remove_block(IVec3::new(0, 49, 0)));
        tick(&mut world, &mut falling);
        settle_all(&mut world, &mut falling);
        assert_eq!(
            world.items,
            vec![(IVec3::new(0, 5, 0), SAND_ITEM.to_owned(), 1)]
        );
    }

    #[test]
    fn gravel_dropped_into_a_lake_rests_on_its_floor_in_place_of_the_water() {
        // specification/FALLING-BLOCKS.md, Falling into water.
        let mut blocks = ground(3);
        for y in 4..=8 {
            blocks.push((IVec3::new(0, y, 0), WATER_ID));
        }
        let (world, _) = drop_onto(&blocks, GRAVEL, 20);
        assert_eq!(world.at(IVec3::new(0, 4, 0)), Some(GRAVEL), "on the floor");
        assert_eq!(
            world.column(0, 0, 5, 8),
            vec![Some(WATER_ID); 4],
            "the water above stays"
        );
        assert_eq!(world.count(WATER_ID), 4, "no water in its place");
    }

    #[test]
    fn a_block_settled_when_the_player_leaves_over_a_sapling_breaks_too() {
        let mut blocks = ground(3);
        blocks.push((IVec3::new(0, 4, 0), SAPLING));
        blocks.push((IVec3::new(0, 50, 0), SAND));
        let mut world = TestWorld::made(&blocks);
        let mut falling = FallingBlocks::default();
        assert!(world.put_block(IVec3::new(0, 49, 0), STONE));
        assert!(world.remove_block(IVec3::new(0, 49, 0)));
        tick(&mut world, &mut falling);
        let ticked = settle_all(&mut world, &mut falling);
        assert_eq!(world.count(SAND), 0);
        assert!(
            matches!(&ticked.endings[..], [Ending::Broke { .. }]),
            "{:?}",
            ticked.endings
        );
    }
}

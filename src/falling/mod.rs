//! Falling blocks: sand and gravel fall when the place below them lets them
//! (`specification/FALLING-BLOCKS.md`). A block starts to fall when a place
//! at it or next to it changes, so a freshly made world stays at rest. While
//! it falls it is not in the grid: the place it left is air, and nothing can
//! break it. It falls at the speed of `game-mechanics/FALLING-BLOCKS.md`,
//! Fall speed, and becomes a placed block again where it lands.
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

use crate::app_state::{AppState, playing};
use crate::blocks::access::BlockAccess;
use crate::blocks::breaking::{WATER_ID, drop};
use crate::blocks::def::falls;
use crate::blocks::kinds::plants::{is_passable_plant, placing_replaces};
use crate::blocks::kinds::torch;
use crate::items::stack::ItemStack;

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

/// Whether a falling block can be in the place `pos`: it holds air, water or
/// a replaceable block such as grass (`specification/FALLING-BLOCKS.md`,
/// When a block falls). A place outside the world holds it up.
pub fn lets_fall(world: &(impl FallingWorld + ?Sized), pos: IVec3) -> bool {
    world.holds(pos)
        && world
            .block_id(pos)
            .is_none_or(|id| id == WATER_ID || placing_replaces(id))
}

/// The six places next to a place.
const NEIGHBOURS: [IVec3; 6] = [
    IVec3::X,
    IVec3::NEG_X,
    IVec3::Y,
    IVec3::NEG_Y,
    IVec3::Z,
    IVec3::NEG_Z,
];

impl FallingBlocks {
    /// Starts the falls that the changed places of `world` cause: every
    /// falling block at or next to a changed place whose place below lets it
    /// fall, together with the falling blocks resting on it, lowest first.
    /// Returns whether a block left the world.
    fn start(&mut self, world: &mut (impl FallingWorld + ?Sized)) -> bool {
        let mut near = BTreeSet::new();
        for pos in world.take_changed() {
            near.insert(<(i32, i32, i32)>::from(pos));
            for offset in NEIGHBOURS {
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
    /// The first block it could not pass was passable, such as a sapling or a torch:
    /// it did not land but broke at `place`, leaving `drop` as an item
    /// (`specification/FALLING-BLOCKS.md`, How a block lands).
    Broke {
        place: IVec3,
        id: String,
        drop: Option<(&'static str, u32)>,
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
        if !lets_fall(world, block.place(level)) {
            return Some(land(world, block, level + 1));
        }
        pass(world, block.place(level));
    }
    None
}

/// A falling block passes the place `pos`, which lets it fall: a
/// replaceable block there is removed, water stays.
fn pass(world: &mut (impl FallingWorld + ?Sized), pos: IVec3) {
    if world.block_id(pos).is_some_and(|id| id != WATER_ID) {
        world.remove_block(pos);
    }
}

/// Ends the fall of `block` at `level` of its column, the free place above
/// the first block it cannot pass. If that block is passable, such as a
/// sapling or a torch, the falling block breaks into its drop and that block
/// stays. Its drop is left lying there as an item.
/// Otherwise it is put back in the grid there, removing the water or
/// replaceable block that was there.
fn land(world: &mut (impl FallingWorld + ?Sized), block: &FallingBlock, level: i32) -> Ending {
    let place = block.place(level);
    let below = world.block_id(block.place(level - 1));
    if below.is_some_and(|id| is_passable_plant(id) || id == torch::ID) {
        // As if the player had broken it by hand (`BLOCKS.md`): its drop
        // lies where it broke.
        let drop = drop(&block.id, None);
        if let Some((item, count)) = drop {
            world.drop_item(place, ItemStack::new(item, count));
        }
        return Ending::Broke {
            place,
            id: block.id.clone(),
            drop,
        };
    }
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
        while lets_fall(world, block.place(level)) {
            pass(world, block.place(level));
            level -= 1;
        }
        ticked.endings.push(land(world, &block, level + 1));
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
            .add_message::<FallEnded>()
            .add_systems(
                FixedUpdate,
                (fall::<W>, hurt::hurt_player::<W>).chain().run_if(playing),
            )
            .add_systems(OnExit(AppState::InGame), settle::<W>);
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
pub(super) mod tests {
    use std::collections::HashMap;

    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;

    const SAND: &str = "wanderlands:sand";
    const GRAVEL: &str = "wanderlands:gravel";
    const STONE: &str = "wanderlands:stone";
    const DIRT: &str = "wanderlands:dirt";
    const GRASS: &str = "wanderlands:grass";
    const SAPLING: &str = "wanderlands:sapling";

    /// A world of a few blocks for the tests: level 0 and up, every place
    /// never set is air. It has no top: the falling area does not know the
    /// world height, and the world's own `holds` keeps a block below its top
    /// (tested in the world area).
    #[derive(Resource, Debug, Default)]
    pub(crate) struct TestWorld {
        blocks: HashMap<IVec3, String>,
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

        fn holds(&self, pos: IVec3) -> bool {
            pos.y >= 0
        }

        fn remove_block(&mut self, pos: IVec3) -> bool {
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
    fn a_change_away_from_the_sand_leaves_it_at_rest() {
        let mut blocks = ground(3);
        let sand = IVec3::new(0, 10, 0);
        blocks.push((sand, SAND));
        let mut world = TestWorld::made(&blocks);
        let mut falling = FallingBlocks::default();
        assert!(world.put_block(sand + IVec3::new(2, 0, 0), STONE));
        assert!(world.put_block(sand + IVec3::new(1, 1, 0), STONE));
        for _ in 0..20 {
            tick(&mut world, &mut falling);
        }
        assert_eq!(world.at(sand), Some(SAND), "no block next to it changed");
    }

    #[test]
    fn sand_falls_into_air_water_and_replaceable_blocks_only() {
        // specification/FALLING-BLOCKS.md, When a block falls.
        let world = TestWorld::made(&[
            (IVec3::new(0, 1, 0), WATER_ID),
            (IVec3::new(0, 2, 0), "wanderlands:grass"),
            (IVec3::new(0, 3, 0), STONE),
            (IVec3::new(0, 4, 0), SAND),
        ]);
        assert!(lets_fall(&world, IVec3::new(0, 5, 0)), "air");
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
    fn sand_dropped_down_a_shaft_lands_and_is_an_ordinary_sand_block() {
        // Issue #259, acceptance: it lands on the first solid block and is a
        // placed block again (specification/FALLING-BLOCKS.md, How a block
        // lands).
        let (mut world, endings) = drop_onto(&ground(3), SAND, 30);
        let place = IVec3::new(0, 4, 0);
        assert_eq!(world.at(place), Some(SAND));
        assert!(
            matches!(&endings[..], [Ending::Landed { place: p, .. }] if *p == place),
            "one landing, where it lies: {endings:?}"
        );
        let mut falling = FallingBlocks::default();
        run_to_rest(&mut world, &mut falling, 50);
        assert_eq!(world.at(place), Some(SAND), "it stays put once landed");
    }

    #[test]
    fn gravel_lands_on_sand_and_sand_on_gravel() {
        // specification/FALLING-BLOCKS.md, How a block lands: stacking.
        let mut blocks = ground(3);
        blocks.push((IVec3::new(0, 4, 0), SAND));
        let (world, _) = drop_onto(&blocks, GRAVEL, 20);
        assert_eq!(world.at(IVec3::new(0, 5, 0)), Some(GRAVEL), "on sand");
        let mut blocks = ground(3);
        blocks.push((IVec3::new(0, 4, 0), GRAVEL));
        let (world, _) = drop_onto(&blocks, SAND, 20);
        assert_eq!(world.at(IVec3::new(0, 5, 0)), Some(SAND), "on gravel");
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
                drop: drop(SAND, None),
            }],
            "it broke above the sapling into the drop breaking gives"
        );
        assert_eq!(drop(SAND, None), Some((SAND, 1)), "sand drops itself");
    }

    #[test]
    fn sand_falling_onto_a_torch_breaks_into_its_drop_and_the_torch_stays() {
        // specification/FALLING-BLOCKS.md, How a block lands: a torch is
        // passable (game-mechanics/BLOCKS.md, Blocks: properties), so the
        // block breaks as if the player had broken it and the torch stays.
        let mut blocks = ground(3);
        let torch = IVec3::new(0, 4, 0);
        blocks.push((torch, torch::ID));
        let (world, endings) = drop_onto(&blocks, SAND, 20);
        assert_eq!(world.at(torch), Some(torch::ID), "the torch stays");
        assert_eq!(world.count(SAND), 0, "no sand block anywhere");
        assert_eq!(
            endings,
            vec![Ending::Broke {
                place: torch + IVec3::Y,
                id: SAND.to_owned(),
                drop: Some((SAND, 1)),
            }],
            "it broke above the torch into one sand"
        );
        assert_eq!(
            world.items,
            vec![(torch + IVec3::Y, SAND.to_owned(), 1)],
            "the sand lies where it broke"
        );
    }

    #[test]
    fn gravel_falling_onto_a_sapling_leaves_its_drop_lying_as_an_item() {
        // specification/FALLING-BLOCKS.md, How a block lands: it breaks and
        // leaves its drop as an item, as if the player had broken it.
        let mut blocks = ground(3);
        let sapling = IVec3::new(0, 4, 0);
        blocks.push((sapling, SAPLING));
        let (world, _) = drop_onto(&blocks, GRAVEL, 20);
        assert_eq!(world.count(GRAVEL), 0, "no gravel block anywhere");
        assert_eq!(
            world.items,
            vec![(sapling + IVec3::Y, GRAVEL.to_owned(), 1)],
            "one gravel lies where it broke, above the sapling"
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
        assert_eq!(world.items, vec![(IVec3::new(0, 5, 0), SAND.to_owned(), 1)]);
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
    fn a_landing_tells_how_many_places_the_block_fell() {
        let (_, endings) = drop_onto(&ground(3), SAND, 30);
        assert!(
            matches!(&endings[..], [Ending::Landed { fallen: 26, .. }]),
            "from level 30 to level 4: {endings:?}"
        );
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

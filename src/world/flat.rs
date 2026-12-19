//! A flat, predefined test world made of one block kind, built for the tests
//! only. It is no longer played: a new world is made by world generation
//! (`streaming.rs`, `played.rs`); the tests of the player, falling and fluids
//! still stand in it until they move to the played world.
//!
//! One block is a cube of 1 m (`specification/WORLD.md`, Scale); block
//! positions are integer levels, with level 0 at the bottom of the world
//! (`game-mechanics/WORLD.md`, World height).

use std::collections::BTreeSet;

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::blocks::access::BlockAccess;
use crate::blocks::breaking::WATER_ID;
use crate::blocks::def::GRASS_BLOCK_ID;
use crate::blocks::kinds::plants::{Plant, placing_replaces};
use crate::falling::FallingWorld;
use crate::fluids::FluidWorld;
use crate::items::stack::ItemStack;
use crate::player::ground::{BlockEditor, Collision, Ground};
use crate::player::pointing::Sight;
use crate::render::flat_world::{DrawnWorld, eye_in_water};

use super::block_kinds::collision_of;
use super::block_world::{CHUNK_WIDTH, HIGHEST_LEVEL, LOWEST_LEVEL};
use super::registry::{AIR, BlockKind, BlockRegistry};

/// The usual surface height, level 64 (`game-mechanics/WORLD.md`, World height).
const SURFACE_LEVEL: i32 = 64;

/// How many chunks wide the shown square of the test world is. Placeholder:
/// no spec sets it; the view distance in the spec is not used by this sample.
const SHOWN_CHUNKS: i32 = 4;

/// The block kinds of the shown test world: air and the grass block, id
/// `wanderlands:grass_block` (`game-mechanics/BLOCKS.md`).
pub fn shown_registry() -> BlockRegistry {
    let mut registry = BlockRegistry::new();
    // The grass block is a valid, new id, so adding it cannot fail; if it
    // ever did, the registry still holds air.
    let _ = registry.register(GRASS_BLOCK_ID);
    registry
}

/// A flat world: every position from level 0 up to and including `surface`
/// holds one block kind, every position above it is air.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlatWorld {
    /// The highest level that holds a block.
    pub surface: i32,
    /// The block kind the world is made of, as its registry names it.
    pub block: BlockKind,
}

impl FlatWorld {
    /// The block at a position. Below level 0 there is no world, so air.
    pub fn block_at(&self, pos: IVec3) -> BlockKind {
        if (0..=self.surface).contains(&pos.y) {
            self.block
        } else {
            AIR
        }
    }
}

/// The shown square of the flat world, with the blocks the player broke and
/// placed in it: the blocks that are drawn, and the only blocks that stop the
/// player. Beyond its edges there is nothing, and a player who walks off
/// falls.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct ShownWorld {
    pub world: FlatWorld,
    /// The square covers columns 0 to `width - 1` in both directions.
    pub width: i32,
    /// The kinds the square holds: those of `shown_registry` and every kind
    /// placed since.
    registry: BlockRegistry,
    /// The places the player changed, with the kind each holds now.
    changed: HashMap<IVec3, BlockKind>,
    /// The places changed since falling last looked, as (x, y, z), so that
    /// falling blocks start only where something changed.
    touched: BTreeSet<(i32, i32, i32)>,
    /// The fluid level of each place that holds a fluid with a level.
    levels: HashMap<IVec3, u8>,
    /// The places changed since the fluids last looked, as (x, y, z), so
    /// that fluids move only where something changed.
    fluid_touched: BTreeSet<(i32, i32, i32)>,
    /// The items lying in the square, each with its place and count: what
    /// water swept away and the blocks the player broke dropped. They are
    /// not drawn yet.
    items: Vec<(IVec3, String, u32)>,
    /// How many changes the square has had.
    revision: u64,
    /// The drawing stamp of each chunk a change touched: the revision of
    /// the last change that touched it (issue #492).
    stamps: HashMap<IVec2, u64>,
}

impl Default for ShownWorld {
    fn default() -> Self {
        let registry = shown_registry();
        Self {
            world: FlatWorld {
                surface: SURFACE_LEVEL,
                block: registry.kind(GRASS_BLOCK_ID).unwrap_or(AIR),
            },
            width: CHUNK_WIDTH * SHOWN_CHUNKS,
            registry,
            changed: HashMap::new(),
            touched: BTreeSet::new(),
            levels: HashMap::new(),
            fluid_touched: BTreeSet::new(),
            items: Vec::new(),
            revision: 0,
            stamps: HashMap::new(),
        }
    }
}

impl ShownWorld {
    /// Whether a place is inside the shown square and the world height.
    fn holds(&self, pos: IVec3) -> bool {
        (0..self.width).contains(&pos.x)
            && (0..self.width).contains(&pos.z)
            && (LOWEST_LEVEL..=HIGHEST_LEVEL).contains(&pos.y)
    }

    /// The kind at a place; air outside the square.
    fn kind_at(&self, pos: IVec3) -> BlockKind {
        if !self.holds(pos) {
            return AIR;
        }
        if self.changed.is_empty() {
            return self.world.block_at(pos);
        }
        self.changed
            .get(&pos)
            .copied()
            .unwrap_or_else(|| self.world.block_at(pos))
    }

    /// The full id of the block at a place; `None` for air.
    pub fn block_id(&self, pos: IVec3) -> Option<&str> {
        let kind = self.kind_at(pos);
        (kind != AIR).then(|| self.registry.id(kind)).flatten()
    }

    /// Whether the block at a position is drawn and stops the player.
    pub fn is_solid(&self, pos: IVec3) -> bool {
        self.kind_at(pos) != AIR
    }

    /// The highest level that holds a block.
    pub fn highest_level(&self) -> i32 {
        self.changed
            .iter()
            .filter(|(_, kind)| **kind != AIR)
            .map(|(pos, _)| pos.y)
            .fold(self.world.surface, i32::max)
    }

    /// Takes the block at a place away, leaving air. Returns whether there
    /// was a block.
    pub fn remove_block(&mut self, pos: IVec3) -> bool {
        if self.kind_at(pos) == AIR {
            return false;
        }
        self.set(pos, AIR, None);
        true
    }

    /// Whether the block at a place is water, still or flowing.
    fn is_water(&self, pos: IVec3) -> bool {
        self.block_id(pos) == Some(WATER_ID)
    }

    /// Puts the block `id` at a place inside the square that holds air,
    /// water or a replaceable plant; the block takes the place of the water
    /// (`specification/FLUIDS.md`, The player and water) or of the plant
    /// (`game-mechanics/BLOCKS.md`, Blocks: plants). Returns whether it was
    /// put there.
    pub fn put_block(&mut self, pos: IVec3, id: &str) -> bool {
        let free = self.kind_at(pos) == AIR
            || self.is_water(pos)
            || self.block_id(pos).is_some_and(placing_replaces);
        if !self.holds(pos) || !free {
            return false;
        }
        let Some(kind) = self.kind_of(id) else {
            return false;
        };
        self.set(pos, kind, None);
        true
    }

    /// Puts the block `id` (`None` for air) at a place inside the square,
    /// whatever was there, with the fluid level `level`. Returns whether it
    /// was put there.
    pub fn replace(&mut self, pos: IVec3, id: Option<&str>, level: Option<u8>) -> bool {
        if !self.holds(pos) {
            return false;
        }
        let kind = match id {
            Some(id) => match self.kind_of(id) {
                Some(kind) => kind,
                None => return false,
            },
            None => AIR,
        };
        self.set(pos, kind, level);
        true
    }

    /// The items lying in the square, each with its place and count.
    pub fn items(&self) -> &[(IVec3, String, u32)] {
        &self.items
    }

    /// The fluid level of the block at a place, if it holds a fluid.
    pub fn fluid_level(&self, pos: IVec3) -> Option<u8> {
        self.levels.get(&pos).copied()
    }

    /// The kind of `id`, added to the square's kinds if it is new; `None`
    /// for an id that cannot be added.
    fn kind_of(&mut self, id: &str) -> Option<BlockKind> {
        match self.registry.kind(id) {
            Some(kind) => Some(kind),
            None => self.registry.register(id).ok(),
        }
    }

    /// Sets a place inside the square to `kind` with the fluid level
    /// `level`, and marks it changed.
    fn set(&mut self, pos: IVec3, kind: BlockKind, level: Option<u8>) {
        self.changed.insert(pos, kind);
        match level {
            Some(level) => self.levels.insert(pos, level),
            None => self.levels.remove(&pos),
        };
        self.touched.insert(pos.into());
        self.fluid_touched.insert(pos.into());
        self.revision += 1;
        // The faces of a block depend on the blocks of its own column and of
        // the eight around it (shared faces, the corners of water), so a
        // change touches the chunks of those columns.
        for dx in -1..=1 {
            for dz in -1..=1 {
                let column = IVec2::new(pos.x + dx, pos.z + dz);
                self.stamps
                    .insert(column.div_euclid(IVec2::splat(CHUNK_WIDTH)), self.revision);
            }
        }
    }

    /// Where the player starts: the feet in the middle of the square, on the
    /// top face of its surface.
    pub fn start_feet(&self) -> Vec3 {
        let middle = self.width as f32 / 2.0;
        Vec3::new(middle, (self.world.surface + 1) as f32, middle)
    }
}

/// The player stands in the shown square.
impl Ground for ShownWorld {
    fn is_solid(&self, pos: IVec3) -> bool {
        ShownWorld::is_solid(self, pos)
    }

    fn collision(&self, pos: IVec3) -> Collision {
        ShownWorld::block_id(self, pos).map_or(Collision::Passable, collision_of)
    }

    fn sight(&self, pos: IVec3) -> Sight {
        if self.is_water(pos) {
            Sight::Water
        } else if self.is_solid(pos) {
            Sight::Block
        } else {
            Sight::Empty
        }
    }

    fn eye_in_water(&self, eye: Vec3) -> bool {
        eye_in_water(self, eye)
    }

    fn start_feet(&self) -> Vec3 {
        ShownWorld::start_feet(self)
    }
}

/// Every area that works in the shown square reads, takes away and puts its
/// blocks the same way.
impl BlockAccess for ShownWorld {
    fn block_id(&self, pos: IVec3) -> Option<&str> {
        ShownWorld::block_id(self, pos)
    }

    fn holds(&self, pos: IVec3) -> bool {
        ShownWorld::holds(self, pos)
    }

    fn remove_block(&mut self, pos: IVec3) -> bool {
        ShownWorld::remove_block(self, pos)
    }

    fn put_block(&mut self, pos: IVec3, id: &str) -> bool {
        ShownWorld::put_block(self, pos, id)
    }

    fn drop_item(&mut self, pos: IVec3, stack: ItemStack) {
        self.items.push((pos, stack.id, stack.count));
    }
}

/// The player breaks and places the blocks of the shown square.
impl BlockEditor for ShownWorld {}

/// Sand and gravel fall in the shown square.
impl FallingWorld for ShownWorld {
    fn has_changed(&self) -> bool {
        !self.touched.is_empty()
    }

    fn take_changed(&mut self) -> Vec<IVec3> {
        std::mem::take(&mut self.touched)
            .into_iter()
            .map(IVec3::from)
            .collect()
    }
}

/// Water and lava flow in the shown square.
impl FluidWorld for ShownWorld {
    fn fluid_level(&self, pos: IVec3) -> Option<u8> {
        ShownWorld::fluid_level(self, pos)
    }

    fn replace(&mut self, pos: IVec3, id: Option<&str>, level: Option<u8>) -> bool {
        ShownWorld::replace(self, pos, id, level)
    }

    fn fluid_places(&self) -> Vec<IVec3> {
        self.levels.keys().copied().collect()
    }

    fn take_fluid_changes(&mut self) -> Vec<IVec3> {
        std::mem::take(&mut self.fluid_touched)
            .into_iter()
            .map(IVec3::from)
            .collect()
    }
}

/// The shown square is what is drawn.
impl DrawnWorld for ShownWorld {
    fn is_solid(&self, pos: IVec3) -> bool {
        ShownWorld::is_solid(self, pos)
    }

    fn width(&self) -> i32 {
        self.width
    }

    fn highest_level(&self) -> i32 {
        ShownWorld::highest_level(self)
    }

    fn block_id(&self, pos: IVec3) -> Option<&str> {
        ShownWorld::block_id(self, pos)
    }

    fn fluid_level(&self, pos: IVec3) -> Option<u8> {
        ShownWorld::fluid_level(self, pos)
    }

    /// Water and plants (`game-mechanics/BLOCKS.md`, Blocks: plants).
    fn see_through(&self, pos: IVec3) -> bool {
        self.is_water(pos)
            || ShownWorld::block_id(self, pos).is_some_and(|id| Plant::from_id(id).is_some())
    }

    /// A chunk is drawn again after a change that touched it.
    fn chunk_stamp(&self, chunk: IVec2) -> u64 {
        self.stamps.get(&chunk).copied().unwrap_or(0)
    }

    fn same_kind(&self, a: IVec3, b: IVec3) -> bool {
        self.kind_at(a) == self.kind_at(b)
    }
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    /// A few surfaces and columns, so the rule is checked away from one value.
    const SURFACES: [i32; 3] = [0, 5, 64];
    const COLUMNS: [(i32, i32); 4] = [(0, 0), (7, -3), (-12, 40), (1000, -1000)];

    /// A flat world of grass blocks, and the registry that names its kinds.
    fn grass_world(surface: i32) -> (BlockRegistry, FlatWorld) {
        let registry = shown_registry();
        let block = registry.kind(GRASS_BLOCK_ID).unwrap_or(AIR);
        (registry, FlatWorld { surface, block })
    }

    #[test]
    fn every_position_at_or_below_the_surface_is_a_grass_block() {
        for surface in SURFACES {
            let (registry, world) = grass_world(surface);
            for (x, z) in COLUMNS {
                for y in 0..=surface {
                    assert_eq!(
                        registry.id(world.block_at(IVec3::new(x, y, z))),
                        Some(GRASS_BLOCK_ID),
                        "surface {surface}, position ({x}, {y}, {z}) is at or below the surface"
                    );
                }
            }
        }
    }

    #[test]
    fn every_position_above_the_surface_is_air() {
        for surface in SURFACES {
            let (_, world) = grass_world(surface);
            for (x, z) in COLUMNS {
                for y in surface + 1..=surface + 32 {
                    assert_eq!(
                        world.block_at(IVec3::new(x, y, z)),
                        AIR,
                        "surface {surface}, position ({x}, {y}, {z}) is above the surface"
                    );
                }
            }
        }
    }

    #[test]
    fn only_the_drawn_square_stops_the_player() {
        let shown = ShownWorld::default();
        let top = shown.world.surface;
        let last = shown.width - 1;
        for (x, z) in [(0, 0), (last, 0), (0, last), (last, last), (5, 9)] {
            assert!(
                shown.is_solid(IVec3::new(x, top, z)),
                "surface at ({x}, {z})"
            );
            assert!(shown.is_solid(IVec3::new(x, 0, z)), "bottom at ({x}, {z})");
            assert!(
                !shown.is_solid(IVec3::new(x, top + 1, z)),
                "air above ({x}, {z})"
            );
        }
        for (x, z) in [(-1, 0), (0, -1), (shown.width, 0), (0, shown.width)] {
            assert!(
                !shown.is_solid(IVec3::new(x, top, z)),
                "({x}, {z}) is outside the drawn square, so nothing is there"
            );
        }
    }

    #[test]
    fn the_eye_is_under_water_when_it_is_in_a_water_block() {
        // specification/FLUIDS.md, Air under water: air runs down only
        // while the eyes are under water.
        let mut shown = ShownWorld::default();
        let pos = IVec3::new(3, shown.world.surface + 3, 5);
        assert!(FluidWorld::replace(&mut shown, pos, Some(WATER_ID), None));
        let inside = pos.as_vec3() + Vec3::splat(0.5);
        assert!(Ground::eye_in_water(&shown, inside), "eye inside the water");
        assert!(
            !Ground::eye_in_water(&shown, inside + Vec3::Y * 3.0),
            "eye in the air above it"
        );
    }

    #[test]
    fn a_removed_block_leaves_air_that_does_not_stop_the_player() {
        let mut shown = ShownWorld::default();
        let pos = IVec3::new(3, shown.world.surface, 5);
        assert!(shown.remove_block(pos), "a block was there");
        assert!(!shown.is_solid(pos), "air now");
        assert_eq!(shown.block_id(pos), None);
        assert!(!shown.remove_block(pos), "nothing left to take away");
    }

    #[test]
    fn a_placed_block_is_read_back_and_stops_the_player() {
        let mut shown = ShownWorld::default();
        let pos = IVec3::new(3, shown.world.surface + 1, 5);
        assert!(shown.put_block(pos, "wanderlands:stone"));
        assert_eq!(shown.block_id(pos), Some("wanderlands:stone"));
        assert!(shown.is_solid(pos));
        assert_eq!(shown.highest_level(), pos.y, "drawn up to the placed block");
    }

    #[test]
    fn no_block_is_put_where_a_block_is_or_outside_the_square() {
        let mut shown = ShownWorld::default();
        let top = shown.world.surface;
        for pos in [
            IVec3::new(3, top, 5),
            IVec3::new(-1, top + 1, 5),
            IVec3::new(3, top + 1, shown.width),
            // game-mechanics/WORLD.md, World height: nothing above level 255.
            IVec3::new(3, 256, 5),
        ] {
            let before = shown.clone();
            assert!(!shown.put_block(pos, "wanderlands:stone"), "{pos}");
            assert_eq!(shown, before, "{pos}: nothing changed");
        }
    }

    #[test]
    fn a_fluid_keeps_its_level_until_its_place_changes() {
        // specification/FLUIDS.md, Still water and flowing water: every fluid
        // block has a level; game-mechanics/BLOCKS.md, Ids: still and flowing
        // are levels of one id.
        let mut shown = ShownWorld::default();
        let pos = IVec3::new(3, shown.world.surface + 1, 5);
        assert!(shown.replace(pos, Some("wanderlands:fluid_lava"), Some(4)));
        assert_eq!(shown.block_id(pos), Some("wanderlands:fluid_lava"));
        assert_eq!(shown.fluid_level(pos), Some(4));
        assert!(shown.replace(pos, Some("wanderlands:obsidian"), None));
        assert_eq!(shown.fluid_level(pos), None, "obsidian has no level");
        assert!(shown.replace(pos, Some("wanderlands:fluid_lava"), Some(0)));
        assert!(shown.remove_block(pos));
        assert_eq!(shown.fluid_level(pos), None, "air has no level");
    }

    #[test]
    fn a_block_placed_into_water_takes_its_place_and_leaves_no_water() {
        // specification/FLUIDS.md, The player and water: the block takes the
        // place of the water.
        let mut shown = ShownWorld::default();
        let pos = IVec3::new(3, shown.world.surface + 1, 5);
        assert!(shown.replace(pos, Some(WATER_ID), Some(3)));
        assert!(BlockAccess::put_block(&mut shown, pos, "wanderlands:stone"));
        assert_eq!(shown.block_id(pos), Some("wanderlands:stone"));
        assert_eq!(shown.fluid_level(pos), None, "no water level is left");
    }

    #[test]
    fn the_line_of_pointing_passes_through_water_and_the_ground_shows_through_it() {
        // specification/FLUIDS.md, The player and water: the reach passes
        // through water to the block behind; water lets light through.
        let mut shown = ShownWorld::default();
        let pos = IVec3::new(3, shown.world.surface + 1, 5);
        assert!(shown.replace(pos, Some(WATER_ID), None));
        assert_eq!(Ground::sight(&shown, pos), Sight::Water);
        assert_eq!(Ground::sight(&shown, pos - IVec3::Y), Sight::Block);
        assert_eq!(Ground::sight(&shown, pos + IVec3::Y), Sight::Empty);
        assert!(
            DrawnWorld::see_through(&shown, pos),
            "water is seen through"
        );
        assert!(
            !DrawnWorld::see_through(&shown, pos - IVec3::Y),
            "ground is not"
        );
    }

    #[test]
    fn the_fluids_see_every_changed_place_once_and_falling_still_does() {
        let mut shown = ShownWorld::default();
        let pos = IVec3::new(3, shown.world.surface, 5);
        assert!(shown.remove_block(pos));
        assert_eq!(FluidWorld::take_fluid_changes(&mut shown), vec![pos]);
        assert!(
            FluidWorld::take_fluid_changes(&mut shown).is_empty(),
            "once"
        );
        assert_eq!(FallingWorld::take_changed(&mut shown), vec![pos]);
    }

    #[test]
    fn a_change_gives_a_new_stamp_only_to_the_chunks_it_touches() {
        // Issue #492: a block change draws again only its own chunk, and the
        // chunk across a border it sits on.
        let mut shown = ShownWorld::default();
        let top = shown.world.surface;
        let stamps = |shown: &ShownWorld| {
            [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE]
                .map(|chunk| DrawnWorld::chunk_stamp(shown, chunk))
        };
        let before = stamps(&shown);
        assert!(shown.remove_block(IVec3::new(5, top, 6)));
        let inside = stamps(&shown);
        assert_ne!(inside[0], before[0], "its own chunk");
        assert_eq!(inside[1..], before[1..], "no other chunk");
        assert!(shown.remove_block(IVec3::new(CHUNK_WIDTH - 1, top, 6)));
        let edge = stamps(&shown);
        assert_ne!(edge[0], inside[0], "its own chunk");
        assert_ne!(edge[1], inside[1], "the chunk across the border");
        assert_eq!(edge[2..], inside[2..], "no chunk it does not touch");
    }

    #[test]
    fn the_player_starts_on_the_surface_inside_the_drawn_square() {
        // No spec sets the start of this test world; the test checks only
        // that the player starts standing on it, not inside a block.
        let shown = ShownWorld::default();
        let feet = shown.start_feet();
        let below = IVec3::new(
            feet.x.floor() as i32,
            feet.y as i32 - 1,
            feet.z.floor() as i32,
        );
        assert!(shown.is_solid(below), "a block is under the feet");
        assert_eq!(
            feet.y,
            (shown.world.surface + 1) as f32,
            "feet on the top face"
        );
        assert!(
            !shown.is_solid(below + IVec3::Y) && !shown.is_solid(below + IVec3::Y * 2),
            "the player's body is in the air"
        );
    }

    #[test]
    fn a_placed_block_takes_the_place_of_high_grass_but_not_of_a_flower() {
        // game-mechanics/BLOCKS.md, Blocks: properties and Blocks: plants:
        // grass and high grass are replaceable, flowers are not.
        let mut shown = ShownWorld::default();
        let top = shown.world.surface + 1;
        let (grass, flower) = (IVec3::new(2, top, 2), IVec3::new(4, top, 2));
        assert!(shown.put_block(grass, "wanderlands:high_grass"));
        assert!(shown.put_block(flower, "wanderlands:cornflower"));
        assert!(BlockAccess::put_block(
            &mut shown,
            grass,
            "wanderlands:stone"
        ));
        assert_eq!(shown.block_id(grass), Some("wanderlands:stone"));
        assert!(!BlockAccess::put_block(
            &mut shown,
            flower,
            "wanderlands:stone"
        ));
        assert_eq!(shown.block_id(flower), Some("wanderlands:cornflower"));
    }
}

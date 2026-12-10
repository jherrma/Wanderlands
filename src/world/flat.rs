//! A flat, predefined test world made of one block kind.
//!
//! One block is a cube of 1 m (`specification/WORLD.md`, Scale); block
//! positions are integer levels, with level 0 at the bottom of the world
//! (`game-mechanics/WORLD.md`, World height).

use bevy::prelude::*;

use crate::blocks::def::GRASS_BLOCK_ID;
use crate::player::ground::Ground;
use crate::render::flat_world::DrawnWorld;

use super::block_world::CHUNK_WIDTH;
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

/// The shown square of the flat world: the blocks that are drawn, and the
/// only blocks that stop the player. Beyond its edges there is nothing, and a
/// player who walks off falls.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownWorld {
    pub world: FlatWorld,
    /// The square covers columns 0 to `width - 1` in both directions.
    pub width: i32,
}

impl Default for ShownWorld {
    fn default() -> Self {
        Self {
            world: FlatWorld {
                surface: SURFACE_LEVEL,
                block: shown_registry().kind(GRASS_BLOCK_ID).unwrap_or(AIR),
            },
            width: CHUNK_WIDTH * SHOWN_CHUNKS,
        }
    }
}

impl ShownWorld {
    /// Whether the block at a position is drawn and stops the player.
    pub fn is_solid(&self, pos: IVec3) -> bool {
        (0..self.width).contains(&pos.x)
            && (0..self.width).contains(&pos.z)
            && self.world.block_at(pos) != AIR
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

    fn start_feet(&self) -> Vec3 {
        ShownWorld::start_feet(self)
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

    fn surface(&self) -> i32 {
        self.world.surface
    }

    fn block_id(&self) -> Option<String> {
        shown_registry().id(self.world.block).map(str::to_owned)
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
}

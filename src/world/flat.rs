//! A flat, predefined test world made of one block kind.
//!
//! One block is a cube of 1 m (`specification/WORLD.md`, Scale); block
//! positions are integer levels, with level 0 at the bottom of the world
//! (`game-mechanics/WORLD.md`, World height).

use bevy::prelude::*;

use super::block_world::CHUNK_WIDTH;

/// The usual surface height, level 64 (`game-mechanics/WORLD.md`, World height).
const SURFACE_LEVEL: i32 = 64;

/// How many chunks wide the shown square of the test world is. Placeholder:
/// no spec sets it; the view distance in the spec is not used by this sample.
const SHOWN_CHUNKS: i32 = 4;

/// What fills one block position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Block {
    Air,
    /// The grass block, id `wanderlands:grass_block` (`game-mechanics/BLOCKS.md`).
    GrassBlock,
}

/// A flat world: every position from level 0 up to and including `surface`
/// holds one block kind, every position above it is air.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlatWorld {
    /// The highest level that holds a block.
    pub surface: i32,
}

impl FlatWorld {
    /// The block at a position. Below level 0 there is no world, so air.
    pub fn block_at(&self, pos: IVec3) -> Block {
        if (0..=self.surface).contains(&pos.y) {
            Block::GrassBlock
        } else {
            Block::Air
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
            && self.world.block_at(pos) != Block::Air
    }

    /// Where the player starts: the feet in the middle of the square, on the
    /// top face of its surface.
    pub fn start_feet(&self) -> Vec3 {
        let middle = self.width as f32 / 2.0;
        Vec3::new(middle, (self.world.surface + 1) as f32, middle)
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

    #[test]
    fn every_position_at_or_below_the_surface_is_a_grass_block() {
        for surface in SURFACES {
            let world = FlatWorld { surface };
            for (x, z) in COLUMNS {
                for y in 0..=surface {
                    assert_eq!(
                        world.block_at(IVec3::new(x, y, z)),
                        Block::GrassBlock,
                        "surface {surface}, position ({x}, {y}, {z}) is at or below the surface"
                    );
                }
            }
        }
    }

    #[test]
    fn every_position_above_the_surface_is_air() {
        for surface in SURFACES {
            let world = FlatWorld { surface };
            for (x, z) in COLUMNS {
                for y in surface + 1..=surface + 32 {
                    assert_eq!(
                        world.block_at(IVec3::new(x, y, z)),
                        Block::Air,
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

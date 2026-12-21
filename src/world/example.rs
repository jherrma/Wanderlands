//! The example world behind the main menu (`specification/MENUS.md`, The
//! main menu). It is only for looking at: it has no way to change a block,
//! it is never saved, and it is a world of its own, apart from the world the
//! player plays in.

use bevy::prelude::*;

use crate::blocks::def::Face;
use crate::blocks::family::is_see_through;
use crate::blocks::kinds::leaves::Leaves;
use crate::blocks::kinds::wood::{Log, LogAxis};
use crate::blocks::tree_type::TreeType;
use crate::render::flat_world::{Cell, DrawnWorld, face_of};
use crate::worldgen::{EXAMPLE_BOTTOM_LEVEL, EXAMPLE_WIDTH, ExampleBlock, example_world};

use super::block_world::CHUNK_WIDTH;

/// The blocks of the example world, made once from its fixed seed. They
/// are kept level by level in one list, so that drawing the many chunks of
/// the example reads each block with one look-up.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct ExampleWorld {
    /// Every place from the lowest level to the highest, x fastest, then
    /// z, then the level; `None` for air.
    blocks: Vec<Option<ExampleBlock>>,
    highest: i32,
}

impl Default for ExampleWorld {
    fn default() -> Self {
        let mut made: Vec<(IVec3, ExampleBlock)> = Vec::new();
        example_world(|pos, block| made.push((pos, block)));
        let highest = made
            .iter()
            .map(|(pos, _)| pos.y)
            .max()
            .unwrap_or(EXAMPLE_BOTTOM_LEVEL);
        let levels = usize::try_from(highest - EXAMPLE_BOTTOM_LEVEL + 1).unwrap_or(0);
        let side = usize::try_from(EXAMPLE_WIDTH).unwrap_or(0);
        let mut world = Self {
            blocks: vec![None; side * side * levels],
            highest,
        };
        // A later block at a place replaces an earlier one.
        for (pos, block) in made {
            if let Some(slot) = world.index(pos).and_then(|i| world.blocks.get_mut(i)) {
                *slot = Some(block);
            }
        }
        world
    }
}

impl ExampleWorld {
    /// Where the block at `pos` is kept; `None` outside the example.
    fn index(&self, pos: IVec3) -> Option<usize> {
        let inside = (0..EXAMPLE_WIDTH).contains(&pos.x)
            && (0..EXAMPLE_WIDTH).contains(&pos.z)
            && (EXAMPLE_BOTTOM_LEVEL..=self.highest).contains(&pos.y);
        inside.then(|| {
            let (x, z) = (pos.x as usize, pos.z as usize);
            let level = (pos.y - EXAMPLE_BOTTOM_LEVEL) as usize;
            let side = EXAMPLE_WIDTH as usize;
            (level * side + z) * side + x
        })
    }

    /// The block at a place; `None` for air.
    pub fn block(&self, pos: IVec3) -> Option<ExampleBlock> {
        self.index(pos)
            .and_then(|i| self.blocks.get(i).copied())
            .flatten()
    }

    /// Every block of the example with its place.
    pub fn blocks(&self) -> impl Iterator<Item = (IVec3, ExampleBlock)> + '_ {
        let side = EXAMPLE_WIDTH.max(1) as usize;
        self.blocks
            .iter()
            .enumerate()
            .filter_map(move |(i, block)| {
                let pos = IVec3::new(
                    (i % side) as i32,
                    EXAMPLE_BOTTOM_LEVEL + (i / (side * side)) as i32,
                    (i / side % side) as i32,
                );
                block.map(|block| (pos, block))
            })
    }
}

impl DrawnWorld for ExampleWorld {
    fn is_solid(&self, pos: IVec3) -> bool {
        self.block(pos).is_some()
    }

    fn width(&self) -> i32 {
        EXAMPLE_WIDTH
    }

    fn lowest_level(&self) -> i32 {
        EXAMPLE_BOTTOM_LEVEL
    }

    fn highest_level(&self) -> i32 {
        self.highest
    }

    /// Nearest the middle first, which the camera circles: drawn over
    /// several frames as the main menu opens, the land the camera looks at
    /// shows first (issue #725).
    fn drawn_chunks(&self) -> Vec<IVec2> {
        let side = (EXAMPLE_WIDTH.max(0) + CHUNK_WIDTH - 1) / CHUNK_WIDTH;
        let mut chunks: Vec<IVec2> = (0..side)
            .flat_map(|z| (0..side).map(move |x| IVec2::new(x, z)))
            .collect();
        // Twice the distance from the middle, in whole numbers.
        chunks.sort_by_key(|chunk| {
            let apart = *chunk * 2 - IVec2::splat(side - 1);
            (apart.length_squared(), chunk.y, chunk.x)
        });
        chunks
    }

    fn block_id(&self, pos: IVec3) -> Option<&str> {
        self.block(pos).map(|block| block.id())
    }

    /// Logs and leaves show the texture of their tree type.
    fn texture(&self, pos: IVec3, face: Face) -> Option<String> {
        match self.block(pos)? {
            ExampleBlock::Log(tree) => {
                let normal = match face {
                    Face::Top => IVec3::Y,
                    Face::Bottom => IVec3::NEG_Y,
                    Face::Side => IVec3::X,
                };
                Some(grown_log(tree).face_texture(normal).to_owned())
            }
            ExampleBlock::Leaves(tree) => Some(Leaves { tree }.texture().to_owned()),
            other => crate::blocks::breaking::face_texture(other.id(), face),
        }
    }

    /// The bark of a log runs the length of the log.
    fn face_look(&self, pos: IVec3, normal: IVec3) -> (Option<String>, Option<IVec3>) {
        match self.block(pos) {
            Some(ExampleBlock::Log(tree)) => {
                let log = grown_log(tree);
                (Some(log.face_texture(normal).to_owned()), log.grain(normal))
            }
            _ => (self.texture(pos, face_of(normal)), None),
        }
    }

    fn see_through(&self, pos: IVec3) -> bool {
        self.block(pos)
            .is_some_and(|block| is_see_through(block.id()))
    }

    /// One look-up for all that drawing needs of a block: drawing the
    /// example reads every block of its many chunks.
    fn cell(&self, pos: IVec3) -> Cell<'_> {
        match self.block(pos) {
            None => Cell::default(),
            Some(block) => Cell {
                solid: true,
                id: Some(block.id()),
                see_through: is_see_through(block.id()),
                level: None,
            },
        }
    }
}

/// A log of a grown tree, which stands upright (`specification/BLOCKS.md`,
/// Trees, Log orientation).
fn grown_log(tree: TreeType) -> Log {
    Log {
        tree,
        axis: LogAxis::Y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn the_logs_of_the_example_world_stand_upright() {
        // specification/BLOCKS.md, Trees, Log orientation: the logs of a
        // grown tree stand upright, rings on top and bottom, bark on the sides.
        let world = ExampleWorld::default();
        let logs: Vec<_> = world
            .blocks()
            .filter_map(|(pos, block)| match block {
                ExampleBlock::Log(tree) => Some((pos, tree)),
                _ => None,
            })
            .collect();
        assert!(!logs.is_empty(), "the example world has trees");
        for (pos, tree) in logs {
            for normal in [IVec3::Y, IVec3::NEG_Y] {
                let (texture, _) = world.face_look(pos, normal);
                assert_eq!(texture.as_deref(), Some(Log::top_texture(tree)));
            }
            for normal in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
                let (texture, along) = world.face_look(pos, normal);
                assert_eq!(texture.as_deref(), Some(Log::side_texture(tree)));
                assert_eq!(along, Some(IVec3::Y), "the bark runs up the trunk");
            }
        }
    }

    #[test]
    fn the_example_world_holds_exactly_the_blocks_world_making_gives() {
        // The list of blocks is another way to keep them, not other blocks.
        let mut made = std::collections::HashMap::new();
        example_world(|pos, block| {
            made.insert(pos, block);
        });
        let world = ExampleWorld::default();
        let kept: std::collections::HashMap<IVec3, ExampleBlock> = world.blocks().collect();
        assert_eq!(kept, made);
        for (pos, block) in &made {
            assert_eq!(world.block(*pos), Some(*block), "{pos}");
        }
        assert_eq!(world.block(IVec3::new(-1, 64, 0)), None, "outside is air");
        assert_eq!(world.block(IVec3::new(0, 300, 0)), None, "above is air");
    }

    #[test]
    fn what_drawing_reads_of_a_block_at_once_is_what_it_reads_part_by_part() {
        let world = ExampleWorld::default();
        let outside = [IVec3::new(-1, 64, 3), IVec3::new(5, 300, 5)];
        for pos in world.blocks().map(|(pos, _)| pos).chain(outside) {
            let cell = world.cell(pos);
            assert_eq!(cell.solid, world.is_solid(pos), "{pos}");
            assert_eq!(cell.id, world.block_id(pos), "{pos}");
            assert_eq!(cell.see_through, world.see_through(pos), "{pos}");
            assert_eq!(cell.level, world.fluid_level(pos), "{pos}");
        }
    }

    #[test]
    fn the_drawn_chunks_cover_every_column_of_the_example_once() {
        // No chunk of the land is left undrawn, so no gap shows in it.
        let world = ExampleWorld::default();
        let chunks = world.drawn_chunks();
        let unique: std::collections::HashSet<IVec2> = chunks.iter().copied().collect();
        assert_eq!(unique.len(), chunks.len(), "no chunk is drawn twice");
        for z in 0..EXAMPLE_WIDTH {
            for x in 0..EXAMPLE_WIDTH {
                assert!(
                    unique.contains(&IVec2::new(x.div_euclid(16), z.div_euclid(16))),
                    "the chunk of column {x}, {z} is not drawn"
                );
            }
        }
    }

    #[test]
    fn every_block_of_the_example_world_shows_a_texture_or_is_water() {
        // A block without a texture would show the placeholder picture.
        let world = ExampleWorld::default();
        for (pos, block) in world.blocks() {
            assert!(
                block == ExampleBlock::Water
                    || [Face::Top, Face::Bottom, Face::Side]
                        .into_iter()
                        .all(|face| world.texture(pos, face).is_some()),
                "{block:?} at {pos} has no texture"
            );
        }
    }
}

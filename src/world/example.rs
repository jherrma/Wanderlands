//! The example world behind the main menu (`specification/MENUS.md`, The
//! main menu). It is only for looking at: it has no way to change a block,
//! it is never saved, and it is a world of its own, apart from the world the
//! player plays in.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::blocks::def::Face;
use crate::blocks::kinds::leaves::Leaves;
use crate::blocks::kinds::wood::{WoodBlock, WoodKind};
use crate::render::flat_world::DrawnWorld;
use crate::worldgen::{EXAMPLE_WIDTH, ExampleBlock, example_world};

/// The blocks of the example world, made once from its fixed seed.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct ExampleWorld {
    blocks: HashMap<IVec3, ExampleBlock>,
    highest: i32,
}

impl Default for ExampleWorld {
    fn default() -> Self {
        let mut blocks = HashMap::new();
        example_world(|pos, block| {
            blocks.insert(pos, block);
        });
        let highest = blocks.keys().map(|pos| pos.y).max().unwrap_or(0);
        Self { blocks, highest }
    }
}

impl ExampleWorld {
    /// The block at a place; `None` for air.
    pub fn block(&self, pos: IVec3) -> Option<ExampleBlock> {
        self.blocks.get(&pos).copied()
    }
}

impl DrawnWorld for ExampleWorld {
    fn is_solid(&self, pos: IVec3) -> bool {
        self.blocks.contains_key(&pos)
    }

    fn width(&self) -> i32 {
        EXAMPLE_WIDTH
    }

    fn highest_level(&self) -> i32 {
        self.highest
    }

    fn block_id(&self, pos: IVec3) -> Option<String> {
        self.block(pos).map(|block| block.id().to_owned())
    }

    /// Logs and leaves show the texture of their tree type.
    fn texture(&self, pos: IVec3, face: Face) -> Option<String> {
        match self.block(pos)? {
            ExampleBlock::Log(tree) => Some(
                WoodBlock {
                    kind: WoodKind::Log,
                    tree,
                }
                .texture()
                .to_owned(),
            ),
            ExampleBlock::Leaves(tree) => Some(Leaves { tree }.texture().to_owned()),
            other => crate::blocks::breaking::face_texture(other.id(), face),
        }
    }

    fn see_through(&self, pos: IVec3) -> bool {
        matches!(
            self.block(pos),
            Some(ExampleBlock::Water | ExampleBlock::Leaves(_))
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn every_block_of_the_example_world_shows_a_texture_or_is_water() {
        // A block without a texture would show the placeholder picture.
        let world = ExampleWorld::default();
        for (pos, block) in &world.blocks {
            assert!(
                *block == ExampleBlock::Water
                    || [Face::Top, Face::Bottom, Face::Side]
                        .into_iter()
                        .all(|face| world.texture(*pos, face).is_some()),
                "{block:?} at {pos} has no texture"
            );
        }
    }
}

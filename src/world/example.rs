//! The example world behind the main menu (`specification/MENUS.md`, The
//! main menu). It is only for looking at: it has no way to change a block,
//! it is never saved, and it is a world of its own, apart from the world the
//! player plays in.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::blocks::def::Face;
use crate::blocks::kinds::leaves::Leaves;
use crate::blocks::kinds::wood::{Log, LogAxis};
use crate::blocks::tree_type::TreeType;
use crate::render::flat_world::{DrawnWorld, face_of};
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
        matches!(
            self.block(pos),
            Some(ExampleBlock::Water | ExampleBlock::Leaves(_))
        )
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
            .blocks
            .iter()
            .filter_map(|(pos, block)| match block {
                ExampleBlock::Log(tree) => Some((*pos, *tree)),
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

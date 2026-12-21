//! Dirt, the grass block, sand and gravel: the tests of their definitions.
//!
//! The block registry (issue #14) does not exist yet, so the definitions are a
//! small table, the block table, defined by `data/scripts/core/blocks.lua`. Every value comes from the game spec:
//! `specification/BLOCKS.md`, `game-mechanics/BLOCKS.md` (Ids, properties,
//! drops and tools) and `game-mechanics/BREAKING-TIMES.md` (Breaking times).

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use crate::blocks::def::{BlockDef, block, blocks, drops, falls};
    use crate::items::tools::ToolClass;
    use crate::items::tools::{Material, Tool};

    const DIRT: &str = "wanderlands:block:dirt";
    const GRASS_BLOCK: &str = "wanderlands:block:grass_block";
    /// The dirt item, which dirt and the grass block drop (`game-mechanics/BLOCKS.md`, Ids).
    const DIRT_ITEM: &str = "wanderlands:item:dirt";

    const MATERIALS: [Material; 6] = [
        Material::Wood,
        Material::Stone,
        Material::Copper,
        Material::Iron,
        Material::Gold,
        Material::Diamond,
    ];
    const OTHER_CLASSES: [ToolClass; 5] = [
        ToolClass::Pickaxe,
        ToolClass::Axe,
        ToolClass::Hoe,
        ToolClass::Sword,
        ToolClass::Scissors,
    ];

    #[expect(
        clippy::panic,
        reason = "a test fails by panicking; rule 28 covers non-test code"
    )]
    fn def(id: &str) -> &'static BlockDef {
        match block(id) {
            Some(def) => def,
            None => panic!("{id} is not defined"),
        }
    }

    #[test]
    fn block_ids_are_unique() {
        for (i, a) in blocks().iter().enumerate() {
            for b in &blocks()[i + 1..] {
                assert_ne!(a.id, b.id, "every block kind has exactly one id");
            }
        }
    }

    #[test]
    fn dirt_drops_one_dirt_by_hand_and_with_every_tool() {
        let dirt = def(DIRT);
        assert_eq!(drops(dirt, None), (DIRT_ITEM, 1));
        for class in OTHER_CLASSES.into_iter().chain([ToolClass::Shovel]) {
            for material in MATERIALS {
                assert_eq!(drops(dirt, Some(Tool { class, material })), (DIRT_ITEM, 1));
            }
        }
    }

    #[test]
    fn grass_block_drops_dirt_never_itself() {
        let grass = def(GRASS_BLOCK);
        assert_eq!(drops(grass, None), (DIRT_ITEM, 1));
        for class in OTHER_CLASSES.into_iter().chain([ToolClass::Shovel]) {
            for material in MATERIALS {
                assert_eq!(drops(grass, Some(Tool { class, material })), (DIRT_ITEM, 1));
            }
        }
    }

    const SAND: &str = "wanderlands:block:sand";
    const GRAVEL: &str = "wanderlands:block:gravel";

    #[test]
    fn sand_and_gravel_drop_themselves_by_hand_and_with_every_tool() {
        // game-mechanics/BLOCKS.md, Blocks: drops and tools ("itself", needs nothing).
        for (id, item) in [
            (SAND, "wanderlands:item:sand"),
            (GRAVEL, "wanderlands:item:gravel"),
        ] {
            let def = def(id);
            assert_eq!(drops(def, None), (item, 1), "{id} by hand");
            for class in OTHER_CLASSES.into_iter().chain([ToolClass::Shovel]) {
                for material in MATERIALS {
                    assert_eq!(
                        drops(def, Some(Tool { class, material })),
                        (item, 1),
                        "{class:?} of {material:?} on {id}"
                    );
                }
            }
        }
    }

    #[test]
    fn only_sand_and_gravel_fall() {
        // specification/FALLING-BLOCKS.md, Which blocks fall: in the MVP sand
        // and gravel fall, every other block stays where it is.
        assert!(falls(SAND), "sand falls");
        assert!(falls(GRAVEL), "gravel falls");
        for id in [
            DIRT,
            GRASS_BLOCK,
            "wanderlands:block:stone",
            "wanderlands:block:workbench",
            "wanderlands:block:bedrock",
            "wanderlands:block:air",
            "wanderlands:not_a_block",
        ] {
            assert!(!falls(id), "{id} stays where it is");
        }
    }
}

//! Dirt, the grass block, sand and gravel: the tests of their definitions.
//!
//! The block registry (issue #14) does not exist yet, so the definitions are a
//! small table, `BLOCKS` in `blocks/def.rs`. Every value comes from the game spec:
//! `specification/BLOCKS.md`, `game-mechanics/BLOCKS.md` (Ids, properties,
//! drops and tools) and `game-mechanics/BREAKING-TIMES.md` (Breaking times).

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use std::time::Duration;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use crate::blocks::def::{BLOCKS, BlockDef, Face, block, break_time, drops, falls};
    use crate::ids::{BASE_NAMESPACE, is_valid_id};
    use crate::items::tools::ToolClass;
    use crate::items::tools::{Material, Tool};
    use crate::modes::GameMode;

    const DIRT: &str = "wanderlands:dirt";
    const GRASS_BLOCK: &str = "wanderlands:grass_block";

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

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    fn shovel(material: Material) -> Option<Tool> {
        Some(Tool {
            class: ToolClass::Shovel,
            material,
        })
    }

    #[test]
    fn dirt_and_grass_block_are_defined_under_the_base_namespace() {
        for id in [DIRT, GRASS_BLOCK] {
            let def = def(id);
            assert!(is_valid_id(def.id), "{id} follows the id rules");
            assert_eq!(def.id.split(':').next(), Some(BASE_NAMESPACE));
        }
    }

    #[test]
    fn block_ids_are_unique() {
        for (i, a) in BLOCKS.iter().enumerate() {
            for b in &BLOCKS[i + 1..] {
                assert_ne!(a.id, b.id, "every block kind has exactly one id");
            }
        }
    }

    #[test]
    fn dirt_and_grass_block_are_solid_opaque_placeable_and_dark() {
        // game-mechanics/BLOCKS.md, Blocks: properties; placeable for the
        // grass block is issue #125's acceptance ("both can be placed").
        for id in [DIRT, GRASS_BLOCK] {
            let def = def(id);
            assert!(def.solid, "{id} is solid");
            assert!(def.opaque, "{id} is not transparent");
            assert!(def.placeable, "{id} can be placed");
            assert_eq!(def.light, 0, "{id} gives no light");
        }
    }

    #[test]
    fn dirt_drops_one_dirt_by_hand_and_with_every_tool() {
        let dirt = def(DIRT);
        assert_eq!(drops(dirt, None), (DIRT, 1));
        for class in OTHER_CLASSES.into_iter().chain([ToolClass::Shovel]) {
            for material in MATERIALS {
                assert_eq!(drops(dirt, Some(Tool { class, material })), (DIRT, 1));
            }
        }
    }

    #[test]
    fn grass_block_drops_dirt_never_itself() {
        let grass = def(GRASS_BLOCK);
        assert_eq!(drops(grass, None), (DIRT, 1));
        for class in OTHER_CLASSES.into_iter().chain([ToolClass::Shovel]) {
            for material in MATERIALS {
                assert_eq!(drops(grass, Some(Tool { class, material })), (DIRT, 1));
            }
        }
    }

    #[test]
    fn dirt_breaking_times_match_the_table() {
        // game-mechanics/BREAKING-TIMES.md, row "Dirt, sand".
        let dirt = def(DIRT);
        assert_eq!(break_time(dirt, None, GameMode::Survival), ms(750));
        let expected = [400, 200, 150, 150, 100, 100];
        for (material, millis) in MATERIALS.into_iter().zip(expected) {
            assert_eq!(
                break_time(dirt, shovel(material), GameMode::Survival),
                ms(millis),
                "{material:?} shovel on dirt"
            );
        }
    }

    #[test]
    fn grass_block_breaking_times_match_the_table() {
        // game-mechanics/BREAKING-TIMES.md, row "Grass block, gravel".
        let grass = def(GRASS_BLOCK);
        assert_eq!(break_time(grass, None, GameMode::Survival), ms(900));
        let expected = [450, 250, 200, 150, 100, 150];
        for (material, millis) in MATERIALS.into_iter().zip(expected) {
            assert_eq!(
                break_time(grass, shovel(material), GameMode::Survival),
                ms(millis),
                "{material:?} shovel on a grass block"
            );
        }
    }

    #[test]
    fn tools_of_other_classes_take_the_hand_time() {
        for id in [DIRT, GRASS_BLOCK] {
            let def = def(id);
            let hand = break_time(def, None, GameMode::Survival);
            for class in OTHER_CLASSES {
                for material in MATERIALS {
                    let tool = Some(Tool { class, material });
                    assert_eq!(
                        break_time(def, tool, GameMode::Survival),
                        hand,
                        "{class:?} of {material:?} on {id}"
                    );
                }
            }
        }
    }

    #[test]
    fn every_shovel_is_faster_than_the_hand() {
        for id in [DIRT, GRASS_BLOCK] {
            let def = def(id);
            let hand = break_time(def, None, GameMode::Survival);
            for material in MATERIALS {
                assert!(break_time(def, shovel(material), GameMode::Survival) < hand);
            }
        }
    }

    #[test]
    fn creative_mode_breaks_at_once() {
        for id in [DIRT, GRASS_BLOCK] {
            let def = def(id);
            assert_eq!(break_time(def, None, GameMode::Creative), Duration::ZERO);
            assert_eq!(
                break_time(def, shovel(Material::Wood), GameMode::Creative),
                Duration::ZERO
            );
        }
    }

    const SAND: &str = "wanderlands:sand";
    const GRAVEL: &str = "wanderlands:gravel";

    #[test]
    fn sand_and_gravel_are_placeable_solid_blocks_under_the_base_namespace() {
        // game-mechanics/BLOCKS.md, Blocks: ids and states and Blocks: properties.
        for id in [SAND, GRAVEL] {
            let def = def(id);
            assert!(is_valid_id(def.id), "{id} follows the id rules");
            assert_eq!(def.id.split(':').next(), Some(BASE_NAMESPACE));
            assert!(def.solid, "{id} is solid");
            assert!(def.opaque, "{id} is not transparent");
            assert!(def.placeable, "{id} can be placed");
            assert_eq!(def.light, 0, "{id} gives no light");
        }
    }

    #[test]
    fn sand_and_gravel_drop_themselves_by_hand_and_with_every_tool() {
        // game-mechanics/BLOCKS.md, Blocks: drops and tools ("itself", needs nothing).
        for id in [SAND, GRAVEL] {
            let def = def(id);
            assert_eq!(drops(def, None), (id, 1), "{id} by hand");
            for class in OTHER_CLASSES.into_iter().chain([ToolClass::Shovel]) {
                for material in MATERIALS {
                    assert_eq!(
                        drops(def, Some(Tool { class, material })),
                        (id, 1),
                        "{class:?} of {material:?} on {id}"
                    );
                }
            }
        }
    }

    #[test]
    fn sand_breaking_times_match_the_table() {
        // game-mechanics/BREAKING-TIMES.md, row "Dirt, sand".
        let sand = def(SAND);
        assert_eq!(break_time(sand, None, GameMode::Survival), ms(750));
        let expected = [400, 200, 150, 150, 100, 100];
        for (material, millis) in MATERIALS.into_iter().zip(expected) {
            assert_eq!(
                break_time(sand, shovel(material), GameMode::Survival),
                ms(millis),
                "{material:?} shovel on sand"
            );
        }
    }

    #[test]
    fn gravel_breaking_times_match_the_table() {
        // game-mechanics/BREAKING-TIMES.md, row "Grass block, gravel".
        let gravel = def(GRAVEL);
        assert_eq!(break_time(gravel, None, GameMode::Survival), ms(900));
        let expected = [450, 250, 200, 150, 100, 150];
        for (material, millis) in MATERIALS.into_iter().zip(expected) {
            assert_eq!(
                break_time(gravel, shovel(material), GameMode::Survival),
                ms(millis),
                "{material:?} shovel on gravel"
            );
        }
    }

    #[test]
    fn sand_and_gravel_each_show_their_own_texture_on_every_face() {
        // Issue #138: sand and gravel have one look on all faces, each its
        // own, found by the logical name `namespace:block/name`.
        for (id, name) in [
            (SAND, "wanderlands:block/sand"),
            (GRAVEL, "wanderlands:block/gravel"),
        ] {
            for face in [Face::Top, Face::Bottom, Face::Side] {
                assert_eq!(def(id).face_texture(face), Some(name), "{id} {face:?}");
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
            "wanderlands:stone",
            "wanderlands:workbench",
            "wanderlands:bedrock",
            "wanderlands:air",
            "wanderlands:not_a_block",
        ] {
            assert!(!falls(id), "{id} stays where it is");
        }
    }

    #[test]
    fn tools_other_than_the_shovel_take_the_hand_time_on_sand_and_gravel() {
        // specification/ITEMS.md, Tools: only the shovel is faster on sand and gravel.
        for id in [SAND, GRAVEL] {
            let def = def(id);
            let hand = break_time(def, None, GameMode::Survival);
            for class in OTHER_CLASSES {
                for material in MATERIALS {
                    let tool = Some(Tool { class, material });
                    assert_eq!(
                        break_time(def, tool, GameMode::Survival),
                        hand,
                        "{class:?} of {material:?} on {id}"
                    );
                }
            }
        }
    }
}

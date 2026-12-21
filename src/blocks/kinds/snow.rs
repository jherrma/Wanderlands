//! Snow and the snow block (issue #715; `specification/BLOCKS.md`, Snow and
//! Snow block; `game-mechanics/BLOCKS.md`, Blocks: snow, drops and tools;
//! `game-mechanics/BREAKING-TIMES.md`, rows "Snow" and "Snow block").
//!
//! Snow is one block kind with a layers state, 1 to 8 layers, each an eighth
//! of a block high. It lies on a solid block, breaks at once, and gives one
//! snowball for each layer, but only to a shovel. Placing snow on snow adds
//! a layer, up to eight. The snow block is a full block of its own, crafted
//! from nine snowballs; it breaks faster with a shovel and gives the nine
//! snowballs back, but only to a shovel.
//!
//! Whether snow stops the player is open in the game spec
//! (`specification/BLOCKS.md`, Open questions); here it is passable at every
//! number of layers, and it is drawn as high as its layers.

use std::time::Duration;

use crate::blocks::state::{BlockStates, LAYERS};
use crate::blocks::times;
use crate::items::materials::SNOWBALL_ID;
use crate::items::tools::{Tool, ToolClass};
use crate::modes::GameMode;

/// The id of snow (`game-mechanics/BLOCKS.md`, Ids).
pub const SNOW_ID: &str = "wanderlands:block:snow";
/// The id of the snow block.
pub const SNOW_BLOCK_ID: &str = "wanderlands:block:snow_block";
/// The texture of snow, on every face.
pub const TEXTURE: &str = "wanderlands:block/snow";
/// The texture of the snow block, on every face.
pub const BLOCK_TEXTURE: &str = "wanderlands:block/snow_block";

/// The most layers snow has: eight make a full block's height.
pub const MOST_LAYERS: u8 = 8;
/// The snowballs the snow block is made of and gives back
/// (`game-mechanics/RECIPES.md`, Snow block).
pub const SNOWBALLS_IN_A_BLOCK: u32 = 9;

/// The number of layers in the states `states`: 1 when they hold none, or
/// one that is not a whole number from 1 to 8, as a damaged save could
/// (`AGENTS.md` rule 28).
pub fn layers(states: &BlockStates) -> u8 {
    states
        .get(LAYERS)
        .and_then(|value| value.parse::<u8>().ok())
        .filter(|layers| (1..=MOST_LAYERS).contains(layers))
        .unwrap_or(1)
}

/// The states of snow with `layers` layers, kept within 1 to 8.
pub fn layer_states(layers: u8) -> BlockStates {
    let mut states = BlockStates::new();
    // A number is always a valid state value.
    let _ = states.set(LAYERS, &layers.clamp(1, MOST_LAYERS).to_string());
    states
}

/// The layers of snow after one more is placed on it, or `None` when it
/// already has eight.
pub fn with_one_more_layer(layers: u8) -> Option<u8> {
    (layers < MOST_LAYERS).then_some(layers + 1)
}

/// How high snow of `layers` layers is, in blocks.
pub fn height(layers: u8) -> f32 {
    f32::from(layers.clamp(1, MOST_LAYERS)) / f32::from(MOST_LAYERS)
}

fn is_shovel(tool: Option<Tool>) -> bool {
    tool.is_some_and(|tool| tool.class == ToolClass::Shovel)
}

/// Snow breaks at once, by hand and with every tool.
pub fn snow_break_time(_tool: Option<Tool>, _mode: GameMode) -> Duration {
    Duration::ZERO
}

/// What breaking snow of `layers` layers gives: one snowball for each layer
/// to a shovel of any material, nothing to anything else.
pub fn snow_drops(layers: u8, tool: Option<Tool>) -> Option<(&'static str, u32)> {
    is_shovel(tool).then(|| (SNOWBALL_ID, u32::from(layers.clamp(1, MOST_LAYERS))))
}

/// How long breaking the snow block takes: hardness 0.2, faster with a
/// shovel, which alone collects it. In creative mode it breaks at once.
pub fn block_break_time(tool: Option<Tool>, mode: GameMode) -> Duration {
    if mode == GameMode::Creative {
        return Duration::ZERO;
    }
    match tool {
        Some(tool) if tool.class == ToolClass::Shovel => {
            times::HARDNESS_0_2.tool_time(tool.material, true)
        }
        _ => times::HARDNESS_0_2.hand_time(false),
    }
}

/// What breaking the snow block gives: nine snowballs to a shovel, nothing
/// to anything else.
pub fn block_drops(tool: Option<Tool>) -> Option<(&'static str, u32)> {
    is_shovel(tool).then_some((SNOWBALL_ID, SNOWBALLS_IN_A_BLOCK))
}

#[cfg(test)]
mod tests {
    // In the web version the tests run through the wasm test runner (scripts/test-web.sh).
    use super::*;
    use crate::items::tools::Material;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    fn tool(class: ToolClass, material: Material) -> Option<Tool> {
        Some(Tool { class, material })
    }

    #[test]
    fn snow_gives_one_snowball_a_layer_to_a_shovel_and_nothing_otherwise() {
        // game-mechanics/BLOCKS.md, Blocks: snow.
        for layers in 1..=MOST_LAYERS {
            for material in Material::ALL {
                let shovel = tool(ToolClass::Shovel, material);
                assert_eq!(
                    snow_drops(layers, shovel),
                    Some((SNOWBALL_ID, u32::from(layers)))
                );
            }
            assert_eq!(snow_drops(layers, None), None, "by hand");
            assert_eq!(
                snow_drops(layers, tool(ToolClass::Pickaxe, Material::Iron)),
                None
            );
        }
    }

    #[test]
    fn the_snow_block_gives_nine_snowballs_to_a_shovel_only() {
        // game-mechanics/BLOCKS.md, Blocks: snow; game-mechanics/RECIPES.md.
        let shovel = tool(ToolClass::Shovel, Material::Wood);
        assert_eq!(block_drops(shovel), Some((SNOWBALL_ID, 9)));
        assert_eq!(block_drops(None), None);
        assert_eq!(block_drops(tool(ToolClass::Axe, Material::Diamond)), None);
    }

    #[test]
    fn snow_breaks_at_once_and_the_snow_block_takes_its_times() {
        // game-mechanics/BREAKING-TIMES.md, rows "Snow" and "Snow block".
        for t in [None, tool(ToolClass::Shovel, Material::Gold)] {
            assert_eq!(snow_break_time(t, GameMode::Survival), Duration::ZERO);
        }
        let s = GameMode::Survival;
        assert_eq!(block_break_time(None, s), Duration::from_secs(1));
        let wood = tool(ToolClass::Shovel, Material::Wood);
        assert_eq!(block_break_time(wood, s), Duration::from_millis(150));
        let diamond = tool(ToolClass::Shovel, Material::Diamond);
        assert_eq!(block_break_time(diamond, s), Duration::from_millis(50));
        let pickaxe = tool(ToolClass::Pickaxe, Material::Diamond);
        assert_eq!(
            block_break_time(pickaxe, s),
            Duration::from_secs(1),
            "like the hand"
        );
        assert_eq!(block_break_time(None, GameMode::Creative), Duration::ZERO);
    }

    #[test]
    fn placing_snow_on_snow_adds_a_layer_up_to_eight() {
        // game-mechanics/BLOCKS.md, Blocks: snow.
        for layers in 1..MOST_LAYERS {
            assert_eq!(with_one_more_layer(layers), Some(layers + 1));
        }
        assert_eq!(with_one_more_layer(MOST_LAYERS), None);
    }

    #[test]
    fn layers_read_back_and_eight_are_a_full_block_high() {
        for n in 1..=MOST_LAYERS {
            assert_eq!(layers(&layer_states(n)), n);
        }
        assert_eq!(height(MOST_LAYERS), 1.0);
        assert_eq!(height(1), 0.125);
        assert_eq!(layers(&BlockStates::new()), 1, "no state: one layer");
        for bad in ["0", "9", "x"] {
            let mut states = BlockStates::new();
            let _ = states.set(LAYERS, bad);
            assert_eq!(layers(&states), 1, "{bad}");
        }
    }
}

//! The assets built into the program. This file is the only one in `src/`
//! that names files in `assets/`.
//!
//! This file uses no other file of the area: `lookup` uses it and makes
//! `BuiltIn` one of its sources.

/// The assets built into the program. This table and `BUILT_IN_FONTS` are the
/// only places that name a built-in asset file.
pub(super) const BUILT_IN: &[(&str, &[u8])] = &[
    (
        "wanderlands:block/dirt",
        include_bytes!("../../assets/textures/blocks/dirt.png"),
    ),
    (
        "wanderlands:block/grass_block",
        include_bytes!("../../assets/textures/blocks/grass_block.png"),
    ),
    (
        "wanderlands:block/grass_block_side",
        include_bytes!("../../assets/textures/blocks/grass_block_side.png"),
    ),
    (
        "wanderlands:block/workbench_top",
        include_bytes!("../../assets/textures/blocks/workbench_top.png"),
    ),
    (
        "wanderlands:block/workbench_side",
        include_bytes!("../../assets/textures/blocks/workbench_side.png"),
    ),
    (
        "wanderlands:item/stick",
        include_bytes!("../../assets/textures/items/stick.png"),
    ),
    (
        "wanderlands:block/sand",
        include_bytes!("../../assets/textures/blocks/sand.png"),
    ),
    (
        "wanderlands:block/gravel",
        include_bytes!("../../assets/textures/blocks/gravel.png"),
    ),
    (
        "wanderlands:block/bedrock",
        include_bytes!("../../assets/textures/blocks/bedrock.png"),
    ),
    (
        "wanderlands:block/stone",
        include_bytes!("../../assets/textures/blocks/stone.png"),
    ),
    (
        "wanderlands:block/cobblestone",
        include_bytes!("../../assets/textures/blocks/cobblestone.png"),
    ),
    (
        "wanderlands:block/coal_ore",
        include_bytes!("../../assets/textures/blocks/coal_ore.png"),
    ),
    (
        "wanderlands:block/copper_ore",
        include_bytes!("../../assets/textures/blocks/copper_ore.png"),
    ),
    (
        "wanderlands:block/iron_ore",
        include_bytes!("../../assets/textures/blocks/iron_ore.png"),
    ),
    (
        "wanderlands:block/gold_ore",
        include_bytes!("../../assets/textures/blocks/gold_ore.png"),
    ),
    (
        "wanderlands:block/diamond_ore",
        include_bytes!("../../assets/textures/blocks/diamond_ore.png"),
    ),
    (
        "wanderlands:block/obsidian",
        include_bytes!("../../assets/textures/blocks/obsidian.png"),
    ),
    (
        "wanderlands:block/oak_log_top",
        include_bytes!("../../assets/textures/blocks/oak_log_top.png"),
    ),
    (
        "wanderlands:block/oak_log_side",
        include_bytes!("../../assets/textures/blocks/oak_log_side.png"),
    ),
    (
        "wanderlands:block/birch_log_top",
        include_bytes!("../../assets/textures/blocks/birch_log_top.png"),
    ),
    (
        "wanderlands:block/birch_log_side",
        include_bytes!("../../assets/textures/blocks/birch_log_side.png"),
    ),
    (
        "wanderlands:block/beech_log_top",
        include_bytes!("../../assets/textures/blocks/beech_log_top.png"),
    ),
    (
        "wanderlands:block/beech_log_side",
        include_bytes!("../../assets/textures/blocks/beech_log_side.png"),
    ),
    (
        "wanderlands:block/pine_log_top",
        include_bytes!("../../assets/textures/blocks/pine_log_top.png"),
    ),
    (
        "wanderlands:block/pine_log_side",
        include_bytes!("../../assets/textures/blocks/pine_log_side.png"),
    ),
    (
        "wanderlands:block/oak_planks",
        include_bytes!("../../assets/textures/blocks/oak_planks.png"),
    ),
    (
        "wanderlands:block/birch_planks",
        include_bytes!("../../assets/textures/blocks/birch_planks.png"),
    ),
    (
        "wanderlands:block/beech_planks",
        include_bytes!("../../assets/textures/blocks/beech_planks.png"),
    ),
    (
        "wanderlands:block/pine_planks",
        include_bytes!("../../assets/textures/blocks/pine_planks.png"),
    ),
    (
        "wanderlands:block/oak_leaves",
        include_bytes!("../../assets/textures/blocks/oak_leaves.png"),
    ),
    (
        "wanderlands:block/birch_leaves",
        include_bytes!("../../assets/textures/blocks/birch_leaves.png"),
    ),
    (
        "wanderlands:block/beech_leaves",
        include_bytes!("../../assets/textures/blocks/beech_leaves.png"),
    ),
    (
        "wanderlands:block/pine_leaves",
        include_bytes!("../../assets/textures/blocks/pine_leaves.png"),
    ),
    (
        "wanderlands:block/furnace",
        include_bytes!("../../assets/textures/blocks/furnace.png"),
    ),
    (
        "wanderlands:block/furnace_front",
        include_bytes!("../../assets/textures/blocks/furnace_front.png"),
    ),
    (
        "wanderlands:block/furnace_front_lit",
        include_bytes!("../../assets/textures/blocks/furnace_front_lit.png"),
    ),
    (
        "wanderlands:env/crack_1",
        include_bytes!("../../assets/textures/env/crack_1.png"),
    ),
    (
        "wanderlands:env/crack_2",
        include_bytes!("../../assets/textures/env/crack_2.png"),
    ),
    (
        "wanderlands:env/crack_3",
        include_bytes!("../../assets/textures/env/crack_3.png"),
    ),
    (
        "wanderlands:env/crack_4",
        include_bytes!("../../assets/textures/env/crack_4.png"),
    ),
    (
        "wanderlands:env/crack_5",
        include_bytes!("../../assets/textures/env/crack_5.png"),
    ),
    (
        "wanderlands:env/crack_6",
        include_bytes!("../../assets/textures/env/crack_6.png"),
    ),
    (
        "wanderlands:env/crack_7",
        include_bytes!("../../assets/textures/env/crack_7.png"),
    ),
    (
        "wanderlands:env/crack_8",
        include_bytes!("../../assets/textures/env/crack_8.png"),
    ),
    (
        "wanderlands:env/crack_9",
        include_bytes!("../../assets/textures/env/crack_9.png"),
    ),
    (
        "wanderlands:env/crack_10",
        include_bytes!("../../assets/textures/env/crack_10.png"),
    ),
    (
        "wanderlands:env/crack_11",
        include_bytes!("../../assets/textures/env/crack_11.png"),
    ),
    (
        "wanderlands:env/crack_12",
        include_bytes!("../../assets/textures/env/crack_12.png"),
    ),
    (
        "wanderlands:env/crack_13",
        include_bytes!("../../assets/textures/env/crack_13.png"),
    ),
    (
        "wanderlands:env/crack_14",
        include_bytes!("../../assets/textures/env/crack_14.png"),
    ),
    (
        "wanderlands:env/crack_15",
        include_bytes!("../../assets/textures/env/crack_15.png"),
    ),
    (
        "wanderlands:creature/placeholder_cube",
        include_bytes!("../../assets/textures/mobs/placeholder_cube/skin.png"),
    ),
];

/// The fonts built into the program, one per script (`TOOLS.md`, Fonts). Like
/// `BUILT_IN`, this table names the files.
pub(super) const BUILT_IN_FONTS: &[(&str, &[u8])] = &[(
    "wanderlands:font/latin",
    include_bytes!("../../assets/fonts/ark-pixel-12px/ark-pixel-12px-proportional-latin.otf"),
)];

/// The built-in assets, the source the lookup always asks last.
pub struct BuiltIn;

impl BuiltIn {
    /// Who the source is, for problem reports.
    pub const LABEL: &'static str = "built-in";

    /// The stored bytes of the built-in asset with this logical name, if any.
    pub fn find(name: &str) -> Option<&'static [u8]> {
        BUILT_IN
            .iter()
            .chain(BUILT_IN_FONTS)
            .find(|(entry, _)| *entry == name)
            .map(|(_, bytes)| *bytes)
    }
}

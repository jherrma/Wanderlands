//! The assets built into the program. This file is the only one in `src/`
//! that names files in `assets/`.
//!
//! This file uses no other file of the area: `lookup` uses it and makes
//! `BuiltIn` one of its sources.

/// The textures built into the program. This table, `BUILT_IN_ICONS`,
/// `BUILT_IN_PICTURES`, `BUILT_IN_FONTS`, `BUILT_IN_MODELS`, `BUILT_IN_SOUNDS` and
/// `BUILT_IN_MUSIC` are the only places that name a built-in asset file.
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
        "wanderlands:block/chest_top",
        include_bytes!("../../assets/textures/blocks/chest_top.png"),
    ),
    (
        "wanderlands:block/chest_side",
        include_bytes!("../../assets/textures/blocks/chest_side.png"),
    ),
    (
        "wanderlands:block/chest_front",
        include_bytes!("../../assets/textures/blocks/chest_front.png"),
    ),
    (
        "wanderlands:block/chest_front_left",
        include_bytes!("../../assets/textures/blocks/chest_front_left.png"),
    ),
    (
        "wanderlands:block/chest_front_right",
        include_bytes!("../../assets/textures/blocks/chest_front_right.png"),
    ),
    (
        "wanderlands:block/chest_back_left",
        include_bytes!("../../assets/textures/blocks/chest_back_left.png"),
    ),
    (
        "wanderlands:block/chest_back_right",
        include_bytes!("../../assets/textures/blocks/chest_back_right.png"),
    ),
    (
        "wanderlands:block/chest_top_north",
        include_bytes!("../../assets/textures/blocks/chest_top_north.png"),
    ),
    (
        "wanderlands:block/chest_top_east",
        include_bytes!("../../assets/textures/blocks/chest_top_east.png"),
    ),
    (
        "wanderlands:block/chest_top_south",
        include_bytes!("../../assets/textures/blocks/chest_top_south.png"),
    ),
    (
        "wanderlands:block/chest_top_west",
        include_bytes!("../../assets/textures/blocks/chest_top_west.png"),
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
        "wanderlands:block/glass",
        include_bytes!("../../assets/textures/blocks/glass.png"),
    ),
    (
        "wanderlands:block/cloud",
        include_bytes!("../../assets/textures/blocks/cloud.png"),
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
        "wanderlands:block/furnace_top",
        include_bytes!("../../assets/textures/blocks/furnace_top.png"),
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
        "wanderlands:block/fence",
        include_bytes!("../../assets/textures/blocks/fence.png"),
    ),
    (
        "wanderlands:block/fence_gate",
        include_bytes!("../../assets/textures/blocks/fence_gate.png"),
    ),
    (
        "wanderlands:block/wooden_door_lower",
        include_bytes!("../../assets/textures/blocks/wooden_door_lower.png"),
    ),
    (
        "wanderlands:block/wooden_door_upper",
        include_bytes!("../../assets/textures/blocks/wooden_door_upper.png"),
    ),
    (
        "wanderlands:block/bed_top",
        include_bytes!("../../assets/textures/blocks/bed_top.png"),
    ),
    (
        "wanderlands:block/bed_side",
        include_bytes!("../../assets/textures/blocks/bed_side.png"),
    ),
    (
        "wanderlands:block/oak_sapling",
        include_bytes!("../../assets/textures/blocks/oak_sapling.png"),
    ),
    (
        "wanderlands:block/birch_sapling",
        include_bytes!("../../assets/textures/blocks/birch_sapling.png"),
    ),
    (
        "wanderlands:block/beech_sapling",
        include_bytes!("../../assets/textures/blocks/beech_sapling.png"),
    ),
    (
        "wanderlands:block/pine_sapling",
        include_bytes!("../../assets/textures/blocks/pine_sapling.png"),
    ),
    (
        "wanderlands:block/grass",
        include_bytes!("../../assets/textures/blocks/grass.png"),
    ),
    (
        "wanderlands:block/high_grass",
        include_bytes!("../../assets/textures/blocks/high_grass.png"),
    ),
    (
        "wanderlands:block/dandelion",
        include_bytes!("../../assets/textures/blocks/dandelion.png"),
    ),
    (
        "wanderlands:block/poppy",
        include_bytes!("../../assets/textures/blocks/poppy.png"),
    ),
    (
        "wanderlands:block/torch",
        include_bytes!("../../assets/textures/blocks/torch.png"),
    ),
    (
        "wanderlands:block/azure_bluet",
        include_bytes!("../../assets/textures/blocks/azure_bluet.png"),
    ),
    (
        "wanderlands:block/red_tulip",
        include_bytes!("../../assets/textures/blocks/red_tulip.png"),
    ),
    (
        "wanderlands:block/orange_tulip",
        include_bytes!("../../assets/textures/blocks/orange_tulip.png"),
    ),
    (
        "wanderlands:block/white_tulip",
        include_bytes!("../../assets/textures/blocks/white_tulip.png"),
    ),
    (
        "wanderlands:block/pink_tulip",
        include_bytes!("../../assets/textures/blocks/pink_tulip.png"),
    ),
    (
        "wanderlands:block/oxeye_daisy",
        include_bytes!("../../assets/textures/blocks/oxeye_daisy.png"),
    ),
    (
        "wanderlands:block/cornflower",
        include_bytes!("../../assets/textures/blocks/cornflower.png"),
    ),
    (
        "wanderlands:block/snow",
        include_bytes!("../../assets/textures/blocks/snow.png"),
    ),
    (
        "wanderlands:block/snow_block",
        include_bytes!("../../assets/textures/blocks/snow_block.png"),
    ),
    (
        "wanderlands:block/tilled_dirt",
        include_bytes!("../../assets/textures/blocks/tilled_dirt.png"),
    ),
    (
        "wanderlands:block/tilled_dirt_side",
        include_bytes!("../../assets/textures/blocks/tilled_dirt_side.png"),
    ),
    (
        "wanderlands:block/tilled_dirt_wet",
        include_bytes!("../../assets/textures/blocks/tilled_dirt_wet.png"),
    ),
    (
        "wanderlands:block/tilled_dirt_wet_side",
        include_bytes!("../../assets/textures/blocks/tilled_dirt_wet_side.png"),
    ),
    (
        "wanderlands:block/potato_crop_0",
        include_bytes!("../../assets/textures/blocks/potato_crop_0.png"),
    ),
    (
        "wanderlands:block/potato_crop_1",
        include_bytes!("../../assets/textures/blocks/potato_crop_1.png"),
    ),
    (
        "wanderlands:block/potato_crop_2",
        include_bytes!("../../assets/textures/blocks/potato_crop_2.png"),
    ),
    (
        "wanderlands:block/potato_crop_3",
        include_bytes!("../../assets/textures/blocks/potato_crop_3.png"),
    ),
    (
        "wanderlands:block/carrot_crop_0",
        include_bytes!("../../assets/textures/blocks/carrot_crop_0.png"),
    ),
    (
        "wanderlands:block/carrot_crop_1",
        include_bytes!("../../assets/textures/blocks/carrot_crop_1.png"),
    ),
    (
        "wanderlands:block/carrot_crop_2",
        include_bytes!("../../assets/textures/blocks/carrot_crop_2.png"),
    ),
    (
        "wanderlands:block/carrot_crop_3",
        include_bytes!("../../assets/textures/blocks/carrot_crop_3.png"),
    ),
    (
        "wanderlands:block/wheat_crop_0",
        include_bytes!("../../assets/textures/blocks/wheat_crop_0.png"),
    ),
    (
        "wanderlands:block/wheat_crop_1",
        include_bytes!("../../assets/textures/blocks/wheat_crop_1.png"),
    ),
    (
        "wanderlands:block/wheat_crop_2",
        include_bytes!("../../assets/textures/blocks/wheat_crop_2.png"),
    ),
    (
        "wanderlands:block/wheat_crop_3",
        include_bytes!("../../assets/textures/blocks/wheat_crop_3.png"),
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

/// The icons of the interface: the pictures of the items, named
/// `wanderlands:item/<name>`, and the status, warning and equipment icons,
/// named `wanderlands:ui/<name>`. Each has twice as many pixels as units on
/// screen. Like `BUILT_IN`, this table names the files.
pub(super) const BUILT_IN_ICONS: &[(&str, &[u8])] = &[
    (
        "wanderlands:item/arrow",
        include_bytes!("../../assets/ui/icons/items/arrow.png"),
    ),
    (
        "wanderlands:item/azure_bluet",
        include_bytes!("../../assets/ui/icons/items/azure_bluet.png"),
    ),
    (
        "wanderlands:item/baked_potato",
        include_bytes!("../../assets/ui/icons/items/baked_potato.png"),
    ),
    (
        "wanderlands:item/bed",
        include_bytes!("../../assets/ui/icons/items/bed.png"),
    ),
    (
        "wanderlands:item/bedrock",
        include_bytes!("../../assets/ui/icons/items/bedrock.png"),
    ),
    (
        "wanderlands:item/beech_leaves",
        include_bytes!("../../assets/ui/icons/items/beech_leaves.png"),
    ),
    (
        "wanderlands:item/beech_log",
        include_bytes!("../../assets/ui/icons/items/beech_log.png"),
    ),
    (
        "wanderlands:item/beech_planks",
        include_bytes!("../../assets/ui/icons/items/beech_planks.png"),
    ),
    (
        "wanderlands:item/beech_sapling",
        include_bytes!("../../assets/ui/icons/items/beech_sapling.png"),
    ),
    (
        "wanderlands:item/beech_wooden_stairs",
        include_bytes!("../../assets/ui/icons/items/beech_wooden_stairs.png"),
    ),
    (
        "wanderlands:item/birch_leaves",
        include_bytes!("../../assets/ui/icons/items/birch_leaves.png"),
    ),
    (
        "wanderlands:item/birch_log",
        include_bytes!("../../assets/ui/icons/items/birch_log.png"),
    ),
    (
        "wanderlands:item/birch_planks",
        include_bytes!("../../assets/ui/icons/items/birch_planks.png"),
    ),
    (
        "wanderlands:item/birch_sapling",
        include_bytes!("../../assets/ui/icons/items/birch_sapling.png"),
    ),
    (
        "wanderlands:item/birch_wooden_stairs",
        include_bytes!("../../assets/ui/icons/items/birch_wooden_stairs.png"),
    ),
    (
        "wanderlands:item/boiled_egg",
        include_bytes!("../../assets/ui/icons/items/boiled_egg.png"),
    ),
    (
        "wanderlands:item/bone",
        include_bytes!("../../assets/ui/icons/items/bone.png"),
    ),
    (
        "wanderlands:item/bonemeal",
        include_bytes!("../../assets/ui/icons/items/bonemeal.png"),
    ),
    (
        "wanderlands:item/bread",
        include_bytes!("../../assets/ui/icons/items/bread.png"),
    ),
    (
        "wanderlands:item/carrot",
        include_bytes!("../../assets/ui/icons/items/carrot.png"),
    ),
    (
        "wanderlands:item/charcoal",
        include_bytes!("../../assets/ui/icons/items/charcoal.png"),
    ),
    (
        "wanderlands:item/cloud",
        include_bytes!("../../assets/ui/icons/items/cloud.png"),
    ),
    (
        "wanderlands:item/coal",
        include_bytes!("../../assets/ui/icons/items/coal.png"),
    ),
    (
        "wanderlands:item/coal_ore",
        include_bytes!("../../assets/ui/icons/items/coal_ore.png"),
    ),
    (
        "wanderlands:item/cobblestone",
        include_bytes!("../../assets/ui/icons/items/cobblestone.png"),
    ),
    (
        "wanderlands:item/cooked_beef",
        include_bytes!("../../assets/ui/icons/items/cooked_beef.png"),
    ),
    (
        "wanderlands:item/cooked_chicken",
        include_bytes!("../../assets/ui/icons/items/cooked_chicken.png"),
    ),
    (
        "wanderlands:item/cooked_fish",
        include_bytes!("../../assets/ui/icons/items/cooked_fish.png"),
    ),
    (
        "wanderlands:item/cooked_mutton",
        include_bytes!("../../assets/ui/icons/items/cooked_mutton.png"),
    ),
    (
        "wanderlands:item/cooked_pork",
        include_bytes!("../../assets/ui/icons/items/cooked_pork.png"),
    ),
    (
        "wanderlands:item/copper_axe",
        include_bytes!("../../assets/ui/icons/items/copper_axe.png"),
    ),
    (
        "wanderlands:item/copper_hoe",
        include_bytes!("../../assets/ui/icons/items/copper_hoe.png"),
    ),
    (
        "wanderlands:item/copper_ingot",
        include_bytes!("../../assets/ui/icons/items/copper_ingot.png"),
    ),
    (
        "wanderlands:item/copper_ore",
        include_bytes!("../../assets/ui/icons/items/copper_ore.png"),
    ),
    (
        "wanderlands:item/copper_pickaxe",
        include_bytes!("../../assets/ui/icons/items/copper_pickaxe.png"),
    ),
    (
        "wanderlands:item/copper_shovel",
        include_bytes!("../../assets/ui/icons/items/copper_shovel.png"),
    ),
    (
        "wanderlands:item/copper_sword",
        include_bytes!("../../assets/ui/icons/items/copper_sword.png"),
    ),
    (
        "wanderlands:item/cornflower",
        include_bytes!("../../assets/ui/icons/items/cornflower.png"),
    ),
    (
        "wanderlands:item/dandelion",
        include_bytes!("../../assets/ui/icons/items/dandelion.png"),
    ),
    (
        "wanderlands:item/diamond",
        include_bytes!("../../assets/ui/icons/items/diamond.png"),
    ),
    (
        "wanderlands:item/diamond_axe",
        include_bytes!("../../assets/ui/icons/items/diamond_axe.png"),
    ),
    (
        "wanderlands:item/diamond_hoe",
        include_bytes!("../../assets/ui/icons/items/diamond_hoe.png"),
    ),
    (
        "wanderlands:item/diamond_ore",
        include_bytes!("../../assets/ui/icons/items/diamond_ore.png"),
    ),
    (
        "wanderlands:item/diamond_pickaxe",
        include_bytes!("../../assets/ui/icons/items/diamond_pickaxe.png"),
    ),
    (
        "wanderlands:item/diamond_shovel",
        include_bytes!("../../assets/ui/icons/items/diamond_shovel.png"),
    ),
    (
        "wanderlands:item/diamond_sword",
        include_bytes!("../../assets/ui/icons/items/diamond_sword.png"),
    ),
    (
        "wanderlands:item/dirt",
        include_bytes!("../../assets/ui/icons/items/dirt.png"),
    ),
    (
        "wanderlands:item/dough",
        include_bytes!("../../assets/ui/icons/items/dough.png"),
    ),
    (
        "wanderlands:item/egg",
        include_bytes!("../../assets/ui/icons/items/egg.png"),
    ),
    (
        "wanderlands:item/fence",
        include_bytes!("../../assets/ui/icons/items/fence.png"),
    ),
    (
        "wanderlands:item/fence_gate",
        include_bytes!("../../assets/ui/icons/items/fence_gate.png"),
    ),
    (
        "wanderlands:item/fish",
        include_bytes!("../../assets/ui/icons/items/fish.png"),
    ),
    (
        "wanderlands:item/fishing_rod",
        include_bytes!("../../assets/ui/icons/items/fishing_rod.png"),
    ),
    (
        "wanderlands:item/flint",
        include_bytes!("../../assets/ui/icons/items/flint.png"),
    ),
    (
        "wanderlands:item/chest",
        include_bytes!("../../assets/ui/icons/items/chest.png"),
    ),
    (
        "wanderlands:item/furnace",
        include_bytes!("../../assets/ui/icons/items/furnace.png"),
    ),
    (
        "wanderlands:item/glass",
        include_bytes!("../../assets/ui/icons/items/glass.png"),
    ),
    (
        "wanderlands:item/glass_pane",
        include_bytes!("../../assets/ui/icons/items/glass_pane.png"),
    ),
    (
        "wanderlands:item/gold_axe",
        include_bytes!("../../assets/ui/icons/items/gold_axe.png"),
    ),
    (
        "wanderlands:item/gold_hoe",
        include_bytes!("../../assets/ui/icons/items/gold_hoe.png"),
    ),
    (
        "wanderlands:item/gold_ingot",
        include_bytes!("../../assets/ui/icons/items/gold_ingot.png"),
    ),
    (
        "wanderlands:item/gold_ore",
        include_bytes!("../../assets/ui/icons/items/gold_ore.png"),
    ),
    (
        "wanderlands:item/gold_pickaxe",
        include_bytes!("../../assets/ui/icons/items/gold_pickaxe.png"),
    ),
    (
        "wanderlands:item/gold_shovel",
        include_bytes!("../../assets/ui/icons/items/gold_shovel.png"),
    ),
    (
        "wanderlands:item/gold_sword",
        include_bytes!("../../assets/ui/icons/items/gold_sword.png"),
    ),
    (
        "wanderlands:item/grass",
        include_bytes!("../../assets/ui/icons/items/grass.png"),
    ),
    (
        "wanderlands:item/grass_block",
        include_bytes!("../../assets/ui/icons/items/grass_block.png"),
    ),
    (
        "wanderlands:item/gravel",
        include_bytes!("../../assets/ui/icons/items/gravel.png"),
    ),
    (
        "wanderlands:item/high_grass",
        include_bytes!("../../assets/ui/icons/items/high_grass.png"),
    ),
    (
        "wanderlands:item/iron_axe",
        include_bytes!("../../assets/ui/icons/items/iron_axe.png"),
    ),
    (
        "wanderlands:item/iron_bucket",
        include_bytes!("../../assets/ui/icons/items/iron_bucket.png"),
    ),
    (
        "wanderlands:item/iron_hoe",
        include_bytes!("../../assets/ui/icons/items/iron_hoe.png"),
    ),
    (
        "wanderlands:item/iron_ingot",
        include_bytes!("../../assets/ui/icons/items/iron_ingot.png"),
    ),
    (
        "wanderlands:item/iron_lava_bucket",
        include_bytes!("../../assets/ui/icons/items/iron_lava_bucket.png"),
    ),
    (
        "wanderlands:item/iron_ore",
        include_bytes!("../../assets/ui/icons/items/iron_ore.png"),
    ),
    (
        "wanderlands:item/iron_pickaxe",
        include_bytes!("../../assets/ui/icons/items/iron_pickaxe.png"),
    ),
    (
        "wanderlands:item/iron_shovel",
        include_bytes!("../../assets/ui/icons/items/iron_shovel.png"),
    ),
    (
        "wanderlands:item/iron_sword",
        include_bytes!("../../assets/ui/icons/items/iron_sword.png"),
    ),
    (
        "wanderlands:item/iron_water_bucket",
        include_bytes!("../../assets/ui/icons/items/iron_water_bucket.png"),
    ),
    (
        "wanderlands:item/lighter",
        include_bytes!("../../assets/ui/icons/items/lighter.png"),
    ),
    (
        "wanderlands:item/oak_leaves",
        include_bytes!("../../assets/ui/icons/items/oak_leaves.png"),
    ),
    (
        "wanderlands:item/oak_log",
        include_bytes!("../../assets/ui/icons/items/oak_log.png"),
    ),
    (
        "wanderlands:item/oak_planks",
        include_bytes!("../../assets/ui/icons/items/oak_planks.png"),
    ),
    (
        "wanderlands:item/oak_sapling",
        include_bytes!("../../assets/ui/icons/items/oak_sapling.png"),
    ),
    (
        "wanderlands:item/oak_wooden_stairs",
        include_bytes!("../../assets/ui/icons/items/oak_wooden_stairs.png"),
    ),
    (
        "wanderlands:item/obsidian",
        include_bytes!("../../assets/ui/icons/items/obsidian.png"),
    ),
    (
        "wanderlands:item/orange_tulip",
        include_bytes!("../../assets/ui/icons/items/orange_tulip.png"),
    ),
    (
        "wanderlands:item/oxeye_daisy",
        include_bytes!("../../assets/ui/icons/items/oxeye_daisy.png"),
    ),
    (
        "wanderlands:item/pine_leaves",
        include_bytes!("../../assets/ui/icons/items/pine_leaves.png"),
    ),
    (
        "wanderlands:item/pine_log",
        include_bytes!("../../assets/ui/icons/items/pine_log.png"),
    ),
    (
        "wanderlands:item/pine_planks",
        include_bytes!("../../assets/ui/icons/items/pine_planks.png"),
    ),
    (
        "wanderlands:item/pine_sapling",
        include_bytes!("../../assets/ui/icons/items/pine_sapling.png"),
    ),
    (
        "wanderlands:item/pine_wooden_stairs",
        include_bytes!("../../assets/ui/icons/items/pine_wooden_stairs.png"),
    ),
    (
        "wanderlands:item/pink_tulip",
        include_bytes!("../../assets/ui/icons/items/pink_tulip.png"),
    ),
    (
        "wanderlands:item/poppy",
        include_bytes!("../../assets/ui/icons/items/poppy.png"),
    ),
    (
        "wanderlands:item/potato",
        include_bytes!("../../assets/ui/icons/items/potato.png"),
    ),
    (
        "wanderlands:item/raw_beef",
        include_bytes!("../../assets/ui/icons/items/raw_beef.png"),
    ),
    (
        "wanderlands:item/raw_chicken",
        include_bytes!("../../assets/ui/icons/items/raw_chicken.png"),
    ),
    (
        "wanderlands:item/raw_copper",
        include_bytes!("../../assets/ui/icons/items/raw_copper.png"),
    ),
    (
        "wanderlands:item/raw_gold",
        include_bytes!("../../assets/ui/icons/items/raw_gold.png"),
    ),
    (
        "wanderlands:item/raw_iron",
        include_bytes!("../../assets/ui/icons/items/raw_iron.png"),
    ),
    (
        "wanderlands:item/raw_mutton",
        include_bytes!("../../assets/ui/icons/items/raw_mutton.png"),
    ),
    (
        "wanderlands:item/raw_pork",
        include_bytes!("../../assets/ui/icons/items/raw_pork.png"),
    ),
    (
        "wanderlands:item/red_tulip",
        include_bytes!("../../assets/ui/icons/items/red_tulip.png"),
    ),
    (
        "wanderlands:item/sand",
        include_bytes!("../../assets/ui/icons/items/sand.png"),
    ),
    (
        "wanderlands:item/scissors",
        include_bytes!("../../assets/ui/icons/items/scissors.png"),
    ),
    (
        "wanderlands:item/snow",
        include_bytes!("../../assets/ui/icons/items/snow.png"),
    ),
    (
        "wanderlands:item/snow_block",
        include_bytes!("../../assets/ui/icons/items/snow_block.png"),
    ),
    (
        "wanderlands:item/snowball",
        include_bytes!("../../assets/ui/icons/items/snowball.png"),
    ),
    (
        "wanderlands:item/stick",
        include_bytes!("../../assets/ui/icons/items/stick.png"),
    ),
    (
        "wanderlands:item/stone",
        include_bytes!("../../assets/ui/icons/items/stone.png"),
    ),
    (
        "wanderlands:item/stone_axe",
        include_bytes!("../../assets/ui/icons/items/stone_axe.png"),
    ),
    (
        "wanderlands:item/stone_hoe",
        include_bytes!("../../assets/ui/icons/items/stone_hoe.png"),
    ),
    (
        "wanderlands:item/stone_pickaxe",
        include_bytes!("../../assets/ui/icons/items/stone_pickaxe.png"),
    ),
    (
        "wanderlands:item/stone_shovel",
        include_bytes!("../../assets/ui/icons/items/stone_shovel.png"),
    ),
    (
        "wanderlands:item/stone_stairs",
        include_bytes!("../../assets/ui/icons/items/stone_stairs.png"),
    ),
    (
        "wanderlands:item/stone_sword",
        include_bytes!("../../assets/ui/icons/items/stone_sword.png"),
    ),
    (
        "wanderlands:item/string",
        include_bytes!("../../assets/ui/icons/items/string.png"),
    ),
    (
        "wanderlands:item/tilled_dirt",
        include_bytes!("../../assets/ui/icons/items/tilled_dirt.png"),
    ),
    (
        "wanderlands:item/torch",
        include_bytes!("../../assets/ui/icons/items/torch.png"),
    ),
    (
        "wanderlands:item/wheat",
        include_bytes!("../../assets/ui/icons/items/wheat.png"),
    ),
    (
        "wanderlands:item/wheat_seeds",
        include_bytes!("../../assets/ui/icons/items/wheat_seeds.png"),
    ),
    (
        "wanderlands:item/white_tulip",
        include_bytes!("../../assets/ui/icons/items/white_tulip.png"),
    ),
    (
        "wanderlands:item/wood_axe",
        include_bytes!("../../assets/ui/icons/items/wood_axe.png"),
    ),
    (
        "wanderlands:item/wood_bucket",
        include_bytes!("../../assets/ui/icons/items/wood_bucket.png"),
    ),
    (
        "wanderlands:item/wood_hoe",
        include_bytes!("../../assets/ui/icons/items/wood_hoe.png"),
    ),
    (
        "wanderlands:item/wood_pickaxe",
        include_bytes!("../../assets/ui/icons/items/wood_pickaxe.png"),
    ),
    (
        "wanderlands:item/wood_shovel",
        include_bytes!("../../assets/ui/icons/items/wood_shovel.png"),
    ),
    (
        "wanderlands:item/wood_sword",
        include_bytes!("../../assets/ui/icons/items/wood_sword.png"),
    ),
    (
        "wanderlands:item/wood_water_bucket",
        include_bytes!("../../assets/ui/icons/items/wood_water_bucket.png"),
    ),
    (
        "wanderlands:item/wooden_door",
        include_bytes!("../../assets/ui/icons/items/wooden_door.png"),
    ),
    (
        "wanderlands:item/wool",
        include_bytes!("../../assets/ui/icons/items/wool.png"),
    ),
    (
        "wanderlands:item/workbench",
        include_bytes!("../../assets/ui/icons/items/workbench.png"),
    ),
    (
        "wanderlands:ui/air",
        include_bytes!("../../assets/ui/icons/air.png"),
    ),
    (
        "wanderlands:ui/air_burst",
        include_bytes!("../../assets/ui/icons/air_burst.png"),
    ),
    (
        "wanderlands:ui/equipment_body",
        include_bytes!("../../assets/ui/icons/equipment_body.png"),
    ),
    (
        "wanderlands:ui/equipment_feet",
        include_bytes!("../../assets/ui/icons/equipment_feet.png"),
    ),
    (
        "wanderlands:ui/equipment_head",
        include_bytes!("../../assets/ui/icons/equipment_head.png"),
    ),
    (
        "wanderlands:ui/equipment_legs",
        include_bytes!("../../assets/ui/icons/equipment_legs.png"),
    ),
    (
        "wanderlands:ui/health",
        include_bytes!("../../assets/ui/icons/health.png"),
    ),
    (
        "wanderlands:ui/hunger",
        include_bytes!("../../assets/ui/icons/hunger.png"),
    ),
    (
        "wanderlands:ui/pencil",
        include_bytes!("../../assets/ui/icons/pencil.png"),
    ),
    (
        "wanderlands:ui/play",
        include_bytes!("../../assets/ui/icons/play.png"),
    ),
    (
        "wanderlands:ui/trash_can",
        include_bytes!("../../assets/ui/icons/trash_can.png"),
    ),
    (
        "wanderlands:ui/warning_dark",
        include_bytes!("../../assets/ui/icons/warning_dark.png"),
    ),
    (
        "wanderlands:ui/warning_light",
        include_bytes!("../../assets/ui/icons/warning_light.png"),
    ),
    (
        "wanderlands:ui/control_bumper_left",
        include_bytes!("../../assets/ui/icons/controls/bumper_left.png"),
    ),
    (
        "wanderlands:ui/control_bumper_right",
        include_bytes!("../../assets/ui/icons/controls/bumper_right.png"),
    ),
    (
        "wanderlands:ui/control_d_pad_down",
        include_bytes!("../../assets/ui/icons/controls/d_pad_down.png"),
    ),
    (
        "wanderlands:ui/control_d_pad_left",
        include_bytes!("../../assets/ui/icons/controls/d_pad_left.png"),
    ),
    (
        "wanderlands:ui/control_d_pad_right",
        include_bytes!("../../assets/ui/icons/controls/d_pad_right.png"),
    ),
    (
        "wanderlands:ui/control_d_pad_up",
        include_bytes!("../../assets/ui/icons/controls/d_pad_up.png"),
    ),
    (
        "wanderlands:ui/control_face_bottom",
        include_bytes!("../../assets/ui/icons/controls/face_bottom.png"),
    ),
    (
        "wanderlands:ui/control_face_left",
        include_bytes!("../../assets/ui/icons/controls/face_left.png"),
    ),
    (
        "wanderlands:ui/control_face_right",
        include_bytes!("../../assets/ui/icons/controls/face_right.png"),
    ),
    (
        "wanderlands:ui/control_face_top",
        include_bytes!("../../assets/ui/icons/controls/face_top.png"),
    ),
    (
        "wanderlands:ui/control_key",
        include_bytes!("../../assets/ui/icons/controls/key.png"),
    ),
    (
        "wanderlands:ui/control_lock",
        include_bytes!("../../assets/ui/icons/controls/lock.png"),
    ),
    (
        "wanderlands:ui/control_menu",
        include_bytes!("../../assets/ui/icons/controls/menu.png"),
    ),
    (
        "wanderlands:ui/control_mouse",
        include_bytes!("../../assets/ui/icons/controls/mouse.png"),
    ),
    (
        "wanderlands:ui/control_mouse_left",
        include_bytes!("../../assets/ui/icons/controls/mouse_left.png"),
    ),
    (
        "wanderlands:ui/control_mouse_right",
        include_bytes!("../../assets/ui/icons/controls/mouse_right.png"),
    ),
    (
        "wanderlands:ui/control_mouse_wheel",
        include_bytes!("../../assets/ui/icons/controls/mouse_wheel.png"),
    ),
    (
        "wanderlands:ui/control_stick",
        include_bytes!("../../assets/ui/icons/controls/stick.png"),
    ),
    (
        "wanderlands:ui/control_stick_pressed",
        include_bytes!("../../assets/ui/icons/controls/stick_pressed.png"),
    ),
    (
        "wanderlands:ui/control_trigger_left",
        include_bytes!("../../assets/ui/icons/controls/trigger_left.png"),
    ),
    (
        "wanderlands:ui/control_trigger_right",
        include_bytes!("../../assets/ui/icons/controls/trigger_right.png"),
    ),
    (
        "wanderlands:ui/control_view",
        include_bytes!("../../assets/ui/icons/controls/view.png"),
    ),
];

/// The larger pictures built into the program: the scene behind the main menu,
/// the player's figure, the arrow to a result and the furnace's flame. Like `BUILT_IN`,
/// this table names the files.
pub(super) const BUILT_IN_PICTURES: &[(&str, &[u8])] = &[
    (
        "wanderlands:ui/arrow_right",
        include_bytes!("../../assets/ui/pictures/arrow_right.png"),
    ),
    (
        "wanderlands:ui/figure",
        include_bytes!("../../assets/ui/pictures/figure.png"),
    ),
    (
        "wanderlands:ui/flame",
        include_bytes!("../../assets/ui/pictures/flame.png"),
    ),
    (
        "wanderlands:ui/flame_core",
        include_bytes!("../../assets/ui/pictures/flame_core.png"),
    ),
    (
        "wanderlands:ui/scene_day",
        include_bytes!("../../assets/ui/scenes/day.png"),
    ),
    (
        "wanderlands:ui/scene_night",
        include_bytes!("../../assets/ui/scenes/night.png"),
    ),
];

/// The fonts built into the program, one per script (`TOOLS.md`, Fonts). Like
/// `BUILT_IN`, this table names the files.
pub(super) const BUILT_IN_FONTS: &[(&str, &[u8])] = &[
    (
        "wanderlands:font/latin",
        include_bytes!("../../assets/fonts/inter/InterVariable.ttf"),
    ),
    (
        "wanderlands:font/latin_fixed_width",
        include_bytes!("../../assets/fonts/liberation-mono/LiberationMono-Bold.ttf"),
    ),
];

/// The creature models built into the program, named
/// `wanderlands:model/creature/<creature>` (`TOOLS.md`, 3D). Like `BUILT_IN`, this
/// table names the files.
pub(super) const BUILT_IN_MODELS: &[(&str, &[u8])] = &[
    (
        "wanderlands:model/creature/archer",
        include_bytes!("../../assets/models/creatures/archer.glb"),
    ),
    (
        "wanderlands:model/creature/blackbird",
        include_bytes!("../../assets/models/creatures/blackbird.glb"),
    ),
    (
        "wanderlands:model/creature/blackbird_flying",
        include_bytes!("../../assets/models/creatures/blackbird_flying.glb"),
    ),
    (
        "wanderlands:model/creature/blue_tit",
        include_bytes!("../../assets/models/creatures/blue_tit.glb"),
    ),
    (
        "wanderlands:model/creature/blue_tit_flying",
        include_bytes!("../../assets/models/creatures/blue_tit_flying.glb"),
    ),
    (
        "wanderlands:model/creature/cackler",
        include_bytes!("../../assets/models/creatures/cackler.glb"),
    ),
    (
        "wanderlands:model/creature/chicken",
        include_bytes!("../../assets/models/creatures/chicken.glb"),
    ),
    (
        "wanderlands:model/creature/chicken_young",
        include_bytes!("../../assets/models/creatures/chicken_young.glb"),
    ),
    (
        "wanderlands:model/creature/cow",
        include_bytes!("../../assets/models/creatures/cow.glb"),
    ),
    (
        "wanderlands:model/creature/cow_young",
        include_bytes!("../../assets/models/creatures/cow_young.glb"),
    ),
    (
        "wanderlands:model/creature/fish",
        include_bytes!("../../assets/models/creatures/fish.glb"),
    ),
    (
        "wanderlands:model/creature/fish_young",
        include_bytes!("../../assets/models/creatures/fish_young.glb"),
    ),
    (
        "wanderlands:model/creature/gloomer",
        include_bytes!("../../assets/models/creatures/gloomer.glb"),
    ),
    (
        "wanderlands:model/creature/horse",
        include_bytes!("../../assets/models/creatures/horse.glb"),
    ),
    (
        "wanderlands:model/creature/horse_saddled",
        include_bytes!("../../assets/models/creatures/horse_saddled.glb"),
    ),
    (
        "wanderlands:model/creature/horse_tamed",
        include_bytes!("../../assets/models/creatures/horse_tamed.glb"),
    ),
    (
        "wanderlands:model/creature/horse_young",
        include_bytes!("../../assets/models/creatures/horse_young.glb"),
    ),
    (
        "wanderlands:model/creature/murkling",
        include_bytes!("../../assets/models/creatures/murkling.glb"),
    ),
    (
        "wanderlands:model/creature/owl",
        include_bytes!("../../assets/models/creatures/owl.glb"),
    ),
    (
        "wanderlands:model/creature/owl_flying",
        include_bytes!("../../assets/models/creatures/owl_flying.glb"),
    ),
    (
        "wanderlands:model/creature/pig",
        include_bytes!("../../assets/models/creatures/pig.glb"),
    ),
    (
        "wanderlands:model/creature/pig_young",
        include_bytes!("../../assets/models/creatures/pig_young.glb"),
    ),
    (
        "wanderlands:model/creature/player",
        include_bytes!("../../assets/models/creatures/player.glb"),
    ),
    (
        "wanderlands:model/creature/robin",
        include_bytes!("../../assets/models/creatures/robin.glb"),
    ),
    (
        "wanderlands:model/creature/robin_flying",
        include_bytes!("../../assets/models/creatures/robin_flying.glb"),
    ),
    (
        "wanderlands:model/creature/sheep",
        include_bytes!("../../assets/models/creatures/sheep.glb"),
    ),
    (
        "wanderlands:model/creature/sheep_shorn",
        include_bytes!("../../assets/models/creatures/sheep_shorn.glb"),
    ),
    (
        "wanderlands:model/creature/sheep_young",
        include_bytes!("../../assets/models/creatures/sheep_young.glb"),
    ),
    (
        "wanderlands:model/creature/sparrow",
        include_bytes!("../../assets/models/creatures/sparrow.glb"),
    ),
    (
        "wanderlands:model/creature/sparrow_flying",
        include_bytes!("../../assets/models/creatures/sparrow_flying.glb"),
    ),
    (
        "wanderlands:model/creature/wolf",
        include_bytes!("../../assets/models/creatures/wolf.glb"),
    ),
    (
        "wanderlands:model/creature/wolf_tamed",
        include_bytes!("../../assets/models/creatures/wolf_tamed.glb"),
    ),
];

/// The Ark Pixel Font, which stays in the repository but is not in the game
/// (`TOOLS.md`, Fonts). The tests of damaged fonts use it: they need a font
/// with CFF outlines and combining marks.
#[cfg(test)]
pub(super) const PIXEL_FONT: &[u8] =
    include_bytes!("../../assets/fonts/ark-pixel-12px/ark-pixel-12px-proportional-latin.otf");

/// Names each music file in `assets/music/` as `wanderlands:music/<track>`.
macro_rules! music {
    ($($track:literal,)*) => {
        &[$((
            concat!("wanderlands:music/", $track),
            include_bytes!(concat!("../../assets/music/", $track, ".ogg")),
        ),)*]
    };
}

/// The game's music (`game-mechanics/SOUND.md`, Music), as Ogg Vorbis: `menu`
/// is the main menu theme, the others are the tracks for play in the world.
pub(super) const BUILT_IN_MUSIC: &[(&str, &[u8])] = music!(
    "menu",
    "breeze",
    "stillness",
    "meadow",
    "lagoon",
    "hills",
    "tinker",
    "footpath",
    "mist",
    "hearth",
);

/// The sounds built into the program: the block sounds (`game-mechanics/SOUND.md`,
/// Block materials), named `wanderlands:sound/block/<material>_<event>_<variant>`,
/// the sounds of using a block, named `wanderlands:sound/block/<sound>_<variant>`,
/// the item sounds (`game-mechanics/SOUND.md`, Loudness and length), named
/// `wanderlands:sound/item/<name>`, the water sounds, named
/// `wanderlands:sound/water/<name>`, and the creature sounds, named
/// `wanderlands:sound/creature/<kind>_<event>_<variant>`. Like `BUILT_IN`, this table names the files:
/// each block name here is the name of a file in `assets/sounds/blocks/`, each
/// item name that of a file in `assets/sounds/items/`, each water name that of
/// a file in `assets/sounds/water/`, each creature name that of a file in
/// `assets/sounds/creatures/`.
macro_rules! sounds {
    ($($block:literal,)* ; $($item:literal,)* ; $($water:literal,)* ; $($creature:literal,)*) => {
        &[
            $((
                concat!("wanderlands:sound/block/", $block),
                include_bytes!(concat!("../../assets/sounds/blocks/", $block, ".wav")),
            ),)*
            $((
                concat!("wanderlands:sound/item/", $item),
                include_bytes!(concat!("../../assets/sounds/items/", $item, ".wav")),
            ),)*
            $((
                concat!("wanderlands:sound/water/", $water),
                include_bytes!(concat!("../../assets/sounds/water/", $water, ".wav")),
            ),)*
            $((
                concat!("wanderlands:sound/creature/", $creature),
                include_bytes!(concat!("../../assets/sounds/creatures/", $creature, ".wav")),
            ),)*
        ]
    };
}

/// The sounds built into the program.
pub(super) const BUILT_IN_SOUNDS: &[(&str, &[u8])] = sounds!(
    "chest_close_1",
    "chest_close_2",
    "chest_open_1",
    "chest_open_2",
    "cloth_break_1",
    "cloth_break_2",
    "cloth_break_3",
    "cloth_dig_1",
    "cloth_dig_2",
    "cloth_dig_3",
    "cloth_dig_4",
    "cloth_land_1",
    "cloth_land_2",
    "cloth_place_1",
    "cloth_place_2",
    "cloth_place_3",
    "cloth_step_1",
    "cloth_step_2",
    "cloth_step_3",
    "cloth_step_4",
    "earth_break_1",
    "earth_break_2",
    "earth_break_3",
    "earth_dig_1",
    "earth_dig_2",
    "earth_dig_3",
    "earth_dig_4",
    "earth_land_1",
    "earth_land_2",
    "earth_place_1",
    "earth_place_2",
    "earth_place_3",
    "earth_step_1",
    "earth_step_2",
    "earth_step_3",
    "earth_step_4",
    "glass_break_1",
    "glass_break_2",
    "glass_break_3",
    "glass_dig_1",
    "glass_dig_2",
    "glass_dig_3",
    "glass_dig_4",
    "glass_land_1",
    "glass_land_2",
    "glass_place_1",
    "glass_place_2",
    "glass_place_3",
    "glass_step_1",
    "glass_step_2",
    "glass_step_3",
    "glass_step_4",
    "grass_break_1",
    "grass_break_2",
    "grass_break_3",
    "grass_dig_1",
    "grass_dig_2",
    "grass_dig_3",
    "grass_dig_4",
    "grass_land_1",
    "grass_land_2",
    "grass_place_1",
    "grass_place_2",
    "grass_place_3",
    "grass_step_1",
    "grass_step_2",
    "grass_step_3",
    "grass_step_4",
    "gravel_break_1",
    "gravel_break_2",
    "gravel_break_3",
    "gravel_dig_1",
    "gravel_dig_2",
    "gravel_dig_3",
    "gravel_dig_4",
    "gravel_land_1",
    "gravel_land_2",
    "gravel_place_1",
    "gravel_place_2",
    "gravel_place_3",
    "gravel_step_1",
    "gravel_step_2",
    "gravel_step_3",
    "gravel_step_4",
    "log_break_1",
    "log_break_2",
    "log_break_3",
    "log_dig_1",
    "log_dig_2",
    "log_dig_3",
    "log_dig_4",
    "log_land_1",
    "log_land_2",
    "log_place_1",
    "log_place_2",
    "log_place_3",
    "log_step_1",
    "log_step_2",
    "log_step_3",
    "log_step_4",
    "planks_break_1",
    "planks_break_2",
    "planks_break_3",
    "planks_dig_1",
    "planks_dig_2",
    "planks_dig_3",
    "planks_dig_4",
    "planks_land_1",
    "planks_land_2",
    "planks_place_1",
    "planks_place_2",
    "planks_place_3",
    "planks_step_1",
    "planks_step_2",
    "planks_step_3",
    "planks_step_4",
    "plant_break_1",
    "plant_break_2",
    "plant_break_3",
    "plant_dig_1",
    "plant_dig_2",
    "plant_dig_3",
    "plant_dig_4",
    "plant_land_1",
    "plant_land_2",
    "plant_place_1",
    "plant_place_2",
    "plant_place_3",
    "plant_step_1",
    "plant_step_2",
    "plant_step_3",
    "plant_step_4",
    "sand_break_1",
    "sand_break_2",
    "sand_break_3",
    "sand_dig_1",
    "sand_dig_2",
    "sand_dig_3",
    "sand_dig_4",
    "sand_land_1",
    "sand_land_2",
    "sand_place_1",
    "sand_place_2",
    "sand_place_3",
    "sand_step_1",
    "sand_step_2",
    "sand_step_3",
    "sand_step_4",
    "snow_break_1",
    "snow_break_2",
    "snow_break_3",
    "snow_dig_1",
    "snow_dig_2",
    "snow_dig_3",
    "snow_dig_4",
    "snow_land_1",
    "snow_land_2",
    "snow_place_1",
    "snow_place_2",
    "snow_place_3",
    "snow_step_1",
    "snow_step_2",
    "snow_step_3",
    "snow_step_4",
    "stone_break_1",
    "stone_break_2",
    "stone_break_3",
    "stone_dig_1",
    "stone_dig_2",
    "stone_dig_3",
    "stone_dig_4",
    "stone_land_1",
    "stone_land_2",
    "stone_place_1",
    "stone_place_2",
    "stone_place_3",
    "stone_step_1",
    "stone_step_2",
    "stone_step_3",
    "stone_step_4",
    "wooden_door_close_1",
    "wooden_door_close_2",
    "wooden_door_open_1",
    "wooden_door_open_2",
    ;
    "eating_bite_1",
    "eating_bite_2",
    "eating_bite_3",
    "pickup_1",
    "pickup_2",
    "pickup_3",
    "tool_break_1",
    ;
    "eyes_out_1",
    "eyes_under_1",
    ;
    "archer_call_1",
    "archer_call_2",
    "archer_call_3",
    "archer_death_1",
    "archer_hurt_1",
    "archer_hurt_2",
    "archer_shoot_1",
    "archer_shoot_2",
    "blackbird_call_1",
    "blackbird_call_2",
    "blackbird_call_3",
    "blackbird_death_1",
    "blackbird_hurt_1",
    "blackbird_hurt_2",
    "blue_tit_call_1",
    "blue_tit_call_2",
    "blue_tit_call_3",
    "blue_tit_death_1",
    "blue_tit_hurt_1",
    "blue_tit_hurt_2",
    "cackler_call_1",
    "cackler_call_2",
    "cackler_call_3",
    "cackler_death_1",
    "cackler_hurt_1",
    "cackler_hurt_2",
    "cackler_laugh_1",
    "cackler_laugh_2",
    "chicken_call_1",
    "chicken_call_2",
    "chicken_call_3",
    "chicken_death_1",
    "chicken_hurt_1",
    "chicken_hurt_2",
    "cow_call_1",
    "cow_call_2",
    "cow_call_3",
    "cow_death_1",
    "cow_hurt_1",
    "cow_hurt_2",
    "fish_call_1",
    "fish_call_2",
    "fish_call_3",
    "fish_death_1",
    "fish_hurt_1",
    "fish_hurt_2",
    "gloomer_call_1",
    "gloomer_call_2",
    "gloomer_call_3",
    "gloomer_death_1",
    "gloomer_hurt_1",
    "gloomer_hurt_2",
    "gloomer_strike_1",
    "gloomer_strike_2",
    "horse_call_1",
    "horse_call_2",
    "horse_call_3",
    "horse_death_1",
    "horse_hurt_1",
    "horse_hurt_2",
    "murkling_call_1",
    "murkling_call_2",
    "murkling_call_3",
    "murkling_chitter_1",
    "murkling_chitter_2",
    "murkling_chitter_3",
    "murkling_death_1",
    "murkling_hurt_1",
    "murkling_hurt_2",
    "murkling_strike_1",
    "murkling_strike_2",
    "owl_call_1",
    "owl_call_2",
    "owl_call_3",
    "owl_death_1",
    "owl_hurt_1",
    "owl_hurt_2",
    "pig_call_1",
    "pig_call_2",
    "pig_call_3",
    "pig_death_1",
    "pig_hurt_1",
    "pig_hurt_2",
    "robin_call_1",
    "robin_call_2",
    "robin_call_3",
    "robin_death_1",
    "robin_hurt_1",
    "robin_hurt_2",
    "sheep_call_1",
    "sheep_call_2",
    "sheep_call_3",
    "sheep_death_1",
    "sheep_hurt_1",
    "sheep_hurt_2",
    "sparrow_call_1",
    "sparrow_call_2",
    "sparrow_call_3",
    "sparrow_death_1",
    "sparrow_hurt_1",
    "sparrow_hurt_2",
    "wolf_call_1",
    "wolf_call_2",
    "wolf_call_3",
    "wolf_death_1",
    "wolf_hurt_1",
    "wolf_hurt_2",
    "wolf_strike_1",
    "wolf_strike_2",
);

/// The scripts of world generation, each as (name, source).
#[derive(Debug, Clone, Copy)]
pub struct WorldScripts {
    /// The shape of the land, its biomes and its surface.
    pub land: (&'static str, &'static str),
    /// The rivers, lakes and oases.
    pub waters: (&'static str, &'static str),
    pub caves: (&'static str, &'static str),
    /// The grass and flowers.
    pub plants: (&'static str, &'static str),
    pub trees: (&'static str, &'static str),
}

/// The base game's content scripts (`data/scripts/core/`): the items, the block table, the creatures, the
/// furnace recipes and the crafting recipes, in the order they are run. They are gameplay data, not assets, but they
/// are built into the program the same way, and this is the one file that names them.
const BUILT_IN_SCRIPTS: &[(&str, &str)] = &[
    (
        "wanderlands:core/items",
        include_str!("../../data/scripts/core/items.lua"),
    ),
    (
        "wanderlands:core/blocks",
        include_str!("../../data/scripts/core/blocks.lua"),
    ),
    (
        "wanderlands:core/creatures",
        include_str!("../../data/scripts/core/creatures.lua"),
    ),
    (
        "wanderlands:core/ores",
        include_str!("../../data/scripts/core/ores.lua"),
    ),
    (
        "wanderlands:core/furnace",
        include_str!("../../data/scripts/core/furnace.lua"),
    ),
    (
        "wanderlands:core/recipes",
        include_str!("../../data/scripts/core/recipes.lua"),
    ),
];

/// The built-in assets, the source the lookup always asks last.
pub struct BuiltIn;

impl BuiltIn {
    /// Who the source is, for problem reports.
    pub const LABEL: &'static str = "built-in";

    /// The script of the murkling's leap, as (name, source).
    pub const MURKLING_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/murkling",
        include_str!("../../data/scripts/core/murkling.lua"),
    );

    /// The script of which creatures appear where and when, as (name, source).
    pub const APPEARING_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/appearing",
        include_str!("../../data/scripts/core/appearing.lua"),
    );

    /// The script of how birds live, as (name, source).
    pub const BIRDS_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/birds",
        include_str!("../../data/scripts/core/birds.lua"),
    );

    /// The script of how creatures vanish, as (name, source).
    pub const VANISHING_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/vanishing",
        include_str!("../../data/scripts/core/vanishing.lua"),
    );

    /// The script of when creatures call, as (name, source).
    pub const CALLING_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/calling",
        include_str!("../../data/scripts/core/calling.lua"),
    );

    /// The script of how damage hurts, as (name, source).
    pub const HITS_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/hits",
        include_str!("../../data/scripts/core/hits.lua"),
    );

    /// The script of how creatures strike up close, as (name, source).
    pub const STRIKING_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/striking",
        include_str!("../../data/scripts/core/striking.lua"),
    );

    /// The script of how creatures shoot, as (name, source).
    pub const SHOOTING_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/shooting",
        include_str!("../../data/scripts/core/shooting.lua"),
    );

    /// The script of how creatures laugh and blow themselves up, as (name, source).
    pub const BLAST_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/blast",
        include_str!("../../data/scripts/core/blast.lua"),
    );

    /// The script of sleeping in beds, as (name, source).
    pub const SLEEPING_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/sleeping",
        include_str!("../../data/scripts/core/sleeping.lua"),
    );

    /// The script of air and drowning, as (name, source).
    pub const AIR_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/air",
        include_str!("../../data/scripts/core/air.lua"),
    );

    /// The script of how creatures heal and what they leave, as (name, source).
    pub const CREATURE_LIFE_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/creature_life",
        include_str!("../../data/scripts/core/creature_life.lua"),
    );

    /// The scripts of what creatures do, as (name, source), the most important one first.
    pub const CREATURE_SCRIPTS: &'static [(&'static str, &'static str)] = &[
        (
            "wanderlands:core/fighting_back",
            include_str!("../../data/scripts/core/fighting_back.lua"),
        ),
        (
            "wanderlands:core/hunting",
            include_str!("../../data/scripts/core/hunting.lua"),
        ),
        (
            "wanderlands:core/wolves",
            include_str!("../../data/scripts/core/wolves.lua"),
        ),
        (
            "wanderlands:core/fleeing",
            include_str!("../../data/scripts/core/fleeing.lua"),
        ),
        (
            "wanderlands:core/wandering",
            include_str!("../../data/scripts/core/wandering.lua"),
        ),
    ];

    /// The script of how a fire grows older and goes out, as (name, source).
    pub const FIRE_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/fire",
        include_str!("../../data/scripts/core/fire.lua"),
    );

    /// The script of how fire, lava and burning hurt, as (name, source).
    pub const BURNING_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/burning",
        include_str!("../../data/scripts/core/burning.lua"),
    );

    /// The script of how hunger falls and what it does, as (name, source).
    pub const HUNGER_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/hunger",
        include_str!("../../data/scripts/core/hunger.lua"),
    );

    /// The script of poisoning by raw food, as (name, source).
    pub const POISONING_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/poisoning",
        include_str!("../../data/scripts/core/poisoning.lua"),
    );

    /// The script of how falls and landed blocks hurt, as (name, source).
    pub const FALLS_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/falls",
        include_str!("../../data/scripts/core/falls.lua"),
    );

    /// The script of returning after death, as (name, source).
    pub const RETURNING_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/returning",
        include_str!("../../data/scripts/core/returning.lua"),
    );

    /// The script of the day and the light of the open sky, as (name, source).
    pub const DAYLIGHT_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/daylight",
        include_str!("../../data/scripts/core/daylight.lua"),
    );

    /// The script of how items are carried, picked up and lie, as (name, source).
    pub const CARRYING_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/carrying",
        include_str!("../../data/scripts/core/carrying.lua"),
    );

    /// The script of how long blocks take to break, as (name, source).
    pub const BREAKING_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/breaking",
        include_str!("../../data/scripts/core/breaking.lua"),
    );

    /// The script of using things and of treading on fields, as (name, source).
    pub const USING_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/using",
        include_str!("../../data/scripts/core/using.lua"),
    );

    /// The script of how crops grow, as (name, source).
    pub const CROPS_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/crops",
        include_str!("../../data/scripts/core/crops.lua"),
    );

    /// The script of how tilled dirt turns wet and dry, as (name, source).
    pub const TILLED_DIRT_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/tilled_dirt",
        include_str!("../../data/scripts/core/tilled_dirt.lua"),
    );

    /// The script of how leaves decay, as (name, source).
    pub const LEAF_DECAY_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/leaf_decay",
        include_str!("../../data/scripts/core/leaf_decay.lua"),
    );

    /// The script of what falling blocks do to the blocks in their way, as (name, source).
    pub const FALLING_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/falling",
        include_str!("../../data/scripts/core/falling.lua"),
    );

    /// The script of how water and lava spread and meet, as (name, source).
    pub const FLUIDS_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/fluids",
        include_str!("../../data/scripts/core/fluids.lua"),
    );

    /// The scripts of the numbers and tables of world generation.
    pub const WORLD_SCRIPTS: WorldScripts = WorldScripts {
        land: (
            "wanderlands:core/land",
            include_str!("../../data/scripts/core/land.lua"),
        ),
        waters: (
            "wanderlands:core/waters",
            include_str!("../../data/scripts/core/waters.lua"),
        ),
        caves: (
            "wanderlands:core/caves",
            include_str!("../../data/scripts/core/caves.lua"),
        ),
        plants: (
            "wanderlands:core/plants",
            include_str!("../../data/scripts/core/plants.lua"),
        ),
        trees: (
            "wanderlands:core/trees",
            include_str!("../../data/scripts/core/trees.lua"),
        ),
    };

    /// The script of how the furnace works, as (name, source).
    pub const SMELTING_SCRIPT: (&'static str, &'static str) = (
        "wanderlands:core/smelting",
        include_str!("../../data/scripts/core/smelting.lua"),
    );

    /// The base game's content scripts, as (name, source), in the order they are run.
    pub fn scripts() -> &'static [(&'static str, &'static str)] {
        BUILT_IN_SCRIPTS
    }

    /// The logical name of the main menu theme.
    pub const MENU_THEME: &'static str = "wanderlands:music/menu";

    /// The logical names of the tracks for play in the world.
    pub fn world_music() -> impl Iterator<Item = &'static str> {
        (BUILT_IN_MUSIC.iter())
            .map(|(name, _)| *name)
            .filter(|name| *name != Self::MENU_THEME)
    }

    /// The stored bytes of the built-in asset with this logical name, if any.
    pub fn find(name: &str) -> Option<&'static [u8]> {
        BUILT_IN
            .iter()
            .chain(BUILT_IN_ICONS)
            .chain(BUILT_IN_PICTURES)
            .chain(BUILT_IN_FONTS)
            .chain(BUILT_IN_MODELS)
            .chain(BUILT_IN_SOUNDS)
            .chain(BUILT_IN_MUSIC)
            .find(|(entry, _)| *entry == name)
            .map(|(_, bytes)| *bytes)
    }
}

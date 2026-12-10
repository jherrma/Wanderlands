//! The breaking times and burn times that block kinds name: each value is
//! stated once here, and every kind that needs it uses it from here. Ticks
//! are the seconds of `game-mechanics/BREAKING-TIMES.md` and
//! `game-mechanics/FURNACE.md` divided by 0.05. The column order of the
//! per-material lists is that of the Breaking times table
//! (`Material::column`).

/// Breaking time of wood by hand, in ticks: 3 s
/// (`game-mechanics/BREAKING-TIMES.md`, row "Log, planks, wooden stairs";
/// hardness 2). The same for the fence and the fence gate (rows "Fence" and
/// "Fence gate", also hardness 2).
pub const WOOD_HAND_TICKS: u32 = 60;

/// Breaking time of wood with an axe, in ticks, per material: wood 1.5,
/// stone 0.75, copper 0.6, iron 0.5, gold 0.25, diamond 0.4 s. For logs,
/// planks, wooden stairs, the fence and the fence gate.
pub const WOOD_AXE_TICKS: [u32; 6] = [30, 15, 12, 10, 5, 8];

/// Breaking time of stone by hand, or with a tool that is not a pickaxe, in
/// ticks: 7.5 s, with no drop (`game-mechanics/BREAKING-TIMES.md`, rows
/// "Stone" and "Stone stairs"; hardness 1.5).
pub const STONE_HAND_TICKS: u32 = 150;

/// Breaking time of stone and stone stairs with a pickaxe, in ticks, per
/// material: wood 1.15, stone 0.6, copper 0.45, iron 0.4, gold 0.2,
/// diamond 0.3 s.
pub const STONE_PICKAXE_TICKS: [u32; 6] = [23, 12, 9, 8, 4, 6];

/// Breaking time of the furnace by hand, or with a tool that is not a
/// pickaxe, in ticks: 5.25 s (`game-mechanics/BREAKING-TIMES.md`, row
/// "Furnace").
pub const FURNACE_HAND_TICKS: u32 = 105;

/// Breaking time of the furnace with a pickaxe, in ticks, per material:
/// wood 2.65, stone 1.35, copper 1.05, iron 0.9, gold 0.45, diamond 0.7 s.
pub const FURNACE_PICKAXE_TICKS: [u32; 6] = [53, 27, 21, 18, 9, 14];

/// Breaking time of leaves, in ticks, by hand and with every tool: 0.3 s
/// (`game-mechanics/BREAKING-TIMES.md`, row "Leaves"; hardness 0.2). No tool
/// class is faster on leaves (`game-mechanics/BLOCKS.md`, Blocks: drops and tools).
pub const LEAVES_BREAK_TICKS: u32 = 6;

/// Breaking time of a bed, in ticks, by hand and with every tool: 0.3 s
/// (`game-mechanics/BREAKING-TIMES.md`, row "Bed"; hardness 0.2). No tool
/// class is faster on a bed. Its own row of the table, so its own value,
/// though it equals that of leaves today.
pub const BED_BREAK_TICKS: u32 = 6;

/// How long one wooden stairs item, fence, fence gate or workbench burns in
/// the furnace, in ticks: 15 s (`game-mechanics/FURNACE.md`, Fuel).
pub const WOODEN_BLOCK_BURN_TICKS: u32 = 300;

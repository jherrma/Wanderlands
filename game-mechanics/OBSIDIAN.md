# Obsidian

How obsidian forms, its hardness, blast resistance, light and mining. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Obsidian

`specification/BLOCKS.md` (Obsidian), `specification/FLUIDS.md` (Lava). The numbers are not powers of two, because they follow the reference game one to one.

- Hardness: 50, the reference game's Java edition ([Breaking times](BREAKING-TIMES.md)). Status: reference.
- Blast resistance: 1200. The one explosion of the MVP, the cackler's blast, leaves obsidian whole (`specification/MOBS.md`). Status: reference.
- Obsidian gives no light: light level 0 ([Light](LIGHT.md)). It is opaque: light does not pass through it. Status: reference.
- Only the diamond pickaxe gives its drop, one obsidian, in 9.4 seconds; the hand and the wood, stone, iron and gold pickaxes break it with no drop. The copper pickaxe breaks it in 50 seconds with no drop ([Breaking times](BREAKING-TIMES.md)). Status: reference; copper: operator.
- It is not flammable, so it has no spread value and no burn value ([Fire](FIRE.md)). Lava and fire never change it. Status: reference.

## Obsidian: forming

- Obsidian forms where water, still or flowing, touches a still lava block on its top or one of its sides, or flows into it: the lava turns into obsidian. Flowing lava that meets water makes cobblestone or stone instead, never obsidian. The full table is in [Lava](FLUIDS.md) (Lava and water meeting). Status: operator.
- The reference game also places obsidian in some of its buildings when it makes the world. None of those buildings is in the MVP. Status: reference, for the reference game.
- World generation places no obsidian (`specification/WORLD.md`). Status: operator.

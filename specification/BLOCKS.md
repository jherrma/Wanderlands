# Blocks

This file states what blocks are, which properties a block can have and which block kinds the MVP has. It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `GAME-SPEC.md`, which the operator writes.

## What a block is

- The world is made of blocks of the same size, set in a grid (`WORLD.md`).
- Every place in the world holds one block. Empty space is air.
- Every block kind has a name of our own or a plain word (`ORIGINALITY.md`).

## Properties a block can have

Each block kind states which of these properties it has.

- **Breakable:** the player can break it. Breaking takes time, which depends on the block and the tool (`ITEMS.md`); whether creative mode changes this is an open question in `GAME-MODES.md`. Some blocks, such as the bottom of the world, cannot be broken.
- **Drops:** what a broken block leaves behind. Some blocks drop nothing unless the right tool is used.
- **Placeable:** the player can place it from the inventory. A block is placed against a side of another block, never inside the player.
- **Solid or passable:** the player stands on solid blocks and cannot walk through them. Passable blocks, such as tall grass, can be walked through.
- **Transparent:** light and sight pass through it, fully or in part.
- **Replaceable:** placing a block in its place removes it, as with tall grass.
- **Usable:** using it opens a screen, as the workbench does (`RECIPES.md`).

## The MVP block kinds

These are goals; the full list and every number are data in `GAME-SPEC.md`.

### Ground

- **Dirt.** Solid and breakable. Drops itself.
- **Grass block.** Dirt with grass on top. It makes up the surface of green land. Breaking it gives dirt.
- **Grass.** A passable plant that grows on a grass block. The player can walk through it and break it by hand.
- **Stone.** The main block under the ground. It needs a pickaxe to give anything useful. Mined with a pickaxe, it gives rubble.
- **Rubble.** Broken stone. Solid, breakable with a pickaxe, placeable. It is the block the player builds with and crafts stone tools from. It does not occur in the world by itself.
- **Sand.** Found on beaches and in deserts. It falls when nothing holds it up (`FALLING-BLOCKS.md`).
- **Gravel.** Found in pockets under the ground and on sea floors. It falls when nothing holds it up (`FALLING-BLOCKS.md`).
- **Bedrock.** The bottom layer of the world. It cannot be broken, and it cannot be placed (`WORLD.md`).

### Ores

Ores are hidden in stone and are found by digging and in caves (`WORLD.md`). Each needs a pickaxe of a suitable material (`ITEMS.md`).

- **Coal ore.** Drops coal. A wood pickaxe or better breaks it.
- **Copper ore.** Drops raw copper. A stone pickaxe or better breaks it.
- **Iron ore.** Drops raw iron. A stone pickaxe or better breaks it.
- **Gold ore.** Drops raw gold. An iron pickaxe or better breaks it.
- **Diamond ore.** Drops diamond, a rare gem. An iron pickaxe or better breaks it.

Broken with too weak a tool, or by hand, an ore block breaks slowly and gives nothing.

### Trees

- **Oak-style tree.** A tree is a trunk of wood blocks with a crown of leaf blocks. Trees grow on grass and dirt.
- **Wood log.** The trunk block. Breaking it drops the log itself, from which planks are crafted (`RECIPES.md`).
- **Leaves.** Passable to light in part. Breaking leaves may give saplings, sticks or an apple, one of the MVP foods (`FOOD-AND-HUNGER.md`).
- **Sapling.** A small passable plant. Placed on grass block or dirt, it grows into a tree after a while.

### Water

- **Water.** Fills seas and lakes up to sea level. The player swims in it. It is a fluid: it flows into openings next to it and spreads (`FLUIDS.md`). It is passable, transparent in part and replaceable, and cannot be broken. The player cannot pick water up or place it in the MVP.

### Crafted blocks

- **Planks.** Crafted from wood logs. Placeable and used for building and crafting.
- **Workbench.** Crafted from planks. Usable: using it opens the larger crafting grid (`RECIPES.md`). It is the one crafting station of the MVP, and the place where every tool is made.
- **Torch.** A small, passable, placeable block the player sets on the side or top of a solid block. It is a light source: it lights the blocks around it, so caves and the night are not fully dark, and hostile creatures do not appear on the blocks it lights (`MOBS.md`). It is breakable at once by hand and drops itself. Crafted from coal and a stick (`RECIPES.md`).

### Light

- Light is a property of a block. A block that gives light lights the blocks around it, the more strongly the nearer they are. The MVP has one such block, the torch. How far its light reaches is data in `GAME-SPEC.md`.
- A torch in the player's hand lights the blocks around the player in the same way (`PLAYER.md`).

## Rules for every block

- Breaking and placing a block changes the world for the player at once, and the change is saved (`WORLD.md`).
- Breaking or placing a block can set water flowing or sand and gravel falling next to it (`FLUIDS.md`, `FALLING-BLOCKS.md`).
- A block never changes by itself in the MVP, except a sapling that grows, water that flows (`FLUIDS.md`) and sand and gravel that fall (`FALLING-BLOCKS.md`).

## Not in the MVP

The blocks of cooking, crops, soil, storage, travel, decoration and puzzles are in `proposals/FOOD-AND-MEOWLANDS-FEATURES.md`.

## Open questions

- Does the MVP need a smelting station (furnace) so that ore can be made into metal? Without it, ore items cannot become tools.
- Does the MVP need a lit-up block other than the torch, such as a lantern? (Torches are in the MVP; this asks about further light sources.)
- Is rubble the plain name we want for broken stone? It avoids the reference game's name; the operator may choose another.
- Does a torch go out in water, or can it not be placed in water?
- Do leaves decay when their tree is removed?
- Does the MVP have flowers and other small plants?

## Sources

- Operator brief, 2026-12-09, and the MVP decision of the operator (basic resources).
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

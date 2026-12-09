# Blocks

This file states what blocks are, which properties a block can have and which block kinds the MVP has. It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `GAME-SPEC.md`, which the operator writes.

## What a block is

- The world is made of blocks of the same size, set in a grid (`WORLD.md`).
- Every place in the world holds one block. Empty space is air.
- Every block kind has a name of our own or a plain word (`ORIGINALITY.md`).

## Properties a block can have

Each block kind states which of these properties it has.

- **Breakable:** the player can break it. Breaking takes time, which depends on the block and the tool (`ITEMS.md`). Some blocks, such as the bottom of the world, cannot be broken.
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
- **Stone.** The main block under the ground. It needs a pickaxe to give anything useful.
- **Sand.** Found on beaches and in deserts. It stays where it is.
- **Gravel.** Found in pockets under the ground and on sea floors. It stays where it is.
- **Bedrock.** The bottom layer of the world. It cannot be broken, and it cannot be placed (`WORLD.md`).

### Ores

Ores are hidden in stone and are found by digging and in caves (`WORLD.md`). Each needs a pickaxe of a suitable material (`ITEMS.md`).

- **Coal ore.** Drops coal.
- **Copper ore.** Drops raw copper.
- **Iron ore.** Drops raw iron.
- **Gold ore.** Drops raw gold.
- **Diamond ore.** Drops diamond, a rare gem. It needs the better pickaxes.

### Trees

- **Oak-style tree.** A tree is a trunk of wood blocks with a crown of leaf blocks. Trees grow on grass and dirt.
- **Wood log.** The trunk block. Breaking it gives wood, from which planks are crafted (`RECIPES.md`).
- **Leaves.** Passable to light in part. Breaking leaves may give saplings or sticks.
- **Sapling.** Placed on grass or dirt, it grows into a tree after a while.

### Water

- **Water.** Fills seas and lakes up to sea level. The player and others swim in it. In the MVP it is a still body of water; flowing is in `proposals/FLUIDS-AND-FALLING-BLOCKS.md`.

### Crafted blocks

- **Planks.** Crafted from wood. Placeable and used for building and crafting.
- **Workbench.** Crafted from planks. Usable: using it opens the larger crafting grid (`RECIPES.md`). It is the one crafting station of the MVP.

## Rules for every block

- Breaking and placing a block changes the world for the player at once, and the change is saved (`WORLD.md`).
- A block never changes by itself in the MVP, except a sapling that grows.

## Not in the MVP

Block properties such as falling, flowing and light-giving, and the blocks of cooking, crops, soil, storage, travel, decoration and puzzles, are in `proposals/FLUIDS-AND-FALLING-BLOCKS.md` and `proposals/FOOD-AND-MEOWLANDS-FEATURES.md`.

## Open questions

- Does the MVP need a smelting station (furnace) so that ore can be made into metal? Without it, ore items cannot become tools.
- Does the MVP need torches or other light sources for caves?
- Do leaves decay when their tree is removed?
- Does the MVP have flowers and other small plants?

## Sources

- Operator brief, 2026-12-09, and the MVP decision of the operator (basic resources).
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

# Blocks

This file states what blocks are, which properties a block can have and which block kinds the MVP has. It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `GAME-SPEC.md`, which the operator writes.

## What a block is

- The world is made of blocks of the same size, set in a grid (`WORLD.md`).
- Every place in the world holds one block. Empty space is air.
- Every block kind has a name of our own or a plain word (`ORIGINALITY.md`).

## Properties a block can have

Each block kind states which of these properties it has.

- **Breakable:** the player can break it. Breaking takes time, which depends on the block and the tool (`ITEMS.md`); whether creative mode changes this is an open question in `GAME-MODES.md`. Some blocks, such as the bottom of the world, cannot be broken.
- **Drops:** what a broken block leaves behind. Some blocks drop nothing unless the right tool is used (see Breaking rules below).
- **Placeable:** the player can place it from the inventory. A block is placed against a side of another block, never inside the player.
- **Solid or passable:** the player stands on solid blocks and cannot walk through them. Passable blocks, such as tall grass, can be walked through.
- **Transparent:** light and sight pass through it, fully or in part.
- **Replaceable:** placing a block in its place removes it, as with tall grass.
- **Usable:** using it opens a screen, as the workbench and the furnace do (`RECIPES.md`).
- **Holds items:** it keeps items in its own slots after the player closes its screen and walks away, as the furnace does. The items are saved with the world (`WORLD.md`).

## Breaking rules

These goals say which blocks the hand can break, which blocks need a pickaxe to give their drop, and which pickaxe material each ore needs. How long each tool takes on each block is data in `GAME-SPEC.md` (Breaking times); which tool class is faster on which block kind is in `ITEMS.md`.

- **The hand breaks every breakable block**, slowly or fast according to the block.
- **Soft blocks give their drop by hand.** Dirt, grass block, grass, leaves, sand, gravel, the logs and planks of every tree type, saplings, torches, the workbench and the furnace give their drop when broken by hand. A shovel, an axe or a pickaxe only makes it faster.
- **Stone and ores give their drop only to a pickaxe.** Stone and rubble broken by hand take very long and give nothing, not even rubble. An ore broken by hand takes very long and gives nothing.
- **A pickaxe too weak breaks the block, with no drop.** A pickaxe too weak for the block breaks it in the time that its material has in the Breaking times table of `GAME-SPEC.md`, and gives no drop. A tool of another class than the block's works like the hand.
- **Which pickaxe an ore needs.** A wood pickaxe or any better pickaxe gives the drop of stone, rubble, coal ore, copper ore and iron ore. Gold ore and diamond ore need at least an iron pickaxe; a wood, stone, copper or gold pickaxe breaks them in the time of its own material and gives no drop. The tiers are in `ITEMS.md`.
- **Never broken:** bedrock and water cannot be broken.

## The MVP block kinds

These are goals; the full list and every number are data in `GAME-SPEC.md`.

### Ground

- **Dirt.** Solid and breakable. Drops itself.
- **Grass block.** Dirt with grass on top. It makes up the surface of green land. Breaking it gives dirt.
- **Grass.** A passable plant that grows on a grass block. The player can walk through it and break it by hand.
- **Stone.** The main block under the ground. It needs a pickaxe to give rubble. Broken by hand, it takes very long and gives nothing.
- **Rubble.** Broken stone. Solid, placeable. It needs a pickaxe to give itself; broken by hand it gives nothing. It is the block the player builds with and crafts stone tools from. It does not occur in the world by itself.
- **Sand.** Found on beaches and in deserts. It falls when nothing holds it up (`FALLING-BLOCKS.md`).
- **Gravel.** Found in pockets under the ground and on sea floors. It falls when nothing holds it up (`FALLING-BLOCKS.md`).
- **Bedrock.** The bottom layer of the world. It cannot be broken, and it cannot be placed (`WORLD.md`).

### Ores

Ores are hidden in stone and are found by digging and in caves (`WORLD.md`). Each needs a pickaxe of a suitable material to give its drop (`ITEMS.md`).

- **Coal ore.** Drops coal. A wood pickaxe or better gives the drop.
- **Copper ore.** Drops raw copper. A wood pickaxe or better gives the drop.
- **Iron ore.** Drops raw iron. A wood pickaxe or better gives the drop.
- **Gold ore.** Drops raw gold. An iron pickaxe or better gives the drop.
- **Diamond ore.** Drops diamond, a rare gem. An iron pickaxe or better gives the drop.

Broken by hand, an ore block takes very long and gives no drop. Broken with a pickaxe too weak for it, it breaks in the time of that pickaxe's material and gives no drop (see Breaking rules).

### Trees

A tree is a trunk of log blocks with a crown of leaf blocks. Trees grow on grass and dirt. The MVP has four tree types: the oak-style tree, the birch, the beech and the pine. Which biome grows which tree type is in `BIOMES.md`.

- **Tree type rule.** Every tree type has its own four blocks: a log, planks, leaves and a sapling. Each looks like its tree, so the player can tell the woods apart in the world and in the inventory. Blocks of different tree types behave the same way, except where this file says otherwise; the differences in numbers, if any, are data in `GAME-SPEC.md`.
- **Oak-style tree.** Its blocks are the wood log, planks, leaves and the sapling below.
- **Wood log.** The trunk block. Breaking it drops the log itself, from which planks are crafted (`RECIPES.md`).
- **Leaves.** Passable to light in part. Breaking leaves may give saplings or sticks. Leaves decay with some randomness, so that they do not all vanish at the same moment. They decay only when they are not connected to any log through other leaves; leaves that are connected stay. When leaves decay, they are removed like broken leaves. The chance and the connection distance are open numbers in `GAME-SPEC.md`.
- **Sapling.** A small passable plant. Placed on grass block or dirt, it grows into a tree after a while. The growth time has some randomness, so that saplings planted together do not all grow at the same moment. The growth time is an open number in `GAME-SPEC.md`.
- **Birch.** A slim tree with a pale trunk and a light crown. Its blocks are the birch log, birch planks, birch leaves and the birch sapling.
- **Beech.** A broad tree with a smooth grey trunk and a dense, wide crown. Its blocks are the beech log, beech planks, beech leaves and the beech sapling.
- **Pine.** A tall, narrow tree with a dark trunk and a pointed crown of needles. Its blocks are the pine log, pine planks, pine needles (its leaves) and the pine sapling.
- **Logs of every tree type** behave like the wood log: breaking one drops the log itself, and planks of the same tree type are crafted from it (`RECIPES.md`). A log of any tree type burns to charcoal in the furnace (`RECIPES.md`).
- **Leaves of every tree type** behave like the oak-style leaves: breaking them may give a sapling of the same tree type or sticks, and they decay in the same way.
- **Saplings of every tree type** behave like the oak-style sapling, with the same randomness in their growth time, and grow into a tree of their own type (`BIOMES.md`).

### Water

- **Water.** Fills seas and lakes up to sea level. The player swims in it. It is a fluid: it flows into openings next to it and spreads (`FLUIDS.md`). It is passable, transparent in part and replaceable, and cannot be broken. The player cannot pick water up or place it in the MVP.

### Crafted blocks

- **Planks.** Crafted from wood logs. Placeable and used for building and crafting. Each tree type has its own planks (see Trees), crafted from its own log; they look different and are used in the same recipes.
- **Workbench.** Crafted from planks. Usable: using it opens the larger crafting grid (`RECIPES.md`). It is the one crafting station of the MVP, and the place where every tool is made.
- **Furnace.** The furnace: the station that uses heat. origin: reference (a smelting station). Crafted from rubble at the workbench (`RECIPES.md`). The player places it like any block, on or against a solid block; it is solid and breakable by hand, and a pickaxe breaks it faster (`ITEMS.md`). Usable: using it opens its screen. It has exactly three slots: one input slot (the thing to be heated: ore or a log), one fuel slot and one output slot (the result: an ingot or charcoal). It burns every burnable item as fuel, not only coal and charcoal (`RECIPES.md`). While it burns, it uses up fuel, turns the input into the output over time and looks lit. Its screen shows a progress indicator for how far the current burn has got. If the player takes the item out of the furnace before the burn is complete, the progress of that burn is discarded. It keeps its items, and keeps burning, after the player closes its screen and walks away (see the open questions). When the furnace is broken, the items in it are dropped. It is not a crafting grid; what it makes is in `RECIPES.md`.
- **Torch.** A small, passable, placeable block the player sets on the side or top of a solid block. It is a light source: it lights the blocks around it, so caves and the night are not fully dark, and hostile creatures do not appear on the blocks it lights (`MOBS.md`). It is breakable at once by hand and drops itself. A torch placed in water is destroyed, and the water drops the torch as an item. Crafted from coal or charcoal and a stick (`RECIPES.md`).

### Light

- Light is a property of a block. A block that gives light lights the blocks around it, the more strongly the nearer they are. The MVP has one such block, the torch; whether a burning furnace also gives light is an open question. How far its light reaches is data in `GAME-SPEC.md`.
- A torch in the player's hand lights the blocks around the player in the same way (`PLAYER.md`).

## Rules for every block

- Breaking and placing a block changes the world for the player at once, and the change is saved (`WORLD.md`).
- Breaking or placing a block can set water flowing or sand and gravel falling next to it (`FLUIDS.md`, `FALLING-BLOCKS.md`).
- A block never changes by itself in the MVP, except a sapling that grows, leaves that decay, a burning furnace whose items change as it works, water that flows (`FLUIDS.md`) and sand and gravel that fall (`FALLING-BLOCKS.md`).

## Not in the MVP

The blocks of cooking, crops, soil, storage, travel, decoration and puzzles are in `proposals/FOOD-AND-MEOWLANDS-FEATURES.md`.

## Open questions

- Does the MVP need a lit-up block other than the torch, such as a lantern? (Torches are in the MVP; this asks about further light sources.)
- Is rubble the plain name we want for broken stone? It avoids the reference game's name; the operator may choose another.
- Stairs: the player can walk up stairs without jumping (`CONTROLS.md`), but stairs are not yet a block of the MVP list. Are they in the MVP, and what do they look like and cost?
- Does the MVP have flowers and other small plants?
- Should the oak-style tree get a plain tree name shown to the player (such as "oak"), so that its wood log, planks, leaves and sapling are named like those of the other tree types?
- Does a furnace keep working while no player is near, or only while its part of the world is loaded?
- Does a burning furnace give light, like a torch?
- Should the furnace, like stone, need a pickaxe to give itself? This file lets the hand give it, and a pickaxe only makes it faster.
- Do the tree types differ in anything other than their look, such as how fast their logs break or how long their wood burns?

## Sources

- Operator brief, 2026-12-09, and the MVP decision of the operator (basic resources).
- Operator decision, 2026-12-09: birch, beech and pine are in the MVP, each with its own log, planks, sapling and leaves.
- Operator decision, 2026-12-09: a furnace is in the MVP; it smelts ore into ingots and burns wood into charcoal; torches are made from coal or charcoal.
- Operator decisions, 2026-12-09 (later): a pickaxe too weak breaks a block in its material's time with no drop; a torch in water is destroyed and dropped by the water; leaves decay with some randomness when not connected to a log; saplings grow with some randomness; the furnace has one input, one fuel and one output slot, shows burn progress, discards progress when an item is taken out early, and drops its items when broken.
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

# Items

This file states what items are for and which items the MVP has. It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `GAME-SPEC.md`, which the operator writes.

## What an item is

- An item is anything a player can carry in their inventory: blocks to place, materials, tools and food.
- Every item has a name of our own or a plain word (`ORIGINALITY.md`), an icon, and a purpose the player can find out.
- Items come from breaking blocks and from crafting (`RECIPES.md`).

## Inventory and stacking

- In survival mode the player has an inventory with a limited number of slots (creative mode is the exception: `GAME-MODES.md`). It is a hotbar of the items the player uses most, and a grid of further slots.
- The player chooses which hotbar slot is in hand.
- Items of the same kind share one slot, up to a limit for that kind of item. The limits are data in `GAME-SPEC.md`.
- Breaking a block makes its drop appear as an item the player can pick up by walking to it.

## Tools

- The right tool breaks a block faster than the hand or the wrong tool.
- Some blocks give their drop only when broken with a suitable tool (`BLOCKS.md`): stone and the ores need a pickaxe, and the better ores need a pickaxe of a better material (see the tool tiers below).
- Tools made of better materials work faster and reach harder blocks.
- Tool speeds are data in `GAME-SPEC.md`.

## The MVP items

These are goals; the full list and every number are data in `GAME-SPEC.md`.

### Materials

- **Wood log, planks and sticks.** Logs come from trees; planks are crafted from logs and sticks from planks.
- **Coal.** From coal ore. A crafting material, used for torches.
- **Raw copper, raw iron and raw gold.** From their ores. Each is made into an ingot of its metal; how is an open question (smelting).
- **Copper ingot, iron ingot and gold ingot.** The metal materials that metal tools are crafted from.
- **Diamond.** A rare gem from diamond ore. Diamond tools are crafted from it directly.
- **Saplings.** From leaves; planted to grow a tree.
- **Block items.** Every placeable block of `BLOCKS.md` is also an item, torches and rubble included.
- **Torch.** The item of the torch block. Placed, it is a light source. Held in hand, it lights the blocks around the player (`PLAYER.md`).

### Food

- **Apple.** Sometimes given by breaking leaves (`BLOCKS.md`). The player eats it to fill the hunger bar (`FOOD-AND-HUNGER.md`). It is the one food of the MVP and is not crafted.

### Basic tools

The MVP has three kinds of tool, each in six materials: wood, stone, copper, iron, gold and diamond. That is eighteen tools. There is no hoe, because the MVP has no crops.

- **Pickaxe.** Breaks stone, rubble and ore faster. Without a pickaxe, stone and ore give nothing.
- **Shovel.** Breaks dirt, grass block, sand and gravel faster.
- **Axe.** Breaks wood logs, planks and the workbench faster.

Using a tool on blocks it is not made for works like the hand.

### Tool tiers

A material sets two things: how fast its tools work, and which ores its pickaxe can break. The tiers are goals; exact speeds are data in `GAME-SPEC.md`.

- **Speed.** From slowest to fastest: wood, stone, copper, iron, diamond. Gold is the fastest of all in speed but reaches least far (see below).
- **Reach.**
  - Hand and wood pickaxe: stone, rubble and coal ore.
  - Stone and copper pickaxe: also copper ore and iron ore.
  - Iron and diamond pickaxe: also gold ore and diamond ore.
  - Gold pickaxe: only what the wood pickaxe reaches.
- So the player progresses in order: wood, then stone for copper and iron, then iron for gold and diamond.
- Shovel and axe of every material break their blocks; a better material only makes them faster.

## Not in the MVP

Tool wear, weapons, armour and the detailed inventory are in `proposals/TOOLS-AND-WEAPONS.md`. Cooking, cooked food, crops, soil, the carry sack, glider, diving gear and other Meowlands-derived items are in `proposals/FOOD-AND-MEOWLANDS-FEATURES.md`.

## Open questions

- Do tools wear out in the MVP, or do they last forever?
- Can ore be made into ingots in the MVP? That needs smelting (`BLOCKS.md`, `RECIPES.md`). Smelting is undecided. The tools and ingots above assume it; without it, the metal tools and the ingots cannot be made, and only wood, stone and diamond tools remain.
- Does a gold pickaxe mine diamond ore? This file says no (gold is fast but soft). The operator confirms.
- Is the copper tier the same as the stone tier in reach, or does copper sit between stone and iron?
- Do diamond tools exist in the MVP, or only down to iron?
- What does the player do with the items when the inventory is full?
- What happens to the player's items on death? (`PLAYER.md`)

## Sources

- Operator brief, 2026-12-09, and the MVP decision of the operator (basic tools to mine the ores).
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

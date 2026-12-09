# Items

This file states what items are for and which items the MVP has. It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `GAME-SPEC.md`, which the operator writes.

## What an item is

- An item is anything a player can carry in their inventory: blocks to place, materials and tools.
- Every item has a name of our own or a plain word (`ORIGINALITY.md`), an icon, and a purpose the player can find out.
- Items come from breaking blocks and from crafting (`RECIPES.md`).

## Inventory and stacking

- The player has an inventory with a limited number of slots. It is a hotbar of the items the player uses most, and a grid of further slots.
- The player chooses which hotbar slot is in hand.
- Items of the same kind share one slot, up to a limit for that kind of item. The limits are data in `GAME-SPEC.md`.
- Breaking a block makes its drop appear as an item the player can pick up by walking to it.

## Tools

- The right tool breaks a block faster than the hand or the wrong tool.
- Some blocks give their drop only when broken with a suitable tool (`BLOCKS.md`): stone and the ores need a pickaxe, and the better ores need a pickaxe of a better material.
- Tools made of better materials work faster and reach harder blocks.
- Tool speeds are data in `GAME-SPEC.md`.

## The MVP items

These are goals; the full list and every number are data in `GAME-SPEC.md`.

### Materials

- **Wood, planks and sticks.** Wood comes from trees; planks are crafted from wood and sticks from planks.
- **Coal.** From coal ore. Fuel, and a crafting material.
- **Raw copper, raw iron and raw gold.** From their ores.
- **Diamond.** A rare gem from diamond ore.
- **Saplings.** From leaves; planted to grow a tree.
- **Block items.** Every placeable block of `BLOCKS.md` is also an item.

### Basic tools

The MVP has the tools needed to gather the resources of `BLOCKS.md`:

- **Pickaxe.** Breaks stone and ore. Made in several materials, from wood and stone up, each able to break harder ores than the one before (the exact reach of each is data in `GAME-SPEC.md`).
- **Shovel.** Breaks dirt, sand and gravel faster.
- **Axe.** Breaks wood faster.

Weapons, armour and further tools are not in the MVP.

## Not in the MVP

Tool wear, weapons, food, armour and the detailed inventory are in `proposals/TOOLS-AND-WEAPONS.md` and `proposals/FOOD-AND-HUNGER.md`. Cooking, crops, soil, the carry sack, glider, diving gear and other Meowlands-derived items are in `proposals/FOOD-AND-MEOWLANDS-FEATURES.md`.

## Open questions

- Do tools wear out in the MVP, or do they last forever?
- Can ore be made into metal tools in the MVP? That needs a smelting station (`BLOCKS.md`, `RECIPES.md`). If not, copper, iron and gold are only collected.
- What do the metal ores give the player in the MVP, if not tools?
- What does the player do with the items when the inventory is full?
- What happens to the player's items on death? (`PLAYER.md`)

## Sources

- Operator brief, 2026-12-09, and the MVP decision of the operator (basic tools to mine the ores).
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

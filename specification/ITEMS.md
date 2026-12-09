# Items

This file states what items are for and which items the MVP has. It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `GAME-SPEC.md`, which the operator writes.

## What an item is

- An item is anything a player can carry in their inventory: blocks to place, materials, tools, weapons and food.
- Every item has a name of our own or a plain word (`ORIGINALITY.md`), an icon, and a purpose the player can find out.
- Items come from breaking blocks, from crafting (`RECIPES.md`) and from creatures that die (`MOBS.md`).

## Inventory and stacking

- In survival mode the player has an inventory with a limited number of slots (creative mode is the exception: `GAME-MODES.md`). It is a hotbar of the items the player uses most, and a grid of further slots.
- The player chooses which hotbar slot is in hand.
- Items of the same kind share one slot, up to a limit for that kind of item. The limits are data in `GAME-SPEC.md`.
- Breaking a block makes its drop appear as an item the player can pick up by walking to it.

## Tools

- The right tool breaks a block faster than the hand or the wrong tool.
- Some blocks give their drop only when broken with a suitable tool (`BLOCKS.md`): stone and the ores need a pickaxe, and gold ore and diamond ore need a pickaxe of a better material (see the tool tiers below). By hand, stone and ores give nothing.
- Which tool class is faster on which block kind: the pickaxe on stone, rubble, ore and the furnace; the axe on logs, planks and the workbench; the shovel on dirt, grass block, sand and gravel. Every other block, such as leaves, takes the same time with every tool.
- Tools made of better materials work faster and reach harder blocks.
- Tool speeds are data in `GAME-SPEC.md`.

## The MVP items

These are goals; the full list and every number are data in `GAME-SPEC.md`.

### Materials

- **Logs and planks, one kind per tree type.** The wood log and planks of the oak-style tree, and the birch, beech and pine logs and planks (`BLOCKS.md`). Logs come from trees; planks are crafted from a log and are of the same tree type as the log. Planks of different tree types are separate items: they look different and do not share a slot, but every recipe that asks for planks accepts the planks of any tree type (`RECIPES.md`).
- **Sticks.** Crafted from planks. Sticks are one item for every tree type: sticks from birch planks and sticks from pine planks are the same item and share a slot.
- **Coal.** From coal ore. A fuel for the furnace and a crafting material, used for torches.
- **Charcoal.** Made by burning a log of any tree type in the furnace (`RECIPES.md`). origin: reference. It does what coal does: it is a fuel for the furnace and a crafting material for torches. Coal and charcoal are separate items.
- **Raw copper, raw iron and raw gold.** From their ores. Each is smelted into an ingot of its metal in the furnace (`RECIPES.md`).
- **Copper ingot, iron ingot and gold ingot.** The metal materials that metal tools are crafted from. Made in the furnace.
- **Diamond.** A rare gem from diamond ore. Diamond tools are crafted from it directly.
- **Saplings, one kind per tree type.** From the leaves of their tree type; planted to grow a tree of that type.
- **Block items.** Every placeable block of `BLOCKS.md` is also an item, torches, rubble, the leaves and logs of every tree type, the workbench and the furnace included.
- **Furnace.** The item of the furnace block (`BLOCKS.md`), crafted from rubble at the workbench (`RECIPES.md`). Placed, it is the station that smelts ore and burns wood to charcoal, and it burns every burnable item as fuel (`RECIPES.md`). Its three slots are one input, one fuel and one output; when it is broken, the items in it are dropped (`BLOCKS.md`).
- **Torch.** The item of the torch block. Placed, it is a light source. Held in hand, it lights the blocks around the player (`PLAYER.md`).

### Food

- **Meat.** Dropped by the friendly creatures, the deer and the hare, when they die (`MOBS.md`). The player eats it as it is, because the MVP has no cooking (`FOOD-AND-HUNGER.md`). It is not crafted.
- Meat is the only food of the MVP. There are no apples in the MVP.

### Basic tools

The MVP has three kinds of tool, each in six materials: wood, stone, copper, iron, gold and diamond. That is eighteen tools. There is no hoe, because the MVP has no crops.

- **Pickaxe.** Breaks stone, rubble, ore and the furnace faster. Without a pickaxe, stone, rubble and ore give nothing.
- **Shovel.** Breaks dirt, grass block, sand and gravel faster.
- **Axe.** Breaks the logs and planks of every tree type, and the workbench, faster.

Wood tools and the wood sword are one material, "wood", whatever tree type their planks came from (see the open questions).

Using a tool on blocks of another class than its own works like the hand. A pickaxe too weak for a block breaks it in the time of its own material (`GAME-SPEC.md`, Breaking times) and gives no drop.

### Weapons

- **Sword.** The one weapon of the MVP, in the same six materials as the tools: wood, stone, copper, iron, gold and diamond. That is six swords. A sword hurts creatures more than the hand or any tool. Used on blocks, it works like the hand. How swords hurt, their tiers and the damage rule are in `TOOLS-AND-WEAPONS.md`.

### Tool tiers

A material sets two things: how fast its tools work, and which ores its pickaxe can break. The tiers are goals; exact speeds are data in `GAME-SPEC.md`.

- **Speed.** From slowest to fastest: wood, stone, copper, iron, diamond. Gold is the fastest of all in speed, but its reach follows the rule below (open question).
- **Reach** (which blocks give their drop to a pickaxe; the hand is listed for comparison):
  - Hand: no stone, rubble or ore drop. It breaks them very slowly and gives nothing.
  - Wood pickaxe: stone, rubble, coal ore, copper ore and iron ore. Not gold ore or diamond ore.
  - Stone pickaxe: the same as the wood pickaxe.
  - Copper pickaxe: the same as the stone pickaxe (open question).
  - Iron pickaxe: also gold ore and diamond ore.
  - Diamond pickaxe: the same as the iron pickaxe.
  - Gold pickaxe: the same as the wood pickaxe. Gold ore and diamond ore need at least an iron pickaxe, so a gold pickaxe does not reach them (open question).
- A pickaxe too weak for a block breaks it in the time that its material has in `GAME-SPEC.md` (Breaking times), with no drop.
- So the player progresses in order: wood, then stone, then iron for gold and diamond.
- Shovel and axe of every material break their blocks; a better material only makes them faster.

## Not in the MVP

Armour is in `proposals/ARMOUR.md`. Wear of tools and weapons is undecided (`TOOLS-AND-WEAPONS.md`). Cooking, cooked food, crops, soil, the carry sack, glider, diving gear and other Meowlands-derived items are in `proposals/FOOD-AND-MEOWLANDS-FEATURES.md`.

## Open questions

- Do tools and swords wear out in the MVP, or do they last forever? (`TOOLS-AND-WEAPONS.md`)
- Are wood tools and the wood sword split by tree type (a birch pickaxe, a pine pickaxe and so on), or is "wood" one material whatever the planks? This file keeps one material, "wood"; the operator decides.
- Does a gold pickaxe reach gold ore and diamond ore? The operator's rule is at least an iron pickaxe, so this file says no, though its speed is high. The operator confirms.
- Is the copper pickaxe the same as the stone pickaxe in reach (this file) and faster than stone, or does copper sit elsewhere?
- Do diamond tools exist in the MVP, or only down to iron?
- What does the player do with the items when the inventory is full? The former proposal on tool wear and weapons suggested that a picked-up item then stays where it lies, and that no item is ever lost without the player seeing why. The operator decides.
- Can the player drop items from the inventory for anyone nearby to pick up? (Suggested by the same former proposal.)
- What happens to the player's items on death? (`PLAYER.md`)
- Should planks of different tree types stack together as one item, instead of being separate items as this file says?

## Sources

- Operator brief, 2026-12-09, and the MVP decision of the operator (basic tools to mine the ores).
- Operator decision, 2026-12-09: creatures, and tools and weapons, are part of the MVP (the sword and meat added here).
- Operator decision, 2026-12-09: birch, beech and pine are in the MVP, each with its own log, planks, sapling and leaves; wood tools stay one material, "wood", by default.
- Operator decision, 2026-12-09: a furnace is in the MVP; smelting ore into ingots and burning wood into charcoal are in the MVP; charcoal is a fuel and a torch ingredient.
- The former proposal `proposals/TOOLS-AND-WEAPONS.md` (removed; its inventory goals are carried here as open questions).
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

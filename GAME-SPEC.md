# Game spec: numbers and data

This file holds the numbers and data that the goal states in `specification/` refer to. The operator writes it, section by section. The goal states themselves never contain numbers (`specification/SPECIFICATION.md`).

## Convention: powers of two

Numbers follow the Minecraft tradition: sizes, counts and limits are powers of two where the game allows it. Where a value is not a power of two, its section says why.

## World height

- The lowest level is level 0. Bedrock is at level 0 (`specification/BLOCKS.md`, `specification/WORLD.md`).
- The usual surface height is level 64.
- The highest level is level 512. The world has no levels above it.
- Height in levels: 512 (2 to the power of 9).

Open questions:
- Is sea level 64, the same as the usual surface height, or a different level?

## Stacking and inventory

- One inventory slot holds up to 64 items of one kind (2 to the power of 6). When a slot holds 64 items it is full, and the next item of that kind needs another slot.

Open questions:
- Do the limits differ by kind of item, for example tools, which usually do not stack?

## Recipes: planks

- One wood log of any tree type gives 4 planks of its own tree type (2 to the power of 2).

Open questions:
- Does a recipe that asks for planks use a fixed count, or can it take any count of planks (`specification/RECIPES.md`)?

## Breaking times

The operator's chosen template, to be confirmed: the times follow the relative pattern of the reference game's rules, restated here as numbers. Not powers of two, because they are times in seconds taken from that pattern. The rules these times serve are in `specification/BLOCKS.md` (Breaking rules) and `specification/ITEMS.md` (Tools, Tool tiers).

How the numbers are made, as a goal state:
- Every block has a hardness: dirt 0.5, grass block 0.6, grass 0, leaves 0.2, logs 2, planks 2, stone 1.5, sand 0.5, gravel 0.6, every ore 3, torch 0, workbench 2.5, furnace 3.5, rubble 2, sapling 0.
- A block that gives its drop to this tool takes 1.5 times its hardness in seconds with the hand. A block that gives no drop to this tool (stone, rubble and ore by hand, or an ore too hard for the pickaxe) takes 5 times its hardness.
- A tool of the matching class divides that time by its speed: wood 2, stone 4, copper 5, iron 6, diamond 8, gold 12. A tool of another class works like the hand.
- Times are in seconds, rounded up to the next 0.05 second. A block of hardness 0 breaks at once.

Time in seconds, with the hand and with the matching tool class of each material (pickaxe for stone, rubble, ore and furnace; axe for logs, planks and the workbench; shovel for dirt, grass block, sand and gravel). A time marked "no drop" breaks the block but gives nothing.

| Block | Hand | Wood | Stone | Copper | Iron | Gold | Diamond |
|---|---|---|---|---|---|---|---|
| Dirt, sand | 0.75 | 0.4 | 0.2 | 0.15 | 0.15 | 0.1 | 0.1 |
| Grass block, gravel | 0.9 | 0.45 | 0.25 | 0.2 | 0.15 | 0.1 | 0.15 |
| Grass, sapling, torch | at once | at once | at once | at once | at once | at once | at once |
| Leaves (every tree type) | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 |
| Log, planks (every tree type) | 3 | 1.5 | 0.75 | 0.6 | 0.5 | 0.25 | 0.4 |
| Workbench | 3.75 | 1.9 | 0.95 | 0.75 | 0.65 | 0.35 | 0.5 |
| Furnace | 5.25 | 2.65 | 1.35 | 1.05 | 0.9 | 0.45 | 0.7 |
| Stone | 7.5, no drop | 1.15 | 0.6 | 0.45 | 0.4 | 0.2 | 0.3 |
| Rubble | 10, no drop | 1.5 | 0.75 | 0.6 | 0.5 | 0.25 | 0.4 |
| Coal ore, copper ore, iron ore | 15, no drop | 2.25 | 1.15 | 0.9 | 0.75 | 0.4 | 0.6 |
| Gold ore, diamond ore | 15, no drop | 7.5, no drop | 3.75, no drop | 3, no drop | 0.75 | 1.25, no drop | 0.6 |
| Bedrock, water | cannot be broken | | | | | | |

Reading the table: the Wood to Diamond columns are the pickaxe, axe or shovel of that material for the block's class; a tool of another class takes the Hand time. No cell is left empty except for bedrock and water, which are never broken.

Open questions:
- Is the copper speed (5, between stone and iron) the template's value? It is the least certain number; the copper column follows from it.
- Does rounding up to 0.05 second match the game's tick rate, which is not yet decided?
- Should leaves be faster with some tool, as the axe or a special tool? The table gives every tool the hand time.
- Should the furnace give its drop by hand? The table says yes, with the hand time of a soft block; if it needs a pickaxe, the hand time becomes 17.5, no drop (`specification/BLOCKS.md`).
- Does rubble take 5 times its hardness by hand, like stone? The table says yes.

## Trees: leaves and saplings

Open numbers, not yet decided (`specification/BLOCKS.md`):
- The chance and the timing with which leaves decay when they are not connected to any log, and the greatest distance through other leaves at which leaves still count as connected to a log.
- The growth time of a sapling, and how much it varies from one sapling to the next.
- The chance that breaking leaves gives a sapling, and the chance that it gives sticks.

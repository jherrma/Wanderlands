# Breaking times

Block hardness and the time each block takes to break, by hand and by tool. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Breaking times

The operator's chosen template, to be confirmed: the times follow the relative pattern of the reference game's rules, restated here as numbers. Not powers of two, because they are times in seconds taken from that pattern. The rules these times serve are in `specification/BLOCKS.md` (Breaking rules) and `specification/ITEMS.md` (Tools, Tool tiers).

How the numbers are made, as a goal state:
- Every block has a hardness: dirt 0.5, grass block 0.6, grass 0, leaves 0.2, logs 2, planks 2, wooden stairs 2, stone 1.5, sand 0.5, gravel 0.6, every ore 3, torch 0, workbench 2.5, furnace 3.5, cobblestone 2, sapling 0, glass block 0.3, glass pane 0.3, obsidian 50 (status: reference).
- A block that gives its drop to this tool takes 1.5 times its hardness in seconds with the hand. A block that gives no drop to this tool (stone, cobblestone, ore and obsidian by hand, an ore too hard for the pickaxe, or obsidian with the wood, stone, iron or gold pickaxe) takes 5 times its hardness. The copper pickaxe cannot mine obsidian (status: operator).
- A tool of the matching class divides that time by its speed: wood 2, stone and copper 4, iron 6, diamond 8, gold 12. Copper is as fast as stone. A tool of another class works like the hand.
- Glass is the one exception to the no-drop rule in the other direction: the glass block gives itself back to every breaker. The glass pane gives nothing, as in the reference game, because its drop needs Silk Touch, which the MVP does not have. Both take 0.45 seconds with the hand and with every tool. No tool class is faster on them. Status: operator; pane: reference game.
- Times are in seconds. The total time is always a whole number of ticks: any remainder is rounded up to the next 0.05 second tick, never to the nearest tick. This is the reference wiki's rule, read from its Breaking page (status: reference). The rounding step matches the game's tick rate: one tick lasts 0.05 second. A block of hardness 0 breaks at once.
- Within each tool class (pickaxe, axe, shovel), every tool breaks its blocks faster than the hand, and each material breaks them faster than the one below it: stone faster than wood, iron faster than stone, diamond faster than iron (`specification/ITEMS.md`, Tool tiers).

Time in seconds, with the hand and with the matching tool class of each material (pickaxe for stone, cobblestone, ore and furnace; axe for logs, planks, wooden stairs and the workbench; shovel for dirt, grass block, sand and gravel). A time marked "no drop" breaks the block but gives nothing.

| Block | Hand | Wood | Stone | Copper | Iron | Gold | Diamond |
|---|---|---|---|---|---|---|---|
| Dirt, sand | 0.75 | 0.4 | 0.2 | 0.2 | 0.15 | 0.1 | 0.1 |
| Grass block, gravel | 0.9 | 0.45 | 0.25 | 0.25 | 0.15 | 0.1 | 0.15 |
| Grass, sapling, torch | at once | at once | at once | at once | at once | at once | at once |
| Leaves (every tree type) | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 |
| Log, planks, wooden stairs (every tree type) | 3 | 1.5 | 0.75 | 0.75 | 0.5 | 0.25 | 0.4 |
| Workbench | 3.75 | 1.9 | 0.95 | 0.75 | 0.65 | 0.35 | 0.5 |
| Furnace | 5.25 | 2.65 | 1.35 | 1.35 | 0.9 | 0.45 | 0.7 |
| Stone | 7.5, no drop | 1.15 | 0.6 | 0.6 | 0.4 | 0.2 | 0.3 |
| Cobblestone | 10, no drop | 1.5 | 0.75 | 0.75 | 0.5 | 0.25 | 0.4 |
| Coal ore, copper ore, iron ore | 15, no drop | 2.25 | 1.15 | 1.15 | 0.75 | 0.4 | 0.6 |
| Gold ore, diamond ore | 15, no drop | 7.5, no drop | 3.75, no drop | 3.75, no drop | 0.75 | 0.4 | 0.6 |
| Stone stairs | 7.5, no drop | 1.15 | 0.6 | 0.45 | 0.4 | 0.2 | 0.3 |
| Tilled dirt | open, gives its drop | open | open | open | open | open | open |
| High grass, flowers | open, gives its drop | open | open | open | open | open | open |
| Potato crop, carrot crop, wheat crop | open, gives its drop when grown | open | open | open | open | open | open |
| Bed | 0.3, gives its drop | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 |
| Fence gate | 3, gives its drop | 1.5 | 0.75 | 0.6 | 0.5 | 0.25 | 0.4 |
| Fence | open, gives its drop | open | open | open | open | open | open |
| Fire | open | open | open | open | open | open | open |
| Glass block, glass pane | 0.45 | 0.45 | 0.45 | 0.45 | 0.45 | 0.45 | 0.45 |
| Obsidian (reference) | 250.05, no drop | 125.05, no drop | 62.55, no drop | 50, no drop | 41.7, no drop | 20.85, no drop | 9.4 |
| Bedrock, water, lava | cannot be broken | | | | | | |

Reading the table: the Wood to Diamond columns are the pickaxe, axe or shovel of that material for the block's class; a tool of another class (the hoe, the scissors and the sword included) takes the Hand time. The Copper column is the same as the Stone column, except in the obsidian row. No cell is left empty except for bedrock, water and lava, which are never broken. Air is empty space and is never broken. Every MVP block kind has a row; what each drops is in [Blocks: drops and tools](BLOCKS.md). Wooden stairs break in the same time as planks. Stairs give their drop to the hand and to every tool, stone stairs included (`specification/BLOCKS.md`). The stone stairs row is open: their hardness, and so their times and which tool class is faster on them, are not yet decided. The glass row is confirmed by the operator; it takes the same time in every column. The obsidian row has status reference. Only the diamond pickaxe gives its drop; the hand and the wood, stone, iron and gold pickaxes break it with no drop, in the times shown. The copper pickaxe cannot mine obsidian: its cell says "cannot mine" and gives no time. The rule above gives the same 9.4 seconds for the diamond pickaxe (1.5 times 50 is 75, divided by 8 is 9.375, rounded up to 9.4), and the same 41.7 and 20.85 seconds for the iron and gold pickaxes. For the hand, wood and stone the row keeps the reference wiki's times, 250.05, 125.05 and 62.55 seconds; where a reference row and the rule differ, the reference row holds. The table is for survival mode: in creative mode every breakable block breaks at once (`specification/GAME-MODES.md`).

Open questions:
- Should leaves be faster with some tool, as the axe or a special tool? The table gives every tool the hand time.
- Does cobblestone take 5 times its hardness by hand, like stone? The table says yes.
- Resolved: the copper pickaxe breaks obsidian in 50 seconds with no drop (the reference game's value, Java Edition; operator decision, wiki check).
- The hardness, and so the breaking times, of tilled dirt, high grass, flowers, the crops, the bed, the fence, the fence gate and stone stairs (`specification/BLOCKS.md`) are not yet decided. Their rows above are open.
- Can fire be broken at all (`specification/FIRE.md`, Open questions)? Its row is open.
- On the grass block and gravel, the iron and the diamond shovel both take 0.15 seconds, and the gold shovel takes 0.1. The rule above (each material faster than the one below it, diamond faster than iron) and the table disagree there, because of the rounding up to the next tick. Which holds: the table, with the exception stated in the rule, or the rule, with other rounding or values? Status: open.
- Do wooden stairs break faster with the axe? The table gives them the axe times of planks; `specification/ITEMS.md` (Tools) names the axe only for logs, planks and the workbench ([Blocks: drops and tools](BLOCKS.md)). Status: open.

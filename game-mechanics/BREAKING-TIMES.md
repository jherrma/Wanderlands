# Breaking times

Block hardness and the time each block takes to break, by hand and by tool. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Hardness and tool speed

The rule that makes every breaking time. No time is set block by block: each one follows from the block's hardness and the breaker's speed. The goals these numbers serve are in `specification/BLOCKS.md` (Breaking rules) and `specification/ITEMS.md` (Tools, Tool tiers). Not powers of two, because they are times in seconds taken from the reference game's pattern.

- **Hardness.** Every block kind has a hardness: dirt 0.5, grass block 0.6, grass 0, leaves 0.2, logs 2, planks 2, wooden stairs 2, stone 1.5, stone stairs 1.5, sand 0.5, gravel 0.6, every ore 3, torch 0, workbench 2.5, furnace 3.5, cobblestone 2, sapling 0, glass block 0.3, glass pane 0.3, bed 0.2, fence 2, fence gate 2, obsidian 50. Status: reference; stone stairs, bed, fence and fence gate: operator. Tilled dirt has the hardness of dirt (0.5); high grass, flowers, the crops and fire have hardness 0 and break at once.
- **Blocks that need a tool.** Stone, cobblestone, stone stairs and every ore need a pickaxe to give their drop, gold ore and diamond ore an iron, gold or diamond pickaxe, and obsidian the diamond pickaxe (`specification/ITEMS.md`, Tool tiers). Every other block needs no tool for its time, leaves and the glass pane included: what they drop is set apart from the time, in [Blocks: drops and tools](BLOCKS.md). Status: operator.
- **Base time.** A breaker that can collect the block (any breaker, for a block that needs no tool; a pickaxe of a high enough material, for a block that needs one) takes 1.5 times the hardness in seconds. A breaker that cannot collect it takes 5 times the hardness, and the block gives no drop. Status: reference.
- **Tool speed.** Each material has one speed, the same for its pickaxe, axe, shovel and hoe: hand 1, wood 2, stone 4, copper 5, iron 6, diamond 8, gold 12. Status: reference; copper: operator. Copper tools are faster than stone tools on every block of their class. A tool uses its speed only on a block of its own faster class ([Blocks: drops and tools](BLOCKS.md), Faster with). On every other block a tool counts as the hand, with speed 1: the hoe, the scissors and the sword always do. A pickaxe too weak for a block still uses its speed, with the base time of 5 times the hardness (`specification/ITEMS.md`, Tool tiers).
- **Time.** The time is the base time divided by the speed. It is always a whole number of ticks: any remainder is rounded up to the next 0.05 second tick, never to the nearest tick. One tick lasts 0.05 second, the game's tick rate. A block of hardness 0 breaks at once. Status: reference.

## Breaking times

The operator's chosen template, to be confirmed: the times follow the relative pattern of the reference game's rules, restated as numbers by the rule in Hardness and tool speed.

Time in seconds, with the hand and with the matching tool class of each material. The Rule column names the faster tool class (the class whose speed counts) and the tool the block needs, if any. A time marked "no drop" breaks the block but gives nothing. Each cell is the base time (1.5 or 5 times the hardness) divided by the speed of that column (1 for Hand and for a Rule of "no faster class"), rounded up to the next tick.

| Block | Hardness | Rule | Hand | Wood | Stone | Copper | Iron | Gold | Diamond |
|---|---|---|---|---|---|---|---|---|---|
| Dirt, sand | 0.5 | shovel; needs no tool | 0.75 | 0.4 | 0.2 | 0.15 | 0.15 | 0.1 | 0.1 |
| Grass block, gravel | 0.6 | shovel; needs no tool | 0.9 | 0.45 | 0.25 | 0.2 | 0.15 | 0.1 | 0.15 |
| Grass, sapling, torch | 0 | no faster class; needs no tool | at once | at once | at once | at once | at once | at once | at once |
| Leaves (every tree type) | 0.2 | no faster class; needs no tool for its time (drop: scissors only) | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 |
| Log, planks, wooden stairs (every tree type) | 2 | axe; needs no tool | 3 | 1.5 | 0.75 | 0.6 | 0.5 | 0.25 | 0.4 |
| Workbench | 2.5 | axe; needs no tool | 3.75 | 1.9 | 0.95 | 0.75 | 0.65 | 0.35 | 0.5 |
| Furnace | 3.5 | pickaxe; needs no tool | 5.25 | 2.65 | 1.35 | 1.05 | 0.9 | 0.45 | 0.7 |
| Stone | 1.5 | pickaxe; needs any pickaxe | 7.5, no drop | 1.15 | 0.6 | 0.45 | 0.4 | 0.2 | 0.3 |
| Cobblestone | 2 | pickaxe; needs any pickaxe | 10, no drop | 1.5 | 0.75 | 0.6 | 0.5 | 0.25 | 0.4 |
| Coal ore, copper ore, iron ore | 3 | pickaxe; needs any pickaxe | 15, no drop | 2.25 | 1.15 | 0.9 | 0.75 | 0.4 | 0.6 |
| Gold ore, diamond ore | 3 | pickaxe; needs iron, gold or diamond | 15, no drop | 7.5, no drop | 3.75, no drop | 3, no drop | 0.75 | 0.4 | 0.6 |
| Stone stairs | 1.5 | pickaxe; needs any pickaxe | 7.5, no drop | 1.15 | 0.6 | 0.45 | 0.4 | 0.2 | 0.3 |
| Tilled dirt | 0.5 | shovel; needs no tool | 0.75, gives its drop (dirt) | 0.4 | 0.2 | 0.15 | 0.15 | 0.1 | 0.1 |
| High grass, flowers | 0 | no faster class; needs no tool | at once | at once | at once | at once | at once | at once | at once |
| Potato crop, carrot crop, wheat crop | 0 | no faster class; needs no tool | at once, gives its drop when grown | at once | at once | at once | at once | at once | at once |
| Bed | 0.2 | no faster class; needs no tool | 0.3, gives its drop | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 |
| Fence gate | 2 | axe; needs no tool | 3, gives its drop | 1.5 | 0.75 | 0.6 | 0.5 | 0.25 | 0.4 |
| Fence | 2 | axe; needs no tool | 3, gives its drop | 1.5 | 0.75 | 0.6 | 0.5 | 0.25 | 0.4 |
| Fire | 0 | no faster class; needs no tool | at once, no drop | at once | at once | at once | at once | at once | at once |
| Glass block, glass pane | 0.3 | no faster class; needs no tool | 0.45 | 0.45 | 0.45 | 0.45 | 0.45 | 0.45 | 0.45 |
| Obsidian | 50 | pickaxe; needs diamond | 250, no drop | 125, no drop | 62.5, no drop | 50, no drop | 41.7, no drop | 20.85, no drop | 9.4 |
| Bedrock, water, lava | none | cannot be broken | | | | | | | |

Reading the table: the Wood to Diamond columns are the pickaxe, axe or shovel of that material, for the block's faster class; a tool of another class (the hoe, the scissors and the sword included) takes the Hand time. No cell is left empty except for bedrock, water and lava, which are never broken. Air is empty space and is never broken. Every MVP block kind has a row; what each drops is in [Blocks: drops and tools](BLOCKS.md). The table is for survival mode: in creative mode every breakable block breaks at once (`specification/GAME-MODES.md`).

Worked examples of the rule: obsidian with the diamond pickaxe is 1.5 times 50, 75, divided by 8, 9.375, rounded up to 9.4. Obsidian by hand is 5 times 50, 250. The workbench with the copper axe is 1.5 times 2.5, 3.75, divided by 5, 0.75.

Cells changed to follow the rule (they were typed by hand and did not follow from it): the Copper column of dirt and sand (was 0.2), grass block and gravel (0.25), log, planks and wooden stairs (0.75), furnace (1.35), stone (0.6), cobblestone (0.75), coal, copper and iron ore (1.15), gold and diamond ore (3.75, no drop) and fence (0.75), which had copper as fast as stone, against the copper speed of 5; and the obsidian Hand, Wood and Stone cells (were 250.05, 125.05 and 62.55, the reference wiki's times, one tick longer than the rule gives).

Open questions:
- Should leaves be faster with some tool, as the axe or the scissors? The table gives every tool the hand time.
- Does cobblestone take 5 times its hardness by hand, like stone? The table says yes, because cobblestone needs a pickaxe.
- Resolved: tilled dirt has the hardness and times of dirt. High grass, flowers, the crops and fire break at once, with the hand and with any tool.
- Rounding up to the next tick breaks the order of materials in some cells: on the grass block and gravel, the iron and the diamond shovel both take 0.15 seconds and the gold shovel takes 0.1; on dirt and sand, the copper and the iron shovel both take 0.15 seconds. `specification/BLOCKS.md` (Breaking rules) says each material is faster than the one below it. Resolved: equal times in some cells are accepted as a result of rounding up to a tick. Status: operator.
- Resolved: the axe is faster on wooden stairs, the fence and the fence gate, as on logs and planks. Status: operator.

## Break progress

What the player sees while a block is being broken. The goal is in `specification/BLOCKS.md` (Breaking rules). The look of the cracks is our own art; its sizes follow [ART-STYLE.md](ART-STYLE.md).

- **Stages.** A crack drawn over the block shows how far the break has come, in 15 visible stages, the same for every block kind and every breaker. Status: operator.
- **Timing.** The stages split the block's breaking time (Hardness and tool speed, Time) into 15 equal shares, one for each visible stage. Each visible stage appears once its share has passed: stage *n* shows once *n* shares of the time have passed, and each share boundary is a whole number of ticks, rounded up to the next tick like the time itself. Where the breaking time is shorter than 15 ticks, several boundaries fall on the same tick and the player sees only the highest stage of that tick. Status: open.
- **First share.** No crack shows during the first share: the block looks whole until one share of its time has passed, so a short tap shows nothing. The first crack is stage 1, and stage 15 is the last look before the block breaks. Status: open.
- **Blocks that break at once.** A block that breaks at once (hardness 0, and every breakable block in creative mode, `specification/GAME-MODES.md`) has no time to split and shows no stage. Status: open.
- **Stopping.** When the player lets go of the break button, or turns to another block, before the block breaks, the progress and the cracks are dropped at once: the block shows its normal look, and a new break starts from no crack. Status: open.

Open questions:
- Do the share boundaries round up to the next tick, like the breaking time, or to the nearest tick?
- Does the block look whole for the first share (so a tap shows nothing), or does the first crack show as soon as breaking starts?
- Is progress dropped at once on stopping, or does it fade over some ticks? And does it stay if the player turns back to the same block?

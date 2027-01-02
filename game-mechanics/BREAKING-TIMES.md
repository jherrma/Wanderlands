# Breaking times

Block hardness and the time each block takes to break, by hand and by tool. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Hardness and tool speed

The rule that makes every breaking time. No time is set block by block: each one follows from the block's hardness and the breaker's speed. The goals these numbers serve are in `specification/BLOCKS.md` (Breaking rules) and `specification/ITEMS.md` (Tools, Tool tiers). Not powers of two, because they are times in seconds taken from the reference game's pattern.

- **Hardness.** Every block kind has a hardness: dirt 0.5, grass block 0.6, grass 0, leaves 0.2, logs 2, planks 2, wooden stairs 2, stone 1.5, stone stairs 1.5, sand 0.5, gravel 0.6, every ore 3, torch 0, workbench 2.5, chest 2.5, furnace 3.5, cobblestone 2, sapling 0, glass block 0.3, glass pane 0.3, bed 0.2, fence 2, fence gate 2, wooden door 3, obsidian 50, snow 0.1, snow block 0.2. Status: reference; stone stairs, bed, fence, fence gate and snow block: operator; snow: reference, to verify against the live wiki page. Tilled dirt has the hardness of dirt (0.5); high grass, flowers, the crops and fire have hardness 0 and break at once.
- **Blocks that need a tool.** Stone, cobblestone, stone stairs and every ore need a pickaxe to give their drop, gold ore and diamond ore an iron, gold or diamond pickaxe, and obsidian the diamond pickaxe (`specification/ITEMS.md`, Tool tiers). Snow and the snow block need a shovel of any material to give their drop: only a shovel gives it (1 snowball for each layer of snow, 9 snowballs for the snow block). Every other block needs no tool for its time, leaves and the glass pane included: what they drop is set apart from the time, in [Blocks: drops and tools](BLOCKS.md). Status: operator.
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
| Workbench, chest | 2.5 | axe; needs no tool | 3.75 | 1.9 | 0.95 | 0.75 | 0.65 | 0.35 | 0.5 |
| Furnace | 3.5 | pickaxe; needs no tool | 5.25 | 2.65 | 1.35 | 1.05 | 0.9 | 0.45 | 0.7 |
| Stone | 1.5 | pickaxe; needs any pickaxe | 7.5, no drop | 1.15 | 0.6 | 0.45 | 0.4 | 0.2 | 0.3 |
| Cobblestone | 2 | pickaxe; needs any pickaxe | 10, no drop | 1.5 | 0.75 | 0.6 | 0.5 | 0.25 | 0.4 |
| Coal ore, copper ore, iron ore | 3 | pickaxe; needs any pickaxe | 15, no drop | 2.25 | 1.15 | 0.9 | 0.75 | 0.4 | 0.6 |
| Gold ore, diamond ore | 3 | pickaxe; needs iron, gold or diamond | 15, no drop | 7.5, no drop | 3.75, no drop | 3, no drop | 0.75 | 0.4 | 0.6 |
| Stone stairs | 1.5 | pickaxe; needs any pickaxe | 7.5, no drop | 1.15 | 0.6 | 0.45 | 0.4 | 0.2 | 0.3 |
| Tilled dirt | 0.5 | shovel; needs no tool | 0.75, gives its drop (dirt) | 0.4 | 0.2 | 0.15 | 0.15 | 0.1 | 0.1 |
| High grass, flowers | 0 | no faster class; needs no tool | at once | at once | at once | at once | at once | at once | at once |
| Potato crop, carrot crop, wheat crop | 0 | no faster class; needs no tool | at once, gives its drop ([Blocks: drops and tools](BLOCKS.md)); an unripe potato or carrot crop gives nothing | at once | at once | at once | at once | at once | at once |
| Bed | 0.2 | no faster class; needs no tool | 0.3, gives its drop | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 |
| Wooden door | 3 | axe; needs no tool | 4.5, gives its drop | 2.25 | 1.15 | 0.9 | 0.75 | 0.4 | 0.6 |
| Fence gate | 2 | axe; needs no tool | 3, gives its drop | 1.5 | 0.75 | 0.6 | 0.5 | 0.25 | 0.4 |
| Fence | 2 | axe; needs no tool | 3, gives its drop | 1.5 | 0.75 | 0.6 | 0.5 | 0.25 | 0.4 |
| Fire | 0 | no faster class; needs no tool | at once, no drop | at once | at once | at once | at once | at once | at once |
| Glass block, glass pane | 0.3 | no faster class; needs no tool | 0.45 | 0.45 | 0.45 | 0.45 | 0.45 | 0.45 | 0.45 |
| Snow | 0.1 | shovel; needs any shovel for its drop | instant, no drop | instant | instant | instant | instant | instant | instant |
| Snow block | 0.2 | shovel; needs any shovel | 1, no drop | 0.15 | 0.1 | 0.1 | 0.05 | 0.05 | 0.05 |
| Obsidian | 50 | pickaxe; needs diamond | 250, no drop | 125, no drop | 62.5, no drop | 50, no drop | 41.7, no drop | 20.85, no drop | 9.4 |
| Bedrock, water, lava | none | cannot be broken | | | | | | | |

Reading the table: the Wood to Diamond columns are the pickaxe, axe or shovel of that material, for the block's faster class; a tool of another class (the hoe, the scissors and the sword included) takes the Hand time. No cell is left empty except for bedrock, water and lava, which are never broken. Air is empty space and is never broken. Every MVP block kind has a row; what each drops is in [Blocks: drops and tools](BLOCKS.md). The table is for survival mode: in creative mode every breakable block breaks at once (`specification/GAME-MODES.md`).

Worked examples of the rule: obsidian with the diamond pickaxe is 1.5 times 50, 75, divided by 8, 9.375, rounded up to 9.4. Obsidian by hand is 5 times 50, 250. The workbench with the copper axe is 1.5 times 2.5, 3.75, divided by 5, 0.75.

Snow breaks instantly with any tool and by hand, by operator decision; its hardness does not set its time. Its Hand cell was 0.5, from the rule, and now says instant, to match that decision. The snow block row follows the rule, not the reference wiki's snow times, which do not fit it (for example 10.5 seconds for snow by hand and 11 seconds for the snow block by hand). Those wiki times have status reference, to verify against the live wiki page, and are not final ([Blocks: snow](BLOCKS.md)). The hardness of snow, 0.1, is to verify too.

Cells changed to follow the rule (they were typed by hand and did not follow from it): the Copper column of dirt and sand (was 0.2), grass block and gravel (0.25), log, planks and wooden stairs (0.75), furnace (1.35), stone (0.6), cobblestone (0.75), coal, copper and iron ore (1.15), gold and diamond ore (3.75, no drop) and fence (0.75), which had copper as fast as stone, against the copper speed of 5; and the obsidian Hand, Wood and Stone cells (were 250.05, 125.05 and 62.55, the reference wiki's times, one tick longer than the rule gives).

Open questions:
- Should leaves be faster with some tool, as the axe or the scissors? The table gives every tool the hand time.
- Does cobblestone take 5 times its hardness by hand, like stone? The table says yes, because cobblestone needs a pickaxe.
- Resolved: tilled dirt has the hardness and times of dirt. High grass, flowers, the crops and fire break at once, with the hand and with any tool.
- Rounding up to the next tick breaks the order of materials in some cells: on the grass block and gravel, the iron and the diamond shovel both take 0.15 seconds and the gold shovel takes 0.1; on dirt and sand, the copper and the iron shovel both take 0.15 seconds. `specification/BLOCKS.md` (Breaking rules) says each material is faster than the one below it. Resolved: equal times in some cells are accepted as a result of rounding up to a tick. Status: operator.
- Resolved: the axe is faster on wooden stairs, the fence and the fence gate, as on logs and planks. Status: operator.

## Pause and slowdown

`specification/BLOCKS.md` (Breaking rules).

- After a block breaks, 0.3 seconds (6 ticks) pass before the next block begins to break, unless the broken block took 1 tick or less. Creative mode has no such pause. Status: operator.
- While the player's feet are off the ground, breaking takes 5 times as long. While the player's head is under water, it takes 5 times as long. With both it takes 25 times as long. The factor applies to the time before it is rounded up to a tick. Creative mode is not slowed. Status: operator.

## Felling a tree

`specification/BLOCKS.md` (Trees, Felling a tree). origin: original.

- Felling takes the time of one log with the axe in hand, and half of that time more for each further log that comes down: with n logs, (n + 1) / 2 times the time of one log. Status: operator.
- Each log that comes down wears the axe by one use. Status: operator.

## Break progress

What the player sees while a block is being broken. The goal is in `specification/BLOCKS.md` (Breaking rules). The look of the cracks is our own art; its sizes follow [ART-STYLE.md](ART-STYLE.md).

- **Stages.** A crack drawn over the block shows how far the break has come, in up to 15 visible stages, the same for every block kind and every breaker. Status: operator.
- **Wooden door.** While a wooden door is being broken, the cracks show on both of its halves at the same stage, whichever half the player points at: both halves break as one (`specification/BLOCKS.md`, Wooden door). The other half is not another block: turning to it while the break button is held does not stop the break, which goes on with its progress and cracks kept. Status: operator.
- **Break tick.** The block breaks on the tick its breaking time ends, as the Time rule in Hardness and tool speed gives it: counting the tick breaking starts as tick 0, a block whose breaking time is *T* whole ticks breaks on tick *T* − 1, the *T*-th tick the break button is held. The crack stages never make a break longer. Status: operator.
- **Timing.** Stage *k* (1 to 15) starts at (*k* − 1) fifteenths of the breaking time, rounded up to the next whole tick like the time itself. A stage is shown only if it starts before the break tick; a stage that would start on or after the break tick is dropped, so where the breaking time is not a good match for 15 stages, the last stage, or more than one, is never seen. On each tick the player sees the highest stage that has started and is shown. Where several stages start on the same tick, the player sees only the highest of them. Status: operator.
- **Examples.** A break of 0.75 seconds (15 ticks) breaks on tick 14. Stage *k* starts on tick *k* − 1, so stages 1 to 14 each show for one tick, on ticks 0 to 13; stage 15 would start on tick 14, the break tick, and is dropped: 14 stages are seen. A break of 0.8 seconds (16 ticks) breaks on tick 15. Stage 1 starts on tick 0 and stage *k* (2 to 15) starts on tick *k*, so stage 1 shows on ticks 0 and 1 and stages 2 to 14 each show for one tick, on ticks 2 to 14; stage 15 would start on tick 15, the break tick, and is dropped: 14 stages are seen. A break of 30 ticks or more shows all 15 stages. Status: operator.
- **First crack.** Stage 1 starts on the tick breaking starts, so the first crack shows as soon as breaking starts and even a short tap shows stage 1. It is shown for every block whose breaking time is at least 2 ticks. A block whose breaking time is 1 tick breaks on the tick breaking starts and shows no stage. Status: operator.
- **Blocks that break at once.** A block that breaks at once (hardness 0, and every breakable block in creative mode, `specification/GAME-MODES.md`) has no time to split and shows no stage. Status: operator.
- **Stopping.** When the player lets go of the break button, or turns to another block, before the block breaks, the progress and the cracks are dropped at once, with no fade: the block shows its normal look. Status: operator.
- **Coming back.** Turning back to a block whose break was stopped does not restore its progress: the next break of that block starts again from stage 1. Status: operator.

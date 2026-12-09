# Game spec: numbers and data

This file holds the numbers and data that the goal states in `specification/` refer to. The operator writes it, section by section. The goal states themselves never contain numbers (`specification/SPECIFICATION.md`).

## Convention: powers of two

Numbers follow the Minecraft tradition: sizes, counts and limits are powers of two where the game allows it. Where a value is not a power of two, its section says why.

## World height

- The lowest level is level 0. Bedrock is at level 0 (`specification/BLOCKS.md`, `specification/WORLD.md`).
- The usual surface height is level 64.
- Sea level is level 64 (2 to the power of 6), the same as the usual surface height.
- The highest level is level 512. The world has no levels above it.
- Height in levels: 512 (2 to the power of 9).

## Chunks

- The world is grouped into chunks of 16 by 16 blocks (2 to the power of 4), each reaching the full height of the world, from bedrock at level 0 to the highest level (`specification/WORLD.md`).

## Stacking and inventory

- Every item stacks to 64 (2 to the power of 6). The limit is the same for every kind of item.
- One inventory slot holds up to 64 items of one kind. When a slot holds 64 items it is full, and the next item of that kind needs another slot.

## Recipes: planks

- One log of any tree type (oak wood, birch wood, beech wood or pine wood) gives 4 planks of its own tree type (2 to the power of 2).
- Every recipe that takes planks takes the fixed count given in Recipes: grids and counts below.

## Recipes: grids

- The inventory grid is 2 by 2 slots.
- The workbench grid is 3 by 3 slots. The dough recipe (three wheat in a row and one bucket of water) needs it, as does every recipe below whose grid is 3 by 3.

## Recipes: grids and counts

The recipes of `specification/RECIPES.md`, as data. A pattern is written row by row from the top, rows separated by "/", one letter per slot, "." for an empty slot. Letters: P planks (any tree type, may be mixed, except where a row says otherwise), S stick, C cobblestone, M the tool material, I iron ingot, W wool, T string, K coal or charcoal.

Mirrored patterns are accepted: every pattern below also works mirrored left to right, and gives the same output (`specification/RECIPES.md`). For example the axe and the hoe work with the material on the right, and the stairs rise the other way.

Status: "operator" means confirmed by the operator. "Reference" means the grid and count follow the reference game's recipe, from public wiki research. "Open" means not yet decided. Where a row differs from the reference game, the row says so.

| Recipe | Grid | Pattern or inputs | Gives | Status |
|---|---|---|---|---|
| Planks | 2 by 2 | 1 log of one tree type, in any slot | 4 planks of that tree type | operator |
| Sticks | 2 by 2 | P / P (2 planks, one above the other) | 4 sticks | reference |
| Workbench | 2 by 2 | PP / PP (4 planks) | 1 workbench | reference |
| Torch | 2 by 2 | K / S (coal or charcoal above a stick) | 4 torches, from coal and from charcoal alike | reference |
| Furnace | 3 by 3 | CCC / C.C / CCC (8 cobblestone, the centre empty) | 1 furnace | reference |
| Pickaxe | 3 by 3 | MMM / .S. / .S. (3 material, 2 sticks) | 1 pickaxe | reference |
| Axe | 3 by 3 | MM. / MS. / .S. (3 material, 2 sticks) | 1 axe | reference |
| Shovel | 3 by 3 | .M. / .S. / .S. (1 material, 2 sticks) | 1 shovel | reference |
| Hoe | 3 by 3 | MM. / .S. / .S. (2 material, 2 sticks) | 1 hoe | reference |
| Sword | 3 by 3 | .M. / .M. / .S. (2 material, 1 stick) | 1 sword | reference |
| Wooden stairs | 3 by 3 | P.. / PP. / PPP (6 planks of one tree type; planks of different tree types mixed do not make stairs) | 4 wooden stairs of that tree type | reference; one wooden stairs item per tree type: operator |
| Stone stairs | 3 by 3 | C.. / CC. / CCC (6 cobblestone) | 4 stone stairs | reference |
| Fishing rod | 3 by 3 | ..S / .ST / S.T (3 sticks, 2 string) | 1 fishing rod | reference |
| Scissors | 2 by 2 | .I / I. (2 iron ingots) | 1 scissors | operator (2 ingots); arrangement reference |
| Iron bucket | 3 by 3 | I.I / .I. / ... (3 iron ingots) | 1 iron bucket | reference |
| Wood bucket | 3 by 3 | P.P / .P. / ... (3 planks, the same arrangement as the iron bucket) | 1 wood bucket | operator; the reference game has no such recipe |
| Fence | 3 by 3 | PSP / PSP (4 planks, 2 sticks) | 3 fences | operator |
| Fence gate | 3 by 3 | SPS / SPS (4 sticks, 2 planks) | 1 fence gate | operator |
| Bed | 3 by 3 | ... / WWW / PPP (3 white wool, 3 planks) | 1 bed | reference |
| Bonemeal | any grid | 1 bone, in any slot | 1 bonemeal | operator; differs from the reference game, where one bone gives 3 |
| Dough | 3 by 3 | 3 wheat side by side in one row, and 1 bucket of water in any other slot; the bucket is left empty | 3 dough | operator; differs from the reference game, where 3 wheat give bread directly |
| Bread | furnace | 1 dough | 1 bread | operator; differs from the reference game, as for dough |
| Tilled dirt | none | no recipe: a hoe turns dirt or a grass block into tilled dirt | | operator |

Tool materials (M): wood is planks of any tree type, which may be mixed; stone is cobblestone; copper is copper ingot; iron is iron ingot; gold is gold ingot; diamond is diamond. The same pattern and counts hold for every material. Copper tools use the same pattern and counts as iron tools, with copper ingots in place of iron ingots.

## Breaking times

The operator's chosen template, to be confirmed: the times follow the relative pattern of the reference game's rules, restated here as numbers. Not powers of two, because they are times in seconds taken from that pattern. The rules these times serve are in `specification/BLOCKS.md` (Breaking rules) and `specification/ITEMS.md` (Tools, Tool tiers).

How the numbers are made, as a goal state:
- Every block has a hardness: dirt 0.5, grass block 0.6, grass 0, leaves 0.2, logs 2, planks 2, wooden stairs 2, stone 1.5, sand 0.5, gravel 0.6, every ore 3, torch 0, workbench 2.5, furnace 3.5, cobblestone 2, sapling 0.
- A block that gives its drop to this tool takes 1.5 times its hardness in seconds with the hand. A block that gives no drop to this tool (stone, cobblestone and ore by hand, or an ore too hard for the pickaxe) takes 5 times its hardness.
- A tool of the matching class divides that time by its speed: wood 2, stone and copper 4, iron 6, diamond 8, gold 12. Copper is as fast as stone. A tool of another class works like the hand.
- Times are in seconds, rounded up to the next 0.05 second. This rounding step matches the game's tick rate: one tick lasts 0.05 second. A block of hardness 0 breaks at once.
- Within each tool class (pickaxe, axe, shovel), every tool breaks its blocks faster than the hand, and each material breaks them faster than the one below it: stone faster than wood, iron faster than stone, diamond faster than iron (`specification/ITEMS.md`, Tool tiers).

Time in seconds, with the hand and with the matching tool class of each material (pickaxe for stone, cobblestone, ore and furnace; axe for logs, planks, wooden stairs and the workbench; shovel for dirt, grass block, sand and gravel). A time marked "no drop" breaks the block but gives nothing.

| Block | Hand | Wood | Stone | Copper | Iron | Gold | Diamond |
|---|---|---|---|---|---|---|---|
| Dirt, sand | 0.75 | 0.4 | 0.2 | 0.2 | 0.15 | 0.1 | 0.1 |
| Grass block, gravel | 0.9 | 0.45 | 0.25 | 0.25 | 0.15 | 0.1 | 0.15 |
| Grass, sapling, torch | at once | at once | at once | at once | at once | at once | at once |
| Leaves (every tree type) | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 |
| Log, planks, wooden stairs (every tree type) | 3 | 1.5 | 0.75 | 0.75 | 0.5 | 0.25 | 0.4 |
| Workbench | 3.75 | 1.9 | 0.95 | 0.95 | 0.65 | 0.35 | 0.5 |
| Furnace | 5.25 | 2.65 | 1.35 | 1.35 | 0.9 | 0.45 | 0.7 |
| Stone | 7.5, no drop | 1.15 | 0.6 | 0.6 | 0.4 | 0.2 | 0.3 |
| Cobblestone | 10, no drop | 1.5 | 0.75 | 0.75 | 0.5 | 0.25 | 0.4 |
| Coal ore, copper ore, iron ore | 15, no drop | 2.25 | 1.15 | 1.15 | 0.75 | 0.4 | 0.6 |
| Gold ore, diamond ore | 15, no drop | 7.5, no drop | 3.75, no drop | 3.75, no drop | 0.75 | 0.4 | 0.6 |
| Stone stairs | open, gives its drop | open | open | open | open | open | open |
| Bedrock, water | cannot be broken | | | | | | |

Reading the table: the Wood to Diamond columns are the pickaxe, axe or shovel of that material for the block's class; a tool of another class (the hoe, the scissors and the sword included) takes the Hand time. The Copper column is the same as the Stone column. No cell is left empty except for bedrock and water, which are never broken. Wooden stairs break in the same time as planks. Stairs give their drop to the hand and to every tool, stone stairs included (`specification/BLOCKS.md`). The stone stairs row is open: their hardness, and so their times and which tool class is faster on them, are not yet decided. The table is for survival mode: in creative mode every breakable block breaks at once (`specification/GAME-MODES.md`).

Open questions:
- Should leaves be faster with some tool, as the axe or a special tool? The table gives every tool the hand time.
- Does cobblestone take 5 times its hardness by hand, like stone? The table says yes.
- The hardness, and so the breaking times, of tilled dirt, high grass, flowers, the crops, the bed, the fence, the fence gate and stone stairs (`specification/BLOCKS.md`) are not yet decided.

## Blocks: shapes

- The fence's collision is 1.5 blocks high; its model is 1 block high.
- A closed fence gate's collision is 1.5 blocks high, like the fence's.
- The bed's footprint is 2 by 1 squares; its model is 0.5 blocks high, and its collision fills the full block height of 1.

## Trees: leaves and saplings

Open numbers, not yet decided (`specification/BLOCKS.md`):
- The chance and the timing with which leaves decay when they are not connected to any log, and the greatest distance through other leaves at which leaves still count as connected to a log.
- The growth time of a sapling, and how much it varies from one sapling to the next.
- The chance that breaking leaves gives a sapling, and the chance that it gives sticks.

## Hitting creatures

Open numbers, not yet decided (`specification/TOOLS-AND-WEAPONS.md`):
- The damage of a hit with the hand, with any other item, and with each tool and sword, by kind (sword, axe, pickaxe, shovel, hoe, scissors) and by material.
- The reach for hitting and for breaking blocks (the same reach for both).
- The length of the short protection after damage.

## Wear

Open numbers, not yet decided (`specification/TOOLS-AND-WEAPONS.md`):
- How many uses each tool and sword lasts, by material, the iron scissors included. The fishing rod does not wear out (`specification/ITEMS.md`).

## Food

Open numbers, not yet decided (`specification/FOOD-AND-HUNGER.md`):
- How much raw beef, raw pork, raw chicken, raw mutton, cooked beef, cooked pork, cooked chicken, cooked mutton, fish, cooked fish, the boiled egg, potatoes, carrots and bread each fill the hunger bar. Each raw meat fills far less than its cooked form.
- The chance that eating raw pork, raw chicken, raw mutton or raw fish poisons the player (`specification/FOOD-AND-HUNGER.md`). Raw beef never poisons.
- How much damage poisoning does, and after how long it wears off (`specification/FOOD-AND-HUNGER.md`).
- How much hunger healing uses up for each step of health regained.
- The level of the hunger bar below which the player cannot run.

## Creatures

Open numbers, not yet decided (`specification/MOBS.md`):
- How often new friendly creatures appear in the world.
- How near a friendly creature must be to follow a player who holds wheat, and how long a creature that has bred waits before it can breed again.
- How many bones it takes to tame a wolf, or the chance that one bone tames it.
- The health of the wolf and the damage of its bite. The bite is one value on every difficulty.
- How often the hostile creatures (the gloomer, the murkling and the archer) drop bones, and how many.
- How much raw beef, raw pork and raw chicken the cow, the pig and the chicken drop, how much wool a sheep gives, killed or with scissors, and how much raw mutton a killed sheep drops.
- How many fish items a killed fish creature drops.
- How many of the creatures that appear in the wild are young.
- The light level below which hostile creatures, the archer included, appear (`specification/MOBS.md`, `specification/BLOCKS.md`).
- How long a sheep's wool takes to grow back after it is taken with scissors.
- How often a chicken lays an egg.
- How long a young creature takes to grow up.
- How far the archer shoots, how much its arrow hurts at each difficulty, its health, and how often it drops string and bones, and how many.
- How fast a creature's health comes back, and how long a creature's air lasts under water.
- How long a hostile creature in daylight in the open takes to fade, and how much the moment each one fades varies, so that they fade one after another and not all at once.
- How long an arrow that the archer shot stays in the world before it disappears, if the player does not pick it up.

## Fishing

Open numbers, not yet decided (`specification/ITEMS.md`):
- The chance that a fish bites while the hook lies in water, and the range within which the random wait before the bite falls.
- The length of the catch window after a fish bites, within which the player must pull the rod in to catch it.

## World names

- A new world's default name is a random string of 8 characters (2 to the power of 3). Each character is one of a to z, A to Z or 0 to 9. The player can keep it or change it.

## Saving

Open numbers, not yet decided (`specification/MENUS.md`, `specification/WORLD.md`):
- The auto-save intervals, in minutes, that the player can choose in the settings, and the interval a new player starts with.

## Crops

- Water wets tilled dirt up to 4 blocks away, as in the reference game.
- A crop on dry tilled dirt does not grow.
- High grass, when broken, drops 1 wheat seeds with a chance of 50 percent, and nothing otherwise.
- A grown potato crop gives 3 to 4 potatoes, and a grown carrot crop 3 to 4 carrots. Not a power of two, because the operator chose the range.
- A grown wheat crop, when harvested, gives 2 to 3 wheat seeds and 2 to 3 wheat. Not a power of two, because the operator chose the range.
- A crop takes 10 to 15 minutes to grow from planting to grown. This holds for potatoes, carrots and wheat. Not a power of two, because the operator chose the range.

Open numbers, not yet decided (`specification/BLOCKS.md`, `specification/WORLD.md`):
- The chance that a potato or carrot harvest gives 3 and the chance that it gives 4.
- The chances of each amount within the wheat harvest's ranges of wheat seeds and wheat.
- How the growth time of each crop falls within its range of 10 to 15 minutes.
- How often patches of potatoes and carrots are found in the world.

## Simulation distance

The simulation distance is the distance from the player within which a furnace keeps working while the player is away (`specification/BLOCKS.md`). The view distance is how far from the player the world is shown. The player sets both in the settings; they are performance settings (`specification/MENUS.md`).

- The simulation distances the player can choose: 9, 25, 49 and 81 chunks (see Chunks). Not powers of two: they are the odd squares from 3 by 3 to 9 by 9 chunks.
- A new player starts with a simulation distance of 25 chunks.
- The view distances the player can choose are the same: 9, 25, 49 and 81 chunks.

Open numbers, not yet decided:
- The view distance a new player starts with.

## Sleeping

- The sleep fade takes 10 seconds from start to finish: from the moment the screen starts to fade to black to the moment it is back in colour (`specification/PLAYER.md`). Not a power of two, because the operator chose it.

## Main menu: time of day

The example world behind the main menu takes its time of day from the system clock (`specification/MENUS.md`).

- Dawn is at 6 am.
- Noon is at 12 pm.
- Dusk is at 6 pm.
- Night is at 9 pm.

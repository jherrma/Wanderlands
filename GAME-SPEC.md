# Game spec: numbers and data

This file holds the numbers and data that the goal states in `specification/` refer to. The operator writes it, section by section. The goal states themselves never contain numbers (`specification/SPECIFICATION.md`).

## Convention: powers of two

Numbers follow the Minecraft tradition: sizes, counts and limits are powers of two where the game allows it. Where a value is not a power of two, its section says why.

## Status of values

Outside the recipe tables (Recipes: grids and counts, and Furnace), which have their own status words, a value marked:
- "operator" is confirmed by the operator;
- "template" is a public-reference value that the operator must still confirm. Template values keep the reference's number, even where it is not a power of two; the operator may change it on confirming;
- "reference" follows the reference game one to one and is decided. It keeps the reference's number, even where it is not a power of two;
- "open" is not yet decided.

Lines without a status mark keep the status their section states.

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

## Ids

`specification/BLOCKS.md`, `specification/ITEMS.md`; the id format is in `AGENTS.md` (`## This repository`, Block and item ids).

- The base game's namespace is `wanderlands`. Every block and item kind of the base game has an id of the form `wanderlands:name`. Status: operator.
- Tree type, facing, growth stage, wet tilled dirt and an open fence gate are states of one kind, never separate ids. Status: operator.

## Blocks: ids and states

The block kinds of the MVP (`specification/BLOCKS.md`). The name part of each id is proposed, not yet confirmed: status open, unless a row says otherwise. Every id is in the `wanderlands` namespace.

| Block | Id | States | Status |
|---|---|---|---|
| Air | `wanderlands:air` | none | open |
| Dirt | `wanderlands:dirt` | none | open |
| Grass block | `wanderlands:grass_block` | none | open |
| Tilled dirt | `wanderlands:tilled_dirt` | wet: yes or no | id open; one kind with a wet state: operator |
| Stone | `wanderlands:stone` | none | open |
| Cobblestone | `wanderlands:cobblestone` | none | open |
| Sand | `wanderlands:sand` | none | open |
| Gravel | `wanderlands:gravel` | none | open |
| Bedrock | `wanderlands:bedrock` | none | open |
| Coal ore | `wanderlands:coal_ore` | none | open |
| Copper ore | `wanderlands:copper_ore` | none | open |
| Iron ore | `wanderlands:iron_ore` | none | open |
| Gold ore | `wanderlands:gold_ore` | none | open |
| Diamond ore | `wanderlands:diamond_ore` | none | open |
| Log (oak wood, birch wood, beech wood, pine wood) | `wanderlands:log` | tree type: oak, birch, beech or pine | id open; one kind with a tree-type state: operator |
| Leaves (oak leaves, birch leaves, beech leaves, pine needles) | `wanderlands:leaves` | tree type | id open; one kind with a tree-type state: operator |
| Sapling | `wanderlands:sapling` | tree type | id open; one kind with a tree-type state: operator |
| Planks | `wanderlands:planks` | tree type | id open; one kind with a tree-type state: operator |
| Grass | `wanderlands:grass` | none | open |
| High grass | `wanderlands:high_grass` | none | open |
| Flowers | one id per flower kind (see Flowers) | none | open |
| Potato crop | `wanderlands:potato_crop` | growth stage | id open; one kind with a growth-stage state: operator; the number of stages is open |
| Carrot crop | `wanderlands:carrot_crop` | growth stage | as the potato crop |
| Wheat crop | `wanderlands:wheat_crop` | growth stage | as the potato crop |
| Water | `wanderlands:water` | level (see Water) | open |
| Lava | `wanderlands:lava` | level (see Lava) | open |
| Obsidian | `wanderlands:obsidian` | none | open: proposed, to confirm |
| Fire | `wanderlands:fire` | open: whether how long it has burned is a state | open |
| Workbench | `wanderlands:workbench` | none | open |
| Furnace | `wanderlands:furnace` | open: whether burning is a state | open |
| Torch | `wanderlands:torch` | open: whether the side it is set on is a state | open |
| Bed | `wanderlands:bed` | open: its direction and which of its two squares | open |
| Fence | `wanderlands:fence` | none; it joins to the blocks next to it | open |
| Fence gate | `wanderlands:fence_gate` | open: yes or no; its direction is open | id open; one kind with an open state: operator |
| Wooden stairs | `wanderlands:wooden_stairs` | tree type; facing | id open; one kind with a tree-type state and a facing state: operator |
| Stone stairs | `wanderlands:stone_stairs` | facing | id open; one kind with a facing state: operator |
| Glass block | `wanderlands:glass` | none | open: proposed, to confirm |
| Glass pane | `wanderlands:glass_pane` | open: whether holding water is a state; it joins to the blocks next to it | open: proposed, to confirm |

Items with a state (`specification/ITEMS.md`): the log, leaves, sapling, planks and wooden stairs items are each one item kind with a tree-type state. Status: operator. Every other MVP item has no state. The item ids are open.

Open questions:
- Does the item of a placeable block share the block's id, or have an id of its own?

## Recipes: planks

- One log of any tree type (oak wood, birch wood, beech wood or pine wood) gives 4 planks of its own tree type (2 to the power of 2).
- Every recipe that takes planks takes the fixed count given in Recipes: grids and counts below.

## Recipes: grids

- The inventory grid is 2 by 2 slots. Status: reference.
- The workbench grid is 3 by 3 slots. The dough recipe (three wheat in a row and one bucket of water) needs it, as does every recipe below whose grid is 3 by 3. Status: reference.
- Every 2 by 2 recipe also works in the 3 by 3 grid at the workbench. The 2 by 2 grid of the inventory cannot make a 3 by 3 recipe. Status: reference.
- A recipe whose pattern is smaller than the grid may be placed anywhere in the grid where it fits; only where its inputs lie relative to each other counts. Status: reference.
- Items left in a crafting grid when its screen closes go back into the player's inventory if there is room. Status: reference.
- What happens to those items when the inventory has no room. Status: open.

## Recipes: grids and counts

The recipes of `specification/RECIPES.md`, as data. A pattern is written row by row from the top, rows separated by "/", one letter per slot, "." for an empty slot. Letters: P planks (any tree type, may be mixed, except where a row says otherwise), S stick, C cobblestone, M the tool material, I iron ingot, W wool, T string, K coal or charcoal, G glass block.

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
| Wooden stairs | 3 by 3 | P.. / PP. / PPP (6 planks of one tree type; planks of different tree types mixed do not make stairs) | 4 wooden stairs of that tree type | reference; the stairs keep the tree type of their planks, as a tree-type state of the one wooden stairs kind: operator |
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
| Glass block | furnace | 1 sand | 1 glass block | operator |
| Glass pane | 3 by 3 | GGG / GGG (6 glass blocks) | 16 glass panes | operator (6 glass blocks give 16 panes); arrangement reference |
| Tilled dirt | none | no recipe: a hoe turns dirt or a grass block into tilled dirt | | operator |

Tool materials (M): wood is planks of any tree type, which may be mixed; stone is cobblestone; copper is copper ingot; iron is iron ingot; gold is gold ingot; diamond is diamond. The same pattern and counts hold for every material. Copper tools use the same pattern and counts as iron tools, with copper ingots in place of iron ingots.

Every furnace recipe, with its time, is in Furnace below.

## Furnace

`specification/RECIPES.md` (The furnace), `specification/BLOCKS.md` (Furnace). Times are given in seconds and in ticks: one tick lasts 0.05 second, so 20 ticks make 1 second (Breaking times). The times are not powers of two, because they are the reference game's times, kept one to one.

Status: "reference" means the value is the reference game's value, one to one. "Operator" means our own value, where the reference game has no such recipe or fuel; the row says how it differs. "Open" means not yet decided.

Speed:
- There is one kind of furnace, with one speed. Every furnace recipe takes 10 seconds (200 ticks), and one input gives one output. Status: reference.

Furnace recipes:

| Input (1) | Output (1) | Seconds | Ticks | Status |
|---|---|---|---|---|
| Raw iron | Iron ingot | 10 | 200 | reference |
| Raw gold | Gold ingot | 10 | 200 | reference |
| Raw copper | Copper ingot | 10 | 200 | reference |
| Iron ore | Iron ingot | 10 | 200 | reference |
| Gold ore | Gold ingot | 10 | 200 | reference |
| Copper ore | Copper ingot | 10 | 200 | reference |
| Sand | Glass block | 10 | 200 | reference |
| Cobblestone | Stone | 10 | 200 | reference |
| Log (any tree type) | Charcoal | 10 | 200 | reference; one log gives one charcoal, and planks, sticks and other wooden items give no charcoal |
| Raw beef | Cooked beef | 10 | 200 | reference |
| Raw pork | Cooked pork | 10 | 200 | reference |
| Raw chicken | Cooked chicken | 10 | 200 | reference |
| Raw mutton | Cooked mutton | 10 | 200 | reference |
| Fish | Cooked fish | 10 | 200 | reference |
| Potato | Baked potato | 10 | 200 | reference |
| Egg | Boiled egg | 10 | 200 | operator; the reference game does not cook eggs |
| Dough | Bread | 10 | 200 | operator; differs from the reference game, where bread is crafted from wheat and not baked |

Fuel: how long one fuel item burns, and how many items it smelts in that time. Items smelted is the burn time divided by 10 seconds; a fraction means the fuel item covers only part of one item's 10 seconds.

| Fuel | Seconds | Ticks | Items smelted | Status |
|---|---|---|---|---|
| Coal | 80 | 1600 | 8 | reference |
| Charcoal | 80 | 1600 | 8 | reference |
| Log (any tree type) | 15 | 300 | 1.5 | reference |
| Planks (any tree type) | 15 | 300 | 1.5 | reference |
| Wooden stairs (any tree type) | 15 | 300 | 1.5 | reference |
| Fence | 15 | 300 | 1.5 | reference |
| Fence gate | 15 | 300 | 1.5 | reference |
| Workbench | 15 | 300 | 1.5 | reference |
| Bed | 15 | 300 | 1.5 | operator; the reference game does not burn beds |
| Wood pickaxe, shovel, axe, hoe or sword | 10 | 200 | 1 | reference |
| Stick | 5 | 100 | 0.5 | reference |
| Sapling (any tree type) | 5 | 100 | 0.5 | reference |
| Wool | 5 | 100 | 0.5 | reference |
| Fishing rod | open | open | open | open (`specification/RECIPES.md`, Open questions) |

- A worn wood tool or sword burns as long as a new one. Status: reference.
- Stone, copper, iron, gold and diamond tools and swords are not fuel. Status: reference.

## Breaking times

The operator's chosen template, to be confirmed: the times follow the relative pattern of the reference game's rules, restated here as numbers. Not powers of two, because they are times in seconds taken from that pattern. The rules these times serve are in `specification/BLOCKS.md` (Breaking rules) and `specification/ITEMS.md` (Tools, Tool tiers).

How the numbers are made, as a goal state:
- Every block has a hardness: dirt 0.5, grass block 0.6, grass 0, leaves 0.2, logs 2, planks 2, wooden stairs 2, stone 1.5, sand 0.5, gravel 0.6, every ore 3, torch 0, workbench 2.5, furnace 3.5, cobblestone 2, sapling 0, glass block 0.3, glass pane 0.3, obsidian 50 (status: reference).
- A block that gives its drop to this tool takes 1.5 times its hardness in seconds with the hand. A block that gives no drop to this tool (stone, cobblestone, ore and obsidian by hand, an ore too hard for the pickaxe, or obsidian with any pickaxe but the diamond one) takes 5 times its hardness.
- A tool of the matching class divides that time by its speed: wood 2, stone and copper 4, iron 6, diamond 8, gold 12. Copper is as fast as stone. A tool of another class works like the hand.
- Glass is the one exception to the no-drop rule: the glass block and the glass pane give no drop to anything, yet take 1.5 times their hardness with the hand and with every tool. No tool class is faster on them. Status: operator.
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
| Glass block, glass pane | 0.45, no drop | 0.45, no drop | 0.45, no drop | 0.45, no drop | 0.45, no drop | 0.45, no drop | 0.45, no drop |
| Obsidian (reference) | 250.05, no drop | 125.05, no drop | 62.55, no drop | cannot mine | 41.7, no drop | 20.85, no drop | 9.4 |
| Bedrock, water, lava | cannot be broken | | | | | | |

Reading the table: the Wood to Diamond columns are the pickaxe, axe or shovel of that material for the block's class; a tool of another class (the hoe, the scissors and the sword included) takes the Hand time. The Copper column is the same as the Stone column, except in the obsidian row. No cell is left empty except for bedrock, water and lava, which are never broken. Wooden stairs break in the same time as planks. Stairs give their drop to the hand and to every tool, stone stairs included (`specification/BLOCKS.md`). The stone stairs row is open: their hardness, and so their times and which tool class is faster on them, are not yet decided. The glass row is confirmed by the operator; it takes the same time in every column. The obsidian row has status reference. Only the diamond pickaxe gives its drop; the hand and the wood, stone, iron and gold pickaxes break it with no drop, in the times shown. The Copper cell of that row says "cannot mine" and gives no time. The rule above gives the same 9.4 seconds for the diamond pickaxe (1.5 times 50 is 75, divided by 8 is 9.375, rounded up to 9.4), and the same 41.7 and 20.85 seconds for the iron and gold pickaxes. For the hand, wood and stone it gives 250, 125 and 62.5 seconds, 0.05 second less than the row (see the open questions). The table is for survival mode: in creative mode every breakable block breaks at once (`specification/GAME-MODES.md`).

Open questions:
- Should leaves be faster with some tool, as the axe or a special tool? The table gives every tool the hand time.
- Does cobblestone take 5 times its hardness by hand, like stone? The table says yes.
- The obsidian row's times for the hand, wood and stone (250.05, 125.05 and 62.55 seconds) are 0.05 second, one tick, longer than the rule above gives (250, 125 and 62.5 seconds). Which holds, the row or the rule?
- The copper pickaxe on obsidian: the table says "cannot mine" and gives no time, yet `specification/BLOCKS.md` says the hand and every tool other than the diamond pickaxe break obsidian with no drop, and the rule above, with copper as fast as stone, gives 62.5 seconds, no drop. The reference value for a copper pickaxe on obsidian is 50 seconds, which fits neither. Does a copper pickaxe break obsidian at all, and in what time?
- The hardness, and so the breaking times, of tilled dirt, high grass, flowers, the crops, the bed, the fence, the fence gate and stone stairs (`specification/BLOCKS.md`) are not yet decided.

## Blocks: shapes

- A block is 1 by 1 by 1 metre (`specification/WORLD.md`). Status: reference.
- The fence's collision is 1.5 blocks high; its model is 1 block high. Status: reference.
- A closed fence gate's collision is 1.5 blocks high, like the fence's.
- The bed's footprint is 2 by 1 squares; its model is 0.5 blocks high, and its collision fills the full block height of 1.

## Art style

The look of blocks, items and creatures (`specification/ORIGINALITY.md`). Status of every line: reference.

- One block is 16 pixels wide: a texture pixel on a block is 1/16 of a block.
- Every block texture is 16 by 16 pixels per face.
- Every item texture is 16 by 16 pixels.
- Models of blocks, creatures and the player are built from boxes (cubes and other right-angled boxes): the look is blocky.
- The width and height of every creature texture are multiples of 16 pixels.

## Light

The blocks that give light (`specification/BLOCKS.md`, Light; `specification/FIRE.md`; `specification/FLUIDS.md`).

- Light levels run from 0, dark, to 15, the brightest. Status: template, to confirm.

| Block | Light level | Status |
|---|---|---|
| Torch | 14 | template, to confirm |
| Fire | 15 | template, to confirm |
| Lava, still and flowing | 15 | reference |
| Furnace, while it burns | open | open |

## Fire

`specification/FIRE.md`, `specification/FLUIDS.md` (Lava and fire). Times are in seconds; one tick lasts 0.05 second (Breaking times).

Spreading and going out:
- Fire tries to spread, burn and age once every 1.5 to 2 seconds, at a random moment within that range. Status: template, to confirm.
- How long fire has burned is counted as its age, in steps from 0 to 15. At each try the age grows by one step with a chance of 1 in 3. Status: template, to confirm.
- Fire reaches empty places 1 block to each side (diagonals included), 1 block down and up to 4 blocks up. Status: template, to confirm.
- The spread chance for an empty place: the highest spread value among the flammable blocks next to that place, plus 40, divided by the fire's age plus 30. Difficulty plays no part: the chance is the same on every level (`specification/FIRE.md`). The place catches fire when a random whole number from 0 up to a base is at most that chance. The base is 100 within 1 block, and 200, 300 or 400 for places 2, 3 or 4 blocks up. Status: template, to confirm.
- Fire that has no flammable block next to it, or no solid block beneath it, and whose age is above 3, goes out at its next try. Fire with no solid block beneath it goes out even when a flammable block is next to it (`specification/FIRE.md`). Status: template, to confirm.
- Rain on fire, or on a place beside it, puts it out at each try with a chance of 20 percent plus 3 percent for each step of its age. Status: template, to confirm.

Flammability of each flammable block kind: the spread value says how readily fire spreads to it, the burn value how fast it burns down. Both are relative: a higher value is faster.

| Block | Spread value | Burn value | Status |
|---|---|---|---|
| Logs (every tree type) | 5 | 5 | template, to confirm |
| Planks (every tree type) | 5 | 20 | template, to confirm |
| Wooden stairs (every tree type) | 5 | 20 | template, to confirm |
| Fence | 5 | 20 | template, to confirm |
| Fence gate | 5 | 20 | template, to confirm |
| Leaves (every tree type) | 30 | 60 | template, to confirm |
| Saplings (every tree type) | open | open | open |
| Workbench | open | open | open |
| Bed | open | open | open |

Lava and fire:
- An empty place touching a flammable block can catch fire from lava when it lies 1 block above the lava and up to 1 block to the side, or 2 blocks above the lava and up to 2 blocks to the side. Status: template, to confirm.

Damage:
- Standing in fire: 1 point of damage every 0.5 seconds. Status: template, to confirm.
- Burning: 1 point of damage every second. Status: template, to confirm.
- Burning goes on for 8 seconds after the player or creature leaves the fire. Status: template, to confirm.

Open numbers, not yet decided:
- How a burn value turns into the time a block takes to burn down.
- How often lava tries to start a fire.

## Water

`specification/FLUIDS.md`. Times are in seconds and in ticks; one tick lasts 0.05 second (Breaking times). Not powers of two, because they follow the reference game one to one.

- Water spreads up to 7 blocks to the sides from the still water that feeds it, on flat ground. Status: reference.
- Water spreads one block every 5 ticks (0.25 seconds). Status: reference.
- Water levels: still water is level 0; flowing water is level 1 to 7, one level more for each block it has travelled from the still water; water that falls straight down is level 8. Status: reference.
- Downwards, water falls as far as it can, until a block stops it. Status: reference.

Open numbers, not yet decided:
- Whether flowing water between two or more still water blocks, above a solid block or above still water, turns into still water (`specification/FLUIDS.md`, Open questions). Status: open.

## Lava

`specification/FLUIDS.md` (Lava), `specification/FIRE.md`. Health is counted in points; the player has 20 (Player: health and healing). Not powers of two, because they follow the reference game one to one.

Spreading:
- Lava spreads up to 3 blocks to the sides from the still lava that feeds it, on flat ground. Status: reference.
- Lava spreads one block every 30 ticks (1.5 seconds). Status: reference.
- Lava levels: still lava is level 0; its level grows by 2 for each block it travels to the side (2, 4 and 6). Status: reference.
- Flowing lava never creates still lava. Status: reference.
- Light level: 15 (Light). Status: reference.

Damage:
- Lava hurts the player 4 points per hit, one hit every 0.5 seconds (10 ticks), while the player is in lava: 8 points per second. Creatures in lava take the same damage. Status: reference.
- Armour would reduce lava damage; the MVP has none (`proposals/ARMOUR.md`). Status: reference.
- After leaving lava, the player or creature goes on burning for about 15 seconds (300 ticks), taking 1 point every second. Water puts the burning out. Status: reference.

Movement:
- In lava the player moves at about half the speed to the sides, and at about 80 percent of the speed up and down. Status: reference.
- The player cannot run in lava. Status: reference.
- Each tick in lava halves the fall distance that counts for fall damage (Player: falls, air and drowning). Status: reference.

Open numbers, not yet decided:
- The amount by which armour reduces lava damage, once the game has armour.

## Glass

`specification/BLOCKS.md` (Glass), `specification/RECIPES.md`.

- One sand block turns into one glass block in the furnace in 10 seconds. It burns fuel as every other furnace recipe does. Status: operator.
- Six glass blocks give 16 glass panes at the workbench (Recipes: grids and counts). 16 is 2 to the power of 4; the input of 6 is not a power of two, because the operator chose it. Status: operator.
- The glass block and the glass pane break in 0.45 seconds with the hand and with every tool, and give no drop (Breaking times). Status: operator.
- The glass block and the glass pane give no light: light level 0 (Light). Light passes through both with no loss. Status: operator.
- How many sand blocks one fuel item turns into glass is the Items smelted value of that fuel (Furnace).

## Obsidian

`specification/BLOCKS.md` (Obsidian), `specification/FLUIDS.md` (Lava). The numbers are not powers of two, because they follow the reference game one to one.

- Hardness: 50 (Breaking times). Status: reference.
- Blast resistance: 1200. Explosions are not in the MVP, so blast resistance has no effect until they are. Status: reference.
- Obsidian gives no light: light level 0 (Light). It is opaque: light does not pass through it. Status: reference.
- Only the diamond pickaxe gives its drop, one obsidian, in 9.4 seconds; every other tool and the hand break it with no drop (Breaking times). Status: reference.
- It is not flammable, so it has no spread value and no burn value (Fire). Status: reference.

Open numbers, not yet decided:
- Whether and how much obsidian the world puts in place when it is made (`specification/WORLD.md`).

## Trees: leaves and saplings

Open numbers, not yet decided (`specification/BLOCKS.md`):
- The chance and the timing with which leaves decay when they are not connected to any log, and the greatest distance through other leaves at which leaves still count as connected to a log.
- The growth time of a sapling, and how much it varies from one sapling to the next.
- The chance that breaking leaves gives a sapling, and the chance that it gives sticks.

## Player: health and healing

- The player's maximum health is 20 points (10 hearts). Status: template.
- Healing while fed: 1 point every 4 seconds while the hunger bar is at 18 or more. Status: template.
- Fast healing: 1 point every 0.5 seconds while the hunger bar is full and saturation is left. Status: template.
- Each point healed costs 6.0 exhaustion. Every 4.0 exhaustion removes one saturation point, or one hunger point once saturation is empty: about 1.5 hunger points per health point. Status: template.
- Starving: when the hunger bar is empty, the player loses 1 point every 4 seconds. Status: template.
  - Peaceful: no starving (`specification/DIFFICULTY.md`). Status: operator.
  - Easy: starving stops at 10 health. Status: template.
  - Medium: starving stops at 1 health. Status: template.
  - Hard: starving never stops, and can kill. Status: template.

Open numbers, not yet decided:
- Saturation and exhaustion are template mechanics that `specification/FOOD-AND-HUNGER.md` does not yet state: the operator decides whether the game has them, or a simpler cost of hunger per point healed.
- How fast health comes back on peaceful, where it comes back without food (`specification/DIFFICULTY.md`).
- Whether the other levels differ in healing speed.

## Player: movement

- Walking: 4.317 blocks per second. Status: template.
- Running: 5.612 blocks per second. Status: template.
- Ducking: 1.295 blocks per second. Status: template.
- Jump height: about 1.25 blocks. Status: template.
- Step height: 0.6 blocks, kept as a reference only. The player does not step up a rise without stairs (`specification/PLAYER.md`). Status: template, reference only.
- Flying in creative mode: about 10.92 blocks per second. Status: template. This replaces the earlier value of 10.79.
- Running while flying in creative mode (W pressed twice quickly, as for running on the ground; `specification/CONTROLS.md`): 21.6 blocks per second. Status: template.
- Rising and sinking while flying in creative mode: 7.49 blocks per second. Status: template.

## Controller

`specification/CONTROLS.md` (Controller, Looking and aiming), `specification/MENUS.md` (Settings).

- Look turn speed for the right stick: its starting value and its range. Status: open.
- How far a stick may be off centre and still count as at rest (the dead zone). Status: open.
- Time window for pressing W twice quickly to run: 7 ticks (0.35 second). Status: template.
- Time window for pushing the left stick forwards twice quickly to run: whether it is the same as for W. Status: open.
- Time window for pressing space twice quickly to start or stop flying in creative mode. Status: open.
- Time window for pressing the bottom face button twice quickly to start or stop flying: whether it is the same as for space. Status: open.

## Player: falls, air and drowning

- A fall of up to 3 blocks does no damage. Status: template.
- Fall damage: 1 point for each block fallen beyond 3, rounded down. Status: template; the formula is not verified.
- Air lasts 15 seconds under water. Status: template.
- Once air runs out, drowning does 2 points of damage every second. Status: template.

Open numbers, not yet decided:
- How deep water must be to soften a fall (`specification/FLUIDS.md`).

## Reach

The reach for blocks and the reach for hitting creatures are two separate values (`specification/PLAYER.md`, `specification/TOOLS-AND-WEAPONS.md`).

- Reach for breaking and placing blocks: 4.5 blocks in survival mode, 5 in creative mode. Status: operator.
- Reach for hitting creatures: 3 blocks in survival mode, 5 in creative mode. Status: operator.

## Hitting creatures

Open numbers, not yet decided (`specification/TOOLS-AND-WEAPONS.md`):
- The damage of a hit with the hand, with any other item, and with each tool and sword, by kind (sword, axe, pickaxe, shovel, hoe, scissors) and by material.
- The length of the short protection after damage.

## Wear

Open numbers, not yet decided (`specification/TOOLS-AND-WEAPONS.md`):
- How many uses each tool and sword lasts, by material, the iron scissors included. The fishing rod does not wear out (`specification/ITEMS.md`).

## Food

- The hunger bar holds 20 points. Status: template.
- The player cannot run while the hunger bar is at 6 or below. Status: template.
- How much hunger healing uses up: see Player: health and healing.

How much each food fills the hunger bar, in hunger points (`specification/FOOD-AND-HUNGER.md`):

| Food | Hunger points | Status |
|---|---|---|
| Cooked beef | 8 | template |
| Cooked pork | 8 | template |
| Cooked chicken | 6 | template |
| Cooked mutton | 6 | template |
| Raw beef | 3 | template |
| Raw pork | 3 | template |
| Raw chicken | 2 | template |
| Raw mutton | 2 | template |
| Bread | 5 | template |
| Carrot | 3 | template |
| Cooked fish | 5 | template |
| Baked potato | 5 | template |
| Fish (raw) | open | open |
| Boiled egg | open | open |
| Potato (raw) | open | open |

Poisoning:
- Poisoning lasts 5 seconds and does 1 point of damage every 1.25 seconds. Status: template.
- Poisoning never lowers health below 1 point: poisoning cannot kill (`specification/FOOD-AND-HUNGER.md`). Status: operator.

Open numbers, not yet decided (`specification/FOOD-AND-HUNGER.md`):
- The chance that eating raw pork, raw chicken, raw mutton or raw fish poisons the player. Raw beef never poisons.
- How fast hunger falls over time, and how much each activity (running, jumping, swimming, breaking blocks, hitting) adds.

## Creatures

Open numbers, not yet decided (`specification/MOBS.md`):
- How often new friendly creatures appear in the world.
- How near a friendly creature must be to follow a player who holds wheat, and how long a creature that has bred waits before it can breed again.
- How many bones it takes to tame a wolf, or the chance that one bone tames it.
- The damage of the wolf's bite. The bite is one value on every difficulty.
- The health of the gloomer, the murkling, the archer and the fish (see Creatures: health).
- How often the hostile creatures (the gloomer, the murkling and the archer) drop bones, and how many.
- How much raw beef, raw pork and raw chicken the cow, the pig and the chicken drop, how much wool a sheep gives, killed or with scissors, and how much raw mutton a killed sheep drops.
- How many fish items a killed fish creature drops.
- How many of the creatures that appear in the wild are young.
- How long a sheep's wool takes to grow back after it is taken with scissors.
- How often a chicken lays an egg.
- How long a young creature takes to grow up.
- How far the archer shoots, how much its arrow hurts at each difficulty, and how often it drops string and bones, and how many.
- How fast a creature's health comes back, and how long a creature's air lasts under water.
- How much each hostile creature hurts the player at each difficulty, and how many hostile creatures may be near the player at each difficulty.
- How long a hostile creature in daylight in the open takes to fade, and how much the moment each one fades varies, so that they fade one after another and not all at once.
- How long an arrow that the archer shot stays in the world before it disappears, if the player does not pick it up.

## Creatures: health

Maximum health in points (`specification/MOBS.md`, `specification/TOOLS-AND-WEAPONS.md`):

| Creature | Health | Status |
|---|---|---|
| Cow | 10 | template |
| Pig | 10 | template |
| Sheep | 8 | template |
| Chicken | 4 | template |
| Wolf, wild | 8 | template |
| Wolf, tamed | 40 | template |
| Gloomer | open | open; our own creature, the operator sets it |
| Murkling | open | open; our own creature, the operator sets it |
| Archer | open | open |
| Fish | open | open |

## Creatures: appearing and vanishing

`specification/MOBS.md` (Where and when creatures appear, Where creatures vanish), `specification/BLOCKS.md` (Light), `specification/DIFFICULTY.md`. Distances are in blocks. Not powers of two, because they follow the reference game one to one.

Hostile creatures appear:
- Only where the light level is 7 or less. The light level of the place is the higher of its light from the sky and its light from blocks, and its light from blocks must be 0. Status: reference.
- Only on top of a solid full block with a full top: not on glass, leaves or any other block that does not fill its whole square. Status: reference.
- Never within 24 blocks of any player. Status: reference.
- Only within 128 blocks of a player. Status: reference.
- Never on peaceful (`specification/DIFFICULTY.md`). Status: operator.

Hostile creatures vanish:
- Far away: a hostile creature more than 128 blocks from every player vanishes at once. Status: reference.
- Left alone: a hostile creature with no player within 32 blocks for more than 30 seconds may vanish, with a chance of 1 in 800 at every tick (about 2.5 percent each second). Status: reference.
- Daylight: hostile creatures in daylight in the open fade one after another, with some randomness (`specification/MOBS.md`). The timing is open (Creatures). Status: operator.

## Creatures: sizes

Width and height of each creature and of the player, in blocks; one block is one metre (Blocks: shapes). The width is the same in both directions across the ground. Not powers of two, because they follow the reference game one to one.

| Creature | Width | Height | Young: width | Young: height | Status |
|---|---|---|---|---|---|
| Cow | 0.9 | 1.4 | 0.45 | 0.7 | reference |
| Pig | 0.9 | 0.9 | 0.45 | 0.45 | reference |
| Sheep | 0.9 | 1.3 | 0.45 | 0.65 | reference |
| Chicken | 0.4 | 0.7 | 0.3 | 0.4 | reference |
| Wolf | 0.6 | 0.85 | none | none | reference; the MVP has no young wolves |
| Archer | 0.6 | 1.99 | none | none | reference |
| Gloomer | open | open | none | none | open; our own creature, the operator sets it |
| Murkling | open | open | none | none | open; our own creature, the operator sets it |
| Fish | open | open | open | open | open |

The player:

| Pose | Width | Height | Status |
|---|---|---|---|
| Standing | 0.6 | 1.8 | reference |
| Ducking | 0.6 | 1.5 | reference |
| Swimming | 0.6 | 0.6 | reference |

## Fishing

Open numbers, not yet decided (`specification/ITEMS.md`):
- The chance that a fish bites while the hook lies in water, and the range within which the random wait before the bite falls.
- The length of the catch window after a fish bites, within which the player must pull the rod in to catch it.

## World names

- A new world's default name is a random string of 8 characters (2 to the power of 3). Each character is one of a to z, A to Z or 0 to 9. The player can keep it or change it.

## Saving

- A new player starts with an auto-save interval of 5 minutes. Status: template.

Open numbers, not yet decided (`specification/MENUS.md`, `specification/WORLD.md`):
- The auto-save intervals, in minutes, that the player can choose in the settings.

## Ore

Where each ore lies, and how large its veins are (`specification/WORLD.md`, `specification/BLOCKS.md`). The levels are the template's, whose world runs from level -64 to level 320; this world runs from level 0 to level 512 (World height), so how they map onto this world's levels is open.

| Ore | Levels | Largest vein | Status |
|---|---|---|---|
| Coal | 0 to 192, most common; 136 to 320, less common | 37 blocks | template |
| Iron | -24 to 56 and 80 to 384, most common; small veins at -64 to 72 | 13 blocks | template |
| Copper | -16 to 112 | 16 blocks | template |
| Gold | -64 to 32; in some biomes also 32 to 256 | 13 blocks | template |
| Diamond | -64 to 16, densest near the bottom | 5, 10 or 23 blocks, by vein size | template |

Open numbers, not yet decided:
- How the template levels map onto this world's levels 0 to 512.
- In which biomes, if any, gold also lies at the higher levels.

## Caves and ravines

`specification/WORLD.md` (Caves, Ravines).

- A ravine is 85 to 127 blocks long, usually under 15 blocks wide, and up to 62 blocks deep. It starts at a level from 10 to 72, in the template's levels (see Ore). Status: template.
- A cave tunnel is 85 to 112 blocks long, 2 to 38 blocks wide and 1 to 36 blocks high. Status: template.
- One cave in four has a main room. A main room is about 1 to 14 blocks high and 5 to 15 blocks across. Status: template.

Open numbers, not yet decided:
- How often caves and ravines occur.

## Flowers

Which flowers grow where (`specification/BLOCKS.md`, `specification/BIOMES.md`):
- Plains: dandelion, poppy, azure bluet, oxeye daisy and cornflower; tulips in rare patches. Status: template.
- Forest: dandelion, poppy and lily of the valley. Status: template.

These are real flower names. Once the operator confirms the kinds, they are recorded in `FEATURE-NAMES.md` (Terrain and resources). Which flowers grow in the other biomes is open.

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
- A new player starts with a view distance of 25 chunks. Status: operator.

## Sleeping

- The sleep fade takes 10 seconds from start to finish: from the moment the screen starts to fade to black to the moment it is back in colour (`specification/PLAYER.md`). Not a power of two, because the operator chose it.

## Main menu: time of day

The example world behind the main menu takes its time of day from the system clock (`specification/MENUS.md`).

- Dawn is at 6 am.
- Noon is at 12 pm.
- Dusk is at 6 pm.
- Night is at 9 pm.

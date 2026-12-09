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

- One log of any tree type (oak wood, birch wood, beech wood or pine wood) gives 4 planks of its own tree type (2 to the power of 2).

Open questions:
- Does a recipe that asks for planks use a fixed count, or can it take any count of planks (`specification/RECIPES.md`)?

## Recipes: grids

Operator answers, third round (`specification/RECIPES.md`):
- The inventory grid is 2 by 2 slots.
- The workbench grid is 3 by 3 slots. The dough recipe (three wheat in a row and one bucket of water) needs it.

## Recipes: scissors

- Scissors take 2 iron ingots, in the 2 by 2 inventory grid (operator answer, third round; `specification/RECIPES.md`). The arrangement is an open question there.

## Recipes: fishing rod, fence and fence gate

Fence, to be confirmed (operator answer, fifth round: the fence recipe follows the reference game's fence recipe; `specification/RECIPES.md`):
- The fence is made at the workbench, in the 3 by 3 grid, from 4 planks and 2 sticks: two rows of plank, stick, plank, with the sticks in the middle column. The planks may be of any tree type and may be mixed.
- One recipe gives 3 fences. Not a power of two: the operator chose to follow the reference game's fence recipe.
- There is one fence item and one fence gate item, whatever the wood.

Fence gate, to be confirmed (operator answer, sixth round: the fence gate's inputs and arrangement are like the fence gate recipe in Minecraft; `specification/RECIPES.md`):
- The fence gate is made at the workbench, in the 3 by 3 grid, from 4 sticks and 2 planks: two rows of stick, plank, stick, with the planks in the middle column. The planks may be of any tree type and may be mixed.
- How many fence gates one recipe gives: to be confirmed by the operator (the reference game's recipe gives 1).

Open numbers, not yet decided (`specification/RECIPES.md`):
- How many sticks and how much string the fishing rod takes.

## Breaking times

The operator's chosen template, to be confirmed: the times follow the relative pattern of the reference game's rules, restated here as numbers. Not powers of two, because they are times in seconds taken from that pattern. The rules these times serve are in `specification/BLOCKS.md` (Breaking rules) and `specification/ITEMS.md` (Tools, Tool tiers).

How the numbers are made, as a goal state:
- Every block has a hardness: dirt 0.5, grass block 0.6, grass 0, leaves 0.2, logs 2, planks 2, stone 1.5, sand 0.5, gravel 0.6, every ore 3, torch 0, workbench 2.5, furnace 3.5, cobblestone 2, sapling 0.
- A block that gives its drop to this tool takes 1.5 times its hardness in seconds with the hand. A block that gives no drop to this tool (stone, cobblestone and ore by hand, or an ore too hard for the pickaxe) takes 5 times its hardness.
- A tool of the matching class divides that time by its speed: wood 2, stone and copper 4, iron 6, diamond 8, gold 12. Copper is as fast as stone. A tool of another class works like the hand.
- Times are in seconds, rounded up to the next 0.05 second. A block of hardness 0 breaks at once.

Time in seconds, with the hand and with the matching tool class of each material (pickaxe for stone, cobblestone, ore and furnace; axe for logs, planks and the workbench; shovel for dirt, grass block, sand and gravel). A time marked "no drop" breaks the block but gives nothing.

| Block | Hand | Wood | Stone | Copper | Iron | Gold | Diamond |
|---|---|---|---|---|---|---|---|
| Dirt, sand | 0.75 | 0.4 | 0.2 | 0.2 | 0.15 | 0.1 | 0.1 |
| Grass block, gravel | 0.9 | 0.45 | 0.25 | 0.25 | 0.15 | 0.1 | 0.15 |
| Grass, sapling, torch | at once | at once | at once | at once | at once | at once | at once |
| Leaves (every tree type) | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 | 0.3 |
| Log, planks (every tree type) | 3 | 1.5 | 0.75 | 0.75 | 0.5 | 0.25 | 0.4 |
| Workbench | 3.75 | 1.9 | 0.95 | 0.95 | 0.65 | 0.35 | 0.5 |
| Furnace | 5.25 | 2.65 | 1.35 | 1.35 | 0.9 | 0.45 | 0.7 |
| Stone | 7.5, no drop | 1.15 | 0.6 | 0.6 | 0.4 | 0.2 | 0.3 |
| Cobblestone | 10, no drop | 1.5 | 0.75 | 0.75 | 0.5 | 0.25 | 0.4 |
| Coal ore, copper ore, iron ore | 15, no drop | 2.25 | 1.15 | 1.15 | 0.75 | 0.4 | 0.6 |
| Gold ore, diamond ore | 15, no drop | 7.5, no drop | 3.75, no drop | 3.75, no drop | 0.75 | 0.4 | 0.6 |
| Bedrock, water | cannot be broken | | | | | | |

Reading the table: the Wood to Diamond columns are the pickaxe, axe or shovel of that material for the block's class; a tool of another class (the hoe, the scissors and the sword included) takes the Hand time. The Copper column is the same as the Stone column. No cell is left empty except for bedrock and water, which are never broken. The table is for survival mode: in creative mode every breakable block breaks at once (`specification/GAME-MODES.md`).

Open questions:
- Does rounding up to 0.05 second match the game's tick rate, which is not yet decided?
- Should leaves be faster with some tool, as the axe or a special tool? The table gives every tool the hand time.
- Does cobblestone take 5 times its hardness by hand, like stone? The table says yes.
- The hardness, and so the breaking times, of tilled dirt, high grass, flowers, the crops, the bed, the fence and the fence gate (`specification/BLOCKS.md`) are not yet decided.

## Blocks: shapes

- The fence's collision is 1.5 blocks high; its model is 1 block high (operator answer, third round; `specification/BLOCKS.md`). Not a power of two: the operator chose it so that a fence cannot be jumped over.
- Open number, not yet decided: how high a closed fence gate's collision reaches. It cannot be jumped over, like a fence (operator answer, sixth round; `specification/BLOCKS.md`); whether it is the fence's 1.5 blocks is not yet decided.
- The bed's footprint is 2 by 1 squares; its model is 0.5 blocks high, and its collision fills the full block height of 1 (operator answer, third round; `specification/BLOCKS.md`).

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
- How much dough one dough recipe gives, and how much bread one dough gives (`specification/RECIPES.md`).

## Creatures

Open numbers, not yet decided (`specification/MOBS.md`):
- How often new friendly creatures appear in the world.
- How near a friendly creature must be to follow a player who holds wheat, and how long a creature that has bred waits before it can breed again.
- How many bones it takes to tame a wolf, or the chance that one bone tames it.
- The health of the wolf and the damage of its bite. The bite is one value on every difficulty (operator answer, sixth round; `specification/MOBS.md`).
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

## Recipes: bonemeal

- One bone gives 1 bonemeal, in any grid (operator answer, third round; `specification/RECIPES.md`).

## World names

- A new world's default name is a random string of 8 characters (2 to the power of 3). Each character is one of a to z, A to Z or 0 to 9 (operator answer, sixth round; `specification/MENUS.md`). The player can keep it or change it.

## Saving

Open numbers, not yet decided (`specification/MENUS.md`, `specification/WORLD.md`):
- The auto-save intervals, in minutes, that the player can choose in the settings, and the interval a new player starts with.

## Crops

Open numbers, not yet decided (`specification/BLOCKS.md`):
- The growth time of potatoes, carrots and wheat, and how much they give when harvested.

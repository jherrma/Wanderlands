# Recipes

This file states what recipes are and how the player finds and uses them, in the MVP: simple recipes, the workbench and the furnace. It is part of the MVP (`SPECIFICATION.md`). The recipes themselves are data in `GAME-SPEC.md`, which the operator writes.

## What a recipe is

- A recipe turns a set of input items into one or more output items.
- Some recipes need the inputs in a fixed arrangement. Others accept the inputs in any arrangement.
- Every recipe is data. Adding or changing a recipe never needs a change to the game's rules.

## Crafting

- The player can craft small recipes at any time from a small grid in the inventory, for example planks from a log, sticks from planks and the workbench itself.
- Larger recipes, such as the tools and swords of `ITEMS.md`, need the workbench, a block the player places and uses (`BLOCKS.md`). Its grid is larger. The sizes of both grids are data in `GAME-SPEC.md` (Recipes: grids).
- When the inputs match a recipe, the player sees the output before taking it. Taking the output uses up the inputs, except where a recipe below says that an input is left behind.

## The MVP recipes

These are goals; the exact recipes and amounts are data in `GAME-SPEC.md`.

### Made in the inventory grid

- Planks from a log, for each tree type: oak wood gives oak planks, birch wood birch planks, beech wood beech planks and pine wood pine planks. A log always gives planks of its own tree type.
- Sticks from planks of any tree type. The sticks are the same item whatever the planks were (`ITEMS.md`).
- The workbench from planks of any tree type.
- Scissors from iron ingots (see Scissors below).
- Bonemeal from a single bone (see Bonemeal below).
- Wherever a recipe asks for planks, the planks of any tree type are accepted, and one recipe may mix planks of different tree types, for example a workbench from birch and pine planks (`ITEMS.md`).

### Made at the workbench

Every pickaxe, shovel, axe, hoe and sword is made at the workbench; none of them can be made in the small grid. The scissors are the exception among the tools: they are made in the inventory grid (see Scissors below). Where the fishing rod is made is an open question below.

- Wood pickaxe, shovel, axe and hoe: from planks of any tree type and sticks. The result is the same wood tool whatever the tree type (`ITEMS.md`).
- Stone pickaxe, shovel, axe and hoe: from cobblestone and sticks.
- Copper pickaxe, shovel, axe and hoe: from copper ingots and sticks.
- Iron pickaxe, shovel, axe and hoe: from iron ingots and sticks.
- Gold pickaxe, shovel, axe and hoe: from gold ingots and sticks.
- Diamond pickaxe, shovel, axe and hoe: from diamonds and sticks.
- In each case the head of the tool is the material, and the handle is sticks. The pickaxe, shovel, axe and hoe differ by the arrangement of the head.

### Weapons

- Wood, stone, copper, iron, gold and diamond sword: from planks, cobblestone, copper ingots, iron ingots, gold ingots or diamonds, and a stick. The blade is the material and the grip is a stick, in an arrangement that differs from every tool (`ITEMS.md`, `TOOLS-AND-WEAPONS.md`).
- The ingots for the copper, iron and gold tools and swords come from the furnace (see The furnace below).

### Stations

- The furnace from cobblestone, made at the workbench (`BLOCKS.md`).

### Fence

- Fence from sticks and planks of any tree type, made at the workbench (`BLOCKS.md`, `ITEMS.md`). The planks may be of any tree type and may be mixed; the result is always the same fence. The arrangement, and how many sticks, planks and fences the recipe takes and gives, are in `GAME-SPEC.md` (Recipes: fishing rod, fence and fence gate), to be confirmed.

### Fence gate

- The fence gate is crafted (`BLOCKS.md`, `ITEMS.md`). It is made of wood, so it burns as fuel (see The furnace below). There is one fence gate, whatever wood it is made from.
- Its recipe follows the reference game's fence gate recipe: it is made from sticks and planks of any tree type at the workbench, in that recipe's fixed arrangement. The planks may be of any tree type and may be mixed; the result is always the same fence gate. The arrangement, and how many sticks, planks and fence gates the recipe takes and gives, are in `GAME-SPEC.md` (Recipes: fishing rod, fence and fence gate), to be confirmed.

### Scissors

- Scissors from iron ingots, made in the inventory grid (`ITEMS.md`). How many ingots it takes is in `GAME-SPEC.md` (Recipes: scissors). The arrangement of the ingots is an open question below.

### Fishing rod

- Fishing rod from sticks and string (`ITEMS.md`). It is crafted. Which grid it needs, the arrangement, and how many sticks and string it takes are an open question below.

### Bed

- Bed from planks of any tree type and wool, made at the workbench (`BLOCKS.md`, `ITEMS.md`). The arrangement and the amounts are an open question below.

### Bonemeal

- Bonemeal is crafted from a bone (`ITEMS.md`): a single bone placed alone in a crafting grid gives bonemeal. The recipe works in any grid, the inventory grid and the workbench alike, and the bone may lie in any slot. How much bonemeal one bone gives is in `GAME-SPEC.md` (Recipes: bonemeal).

### Containers

- Wood bucket: from planks of any tree type, made at the workbench.
- Iron bucket: from iron ingots, made at the workbench.

### Torch

- Torch from coal and a stick, or from charcoal and a stick. Both recipes exist and give the same torch. It can be made in the inventory grid.

### Food

- **Dough.** Made at the workbench, in its larger grid. Three wheat placed in a row next to each other, and one bucket of water in any other slot of the grid, give dough, not bread. The bucket is not used up: it is left empty on the input side of the grid. The dough is baked into bread in the furnace.
- **Bread.** Dough baked in the furnace gives bread (see The furnace below).
- **Cooked beef, cooked pork, cooked chicken and cooked mutton.** Raw beef, raw pork, raw chicken and raw mutton cooked in the furnace give cooked beef, cooked pork, cooked chicken and cooked mutton (see The furnace below, and `FOOD-AND-HUNGER.md`). The raw meats are hunted, not crafted (`MOBS.md`).
- **Cooked fish.** Fish cooked in the furnace gives cooked fish (see The furnace below). The fish is caught with the fishing rod, not crafted (`ITEMS.md`).
- **Boiled egg.** An egg cooked in the furnace gives a boiled egg (see The furnace below). Eggs are laid by chickens, not crafted (`MOBS.md`).

### Other

- Other block recipes that the MVP needs for building, if any.

## The furnace

Smelting, baking and cooking are in the MVP. They happen in the furnace (`BLOCKS.md`). origin: reference.

- **How it works.** The furnace has exactly one input slot, one fuel slot and one output slot. The player puts an input in the input slot and fuel in the fuel slot. The furnace burns the fuel and, after a while, turns the input into its output, which appears in the output slot. The player takes the output from there. The furnace screen shows a progress indicator for how far the current burn has got. If the player takes an item out of the furnace before its burn is complete, the progress of that burn is discarded. When the furnace is broken, the items in it are dropped (`BLOCKS.md`).
- **Fuel.** The furnace burns every burnable item as fuel. Burnable items are coal, charcoal, and every item made from wood or from coal: logs, planks, sticks, saplings, fences, fence gates, wooden tools and swords, the fishing rod, and the bed. The fuel slot takes a whole stack of fuel. Fuel is used up as it burns, so a burned tool is gone. When fuel runs out, the work stops until the player adds more; the input is not lost. Items that are not burnable, such as stone or ingots, are not accepted as fuel. How long each fuel burns is a number for `GAME-SPEC.md`.
- **The furnace recipes.** The furnace makes charcoal, ingots and bread, cooks meat and fish, and boils eggs:
  - Raw copper to a copper ingot.
  - Raw iron to an iron ingot.
  - Raw gold to a gold ingot.
  - A log of any tree type to charcoal. The charcoal is the same item whatever the tree type.
  - Dough to bread.
  - Raw beef to cooked beef, raw pork to cooked pork, raw chicken to cooked chicken, and raw mutton to cooked mutton (`FOOD-AND-HUNGER.md`).
  - Fish to cooked fish.
  - A raw egg to a boiled egg.
  - Whether it cooks other foods is an open question in `FOOD-AND-HUNGER.md`.
- **Rules.** An input that has no furnace recipe does not start the furnace. The output slot holds one stack of one kind of item: each new result of the same kind joins the stack, up to the stack limit of that item (`ITEMS.md`). While the output slot holds a different item than the next result, or a full stack, the furnace waits. How long each recipe takes and how long each fuel burns are data in `GAME-SPEC.md`.
- Furnace recipes are data, like every other recipe.

## Rules

- A recipe the player does not have the items for cannot be crafted.
- The result of crafting is the same for every player.

## Not in the MVP

Station cooking, hand-mixed dishes beyond dough, preserving, compost and soil recipes, a recipe list with unlocking, and the Meowlands-derived recipes are in `proposals/FOOD-AND-MEOWLANDS-FEATURES.md`.

## Open questions

- Does the MVP have a recipe list the player can open, or does the player find recipes by trying? (The item list next to the inventory shows every item, `ITEMS.md`; whether it also shows recipes is not decided.)
- How many torches does one recipe make? (A number for `GAME-SPEC.md`.) Does the charcoal recipe make as many as the coal recipe?
- Can stone tools also be made from stone in the world other than cobblestone, or only from cobblestone?
- Does the furnace take more than one input at a time, working through a stack, or one item per use?
- How many dough does one recipe make, and how many bread does one dough give? (Numbers for `GAME-SPEC.md`.)
- In which arrangement do the two iron ingots of the scissors lie in the inventory grid?
- In which arrangement do the planks and wool of the bed lie, and how many of each are needed?
- In which grid is the fishing rod made, in which arrangement, and how many sticks and string does it take?

## Sources

- Operator brief, 2026-12-09, and the MVP decision of the operator (simple recipes and the workbench).
- Operator decision, 2026-12-09: tools and weapons are part of the MVP (the sword recipes added here).
- Operator decision, 2026-12-09: birch, beech and pine are in the MVP, each with its own log and planks.
- Operator decision, 2026-12-09: a furnace is in the MVP; smelting ore into ingots and burning wood into charcoal are in the MVP; torches are made from coal or from charcoal (both).
- Operator answers, 2026-12-09 (open questions): one recipe may mix planks of different tree types; the hoe in six materials; the wood and iron buckets are crafted at the workbench; three wheat in a row and a bucket of water give dough, and the bucket is left empty; the furnace bakes dough into bread and cooks food; its fuel slot takes a whole stack and its output stacks; cobblestone.
- Operator answers, 2026-12-09 (second round): the furnace cooks raw meat into cooked meat; bonemeal is crafted from bones; scissors from iron ingots and the bed from planks and wool, both at the workbench.
- Operator answers, 2026-12-09 (third round): scissors from two iron ingots in the 2 by 2 grid; dough (given as the bread recipe) from three wheat in a row and a bucket of water at the workbench in the 3 by 3 grid; bonemeal from a single bone in any grid; the bed burns as fuel; the fishing rod from sticks and string; the fence from sticks and planks at the workbench; the furnace cooks raw beef, raw pork and raw chicken and boils eggs.
- Operator answers, 2026-12-09 (fourth round): three wheat in a row and a bucket of water give dough, confirmed; raw mutton and fish are cooked in the furnace; the fishing rod, fences and fence gates burn as fuel; fence gates exist (their recipe is not yet given).
- Operator answers, 2026-12-09 (fifth round): the fence is made from sticks and planks like the reference game's fence recipe; there is one fence and one fence gate, whatever the wood; a raw egg in the furnace becomes a boiled egg.
- Operator answer, 2026-12-09 (sixth round): the fence gate's inputs and arrangement are like the fence gate recipe in Minecraft (the Minecraft-style recipe); the amounts are in `GAME-SPEC.md`, to be confirmed.
- The furnace recipe (cobblestone, at the workbench), and the bucket materials (planks for the wood bucket, iron ingots for the iron bucket): spec writer's choice.
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

# Recipes

This file states what recipes are and how the player finds and uses them, in the MVP: simple recipes, the workbench and the furnace. It is part of the MVP (`SPECIFICATION.md`). The recipes themselves are data in `GAME-SPEC.md`, which the operator writes.

## What a recipe is

- A recipe turns a set of input items into one or more output items.
- Some recipes need the inputs in a fixed arrangement. Others accept the inputs in any arrangement.
- Every recipe is data. Adding or changing a recipe never needs a change to the game's rules.

## Crafting

- The player can craft small recipes at any time from a small grid in the inventory, for example planks from a log, sticks from planks and the workbench itself.
- Larger recipes, such as the tools and swords of `ITEMS.md`, need the workbench, a block the player places and uses (`BLOCKS.md`). Its grid is larger.
- When the inputs match a recipe, the player sees the output before taking it. Taking the output uses up the inputs, except where a recipe below says that an input is left behind.

## The MVP recipes

These are goals; the exact recipes and amounts are data in `GAME-SPEC.md`.

### Made in the inventory grid

- Planks from a log, for each tree type: oak wood gives oak planks, birch wood birch planks, beech wood beech planks and pine wood pine planks. A log always gives planks of its own tree type.
- Sticks from planks of any tree type. The sticks are the same item whatever the planks were (`ITEMS.md`).
- The workbench from planks of any tree type.
- Wherever a recipe asks for planks, the planks of any tree type are accepted, and one recipe may mix planks of different tree types, for example a workbench from birch and pine planks (`ITEMS.md`).

### Made at the workbench

Every tool and every sword is made at the workbench; none can be made in the small grid.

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

### Scissors

- Scissors from iron ingots, made at the workbench (`ITEMS.md`). The arrangement of the ingots is an open question below.

### Bed

- Bed from planks of any tree type and wool, made at the workbench (`BLOCKS.md`, `ITEMS.md`). The arrangement and the amounts are an open question below.

### Bonemeal

- Bonemeal is crafted from bones (`ITEMS.md`). Which grid the recipe needs, and how much bonemeal one bone gives, are open questions below.

### Containers

- Wood bucket: from planks of any tree type, made at the workbench.
- Iron bucket: from iron ingots, made at the workbench.

### Torch

- Torch from coal and a stick, or from charcoal and a stick. Both recipes exist and give the same torch. It can be made in the inventory grid.

### Food

- **Dough.** Three wheat placed in a row next to each other, and a bucket of water, give dough. The bucket is not used up: it is left empty on the input side of the grid. Which grid the recipe needs is an open question below.
- **Bread.** Dough baked in the furnace gives bread (see The furnace below).
- **Cooked meat.** Raw meat cooked in the furnace gives cooked meat (see The furnace below, and `FOOD-AND-HUNGER.md`). Raw meat is hunted, not crafted (`MOBS.md`).

### Other

- Other block recipes that the MVP needs for building, if any.

## The furnace

Smelting, baking and cooking are in the MVP. They happen in the furnace (`BLOCKS.md`). origin: reference.

- **How it works.** The furnace has exactly one input slot, one fuel slot and one output slot. The player puts an input in the input slot and fuel in the fuel slot. The furnace burns the fuel and, after a while, turns the input into its output, which appears in the output slot. The player takes the output from there. The furnace screen shows a progress indicator for how far the current burn has got. If the player takes an item out of the furnace before its burn is complete, the progress of that burn is discarded. When the furnace is broken, the items in it are dropped (`BLOCKS.md`).
- **Fuel.** The furnace burns every burnable item as fuel. Burnable items are coal, charcoal, and every item made from wood or from coal: logs, planks, sticks, saplings, and wooden tools and swords. The fuel slot takes a whole stack of fuel. Fuel is used up as it burns, so a burned tool is gone. When fuel runs out, the work stops until the player adds more; the input is not lost. Items that are not burnable, such as stone or ingots, are not accepted as fuel. How long each fuel burns is a number for `GAME-SPEC.md`.
- **The furnace recipes.** The furnace makes charcoal, ingots and bread, and cooks food:
  - Raw copper to a copper ingot.
  - Raw iron to an iron ingot.
  - Raw gold to a gold ingot.
  - A log of any tree type to charcoal. The charcoal is the same item whatever the tree type.
  - Dough to bread.
  - Raw meat to cooked meat (`FOOD-AND-HUNGER.md`). Whether it cooks other foods is an open question there.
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
- Can dough be made in the inventory grid, or only at the workbench?
- How many dough does one recipe make, and how many bread does one dough give? (Numbers for `GAME-SPEC.md`.)
- In which arrangement do the iron ingots of the scissors lie, and how many are needed?
- In which arrangement do the planks and wool of the bed lie, and how many of each are needed?
- Can bonemeal be made in the inventory grid, or only at the workbench? How much bonemeal does one bone give? (A number for `GAME-SPEC.md`.)
- Is the bed burnable as fuel, since it is made partly from wood?

## Sources

- Operator brief, 2026-12-09, and the MVP decision of the operator (simple recipes and the workbench).
- Operator decision, 2026-12-09: tools and weapons are part of the MVP (the sword recipes added here).
- Operator decision, 2026-12-09: birch, beech and pine are in the MVP, each with its own log and planks.
- Operator decision, 2026-12-09: a furnace is in the MVP; smelting ore into ingots and burning wood into charcoal are in the MVP; torches are made from coal or from charcoal (both).
- Operator answers, 2026-12-09 (open questions): one recipe may mix planks of different tree types; the hoe in six materials; the wood and iron buckets are crafted at the workbench; three wheat in a row and a bucket of water give dough, and the bucket is left empty; the furnace bakes dough into bread and cooks food; its fuel slot takes a whole stack and its output stacks; cobblestone.
- Operator answers, 2026-12-09 (second round): the furnace cooks raw meat into cooked meat; bonemeal is crafted from bones; scissors from iron ingots and the bed from planks and wool, both at the workbench.
- The furnace recipe (cobblestone, at the workbench), and the bucket materials (planks for the wood bucket, iron ingots for the iron bucket): spec writer's choice.
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

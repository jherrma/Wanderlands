# Recipes

This file states what recipes are and how the player finds and uses them, in the MVP: simple recipes, the workbench and the furnace. It is part of the MVP (`SPECIFICATION.md`). The recipes themselves are data in `game-mechanics/RECIPES.md` and `game-mechanics/FURNACE.md`, which the operator writes.

## What a recipe is

- A recipe turns a set of input items into exactly one output: one item kind, in the count the recipe gives. An input may leave an item behind in the grid, such as the empty bucket of the dough recipe (see Food below); an item left behind is not an output, and it is never lost.
- Each recipe has an id of its own, in the form for recipe ids of `game-mechanics/BLOCKS.md` (Ids), so that it can be named.
- Some recipes need the inputs in a fixed arrangement. Others accept the inputs in any arrangement.
- A fixed arrangement is also accepted mirrored, left to right, wherever the mirror image differs from it: for example an axe or a hoe with its head on the other side, or stairs that rise the other way. The mirrored arrangement gives the same output as the original.
- Every recipe is data. Adding or changing a recipe never needs a change to the game's rules.
- A recipe names its inputs and outputs by the full id of each item kind (`ITEMS.md`). An output may also give a state, such as the tree type of the planks a log gives.
- **Tree types in recipes.** Recipes do not tell tree types apart: the tree type of planks is only their look. Wherever a recipe takes planks, it takes the planks of every tree type, and the planks in one grid may be of different tree types, for example a workbench from birch and pine planks. What is made from planks has no tree type and is the same item whatever planks made it: sticks, the workbench, the chest, the fence, the fence gate, the wooden door, the bed, the wood bucket and the wood tools and sword. A recipe never asks for the planks of one particular tree type. There is one exception, wooden stairs: they keep the tree type of their planks, so their recipe takes planks of one tree type, and gives the wooden stairs of that tree type; planks of different tree types in one grid make no stairs. A log gives planks of its own tree type. This rule holds for every recipe, a mod's recipes included.

## Crafting

- The player can craft small recipes at any time from a small grid in the inventory, for example planks from a log, sticks from planks and the workbench itself.
- Larger recipes, such as the pickaxes, shovels, axes, hoes and swords of `ITEMS.md`, need the workbench, a block the player places and uses (`BLOCKS.md`). Its grid is larger. The sizes of both grids are data in `game-mechanics/RECIPES.md` (Recipes: grids).
- A recipe made for the small grid also works in the workbench's larger grid. The inventory grid cannot make a recipe that needs the larger grid.
- A recipe with a fixed arrangement may be placed anywhere in the grid where it fits: what counts is where the inputs lie relative to each other, not in which slots. The empty slots around it do not matter. Its mirrored arrangement is accepted in the same way (see What a recipe is).
- When the inputs match a recipe, the player sees the output before taking it. Taking the output uses up the inputs, except where a recipe below says that an input is left behind, and except while output is left in the output slot (see below). In creative mode crafting uses up no input: each item stays in the grid as it is, a bucket of water included (`GAME-MODES.md`).
- In every crafting grid, the inventory grid and the workbench grid alike, a grid that holds a recipe's inputs and any other item as well makes nothing: the output slot stays empty, except while output is left in it (see below). Only the empty slots around a recipe's pattern do not matter.
- One craft uses exactly the inputs the recipe names, in the counts of `game-mechanics/RECIPES.md` (Recipes: grids and counts): one item from each slot the pattern uses. The rest of a stack in a slot stays in the grid, and the output is shown again while the inputs still match, except while output is left in the output slot (see below). For example, with a stack of logs in one slot, one craft of planks leaves the rest of the stack in the grid, and the output is shown again.
- The player takes the output with a click on the output slot. A left click takes the whole output onto the pointer, as a left click on any other slot takes its whole stack (`ITEMS.md`, The inventory screen). When the pointer already carries the same item kind in the same state, the output joins that stack. When the pointer carries another item, or the whole output would take its stack above the stack limit, the left click does nothing: nothing is made and nothing moves. A click of any other mouse button takes the output into the player's inventory, onto stacks of the same item kind in the same state first, then into empty slots. Each take is one craft, except a take from output left in the output slot (see below): the player can take again and again while the inputs last.
- When the player closes the inventory or the workbench screen, the items left in its crafting grid go back into the player's inventory, if there is room for them. Items for which there is no room are dropped into the world.
- When a click of a mouse button other than the left one finds room in the inventory for only part of the output, the craft is made and its inputs are used. The part that fits goes into the inventory, onto stacks first as described above, and the rest stays in the output slot. While output is left in the output slot, a click takes only from it and crafts nothing; once the slot is empty, the next click crafts again.
- While output is left in the output slot, the slot keeps showing it until the player has taken all of it, whatever the player changes in the grid. Only then does the slot show the output of what lies in the grid.
- When the player closes the inventory or the workbench screen, output left in the output slot is treated like the items left in the crafting grid: it goes into the player's inventory if there is room, and what does not fit is dropped into the world.
- When a click of a mouse button other than the left one finds no room at all in the inventory for the output, nothing is made: a full inventory takes no crafted item (`ITEMS.md`), and the inputs stay in the crafting grid, unused.
- A left click on the output slot while the player holds shift crafts as many times as the grid allows, in one go, and every output goes onto the pointer. In every crafting grid, the inventory grid and the workbench grid alike. For example, with 4 logs in the grid, one shift click uses all 4 logs and the pointer then carries 16 planks. Crafting stops when the inputs left in the grid are not enough for another craft; those inputs stay in their slots. Items a recipe leaves behind, such as the empty bucket of the dough recipe, are left behind at each craft and are never lost.
- Each craft of a shift click follows the rule of the plain left click: a craft is made only while the pointer is empty or carries the same item kind in the same state with room for the whole output of that craft. Crafting stops before the first craft whose whole output the pointer cannot take; that craft is not made and its inputs stay in the grid. When the pointer carries another item, or has no room for even one output, the shift click does nothing: nothing is made and nothing moves. No made item is ever dropped or lost.
- While output is left in the output slot, a shift click takes only from it, as a plain left click does, and crafts nothing. A click of any other mouse button does the same with shift held as without it.

## The MVP recipes

These are goals; the exact recipes, their arrangements and amounts are data in `game-mechanics/RECIPES.md` (Recipes: grids and counts).

### Made in the inventory grid

- Planks from a log, for each tree type: oak log gives oak planks, birch log birch planks, beech log beech planks and pine log pine planks. A log always gives planks of its own tree type.
- Sticks from planks (see Tree types in recipes).
- The workbench from planks (see Tree types in recipes).
- Scissors from iron ingots (see Scissors below).
- Lighter from an iron ingot and a flint (see Lighter below).
- Bonemeal from a single bone (see Bonemeal below).
- Torches (see Torch below).

### Made at the workbench

Every pickaxe, shovel, axe, hoe and sword is made at the workbench; none of them can be made in the small grid. The scissors and the lighter are the exceptions among the tools: they are made in the inventory grid (see Scissors and Lighter below). The fishing rod is made at the workbench (see Fishing rod below).

- Wood pickaxe, shovel, axe and hoe: from planks and sticks (see Tree types in recipes).
- Stone pickaxe, shovel, axe and hoe: from cobblestone and sticks. Stone tools are made from cobblestone only.
- Copper pickaxe, shovel, axe and hoe: from copper ingots and sticks, in the same arrangement as the iron tools, with copper ingots in place of iron ingots.
- Iron pickaxe, shovel, axe and hoe: from iron ingots and sticks.
- Gold pickaxe, shovel, axe and hoe: from gold ingots and sticks.
- Diamond pickaxe, shovel, axe and hoe: from diamonds and sticks.
- In each case the head of the tool is the material, and the handle is sticks. The pickaxe, shovel, axe and hoe differ by the arrangement of the head.

### Weapons

- Wood, stone, copper, iron, gold and diamond sword: from planks, cobblestone, copper ingots, iron ingots, gold ingots or diamonds, and a stick. The blade is the material and the grip is a stick, in an arrangement that differs from every tool (`ITEMS.md`, `TOOLS-AND-WEAPONS.md`).
- The ingots for the copper, iron and gold tools and swords come from the furnace (see The furnace below).

### Stations

- The furnace from cobblestone, made at the workbench (`BLOCKS.md`).
- The chest from planks, made at the workbench (`BLOCKS.md`; see Tree types in recipes). The arrangement and amounts are in `game-mechanics/RECIPES.md` (Recipes: grids and counts).

### Fence

- Fence from sticks and planks, made at the workbench (`BLOCKS.md`, `ITEMS.md`; see Tree types in recipes). The arrangement, and how many sticks, planks and fences the recipe takes and gives, are in `game-mechanics/RECIPES.md` (Recipes: grids and counts).

### Wooden door

- The wooden door is crafted (`BLOCKS.md`, `ITEMS.md`). It is made of wood, so it burns as fuel (see The furnace below). There is one wooden door, whatever wood it is made from.
- It is made from planks at the workbench, in that recipe's fixed arrangement (see Tree types in recipes): planks of any tree types, mixed, make the same door. The arrangement, and how many planks and doors the recipe takes and gives, are in `game-mechanics/RECIPES.md` (Recipes: grids and counts).

### Fence gate

- The fence gate is crafted (`BLOCKS.md`, `ITEMS.md`). It is made of wood, so it burns as fuel (see The furnace below). There is one fence gate, whatever wood it is made from.
- It is made from sticks and planks at the workbench, in that recipe's fixed arrangement (see Tree types in recipes). The arrangement, and how many sticks, planks and fence gates the recipe takes and gives, are in `game-mechanics/RECIPES.md` (Recipes: grids and counts).

### Stairs

- Wooden stairs from planks, and stone stairs from cobblestone, made at the workbench, in the fixed arrangement of a step (`BLOCKS.md`, `ITEMS.md`). Wooden stairs are made of wood, so they burn as fuel (see The furnace below). Wooden stairs keep the tree type of their planks, and planks of different tree types make no stairs (see Tree types in recipes). The arrangement and amounts are in `game-mechanics/RECIPES.md` (Recipes: grids and counts).

### Scissors

- Scissors from iron ingots, made in the inventory grid (`ITEMS.md`). The arrangement and how many ingots it takes are in `game-mechanics/RECIPES.md` (Recipes: grids and counts).

### Lighter

- Lighter from one iron ingot and one flint, in any arrangement, made in the inventory grid (`ITEMS.md`).

### Fishing rod

- Fishing rod from sticks and string, made at the workbench (`ITEMS.md`). The arrangement and how many sticks and string it takes are in `game-mechanics/RECIPES.md` (Recipes: grids and counts).

### Compass

- Compass from copper ingots and an iron ingot, made at the workbench (`ITEMS.md`). The arrangement and the amounts are in `game-mechanics/RECIPES.md` (Recipes: grids and counts).

### Bed

- Bed from planks and wool, made at the workbench (`BLOCKS.md`, `ITEMS.md`). The arrangement and the amounts are in `game-mechanics/RECIPES.md` (Recipes: grids and counts).

### Boat and saddle

- Boat from planks, made at the workbench (`ITEMS.md`; see Tree types in recipes).
- Saddle from leather, made at the workbench (`ITEMS.md`).
- The arrangement and the amounts of both are in `game-mechanics/RECIPES.md` (Recipes: grids and counts).

### Bonemeal

- Bonemeal is crafted from a bone (`ITEMS.md`): a single bone placed alone in a crafting grid gives bonemeal. The recipe works in any grid, the inventory grid and the workbench alike, and the bone may lie in any slot. How much bonemeal one bone gives is in `game-mechanics/RECIPES.md` (Recipes: grids and counts).

### Containers

- Wood bucket: from planks, made at the workbench, in the same arrangement as the iron bucket (see Tree types in recipes).
- Iron bucket: from iron ingots, made at the workbench.
- The arrangement and amounts of both buckets are in `game-mechanics/RECIPES.md` (Recipes: grids and counts).

### Torch

- Torch from coal and a stick, or from charcoal and a stick. Both recipes exist and give the same torch, and as many torches. It can be made in the inventory grid. How many one recipe gives is in `game-mechanics/RECIPES.md` (Recipes: grids and counts).

### Glass panes

- Glass panes from glass blocks, made at the workbench, in a fixed arrangement: six glass blocks give glass panes (`BLOCKS.md`, `ITEMS.md`). The arrangement and how many panes the recipe gives are in `game-mechanics/RECIPES.md` (Recipes: grids and counts).
- The glass block itself is not crafted: it comes from the furnace (see The furnace below).

### Snow block

- Snow block from snowballs filling the larger grid, made at the workbench; the inventory grid cannot make it (`BLOCKS.md`, `ITEMS.md`). Broken with a shovel, a snow block gives back the snowballs it was made of. The arrangement and how many snowballs it takes are in `game-mechanics/RECIPES.md` (Recipes: grids and counts). Snow itself is not crafted: it is found where the climate is cold enough, such as on the tops of the mountains (`BIOMES.md`).

### Soil

- Tilled dirt has no recipe: a hoe turns dirt or a grass block into tilled dirt (`BLOCKS.md`, `ITEMS.md`).

### Food

- **Dough.** Made at the workbench, in its larger grid. Three wheat placed in a row next to each other, and one bucket of water in any other slot of the grid, give dough, not bread: one dough for each wheat. The bucket is not used up: it is left empty on the input side of the grid, in the slot where the bucket of water lay. A bucket of water never stacks (`ITEMS.md`), so that slot holds only the one bucket. The dough is baked into bread in the furnace.
- **Bread.** Each dough baked in the furnace gives one bread (see The furnace below). The counts are in `game-mechanics/RECIPES.md` (Recipes: grids and counts).
- **Cooked beef, cooked pork, cooked chicken and cooked mutton.** Raw beef, raw pork, raw chicken and raw mutton cooked in the furnace give cooked beef, cooked pork, cooked chicken and cooked mutton (see The furnace below, and `FOOD-AND-HUNGER.md`). The raw meats are hunted, not crafted (`MOBS.md`).
- **Cooked fish.** Fish cooked in the furnace gives cooked fish (see The furnace below). The fish is caught with the fishing rod, not crafted (`ITEMS.md`).
- **Boiled egg.** An egg cooked in the furnace gives a boiled egg (see The furnace below). Eggs are laid by chickens, not crafted (`MOBS.md`).
- **Baked potato.** A potato cooked in the furnace gives a baked potato (see The furnace below). Potatoes are harvested from their crops, not crafted (`BLOCKS.md`).

### Other

- Other block recipes that the MVP needs for building, if any.

## The furnace

Smelting, baking and cooking are in the MVP. They happen in the furnace (`BLOCKS.md`). origin: reference.

- **How it works.** The furnace has exactly one input slot, one fuel slot and one output slot. The furnace takes only one input at a time: the input slot holds one item, not a stack. The player puts an input in the input slot and fuel in the fuel slot. The furnace burns the fuel and, after a while, turns the input into its output, which appears in the output slot. The player takes the output from there. The furnace screen shows a progress indicator for the cooking progress of the item in the input slot: how far the item being smelted, baked or cooked has got towards its output. If the player takes the input out of the furnace before it is done, its progress is discarded. When the furnace is broken, the items in it are dropped (`BLOCKS.md`).
- **Fuel.** The furnace burns every burnable item as fuel. Burnable items are coal, charcoal, logs, planks, sticks, saplings, fences, fence gates, wooden doors, wooden stairs, the workbench, the chest, wooden tools and swords, the fishing rod and wool. Tools and swords of any other material are not fuel, and a worn wooden tool burns as long as a new one. The fuel slot takes a whole stack of fuel. Fuel is used up as soon as it starts to burn: when the furnace starts to burn a fuel item, that item leaves the fuel slot at once, and the furnace then burns for that item's burn time. So a burned tool is gone. A fuel item that has started to burn burns for its whole burn time, even when nothing is left to smelt or the furnace waits; its unused time is lost. When fuel runs out, the work stops until the player adds more; the input is not lost. Items that are not burnable, such as stone or ingots, are not accepted as fuel. How long each fuel burns, and so how many items it smelts, is data in `game-mechanics/FURNACE.md` (Furnace).
- **Creative mode.** The furnace uses up neither fuel nor input: both stay in their slots (`GAME-MODES.md`).
- **Time.** Every furnace recipe takes the same time: 10 seconds for one input, and one input gives one output (`game-mechanics/FURNACE.md`, Furnace). There is one kind of furnace, with one speed.
- **The furnace recipes.** The furnace makes charcoal, ingots, stone, glass and bread, cooks meat, fish and potatoes, and boils eggs:
  - Raw copper to a copper ingot.
  - Raw iron to an iron ingot.
  - Raw gold to a gold ingot.
  - A copper ore, iron ore or gold ore block to an ingot of its metal.
  - Cobblestone to stone.
  - A log of any tree type to charcoal: one log gives one charcoal. The charcoal is the same item whatever the tree type. Planks, sticks and other wooden items give no charcoal; they only burn as fuel.
  - Sand to a glass block (`BLOCKS.md`). It needs fuel like every other furnace recipe.
  - Dough to bread.
  - Raw beef to cooked beef, raw pork to cooked pork, raw chicken to cooked chicken, and raw mutton to cooked mutton (`FOOD-AND-HUNGER.md`).
  - Fish to cooked fish.
  - A potato to a baked potato.
  - A raw egg to a boiled egg.
  - Whether it cooks any other food is an open question in `FOOD-AND-HUNGER.md`.
- **Rules.** An input that has no furnace recipe does not start the furnace. The output slot holds one stack of one kind of item: each new result of the same kind joins the stack, up to the stack limit of that item (`ITEMS.md`). While the output slot holds a different item than the next result, or a full stack, the furnace waits. How long each recipe takes and how long each fuel burns are data in `game-mechanics/FURNACE.md` (Furnace).
- Furnace recipes are data, defined in the same way as every other recipe.

## Recipes of mods

origin: original.

- A mod may add recipes, crafting and furnace recipes alike.
- A mod may replace a recipe of the base game. It says so explicitly by naming the id of the recipe it replaces; the replaced recipe is then not used. A mod's recipe that names no recipe never changes what a base game recipe makes.
- Two recipes that would make something from the same grid, or from the same furnace input, where neither replaces the other, are an error when the game loads them. The error names both recipes and the mod each comes from, or the base game, and neither of the two recipes is used.
- A mod's recipe that asks for an item of one particular tree type, such as birch planks only, is an error when the game loads it (see Tree types in recipes). The error names the recipe and the mod, and the recipe is not used.

## Rules

- A recipe the player does not have the items for cannot be crafted.
- The result of crafting is the same for every player.

## Not in the MVP

Station cooking, hand-mixed dishes beyond dough, preserving, compost and soil recipes, a recipe list with unlocking, and the Meowlands-derived recipes are in `proposals/FOOD-AND-MEOWLANDS-FEATURES.md`.

## Open questions

- Does the MVP have a recipe list the player can open, or does the player find recipes by trying? (The item list next to the inventory shows every item, `ITEMS.md`; whether it also shows recipes is not decided.)
- How long does the fishing rod burn as fuel? It is burnable, but `game-mechanics/FURNACE.md` (Furnace) gives it no burn time yet.
- Resolved: the torch does not burn as fuel, as in the reference game's fuel table, which has no torch row. The wood bucket is not in that table either; whether it burns is still open.
- Ores drop raw metal (`BLOCKS.md`), so the copper, iron and gold ore blocks reach the furnace only from the creative item list. Is there any way to get an ore block as an item in survival mode?
- When a screen closes with too little room for both the output left in the output slot and the items left in the crafting grid, which of them goes into the inventory first?
- When the output goes into the inventory, or an item is picked up from the ground, in which order are several stacks of the same kind and the empty slots filled: the hotbar first, or the rest of the inventory first?

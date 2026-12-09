# Recipes

This file states what recipes are and how the player finds and uses them, in the MVP: simple recipes, the workbench and smelting in the furnace. It is part of the MVP (`SPECIFICATION.md`). The recipes themselves are data in `GAME-SPEC.md`, which the operator writes.

## What a recipe is

- A recipe turns a set of input items into one or more output items.
- Some recipes need the inputs in a fixed arrangement. Others accept the inputs in any arrangement.
- Every recipe is data. Adding or changing a recipe never needs a change to the game's rules.

## Crafting

- The player can craft small recipes at any time from a small grid in the inventory, for example planks from a wood log, sticks from planks and the workbench itself.
- Larger recipes, such as the tools and swords of `ITEMS.md`, need the workbench, a block the player places and uses (`BLOCKS.md`). Its grid is larger.
- When the inputs match a recipe, the player sees the output before taking it. Taking the output uses up the inputs.

## The MVP recipes

These are goals; the exact recipes and amounts are data in `GAME-SPEC.md`.

### Made in the inventory grid

- Planks from a log, for each tree type: the oak-style wood log gives planks, the birch log birch planks, the beech log beech planks and the pine log pine planks. A log always gives planks of its own tree type.
- Sticks from planks of any tree type. The sticks are the same item whatever the planks were (`ITEMS.md`).
- The workbench from planks of any tree type.
- Wherever a recipe asks for planks, the planks of any tree type are accepted (`ITEMS.md`). Whether one recipe may mix planks of different tree types is an open question.

### Made at the workbench

Every tool and every sword is made at the workbench; none can be made in the small grid.

- Wood pickaxe, shovel and axe: from planks of any tree type and sticks. The result is the same wood tool whatever the tree type (`ITEMS.md`).
- Stone pickaxe, shovel and axe: from rubble and sticks.
- Copper pickaxe, shovel and axe: from copper ingots and sticks.
- Iron pickaxe, shovel and axe: from iron ingots and sticks.
- Gold pickaxe, shovel and axe: from gold ingots and sticks.
- Diamond pickaxe, shovel and axe: from diamonds and sticks.
- In each case the head of the tool is the material, and the handle is sticks. The pickaxe, shovel and axe differ by the arrangement of the head.

### Weapons

- Wood, stone, copper, iron, gold and diamond sword: from planks, rubble, copper ingots, iron ingots, gold ingots or diamonds, and a stick. The blade is the material and the grip is a stick, in an arrangement that differs from every tool (`ITEMS.md`, `TOOLS-AND-WEAPONS.md`).
- The ingots for the copper, iron and gold tools and swords come from the furnace (see Smelting below).

### Stations

- The furnace from rubble, made at the workbench (`BLOCKS.md`).

### Torch

- Torch from coal and a stick, or from charcoal and a stick. Both recipes exist and give the same torch. It can be made in the inventory grid.

### Food

- No MVP recipe makes food. Meat is hunted and is not crafted (`ITEMS.md`, `FOOD-AND-HUNGER.md`, `MOBS.md`).

### Other

- Other block recipes that the MVP needs for building, if any.

## Smelting

Smelting is in the MVP. It happens in the furnace (`BLOCKS.md`). origin: reference.

- **How it works.** The furnace has exactly one input slot, one fuel slot and one output slot. The player puts an input in the input slot and fuel in the fuel slot. The furnace burns the fuel and, after a while, turns the input into its output, which appears in the output slot. The player takes the output from there. The furnace screen shows a progress indicator for how far the current burn has got. If the player takes an item out of the furnace before its burn is complete, the progress of that burn is discarded. When the furnace is broken, the items in it are dropped (`BLOCKS.md`).
- **Fuel.** The furnace burns every burnable item as fuel. Burnable items are coal, charcoal, and every item made from wood or from coal: logs, planks, sticks, saplings, and wooden tools and swords. Fuel is used up as it burns, so a burned tool is gone. When fuel runs out, the work stops until the player adds more; the input is not lost. Items that are not burnable, such as stone or ingots, are not accepted as fuel. How long each fuel burns is a number for `GAME-SPEC.md`.
- **The furnace recipes:**
  - Raw copper to a copper ingot.
  - Raw iron to an iron ingot.
  - Raw gold to a gold ingot.
  - A log of any tree type to charcoal. The charcoal is the same item whatever the tree type.
- **Rules.** An input that has no furnace recipe does not start the furnace. The output slot holds one stack of one kind of item; while it holds a different item than the next result, the furnace waits. How long each recipe takes and how long each fuel burns are data in `GAME-SPEC.md`.
- Smelting recipes are data, like every other recipe.

## Rules

- A recipe the player does not have the items for cannot be crafted.
- The result of crafting is the same for every player.

## Not in the MVP

Station cooking, hand-mixed dishes, preserving, compost and soil recipes, a recipe list with unlocking, and the Meowlands-derived recipes are in `proposals/FOOD-AND-MEOWLANDS-FEATURES.md`.

## Open questions

- Does the MVP have a recipe list the player can open, or does the player find recipes by trying?
- How many torches does one recipe make? (A number for `GAME-SPEC.md`.) Does the charcoal recipe make as many as the coal recipe?
- Can stone tools also be made from stone in the world other than rubble, or only from rubble?
- Can one recipe mix planks of different tree types, for example a workbench from birch and pine planks?
- Does the furnace make anything beyond ingots and charcoal in the MVP, for example from sand or rubble?
- Can the furnace cook food? The operator has allowed food cooking in the furnace, but the MVP has no cooking (`FOOD-AND-HUNGER.md`), so it is not a goal here; see the open question there.
- Does the furnace take more than one input at a time, working through a stack, or one item per use?

## Sources

- Operator brief, 2026-12-09, and the MVP decision of the operator (simple recipes and the workbench).
- Operator decision, 2026-12-09: tools and weapons are part of the MVP (the sword recipes added here).
- Operator decision, 2026-12-09: birch, beech and pine are in the MVP, each with its own log and planks.
- Operator decision, 2026-12-09: a furnace is in the MVP; smelting ore into ingots and burning wood into charcoal are in the MVP; torches are made from coal or from charcoal (both).
- The furnace recipe (rubble, at the workbench): spec writer's choice.
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

# Recipes

This file states what recipes are and how the player finds and uses them, in the MVP: simple recipes and the workbench. It is part of the MVP (`SPECIFICATION.md`). The recipes themselves are data in `GAME-SPEC.md`, which the operator writes.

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

- Planks from a wood log.
- Sticks from planks.
- The workbench from planks.

### Made at the workbench

Every tool and every sword is made at the workbench; none can be made in the small grid.

- Wood pickaxe, shovel and axe: from planks and sticks.
- Stone pickaxe, shovel and axe: from rubble and sticks.
- Copper pickaxe, shovel and axe: from copper ingots and sticks.
- Iron pickaxe, shovel and axe: from iron ingots and sticks.
- Gold pickaxe, shovel and axe: from gold ingots and sticks.
- Diamond pickaxe, shovel and axe: from diamonds and sticks.
- In each case the head of the tool is the material, and the handle is sticks. The pickaxe, shovel and axe differ by the arrangement of the head.

### Weapons

- Wood, stone, copper, iron, gold and diamond sword: from planks, rubble, copper ingots, iron ingots, gold ingots or diamonds, and a stick. The blade is the material and the grip is a stick, in an arrangement that differs from every tool (`ITEMS.md`, `TOOLS-AND-WEAPONS.md`).
- The copper, iron and gold swords hold only if smelting is in the MVP, as for the tools (see below).

### Torch

- Torch from coal and a stick. It can be made in the inventory grid.

### Food

- No MVP recipe makes food. The apple is found and meat is hunted, neither is crafted (`ITEMS.md`, `FOOD-AND-HUNGER.md`, `MOBS.md`).

### Other

- Other block recipes that the MVP needs for building, if any.

## Smelting

- Whether the MVP smelts raw copper, iron and gold into ingots is undecided (open question below). The recipes above that use ingots hold only if it is.

## Rules

- A recipe the player does not have the items for cannot be crafted.
- The result of crafting is the same for every player.

## Not in the MVP

Smelting, station cooking, hand-mixed dishes, preserving, compost and soil recipes, a recipe list with unlocking, and the Meowlands-derived recipes are in `proposals/FOOD-AND-MEOWLANDS-FEATURES.md`.

## Open questions

- Does the MVP have a recipe list the player can open, or does the player find recipes by trying?
- Does the MVP have smelting? (`BLOCKS.md`, `ITEMS.md`) Not decided here.
- Is the torch made from coal or from charcoal (wood burned down)? This file uses coal; charcoal needs smelting or fire, which the MVP may not have.
- How many torches does one recipe make? (A number for `GAME-SPEC.md`.)
- Can stone tools also be made from stone in the world other than rubble, or only from rubble?

## Sources

- Operator brief, 2026-12-09, and the MVP decision of the operator (simple recipes and the workbench).
- Operator decision, 2026-12-09: tools and weapons are part of the MVP (the sword recipes added here).
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

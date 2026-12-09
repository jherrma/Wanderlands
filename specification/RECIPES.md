# Recipes

This file states what recipes are and how the player finds and uses them, in the MVP: simple recipes and the workbench. It is part of the MVP (`SPECIFICATION.md`). The recipes themselves are data in `GAME-SPEC.md`, which the operator writes.

## What a recipe is

- A recipe turns a set of input items into one or more output items.
- Some recipes need the inputs in a fixed arrangement. Others accept the inputs in any arrangement.
- Every recipe is data. Adding or changing a recipe never needs a change to the game's rules.

## Crafting

- The player can craft small recipes at any time from a small grid in the inventory, for example planks from wood, sticks from planks and the workbench itself.
- Larger recipes, such as the tools of `ITEMS.md`, need the workbench, a block the player places and uses (`BLOCKS.md`). Its grid is larger.
- When the inputs match a recipe, the player sees the output before taking it. Taking the output uses up the inputs.

## The MVP recipes

These are goals; the exact recipes are data in `GAME-SPEC.md`.

- Planks from wood.
- Sticks from planks.
- The workbench from planks.
- Pickaxe, shovel and axe, in each material the MVP has, from sticks and planks, stone or metal.
- Other block recipes that the MVP needs for building, if any.

## Rules

- A recipe the player does not have the items for cannot be crafted.
- The result of crafting is the same for every player.

## Not in the MVP

Smelting, station cooking, hand-mixed dishes, preserving, compost and soil recipes, a recipe list with unlocking, and the Meowlands-derived recipes are in `proposals/FOOD-AND-MEOWLANDS-FEATURES.md`.

## Open questions

- Does the MVP have a recipe list the player can open, or does the player find recipes by trying?
- Does the MVP have smelting? (`BLOCKS.md`, `ITEMS.md`)

## Sources

- Operator brief, 2026-12-09, and the MVP decision of the operator (simple recipes and the workbench).
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

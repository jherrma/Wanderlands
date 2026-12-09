# Recipes

This file states what recipes are and how the player finds and uses them. The recipes themselves are data in `GAME-SPEC.md`, which the operator writes.

## What a recipe is

- A recipe turns a set of input items into one or more output items.
- Some recipes need the inputs in a fixed arrangement. Others accept the inputs in any arrangement.
- Every recipe is data. Adding or changing a recipe never needs a change to the game's rules.

## Crafting

- The player can craft small recipes at any time from their inventory.
- Larger recipes need a crafting station, a block the player places and uses (`BLOCKS.md`).
- When the inputs match a recipe, the player sees the output before taking it. Taking the output uses up the inputs.

## Smelting

- Smelting turns one item into another with heat, for example ore into metal or raw food into cooked food.
- Smelting needs a smelting station, fuel and time. The player can leave and come back while it works.
- Which items can be smelted, which items burn as fuel, and how long each takes are data in `GAME-SPEC.md`.

## How the player finds recipes

- The game has a recipe list the player can open while crafting.
- The list shows every recipe. A recipe the player has not yet unlocked is shown as locked, so the player can see what is still to be found.
- From the list, the player can see what a recipe needs and, when they have the items, place them for crafting in one step.

## Rules

- In multiplayer the server checks every crafting and smelting request and decides the result.

## Sources

- Operator brief, 2026-12-09 (crafting and smelting as part of the core mechanics).
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

## From Meowlands

origin: meowlands

These recipe ideas are restated from the operator's earlier game in our own words. The exact recipes, quantities and times are data in `GAME-SPEC.md`. Where "any of a kind" appears, the recipe accepts any item of that kind (for example any vegetable).

### Kinds of recipe added

1. **Station cooking in steps.** Cooking has several kinds, each at a station (`BLOCKS.md`): chopping by hand with a knife on a chopping board, frying with a skillet on a stove, boiling with a pot on a stove, baking in an oven, and toasting in a toaster. Each kind turns a small set of inputs into one output. Example: chop vegetables, then combine them with fruit into a salad. Example: boil milk to get cheese.
2. **Hand-mixed dishes.** Some dishes are put together by hand in a crafting grid with no heat, in any arrangement: dough from flour and eggs or butter, sandwiches, salads, bowls.
3. **Changing an item and keeping its contents.** Some crafting takes an item the player owns and changes it instead of making a new one: dyeing a carry sack, or upgrading it a tier with a better material. The result keeps the contents and the other state of the input. The recipe list shows a short note that this happens (`ITEMS.md`).
4. **Upgrade by consuming a lesser item.** The better glider is crafted from the basic glider plus extra parts, and the basic glider is used up.
5. **Compost and soil recipes.** Plant matter and food scraps become compost over time in a compost bin (`BLOCKS.md`). Compost plus dirt gives enriched soil. Compost plus bone gives fertilizer. Compost plus clay, a grain and a fruit gives compost boosters.
6. **Preserving.** Smelting turns fresh fruit into dried fruit, which ages more slowly (`ITEMS.md`).
7. **Splitting a block back.** A packed storage block (such as bundled hay) can be turned back into its parts in a single craft.
8. **Crafting stations that are also furniture.** The kitchen counter is a station for small crafting and a container in one (`BLOCKS.md`).

### Rules for station cooking

- A station only cooks when every non-empty input slot is used by one recipe. A stray item stops it, so a dish is never a surprise.
- When several recipes could match, a recipe that uses more distinct inputs wins over a simpler one, and a specific item wins over "any of a kind".
- Made food never counts as an "any of a kind" ingredient. A dish cannot become an ingredient of another dish.
- Used-up liquid buckets leave an empty bucket in their slot.
- The stove's top and its oven share fuel. Fuel burns only while something is cooking.
- Cooking tools in the top slot decide which kind of cooking happens there. A tool used by hand wears with each use.
- The player can leave while cooking runs. The server finishes it from the world time, including after the player comes back.
- Cooking times and wear are numbers in `GAME-SPEC.md`.

### Finding recipes (adds to "How the player finds recipes")

- From any item, the player can ask two questions: "how do I get this?" (crafting, cooking, smelting, mining, creature drops, found in chests) and "what is this used in?". The answers cover the station recipes above.
- When a crafting grid is open, the player can fill it from the inventory with one action. They can also rotate the arrangement, spread the items evenly and clear the grid.
- The player can search the item list.

### Data

- Which recipe belongs to which station, and how long each takes, are data in `GAME-SPEC.md`. Adding a new cooking recipe never changes the rules above.

Sources: Meowlands paths read: README.md; ARCHITECTURE.md (searched); docs/kitchen.md, docs/pantry.md, docs/compost.md, docs/storage.md, docs/travel.md; src/items/recipeDefs/ (kitchen, compost, pantry, storage, travel, villages, farming, combat). Restated in our own words; no code, data, assets or names reused.

Cooking food is not limited to the cooking stove: the smelting station (the furnace) can also cook food.

## Open questions

- None open in this section.

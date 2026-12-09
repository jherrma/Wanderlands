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

- One wood log of any tree type gives 4 planks of its own tree type (2 to the power of 2).

Open questions:
- Does a recipe that asks for planks use a fixed count, or can it take any count of planks (`specification/RECIPES.md`)?

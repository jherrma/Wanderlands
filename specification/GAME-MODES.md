# Game modes

This file states the game modes and what each one changes for the player. It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `game-mechanics/README.md`, which the operator writes.

## Modes

- The game has two modes: survival and creative.
- Each world has a game mode, chosen when the world is created (`WORLD.md`). A player who plays in that world plays in that mode. A mode belongs to a player and starts as the world's mode.
- Changing the mode of an existing world or player later needs admin commands, which are not in the MVP (`proposals/ADMIN-COMMANDS.md`). Until they are, see the open questions below.

## Survival

- The player has health and can be hurt and die (`PLAYER.md`), by the damage rule in `TOOLS-AND-WEAPONS.md`. Hostile creatures appear and attack the player, as the difficulty allows (`MOBS.md`, `DIFFICULTY.md`).
- The player has a limited inventory and must gather and craft what they need (`ITEMS.md`, `RECIPES.md`). The item list next to the inventory is read-only (`ITEMS.md`).
- Breaking a block takes time and depends on the tool (`BLOCKS.md`).
- Placing a block uses up one item of it.
- Difficulty applies as stated in `DIFFICULTY.md`.
- The player has hunger and must eat (`FOOD-AND-HUNGER.md`).
- The player has air under water and can drown when it runs out, on every difficulty level (`FLUIDS.md`, `DIFFICULTY.md`).
- The player cannot fly.

## Creative

In creative mode the player cannot lose health, food or air. Everything else is as in survival, except for the points below.

- The player can fly. They start flying by pressing space twice quickly, and stop flying by pressing it twice quickly again (`CONTROLS.md`). While flying they rise with space, sink with control, move freely in the air, and land on any block. Entering water or lava does not stop flying (`FLUIDS.md`).
- The player has an unlimited inventory: they can take any item of the game, in any amount, at any time, by picking it from the item list next to the inventory (`ITEMS.md`). This is the one exception to the limited inventory and the stack limits in `ITEMS.md`.
- The player cannot be hurt at all: no fall damage, no damage from running out of air under water, so the player cannot drown (`FLUIDS.md`), and no damage from creatures (`TOOLS-AND-WEAPONS.md`).
- Air does not run down under water (`FLUIDS.md`).
- Hunger and saturation do not fall, and have no effect. The hunger bar and the health bar are both shown, as in survival (`PLAYER.md`, Health and Hunger).
- Breaking a block is instant: every breakable block breaks at once, whatever is in hand (`BLOCKS.md`). Bedrock and water still cannot be broken. A broken block drops its item into the world, by the same rule as in survival (`BLOCKS.md`, `ITEMS.md`).
- Nothing is ever used up, and no tool or sword wears. This holds for placing a block, planting, applying bonemeal, eating, feeding a creature and giving bones to a wolf. A furnace uses up neither its fuel nor its input: both stay in their slots. Crafting, in the inventory grid and at the workbench, uses up no item of the recipe: each stays in the grid as it is, a bucket of water included. A bucket in hand stays as it is when it is filled, when it is emptied and when a wood bucket is used on still lava. Filling an empty bucket, a single one or one of a stack, also puts a filled bucket into the inventory, dropped at the player when there is no room, and takes the still water or still lava out of the world.
- Difficulty applies to creatures: hostile creatures appear as the difficulty allows, as in survival (`DIFFICULTY.md`, `MOBS.md`), but they ignore the player and cannot hurt them.
- Friendly creatures appear and behave as in survival (`MOBS.md`).

## Open questions

- Can the mode of an existing world be changed in the MVP, before admin commands exist? Who may change it?

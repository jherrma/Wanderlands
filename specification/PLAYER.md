# Player

This file states the basic mechanics of the player. It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `GAME-SPEC.md`, which the operator writes.

## Movement

- The player walks, runs, jumps and swims. How the player moves in water, and air under water, are in `FLUIDS.md`. In creative mode the player can also fly (`GAME-MODES.md`). The player sees the world from the player's own eyes (a first-person view) and turns by looking around.
- The player is stopped by solid blocks and falls when nothing is below. The player cannot walk up a one-block rise; the player must jump, except onto stairs, which the player can walk up. The keys and buttons are in `CONTROLS.md`.
- The player's size is stated on the scale in `WORLD.md`.
- The same input gives the same movement on every platform (`PLATFORMS.md`).

## Breaking and placing blocks

- The player breaks the block they look at, within reach. Breaking takes time that depends on the block and the tool in hand (`ITEMS.md`).
- A broken block leaves its drop for the player to pick up (`BLOCKS.md`). Stone and ore broken by hand, or with a pickaxe too weak for them, leave nothing (`BLOCKS.md`, Breaking rules).
- The player places the block in hand against the side of the block they look at, within reach, and never where the player stands.
- The player can use a block that can be used, such as the workbench (`RECIPES.md`).

## Hitting creatures

- The player hits the creature they look at, within reach, with the same action that breaks blocks. A sword hurts more than the hand or a tool (`TOOLS-AND-WEAPONS.md`).
- Creatures and how they behave are in `MOBS.md`.

## Light in hand

- When the player holds a torch in hand, the blocks immediately around the player are lit, in the same way a placed torch lights its surroundings (`BLOCKS.md`). The light moves with the player.
- When the player puts the torch away or swaps the item in hand, the light goes with it.
- How far the light reaches is data in `GAME-SPEC.md`.

## Inventory

- The player has a hotbar and a grid of slots (`ITEMS.md`). In creative mode the inventory is unlimited (`GAME-MODES.md`).

## Health

- The player has health. It goes down when the player is hurt, for example by a fall from a height, by running out of air under water (`FLUIDS.md`), by starving (`FOOD-AND-HUNGER.md`) or by a hostile creature (`MOBS.md`). Every kind of damage follows the damage rule in `TOOLS-AND-WEAPONS.md`.
- When health runs out, the player dies.
- Health comes back slowly over time while the player is fed well enough; on peaceful it comes back even without food (`FOOD-AND-HUNGER.md`). How fast depends on the difficulty (`DIFFICULTY.md`).
- Whether the player can be hurt in creative mode is an open question in `GAME-MODES.md`.

## Hunger

- The player has a hunger bar, shown next to health. It falls over time and with hard work, and eating food fills it (`FOOD-AND-HUNGER.md`).
- A new player starts with a full hunger bar.

## Death and return

- When the player dies, they see that they died and can return to the world.
- The player returns at their spawn point, with full health and a full hunger bar.

## New worlds

- A new world places the player at a spawn point on land.

## Not in the MVP

Other players are in `proposals/` (`proposals/MULTIPLAYER.md`).

## Open questions

- What happens to the player's inventory when they die: is it dropped where they died, kept, or lost?
- Does a torch held in hand light the player when the player is under water?
- Is the player's spawn point ever changed, for example by a bed?

## Sources

- Operator brief, 2026-12-09, and the MVP decision of the operator (basic player mechanics).
- Operator decision, 2026-12-09: creatures, and tools and weapons, are part of the MVP.
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

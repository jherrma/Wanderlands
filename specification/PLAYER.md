# Player

This file states the player's health, hunger, death and return to the world.

## Health

- The player has health. It goes down when the player is hurt, for example by a fall, a creature, drowning or starving.
- When health runs out, the player dies.
- Health comes back over time while the player is fed well enough. On peaceful it comes back even without food (`DIFFICULTY.md`).

## Hunger

- The player has hunger, shown next to health.
- Hunger falls over time, and faster when the player works hard, such as running, jumping or fighting.
- Eating food fills hunger (`ITEMS.md`).
- When hunger is low, health stops coming back. When hunger is empty, the player is hurt over time, as far as the difficulty allows (`DIFFICULTY.md`).

## Death and return

- When the player dies, they see that they died and can return to the world.
- The player returns at their spawn point, with full health and hunger.

## Game modes and data

- Health and hunger apply in survival mode. What they do in creative mode is an open question in `GAME-MODES.md`.
- How much health and hunger the player has, and how fast each one changes, are numbers in `GAME-SPEC.md`, which the operator writes.

## Open questions

- What happens to the player's inventory when they die: is it dropped where they died, kept, or lost?

## Sources

- Operator brief, 2026-12-09 (difficulty changes health regeneration and hunger, which needs a player with health and hunger).
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

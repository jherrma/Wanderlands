# Game modes

This file states the game modes and what each one changes for the player. It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `GAME-SPEC.md`, which the operator writes.

## Modes

- The game has two modes: survival and creative.
- Each world has a game mode, chosen when the world is created (`WORLD.md`). A player who plays in that world plays in that mode.
- Changing the mode of an existing world or player later needs admin commands, which are not in the MVP (`proposals/ADMIN-COMMANDS.md`). Until they are, see the open questions below.

## Survival

- The player has health and can be hurt and die (`PLAYER.md`), by the damage rule in `TOOLS-AND-WEAPONS.md`. Hostile creatures appear and attack the player (`MOBS.md`).
- The player has a limited inventory and must gather and craft what they need (`ITEMS.md`, `RECIPES.md`).
- Breaking a block takes time and depends on the tool (`BLOCKS.md`).
- Difficulty applies as stated in `DIFFICULTY.md`.
- The player has hunger and must eat (`FOOD-AND-HUNGER.md`).

## Creative

- The player can fly. They can start and stop flying at will, rise, sink and move freely in the air, and land on any block.
- The player has an unlimited inventory: they can take any item of the game, in any amount, at any time. This is the one exception to the limited inventory and the stack limits in `ITEMS.md`.
- Friendly creatures appear and behave as in survival (`MOBS.md`).
- Everything else in creative mode is an open question below, and is not decided yet.

## Open questions

- What else does creative mode change: can the player be hurt, does breaking take time, do placed blocks use up items, and does the difficulty apply?
- Do hostile creatures appear in creative mode, and do they attack a player in creative mode? (Same question as in `MOBS.md`.)
- Does hunger apply in creative mode? (Same question as in `FOOD-AND-HUNGER.md`.)
- Can the mode of an existing world be changed in the MVP, before admin commands exist? Who may change it?
- Does the player fly in survival mode under any condition?
- How does the player take items in creative mode: from a list of all items, by name, or in another way?

## Sources

- Operator brief, 2026-12-09 (creative: flight and unlimited inventory), and the operator decision that game modes are in the MVP.
- Survival and the mode per world: spec writer's own design, inspired by the reference game; no reference material was read or copied.

# Game modes

Status: proposal, not in the MVP. Refine here before it moves into `specification/`; it moves only after the operator approves it.

Depends on (MVP feature): the player and the inventory (PLAYER.md, ITEMS.md); the MVP has survival-style play only.

This file states the game modes and what each one changes for the player.

## Modes

- The game has two modes: survival and creative.
- Each world has a default game mode, chosen when the world is created. A player who joins plays in that mode.
- A player's mode can be changed later only by someone allowed to use admin commands (`ADMIN-COMMANDS.md`). In multiplayer the server decides.

## Survival

- The player has health and hunger (`PLAYER.md`) and can be hurt and die.
- The player has a limited inventory and must gather, craft and smelt what they need (`ITEMS.md`, `RECIPES.md`).
- Breaking a block takes time and depends on the tool (`BLOCKS.md`).
- Difficulty applies as stated in `DIFFICULTY.md`.

## Creative

- The player can fly. They can start and stop flying at will, rise, sink and move freely in the air, and land on any block.
- The player has an unlimited inventory: they can take any item of the game, in any amount, at any time.
- Everything else in creative mode is an open question below, and is not decided yet.

## Open questions

- What else does creative mode change: can the player be hurt or get hungry, does breaking take time, do placed blocks use up items, do hostile creatures notice the player, and does the difficulty apply?

## Sources

- Operator brief, 2026-12-09 (creative: flight and unlimited inventory).
- Survival and the default mode per world: spec writer's own design, inspired by the reference game; no reference material was read or copied.

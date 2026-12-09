# Game modes

This file states the game modes and what each one changes for the player. It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `GAME-SPEC.md`, which the operator writes.

## Modes

- The game has two modes: survival and creative.
- Each world has a game mode, chosen when the world is created (`WORLD.md`). A player who plays in that world plays in that mode.
- Changing the mode of an existing world or player later needs admin commands, which are not in the MVP (`proposals/ADMIN-COMMANDS.md`). Until they are, see the open questions below.

## Survival

- The player has health and can be hurt and die (`PLAYER.md`), by the damage rule in `TOOLS-AND-WEAPONS.md`. Hostile creatures appear and attack the player, as the difficulty allows (`MOBS.md`, `DIFFICULTY.md`).
- The player has a limited inventory and must gather and craft what they need (`ITEMS.md`, `RECIPES.md`). The item list next to the inventory is read-only (`ITEMS.md`).
- Breaking a block takes time and depends on the tool (`BLOCKS.md`).
- Placing a block uses up one item of it.
- Difficulty applies as stated in `DIFFICULTY.md`.
- The player has hunger and must eat (`FOOD-AND-HUNGER.md`).
- The player cannot fly.

## Creative

In creative mode the player cannot lose health or food. Everything else is as in survival, except for the points below.

- The player can fly. They start flying by pressing space twice quickly, and stop flying by pressing it twice quickly again (`CONTROLS.md`). While flying they rise with space, sink with control, move freely in the air, and land on any block.
- The player has an unlimited inventory: they can take any item of the game, in any amount, at any time, by picking it from the item list next to the inventory (`ITEMS.md`). This is the one exception to the limited inventory and the stack limits in `ITEMS.md`.
- The player cannot be hurt at all: no fall damage, no damage from running out of air under water, and no damage from creatures (`TOOLS-AND-WEAPONS.md`).
- There is no hunger: the hunger bar does not apply (`FOOD-AND-HUNGER.md`).
- Breaking a block is instant: every breakable block breaks at once, whatever is in hand (`BLOCKS.md`). Bedrock and water still cannot be broken.
- Placing a block does not use up the item.
- Difficulty applies to creatures: hostile creatures appear as the difficulty allows, as in survival (`DIFFICULTY.md`, `MOBS.md`), but they cannot hurt the player.
- Friendly creatures appear and behave as in survival (`MOBS.md`).

## Open questions

- Can the mode of an existing world be changed in the MVP, before admin commands exist? Who may change it?
- Does breaking a block in creative mode give its drop?
- Do hostile creatures notice, follow and strike at a player in creative mode, with no effect, or do they leave the player alone?

## Sources

- Operator brief, 2026-12-09 (creative: flight and unlimited inventory), and the operator decision that game modes are in the MVP.
- Operator answers, 2026-12-09 (open questions): creative has no hunger and no damage of any kind; breaking is instant and placing uses up nothing; no flight in survival; hostile creatures appear by difficulty in creative but cannot hurt the player; creative items are picked from the item list next to the inventory.
- Operator answer, 2026-12-09 (second round): double space starts and stops flying in creative mode.
- Operator answer, 2026-12-09 (third round): space rises and control sinks while flying.
- Survival and the mode per world: spec writer's own design, inspired by the reference game; no reference material was read or copied.

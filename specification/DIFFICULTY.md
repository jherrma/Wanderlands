# Difficulty

This file states the difficulty levels and what each one changes. It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `GAME-SPEC.md`, which the operator writes and which does not exist yet.

## Levels

- The game has four difficulty levels. From easiest to hardest: peaceful, easy, medium and hard.
- Each world has one difficulty. It is the same for every player in that world.
- The difficulty is chosen when the world is created (`WORLD.md`).
- Changing it later needs admin commands, which are not in the MVP (`proposals/ADMIN-COMMANDS.md`). Until they are, see the open questions below.
- Difficulty applies in survival mode (`GAME-MODES.md`).

## The rule for every level

A harder level is never kinder to the player than an easier one, in every point below.

## What difficulty changes in the MVP

### Health regeneration

- The player's health comes back over time on every level (`PLAYER.md`).
- On peaceful it comes back at least as fast as on any other level. A harder level never regenerates health faster than an easier one.
- Whether the levels differ here at all, and by how much, is a number in `GAME-SPEC.md`.

## What waits for proposal features

Each goal below takes effect when its feature enters the specification. Until then it changes nothing in the game.

### Hostile creatures (waits for `proposals/MOBS.md`)

- On peaceful, no hostile creatures appear. Hostile creatures already in the world vanish when the world is set to peaceful.
- On easy, medium and hard, hostile creatures appear.
- A harder level never has fewer hostile creatures than an easier one, and its hostile creatures never deal less damage.

### Health regeneration tied to hunger (waits for `proposals/FOOD-AND-HUNGER.md`)

- On peaceful, health comes back even without food.
- On the other levels, health comes back only while the player is fed well enough.

### Hunger (waits for `proposals/FOOD-AND-HUNGER.md`)

- On peaceful, hunger never harms the player.
- On easy and medium, an empty hunger bar hurts the player, but never kills them.
- On hard, an empty hunger bar can kill the player.
- A harder level never makes hunger fall more slowly than an easier one, and never makes starvation hurt less.

## Numbers

- This file states only the order of the levels. How fast health comes back and, later, how many creatures appear, how fast hunger falls and how much starvation hurts are numbers in `GAME-SPEC.md`.

## Open questions

- Does difficulty change the damage from falls and from running out of air in the MVP? Today the only MVP effect is health regeneration, so the levels may feel alike until creatures and hunger exist. Should the MVP give the levels more to change?
- Can the difficulty of an existing world be changed in the MVP, before admin commands exist? Who may change it?
- Does difficulty apply in creative mode? (Same question as in `GAME-MODES.md`.)

## Sources

- Operator brief, 2026-12-09 (four levels: peaceful, easy, medium and hard), and the operator decision that difficulty is in the MVP.
- The order of levels, the peaceful rules and the starvation rules: spec writer's own design, inspired by the reference game; no reference material was read or copied.

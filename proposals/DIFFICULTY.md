# Difficulty

Status: proposal, not in the MVP. Refine here before it moves into `specification/`; it moves only after the operator approves it.

Depends on (MVP feature): player health and hunger (PLAYER.md, FOOD-AND-HUNGER.md in this directory) and creatures (MOBS.md in this directory).

This file states the difficulty levels and what each one changes.

## Levels

- The game has four difficulty levels. From easiest to hardest: peaceful, easy, medium and hard.
- Each world has one difficulty. It is the same for every player in that world.
- The difficulty is chosen when the world is created. On a dedicated server, the server operator sets it.
- It can be changed later only by someone allowed to use admin commands (`ADMIN-COMMANDS.md`). The server decides.

## What difficulty changes

Each level changes at least these three things. The order below holds for every pair of levels: a harder level is never kinder to the player than an easier one.

### Hostile creatures

- On peaceful, no hostile creatures appear. Hostile creatures already in the world vanish when the world is set to peaceful.
- On easy, medium and hard, hostile creatures appear (`MOBS.md`).
- A harder level never has fewer hostile creatures than an easier one, and its hostile creatures never deal less damage.

### Health regeneration

- On peaceful, the player's health comes back over time, even without food.
- On the other levels, health comes back only while the player is fed well enough (`PLAYER.md`).
- A harder level never regenerates health faster than an easier one.

### Hunger

- On peaceful, hunger never harms the player.
- On easy and medium, an empty hunger bar hurts the player, but never kills them.
- On hard, an empty hunger bar can kill the player.
- A harder level never makes hunger fall more slowly than an easier one, and never makes starvation hurt less.

## Numbers

- This file states only the order of the levels. How many creatures appear, how fast health comes back, how fast hunger falls and how much starvation hurts are numbers in `GAME-SPEC.md`, which the operator writes.

## Sources

- Operator brief, 2026-12-09 (four levels; each changes enemy creatures, health regeneration and hunger).
- The order of levels, the peaceful rules and the starvation rules: spec writer's own design, inspired by the reference game; no reference material was read or copied.

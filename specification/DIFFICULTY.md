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

- The player's health comes back over time on every level (`PLAYER.md`, `FOOD-AND-HUNGER.md`).
- On peaceful, health comes back even without food. On easy, medium and hard, it comes back only while the player is fed well enough.
- On peaceful it comes back at least as fast as on any other level. A harder level never regenerates health faster than an easier one.
- Whether the levels differ in speed at all, and by how much, is a number in `GAME-SPEC.md`.

### Hunger

Hunger is part of the MVP (`FOOD-AND-HUNGER.md`).

- On peaceful, hunger never harms the player.
- On easy and medium, an empty hunger bar hurts the player, but never kills them.
- On hard, an empty hunger bar can kill the player.
- A harder level never makes hunger fall more slowly than an easier one, and never makes starvation hurt less.

### Hostile creatures

Creatures are part of the MVP (`MOBS.md`). How damage works is the damage rule in `TOOLS-AND-WEAPONS.md`.

- On peaceful, no hostile creatures appear. Hostile creatures already in the world vanish when the world is set to peaceful.
- On easy, medium and hard, hostile creatures appear.
- A harder level never has fewer hostile creatures than an easier one, and its hostile creatures never deal less damage to the player.
- Difficulty does not change friendly creatures, and it does not change the damage the player deals to any creature (`MOBS.md`, `TOOLS-AND-WEAPONS.md`).

## Numbers

- This file states only the order of the levels. How fast health comes back, how fast hunger falls, how much starvation hurts, how many hostile creatures appear and how much they hurt the player are numbers in `GAME-SPEC.md`.

## Open questions

- Does difficulty change the damage from falls and from running out of air in the MVP? Today the MVP effects are health regeneration, hunger and hostile creatures.
- Can the difficulty of an existing world be changed in the MVP, before admin commands exist? Who may change it?
- Does difficulty apply in creative mode? (Same question as in `GAME-MODES.md`.)
- Does hunger fall at all on peaceful? (Same question as in `FOOD-AND-HUNGER.md`.)

## Sources

- Operator brief, 2026-12-09 (four levels: peaceful, easy, medium and hard), and the operator decision that difficulty is in the MVP.
- Operator decision, 2026-12-09: food and hunger are part of the MVP, so the hunger rules here now apply.
- Operator decision, 2026-12-09: creatures, and tools and weapons, are part of the MVP, so the hostile-creature rules here now apply (formerly waiting for the proposal `proposals/MOBS.md`, now removed).
- The order of levels, the peaceful rules and the starvation rules: spec writer's own design, inspired by the reference game; no reference material was read or copied.

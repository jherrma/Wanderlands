# Difficulty

This file states the difficulty levels and what each one changes. It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `game-mechanics/README.md`, which the operator writes.

## Levels

- The game has four difficulty levels. From easiest to hardest: peaceful, easy, medium and hard.
- Each world has one difficulty. It is the same for every player in that world.
- The difficulty is chosen when the world is created (`WORLD.md`).
- The player can change the difficulty at any time in the in-game menu (`MENUS.md`). The change takes effect at once.
- Difficulty applies in survival mode. In creative mode it decides which creatures appear, but the player cannot be hurt and hunger does not fall there (`GAME-MODES.md`).
- Difficulty changes only the points below. It does not change damage from falls, from running out of air under water, from fire, burning or lava (`TOOLS-AND-WEAPONS.md`), and it does not change how fire spreads (`FIRE.md`).
- Difficulty does not change drowning. In survival mode the player can drown on every level, peaceful included (`FLUIDS.md`). Only in creative mode can the player not drown (`GAME-MODES.md`).

## The rule for every level

A harder level is never kinder to the player than an easier one, in every point below.

## What difficulty changes in the MVP

### Health regeneration

- The player's health comes back over time on every level (`PLAYER.md`, `FOOD-AND-HUNGER.md`).
- On peaceful, health comes back even without food. On easy, medium and hard, it comes back only while the player is fed well enough. On every level it stops while the player's air is empty under water (`FLUIDS.md`, Air under water).
- On peaceful it comes back at least as fast as on any other level. A harder level never regenerates health faster than an easier one.
- Easy, medium and hard heal by the same rules and at the same speed. Peaceful heals at least as fast as they do, and also without food. The speeds are numbers in `game-mechanics/PLAYER.md`.

### Hunger

Hunger is part of the MVP (`FOOD-AND-HUNGER.md`).

- On peaceful, hunger does not fall: the hunger bar stays full, saturation does not fall either, and hunger never harms the player.
- On easy, an empty hunger bar hurts the player, but never kills them.
- On medium and hard, an empty hunger bar can kill the player.
- A harder level never makes hunger fall more slowly than an easier one, and never makes starvation hurt less.

### Hostile creatures

Creatures are part of the MVP (`MOBS.md`). How damage works is the damage rule in `TOOLS-AND-WEAPONS.md`.

- On peaceful, no hostile creatures appear. Hostile creatures already in the world vanish when the world is set to peaceful.
- On easy, medium and hard, hostile creatures appear where the light level is at or below a certain value (`MOBS.md`, `BLOCKS.md`). The archer follows the same rule. The value is the same on every level; it is data in `game-mechanics/CREATURES.md` (Creatures: appearing and vanishing).
- A harder level never has fewer hostile creatures than an easier one, and its hostile creatures never deal less damage to the player.
- Difficulty does not change friendly creatures, and it does not change the damage the player deals to any creature (`MOBS.md`, `TOOLS-AND-WEAPONS.md`).
- Wolves, the neutral creatures, appear on every level, peaceful included, and a wolf that the player hurts fights back on every level, peaceful included (`MOBS.md`).
- Difficulty does not change how hard a wolf bites (`MOBS.md`).

## Numbers

- This file states only the order of the levels. How fast health comes back, how fast hunger falls, how much starvation hurts, how many hostile creatures appear and how much they hurt the player are numbers in `game-mechanics/README.md`.

## Open questions

- When a world is set to peaceful while the player's hunger bar is not full, does the bar fill up at once, or does it only stop falling?
- In multiplayer, which players may change the difficulty of a shared world? (Multiplayer is not in the MVP, `MULTIPLAYER.md`.)

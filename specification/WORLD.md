# World

This file states how worlds are made, saved and loaded, and how time passes in them.

## Scale

- One block is a cube of one metre by one metre by one metre. This is the foundation of the world's scale.
- Every other size in the game is stated in metres or as a multiple of one block. This includes the player's size, the size of creatures and items, distances, and the size of the area the player sees.
- Distances in the world, such as those counted in the world statistics (`STATS.md`), are measured on this scale.

## Seeds and generation

- Every world has a seed.
- World generation depends only on the seed and the game version.
- The same seed and game version give the same terrain on every platform, for every player and on every server.
- Players can start a new world from a chosen seed or a random one.
- The player can see the seed of a world they are allowed to manage, so they can share it.
- Biomes are part of generation and follow the same rules (`BIOMES.md`).

## Saves

- Saved worlds load back exactly as they were saved: blocks, creatures, items, players, time of day and settings.
- A damaged save is reported to the player and never crashes the game.

## Day and night

- Each world has a time of day that moves from day to night and back.
- Light in the open world follows the time of day.
- The time of day is the same for every player in a world. The server decides it.
- Hostile creatures appear more often in the dark (`MOBS.md`).
- How long a day lasts is data in `GAME-SPEC.md`.

## Open questions

- Must a world saved by an older game version load in a newer one, and if so, how far back?

## Sources

- The former root specification file, agreed by the operator on 2026-12-09 (section World).
- Operator brief, 2026-12-09.
- Day and night: spec writer's own design, inspired by the reference game; no reference material was read or copied.

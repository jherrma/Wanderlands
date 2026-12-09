# World

This file states how worlds are made, saved and loaded, which terrain features they hold, and how time passes in them. It is part of the MVP (`SPECIFICATION.md`).

## Scale

- One block is a cube of one metre by one metre by one metre. This is the foundation of the world's scale.
- Every other size in the game is stated in metres or as a multiple of one block. This includes the player's size, the size of items, distances, and the size of the area the player sees.

## Seeds and generation

- Every world has a seed.
- World generation depends only on the seed and the game version.
- The same seed and game version give the same terrain on every platform and for every player.
- Players can start a new world from a chosen seed or a random one, and choose its game mode and difficulty (`GAME-MODES.md`, `DIFFICULTY.md`).
- The player can see the seed of their world, so they can share it.
- Biomes are part of generation and follow the same rules (`BIOMES.md`).
- Creatures are not decided by the seed, even those placed when new land is made. Where creatures appear and how many appear are not linked to the seed, so the same seed need not give the same creatures (`MOBS.md`).

## Terrain

- The world has a sea level. Land below it is under water, so the world has seas, lakes and coasts.
- The land has plains, hills, mountains and valleys. Its surface is covered by the blocks that suit its biome, such as grass over dirt (`BLOCKS.md`).
- Below the surface the world is mostly stone. Dirt, sand and gravel lie in pockets and layers.
- Trees grow on suitable ground, in numbers that suit the biome.
- Ore is hidden in the stone: coal, iron, copper, gold and diamond. Each kind lies at the depths and in the amounts where it is meant to be found, so the player must dig down to find the rarer ones. Where each kind lies is data in `GAME-SPEC.md`.

### Caves

- Caves are open spaces under the ground, of varied shapes and sizes. Some reach the surface, so the player can walk in.
- Caves are part of generation, the same for the same seed.
- Ore is often exposed in cave walls, so exploring caves is a way to find it.

### Ravines

- Ravines are long, deep, narrow cuts in the land. They can open to the surface and reach far down.
- Ravines are part of generation, the same for the same seed.

### Bedrock

- The bottom layer of the world is bedrock. The player cannot break it, so nobody can dig out of the bottom of the world.
- Bedrock is the same on every platform for the same seed.

## Saves

- Saved worlds load back exactly as they were saved: blocks, items, the player, time of day and settings. Hostile creatures and the arrows the archer shot are not saved (`MOBS.md`).
- A damaged save is reported to the player and never crashes the game.
- The player saves the world from the in-game menu, with **Save** or **Save and quit** (`MENUS.md`).
- The game can also save the world automatically every few minutes. The player sets how often in the settings (`MENUS.md`); the choices are open numbers in `GAME-SPEC.md`.

## Day and night

Day and night are part of the MVP.

- Each world has a time of day that moves from day to night and back, in a repeating cycle.
- The sky has a sun and a moon. The sun crosses the sky by day and the moon by night, so the player can tell the time of day by looking up.
- Light in the open world follows the time of day: bright sunlight by day, dim moonlight by night (`BLOCKS.md`). The light of the moon is dim enough that hostile creatures appear in the open at night, where the light level falls low enough (`MOBS.md`).
- How long a day lasts is data in `GAME-SPEC.md`.

## Open questions

- Must a world saved by an older game version load in a newer one, and if so, how far back?
- How deep and how high is the world, and how far from the player is the world made and shown? (Numbers for `GAME-SPEC.md`.)

## Sources

- The former root specification file, agreed by the operator on 2026-12-09 (section World).
- Operator brief, 2026-12-09, and the MVP decision of the operator (caves, ravines, bedrock and ore as MVP terrain).
- Operator answer, 2026-12-09: there is a sun and a moon, and a day and night cycle, in the MVP.
- Operator answer, 2026-12-09 (second round): auto-save every few minutes can be set in the settings.
- Operator answer, 2026-12-09 (fourth round): hostile creatures appear when the light level falls below a value.
- Operator answer, 2026-12-09 (fifth round): arrows that were shot are not part of a saved game.
- Operator answer, 2026-12-09 (sixth round): creatures need not spawn the same for the same seed; where and how many appear are not linked to the seed.
- Terrain, day and night: spec writer's own design, inspired by the reference game; no reference material was read or copied.

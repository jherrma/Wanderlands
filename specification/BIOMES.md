# Biomes

This file states what biomes are, how they are placed in the world, and what each one gives the player.

## What a biome is

- A biome is a region of the world with its own character: the shape of its land, the blocks on its surface, its plants and trees, its weather, its creatures and its resources.
- A player can tell which biome they are in by looking around.
- Every biome gives the player a reason to visit it: a material, a plant, a food, a creature or a view that is rare or missing elsewhere.

## How biomes are placed

- Biomes are part of world generation. The same seed and game version give the same biomes in the same places (`WORLD.md`).
- The world has a climate that changes slowly across the land, from cold to warm and from dry to wet. Each biome sits where the climate suits it.
- Neighbouring biomes fit together. A cold region does not border a hot, dry one directly; the change between them is gradual.
- Borders between biomes look natural. The land, plants and colours blend across a border instead of changing in a straight line.
- Biomes are large enough to feel like places, and varied enough that a player who travels meets several kinds.

## How biomes change with the world

- Height changes a biome. High ground is colder than low ground, so mountain tops can hold snow while their feet do not.
- Water shapes biomes. Seas, lakes, rivers and coasts have their own plants, creatures and surface blocks.
- Underground, caves have their own character, which may differ from the biome above them.
- After generation, biomes stay where they are. Only the players change the blocks in them.

## What biomes give the player

- **Terrain:** flat land, hills, mountains, valleys, coasts and water, each in the biomes that suit them.
- **Plants:** each biome grows its own trees, grasses, flowers and crops. Some wood and plants are found only in some biomes.
- **Weather:** wet biomes get rain, cold biomes get snow, and dry biomes stay dry.
- **Creatures:** each biome has its own set of friendly creatures, and the hostile creatures that suit it (`MOBS.md`).
- **Resources:** stone, ores, sand, clay and other materials appear more or less often by biome, so a player has a reason to travel.

## Names and data

- Biome names are our own and are recorded in `FEATURE-NAMES.md` (`ORIGINALITY.md`). Plain words such as forest, desert or swamp may be used to describe a biome, but a biome's name is not taken from another game.
- The list of biomes, and what each one holds, is data in `GAME-SPEC.md`, which the operator writes.

## Open questions

- Does the first release have weather (rain and snow), or do biomes start without it?
- Does the first release have biomes underground and in the sea, or only on land?

## Sources

- Operator brief, 2026-12-09 (biomes like those of the reference game, in our own words).
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

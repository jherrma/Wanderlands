# World

World height, chunks, simulation and view distance, ore, caves and ravines, and flowers. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## World height

- The lowest level is level 0. Bedrock is at level 0 (`specification/BLOCKS.md`, `specification/WORLD.md`).
- The usual surface height is level 64.
- Sea level is level 64 (2 to the power of 6), the same as the usual surface height.
- The highest level is level 511. The world has no levels above it.
- Height in levels: 512, from level 0 to level 511 (2 to the power of 9).

## Chunks

- The world is grouped into chunks of 16 by 16 blocks (2 to the power of 4), each reaching the full height of the world, from bedrock at level 0 to the highest level (`specification/WORLD.md`).

## Simulation distance

The simulation distance is the distance from the player within which a furnace keeps working while the player is away (`specification/BLOCKS.md`). The view distance is how far from the player the world is shown. The player sets both in the settings; they are performance settings (`specification/MENUS.md`).

- The simulation distances the player can choose: 9, 25, 49 and 81 chunks (see Chunks). Not powers of two: they are the odd squares from 3 by 3 to 9 by 9 chunks.
- A new player starts with a simulation distance of 25 chunks.
- The view distances the player can choose are the same: 9, 25, 49 and 81 chunks.
- A new player starts with a view distance of 25 chunks. Status: operator.

## Ore

Where each ore lies, and how large its veins are (`specification/WORLD.md`, `specification/BLOCKS.md`). The levels are the template's, whose world runs from level -64 to level 320; this world runs from level 0 to level 511 (World height), so how they map onto this world's levels is open.

| Ore | Levels | Largest vein | Status |
|---|---|---|---|
| Coal | 0 to 192, most common; 136 to 320, less common | 37 blocks | template |
| Iron | -24 to 56 and 80 to 384, most common; small veins at -64 to 72 | 13 blocks | template |
| Copper | -16 to 112 | 16 blocks | template |
| Gold | -64 to 32; in some biomes also 32 to 256 | 13 blocks | template |
| Diamond | -64 to 16, densest near the bottom | 5, 10 or 23 blocks, by vein size | template |

Open numbers, not yet decided:
- How the template levels map onto this world's levels 0 to 511.
- In which biomes, if any, gold also lies at the higher levels.

## Caves and ravines

`specification/WORLD.md` (Caves, Ravines).

- A ravine is 85 to 127 blocks long, usually under 15 blocks wide, and up to 62 blocks deep. It starts at a level from 10 to 72, in the template's levels (see Ore). Status: template.
- A cave tunnel is 85 to 112 blocks long, 2 to 38 blocks wide and 1 to 36 blocks high. Status: template.
- One cave in four has a main room. A main room is about 1 to 14 blocks high and 5 to 15 blocks across. Status: template.

Open numbers, not yet decided:
- How often caves and ravines occur.

## Flowers

Which flowers grow where (`specification/BLOCKS.md`, `specification/BIOMES.md`):
- Plains: dandelion, poppy, azure bluet, oxeye daisy and cornflower; tulips in rare patches. Status: template.
- Forest: dandelion, poppy and lily of the valley. Status: template.

These are real flower names. Once the operator confirms the kinds, they are recorded in `FEATURE-NAMES.md` (Terrain and resources). Which flowers grow in the other biomes is open.

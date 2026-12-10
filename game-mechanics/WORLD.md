# World

World height, chunks, simulation and view distance, ore, and caves and ravines. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md). Which flowers grow where is in [FLOWERS.md](FLOWERS.md); the order of the generation steps is in [WORLD-GENERATION.md](WORLD-GENERATION.md); biomes are in [BIOMES.md](BIOMES.md).

The keys in square brackets name the source of each value; the pull request that added a value explains its key.

## World height

- The lowest level is level 0. Bedrock is at level 0 (`specification/BLOCKS.md`, `specification/WORLD.md`).
- The usual surface height is level 64.
- Sea level is level 64 (2 to the power of 6), the same as the usual surface height.
- The highest level is level 511. The world has no levels above it.
- Height in levels: 512, from level 0 to level 511 (2 to the power of 9).

## Reference heights

The heights of the reference game's surface world and its other worlds. They are given in the reference game's levels, which differ from this world's (World height). Status: template, for the reference game; how they map onto this world's levels is open.

- The world's blocks run from level -64 to level 319: level 319 is the highest level where a block can be placed [H].
- The land that generation makes reaches at most level 256 [H].
- Sea level is given as 62 when counted by the bottom face of the highest water block, and as 63 when counted by its top face [H]. The sea biomes are water up to level 63 [B]. Which way of counting this world uses is open.
- Bedrock, surface world [H]:

| Levels | Bedrock |
|---|---|
| -64 | a full layer |
| -63 | a full layer in one edition, a partial layer in the other |
| -62 to -59 | partial layers, mixed with stone |

- In the surface world, air that generation leaves below level -54 is replaced by lava [L]. See also [Lava: where it is found](FLUIDS.md).
- The reference game's hot underworld (not in the MVP) [H][L]: bedrock is a full floor at level 0, partial at levels 1 to 4, partial at levels 123 to 126 and a full roof at level 127. Its lava sea lies at level 31.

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

How generation places veins, in the reference game's levels [OF]. "Vein size" is the size number the reference game gives each vein; "tries per chunk" is how many veins it tries to place in each chunk; "triangle" means veins are most common at the middle of the range and thin out towards both ends, "uniform" means they are equally common over the whole range. Status: template, except where marked.

| Ore | Vein size | Tries per chunk | Levels | Spread | In the MVP | Status |
|---|---|---|---|---|---|---|
| Coal | 17 | 20 | 0 to 192 | triangle | yes | template |
| Copper | 10 | 16 | -16 to 112 | triangle | yes | template |
| Iron | 9 in one edition, 10 in the other | 10 | -64 to 72 | uniform | yes | vein size open; rest template |
| Gold | 9 | 4 | -64 to 32 | triangle | yes | template |
| Diamond | 4 | 7 | -64 to 16 | triangle | yes | template |
| Red dust ore (a made-up mineral) | 8 | 4 | -64 to 15 | uniform | no | template |
| Lapis lazuli ore | 7 | 2 | -32 to 32 | triangle | no | template |
| Emerald ore, in mountain biomes only | 3 | 100 | -16 to 480 | triangle | no | template |

Pockets of other blocks in the stone, placed the same way [OF]:

| Block | Vein size | Tries per chunk | Levels | In the MVP | Status |
|---|---|---|---|---|---|
| Dirt | 33 | 7 | 0 to 160 | yes | template |
| Gravel | 33 | 14 | -64 to 320 | yes | template |
| Granite, diorite and andesite, each | 64 | 2 | 0 to 60 | no | template |
| Tuff | 64 | 2 | -64 to 0 | no | template |
| Clay, in the lush cave biome | 33 | 46 | -64 to 256 | no | template |

Ore of the reference game's hot underworld (not in the MVP) [OF]: a quartz ore, vein size 14, 16 tries per chunk, levels 10 to 117; a gold ore of the underworld, vein size 10, 10 tries per chunk, levels 10 to 117; a rare heat-proof metal ore, 1 try per chunk, levels 8 to 119. Status: template, for the reference game.

Open numbers, not yet decided:
- How the template levels map onto this world's levels 0 to 511.
- In which biomes, if any, gold also lies at the higher levels.
- Which edition's vein size counts for iron: 9 or 10.
- The coal, iron and gold rows of the first table name more level ranges than the second table; whether the second table lists only one of several vein kinds per ore is not stated.

## Caves and ravines

`specification/WORLD.md` (Caves, Ravines).

- A ravine is 85 to 127 blocks long, usually under 15 blocks wide, and up to 62 blocks deep. It starts at a level from 10 to 72, in the template's levels (see Ore). Status: template [CV].
- A cave tunnel is 85 to 112 blocks long, 2 to 38 blocks wide and 1 to 36 blocks high. Status: template [CV].
- One cave in four has a main room. A main room is about 1 to 14 blocks high and 5 to 15 blocks across. Status: template [CV].
- Carved caves lie between levels -56 and 180, in the template's levels, and are more likely between -56 and 47. Status: template [CV].
- Besides the carved caves and ravines, the reference game makes three kinds of cave from noise [CV]: large open caverns, long winding tunnels, and very thin winding tunnels. Status: template. Their sizes were not found.

Open numbers, not yet decided:
- How often caves and ravines occur: not found [CV].
- Whether the MVP has the three noise-made cave kinds, and their sizes.

# World

World height, land shape, chunks, simulation and view distance, ore, and caves and ravines. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md). Which flowers grow where is in [FLOWERS.md](FLOWERS.md); the order of the generation steps is in [WORLD-GENERATION.md](WORLD-GENERATION.md); biomes are in [BIOMES.md](BIOMES.md).

The keys in square brackets name the source of each value; the pull request that added a value explains its key.

## World height

- The world is 256 blocks tall: levels 0 to 255. Status: operator.
- The lowest level is level 0. Bedrock is at level 0 (`specification/BLOCKS.md`, `specification/WORLD.md`). Status: operator.
- The highest level is level 255. The world has no levels above it, and blocks can be placed up to it. Status: operator.
- Sea level is level 62. A level is counted at the bottom face of the blocks in it, so the topmost water block of the sea lies at level 62. Status: operator.
- The usual surface height is level 64.
- Land rises to level 192 on the highest mountains, and to 116 to 136 on smaller mountains. Status: operator.
- Generated like the reference game before version 1.18 (world height 256); its numbers are being researched. Status: operator.

## Land shape

`specification/WORLD.md` (Terrain).

- The land is a 2D height map for now: each column of the world has one surface height, and the land is solid below it and open above it. Generation makes no overhangs, arches or floating land, so no cave opens to the sky under an overhang. Caves and ravines are carved out of the land afterwards and are unchanged by this ([Caves and ravines](#caves-and-ravines)). Status: operator.
- Rivers are cut where the land's valleys are: where the peaks-and-valleys value of the terrain parameters is in its valleys, the land is cut down and water fills it, as in the reference game. Status: operator. The width and depth of rivers belong to the parameter design: open, see issue #27 ([Biome placement](BIOMES.md)).

## Reference heights

How the reference game's heights map onto this world's levels.

- Level rule: this world's levels are the reference game's levels as they were before version 1.18, when its world was 256 blocks tall: its bottom layer, where its bedrock lies, is level 0 in both. The values in `game-mechanics/` that were taken from the reference game's later, taller world are given here at that world's own level (its level, not its level plus 64), cut to this world's range; the deep levels counted from bedrock (the deep lava, the lowest carved caves, lava in caves and canyons) keep their height above bedrock. This holds until the numbers of the world before 1.18 are researched. Status: operator.
- The reference game's limits on how high land is made and how high blocks can be placed do not apply. Blocks can be placed up to the highest level of this world, level 255 (World height). Status: operator.
- Bedrock, surface world [H]. Status: operator.

| Levels | Bedrock |
|---|---|
| 0 | a full layer |

- In the surface world, air that generation leaves below level 10 is replaced by lava [L]. Status: template. See also [Lava: where it is found](FLUIDS.md).
- Generation places lava nowhere else in the MVP (`specification/WORLD.md`, Caves). Status: operator.
- Not in the MVP: the reference game's hot underworld. Its levels are not recorded here, and the level rule does not apply to it.

## Chunks

- The world is grouped into chunks of 16 by 16 blocks (2 to the power of 4), each reaching the full height of the world, from bedrock at level 0 to the highest level, level 255: 256 blocks (`specification/WORLD.md`).

## Simulation distance

The simulation distance is the distance from the player within which a furnace keeps working while the player is away (`specification/BLOCKS.md`). The view distance is how far from the player the world is shown. The player sets both in the settings; they are performance settings (`specification/MENUS.md`).

- The simulation distances the player can choose: 9, 25, 49 and 81 chunks (see Chunks). Not powers of two: they are the odd squares from 3 by 3 to 9 by 9 chunks.
- A new player starts with a simulation distance of 25 chunks.
- The view distances the player can choose are the same: 9, 25, 49 and 81 chunks.
- A new player starts with a view distance of 25 chunks. Status: operator.
- New chunks are generated as soon as the player needs them within the simulation distance (`specification/WORLD.md`, Seeds and generation). Status: operator.

## Ore

Where each ore lies, and how large its veins are (`specification/WORLD.md`, `specification/BLOCKS.md`). All levels are this world's, by the level rule (Reference heights).

No ore or pocket lies above level 192, the top of the highest mountain. Where the reference game places one higher, it is cut to 192. Status: operator.

| Ore | Levels | Largest vein | Status |
|---|---|---|---|
| Coal | 0 to 192, most common; 136 to 192, less common | 37 blocks | template |
| Iron | 0 to 56 and 80 to 192, most common; small veins at 0 to 72 | 13 blocks | template |
| Copper | 0 to 112 | 16 blocks | template |
| Gold | 0 to 31; in some biomes also 32 to 79 | 13 blocks | template |
| Diamond | 0 to 15, densest near the bottom | 5, 10 or 23 blocks, by vein size | template |

Vein shape: a vein is 4 to 16 blocks, in an irregular form in the stone, not a cube. Status: operator (estimate; the exact size of each ore's vein is still open).

How generation places veins [OF]. "Vein size" is the size number the reference game gives each vein; "tries per chunk" is how many veins it tries to place in each chunk; "triangle" means veins are most common at the middle of the range and thin out towards both ends, "uniform" means they are equally common over the whole range. Status: template, except where marked.

| Ore | Vein size | Tries per chunk | Levels | Spread | In the MVP | Status |
|---|---|---|---|---|---|---|
| Coal | 17 | 20 | 0 to 192 | triangle | yes | template |
| Copper | 10 | 16 | 0 to 112 | triangle | yes | template |
| Iron | 9 in one edition, 10 in the other | 10 | 0 to 72 | uniform | yes | vein size open; rest template |
| Gold | 9 | 4 | 0 to 31 | triangle | yes | template |
| Diamond | 4 | 7 | 0 to 15 | triangle | yes | template |
| Red dust ore (a made-up mineral) | 8 | 4 | 0 to 15 | uniform | no | template |
| Lapis lazuli ore | 7 | 2 | 0 to 32 | triangle | no | template |
| Emerald ore, in mountain biomes only | 3 | 100 | 0 to 192, most common at 138 | triangle | no | template |

Pockets of other blocks in the stone, placed the same way [OF]:

| Block | Vein size | Tries per chunk | Levels | In the MVP | Status |
|---|---|---|---|---|---|
| Dirt | 33 | 7 | 0 to 160 | yes | template |
| Gravel | 33 | 14 | 0 to 192 | yes | template |
| Granite, diorite and andesite, each | 64 | 2 | 0 to 60 | no | template |
| Tuff | 64 | 2 | 0 | no | template |
| Clay, in the lush cave biome | 33 | 46 | 0 to 192 | no | template |


Open numbers, not yet decided:
- In which biomes, if any, gold also lies at the higher levels.
- The exact vein size of each ore, within 4 to 16 blocks: open. Tries per chunk: open.
- The coal, iron and gold rows of the first table name more level ranges than the second table; whether the second table lists only one of several vein kinds per ore is not stated.
- Iron's highest level is 192 by the cap above, so the reference's 384 and 63 no longer apply. The reference heights [H] give emerald in mountain biomes two lowest levels, -16 (cut to 0) and, in an older entry, 31; the table uses 0. Which holds is open.
- Emerald's most common level, 138, is a derived value: the reference gives no level for it.

## Caves and ravines

`specification/WORLD.md` (Caves, Ravines).

- Caves and ravines stretch across several chunks; neither is limited to the chunk it starts in. Status: operator.
- A cave occurs once per 256 square chunks, and a ravine occurs once per 256 square chunks: on average one of each starts in an area of 256 chunks, 16 by 16 chunks (see Chunks). Status: operator.
- A ravine is 85 to 127 blocks long, usually under 15 blocks wide, and up to 62 blocks deep. It starts at a level from 10 to 72. Status: template [CV].
- A cave tunnel is 85 to 112 blocks long, 2 to 38 blocks wide and 1 to 36 blocks high. Status: template [CV].
- One cave in four has a main room. A main room is about 1 to 14 blocks high and 5 to 15 blocks across. Status: template [CV].
- Carved caves lie between levels 8 and 180, and are more likely between 8 and 47. Status: template [CV].
- Besides the carved caves and ravines, the reference game makes three kinds of cave from noise [CV]: large open caverns, long winding tunnels, and very thin winding tunnels. Status: template. Their sizes were not found.
- The MVP has large open caverns and long thin winding caves besides the carved tunnels, rooms and ravines (`specification/WORLD.md`, Caves). Status: operator.

Open numbers, not yet decided:
- The level a ravine starts at: the template's 10 to 72 is not yet confirmed.
- The sizes of the large open caverns and the long thin winding caves.

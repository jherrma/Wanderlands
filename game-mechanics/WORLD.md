# World

World height, chunks, simulation and view distance, ore, and caves and ravines. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md). Which flowers grow where is in [FLOWERS.md](FLOWERS.md); the order of the generation steps is in [WORLD-GENERATION.md](WORLD-GENERATION.md); biomes are in [BIOMES.md](BIOMES.md).

The keys in square brackets name the source of each value; the pull request that added a value explains its key.

## World height

- The lowest level is level 0. Bedrock is at level 0 (`specification/BLOCKS.md`, `specification/WORLD.md`).
- The usual surface height is level 64.
- Land rises to level 256 on the highest mountains, and to 180 to 200 on smaller mountains. Status: operator.
- Sea level is level 126, the reference game's sea level 62 by the level rule (Reference heights). A level is counted at the bottom face of the blocks in it, so the topmost water block of the sea lies at level 126. Status: operator.
- The highest level is level 511. The world has no levels above it.

## Reference heights

How the reference game's heights map onto this world's levels, and the reference game's heights in this world's levels.

- Level rule: this world's level is the reference game's level plus 64. The reference game's bottom layer, where its bedrock lies, is its level -64, so it is this world's level 0. Every level taken from the reference game in `game-mechanics/` is given in this world's levels by this rule. Status: operator.
- The reference game's limits on how high land is made and how high blocks can be placed do not apply. Blocks can be placed up to the highest level of this world, level 511 (World height). Status: operator.
- Bedrock, surface world [H]. Status: template.

| Levels | Bedrock |
|---|---|
| 0 | a full layer |
| 1 to 5 | partial layers, mixed with stone |

- In the surface world, air that generation leaves below level 10 is replaced by lava [L]. Status: template. See also [Lava: where it is found](FLUIDS.md).
- Not in the MVP: the reference game's hot underworld. Its levels are not recorded here, and the level rule does not apply to it.

## Chunks

- The world is grouped into chunks of 16 by 16 blocks (2 to the power of 4), each reaching the full height of the world, from bedrock at level 0 to the highest level (`specification/WORLD.md`).

## Simulation distance

The simulation distance is the distance from the player within which a furnace keeps working while the player is away (`specification/BLOCKS.md`). The view distance is how far from the player the world is shown. The player sets both in the settings; they are performance settings (`specification/MENUS.md`).

- The simulation distances the player can choose: 9, 25, 49 and 81 chunks (see Chunks). Not powers of two: they are the odd squares from 3 by 3 to 9 by 9 chunks.
- A new player starts with a simulation distance of 25 chunks.
- The view distances the player can choose are the same: 9, 25, 49 and 81 chunks.
- A new player starts with a view distance of 25 chunks. Status: operator.

## Ore

Where each ore lies, and how large its veins are (`specification/WORLD.md`, `specification/BLOCKS.md`). All levels are this world's, mapped from the reference game's by the level rule (Reference heights).

No ore or pocket lies above level 256, the top of the highest mountain. Where the reference game places one higher, it is cut to 256. Status: operator.

| Ore | Levels | Largest vein | Status |
|---|---|---|---|
| Coal | 64 to 256, most common; 200 to 256, less common | 37 blocks | template |
| Iron | 40 to 120 and 144 to 256, most common; small veins at 0 to 136 | 13 blocks | template |
| Copper | 48 to 176 | 16 blocks | template |
| Gold | 0 to 95; in some biomes also 96 to 143 | 13 blocks | template |
| Diamond | 0 to 79, densest near the bottom | 5, 10 or 23 blocks, by vein size | template |

How generation places veins [OF]. "Vein size" is the size number the reference game gives each vein; "tries per chunk" is how many veins it tries to place in each chunk; "triangle" means veins are most common at the middle of the range and thin out towards both ends, "uniform" means they are equally common over the whole range. Status: template, except where marked.

| Ore | Vein size | Tries per chunk | Levels | Spread | In the MVP | Status |
|---|---|---|---|---|---|---|
| Coal | 17 | 20 | 64 to 256 | triangle | yes | template |
| Copper | 10 | 16 | 48 to 176 | triangle | yes | template |
| Iron | 9 in one edition, 10 in the other | 10 | 0 to 136 | uniform | yes | vein size open; rest template |
| Gold | 9 | 4 | 0 to 95 | triangle | yes | template |
| Diamond | 4 | 7 | 0 to 79 | triangle | yes | template |
| Red dust ore (a made-up mineral) | 8 | 4 | 0 to 79 | uniform | no | template |
| Lapis lazuli ore | 7 | 2 | 32 to 96 | triangle | no | template |
| Emerald ore, in mountain biomes only | 3 | 100 | 48 to 256, most common at 202 | triangle | no | template |

Pockets of other blocks in the stone, placed the same way [OF]:

| Block | Vein size | Tries per chunk | Levels | In the MVP | Status |
|---|---|---|---|---|---|
| Dirt | 33 | 7 | 64 to 224 | yes | template |
| Gravel | 33 | 14 | 0 to 256 | yes | template |
| Granite, diorite and andesite, each | 64 | 2 | 64 to 124 | no | template |
| Tuff | 64 | 2 | 0 to 64 | no | template |
| Clay, in the lush cave biome | 33 | 46 | 0 to 256 | no | template |


Open numbers, not yet decided:
- In which biomes, if any, gold also lies at the higher levels.
- Which edition's vein size counts for iron: 9 or 10.
- The coal, iron and gold rows of the first table name more level ranges than the second table; whether the second table lists only one of several vein kinds per ore is not stated.
- Iron's highest level is 256 by the cap above, so the reference's 448 and 127 no longer apply. The reference heights [H] give emerald in mountain biomes two lowest levels, 48 and, in an older entry, 95; the table uses 48. Which holds is open.
- Emerald's most common level, 202, is the reference's 296 scaled to the new top of 256. The reference gives no level for it, so this is a derived value.

## Caves and ravines

`specification/WORLD.md` (Caves, Ravines).

- A ravine is 85 to 127 blocks long, usually under 15 blocks wide, and up to 62 blocks deep. It starts at a level from 74 to 136. Status: template [CV].
- A cave tunnel is 85 to 112 blocks long, 2 to 38 blocks wide and 1 to 36 blocks high. Status: template [CV].
- One cave in four has a main room. A main room is about 1 to 14 blocks high and 5 to 15 blocks across. Status: template [CV].
- Carved caves lie between levels 8 and 244, and are more likely between 8 and 111. Status: template [CV].
- Besides the carved caves and ravines, the reference game makes three kinds of cave from noise [CV]: large open caverns, long winding tunnels, and very thin winding tunnels. Status: template. Their sizes were not found.

Open numbers, not yet decided:
- How often caves and ravines occur: not found [CV].
- Whether the MVP has the three noise-made cave kinds, and their sizes.

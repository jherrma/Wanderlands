# World

World height, land shape, terrain height, rivers, noise scales, chunks, simulation and view distance, distance fog, the sky and clouds, ore, and caves and ravines. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md). Which flowers grow where is in [FLOWERS.md](FLOWERS.md); the order of the generation steps is in [WORLD-GENERATION.md](WORLD-GENERATION.md); biomes are in [BIOMES.md](BIOMES.md).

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
- Rivers are cut where the land's valleys are: where the peaks-and-valleys value of the terrain parameters is in its valleys, the land is cut down and water fills it. Status: operator. The width and depth of rivers: starting values in [Rivers](#rivers) (issue #27).

## Terrain height

How high the surface of each column lies, from the noise values of [Biomes: terrain parameters](BIOMES.md) (`specification/WORLD.md`, Terrain). Starting values for the first terrain generator; the operator calibrates them later. Every value in this section has the status: open, starting value, subject to calibration.

The surface level of a column is the level of its topmost block of land. It is worked out in three parts, then rounded down to a whole level and capped at level 192 (in the desert at level 116, see Desert below):

surface level = base height (C) + inland share (C) × relief (E) × peak share (PV)

Between two rows of each table below, the value changes in a straight line, so the land has no steps at a band edge. Status: open, starting value, subject to calibration.

Base height, from continentalness:

| Continentalness (C) | Base height (level) | Where | Status |
|---|---|---|---|
| -1 | 24 | deepest sea floor, 38 blocks under water | open, starting value, subject to calibration |
| -0.455 | 40 | edge of deep sea and sea, 22 blocks under water | open, starting value, subject to calibration |
| -0.19 | 60 | edge of the sea and the coast, 2 blocks under water | open, starting value, subject to calibration |
| -0.11 | 64 | inland edge of the coast: the usual surface height | open, starting value, subject to calibration |
| 0.03 | 66 | edge of near and mid inland | open, starting value, subject to calibration |
| 0.3 | 70 | edge of mid and far inland | open, starting value, subject to calibration |
| 1 | 72 | farthest inland | open, starting value, subject to calibration |

Inland share, from continentalness: 0 where C is -0.19 or less, rising in a straight line to 1 at C 0.03, and 1 above it. So the sea floor (the ocean biome, C below -0.19) is the base height alone and always lies at level 60 or lower, below sea level; the land rises only on the coast and inland. Status: open, starting value, subject to calibration.

Relief, from erosion: the most the land rises above its base height.

| Erosion (E) | Relief (blocks) | Highest surface far inland (base 72) | Status |
|---|---|---|---|
| -1 | 120 | 192: the highest mountains | open, starting value, subject to calibration |
| -0.78 | 64 | 136: the top of the smaller mountains (116 to 136) | open, starting value, subject to calibration |
| -0.375 | 44 | 116: the highest land outside the mountains | open, starting value, subject to calibration |
| -0.2225 | 24 | 96: hills | open, starting value, subject to calibration |
| 0.05 | 12 | 84: low hills | open, starting value, subject to calibration |
| 0.45 | 4 | 76: gently rolling land | open, starting value, subject to calibration |
| 1 | 2 | 74: flat land | open, starting value, subject to calibration |

Peak share, from peaks and valleys: 0 where PV is -0.2 or less, rising in a straight line to 1 at PV 1 (peak share = (PV + 0.2) / 1.2). So valleys and low land are flat at their base height, and the full relief is reached only on the peaks. Status: open, starting value, subject to calibration.

Desert: the desert has no mountains. In the desert (the hot band, [Biomes: biome choice](BIOMES.md)) the surface level is further capped at level 116, the highest surface of the land outside the mountains, the same cap that plains and forest reach. So desert ground never takes mountain height, even where the other noise values would shape mountains. Status: open, starting value, subject to calibration.

What this gives, with the biomes of [Biomes: terrain parameters](BIOMES.md). Status: open, starting value, subject to calibration.

| Land | Surface levels | Status |
|---|---|---|
| Deep sea floor (C -1 to -0.455) | 24 to 40 | open, starting value, subject to calibration |
| Sea floor (C -0.455 to -0.19) | 40 to 60 | open, starting value, subject to calibration |
| Coast (C -0.19 to -0.11) | 60 to 64 where the land is flat, rising out of the water at about C -0.15; higher where low erosion and peaks raise it | open, starting value, subject to calibration |
| Inland base height (C -0.11 to 1) | 64 to 72 | open, starting value, subject to calibration |
| Plains, forest, conifer forest and desert | 64 to 116; mostly 64 to 84 | open, starting value, subject to calibration |
| Smaller mountains (E1, peaks) | up to 116 to 136 | open, starting value, subject to calibration |
| Highest mountains (E0, peaks, far inland) | up to 192 | open, starting value, subject to calibration |
| Mountains' snow line | about 120 ([Biomes: climate and snow](BIOMES.md)) | open, starting value, subject to calibration |

- Land never rises above level 192 (World height), so 63 levels stay free above the highest mountain. Status: open, starting value, subject to calibration.
- Shore: in the coast band (C -0.19 to -0.11), a column whose surface lies at level 64 or lower has sand on top, under water and above it alike: this is the sandy shore. The coast band is not ocean: each place in it, the water over the shallow shore included, belongs to the land biome that biome choice gives that place ([Biomes: terrain parameters](BIOMES.md)). The ocean is the biome only where C is below -0.19. Status: open, starting value, subject to calibration.
- A column whose surface lies below sea level is filled with water up to level 62. Status: operator (Land shape, World height).

## Rivers

Rivers are cut where the land forms valleys (Land shape). Starting values for the first terrain generator; the operator calibrates them later. Every value in this section has the status: open, starting value, subject to calibration.

| Value | Starting value | Status |
|---|---|---|
| Where a river is cut | PV below -0.85 (the valleys band), that is \|W\| below 0.05, wherever C is -0.19 or more, so rivers run through the coast to the sea | open, starting value, subject to calibration |
| River bed | level 58, so the water is 4 blocks deep at sea level 62 | open, starting value, subject to calibration |
| Bed width | the inner half of the valley band, PV below -0.925: the bed lies flat at level 58 | open, starting value, subject to calibration |
| Water level | 62, sea level, along the whole course | operator |
| Ground at the water's edge | level 62 or 63, along most of a river's length | operator |
| Rise beyond the edge | gentle, to the height the land would have without the river, over at least 24 blocks (not a power of two: a first guess at what reads as gentle); steeper only through hills and mountains | open, starting value, subject to calibration |
| Width of water | about 8 to 16 blocks, changing gradually | open, starting value, subject to calibration |

- A river only ever lowers the land; where the land already lies below level 58, it is left as it is. Status: open, starting value, subject to calibration.
- Whether a river's water belongs to the biome around it is open ([Biomes: open questions](BIOMES.md)).

## Lakes

`specification/WORLD.md` (Terrain). Starting values, subject to calibration.

| Value | Starting value | Status |
|---|---|---|
| How often | about one lake in an area of 64 chunks, outside deserts and the ocean | open, starting value |
| Width | 16 to 96 blocks | open, starting value |
| Water level | level with the lowest shore | operator |

## Noise scales

How many blocks one cycle of each noise value spans: the distance over which the value goes from low to high and back. A larger scale gives larger regions. The spec does not fix these; they are proposals, chosen so that biomes are about the size the reference game had before version 1.18 ([Biomes: biome placement](BIOMES.md)). Every value in this section has the status: open, starting value, subject to calibration.

| Noise value | Blocks per cycle | Effect | Status |
|---|---|---|---|
| Continentalness | 2048 | seas and continents some 1000 blocks across | open, starting value, subject to calibration |
| Erosion | 1024 | mountain ranges and flat land a few hundred blocks across | open, starting value, subject to calibration |
| Weirdness | 1024 | peaks some 500 blocks apart; about one river every 500 blocks | open, starting value, subject to calibration |
| Temperature | 2048 | climate zones; a temperature band some 200 to 500 blocks across | open, starting value, subject to calibration |
| Humidity | 1024 | dry and wet land; plains and forest change more often than warm and cold | open, starting value, subject to calibration |

- Each noise value comes from its own seed, derived from the world seed, so generation depends only on the world seed (`specification/WORLD.md`, Seeds and generation). Status: open, starting value, subject to calibration.
- How many layers of finer detail each noise value has, and how strong they are: open.

## Reference heights

How the reference game's heights map onto this world's levels.

- Level rule: this world's levels are the reference game's levels as they were before version 1.18, when its world was 256 blocks tall: its bottom layer, where its bedrock lies, is level 0 in both. The values in `game-mechanics/` that were taken from the reference game's later, taller world are given here at that world's own level (its level, not its level plus 64), cut to this world's range; the deep levels counted from bedrock (the deep lava, the lowest carved caves, lava in caves and canyons) keep their height above bedrock. This holds until the numbers of the world before 1.18 are researched. Status: operator.
- The reference game's limits on how high land is made and how high blocks can be placed do not apply. Blocks can be placed up to the highest level of this world, level 255 (World height). Status: operator.
- Bedrock, surface world [H]. Status: operator.

| Levels | Bedrock |
|---|---|
| 0 | a full layer |

- In the surface world, air that generation leaves at level 10 and below is replaced by lava [L]. Status: operator. See also [Lava: where it is found](FLUIDS.md).
- Generation places lava nowhere else in the MVP (`specification/WORLD.md`, Caves). Status: operator.
- Not in the MVP: the reference game's hot underworld. Its levels are not recorded here, and the level rule does not apply to it.

## Chunks

- The world is grouped into chunks of 16 by 16 blocks (2 to the power of 4), each reaching the full height of the world, from bedrock at level 0 to the highest level, level 255: 256 blocks (`specification/WORLD.md`).

## Simulation distance

The simulation distance is the distance from the player within which a furnace keeps working while the player is away (`specification/BLOCKS.md`). The view distance is how far from the player the world is shown. The player sets only the view distance in the settings, a performance setting (`specification/MENUS.md`); the simulation distance follows it and is always the same. A world opened to the local network uses the host's distances for everyone; a dedicated server has a setting for each (`specification/SERVER.md`). Status: operator.

- The view distances the player can choose: 9, 25, 49, 81, 121, 169, 225, 289, 361, 441, 529 and 625 chunks (see Chunks). Not powers of two: they are the odd squares from 3 by 3 to 25 by 25 chunks.
- A new player starts with a view distance of 25 chunks, and so with a simulation distance of 25 chunks. Status: operator.
- New chunks are generated as soon as the player needs them within the simulation distance (`specification/WORLD.md`, Seeds and generation). Status: operator.

## Distance fog

In play the land fades into the colour of the sky before the edge of the shown world, so the edge is never seen as a line: at every view distance, and while chunks are still being made and drawn. The main menu's view has its own haze and is not changed by this.

- The edge is the nearest place, measured level from the player's eyes, where no chunk is shown: beyond the view distance, or a chunk within it that is not drawn yet. Status: open, starting value.
- The fog is whole at the edge: there the land has wholly taken the colour of the sky. Status: open, starting value.
- The fog begins at 60 % of the distance to the edge (3/5; a share, not a power of two). Nearer land is clear, and between the two the fog thickens evenly. Status: open, starting value.
- The fog is always the colour of the sky, so both change together, and both follow the time of day ([Sky and clouds](#sky-and-clouds)). Status: open.
- The shown area stays a square of chunks; the fog hides its corners. Status: open.

## Sky and clouds

`specification/WORLD.md` (Sky and clouds), `specification/BLOCKS.md` (Sky). The colour of the sky in play and the layer of clouds. Origin: reference; every value here is our own starting value.

- The sky is a clear light blue by day and a deep dark blue by night. It has the day's colour until tick 12,000, changes to the night's from tick 12,000 to tick 14,000, keeps it up to tick 22,000 and changes back from tick 22,000 to tick 24,000 ([Sky light and time of day](LIGHT.md#sky-light-and-time-of-day)). Status: open; the times: operator.
- The cloud layer is 4 blocks high, from level 208 to level 211: 16 blocks above the highest land at level 192 (Terrain height), so no mountain reaches it. Not a power of two: it is counted from the highest land. Status: open, starting value.
- The layer is a grid of squares of 8 by 8 blocks, fixed to the world. Each square is either cloud, 8 by 8 by 4 cloud blocks, or open sky. Neighbouring cloud squares join into one formation, so formations are from one square to many squares across, with ragged outlines. Status: open, starting value.
- Which squares are cloud comes from the world's seed by smooth noise, so formations are clustered, not scattered. Clouds cover about a third of the layer. Status: open, starting value.
- The clouds drift westward at 1 block a second (1 block every 20 ticks). They move with the game's ticks, so they stand still while the game is paused. Their place follows the world's time, so after a load they stand where that time puts them. Status: open, starting value.
- Clouds are drawn up to 512 blocks from the player, measured level. From 256 blocks on they fade into the sky colour, evenly, and at 512 blocks they have wholly taken it. Status: open, starting value.
- Cloud faces are shaded: the top at full brightness, the sides at 85 % and the bottom at 70 %. Not powers of two: shares. Status: open.
- By night the clouds are a dark grey, a little brighter than the night sky; between day and night they change over the same times as the sky. Status: open; the times: operator.

## Ore

Where each ore lies, and how large its veins are (`specification/WORLD.md`, `specification/BLOCKS.md`). All levels are this world's, by the level rule (Reference heights).

No ore or pocket lies above level 192, the top of the highest mountain. Where the reference game places one higher, it is cut to 192. Status: operator.

| Ore | Levels | Largest vein | Status |
|---|---|---|---|
| Coal | 0 to 192, most common; 136 to 192, less common | 8 blocks | operator |
| Iron | 0 to 56 and 80 to 192, most common; small veins at 0 to 72 | 8 blocks | operator |
| Copper | 0 to 112 | 5 blocks | operator |
| Gold | 0 to 31, in every biome | 6 blocks | operator |
| Diamond | 0 to 15, densest near the bottom | 6 blocks | operator |

Vein shape: a vein is irregular in form in the stone, not a cube. Its size is set per ore in the table below; the earlier estimate of 4 to 16 blocks is replaced by those sizes. Status: operator.

How generation places veins [OF]. "Vein size" is the size number the reference game gives each vein; "tries per chunk" is how many veins it tries to place in each chunk; "triangle" means veins are most common at the middle of the range and thin out towards both ends, "uniform" means they are equally common over the whole range. Status: template, except where marked.

| Ore | Vein size | Tries per chunk | Levels | Spread | In the MVP | Status |
|---|---|---|---|---|---|---|
| Coal | 3 to 8 | 1 to 2 | 0 to 192 | triangle | yes | operator |
| Coal, lower veins | 3 to 8 | 1 to 2 | 0 to 96 | uniform | yes | operator |
| Copper | 3 to 5 | 1 to 2 | 0 to 112 | triangle | yes | operator |
| Iron | 3 to 8 | 1 to 2 | 0 to 72 | uniform | yes | operator; levels as in the first table |
| Iron, upper veins | 3 to 8 | 1 to 2 | 80 to 192 | uniform | yes | operator |
| Gold | 2 to 6 | 1 at 25% chance | 0 to 31 | triangle | yes | operator |
| Diamond | 2 to 6 | 1 at 15% chance | 0 to 15 | triangle | yes | operator |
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
- The coal row of the first table names a less common range at 136 to 192; whether coal has a second kind of vein for it is not stated.
- Iron's highest level is 192 by the cap above, so the reference's 384 and 63 no longer apply. The reference heights [H] give emerald in mountain biomes two lowest levels, -16 (cut to 0) and, in an older entry, 31; the table uses 0. Which holds is open.
- Emerald's most common level, 138, is a derived value: the reference gives no level for it.

## Caves and ravines

`specification/WORLD.md` (Caves, Ravines).

- Caves and ravines stretch across several chunks; neither is limited to the chunk it starts in. Status: operator.
- A cave occurs once per 256 square chunks, and a ravine occurs once per 256 square chunks: on average one of each starts in an area of 256 chunks, 16 by 16 chunks (see Chunks). Status: operator.
- A ravine is 85 to 127 blocks long, usually under 15 blocks wide, and up to 62 blocks deep. Status: template [CV].
- A ravine starts at a level from 10 to 72. Status: operator.
- A cave tunnel is 85 to 112 blocks long, 2 to 38 blocks wide and 1 to 36 blocks high. Status: template [CV].
- A cave tunnel winds: it turns, rises and falls, and changes in width and height along its way. No stretch of it longer than 16 blocks runs straight, and no one sees through a whole tunnel from one end to the other. Status: operator; the 16 blocks: open, starting value.
- One cave in four has a main room. A main room is about 1 to 14 blocks high and 5 to 15 blocks across. Status: template [CV].
- Carved caves lie between levels 8 and 180, and are more likely between 8 and 47. Status: template [CV].
- Besides the carved caves and ravines, the reference game makes three kinds of cave from noise [CV]: large open caverns, long winding tunnels, and very thin winding tunnels. Status: template. Their sizes were not found.
- The MVP has large open caverns and long thin winding caves besides the carved tunnels, rooms and ravines (`specification/WORLD.md`, Caves). Status: operator.
- Openings at the surface: at most about 4 in an area of 256 chunks of dry land, ravines included, each at least 3 blocks wide and 3 blocks high. Status: open, starting value.

Open numbers, not yet decided:
- The sizes of the large open caverns and the long thin winding caves.

# Biomes

The MVP biomes, what each one holds, and the terrain parameters that place them. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md). The goal states are in `specification/BIOMES.md`.

## Biome placement

How the world decides which biome a place gets (`specification/BIOMES.md`, How biomes are placed).

- Parameters: the terrain parameters that place the biomes, their ranges and how each MVP biome is placed by them are in [Terrain parameters](#terrain-parameters) (issue #27). Status: open, starting values, subject to calibration.
- Every place in the world has exactly one biome. Status: operator.
- Biome size: the reference game's default biome size before version 1.18. Large biomes are not used. Status: operator (the sizes themselves are not on the wiki in blocks; the parameter design must give biomes of that size). The noise scales proposed for it are in [World: noise scales](WORLD.md).

## Neighbouring biomes

- The MVP has no rule about which biome may border which; neighbours follow from the terrain parameters. Status: operator.

## Biome list

The MVP has exactly six biomes, and no others (`specification/BIOMES.md`). The ocean is one of the six. It has no underground biome, and the ocean is its only sea biome. The sandy shore of the sea is not a biome of its own: sand lies at the shore and in the desert (`specification/BLOCKS.md`, Sand). Status: operator.

The labels in the first column describe the biome for this file only; biome names are recorded in `FEATURE-NAMES.md` (`specification/BIOMES.md`, Names and data).

| Biome | Surface | Trees ([Tree types](#tree-types)) | High grass and flowers | Snow | Status |
|---|---|---|---|---|---|
| Plains | grass block over dirt, with grass | oak, beech and birch, few and far apart | yes ([Flowers](FLOWERS.md)) | none | operator |
| Forest | grass block over dirt, with grass | oak, beech and birch, mixed, close together | no | none | operator |
| Desert | sand over sand, stone below; grass blocks with grass at oases ([Oases](#oases)) | none | no | by the climate rule, no desert rule ([Climate and snow](#climate-and-snow)); its base temperature is a starting value ([Terrain parameters](#terrain-parameters)) | operator; base temperature: open |
| Ocean | water up to sea level over sand and gravel, dirt in places; sand at the shore | none | no | none | operator |
| Mountains | grass block on the low slopes; bare stone higher up, gravel in places | pine, on the low slopes only | no | above the snow line, about level 120 ([Climate and snow](#climate-and-snow)); how many layers: open ([Blocks: snow](BLOCKS.md)) | operator; layers: open |
| Conifer forest | open: grass block over dirt with grass, as in the forest, to confirm | pine, close together | no | none: green for now ([Climate and snow](#climate-and-snow)) | operator: green for now; surface: open |

High grass and flowers grow only in the plains (`specification/BIOMES.md`, [Flowers](FLOWERS.md)). Status: operator.

Snow lies on top of blocks; it never turns a block into another block ([Blocks: snow](BLOCKS.md)). The MVP has no weather, so snow never falls (`proposals/WEATHER.md`). Status: operator.

The sea is water up to sea level, level 62 ([World: world height](WORLD.md)). Status: operator.

Rivers are cut where the land's valleys are ([World: land shape](WORLD.md)). Status: operator.

## Oases

`specification/BIOMES.md` (Desert). Starting values, subject to calibration.

| Value | Starting value | Status |
|---|---|---|
| How often | about one oasis in an area of 256 chunks of desert | open, starting value |
| Pool | 6 to 16 blocks across, 1 to 3 blocks deep, its water level with the ground around it | open, starting value |
| Green ring | grass blocks 3 to 8 blocks wide around the pool, ragged at the edge | open, starting value |
| Grass (the plant) | 1/4 of the places on the ring | open, starting value |
| Trees | none | operator |

## Climate and snow

Where world generation places snow (`specification/BIOMES.md`, How biomes change with the world). The rule follows the reference game's climate rule, as given at https://minecraft.wiki/w/Biome#Climate.

- Each biome has a base temperature. The values are in [Terrain parameters](#terrain-parameters): Biome bands. Status: open, starting value, subject to calibration.
- A place is snowy where its temperature is below the snow threshold, 0.15. Status: reference.
- Up to level 80 the temperature of a place is its biome's base temperature. From level 81 up it falls by 0.00125 (1/800) for each block above level 80. Level 80 is this world's level, by the level rule ([World: reference heights](WORLD.md)). Status: reference. Not a power of two: a reference value.
- The height at which snow starts is jittered at random from place to place by up to 8 blocks, so the snow line is ragged, not flat. Status: reference.
- Snow lies on the top surface of the land where the climate says so. The land is a 2D height map with no overhangs ([World: land shape](WORLD.md)), so every block of the top surface is open to the sky. Status: operator.
- Mountains: the snow line of the mountains is at about level 120. Status: operator (approximate). The starting base temperature of the mountains, 0.2, puts the snow line at level 120 under the rule above ([Terrain parameters](#terrain-parameters)). Status of the base temperature: open, starting value, subject to calibration.
- Conifer forest: no snow lies on its ground by its own climate; any snow there would come only from height, by the rule above. Status: operator: green for now.
- Plains, forest and ocean: no snow. Status: operator.
- Desert: no rule forbids snow in the desert. Snow there follows the same climate rule as everywhere: the desert's base temperature and its height decide it, so snow may or may not occur. Status: operator.

## Tree types

Which tree type grows in which biome when the world is made (`specification/BIOMES.md`, Tree types). Status: operator.

| Tree type | Biomes |
|---|---|
| Oak | plains, forest |
| Birch | plains, forest |
| Beech | plains, forest |
| Pine | conifer forest; the low slopes of the mountains |

The desert and the ocean have no trees. How many trees grow in each biome, and the share of each tree type: [Terrain parameters](#terrain-parameters), Trees per biome (open, starting values).

## Terrain parameters

Starting values for the parameters that place the six biomes and set their climate (issue #27). They let the first terrain generator run; the operator calibrates them later. Every value in this section has the status: open, starting value, subject to calibration. The land heights, rivers and noise scales that go with them are in [World: terrain height](WORLD.md), [World: rivers](WORLD.md) and [World: noise scales](WORLD.md).

### Noise values

Five noise values vary slowly across the land, one from each its own seed. Each is a number from -1 to 1; a value outside that range is taken as -1 or 1, so every place has a value. Status: open, starting value, subject to calibration.

| Noise value | What it does | Shapes the land | Picks the biome |
|---|---|---|---|
| Continentalness (C) | sea, coast or inland; inland, how high the land lies | yes | yes |
| Erosion (E) | how rough the inland is: low erosion gives mountains, high erosion flat land | yes | yes |
| Weirdness (W) | read only through peaks and valleys (PV) in the MVP | through PV | through PV |
| Temperature (T) | warm or cold climate | no | yes |
| Humidity (H) | dry or wet climate | no | yes |

Peaks and valleys: PV = 1 − \|3 × \|W\| − 2\|. PV is -1 where W is 0 (the bottom of a valley) and 1 where \|W\| is 2/3 (a peak). Status: open, starting value, subject to calibration.

### Bands

Each band includes its lower edge and excludes its upper edge; the top band also includes 1. Status: open, starting value, subject to calibration.

| Noise value | Bands |
|---|---|
| Temperature | T0 -1 to -0.45; T1 -0.45 to -0.15; T2 -0.15 to 0.2; T3 0.2 to 0.55; T4 0.55 to 1 |
| Humidity | H0 -1 to -0.35; H1 -0.35 to -0.1; H2 -0.1 to 0.1; H3 0.1 to 0.3; H4 0.3 to 1 |
| Continentalness | deep sea -1 to -0.455; sea -0.455 to -0.19; coast -0.19 to -0.11; near inland -0.11 to 0.03; mid inland 0.03 to 0.3; far inland 0.3 to 1 |
| Erosion | E0 -1 to -0.78; E1 -0.78 to -0.375; E2 -0.375 to -0.2225; E3 -0.2225 to 0.05; E4 0.05 to 0.45; E5 0.45 to 0.55; E6 0.55 to 1 |
| Peaks and valleys | valleys -1 to -0.85; low -0.85 to -0.2; middle -0.2 to 0.2; high 0.2 to 0.7; peaks 0.7 to 1 |

Not powers of two: the band edges are the reference game's band edges, taken as starting values. They are the proposed values taken from the wiki summary and have not been re-verified against the reference game, so calibration may move them. Status: open, starting value, subject to calibration.

### Biome choice

The rows are tried from the top; the first row whose conditions hold gives the biome. The last row has no condition left, so every place gets exactly one biome and no combination of values is left without one. Status: open, starting value, subject to calibration.

| Order | Conditions | Biome |
|---|---|---|
| 1 | C below -0.19 | Ocean |
| 2 | T 0.55 or more (T4) | Desert |
| 3 | C -0.11 or more, E below -0.375 (E0 or E1) and PV 0.2 or more (high or peaks) | Mountains |
| 4 | H below -0.1 (H0 or H1) | Plains |
| 5 | T -0.15 or more (T2 or T3) | Forest |
| 6 | anything left: T below -0.15 (T0 or T1) and H -0.1 or more (H2 to H4) | Conifer forest |

So the hot band is always desert: where the other noise values would shape mountains in the hot band, the biome is desert, not mountains. The desert has no mountains: its ground never takes mountain height, and rises no higher than the land outside the mountains, level 116 ([World: terrain height](WORLD.md)). The temperature noise changes slowly, so the conifer forest (T0, T1) never borders the desert (T4) directly: forest or plains (T2, T3) lie between them. The mountains (T0 to T3) can border the desert.

### Biome bands

Each biome's base temperature and its bands in the five noise values. The snow line follows from the base temperature by the rule in [Climate and snow](#climate-and-snow): snow line = 80 + (base temperature − 0.15) / 0.00125, jittered by up to 8 blocks. "Any" means the value does not matter once the rows above it in Biome choice have not matched. Status: open, starting value, subject to calibration.

| Biome | Base temperature | Temperature (T) | Humidity (H) | Downfall | Continentalness (C) | Erosion (E) | Peaks and valleys (PV) | Snow line | Status |
|---|---|---|---|---|---|---|---|---|---|
| Ocean | 0.5 | any | any | not used | -1 to -0.19 | any | any | level 360, above the world: no snow | open, starting value, subject to calibration |
| Desert | 0.275 | 0.55 to 1 (T4) | any | not used | -0.19 to 1 | any | any | level 180, so 172 to 188 with jitter; its land never rises above level 116, so no snow lies in it | open, starting value, subject to calibration |
| Mountains | 0.2 | -1 to 0.55 (T0 to T3) | any | not used | -0.11 to 1 | -1 to -0.375 (E0, E1) | 0.2 to 1 | level 120, so 112 to 128 with jitter | open, starting value, subject to calibration |
| Plains | 0.8 | -1 to 0.55 (T0 to T3) | -1 to -0.1 (H0, H1) | not used | -0.19 to 1, outside the mountains | any, outside the mountains | any, outside the mountains | level 600, above the world: no snow | open, starting value, subject to calibration |
| Forest | 0.7 | -0.15 to 0.55 (T2, T3) | -0.1 to 1 (H2 to H4) | not used | -0.19 to 1, outside the mountains | any, outside the mountains | any, outside the mountains | level 520, above the world: no snow | open, starting value, subject to calibration |
| Conifer forest | 0.25 | -1 to -0.15 (T0, T1) | -0.1 to 1 (H2 to H4) | not used | -0.19 to 1, outside the mountains | any, outside the mountains | any, outside the mountains | level 160, so 152 to 168 with jitter; its land never rises above level 116, so it stays green | open, starting value, subject to calibration |

- Downfall: not used. The MVP has no weather, so snow never falls, and nothing in the spec tints grass or leaves by biome. Status: open.
- Desert and snow: the desert's base temperature, 0.275, lies well above the snow threshold of 0.15: no snow lies on desert ground up to level 172. Desert ground never takes mountain height: it rises no higher than level 116, the highest land outside the mountains ([World: terrain height](WORLD.md)), 56 blocks below the lowest point of its snow line, and the flat desert, at about level 64 to 72, is some 100 blocks below it. So with these values no snow lies in the desert. This follows from the numbers; no rule forbids snow in the desert ([Climate and snow](#climate-and-snow)). Status: open, starting value, subject to calibration.
- Conifer forest: green for now (operator). Its base temperature, 0.25, gives a snow line at 160 ± 8, and the land outside the mountains never rises above level 116, so no snow lies in it. Status: open, starting value, subject to calibration.
- Plains, forest and ocean: their snow lines lie above the top of the world, so they never get snow, as [Climate and snow](#climate-and-snow) requires. Status: open, starting value, subject to calibration.
- The sandy shore: the coast band (C -0.19 to -0.11) is not ocean. Each place in it, under water or above it, takes the land biome that Biome choice gives that place, and sand lies on its top where the land is low ([World: terrain height](WORLD.md)). So the shallow water of the coast strip belongs to that land biome, not to a fixed biome of its own and not to the ocean. The ocean is still the biome where C is below -0.19. Status: open, starting value, subject to calibration.

### Trees per biome

Trees per chunk is the average number of trees that generation places in one chunk of 16 by 16 blocks of that biome; a tree grows only on grass block. The mix is the share of each tree type among them. Status: open, starting value, subject to calibration.

| Biome | Trees per chunk | Oak | Beech | Birch | Pine | Where | Status |
|---|---|---|---|---|---|---|---|
| Plains | 1 | 1/2 | 1/4 | 1/4 | none | anywhere on grass | open, starting value, subject to calibration |
| Forest | 8 | 3/8 | 3/8 | 1/4 | none | anywhere on grass | operator: 8 trees; shares: open, starting value |
| Desert | 0 | none | none | none | none | none | open, starting value, subject to calibration |
| Ocean | 0 | none | none | none | none | none | open, starting value, subject to calibration |
| Mountains | 2 | none | none | none | all | on grass below level 112 only: the low slopes, below the snow line | open, starting value, subject to calibration |
| Conifer forest | 12 | none | none | none | all | anywhere on grass | open, starting value, subject to calibration |

The mix follows the tree lists in `specification/BIOMES.md` (Tree types): oak, beech and birch in the plains and in the forest; pine in the conifer forest and on the low slopes of the mountains; no trees in the desert and the ocean. The tree line of level 112 lies 8 blocks below the mountains' snow line.

- Forest canopy: seen from above, leaves cover about two thirds of the forest's ground, taken over a wide area, clearings included (`specification/BIOMES.md`: the sky is partly hidden by leaves). Status: operator.

### Grass per biome

How much of the ground world generation covers with grass and high grass (`specification/BIOMES.md`, The MVP biomes). The share is of the places that can hold a plant: the top of a grass block on dry land, with air above it, that no cave has opened. Each such place is drawn on its own. Status of every line: open, starting value, subject to calibration (a draft by the implementer of issue #512, for the operator to confirm or change).

| Biome | Grass | High grass |
|---|---|---|
| Plains | 1/4 of the places | 1/8 of the places |
| Forest | 1/8 of the places | none |
| Desert, ocean, mountains, conifer forest | none (oases: [Oases](#oases)) | none |

- A plant stands one level above the grass block it grows on, never under water and never on sand, dirt or stone.
- A tree takes the place of a plant where its trunk or leaves reach: trees are placed after the plants.
- Flowers are placed after grass and high grass and take their place ([Flowers](FLOWERS.md), Where flowers grow).
- Whether the conifer forest and the low slopes of the mountains grow grass stays open, with the ground of the conifer forest (see Open questions).

### Tree shapes

Each tree type has four shapes, from small to large, that differ in trunk height and crown size. The trunk height is the number of logs one above the other; the crown size is how far the leaves reach out from the trunk, in blocks, counted from the nearest log of the trunk. The trunk runs up into the crown, and leaves lie on top of it. Every crown reaches at least two blocks out from its trunk, and every leaves block of a grown tree lies within the connection distance of a log of its tree ([Misc](MISC.md), Connection distance), so a tree that has just grown loses no leaves. The largest shape of the oak, the beech and the pine stands on a trunk two logs wide and two logs deep, with its crown centred on that trunk; world generation grows it only where the four columns of the trunk have the same ground of grass block or dirt, and otherwise grows the third shape in its place. The birch stays one log wide, as a slim tree (`specification/BLOCKS.md`). Status: open, starting value, subject to calibration.

| Tree type | Crown | Shape 1 (trunk, crown) | Shape 2 | Shape 3 | Shape 4 | Status |
|---|---|---|---|---|---|---|
| Oak | round, a ball around the upper trunk | 5, 2 | 6, 3 | 7, 3 | 9, 4, trunk two by two | open, starting value, subject to calibration |
| Birch | narrow, taller than wide | 6, 2 | 7, 2 | 8, 3 | 9, 3 | open, starting value, subject to calibration |
| Beech | broad, a wide flat dome | 5, 3 | 6, 3 | 7, 4 | 8, 4, trunk two by two | open, starting value, subject to calibration |
| Pine | a pointed cone of rings, wider downwards, reaching low on the trunk | 7, 2 | 9, 3 | 11, 3 | 13, 4, trunk two by two | open, starting value, subject to calibration |

Variation between trees of one shape (`specification/BIOMES.md`, Tree types). Status of every line: open, starting value, subject to calibration.

- The trunk is the shape's height, one log less or one log more.
- The crown's outline differs from tree to tree: some of the outer leaves are missing and a few stand out.
- About 1 forest tree in 32 is towering: its trunk is 3 logs longer than that of shape 4. Not a power of two for the 3: a first guess.
- The limits above on leaves reaching a log hold for every variation.

### Check table

Sample places across the parameter space, worked out with the values above and the heights in [World: terrain height](WORLD.md) and [World: rivers](WORLD.md). "Snow" applies the rule of [Climate and snow](#climate-and-snow) to the surface level: "yes" means more than 8 blocks above the snow line, so snow whatever the jitter; "in places" means within 8 blocks of it, so the jitter decides; "no" means more than 8 blocks below it. Status: open, starting value, subject to calibration.

| Place | C | E | W | PV | T | H | Surface level | Biome | Snow line | Snow | Status |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Deep sea | -0.8 | 0 | 0.4 | 0.2 | 0.3 | 0 | 29, under water | Ocean | 360 | no | open, starting value, subject to calibration |
| Sea near the shore | -0.25 | 0.2 | 0.4 | 0.2 | 0.3 | 0 | 55, under water | Ocean | 360 | no | open, starting value, subject to calibration |
| Shallow shore | -0.17 | 0.3 | 0.4 | 0.2 | 0 | -0.5 | 61, under water, sand | Plains: coast water takes the land biome of Biome choice, not the ocean | 600 | no | open, starting value, subject to calibration |
| Coast | -0.12 | 0.3 | 0.4 | 0.2 | 0 | 0 | 64, sand | Forest: the land biome of Biome choice | 520 | no | open, starting value, subject to calibration |
| Flat plains | 0.2 | 0.5 | 0.4 | 0.2 | 0 | -0.5 | 69 | Plains | 600 | no | open, starting value, subject to calibration |
| Cold plains | 0.2 | 0.3 | 0.4 | 0.2 | -0.6 | -0.5 | 70 | Plains | 600 | no | open, starting value, subject to calibration |
| Forest | 0.2 | 0.3 | 0.3 | -0.1 | 0.3 | 0.2 | 69 | Forest | 520 | no | open, starting value, subject to calibration |
| Forest hills | 0.5 | -0.3 | 0.9 | 0.3 | 0 | 0.5 | 84 | Forest | 520 | no | open, starting value, subject to calibration |
| Conifer forest | 0.3 | 0.2 | 0.4 | 0.2 | -0.6 | 0.4 | 73 | Conifer forest | 160 | no | open, starting value, subject to calibration |
| Highest conifer forest | 1 | -0.375 | 2/3 | 1 | -0.6 | 0.4 | 116 | Conifer forest | 160 | no | open, starting value, subject to calibration |
| Conifer forest on rough land | 1 | -1 | 0.383 | 0.15 | -0.3 | 0.4 | 107 | Conifer forest | 160 | no | open, starting value, subject to calibration |
| Flat desert | 0.3 | 0.5 | 0.4 | 0.2 | 0.8 | -0.5 | 71 | Desert | 180 | no | open, starting value, subject to calibration |
| Low mountain slope | 0.3 | -0.5 | 0.85 | 0.45 | 0 | 0 | 97 | Mountains | 120 | no | open, starting value, subject to calibration |
| Mountain at the snow line | 1 | -0.78 | 0.6 | 0.8 | 0 | 0 | 125 | Mountains | 120 | in places | open, starting value, subject to calibration |
| Mountain, cold band | 0.5 | -0.9 | 0.55 | 0.65 | -0.5 | 0 | 137 | Mountains | 120 | yes | open, starting value, subject to calibration |
| Smaller mountain top | 1 | -0.78 | 2/3 | 1 | 0 | 0 | 136 | Mountains | 120 | yes | open, starting value, subject to calibration |
| Highest mountain top | 1 | -1 | 2/3 | 1 | 0 | 0 | 192 | Mountains | 120 | yes | open, starting value, subject to calibration |
| River in the plains, middle | 0.2 | 0.5 | 0 | -1 | 0 | -0.5 | 58, under water | Plains | 600 | no | open, starting value, subject to calibration |
| River bank | 0.2 | 0.5 | 0.0375 | -0.8875 | 0 | -0.5 | 63 | Plains | 600 | no | open, starting value, subject to calibration |
| River between mountains | 0.6 | -0.9 | 0.01 | -0.97 | 0 | 0 | 58, under water | Forest | 520 | no | open, starting value, subject to calibration |

All six biomes occur. Snow lies only on the mountains above about level 120; the desert, conifer forest, plains, forest and ocean get none. The desert stays below its snow line because its ground never rises above level 116. A river valley between mountains has PV below 0.2, so it takes a biome of the climate (here forest), not the mountains.

## Open questions

- The terrain parameters that place the biomes, their ranges, and which biome each combination gives: starting values in [Terrain parameters](#terrain-parameters), still to be calibrated (issue #27).
- How many layers of snow lie on the tops of the mountains ([Blocks: snow](BLOCKS.md))?
- Does snow lie on the leaves of trees that stand where snow lies ([Blocks: snow](BLOCKS.md))?
- The MVP has no river biome. Does the water of a river belong to the biome around it?
- Is the ground of the conifer forest grass block over dirt, as in the forest?
- How many trees grow in each biome? Starting values in [Terrain parameters](#terrain-parameters), still to be calibrated.
- The four shapes of each tree type, the trunk two by two of the largest shapes, and the forest canopy cover: starting values in [Tree shapes](#tree-shapes) and [Trees per biome](#trees-per-biome), still to be calibrated against the operator's reference picture.
- The grass block of the mountains gives way to bare stone at a height that is not yet set; the tree line of level 112 assumes grass below it.

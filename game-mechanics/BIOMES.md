# Biomes

The MVP biomes, what each one holds, and the terrain parameters that place them. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md). The goal states are in `specification/BIOMES.md`.

## Biome placement

How the world decides which biome a place gets (`specification/BIOMES.md`, How biomes are placed).

- Parameters: open, see issue #27. The terrain parameters that place the biomes, their ranges and how each MVP biome is placed by them come from a separate parameter design that is still pending. No value is set here until that design is decided. Status: open.
- Every place in the world has exactly one biome. Status: operator.
- Biome size: the reference game's default biome size before version 1.18. Large biomes are not used. Status: operator (the sizes themselves are not on the wiki in blocks; the parameter design must give biomes of that size).

## Neighbouring biomes

- The MVP has no rule about which biome may border which; neighbours follow from the terrain parameters. Status: operator.

## Biome list

The MVP has exactly six biomes, and no others (`specification/BIOMES.md`). The ocean is one of the six. It has no underground biome, and the ocean is its only sea biome. The sandy shore of the sea is not a biome of its own: sand lies at the shore and in the desert (`specification/BLOCKS.md`, Sand). Status: operator.

The labels in the first column describe the biome for this file only; biome names are recorded in `FEATURE-NAMES.md` (`specification/BIOMES.md`, Names and data).

| Biome | Surface | Trees ([Tree types](#tree-types)) | High grass and flowers | Snow | Status |
|---|---|---|---|---|---|
| Plains | grass block over dirt, with grass | oak and birch, few and far apart | yes ([Flowers](FLOWERS.md)) | none | operator |
| Forest | grass block over dirt, with grass | oak, beech and birch, mixed, close together | no | none | operator |
| Desert | sand over sand, stone below | none | no | none at its base; snow on high desert ground ([Climate and snow](#climate-and-snow)) | operator; mechanism of the high ground snow: open |
| Ocean | water up to sea level over sand and gravel, dirt in places; sand at the shore | none | no | none | operator |
| Mountains | grass block on the low slopes; bare stone higher up, gravel in places | pine, on the low slopes only | no | above the snow line, about level 120 ([Climate and snow](#climate-and-snow)); how many layers: open ([Blocks: snow](BLOCKS.md)) | operator; layers: open |
| Conifer forest | open: grass block over dirt with grass, as in the forest, to confirm | pine, close together | no | none: green for now ([Climate and snow](#climate-and-snow)) | operator: green for now; surface: open |

High grass and flowers grow only in the plains (`specification/BIOMES.md`, [Flowers](FLOWERS.md)). Status: operator.

Snow lies on top of blocks; it never turns a block into another block ([Blocks: snow](BLOCKS.md)). The MVP has no weather, so snow never falls (`proposals/WEATHER.md`). Status: operator.

The sea is water up to sea level, level 62 ([World: world height](WORLD.md)). Status: operator.

Rivers are cut where the land's valleys are ([World: land shape](WORLD.md)). Status: operator.

## Climate and snow

Where world generation places snow (`specification/BIOMES.md`, How biomes change with the world). The rule follows the reference game's climate rule, as given at https://minecraft.wiki/w/Biome#Climate.

- Each biome has a base temperature. The values are part of the parameter design: open, see issue #27.
- A place is snowy where its temperature is below the snow threshold, 0.15. Status: reference.
- Up to level 80 the temperature of a place is its biome's base temperature. From level 81 up it falls by 0.00125 (1/800) for each block above level 80. Level 80 is this world's level, by the level rule ([World: reference heights](WORLD.md)). Status: reference. Not a power of two: a reference value.
- The height at which snow starts is jittered at random from place to place by up to 8 blocks, so the snow line is ragged, not flat. Status: reference.
- Snow lies on the top surface of the land where the climate says so. The land is a 2D height map with no overhangs ([World: land shape](WORLD.md)), so every block of the top surface is open to the sky. Status: operator.
- Mountains: the snow line of the mountains is at about level 120. Status: operator (approximate). The exact value is set by the parameter design (issue #27), which must give the mountains a base temperature that puts the snow line there under the rule above.
- Conifer forest: no snow lies on its ground by its own climate; any snow there would come only from height, by the rule above. Status: operator: green for now.
- Plains, forest and ocean: no snow. Status: operator.
- Desert: dry at its base, but high desert ground may be snowy. Status: operator: snow on high desert ground; mechanism open. The climate rule alone does not do this: the desert's base temperature in the reference game is 2.0, far above the snow threshold of 0.15, so by the rule above its snow line would lie about 1,500 levels above level 80, outside the world. The parameter design (issue #27) must add a rule for it; that rule is not yet decided.

## Tree types

Which tree type grows in which biome when the world is made (`specification/BIOMES.md`, Tree types). Status: operator.

| Tree type | Biomes |
|---|---|
| Oak | plains, forest |
| Birch | plains, forest |
| Beech | forest |
| Pine | conifer forest; the low slopes of the mountains |

The desert and the ocean have no trees. How many trees grow in each biome is open.

## Open questions

- The terrain parameters that place the biomes, their ranges, and which biome each combination gives: open, see issue #27.
- How many layers of snow lie on the tops of the mountains and on high desert ground ([Blocks: snow](BLOCKS.md))?
- Does snow lie on the leaves of trees that stand where snow lies ([Blocks: snow](BLOCKS.md))?
- Which rule gives snow on high desert ground, and from what height (see Climate and snow)?
- The MVP has no river biome. Does the water of a river belong to the biome around it?
- Is the ground of the conifer forest grass block over dirt, as in the forest?
- How many trees grow in each biome?

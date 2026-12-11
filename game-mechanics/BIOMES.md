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

The MVP has exactly six biomes, and no others (`specification/BIOMES.md`). It has no underground biome, and the ocean is its only sea biome. Status: operator.

The labels in the first column describe the biome for this file only; biome names are recorded in `FEATURE-NAMES.md` (`specification/BIOMES.md`, Names and data).

| Biome | Surface | Trees ([Tree types](#tree-types)) | High grass and flowers | Snow | Status |
|---|---|---|---|---|---|
| Plains | grass block over dirt, with grass | oak and birch, few and far apart | yes ([Flowers](FLOWERS.md)) | none | operator |
| Forest | grass block over dirt, with grass | oak, beech and birch, mixed, close together | no | none | operator |
| Desert | sand over sand, stone below | none | no | none | operator |
| Ocean | water up to sea level over sand and gravel, dirt in places; sand at the shore | none | no | none | operator |
| Mountains | grass block on the low slopes; bare stone higher up, gravel in places | pine, on the low slopes only | no | on the tops of the mountains; from which height and how many layers: open ([Blocks: snow](BLOCKS.md)) | operator; snow height and layers: open |
| Conifer forest | open: grass block over dirt with grass, as in the forest, to confirm | pine, close together | no | open: whether any snow lies here ([Blocks: snow](BLOCKS.md)) | operator; surface and snow: open |

High grass and flowers grow only in the plains (`specification/BIOMES.md`, [Flowers](FLOWERS.md)). Status: operator.

Snow lies on top of blocks; it never turns a block into another block ([Blocks: snow](BLOCKS.md)). The MVP has no weather, so snow never falls (`proposals/WEATHER.md`). Status: operator.

The sea is water up to sea level, level 62 ([World: world height](WORLD.md)). Status: operator.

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
- From what height are the tops of the mountains covered in snow, and how many layers lie there ([Blocks: snow](BLOCKS.md))?
- Does any snow lie in the conifer forest, or on the leaves of trees where snow lies ([Blocks: snow](BLOCKS.md))?
- Is the ground of the conifer forest grass block over dirt, as in the forest?
- How many trees grow in each biome?

# Biomes

The climate values that place biomes, the biomes of the reference game with their temperature and downfall, and which of them the MVP uses. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md). The goal states are in `specification/BIOMES.md`.

The keys in square brackets name the source of each value; the pull request that added a value explains its key.

## Biome placement

How the world decides which biome a place gets (`specification/BIOMES.md`, How biomes are placed). Status: template.

- The surface world places biomes from six values, each of which changes slowly across the land [B][WG]:

| Value | What it describes | Number of bands |
|---|---|---|
| Temperature | cold to hot | 5 |
| Humidity | dry to wet | 5 |
| Continentalness | how far inland a place lies | 7 |
| Erosion | how worn down the land is | 7 |
| Weirdness | how unusual the shape of the land is | 5 |
| Depth | how far below the surface a place lies; it places the underground biomes | not given |

- Each biome covers a range of each value. A place whose values fall into no biome's ranges gets the biome whose ranges are nearest [B].
- The reference game's hot underworld places its biomes from three values, and its void world of islands from erosion and the distance from the world's centre [B]. Neither world is in the MVP.

## Neighbouring biomes

- The MVP has no rule about which biome may border which; neighbours follow from the slowly changing values above [B]. Status: operator.
- Mushroom islands always border deep ocean [B]. Status: reference. The biome is not in the MVP.

## Biome list

- Biome size: the reference game's default biome size before version 1.18. Large biomes are not used. Status: operator (the sizes themselves are not on the wiki in blocks).

The reference game has 56 kinds of surface-world biome, grouped into categories [B]. The table lists those the research gave values for. Temperature and downfall are the reference game's climate numbers for each biome; a higher temperature is warmer and a higher downfall is wetter. Where the two editions of the reference game differ, both values are given and the row is open.

The labels in the first column describe the biome for this file only. They are not player-visible names; biome names are chosen in `FEATURE-NAMES.md` (`specification/BIOMES.md`, Names and data).

| Biome | Temperature | Downfall | In the MVP as | Status |
|---|---|---|---|---|
| Plains | 0.4 [B] | not found | Plains | template; downfall open |
| Forest | 0.7 [B] | 0.8 [B] | Forest | template |
| Flower forest | 0.7 [B] | 0.8 [B] | not in the MVP | template |
| Birch forest | 0.6 [B] | 0.6 [B] | not in the MVP | template |
| Dark forest | not found | not found | not in the MVP | open |
| Pale forest of grey trees | not found | not found | not in the MVP | open |
| Taiga | 0.25; old-growth taiga 0.3 [B] | not found | not in the MVP | template; downfall open |
| Snowy taiga | -0.5 [B] | 0.4 [B] | not in the MVP | template |
| Jungle | 0.95 [B] | 0.9 [B] | not in the MVP | template |
| Bamboo jungle | 0.95 [B] | 0.9 [B] | not in the MVP | template |
| Sparse jungle | 0.8 [B] | not found | not in the MVP | template; downfall open |
| Savanna | 2.0 in one edition, 1.2 in the other [B] | not found | not in the MVP | open |
| Desert | not found | not found | Desert | open |
| Badlands | 2.0 [B] | 0.0 [B] | not in the MVP | template |
| Swamp | 0.9 in one edition, 0.5 in the other [B] | not found | not in the MVP | open |
| Mangrove swamp | 0.8 [B] | 0.9 [B] | not in the MVP | template |
| Cherry blossom grove | 0.5 in one edition, 0.3 in the other [B] | 0.8 [B] | not in the MVP | open |
| Meadow | not found | not found | not in the MVP | open |
| Snowy grove | -0.2 [B] | 0.8 [B] | not in the MVP | template |
| Snowy slopes | -0.3 [B] | 0.9 [B] | not in the MVP | template |
| Frozen peaks | -0.7 [B] | 0.9 [B] | not in the MVP | template |
| Stony peaks | 1.0 [B] | 0.3 [B] | Mountains (closest match) | template |
| Windswept gravelly hills | 0.2 [B] | 0.3 [B] | not in the MVP | template |
| Snowy beach | 0.05 [B] | 0.125 to 0.25 [B] | not in the MVP | open: one value or a range |
| Frozen river | 0.0 [B] | 0.5 [B] | not in the MVP | template |
| Lush cave | 0.5 in one edition, 0.9 in the other [B] | not found | not in the MVP | open |
| Ocean | not found | not found | Ocean and beach | open |
| Deep ocean | not found | not found | not in the MVP | open |
| Mushroom island | not found | not found | not in the MVP | open |
| Snowy plains | not found | not found | Snowy plains | open |

The MVP has six biomes: plains, forest, desert, mountains, ocean and beach, and snowy plains (`specification/BIOMES.md`). It has no underground biome and no sea biome besides the ocean and beach, so the depth value places no biome in the MVP. Status: operator.

The snowy plains' surface is the snowy grass block over dirt, with snow on top. World generation places snow only in the snowy plains; how many layers is open ([Blocks: snow](BLOCKS.md)). Status: operator.

High grass and flowers grow only in the plains (`specification/BIOMES.md`, [Flowers](FLOWERS.md)). Status: operator.

Facts about the sea biomes [B]. Status: template.
- The sea is water up to sea level, level 62 ([World: world height](WORLD.md)). Status: operator.
- Deep ocean is sea more than 30 blocks deep.
- Mushroom islands are flat islands covered in a fungus-grown soil, next to deep ocean.

## Open questions

- Which edition's value counts where the two editions differ (savanna, swamp, cherry blossom grove and lush cave temperature)?
- Temperature and downfall of the desert, the meadow, the ocean, the deep ocean, the mushroom islands, the dark forest and the pale forest were not found. Downfall of the plains, the taiga, the sparse jungle and the savanna was not found.
- Is the snowy beach's downfall one value, 0.125 or 0.25, or a range?
- How do the reference game's ranges of the six values map onto the six MVP biomes?
- Temperature and downfall of the snowy plains.

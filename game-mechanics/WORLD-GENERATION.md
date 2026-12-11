# World generation

The order of the steps that make a chunk of new land, and the order in which features are placed. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md). The goal states are in `specification/WORLD.md` (Seeds and generation, Terrain).

The keys in square brackets name the source of each value; the pull request that added a value explains its key.

## Generation steps

Each chunk passes through these ten steps, in this order [WG]. Status: template. Buildings ("structures") are not in the MVP; the steps that only place them do nothing in the MVP.

| Step | What it does | In the MVP |
|---|---|---|
| 1. Empty | The chunk exists but holds nothing yet. | yes |
| 2. Building starts | Decides where buildings start. | no |
| 3. Building references | Records which nearby buildings reach into the chunk. | no |
| 4. Biomes | Decides the biome of every place in the chunk ([Biome placement](BIOMES.md)). | yes |
| 5. Terrain | Shapes the land, fills seas and lakes with their fluid, lays the surface blocks of the biome, then carves caves and ravines out of it ([Caves and ravines](WORLD.md)). | yes |
| 6. Features | Places buildings and features (see Feature order), then records the height of the highest blocks. | yes, without buildings |
| 7. Light set-up | Prepares the chunk for light. | yes |
| 8. Light | Works out the light of the chunk ([Light](LIGHT.md)). | yes |
| 9. Creatures | Places the creatures that come with new land (`specification/MOBS.md`). | yes |
| 10. Full | The chunk is finished and can be played. | yes |

## Feature order

Within step 6, features are placed in these eleven groups, in this order [WG]. Status: template.

| Group | What it places | In the MVP |
|---|---|---|
| 1. Raw generation | Features placed before all others; which ones was not given. | open |
| 2. Lakes | Lakes. | yes |
| 3. Local changes | Local changes to the land; which ones was not given. | open |
| 4. Underground buildings | Buildings under the ground. | no |
| 5. Surface buildings | Buildings on the surface. | no |
| 6. Strongholds | Large underground buildings. | no |
| 7. Underground ore | Ore veins and pockets of dirt, gravel and other stone ([Ore](WORLD.md)). | yes |
| 8. Underground decoration | Decoration under the ground; which ones was not given. | open |
| 9. Fluid springs | Springs of water or lava. | no lava springs; water springs open |
| 10. Plants | Trees, grass, flowers and other plants ([Flowers](FLOWERS.md)). | yes |
| 11. Top layer | Last changes to the top layer of the land. | open |

## Open questions

- Which features of groups 1, 3, 8, 9 and 11 does the MVP have?
- Does the MVP need steps 2 and 3 at all while it has no buildings, or are they kept empty so that buildings can be added later without changing the land of the same seed?

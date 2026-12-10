# Flowers

The flower kinds of the MVP, where each grows, what ground it stands on, and how bonemeal acts on flowers. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md). The goal states are in `specification/BLOCKS.md` (Plants) and `specification/BIOMES.md`.

The keys in square brackets name the source of each value; the pull request that added a value explains its key.

The flower kinds are real flower names. Once the operator confirms the kinds, they are recorded in `FEATURE-NAMES.md` (Terrain and resources).

## Flower kinds

The MVP takes the reference game's small and tall flowers [F][TF]. Status: template.

- A small flower is one block high. It breaks at once and drops itself [F].
- A tall flower is two blocks high [TF].

| Flower | Size | Biomes in the reference game [F][TF] | MVP biomes |
|---|---|---|---|
| Dandelion | small | plains, forests, flower forest, meadow | plains, forest |
| Poppy | small | plains, savanna, taiga, forests, meadow | plains, forest |
| Blue orchid | small | swamp, mangrove swamp | none (open) |
| Allium | small | flower forest, meadow | none (open) |
| Azure bluet | small | plains, flower forest, meadow | plains |
| Red tulip | small | plains (rare), flower forest | plains, rare |
| Orange tulip | small | plains (rare), flower forest | plains, rare |
| White tulip | small | plains (rare), flower forest | plains, rare |
| Pink tulip | small | plains (rare), flower forest | plains, rare |
| Oxeye daisy | small | plains, flower forest, meadow | plains |
| Cornflower | small | plains, flower forest, meadow | plains |
| Lily of the valley | small | flower forest | open (see Open questions) |
| Sunflower | tall | sunflower plains only | none (open) |
| Lilac | tall | forest, flower forest, birch forest, old-growth birch forest, dark forest | forest |
| Rose bush | tall | forest, flower forest, birch forest, old-growth birch forest, dark forest | forest |
| Peony | tall | forest, flower forest, birch forest, old-growth birch forest, dark forest | forest |

The "MVP biomes" column maps the reference biomes onto the five MVP biomes (`specification/BIOMES.md`): the reference plains to the plains, the reference forests to the forest. The desert, the mountains and the ocean and beach have no flowers in this table.

## Ground

- A flower stands on one of these blocks in the reference game [F]: grass block, dirt, coarse dirt, rooted dirt, tilled dirt, podzol, a fungus-grown soil, moss, pale moss, mud and muddy mangrove roots. Status: template.
- Of these, the MVP has grass block, dirt and tilled dirt (`specification/BLOCKS.md`). Status: template.

## Bonemeal on flowers

The reference game's rules [F][TF]. Status: template. Whether the MVP has them is open (`specification/BLOCKS.md`, Open questions).

- Bonemeal used on a grass block spreads small flowers around it.
- Bonemeal used on a tall flower makes one more of the same flower.

## Flower pots

- In the reference game, tall flowers cannot be put in a flower pot [TF]. The MVP has no flower pot. Status: reference, for the reference game.

## Flowers not in the MVP

The reference game has more flowers. They are not in the MVP and are listed only as open questions: a flower that opens at night, a torch-like flower grown from ancient seeds, a dark flower left by a boss creature, a golden dandelion, a flower that grows on cactus, and a tall pitcher-shaped plant.

## Open questions

- Lily of the valley: this file listed it for the forest before, but the reference game grows it only in the flower forest [F]. Does the MVP forest grow it?
- Blue orchid, allium and sunflower grow in no MVP biome. Are they in the MVP, and if so, where do they grow?
- Does flowing water wash flowers away, or water and lava? The pages disagree: the flower page names water; the pages on the lilac and the pitcher plant name water or lava [F][TF].
- Can one-block flowers be put in a pot? The flower page says yes; the page on the cactus flower says the cactus flower cannot [F]. (No pot is in the MVP.)
- Does bonemeal make a copy of the torch-like flower? One edition does not; the other edition is unclear [F].
- Is the tall pitcher-shaped plant a tall flower or a flower? The pages disagree on which group it belongs to [F][TF].
- Do any of the flowers listed under Flowers not in the MVP belong in the MVP?
- How many flowers grow in each biome, and how large are the patches? Not found.

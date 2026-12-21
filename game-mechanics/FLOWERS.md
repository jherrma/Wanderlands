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
| Dandelion | small | plains, flower forest, meadow | plains |
| Poppy | small | plains, savanna, taiga, forests, meadow | plains |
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
| Lilac | tall | forest, flower forest, birch forest, old-growth birch forest, dark forest | plains |
| Rose bush | tall | forest, flower forest, birch forest, old-growth birch forest, dark forest | plains |
| Peony | tall | forest, flower forest, birch forest, old-growth birch forest, dark forest | plains |

Flowers grow only in the plains (`specification/BIOMES.md`). Status: operator. The "MVP biomes" column maps the reference plains and the reference forests onto the plains. The forest, the desert, the ocean, the mountains and the conifer forest have no flowers.

## Ids

One id per small flower kind (`BLOCKS.md`, Blocks: ids and states): `wanderlands:block:dandelion`, `wanderlands:block:poppy`, `wanderlands:block:azure_bluet`, `wanderlands:block:red_tulip`, `wanderlands:block:orange_tulip`, `wanderlands:block:white_tulip`, `wanderlands:block:pink_tulip`, `wanderlands:block:oxeye_daisy` and `wanderlands:block:cornflower`; the item of each has the same descriptor with the kind `item`. Each tulip colour is a kind of its own, as in the table above. Status: open, proposed (a draft by the implementer of issue #512).

## Where flowers grow

How world generation places the small flowers of the plains. Status of every line: open, starting value, subject to calibration (a draft by the implementer of issue #512, for the operator to confirm or change).

- Flowers grow in patches. The land is split into squares of 8 by 8 columns, and each square holds at most one patch; half of the squares hold one.
- A patch is one flower kind. One patch in 8 is of tulips, of one colour picked at random from the four; every other patch is of one of the five other plains flowers (dandelion, poppy, azure bluet, oxeye daisy, cornflower), each as likely as the others. So tulips grow only in rare patches.
- A patch is round: every column within 3 columns of its middle, which lies inside its square so that the patch stays in the square. A flower stands on 1 in 4 of the places of the patch that could hold a plant ([Grass per biome](BIOMES.md)) and lie in the plains.
- A flower takes the place of grass or high grass there.
- The tall flowers (lilac, rose bush, peony) are not placed yet: how their two halves are kept and broken is open (`specification/BLOCKS.md`, Open questions).

## Ground

- A flower stands on one of these blocks in the reference game [F]: grass block, dirt, coarse dirt, rooted dirt, tilled dirt, podzol, a fungus-grown soil, moss, pale moss, mud and muddy mangrove roots. Status: template.
- Of these, the MVP has grass block, dirt and tilled dirt (`specification/BLOCKS.md`). Status: template.

## Bonemeal on flowers

The reference game's rules [F][TF]. Status: template. The MVP does not have them: bonemeal used on any block that is neither a sapling nor a crop does nothing (`specification/ITEMS.md`, Bonemeal).

- Bonemeal used on a grass block spreads small flowers around it.
- Bonemeal used on a tall flower makes one more of the same flower.

## Flower pots

- In the reference game, tall flowers cannot be put in a flower pot [TF]. The MVP has no flower pot. Status: reference, for the reference game.

## Flowers not in the MVP

The reference game has more flowers. They are not in the MVP and are listed only as open questions: a flower that opens at night, a torch-like flower grown from ancient seeds, a dark flower left by a boss creature, a golden dandelion, a flower that grows on cactus, and a tall pitcher-shaped plant.

## Open questions

- Lily of the valley: the reference game grows it only in the flower forest [F]. Do the MVP plains grow it?
- Blue orchid, allium and sunflower grow in no MVP biome. Are they in the MVP, and if so, where do they grow?
- Does flowing water wash flowers away, or water and lava? The pages disagree: the flower page names water; the pages on the lilac and the pitcher plant name water or lava [F][TF].
- Can one-block flowers be put in a pot? The flower page says yes; the page on the cactus flower says the cactus flower cannot [F]. (No pot is in the MVP.)
- Does bonemeal make a copy of the torch-like flower? One edition does not; the other edition is unclear [F].
- Is the tall pitcher-shaped plant a tall flower or a flower? The pages disagree on which group it belongs to [F][TF].
- Do any of the flowers listed under Flowers not in the MVP belong in the MVP?
- How many flowers grow in each biome, and how large are the patches? Not found.

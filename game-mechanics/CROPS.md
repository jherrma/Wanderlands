# Crops

Wetting tilled dirt, crop growth time and harvests, and the reference game's crop numbers. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Crops

- Water wets tilled dirt up to 4 blocks away, as in the reference game.
- A crop on dry tilled dirt does not grow.
- High grass, when broken, drops 1 wheat seeds with a chance of 50 percent, and nothing otherwise.
- A grown potato crop gives 3 to 4 potatoes, and a grown carrot crop 3 to 4 carrots. Not a power of two, because the operator chose the range.
- A grown wheat crop, when harvested, gives 2 to 3 wheat seeds and 2 to 3 wheat. Not a power of two, because the operator chose the range.
- A crop takes 10 to 15 minutes to grow from planting to grown. This holds for potatoes, carrots and wheat. Not a power of two, because the operator chose the range.

Open numbers, not yet decided (`specification/BLOCKS.md`, `specification/WORLD.md`):
- The chance that a potato or carrot harvest gives 3 and the chance that it gives 4.
- The chances of each amount within the wheat harvest's ranges of wheat seeds and wheat.
- How the growth time of each crop falls within its range of 10 to 15 minutes.
- How often patches of potatoes and carrots are found in the world.

## Crops: reference values

The reference game's numbers for its potato, carrot and wheat crops, next to the values above. The keys in square brackets name the source of each value; the pull request that added a value explains its key. Where the operator chose a value above, the operator's value stands, and the reference value is kept here for comparison. Potatoes and carrots are crops like wheat: each is one block kind with a growth-stage state, planted from the potato, the carrot or wheat seeds (`specification/BLOCKS.md`, Plants); there is no potato block or carrot block of any other kind.

| Rule | Potato crop | Carrot crop | Wheat crop | Status |
|---|---|---|---|---|
| Growth stages | 8, stages 0 to 7; the player sees 4 different looks [CR] | as the potato [CR] | 8 [WH] | template |
| Ground | tilled dirt [CR] | tilled dirt [CR] | tilled dirt [WH] | reference |
| Light needed to plant | 8 or more [CR] | 8 or more [CR] | not stated [WH] | open |
| Light needed to grow | 9 or more [CR] | 9 or more [CR] | not stated | template for potato and carrot; open for wheat |
| Grown harvest | 2 to 5 potatoes, 3 5/7 on average [CR] | 2 to 5 carrots, 3 5/7 on average [CR] | 1 wheat and 1 to 4 wheat seeds [WH] | differs from the operator's values above, which stand |
| Harvest with the strongest luck enchantment (not in the MVP) | 5 3/7 on average [CR] | 5 3/7 on average [CR] | not given | reference, for the reference game |
| Broken before it is grown | not stated [CR] | not stated [CR] | 1 wheat seeds [WH] | open; the MVP gives nothing (`specification/BLOCKS.md`) |
| Bonemeal | raises the growth stage by a random 2 to 5 [CR] | as the potato [CR] | not stated [WH] | differs from the MVP, where bonemeal makes a crop grown at once (`specification/BLOCKS.md`) |
| Time from planting to grown | not stated | not stated | not stated | open for the reference game; the operator's 10 to 15 minutes stands |

Food values of the produce [CR]. Status: template. The hunger points are also in [Food](FOOD.md).

| Food | Hunger points | Saturation |
|---|---|---|
| Potato (raw) | 1 | 0.6 |
| Carrot | 3 | 3.6 |

A baked potato is a potato smelted in the furnace [CR] ([Furnace](FURNACE.md)).

Open questions from the reference values:
- How many growth stages the MVP crops have: the reference gives 8, with 4 different looks for potatoes and carrots. Status: open until the operator confirms.
- Does a crop need light to be planted and to grow in the MVP? The potato and carrot pages give 8 to plant and 9 to grow; the wheat page gives no number to plant.
- What does a potato or carrot crop give when broken before it is grown? Not stated. The reference wheat gives 1 wheat seeds; the MVP gives nothing for every crop.
- Does bonemeal work on wheat in the reference game? Not stated.
- How long does a crop take to grow in the reference game? Not stated on any page.

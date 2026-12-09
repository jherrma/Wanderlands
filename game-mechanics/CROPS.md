# Crops

Wetting tilled dirt, crop growth time and harvests. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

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

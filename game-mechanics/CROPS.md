# Crops

Wetting tilled dirt, crop growth time, light, bonemeal and harvests, and the reference game's crop numbers. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Crops

- Water wets tilled dirt within 4 blocks, measured as a square: up to 4 blocks away in each of the two sideways directions, diagonals included, at the level of the tilled dirt only. Water above or below that level does not wet it. Status: operator.
- Still water and flowing water both wet tilled dirt. Status: operator.
- Wetting is not instant: it spreads outward from the water one block every 8 seconds (160 ticks), so tilled dirt 1 block away turns wet 8 seconds after water comes, and tilled dirt 4 blocks away after 32 seconds. Status: operator.
- Tilled dirt made within these 4 blocks of water that is already there turns wet by whichever of these comes first: 8 seconds (160 ticks) after tilled dirt beside it is wet, or 8 seconds for each block of its distance from the water, counted from when it was made. Beside means one of its four sideways neighbours at the same level. Where tilled dirt beside it is already wet when it is made, those 8 seconds count from when it was made. Status: operator.
- Drying goes at the same pace when the water goes: one block every 8 seconds, the tilled dirt nearest the former water first. Status: operator.
- The distance for this pace is the larger of the two sideways distances, the same distance as for the wetting range. Status: operator.
- A crop on dry tilled dirt does not grow. It keeps its growth stage and the time it has already grown, and goes on from there once the tilled dirt is wet again. Status: operator.
- While the game is paused, crops do not grow and tilled dirt does not turn wet or dry. Status: operator.
- A potato or carrot crop broken before it is ripe drops nothing. Status: operator.
- High grass, when broken, drops 1 wheat seeds with a chance of 50 percent, and nothing otherwise.
- A grown potato crop gives 3 to 4 potatoes, and a grown carrot crop 3 to 4 carrots. Not a power of two, because the operator chose the range.
- A grown wheat crop, when harvested, gives 2 to 3 wheat seeds and 2 to 3 wheat. Not a power of two, because the operator chose the range.
- Each crop has 8 growth stages, from stage 0 when planted to stage 7 when grown. This holds for potatoes, carrots and wheat. Status: operator.
- A crop takes 10 to 15 minutes to grow from planting to grown. This holds for potatoes, carrots and wheat. Not a power of two, because the operator chose the range.
- A potato, a carrot or wheat seeds can be planted only where the light level is 8 or more, and a crop grows only where the light level is 9 or more ([Light](LIGHT.md)). This holds for potatoes, carrots and wheat. Status: reference.
- Bonemeal applied to a crop that is not yet grown raises its growth stage by a random 2 to 5 stages, but never past grown, and one bonemeal is used up. This holds for potatoes, carrots and wheat. Status: reference.
- Bonemeal works on a crop that is not yet grown in any light, also in the dark. Status: operator.
- Bonemeal applied to a grown crop does nothing and is not used up (`specification/ITEMS.md`, Bonemeal). This holds for potatoes, carrots and wheat. Status: operator.
- A wheat crop broken before it is grown gives 1 wheat seeds. Status: reference.

Open numbers, not yet decided (`specification/BLOCKS.md`, `specification/WORLD.md`):
- The chance that a potato or carrot harvest gives 3 and the chance that it gives 4.
- The chances of each amount within the wheat harvest's ranges of wheat seeds and wheat.
- How the growth time of each crop falls within its range of 10 to 15 minutes.

## Wild patches

Patches of potatoes and carrots that world generation makes (`specification/WORLD.md`, Terrain). Status: operator.

- A patch holds 2 to 8 plants.
- A chunk holds a patch with a chance of 5 percent ([World: chunks](WORLD.md)). Not a power of two, because the operator chose the value.
- Patches occur in every biome.
- The crops of a patch stand on dirt, are made already grown, at stage 7, and do not grow.

## Crops: reference values

The reference game's numbers for its potato, carrot and wheat crops, next to the values above. The keys in square brackets name the source of each value; the pull request that added a value explains its key. The MVP crops take the reference rules for light, bonemeal on a crop that is not yet grown and the unripe wheat drop (see Crops above). The operator's harvests and growth time stand; for those the reference value is kept here for comparison. Potatoes and carrots are crops like wheat: each is one block kind with a growth-stage state, planted from the potato, the carrot or wheat seeds (`specification/BLOCKS.md`, Plants); there is no potato block or carrot block of any other kind.

| Rule | Potato crop | Carrot crop | Wheat crop | Status |
|---|---|---|---|---|
| Growth stages | 8, stages 0 to 7; the player sees 4 different looks [CR] | as the potato [CR] | 8 [WH] | template |
| Ground | tilled dirt [CR] | tilled dirt [CR] | tilled dirt [WH] | reference |
| Light needed to plant | 8 or more [CR] | 8 or more [CR] | not stated [WH] | reference; the MVP uses 8 for every crop (Crops) |
| Light needed to grow | 9 or more [CR] | 9 or more [CR] | not stated | reference; the MVP uses 9 for every crop (Crops) |
| Grown harvest | 2 to 5 potatoes, 3 5/7 on average [CR] | 2 to 5 carrots, 3 5/7 on average [CR] | 1 wheat and 1 to 4 wheat seeds [WH] | differs from the operator's values above, which stand |
| Harvest with the strongest luck enchantment (not in the MVP) | 5 3/7 on average [CR] | 5 3/7 on average [CR] | not given | reference, for the reference game |
| Broken before it is grown | not stated [CR] | not stated [CR] | 1 wheat seeds [WH] | reference for wheat; for potato and carrot the MVP value is nothing: operator (see Crops) |
| Bonemeal | raises the growth stage by a random 2 to 5 [CR] | as the potato [CR] | not stated [WH] | reference; the MVP uses it for every crop that is not yet grown, and on a grown crop it does nothing (Crops) |
| Time from planting to grown | not stated | not stated | not stated | open for the reference game; the operator's 10 to 15 minutes stands |

Food values of the produce. The hunger points are also in [Food](FOOD.md); their status is template [CR]. Saturation equals the hunger points ([Food: saturation](FOOD.md)). Status: operator.

| Food | Hunger points | Saturation |
|---|---|---|
| Potato (raw) | 1 | 1 |
| Carrot | 3 | 3 |

A baked potato is a potato smelted in the furnace [CR] ([Furnace](FURNACE.md)).

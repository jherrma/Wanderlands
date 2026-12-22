# Food

The hunger bar, saturation, exhaustion, how much each food fills the bar, eating, and poisoning. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Food

- The hunger bar holds 20 points. Status: template.
- The player cannot run while the hunger bar is at 6 or below. Status: template.
- Eating takes 1.6 seconds (32 ticks). Status: operator.
- How much hunger healing uses up: see [Player: health and healing](PLAYER.md).

## Food: saturation

Saturation is a store of food on top of the hunger bar (`specification/FOOD-AND-HUNGER.md`, Saturation).

- Saturation holds at most 10 points, half of the hunger bar. Status: operator.
- Saturation is used up before the hunger bar falls, and it empties twice as fast: work that would cost 1 hunger point costs 2 saturation points. Status: operator.
- Eating a food adds saturation equal to the food's hunger points, the full amount even where part of the hunger points does not fit in the bar, and never above 10. Status: operator.
- A new player in a new world and a player who returns after death start with saturation 0. Status: operator.
- Saturation is shown on the hunger bar: a segment that has saturation on it gets a thicker yellow-brown border and a soft warm-yellow glow around it, the glow shows on exactly the segments that have the border, and each segment stands for 2 saturation points (`specification/PLAYER.md`, Hunger). Status: operator.

## Food: exhaustion and falling hunger

Exhaustion is what makes saturation and hunger fall (`specification/FOOD-AND-HUNGER.md`, How hunger falls).

- Every full 2.0 of exhaustion removes one saturation point while saturation is left. Once saturation is empty, every full 4.0 of exhaustion removes one hunger point instead. Status: operator.
- Time adds exhaustion steadily: 4.0 for every 60 seconds, also while the player stands still. With saturation empty the hunger bar loses 1 point every 60 seconds, so a full bar of 20 points empties in 1,200 seconds, one day (see [Light](LIGHT.md), Day length). With saturation left, the same exhaustion uses saturation up first. Status: operator.
- Activities add exhaustion on top of the steady rate. Status: template.

| Activity | Exhaustion added | Status |
|---|---|---|
| Running | 0.1 for each block run | template |
| Jumping | 0.05 for each jump | template |
| Jumping while running | 0.2 for each jump, in place of the plain jump value | template |
| Swimming | 0.01 for each block swum | template |
| Breaking a block | 0.005 for each block broken | template |
| Hitting | 0.1 for each hit | template |

- Healing adds exhaustion too: 6.0 for each health point healed ([Player: health and healing](PLAYER.md)). Status: operator.
- On peaceful and in creative mode neither hunger nor saturation falls (`specification/DIFFICULTY.md`, `specification/GAME-MODES.md`). Status: operator.

## Food: values

How much each food fills the hunger bar, in hunger points (`specification/FOOD-AND-HUNGER.md`):

| Food | Hunger points | Status |
|---|---|---|
| Cooked beef | 8 | template |
| Cooked pork | 8 | template |
| Cooked chicken | 6 | template |
| Cooked mutton | 6 | template |
| Raw beef | 3 | template |
| Raw pork | 3 | template |
| Raw chicken | 2 | template |
| Raw mutton | 2 | template |
| Bread | 5 | template |
| Carrot | 3 | template |
| Cooked fish | 5 | template |
| Baked potato | 5 | template |
| Fish (raw) | 2 | operator |
| Boiled egg | 4 | operator |
| Potato (raw) | 1 | template ([Crops: reference values](CROPS.md)) |

Poisoning:
- Poisoning lasts 5 seconds and does 1 point of damage every 1.25 seconds. Status: template.
- Poisoning never lowers health below 1 point: poisoning cannot kill (`specification/FOOD-AND-HUNGER.md`). Status: operator.

Open numbers, not yet decided (`specification/FOOD-AND-HUNGER.md`):
- The chance that eating raw pork, raw chicken, raw mutton or raw fish poisons the player. Raw beef never poisons.

# Food

The hunger bar, how much each food fills it, and poisoning. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Food

- The hunger bar holds 20 points. Status: template.
- The player cannot run while the hunger bar is at 6 or below. Status: template.
- How much hunger healing uses up: see [Player: health and healing](PLAYER.md).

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
| Fish (raw) | open | open |
| Boiled egg | open | open |
| Potato (raw) | 1 | template ([Crops: reference values](CROPS.md)) |

Poisoning:
- Poisoning lasts 5 seconds and does 1 point of damage every 1.25 seconds. Status: template.
- Poisoning never lowers health below 1 point: poisoning cannot kill (`specification/FOOD-AND-HUNGER.md`). Status: operator.

Open numbers, not yet decided (`specification/FOOD-AND-HUNGER.md`):
- The chance that eating raw pork, raw chicken, raw mutton or raw fish poisons the player. Raw beef never poisons.
- How fast hunger falls over time, and how much each activity (running, jumping, swimming, breaking blocks, hitting) adds.

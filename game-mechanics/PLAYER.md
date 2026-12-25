# Player

Player health and healing, movement, falls, air and drowning, reach, and death and return. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Player: health and healing

- The player's maximum health is 20 points (10 segments of the health bar). Status: template.
- Healing while fed: 1 point every 4 seconds while the hunger bar is at 18 or more. Status: template.
- Fast healing: 1 point every 0.5 seconds while the hunger bar is full and saturation is left. Status: operator.
- Each point healed costs 6.0 exhaustion. Exhaustion uses up saturation first, 2.0 for each saturation point, and then the hunger bar, 4.0 for each hunger point ([Food: exhaustion and falling hunger](FOOD.md)): 3 saturation points, or 1.5 hunger points once saturation is empty, per health point. Status: operator.
- Peaceful: health comes back at 2 points per second, with or without food. Status: operator.
- Easy, medium and hard heal by the same rules: healing while fed and fast healing. Status: operator.
- No healing while the player's air is empty and their eyes are under water (see [Player: falls, air and drowning](#player-falls-air-and-drowning)). Status: operator.
- Starving: when the hunger bar is empty, the player loses 1 point every 4 seconds. Status: template.
  - Peaceful: no starving (`specification/DIFFICULTY.md`). Status: operator.
  - Easy: starving stops at 10 health. Status: operator.
  - Medium: starving never stops, and can kill. Status: operator.
  - Hard: starving never stops, and can kill. Status: operator.

## Player: movement

- Walking: 4.317 blocks per second. Status: template.
- Running: 7.0 blocks per second. Status: template.
- Ducking: 1.295 blocks per second. Status: template.
- Eye height: 1.62 blocks standing, 1.27 blocks ducking, 0.54 blocks swimming (the 0.6-block pose in `CREATURES.md`, Creatures: sizes). Status: standing and ducking template; swimming operator.
- Jump height: about 1.25 blocks. Status: template.
- Step height: 0.6 blocks, kept as a reference only. The player does not step up a rise without stairs (`specification/PLAYER.md`). Status: template, reference only.
- Flying in creative mode: about 10.92 blocks per second. Status: template. This replaces the earlier value of 10.79.
- Running while flying in creative mode (W pressed twice quickly, as for running on the ground; `specification/CONTROLS.md`): 21.6 blocks per second. Status: template.
- Rising and sinking while flying in creative mode: 7.49 blocks per second. Status: template.

## Player: falls, air and drowning

- Gravity: the player's downward speed grows by 0.08 blocks per tick, every tick (0.08 blocks per tick squared). Status: template.
- Fastest fall: 78.4 blocks per second (3.92 blocks per tick). Status: template. The wiki's player speed table gives 77.71 blocks per second instead, so the exact value is open.
- A fall of up to 3 blocks does no damage. Status: template.
- Fall damage: 1 point for each block fallen beyond 3, rounded down. Status: template; the formula is not verified.
- Air lasts 15 seconds under water. Status: template.
- Air runs down only while the player's eyes are under water; the eye level is the eye height of [Player: movement](#player-movement) for the player's current pose: standing, ducking or swimming. Status: operator.
- Once the player's eyes are out of the water, air comes back at a steady rate: from empty to full in 4 seconds. Status: operator.
- The first drowning hit comes at the moment air runs out, except as the next bullet says. After it, drowning does 2 points of damage every second while air stays empty. Status: the 2 points every second template; the first hit at the moment air runs out operator.
- A drowning hit never comes less than 1 second after the previous one, also when air runs out again after a short breath with the eyes out of the water for a moment. The first hit still comes at the moment air runs out when there was no drowning hit in the last second. Status: operator.
- While air is empty and the eyes are under water, the player does not heal at all, on every difficulty: not on peaceful, not while fed, and not by fast healing. Status: operator.
- Air does not run down in creative mode. Status: operator.
- A player who returns after dying has full air. Status: operator.
- Air is shown as the air bar, 10 segments just above the hunger bar (`specification/PLAYER.md`, Air). Status: operator.
- Each segment stands for a tenth of full air, counted rounding up: a segment is filled while any part of its tenth is left, so the last segment empties at the moment air is empty. There are no half-filled segments. Status: operator.
- Segments fill from the left, so the rightmost filled segment empties first. Status: operator.
- A segment that is used up shows a burst for 0.25 seconds and then shows as empty; the segments that are left keep their places. The 0.25 seconds pass with the game: while the game is paused, the burst holds. Status: operator.
- A segment that returns when air comes back above water fills, growing from small to full size, over 0.25 seconds. Status: operator.
- A segment that comes back while its burst is still showing ends the burst at once and fills, like any returning segment. Status: operator.
- A segment that is used up while it is still filling stops filling and bursts at once, like any used-up segment (burst, then empty). Status: operator.
- The air bar is shown only while air is not full. When air is full again, the bar hides once the last segment has finished filling. Status: operator.

## Player: swimming

- Swimming on the surface of still water: 2.20 blocks per second. Status: template.
- Partly under water: 1.97 blocks per second. Status: template.
- Sinking in water without swimming up: the downward speed grows by 0.04 blocks per tick, every tick, which is half the gravity. Status: operator. The wiki gives no number; this is the operator's value.
- Running in water (sprint-swimming) is faster than swimming (`specification/FLUIDS.md`; status operator). The speed is 3.92 blocks per second. Status: template.

- Swimming up (holding space in water): a steady rise of 0.8 blocks per second. Status: template. At the surface the player stays afloat with the eyes out of the water for as long as space is held.
- Sinking faster (holding control in water): a steady descent of 0.8 blocks per second added to the player's sinking at that moment. Status: template.
- Top sinking speed in water, whether by itself or after a fall: 1.0 blocks per second. Status: operator.
- Which swimming speed applies: 2.20 blocks per second while the eyes are out of the water, 1.97 blocks per second while the eyes are under the water. Status: template.
- Swimming under water with the flow of flowing water: 1.81 blocks per second. Against the flow: 0.39 blocks per second. Status: template.
- Flowing water pushes the player along its flow at 1.39 blocks per second, whatever its level. Water that falls straight down pushes the player down at the same speed. Status: template.
- The swimming pose (0.6 blocks high) applies while the player runs in water with the whole body under water, and ends when the player stops running or reaches the surface. Status: template.
- Space in water never jumps; it only swims up. Status: operator.

Open numbers, not yet decided:

## Field of view

- The field of view is the angle the view shows from the bottom to the top of the picture, in degrees. The player sets it in the settings (`specification/MENUS.md`). Status: template.
- The setting runs from 30 degrees to 110 degrees, in steps of 1 degree. Status: template.
- The starting value is 70 degrees. Status: template.

## Reach

The reach for blocks and the reach for hitting creatures are two separate values (`specification/PLAYER.md`, `specification/TOOLS-AND-WEAPONS.md`).

- Reach for breaking and placing blocks: 4.5 blocks in survival mode, 5 in creative mode. Status: operator.
- Reach for hitting creatures: 3 blocks in survival mode, 5 in creative mode. Status: operator.

## Player: death and return

- After returning, nothing can hurt the player for 5 seconds (`specification/PLAYER.md`, Death and return). Status: operator.
- A good place to return at near the world's original spawn point has at least 10 blocks of safe ground around it (`specification/PLAYER.md`, Spawn point). Status: operator.
- Safe ground counts only within 16 blocks of the good place to each side (`specification/PLAYER.md`, Spawn point). Status: operator.
- The search for a good place goes at most 8 chunks from the chunk of the world's original spawn point to each side (`specification/PLAYER.md`, Spawn point). Status: operator.

# Fluids

This file states which fluids the MVP has, how they spread and stop, how the player moves in and out of them, and how lava hurts. It is part of the MVP (`SPECIFICATION.md`). Numbers, such as how far and how fast water and lava spread, are data in `game-mechanics/FLUIDS.md` (Water, Lava), which the operator writes.

## Which fluids exist

- The MVP has two fluids: water and lava (`BLOCKS.md`).
- Most of this file is about water. What lava does, and how it spreads, are in Lava below. Where lava is found when the world is made is in `WORLD.md` (Caves).

## Still water and flowing water

- Water comes in two forms the player can tell apart by looking: still water and flowing water.
- **Still water** is a full block of water that stays where it is. Seas and lakes made by world generation are still water (`WORLD.md`, `BIOMES.md`).
- **Flowing water** is water that has left still water. It is shallower than still water and shows the direction it moves in.
- Every flowing water block is fed by still water. When nothing feeds it any more, it dries up step by step and leaves air behind, unless it has become still water (see New still water).
- **Water level.** Every water block has a level that says how far it is from the still water that feeds it. Still water has the lowest level. Flowing water that spreads to the sides has one level more for each block it has travelled. Water that falls straight down has a level of its own, the falling level, whatever its distance. The levels are data in `game-mechanics/FLUIDS.md` (Water).

## How water spreads

- Water spreads only into places held by air or by a passable block that is not solid, which it sweeps away (see below; `BLOCKS.md`). It never moves into or through a solid block.
- Water flows down first. Where the place below it is open, it falls straight down as a column, and it spreads again where it lands.
- Where it cannot flow down, water spreads to the sides. Where it can spread to several sides, it spreads evenly to all of them; it does not prefer the side that leads soonest to a way down. It grows shallower with every block it travels and stops after a limited distance from the still water that feeds it. A fall resets that distance, so water can run down a slope or a cliff and spread again at the bottom. On flat ground, how far water spreads from the still water that feeds it is data in `game-mechanics/FLUIDS.md` (Water).
- Water spreads step by step, one block at a time, at a fixed pace, so the player can watch it move. It never fills a space at once. The pace is data in `game-mechanics/FLUIDS.md` (Water).
- When the player breaks a block next to water, water flows into the new opening. This is the main way water moves in the MVP.
- When the player places a block in the path of flowing water, the water behind it stops being fed and dries up.
- Only solid blocks and doors stop water. Water never flows into or through a solid block, a glass block included, or through a door, open or closed (`BLOCKS.md`).
- Leaves stop water: water never flows into or through leaves of any tree type.
- **Water sweeps small blocks away.** A passable block that is not solid, such as a torch, a sapling, grass, high grass, a flower or a crop, is swept away when flowing water reaches its place: the water takes the place, and the block drops as an item. Its drop is the same as when the player breaks it by hand (`BLOCKS.md`, `ITEMS.md`). A replaceable block, such as grass, is swept away in the same way.
- A glass pane can hold water. When the player places a pane in a place held by water, the pane and the water share that place, and the water stays. Water does not flow through a pane's place in any other way. When a pane that holds water is broken, the water stays in its place as still water.

## New still water

- Flowing water turns into still water where two or more still water blocks lie next to it on its sides (not above or below it), and the place beneath it is a block that water cannot flow into: a solid block or still water. For example, a flowing water block between two still water blocks in a row on solid ground turns into still water.
- This is how the player makes new still water, for example by digging a channel between two still water blocks. Water poured from a bucket is still water (see Buckets below).
- Lava never does this: flowing lava never creates still lava (see Lava).

## Water and the world

- A freshly made world is at rest. No water flows until the player changes a block next to it. World generation leaves no water that would flow on its own.
- Water lets light pass in part: the deeper the player looks into it, the darker it gets (`BLOCKS.md`). Each block of water takes 1 level more from light than air does (`game-mechanics/LIGHT.md`).
- Water spreads in parts of the world the player is not near in the same way as near the player. When a part of the world is not loaded, its water waits and goes on spreading when it is loaded again. It never skips to a different result.
- Water that is still spreading when the world is saved goes on spreading after the world is loaded (`WORLD.md`).
- The same blocks and the same changes give the same water on every platform (`PLATFORMS.md`).

## The player and water

- The player cannot break water, and the player's reach passes through it to the block behind. The player fills an empty bucket with water by holding it and using the right mouse button on still water (`ITEMS.md`, see Buckets below). The player pours it out again as in Buckets below.
- The player can place a block in a place held by water. The block takes the place of the water, except a glass pane, which shares it (see How water spreads).
- In water the player swims (`PLAYER.md`). The player moves more slowly than on land, sinks slowly unless they swim upwards, and can swim up, down and to the sides.
- The player can run in water, as on land (`CONTROLS.md`): running in water is faster than swimming. How fast is data in `game-mechanics/PLAYER.md` (Player: swimming).
- In creative mode, a flying player who enters water keeps flying (`GAME-MODES.md`).
- Flowing water pushes the player, and items lying in it, in the direction it flows.
- An item in water floats: it rises to the surface and stays there. Falling water carries it down instead.
- At the edge of water, the player can climb out onto a block one step above the water by holding space while moving against it (`CONTROLS.md`, Movement).
- Water ends a fall: a player who is in water falls no further, so a fall that ends in water does no damage, and a player who swims up and sinks back down takes none either. The fall counts again from the moment the player leaves the water.
- Under water the player's view is tinted and does not reach as far as in the open. What counts is the player's eyes, not their feet: the view changes when the eyes go under the surface and goes back to the open view as soon as they come out.
- With the eyes under water, the player sees the water around them from inside: the surface is seen from below, and no surfaces show inside the water around them. Seen from above, deep water still looks darker than shallow water.
- The view under water is tinted a dark blue and fades into that colour with distance. Right after the eyes go under, it reaches only a few blocks. While the eyes stay under, it clears with time, not with depth, until it reaches its full distance under water. Every new dive starts thick again. The time passes with the game: while the game is paused it holds. The numbers and the colour are data in `game-mechanics/FLUIDS.md` (View under water).
- The colour may differ by biome later; until then every biome has the same.
- The sky's sun, moon, stars and clouds, when the game draws them, are not hidden by the view under water.

## Air under water

- The player has air. It is shown only while it is not full, as the air bar, a row of segments just above the hunger bar; how the bar shows it, and when it hides, is in `PLAYER.md`, Air.
- Air runs down over time only while the player's eyes are under water: what counts is the eye level, not the feet. When it is empty, the player is hurt at that moment, unless running out of air hurt them a moment before, and then over time, until their eyes are out of the water, and can drown (`PLAYER.md`). While the player's air is empty and their eyes are under water, health does not come back, on every difficulty level.
- When the player's eyes are out of the water, air fills up again at a steady rate.
- Drowning is part of survival mode on every difficulty level, peaceful included. Difficulty does not change how long air lasts or how much running out of it hurts (`DIFFICULTY.md`). In creative mode air does not run down and the player cannot drown (`GAME-MODES.md`).
- How long air lasts, how fast it comes back and how much running out hurts are data in `game-mechanics/PLAYER.md`.
- Creatures of the land also have air and can drown (`MOBS.md`).

## Water and falling blocks

- Water does not hold up a falling block. Sand or gravel that falls into water sinks to the bottom and takes the place of the water where it comes to rest (`FALLING-BLOCKS.md`).

## Water and fire

- Water that reaches the place of a fire puts the fire out (`FIRE.md`).
- A player or creature that is burning stops burning when it enters water (`FIRE.md`).

## Lava

- Lava is a fluid. Like water, it comes as still lava and flowing lava.
- The player cannot break lava, with the hand or with any tool (`BLOCKS.md`).
- Lava gives light, still and flowing alike, at the brightest light level (`BLOCKS.md`, Light; `game-mechanics/LIGHT.md`, Light).

### How lava spreads

- Lava spreads by the same rules as water (see How water spreads): it flows down first, spreads to the sides where it cannot flow down, grows shallower with every block it travels, and a fall resets its distance. It spreads only into air or a replaceable block.
- Lava spreads a much shorter way than water and much more slowly: on flat ground it reaches only a few blocks from the still lava that feeds it, and it moves one block at a time at a slow pace. Its level grows by more per block than the level of water does. The distance, the pace and the levels are data in `game-mechanics/FLUIDS.md` (Lava).
- Flowing lava never creates still lava, in any arrangement. Every flowing lava block is fed by still lava; when nothing feeds it any more, it dries up step by step and leaves air behind.

### Lava and the player

- **Damage.** A player in lava is hurt by the damage rule (`TOOLS-AND-WEAPONS.md`): a fixed amount of damage per hit, one hit at a fixed interval, for as long as the player is in lava. Creatures in lava take the same damage in the same way (`MOBS.md`). Armour would reduce this damage, but the MVP has no armour (`proposals/ARMOUR.md`). The amount and the interval are data in `game-mechanics/FLUIDS.md` (Lava).
- **Burning.** Lava sets the player or creature in it burning (`FIRE.md`). While it stays in lava, lava keeps hurting it directly, and its burning time starts over all the time. After it leaves lava it goes on burning for some time, taking a small amount of damage at a fixed interval, until the burning ends or water puts it out. How long burning after lava lasts and how much it hurts are data in `game-mechanics/FLUIDS.md` (Lava).
- **Movement.** In lava the player moves much more slowly than on land. The player cannot run in lava. The player sinks in lava as in water, but more slowly. Holding space swims the player up and holding control makes the player sink faster, as in water, but both more slowly than there; space never jumps. At the edge of lava, the player can climb out as at the edge of water (`CONTROLS.md`, Movement). A player who falls into lava falls more slowly, and each moment spent in lava shortens the fall that counts for fall damage. The speeds and how much the fall is shortened are data in `game-mechanics/FLUIDS.md` (Lava).
- Flowing lava pushes the player in the direction it flows, as flowing water does, but more slowly. Lava that falls straight down pushes the player down in the same way. How fast is data in `game-mechanics/FLUIDS.md` (Lava).
- In creative mode, a flying player who enters lava keeps flying (`GAME-MODES.md`).
- In creative mode the player cannot be hurt by lava or by burning (`GAME-MODES.md`).
- For a short time after returning from death, lava does not set the player burning (`PLAYER.md`, Death and return).

### Lava and other blocks

- **Lava and water.** Where lava and water meet, one of them turns into a block, by this table (`BLOCKS.md`, Obsidian):

| Lava | Water | Result |
|---|---|---|
| Still lava | still or flowing water that touches it on its top or on one of its sides | the still lava turns into obsidian |
| Flowing lava | still or flowing water beside it | the flowing lava turns into cobblestone |
| Flowing lava that flows down onto water from above | still or flowing water | the water turns into stone |

- Flowing lava never turns into obsidian.
- **Lava and obsidian.** Water and lava never flow into or through obsidian, and lava never changes or destroys it (`BLOCKS.md`, Obsidian).
- **Lava and fire.** Lava starts fires: an empty place just above lava, directly above it or one place to the side of that, that touches a flammable block can catch fire, and the fire then spreads to the flammable blocks around it (`FIRE.md`). Still lava and flowing lava both do this. The difficulty level does not change how lava starts fires or how they spread (`FIRE.md`, `DIFFICULTY.md`). The area is data in `game-mechanics/FIRE.md` (Fire: starting).
- **Lava and glass.** Lava never flows into or through a glass block or a glass pane, and never changes, destroys or sets alight either one (`FIRE.md`). A pane holds water only, never lava.
- **Lava and items.** An item that lands in lava burns and is destroyed, whatever the item. Lava does not push items along, as flowing water does.

## Buckets

- The wood bucket holds water only: it can never hold lava. The iron bucket can hold water or lava (`ITEMS.md`).
- The player fills an empty bucket, wood or iron, with water by holding it and using the right mouse button while pointing at still water. While the player holds an empty bucket, the reach stops at the first still water it meets, so the player can point at it.
- The player fills an empty iron bucket with lava in the same way, from still lava. The wood bucket is never filled with lava.
- When one bucket of a stack is filled, the filled bucket goes into the inventory, and is dropped at the player when there is no room. A single empty bucket is replaced by the filled one in the hand.
- An emptied bucket is an empty bucket again, in the hand. The fluid poured out is a still block, and may be poured into the place of flowing fluid.
- A bucket cannot be filled from flowing water. Filling a bucket with still water uses up that still water. Emptying a filled bucket places its fluid in the place next to the block the player points at within reach, and never replaces an existing block (`ITEMS.md`). Removing still water with a bucket therefore leaves the flowing water it fed to dry up, as in How water spreads.
- In creative mode the bucket in hand stays as it is, whether it is filled or emptied, and a wood bucket used on still lava stays too. Filling an empty bucket, a single one or one of a stack, puts a filled bucket into the inventory, dropped at the player when there is no room, and takes the still water or still lava out of the world (`GAME-MODES.md`).

## Rules

- Water behaves the same in survival and in creative mode (`GAME-MODES.md`).
- Water never changes a solid block. The only blocks it removes are the passable blocks that are not solid, which it sweeps away (see How water spreads).

## Open questions

- New still water: must the place beneath the flowing water be a block water cannot flow into, or is two still water blocks beside it enough on its own?

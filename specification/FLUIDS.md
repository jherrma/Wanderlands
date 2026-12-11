# Fluids

This file states which fluids the MVP has, how they spread and stop, how the player moves in and out of them, and how lava hurts. It is part of the MVP (`SPECIFICATION.md`). Numbers, such as how far and how fast water and lava spread, are data in `game-mechanics/FLUIDS.md` (Water, Lava), which the operator writes.

## Which fluids exist

- The MVP has two fluids: water and lava (`BLOCKS.md`).
- Most of this file is about water. What lava does, and how it spreads, are in Lava below; where it is found is an open question below.

## Still water and flowing water

- Water comes in two forms the player can tell apart by looking: still water and flowing water.
- **Still water** is a full block of water that stays where it is. Seas and lakes made by world generation are still water (`WORLD.md`, `BIOMES.md`).
- **Flowing water** is water that has left still water. It is shallower than still water and shows the direction it moves in.
- Every flowing water block is fed by still water. When nothing feeds it any more, it dries up step by step and leaves air behind.
- **Water level.** Every water block has a level that says how far it is from the still water that feeds it. Still water has the lowest level. Flowing water that spreads to the sides has one level more for each block it has travelled. Water that falls straight down has a level of its own, the falling level, whatever its distance. The levels are data in `game-mechanics/FLUIDS.md` (Water).

## How water spreads

- Water spreads only into places held by air or by a replaceable block (`BLOCKS.md`). It never moves into or through a solid block.
- Water flows down first. Where the place below it is open, it falls straight down as a column, and it spreads again where it lands.
- Where it cannot flow down, water spreads to the sides. It grows shallower with every block it travels and stops after a limited distance from the still water that feeds it. A fall resets that distance, so water can run down a slope or a cliff and spread again at the bottom. On flat ground, how far water spreads from the still water that feeds it is data in `game-mechanics/FLUIDS.md` (Water).
- Water spreads step by step, one block at a time, at a fixed pace, so the player can watch it move. It never fills a space at once. The pace is data in `game-mechanics/FLUIDS.md` (Water).
- When the player breaks a block next to water, water flows into the new opening. This is the main way water moves in the MVP.
- When the player places a block in the path of flowing water, the water behind it stops being fed and dries up.
- Flowing water never creates still water. The amount of still water in the world changes only when the player removes it by placing a block in its place; whether filling a bucket also removes it is an open question below. Whether the player can make new still water is an open question below.
- A replaceable block that water flows into, such as grass, is removed.
- A glass block is solid: water never flows into or through it (`BLOCKS.md`).
- Leaves stop water: water never flows into or through leaves of any tree type. Which other blocks that are not full solid blocks stop water is an open question below.
- A glass pane can hold water. When the player places a pane in a place held by water, the pane and the water share that place, and the water stays. Water does not flow through a pane's place in any other way.

## Water and the world

- A freshly made world is at rest. No water flows until the player changes a block next to it. World generation leaves no water that would flow on its own.
- Water lets light pass in part: the deeper the player looks into it, the darker it gets (`BLOCKS.md`).
- Water spreads in parts of the world the player is not near in the same way as near the player. When a part of the world is not loaded, its water waits and goes on spreading when it is loaded again. It never skips to a different result.
- Water that is still spreading when the world is saved goes on spreading after the world is loaded (`WORLD.md`).
- The same blocks and the same changes give the same water on every platform (`PLATFORMS.md`).

## The player and water

- The player cannot break water, and the player's reach passes through it to the block behind. The player fills an empty bucket with water by holding it and using the right mouse button on still water (`ITEMS.md`, see Buckets below). Whether the player can pour water out of a bucket again is an open question in `ITEMS.md`.
- The player can place a block in a place held by water. The block takes the place of the water, except a glass pane, which shares it (see How water spreads).
- In water the player swims (`PLAYER.md`). The player moves more slowly than on land, sinks slowly unless they swim upwards, and can swim up, down and to the sides.
- Flowing water pushes the player, and items lying in it, in the direction it flows.
- At the edge of water, the player can climb out onto a block one step above the water by swimming against it, in the same way as climbing a one-block step on land.
- A fall that ends in water deep enough hurts the player less than a fall onto solid ground, or not at all. How deep the water must be is data in `game-mechanics/PLAYER.md`.
- Under water the player's view is tinted and does not reach as far as in the open.

## Air under water

- The player has air. It is shown only while it is not full.
- While the player's head is under water, air runs down over time. When it is empty, the player is hurt over time until their head is out of the water, and can drown (`PLAYER.md`).
- When the player's head is out of the water, air fills up again quickly.
- Drowning is part of survival mode on every difficulty level, peaceful included. Difficulty does not change how long air lasts or how much running out of it hurts (`DIFFICULTY.md`). In creative mode the player cannot drown (`GAME-MODES.md`).
- How long air lasts and how much running out hurts are data in `game-mechanics/PLAYER.md`.
- Creatures of the land also have air and can drown in the same way (`MOBS.md`).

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
- **Movement.** In lava the player moves much more slowly than on land: slower to the sides than up and down. The player cannot run in lava. A player who falls into lava falls more slowly, and each moment spent in lava shortens the fall that counts for fall damage. The speeds and how much the fall is shortened are data in `game-mechanics/FLUIDS.md` (Lava).
- In creative mode the player cannot be hurt by lava or by burning (`GAME-MODES.md`).

### Lava and other blocks

- **Lava and water.** When flowing lava meets water, from the side, from above or from below, the water turns into stone. Where water, still or flowing, touches still lava on the lava's top or on one of its sides, that still lava turns into obsidian (`BLOCKS.md`, Obsidian). Flowing lava never turns into obsidian.
- **Lava and obsidian.** Water and lava never flow into or through obsidian, and lava never changes or destroys it (`BLOCKS.md`, Obsidian).
- **Lava and fire.** Lava starts fires: an empty place near lava that touches a flammable block can catch fire, and the fire then spreads to the flammable blocks around it (`FIRE.md`). Still lava and flowing lava both do this. How near the lava must be is in `game-mechanics/FIRE.md` (Fire).
- **Lava and glass.** Lava never flows into or through a glass block or a glass pane, and never changes, destroys or sets alight either one (`FIRE.md`). A pane holds water only, never lava.
- **Lava and items.** An item that lands in lava burns and is destroyed. Lava does not push items along, as flowing water does.

## Buckets

- The wood bucket holds water only: it can never hold lava. The iron bucket can hold water or lava (`ITEMS.md`).
- The player fills an empty bucket, wood or iron, with water by holding it and using the right mouse button while pointing at still water. While the player holds an empty bucket, the reach stops at the first still water it meets, so the player can point at it.
- Whether a bucket can also be filled from flowing water, whether filling a bucket removes the still water it was filled from, how the iron bucket is filled with lava, and how a bucket is emptied are open questions in `ITEMS.md`.

## Rules

- Water behaves the same in survival and in creative mode (`GAME-MODES.md`).
- Water never changes a solid block, and never destroys a block other than a replaceable one.

## Open questions

- Besides the lowest open spaces of the world, which are filled with lava when the world is made (`WORLD.md`, Caves), where is lava found?
- Can the player make new still water? One proposal: flowing water that lies between two or more still water blocks beside it, above a solid block or above still water, turns into still water. Would this replace the rule above that flowing water never creates still water? Pouring water from a bucket is the other way, an open question in `ITEMS.md`. Without either, the still water of the world can only shrink.
- Besides leaves and solid blocks, which blocks stop water from flowing into or through their place?
- Does flowing water wash away passable blocks that are not replaceable, such as a sapling, and do they drop as items? (The torch is decided: water destroys it and drops it as an item, `BLOCKS.md`, Torch.)
- Does a grass plant removed by water drop anything?
- When water can spread to several sides, does it prefer the side that leads soonest to a way down, or does it spread evenly?
- Can the player swim faster by running in water?
- Does flying in creative mode stop when the player enters water?
- When a glass pane that holds water is broken, does the water stay as still water in its place?

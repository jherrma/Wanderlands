# Fire

This file states what fire is, which blocks burn, how fire spreads and goes out, and how it hurts the player and creatures. It is part of the MVP (`SPECIFICATION.md`). Numbers, such as how fast fire spreads and how much it hurts, are data in `game-mechanics/FIRE.md` (Fire).

## What fire is

- Fire is a block. It sits in an empty place: either above a solid block, or on the side of a flammable block. Fire with no solid block beneath it does not last (see How fire goes out).
- Fire never takes the place of the block that burns. It sits next to it.
- Fire is passable: the player and creatures can walk into it.
- Fire gives light (`BLOCKS.md`, Light).

## Which blocks burn

- Every wooden block of the game is flammable: it can catch fire. These are:
  - the logs of every tree type (oak log, birch log, beech log and pine log);
  - the planks of every tree type;
  - the leaves of every tree type (oak leaves, birch leaves, beech leaves and pine needles);
  - the saplings of every tree type;
  - wooden stairs of every tree type;
  - the fence;
  - the fence gate;
  - the wooden door;
  - the workbench;
  - the chest;
  - the bed.
- Grass, high grass, flowers and crops are flammable too.
- Blocks that are not on this list do not burn. Torches do not burn. Stone, cobblestone, ores, dirt, sand, gravel, bedrock, the furnace, stone stairs, the glass block, the glass pane and obsidian never burn. Lava does not set glass alight.
- Each flammable block kind has its own flammability: how readily fire spreads to it, and how fast it burns down. The values are in `game-mechanics/FIRE.md` (Fire).
- A flammable block next to fire burns. After some time it is consumed: it burns down and is gone, leaving an empty place and no drop.
- When fire burns down one of the two squares of a bed, the whole bed is gone: both squares are left empty, with no drop.
- When fire burns down one half of a wooden door, the whole door is gone: both halves are left empty, with no drop.

## How fire starts

- Lava starts fires. An empty place near lava, still or flowing, that touches a flammable block can catch fire (`FLUIDS.md`). How near the lava must be is in `game-mechanics/FIRE.md` (Fire: starting).
- Fire that is burning starts new fire as it spreads (see below).
- The player lights fire with the lighter (`ITEMS.md`): used on a block, it starts fire in the empty place there, on top of a solid block or on the side of a flammable block. Fire can sit on a glass block.

## How fire spreads

- Fire spreads to flammable blocks near it: it starts new fire in an empty place next to a flammable block.
- Fire spreads only to blocks that burn. A block that does not burn, such as stone, sand, water or glass, never catches fire from fire next to it, and an empty place with no flammable block next to it never catches fire.
- Whether fire spreads is a matter of chance. The chance is higher the more flammable the neighbouring block is, and lower the longer the fire has already burned.
- Difficulty does not change how fire spreads: fire spreads in the same way on every level (`DIFFICULTY.md`).
- Fire spreads step by step, so the player can watch it move. How far it reaches, and how often it tries to spread, are in `game-mechanics/FIRE.md` (Fire).

## How fire goes out

- Fire that has no flammable block next to it goes out after a short time.
- Fire goes out when the player hits it, or places a block in its place. No block keeps fire burning for ever.
- Fire goes out when water reaches its place (`FLUIDS.md`).
- Fire goes out when rain falls on it. Rain is not in the MVP (`proposals/WEATHER.md`).
- Fire goes out when it has no solid block beneath it. This holds also for fire on the side of a flammable block: with no solid block beneath it, it still goes out. Fire never floats. How soon it goes out is in `game-mechanics/FIRE.md` (Fire).

## Fire, the player and creatures

- Fire hurts the player and creatures that stand in it, by the damage rule (`TOOLS-AND-WEAPONS.md`), and sets them burning when they stay in it for a moment; a very brief touch only hurts.
- A player or creature that is burning goes on taking damage for a short time after it leaves the fire.
- A creature that dies while burning drops its meat cooked.
- Water puts out burning: a player or creature that is burning stops burning when it enters water (`FLUIDS.md`).
- Lava hurts the player and creatures in it, and sets them burning for longer than fire does (`FLUIDS.md`, Lava).
- How much fire hurts, and how long burning lasts, are in `game-mechanics/FIRE.md` (Fire); for lava, in `game-mechanics/FLUIDS.md` (Lava).
- In creative mode the player cannot be hurt by fire or by burning (`GAME-MODES.md`).
- For a short time after returning from death, the player cannot start burning (`PLAYER.md`, Death and return).

## Fire and items

- Fire destroys items lying in the world: an item dropped into fire, or reached by fire, burns and is destroyed, as an item in lava is (`FLUIDS.md`, Lava and items; `ITEMS.md`).
- When a chest burns down, the items in it fall out as when it is broken (`BLOCKS.md`, Chest), and the fire can burn them like any dropped item. In a large chest this holds for the half that burns, as when one half is broken (`BLOCKS.md`, Large chest).

## Open questions

- Does lightning start fires? Lightning is not in the MVP.
- Does rain stop a player or creature from burning? (Rain is not in the MVP.)
- Resolved: fire spreads and burns out only while a player is within 8 chunks of it, as in the reference game. Beyond that it stops updating, but it still hurts creatures standing in it.

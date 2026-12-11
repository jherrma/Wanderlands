# Fluids: water and lava

How water and lava spread, their levels, lava damage and movement, and where lava is found. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Water

`specification/FLUIDS.md`. Times are in seconds and in ticks; one tick lasts 0.05 second ([Breaking times](BREAKING-TIMES.md)). Not powers of two, because they follow the reference game one to one.

- Water spreads up to 7 blocks to the sides from the still water that feeds it, on flat ground. Status: reference.
- Water spreads one block every 5 ticks (0.25 seconds). Status: reference.
- Water levels: still water is level 0; flowing water is level 1 to 7, one level more for each block it has travelled from the still water; water that falls straight down is level 8. Status: reference.
- Downwards, water falls as far as it can, until a block stops it. Status: reference.
- The sea is water up to sea level, level 62 ([World: world height](WORLD.md)). Status: operator.

Open numbers, not yet decided:
- Whether flowing water between two or more still water blocks, above a solid block or above still water, turns into still water (`specification/FLUIDS.md`, Open questions). Status: open.

## Lava

`specification/FLUIDS.md` (Lava), `specification/FIRE.md`. Health is counted in points; the player has 20 ([Player: health and healing](PLAYER.md)). Not powers of two, because they follow the reference game one to one.

Spreading:
- Lava spreads up to 3 blocks to the sides from the still lava that feeds it, on flat ground. Status: reference.
- Lava spreads one block every 30 ticks (1.5 seconds). Status: reference.
- Lava levels: still lava is level 0; its level grows by 2 for each block it travels to the side (2, 4 and 6). Status: reference.
- Flowing lava never creates still lava. Status: reference.
- Light level: 15 ([Light sources](LIGHT.md)). Status: reference.

Collecting and placing:
- Lava is collected only with a bucket, and placed only from a bucket. A still lava block cannot be broken in any other way. Status: reference.
- Explosions do not destroy flowing lava. Explosions are not in the MVP. Status: reference.

Lava and other things:
- An item dropped in lava is destroyed. Status: reference.
- Lava does not push items along; flowing water does. Status: operator.
- Flowing lava that meets water makes stone or cobblestone. Status: reference.
- Water that touches still lava turns the lava into obsidian ([Obsidian: forming](OBSIDIAN.md)). Status: reference.

Damage:
- Lava hurts the player 4 points every tick while the player is in lava, reduced to one hit every 0.5 seconds (10 ticks) by damage immunity: 8 points per second. Creatures in lava take the same damage. Status: reference. Lava also sets the player or creature burning ([Fire](FIRE.md)). Status: reference.
- Armour would reduce lava damage; the MVP has none (`proposals/ARMOUR.md`). Status: reference.
- After leaving lava, the player or creature goes on burning for about 15 seconds (300 ticks), taking 1 point every second. Water puts the burning out. Status: reference.

Movement:
- In lava the player moves at about half the speed to the sides, and at about 80 percent of the speed up and down. Status: reference.
- The player cannot run in lava. Status: reference.
- Each tick in lava halves the fall distance that counts for fall damage ([Player: falls, air and drowning](PLAYER.md)). Status: reference.

Open numbers, not yet decided:
- The amount by which armour reduces lava damage, once the game has armour.
- When flowing lava meets water, which cases make stone and which make cobblestone? `specification/FLUIDS.md` says stone in every case. Status: open.

## Lava: where it is found

Where the reference game puts lava when it makes the world (`specification/FLUIDS.md`, Open questions). The levels are this world's ([World: reference heights](WORLD.md)). Status: reference, for the reference game.

- In caves and canyons between levels 1 and 9, deep underground.
- As the fill of underground water bodies (aquifers) deep below the surface.
- In small lava lakes nearer the surface.
- As lava springs on the sides of caves, ravines, mineshafts or cliffs above ground.
- Placed in some buildings: some village weaponsmiths, the end-portal rooms of strongholds, and woodland mansions. None of these buildings is in the MVP.

The MVP world uses only the deep lava: air that generation leaves in the lowest open spaces of the world is filled with lava ([World: reference heights](WORLD.md)). It places lava in none of the other places above. Status: operator.

# Fluids: water and lava

How water and lava spread, their levels, lava damage and movement, and where lava is found. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Water

`specification/FLUIDS.md`. Times are in seconds and in ticks ([Breaking times](BREAKING-TIMES.md), Time). Not powers of two, because they follow the reference game one to one.

- Water spreads up to 7 blocks to the sides from the still water that feeds it, on flat ground. Status: operator.
- Water spreads one block every 5 ticks (0.25 seconds). Status: operator.
- Where water can spread to several sides, it spreads evenly to all of them. Status: operator.
- Water levels: still water is level 0; flowing water is level 1 to 7, one level more for each block it has travelled from the still water; water that falls straight down is level 8. Status: reference.
- Downwards, water falls as far as it can, with no limit, until a block stops it. Status: operator.
- The sea is water up to sea level, level 62 ([World: world height](WORLD.md)). Status: operator.

New still water (`specification/FLUIDS.md`, New still water):
- A flowing water block turns into still water when at least 2 of the 4 blocks beside it (north, south, east and west) are still water, and the block beneath it is one water cannot flow into: a solid block or still water. Example: still water at x = 1 and x = 3 and flowing water at x = 2 between them, on solid ground, makes still water at x = 2. Status: operator; the condition on the block beneath: open (see below).
- The condition on the block beneath follows one page of the reference wiki (its general fluid page); the wiki's page on water states the rule without it. Status: open.

What water does to other blocks (`specification/FLUIDS.md`, How water spreads):
- Only solid blocks stop water. Status: operator.
- A passable block that is not solid (a torch, a sapling, grass, high grass, a flower, a crop and the like) is swept away by flowing water and drops as an item; the drop is the same as when the player breaks it by hand. Status: operator.
- When a glass pane that holds water is broken, the water stays in its place as still water. Status: operator.

## View under water

`specification/FLUIDS.md` (The player and water). Times are in seconds and in ticks ([Breaking times](BREAKING-TIMES.md), Time). Distances are in blocks from the eyes; the view fades evenly from the eyes to where it is whole.

- The view changes when the eyes are under the water's surface; the feet do not count. Status: reference.
- Colour of the view under water: dark blue, sRGB #050533, in every biome for now. Status: reference for the colour; open for colours by biome.
- Right after the eyes go under, the view is whole at 6 blocks. Status: open, starting value.
- Clear view under water: whole at 48 blocks, or at the edge of the shown land if that is nearer ([World: distance fog](WORLD.md)). Status: open, starting value.
- The view clears with time while the eyes stay under: 60 % of the way from thick to clear after 5 seconds (100 ticks), wholly clear after 30 seconds (600 ticks), and evenly between. Each new dive starts thick again. Status: reference for the times; the even steps between them: open.
- No dimming with depth: how deep the eyes are does not change the view. Status: reference.

## Lava

`specification/FLUIDS.md` (Lava), `specification/FIRE.md`. Health is counted in points; the player has 20 ([Player: health and healing](PLAYER.md)). Not powers of two, because they follow the reference game one to one.

Spreading:
| Where | Distance to the sides on flat ground | Pace | Status |
|---|---|---|---|
| Surface world (the MVP) | up to 3 blocks from the still lava that feeds it | one block every 30 ticks (1.5 seconds) | operator |
| The reference game's hot underworld (not in the MVP) | up to 7 blocks | one block every 10 ticks (0.5 seconds) | operator |
| The reference game's void world of floating islands (not in the MVP) | up to 3 blocks | one block every 30 ticks (1.5 seconds) | operator |

- The reference wiki's lava page gives 4 blocks in its summary box, but its own text and its fluid page give 3. This file uses 3. Status: operator.
- Lava levels: still lava is level 0; its level grows by 2 for each block it travels to the side (2, 4 and 6) in the surface world. Status: reference.
- Flowing lava never creates still lava. Status: reference.
- Light level: 15 ([Light sources](LIGHT.md)). Status: reference.

Collecting and placing:
- Lava is collected only with a bucket, and placed only from a bucket. A still lava block cannot be broken in any other way. Status: reference.
- Explosions do not destroy flowing lava. Status: reference.

Lava and other things:
- An item dropped in lava is destroyed, whatever the item. In the reference game, items of its one fireproof metal survive lava; the MVP has no such item. Status: operator.
- Lava does not push items along; flowing water does. Status: operator.

Lava and water meeting (`specification/FLUIDS.md`, Lava and other blocks; [Obsidian: forming](OBSIDIAN.md)). Status: operator.

| Lava | Water | Result | Which block changes |
|---|---|---|---|
| Still lava | still or flowing water, touching it on its top or one of its sides | obsidian | the lava |
| Still lava | water that flows into it | obsidian | the lava |
| Flowing lava | still or flowing water beside it | cobblestone | the lava |
| Flowing lava, flowing down from above | still or flowing water beneath it | stone | the water |

Damage:
- Lava hurts the player 4 points every tick while the player touches lava, reduced to one hit every 0.5 seconds (10 ticks) by damage immunity: 8 points per second. Creatures in lava take the same damage. Status: operator. Lava also sets the player or creature burning ([Fire](FIRE.md)). Status: operator.
- Armour would reduce lava damage; the MVP has none (`proposals/ARMOUR.md`). Status: reference.
- Lava sets the player burning for 15 seconds (300 ticks); after leaving lava, the player or creature goes on burning for that time, taking 1 point every second. Water puts the burning out. Status: operator for the 15 seconds; reference for the damage.

Movement:
- In lava the player moves at about half the speed to the sides. Status: reference.
- Up and down, the player in lava moves at about 80 percent of the speeds in water ([Player: swimming](PLAYER.md)), not of falling through air. Status: operator.
- Sinking in lava without swimming up: the downward speed grows per tick as in water ([Player: swimming](PLAYER.md)). Status: operator.
- Top sinking speed in lava, whether by itself or after a fall: 0.8 blocks per second. Status: operator.
- Swimming up (holding space in lava): a steady rise of 0.64 blocks per second. Space in lava never jumps; it only swims up. At the surface the player stays afloat with the eyes out of the lava for as long as space is held. Status: operator.
- Sinking faster (holding control in lava): a steady descent of 0.64 blocks per second added to the player's sinking at that moment. Status: operator.
- The player cannot run in lava. Status: reference.
- Flowing lava pushes the player along its flow at 0.7 blocks per second, whatever its level. Lava that falls straight down pushes the player down at the same speed, on top of the player's own sinking or rising and beyond the top sinking speed. Status: operator for the push; the speed is open, a starting value.
- Each tick in lava halves the fall distance that counts for fall damage ([Player: falls, air and drowning](PLAYER.md)). Status: reference.

Open numbers, not yet decided:
- The amount by which armour reduces lava damage, once the game has armour.

## Lava: where it is found

Where the reference game puts lava when it makes the world (`specification/FLUIDS.md`, Open questions). The levels are this world's ([World: reference heights](WORLD.md)). Status: reference, for the reference game.

- In caves and canyons between levels 1 and 9, deep underground.
- As the fill of underground water bodies (aquifers) deep below the surface.
- In small lava lakes nearer the surface.
- As lava springs on the sides of caves, ravines, mineshafts or cliffs above ground.
- Placed in some buildings: some village weaponsmiths, the end-portal rooms of strongholds, and woodland mansions. None of these buildings is in the MVP.

The MVP world uses only the deep lava: air that generation leaves in the lowest open spaces of the world, at level 10 and below, is filled with lava ([World: reference heights](WORLD.md)). Where no other level is given, this is the level. The reference wiki's deep lava fills the bottom 10 layers, which matches. It places lava in none of the other places above. Status: operator.

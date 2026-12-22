# Creatures

Creature numbers: health, appearing and vanishing, sizes (the player's size included), and creature numbers not yet decided. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Creatures

Open numbers, not yet decided (`specification/MOBS.md`):
- How often new friendly creatures appear in the world.
- How near a friendly creature must be to follow a player who holds wheat, and how long a creature that has bred waits before it can breed again.
- How many bones it takes to tame a wolf, or the chance that one bone tames it.
- The damage of the wolf's bite. The bite is one value on every difficulty.
- The health of the gloomer, the murkling, the cackler, the archer and the fish (see Creatures: health).
- How often the hostile creatures (the gloomer, the murkling, the cackler and the archer) drop bones, and how many.
- How much raw beef, raw pork and raw chicken the cow, the pig and the chicken drop, how much wool a sheep gives, killed or with scissors, and how much raw mutton a killed sheep drops.
- How many fish items a killed fish creature drops.
- How many of the creatures that appear in the wild are young.
- How long a sheep's wool takes to grow back after it is taken with scissors.
- How often a chicken lays an egg.
- How long a young creature takes to grow up.
- How far the archer shoots, how much its arrow hurts at each difficulty, and how often it drops string and bones, and how many.
- How fast a creature's health comes back, and how long a creature's air lasts under water.
- How much each hostile creature hurts the player at each difficulty, and how many hostile creatures may be near the player at each difficulty.
- How long a hostile creature in daylight in the open takes to fade, and how much the moment each one fades varies, so that they fade one after another and not all at once.
- How fast the murkling climbs.
- The greatest view distance of each hostile creature.
- How long a hostile creature looks around where it last saw the player before it gives up.
- How near the player the cackler starts to laugh, how long the laugh lasts, and how far the player must get to calm it.
- How far the cackler's blast reaches, for blocks and for harm, how much it hurts at each difficulty, how far it pushes, and what share of the destroyed blocks is left as items.
## Creatures: health

Maximum health in points (`specification/MOBS.md`, `specification/TOOLS-AND-WEAPONS.md`):

| Creature | Health | Status |
|---|---|---|
| Cow | 10 | template |
| Pig | 10 | template |
| Sheep | 8 | template |
| Chicken | 4 | template |
| Wolf, wild | 8 | template |
| Wolf, tamed | 40 | template |
| Gloomer | open | open; our own creature, the operator sets it |
| Murkling | open | open; our own creature, the operator sets it |
| Cackler | open | open; our own creature, the operator sets it |
| Archer | open | open |
| Fish | open | open |

## Creatures: appearing and vanishing

`specification/MOBS.md` (Where and when creatures appear, Where creatures vanish), `specification/BLOCKS.md` (Light), `specification/DIFFICULTY.md`. Distances are in blocks. Not powers of two, because they follow the reference game one to one.

Hostile creatures appear:
- Only where the light level is 7 or less. The light level of the place is the higher of its light from the sky and its light from blocks, and its light from blocks must be 0. Status: reference.
- Only on top of a solid full block with a full top: not on glass, leaves or any other block that does not fill its whole square. Status: reference.
- Never within 24 blocks of any player. Status: reference.
- Only within 128 blocks of a player. Status: reference.
- Never on peaceful (`specification/DIFFICULTY.md`). Status: operator.

Hostile creatures vanish:
- Far away: a hostile creature more than 128 blocks from every player vanishes at once. Status: reference.
- Left alone: a hostile creature with no player within 32 blocks for more than 30 seconds may vanish, with a chance of 1 in 800 at every tick (about 2.5 percent each second). Status: reference.
- Daylight: hostile creatures in daylight in the open fade one after another, with some randomness (`specification/MOBS.md`). The timing is open (Creatures). Status: operator.

## Creatures: sight

The angle a hostile creature sees (`specification/MOBS.md`, Sight) is fixed. It follows the player's starting field of view ([Field of view](PLAYER.md)):

- From bottom to top: 70 degrees. Status: operator.
- From side to side: 102 degrees. Not a power of two, because it matches the player's view on a wide screen. Status: template.

The greatest view distance is open (Creatures).

## Creatures: sizes

Width and height of each creature and of the player, in blocks; one block is one metre ([Blocks: shapes](BLOCKS.md)). The width is the same in both directions across the ground, except for the murkling, which is 1.8 long from head to tail. Not powers of two, because they follow the reference game one to one.

| Creature | Width | Height | Young: width | Young: height | Status |
|---|---|---|---|---|---|
| Cow | 0.9 | 1.4 | 0.45 | 0.7 | reference |
| Pig | 0.9 | 0.9 | 0.45 | 0.45 | reference |
| Sheep | 0.9 | 1.3 | 0.45 | 0.65 | reference |
| Chicken | 0.4 | 0.7 | 0.3 | 0.4 | reference |
| Wolf | 0.6 | 0.85 | none | none | reference; the MVP has no young wolves |
| Archer | 0.6 | 1.8 | none | none | operator; as tall as the player |
| Gloomer | open | 1.8 | none | none | height operator, as tall as the player; width open |
| Murkling | 0.8 | 0.8 | none | none | operator; it is also 1.8 long |
| Cackler | open | 1.8 | none | none | height operator, as tall as the player; width open |
| Fish | open | open | open | open | open |

The player:

| Pose | Width | Height | Status |
|---|---|---|---|
| Standing | 0.6 | 1.8 | reference |
| Ducking | 0.6 | 1.5 | reference |
| Swimming | 0.6 | 0.6 | reference |

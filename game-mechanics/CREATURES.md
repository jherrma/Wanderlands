# Creatures

Creature numbers: health, appearing and vanishing, sizes (the player's size included), and creature numbers not yet decided. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Creatures

Open numbers, not yet decided (`specification/MOBS.md`):
- How often new friendly creatures appear in the world.
- How near a friendly creature must be to follow a player who holds wheat, and how long a creature that has bred waits before it can breed again.
- How many bones it takes to tame a wolf, or the chance that one bone tames it.
- The damage of the wolf's bite. The bite is one value on every difficulty.
- How much raw beef, raw pork and raw chicken the cow, the pig and the chicken drop, how much wool a sheep gives, killed or with scissors, and how much raw mutton a killed sheep drops.
- How many fish items a killed fish creature drops.
- How many of the creatures that appear in the wild are young.
- How long a sheep's wool takes to grow back after it is taken with scissors.
- How often a chicken lays an egg.
- How long a young creature takes to grow up.
- How fast a creature's health comes back, and how long a creature's air lasts under water.
- How fast a creature wanders when it is not hostile.
- The health of the fish (see Creatures: health).
- How far the cackler's blast pushes, and what share of the destroyed blocks is left as items.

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
| Gloomer | 20 | open, starting value |
| Murkling | 12 | open, starting value |
| Cackler | 16 | open, starting value |
| Archer | 16 | open, starting value |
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
- Daylight: hostile creatures in daylight in the open fade one after another, with some randomness (`specification/MOBS.md`). The timing is in Hostile creatures: daylight fade. Status: operator.

## Creatures: sight

The angle a hostile creature sees (`specification/MOBS.md`, Sight) is fixed. It follows the player's starting field of view ([Field of view](PLAYER.md)):

- From bottom to top: 70 degrees. Status: operator.
- From side to side: 102 degrees. Not a power of two, because it matches the player's view on a wide screen. Status: template.

The greatest view distance is in Hostile creatures: speeds and sight.

## Hostile creatures: damage

Health points taken from the player (`specification/MOBS.md`, `specification/DIFFICULTY.md`). Status of all values: open, starting value.

| Attack | Easy | Medium | Hard | Time between attacks |
|---|---|---|---|---|
| Gloomer blow | 3 | 4 | 6 | 1.5 s |
| Murkling bite | 2 | 3 | 4 | 1 s |
| Archer arrow | 2 | 3 | 4 | 2 s |
| Cackler blast, at its centre | 8 | 14 | 18 | once |

## Hostile creatures: speeds and sight

Speeds in blocks per second; the player walks at 4.317 and runs at 7.0 ([Player: movement](PLAYER.md)). Distances in blocks. Status of all values: open, starting value.

| Creature | Wandering | Hunting | Greatest view distance |
|---|---|---|---|
| Gloomer | 1.5 | 5.5 | 16 |
| Archer | 1.0 | 5.0 | 16 |
| Murkling | 1.5 | 6.0 | 16 |
| Cackler | 1.5 | 5.5 | 16 |

- No creature's view distance is more than 16 blocks. Status: operator.
- Every hostile creature hunts faster than the player walks and slower than the player runs, so the player gets away by running. Status: operator.
- The murkling climbs at 2.5 blocks per second.
- The archer shoots when it sees the player within 16 blocks.
- A hostile creature looks around where it last saw the player for 8 seconds before it gives up.

## The cackler's blast

Status of all values: open, starting value.

- It starts to laugh when it sees the player within 3 blocks.
- The laugh lasts 1.5 seconds.
- A player more than 7 blocks away before the laugh ends calms it.
- The blast destroys blocks within 3 blocks of its centre.
- It hurts and pushes within 6 blocks. The damage falls evenly with distance, from the full value at the centre to none at 6 blocks.

## Hostile creatures: spawn limits

The most hostile creatures of all four kinds together within 128 blocks of a player. Status: open, starting value.

| Easy | Medium | Hard |
|---|---|---|
| 8 | 16 | 32 |

Each of the four kinds is equally likely to appear. Status: open, starting value.

## Hostile creatures: drops

What a killed hostile creature leaves (`specification/MOBS.md`, What creatures drop). Each line is rolled on its own; where a count is a range, each count is equally likely. Status of all values: open, starting value.

| Creature | Drop | Chance | Count |
|---|---|---|---|
| Gloomer | bones | 50% | 1 to 2 |
| Murkling | bones | 25% | 1 |
| Archer | bones | 25% | 1 |
| Archer | string | 50% | 1 to 2 |
| Cackler | bones | 50% | 1 to 2 |

## Hostile creatures: daylight fade

Status of all values: open, starting value.

- A hostile creature in daylight in the open starts to fade after a wait chosen at random from 0 to 16 seconds, each moment equally likely.
- The fade itself takes 2 seconds.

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
| Gloomer | 0.6 | 1.8 | none | none | operator; the player's size |
| Murkling | 0.8 | 0.8 | none | none | operator; it is also 1.8 long |
| Cackler | 0.6 | 1.8 | none | none | operator; the player's size |
| Fish | open | open | open | open | open |

The player:

| Pose | Width | Height | Status |
|---|---|---|---|
| Standing | 0.6 | 1.8 | reference |
| Ducking | 0.6 | 1.5 | reference |
| Swimming | 0.6 | 0.6 | reference |

# Creatures

Creature numbers: health, appearing and vanishing, sizes (the player's size included), and creature numbers not yet decided. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Creatures

No creature number is open. Many are starting values, to be set by playtesting.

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
| Fish | 4 | open, starting value |

## Creatures: appearing and vanishing

`specification/MOBS.md` (Where and when creatures appear, Where creatures vanish), `specification/BLOCKS.md` (Light), `specification/DIFFICULTY.md`. Distances are in blocks. Not powers of two, because they follow the reference game one to one.

Hostile creatures appear:
- Only where the light level is 7 or less. The light level of the place is the higher of its light from the sky and its light from blocks, and its light from blocks must be 0. Status: reference.
- Only on top of a solid full block with a full top: not on glass, leaves or any other block that does not fill its whole square. Status: reference.
- Never within 24 blocks of any player. Status: reference.
- Only within 128 blocks of a player. Status: reference.
- Never on peaceful (`specification/DIFFICULTY.md`). Status: operator.
- While the limit allows (Hostile creatures: spawn limits), in each second there is a chance, for each player, of 1 in 12 on easy, 1 in 10 on medium and 1 in 8 on hard that one hostile creature appears near them, in a place that meets these rules. With no such place, none appears. Status: open, starting value.

Hostile creatures vanish:
- Far away: a hostile creature more than 128 blocks from every player vanishes at once. Status: reference.
- Left alone: a hostile creature with no player within 32 blocks for more than 30 seconds may vanish, with a chance of 1 in 800 at every tick (about 2.5 percent each second). Status: reference.
- Daylight: hostile creatures in daylight in the open fade one after another, with some randomness (`specification/MOBS.md`). The timing is in Hostile creatures: daylight fade. Status: operator.
- A player returns after death: hostile creatures within 24 blocks of the place where the player returns vanish. Status: operator.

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

## Creatures: strikes

These hold for every hit a creature makes up close, a wolf's bite included (`specification/MOBS.md`, Attacking). Status of all values: operator.

- A creature strikes when its hit box is within half a block of the player.
- The hit lands 0.4 seconds after the strike begins. It does not land if the player is then farther than half a block away or behind a block.
- The time between attacks counts from the start of one strike to the start of the next.
- A creature may move while it strikes.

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
- The murkling leaps from up to 3 blocks away, about 1 block high, at most once every 3 seconds. Status: operator.
- The archer shoots when it sees the player within 16 blocks.
- A hostile creature looks around where it last saw the player for 8 seconds before it gives up.

## The archer's shot

`specification/MOBS.md` (Attacking). Status of all values: operator.

- The archer draws its bow for 1 second, then the arrow leaves.
- The time between attacks counts from the start of one draw to the start of the next.
- It stands still while it draws.
- If the player gets behind a block, or farther than 16 blocks away, while it draws, it lowers the bow and starts over once it has a clear line of flight again.
- It comes no nearer than it needs: it stops where it has a clear line of flight within 16 blocks, and follows only when it has none.
- It aims at where the player is as the arrow leaves, not ahead of a player who moves.

## Creatures: wandering

These hold for every creature that wanders. Each value chosen at random has each moment, length and direction equally likely. Status of all values: open, starting value.

- A creature stands for 2 to 8 seconds between two walks.
- One walk goes 2 to 8 blocks, in any direction.
- A friendly creature keeps within 16 blocks, and a wolf within 32 blocks, of where it appeared or was born.
- A hostile creature has no area of its own.
- Creatures wander wherever the world around them is loaded, whether or not a player is near.

## Arrows

- An arrow leaves the bow at 32 blocks per second. Status: operator.
- It falls as it flies, at 10 blocks per second per second. The archer aims high enough to make up for the fall. Status: operator.

## The cackler's blast

- It starts to laugh when it sees the player within 3 blocks. Status: open, starting value.
- The laugh lasts 1.5 seconds. Status: open, starting value.
- A player more than 7 blocks away before the laugh ends calms it. Status: open, starting value.
- The blast destroys blocks within 3 blocks of its centre, in every direction. Status: operator.
- The blocks within 1 block of the centre, corners included, leave no items; the others it destroys do. Status: operator.
- It hurts and pushes within 6 blocks. The damage falls evenly with distance, from the full value at the centre to none at 6 blocks. Status: operator for the 6 blocks.
- It pushes up to 3 blocks at the centre, falling evenly with distance to none at 6 blocks. Status: operator.
- Creatures take the same damage from it as the player does on the current difficulty. Status: operator.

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

## Friendly creatures and wolves

Status of all values in this section: open, starting value. Distances are in blocks, speeds in blocks per second.

### Appearing

- When a part of the land is first made, 1 chunk in 8 gets a group of one kind that suits its biome.
- A group of cows, pigs, sheep, chickens, horses or wolves has 2 to 4 creatures; a group of fish has 2 to 8. Each count is equally likely.
- Every 4 minutes a new group may appear near a player, if fewer than 16 friendly creatures are within 128 blocks of that player. It appears no nearer than 24 blocks to any player.
- 1 in 16 friendly creatures that appear in the wild is young.

### Moving

| Creature | Wandering | Fleeing | Following wheat | Swimming |
|---|---|---|---|---|
| Cow | 1.0 | 3.0 | 2.5 | 2.0 |
| Pig | 1.0 | 3.5 | 2.5 | 2.0 |
| Sheep | 1.0 | 3.0 | 2.5 | 2.0 |
| Horse | 1.2 | 8.0 | 2.5 | 2.0 |
| Chicken | 1.0 | 3.0 | 2.5 | 2.0 |
| Wolf | 1.5 | none | none | 2.0 |
| Fish | 2.0 | 4.0 | none | as wandering and fleeing |

- A creature flees for 4 seconds after it is hurt.
- A friendly creature does not walk off a drop of more than 3 blocks.
- A creature takes fall damage by the player's rule ([Player: falls, air and drowning](PLAYER.md)).

### Health and air

These hold for every creature, hostile ones included.

- A hurt creature gets back 1 health point every 8 seconds.
- A creature of the land has air for 15 seconds under water, then drowns as the player does.
- A fish out of the water dies after 8 seconds.

### Hurt and death

These hold for every creature, hostile ones included.

- A hurt creature shows it for 0.5 seconds (10 ticks).
- A dying creature falls over in 1 second (20 ticks), then fades away in 1 second (20 ticks).
- Its drops appear when it has faded away.

### Wheat, breeding and young

- A friendly creature follows a player who holds wheat within 8 blocks, and stops beyond that.
- A fed creature stays ready to breed for 32 seconds. Two ready creatures of a kind within 8 blocks of each other come together.
- A creature that has bred cannot breed again for 5 minutes.
- A young creature grows up in 20 minutes.

### Wolves

- Each bone given tames a wolf with a chance of 1 in 4.
- A wolf's bite takes 4 health points, at most once a second, on every difficulty; a tamed wolf's bite is the same.
- A wolf hunts at 5.5 blocks per second, and a tamed wolf follows its player at 7.0, as fast as the player runs.
- A wild wolf that was hurt calms down when the player is more than 16 blocks away, or 32 seconds after it was last hurt.
- A tamed wolf gives up on a creature that is more than 16 blocks from its player, or that it has not reached for 32 seconds. Status: operator.

### Drops and produce

| Creature | Drop | Count |
|---|---|---|
| Cow | raw beef | 1 to 2 |
| Pig | raw pork | 1 to 2 |
| Chicken | raw chicken | 1 |
| Sheep, killed | raw mutton | 1 to 2 |
| Sheep, killed with its wool on | wool | 1 |
| Sheep, with scissors | wool | 1 to 2 |
| Fish | fish | 1 |
| Wolf | bones | 1 to 2 |

- Where a count is a range, each count is equally likely.
- A creature that dies while burning drops its meat cooked instead of raw (`specification/FIRE.md`).
- A sheep's wool grows back in 4 minutes.
- A chicken lays an egg every 4 to 8 minutes.

Counts and times that are not powers of two are starting values chosen for play.

## Creatures: sizes

Width and height of each creature and of the player as they move and stand, in blocks: the room each takes and what blocks its way. one block is one metre ([Blocks: shapes](BLOCKS.md)). The width is the same in both directions across the ground, except for the murkling, which is 1.8 long from head to tail. Not powers of two, because they follow the reference game one to one.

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
| Horse | 0.64 | 1.9 | 0.31 | 1.0 | operator |
| Fish | 0.5 | 0.3 | 0.25 | 0.15 | open, starting value |

The player:

| Pose | Width | Height | Status |
|---|---|---|---|
| Standing | 0.6 | 1.8 | reference |
| Ducking | 0.6 | 1.5 | reference |
| Swimming | 0.6 | 0.6 | reference |

## Creatures: hit boxes

The space in which the crosshair points at a creature and a blow or an arrow hits it, in blocks. It takes in the body as it is seen and turns with the creature. It does not change where a creature can go. Status: operator.

| Creature | Width | Length | Height | Young: width | Young: length | Young: height |
|---|---|---|---|---|---|---|
| Cow | 0.9 | 1.65 | 1.4 | 0.51 | 0.83 | 0.7 |
| Pig | 0.77 | 1.48 | 0.9 | 0.39 | 0.71 | 0.45 |
| Sheep | 0.87 | 1.61 | 1.3 | 0.52 | 0.72 | 0.65 |
| Chicken | 0.4 | 0.7 | 0.7 | 0.33 | 0.47 | 0.4 |
| Horse | 0.64 | 2.21 | 1.9 | 0.31 | 1.0 | 1.0 |
| Fish | 0.3 | 0.5 | 0.3 | 0.15 | 0.28 | 0.15 |
| Wolf | 0.55 | 1.79 | 0.85 | none | none | none |
| Gloomer | 0.93 | 1.21 | 1.8 | none | none | none |
| Murkling | 0.8 | 1.8 | 0.8 | none | none | none |
| Archer | 0.81 | 0.93 | 1.8 | none | none | none |
| Cackler | 0.78 | 0.72 | 1.8 | none | none | none |

## Horses and boats

| Thing | Value | Status |
|---|---|---|
| Wheat to tame a horse | 5 | proposed |
| Leather a cow drops | 0 to 2 | reference |
| Speed of a ridden horse | 9 blocks a second | proposed |
| Speed of a boat on water | 8 blocks a second | proposed |
| Health of a horse | 20 | proposed |

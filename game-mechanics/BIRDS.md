# Birds

The numbers of the birds (`specification/BIRDS.md`). Origin: original. Part of `game-mechanics/`: the index is [README.md](README.md). Status of all values: open, starting value, unless a line says otherwise. Times of day are those of [LIGHT.md](LIGHT.md). Distances are in blocks.

## Kinds

Size is the largest length or height of a sitting bird. Operator: every bird is 0.25 to 0.5.

| Bird | Size | Health |
|---|---|---|
| Sparrow | 0.25 | 2 |
| Blue tit | 0.25 | 2 |
| Robin | 0.3 | 2 |
| Blackbird | 0.4 | 2 |
| Owl | 0.5 | 4 |

## Appearing and leaving

- At each dawn, in the trees 16 to 64 blocks from a player, day birds appear one after another until 8 are within 64 blocks of that player. Each of the four kinds is equally likely.
- By day, whenever fewer than 8 day birds are within 64 blocks of a player, more appear in the same way, one after another. None appear at dusk or in the night.
- A new world starts with its day birds: they appear as at dawn.
- At each dusk, with a chance of 1 in 4 for each player, one owl appears in a tree 16 to 64 blocks away, if none is within 64 blocks.
- A bird appears on top of leaves with the air above free.
- Day birds leave at dusk and owls at dawn: each flies off at a random moment within that time and vanishes once it is 32 blocks from every player.
- Birds do not count towards the limits of other creatures.

## Moving

- A bird sits for 5 to 20 seconds, then flies to another leaf seat within 16 blocks.
- It flies at 6 blocks per second.
- It flies off when a player comes within 4 blocks, or when it is hurt.

## Calls

- In each second a sitting day bird calls with a chance of 1 in 8, a sitting owl with a chance of 1 in 16.
- A day bird's call is 0.3 to 1.2 seconds long at -12 dB, an owl's 0.8 to 2 seconds at -10 dB. Each kind has 3 variants. Loudness, reach and variation are otherwise as in [SOUND.md](SOUND.md).

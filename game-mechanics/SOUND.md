# Sound

How loud, how long, how far and how varied each group of sounds is, and which block sounds like which material. Origin: original (`specification/SOUND.md`). Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Music

`specification/SOUND.md` (Music).

| Value | Amount | Status |
|---|---|---|
| Tracks for play in the world | 9 | operator |
| Length of a track, the main menu theme included | 2 to 3 minutes | operator |
| Silence between two tracks in the world | 1 to 5 minutes, picked by chance | operator |
| Fade-in of a track | 3 seconds | open, starting value |
| Fade-out at the end of a track, and on leaving the menu or a world | 3 seconds | open, starting value |
| Fade-out when music is switched off | 1 second | open, starting value |
| Music loudness setting | 0% to 100% in steps of 5%; 50% for a new player | open, starting value |
| Largest music file of the player | 256 MiB | open, starting value |
| Most music files read from the music folder | 4,096 | open, starting value |

## Loudness and length

Loudness is relative: 0 dB is the loudest sound of play, and every other group is that many decibels quieter. Length is the length of one variant, from its start until it can no longer be heard. Variants is the number of different recordings of the sound; each time it plays, one of them is picked.

| Group | Sound | Loudness | Length | Variants |
|---|---|---|---|---|
| Interface | Button pressed | -12 dB | 0.03 to 0.08 s | 2 |
| Interface | Inventory, workbench or furnace opened | -14 dB | 0.1 to 0.25 s | 2 |
| Interface | Inventory, workbench or furnace closed | -14 dB | 0.1 to 0.25 s | 2 |
| Steps | One step, by material | -18 dB | 0.08 to 0.2 s | 4 per material |
| Steps | Landing, by material | -12 dB | 0.1 to 0.25 s | 2 per material |
| Blocks | Dig tap, by material | -16 dB | 0.05 to 0.15 s | 4 per material |
| Blocks | Block breaks, by material | -6 dB | 0.3 to 0.6 s | 3 per material |
| Blocks | Glass shatters | -4 dB | 0.6 to 1.0 s | 3 |
| Blocks | Block placed, by material | -8 dB | 0.1 to 0.3 s | 3 per material |
| Blocks | Fence gate opens or closes | -10 dB | 0.2 to 0.4 s | 2 each |
| Blocks | Wooden door opens or closes | -10 dB | 0.2 to 0.4 s | 2 each |
| Blocks | Chest opens or closes | -10 dB | 0.4 to 0.8 s | 2 each |
| Items | Pickup | -12 dB | 0.05 to 0.12 s | 3 |
| Items | Tool or sword breaks | -4 dB | 0.3 to 0.6 s | 1 |
| Items | Eating bite | -10 dB | 0.1 to 0.2 s | 3 |
| Items | Bucket filled | -8 dB | 0.3 to 0.6 s | 2 |
| Items | Bucket emptied | -8 dB | 0.3 to 0.6 s | 2 |
| Hits | Hit lands | 0 dB | 0.1 to 0.25 s | 4 |
| Hits | Player hurt | -2 dB | 0.15 to 0.3 s | 3 |
| Hits | Arrow shot | -6 dB | 0.15 to 0.3 s | 2 |
| Hits | Arrow hits | -8 dB | 0.1 to 0.2 s | 3 |
| Water | Falling into water | -6 dB | 0.4 to 0.8 s | 3 |
| Water | Swimming stroke | -14 dB | 0.3 to 0.6 s | 4 |
| Water | Eyes go under | -12 dB | 0.3 to 0.5 s | 1 |
| Water | Eyes come out | -12 dB | 0.3 to 0.5 s | 1 |
| Fire and lava | Fire crackle | -14 dB | 0.5 to 1.5 s | 3 |
| Fire and lava | Lava pop | -12 dB | 0.15 to 0.4 s | 3 |
| Fire and lava | Lava and water hiss | -6 dB | 0.8 to 1.5 s | 2 |
| Fishing | Cast | -12 dB | 0.2 to 0.4 s | 1 |
| Fishing | Hook lands in water | -12 dB | 0.2 to 0.4 s | 2 |
| Fishing | Fish bites | -8 dB | 0.2 to 0.4 s | 1 |
| Creatures | Sound now and then | -8 dB | 0.3 to 1.2 s | 3 per kind |
| Creatures | Hurt | -4 dB | 0.2 to 0.5 s | 2 per kind |
| Creatures | Death | -4 dB | 0.4 to 1.0 s | 1 per kind |
| Creatures | Strike, before the hit; not the archer | -6 dB | 0.2 to 0.4 s | 2 per kind |
| Creatures | Murkling chitter while hunting | -8 dB | 0.2 to 0.5 s | 3 |
| Creatures | Cackler laugh before the blast; as long as the laugh in [Creatures](CREATURES.md) | -4 dB | open | 2 |
| Creatures | Cackler blast | 0 dB | 0.8 to 1.5 s | 2 |

- All loudness values, lengths and variant counts above: Status: open, starting value.

## Variation

- Each time a sound plays, its pitch is changed by a random amount of up to 5% up or down. Status: open, starting value.
- Each time a sound plays, its loudness is changed by a random amount of up to 2 dB up or down. Status: open, starting value.
- The same variant does not play twice in a row when the sound has more than one. Status: open, starting value.

## Reach and timing

- A sound in the world is heard at full loudness up to 2 blocks from where it happens, fades evenly with distance beyond that, and is silent from 16 blocks on. Status: open, starting value.
- The calls of birds and owls carry farther: they fade evenly from 2 blocks on and are silent from 48 blocks on. Status: open, starting value.
- A step sound plays once per 1.6 blocks walked on the ground; sprinting uses the same distance, so steps come faster. Status: open, starting value.
- Landing plays its sound after a fall of at least 1 block. Status: open, starting value.
- Falling into water plays its sound after a fall of at least 1 block into the water; entering water while swimming or walking makes no splash. Status: open, starting value.
- While a block is being broken, a dig tap plays every 4 ticks. Status: open, starting value.
- A swimming stroke plays once per 2 blocks swum. Status: open, starting value.
- While the player eats, a bite plays every 4 ticks. Status: open, starting value.
- A burning fire crackles at random, on average once every 1.5 seconds. Status: open, starting value.
- Lava pops at random, each still lava block with air above it on average once every 20 seconds. Status: open, starting value.
- A creature makes its sound now and then at random, on average once every 8 seconds. Status: open, starting value.
- A creature plays its strike sound once per strike, when the strike begins. Status: open, starting value.
- A hunting murkling chitters at random, on average once every 1.5 seconds, for as long as it hunts. Status: open, starting value.

## Loudness setting

- The loudness setting runs from 0% (silent) to 100% (full), in steps of 5%. Status: open, starting value.
- The starting value is 80%. Status: open, starting value.

## Block materials

Every block kind of [BLOCKS.md](BLOCKS.md) has one material, which gives its step, landing, dig, break and place sounds.

| Material | Block kinds |
|---|---|
| Earth | dirt, tilled_dirt |
| Grass | grass_block |
| Sand | sand |
| Gravel | gravel |
| Snow | snow, snow_block |
| Stone | stone, cobblestone, bedrock, coal_ore, copper_ore, iron_ore, gold_ore, diamond_ore, obsidian, stone_stairs, furnace |
| Log | log |
| Planks | planks, wooden_stairs, workbench, chest, fence, fence_gate, wooden_door, torch |
| Plant | leaves, sapling, grass, high_grass, every flower kind ([FLOWERS.md](FLOWERS.md)), potato_crop, carrot_crop, wheat_crop |
| Glass | glass, glass_pane |
| Cloth | bed |
| None | air, fire, water, lava, cloud |

- A block of the material None makes no step, landing, dig, break or place sound. Water and lava have their own sounds above.
- The material of every block kind: Status: open, starting value.

## Open questions

- None.

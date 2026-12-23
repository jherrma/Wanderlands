# Light

Light levels, the blocks that give light, how bright block faces are drawn, where the sunlight comes from, how the sun and the moon look, and sky light through the day. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Light

`specification/BLOCKS.md` (Light), `specification/FIRE.md`, `specification/FLUIDS.md`, `specification/WORLD.md` (day and night). Not powers of two, because they follow the reference game one to one.

- Light levels run from 0, dark, to 15, the brightest. Status: reference.
- Every place has a light level from the sky (sky light) and one from blocks (block light). The light level shown is the higher of the two. Status: reference.
- A place with light level 0, such as a closed cave without a torch, is drawn very dark, but its blocks can just be made out; it is never completely black. It looks the same at noon and at midnight. Status: operator; how dark: open, judged on screen.

## Light sources

The blocks that give light, and their light level. With the torch in hand (below), they are all the light sources of the MVP.

| Block | Light level | Reach | Status |
|---|---|---|---|
| Torch | 14 | 13 blocks | reference |
| Furnace, while it burns | 13 | 12 blocks | reference |
| Lava, still and flowing | 15 | 14 blocks | reference |
| Fire | 15 | 14 blocks | reference |
| Copper wire, while powered | 1 to 8: half its signal strength, rounded up ([Signals](SIGNALS.md)) | 0 to 7 blocks | operator |

- Block light drops by 1 for each block of distance from its source, in every direction. The distance is counted along the three axes and added up (taxicab distance), not in a straight line. Status: reference.
- Reach is the farthest taxicab distance at which a source still gives block light above 0 through air: its light level minus 1. A torch gives light 14 in its own place, 13 one block away, and 1 at 13 blocks away; from 14 blocks away it gives none. Reach follows from the light level and the rule above, so it has the same status. Every other block gives light level 0 ([Blocks: properties](BLOCKS.md)).
- A torch in the player's hand has the light level and reach of a placed torch, given from the block the player's feet are in, or from the block above it where no light passes through that block, as on stairs. Its light is block light (`specification/PLAYER.md`, Light in hand). Status: operator; the block it is given from: open, starting value.

- Light passing through a wooden door, open or closed, drops by 4 more levels than it does through air. This holds for block light and for sky light. Status: open, starting value.
- Light passing through a block of water or of leaves drops by 1 more level than it does through air. This holds for block light and for sky light. Light that comes straight down from the open sky therefore loses 1 level of sky light at each block of water or of leaves. Daylight that came in from the side loses 2 levels there, 1 for the block of distance and 1 for the water or leaves, as light from blocks does. Status: operator.
- Light passes through a fence, a fence gate, open or closed, and thin snow with no extra loss, as through air. This holds for block light and for sky light. Status: operator.
- Thin snow is snow of 1 to 7 layers. Snow of 8 layers, as high as a full block, lets no light pass, like the snow block. Status: open, starting value.
- Light passes through a bed, through each of its two squares, with a loss. This holds for block light and for sky light. Status: operator. The loss is 1 level more than through air, as for water and leaves, so light that comes straight down from the open sky loses 1 level of sky light at a bed. Daylight that came in from the side loses 2 levels there, 1 for the block of distance and 1 for the bed, as light from blocks does. Status: open, starting value.
- No light passes through stairs, wooden or stone, neither block light nor sky light. Status: operator.
- Block light shows on a face in even steps: a face lit by block light of level n is n over 15 of the brightness of the brightest block light, and the brightest block light (level 15) is a little darker than full daylight, 9 tenths of it. Full daylight is a face turned straight towards the sun at noon, lit by the sun and the daytime sky light together. Status: open, starting value.
- Sky light shows on a face in proportion: a face with sky light above 0 in front of it is lit by the sun or the moon and the light of the sky around in the share that this level has of the level of the open sky at that time, so a face at 11 by day shows 11/15 of the open daylight. At dusk and at dawn both levels are taken here before they are rounded to whole numbers. Where block light also lights the face, the brighter of the two shows. A face is never drawn darker than one at light level 0. Status: open, starting value.
- Block light has a slightly warmer colour than daylight. Status: open; the tint is judged on screen.

## Face shading

`specification/WORLD.md` (Shading of blocks). How bright each face of a block is drawn in play. A brightness of 1 shows the face as its texture and light show it; lower values darken it. Not powers of two: they are fractions of the full brightness.

| Face | Brightness | Status |
|---|---|---|
| Top | 1.0 | operator |
| North and south (towards negative and positive z) | 0.8 | operator |
| East and west (towards positive and negative x) | 0.6 | operator |
| Bottom | 0.5 | operator |

Corner shading darkens each corner of a face by the blocks around that corner in front of the face: the two blocks beside the corner and the one diagonally across it. Water, lava and fire do not count. The corner's brightness multiplies the face's brightness.

| Blocks around the corner | Corner brightness | Status |
|---|---|---|
| None | 1.0 | open |
| One | 0.8 | open |
| Two, not both beside the corner | 0.65 | open |
| Three, or both blocks beside the corner | 0.5 | open |

- A face is cut into two triangles along the diagonal whose two corners are brighter together, so one dark corner darkens only its own corner of the face. Status: open.
- Corner shading is on for a new player (`specification/MENUS.md`, Settings). Status: operator.
- Grass tops in play are turned or mirrored in one of 8 ways: the four quarter turns, each as it is or mirrored. Each grass top takes one of them, chosen from its place. Status: operator; the number of ways: open.
- Grass tops in play are shaded up to a tenth darker, chosen from their place; green darkens half as much as red and blue, so a darker top is a deeper green. Status: open.

## Sunlight and shadows

`specification/WORLD.md` (Day and night), `specification/MENUS.md` (Settings). Where the light of the world comes from in play, and how strong it is.

- The sun stands on the eastern horizon at the first tick of the day (06:00), highest at noon (6,000) and on the western horizon at sunset (12,000); it goes round evenly through the day. Status: open.
- The sun's path leans a little to the south: at noon it stands south of straight up, about a fifth of the way from straight up to the horizon. Status: open.
- By night the light comes from the moon, which stands across the sky from the sun. Status: open.
- The sunlight is full while the sun stands higher than about a fifth of the way from the horizon to straight up, and fades from there to moonlight at the horizon. Moonlight is a tenth of the full sunlight. Status: open.
- Besides the sun and the moon, the light of the sky around lights every face in the open alike, whichever way it is turned, so faces the sun does not reach are darker than sunlit ones but never black. By night it is a fifth of its strength at noon. Under a roof it gets weaker with the sky light. Status: open.
- So that level ground in the open stays as bright as at noon until tick 12,000, the light of the sky around grows by as much as level ground in the open loses of the sunlight since noon, both because the sun stands lower and because the sunlight fades. The morning mirrors it, from the first tick of the day to noon. A face the low sun shines on is never drawn brighter than full daylight ([Light sources](#light-sources)). From tick 12,000 to tick 14,000 the brightness in the open falls from day to night, and it is the light of the sky around that falls. At dawn, from tick 22,000 to tick 24,000, it goes the same way in reverse. Status: open, starting value.
- Shadows are off for a new player. Status: operator.

## Shadow quality

`specification/MENUS.md` (Settings). What each step of the shadows setting draws. The view is split into bands by distance; each band has a shadow map of its own, and each band draws the land near the player once more, so more bands cost the most. The map size is in texels per side, a power of two. Reach is how far from the player shadows are drawn, in blocks; the first, sharpest band ends 12 blocks from the player. Edges are filtered by the graphics chip alone (hard) or blurred a little (soft), which costs more. Status: open (draft, issue #647).

| Step | Bands | Map size | Edges | Reach |
|---|---|---|---|---|
| Off | none | none | none | none |
| Low | 1 | 1024 | soft (operator) | 48 |
| Medium | 2 | 2048 | soft | 64 |
| High | 4 | 2048 | soft | 96 |

- **High** is the shadows the game drew while shadows were on or off; a settings file from then with shadows on reads as **High**. Status: open.

## Sun and moon

`specification/WORLD.md` (Day and night). How the sun and the moon look in the sky of play. Origin: reference; every value here is our own starting value.

- The sun is a square that stands where the sunlight comes from ([Sunlight and shadows](#sunlight-and-shadows)); the moon is a square that stands across the sky from the sun, where the moonlight comes from. Status: open.
- The sun spans about 6 degrees of the sky; the moon a little less, about 5 degrees. Status: open, starting value.
- The sun is a bright pale yellow white; the moon a pale grey. Status: open.
- Each square keeps its edges to the directions of the sky, so it does not turn as the player turns. Status: open.
- Each shows while any part of it stands above the horizon, and is hidden once it has wholly set. Status: open.

## Sky light and time of day

The tick is defined in [Breaking times](BREAKING-TIMES.md), Time. Where a number here is not a power of two, it follows the reference game or the operator chose it.

- A full day lasts 24,000 ticks (1,200 seconds). Status: reference.
- Times of day, in ticks: noon at 6,000 (12:00), sunset at 12,000 (18:00), midnight at 18,000 (00:00), sunrise at 23,000 (05:00). Status: reference.
- A block open to the sky has sky light 15 from the first tick of the day up to and including tick 12,000. Status: operator.
- From tick 12,000 to tick 14,000 (100 seconds) its sky light falls evenly from 15 to 4. It is 4 from tick 14,000 up to tick 22,000, midnight included. Status: operator.
- From tick 22,000 to tick 24,000 it rises evenly from 4 to 15, so it is 15 again at tick 24,000, the first tick of the next day. Status: operator.
- Light levels are whole numbers, so at dusk and at dawn the sky light changes one level at a time, in even steps. For a block open to the sky it is never above 15 or below 4. Status: operator.
- In those falls and rises, a value between two levels counts as the higher one. Status: open, starting value.
- The picture follows the light levels: in the open it is as bright as by day until tick 12,000, gets dark from tick 12,000 to tick 14,000, is night-dark up to tick 22,000 and gets bright again from tick 22,000 to tick 24,000. The colour of the sky, the fog and the clouds changes over the same times ([Sky and clouds](WORLD.md#sky-and-clouds)). Status: operator.
- The picture changes smoothly over those times, not in 11 visible jumps, although the light level is a whole number. Status: open, starting value.
- The night value of 4 applies in every phase of the moon and every weather. Status: reference.
- Under a roof or in a cave entrance, sky light loses 1 level for each block it goes sideways or upwards, counted as for block light. Light that comes straight down from the open sky, in the same column, loses nothing through air, also below leaves, water, a wooden door, a fence, a fence gate, thin snow or a bed: only those blocks themselves take their levels. Daylight that came in from the side loses 1 level for each block in every direction, straight down as well. Status: operator.
- The sky light of a place is the sky light of the open sky at that time minus what is lost on the way, never below 0. A place that has 10 by day has 0 at midnight. Status: operator.
- Hostile creatures appear on the surface only where sky light is 7 or less and block light is 0 (the reference game's Java edition; [Creatures: appearing and vanishing](CREATURES.md)). Status: reference.

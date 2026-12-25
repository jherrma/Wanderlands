# World

This file states how worlds are made, saved and loaded, which terrain features they hold, and how time passes in them. It is part of the MVP (`SPECIFICATION.md`).

## Scale

- One block is a cube of one metre by one metre by one metre. This is the foundation of the world's scale.
- Every other size in the game is stated in metres or as a multiple of one block. This includes the player's size, the size of items, distances, and the size of the area the player sees.
- The world is divided into chunks: columns of blocks, all of one size, each reaching the full height of the world, from bedrock to the sky. The chunk size is data in `game-mechanics/WORLD.md` (Chunks).

## Seeds and generation

- Every world has a seed, which is a number.
- World generation depends only on the seed and the game version.
- The same seed and game version give the same terrain on every platform and for every player.
- Players can start a new world from a chosen seed or a random one, and choose its game mode and difficulty (`GAME-MODES.md`, `DIFFICULTY.md`).
- The player can see the seed of their world, so they can share it.
- Biomes are part of generation and follow the same rules (`BIOMES.md`).
- Generation makes each piece of new land in a fixed order of steps: first the biomes, then the land with its seas and lakes and the surface blocks of each biome, then the caves and ravines carved out of that land, then ore, trees and plants, and last the light. The steps and their order are data in `game-mechanics/WORLD-GENERATION.md`.
- New chunks are generated as soon as the player needs them within the simulation distance (`MENUS.md`, Settings; `game-mechanics/WORLD.md`, Simulation distance).
- World generation places only block kinds of the base game, so the same seed gives the same world on every platform, whichever feature packs are on. A feature pack never changes how chunks that were already generated were made.
- Creatures are not decided by the seed, even those placed when new land is made. Where creatures appear and how many appear are not linked to the seed, so the same seed need not give the same creatures (`MOBS.md`).

## Terrain

- The world has a fixed height, from bedrock at the bottom to a highest level above which nothing can be placed. The height is data in `game-mechanics/WORLD.md` (World height).
- The world has a sea level, the same set level everywhere. Land below it is under water, so the world has seas, lakes and coasts.
- Rivers run through the land. They are cut where the land forms valleys, and water fills them, at sea level along their whole course.
- Along most of its length a river lies level with the land beside it: the ground at the water's edge is at the water's level or one block above, and rises gently to the land around. Steep banks occur only where a river cuts through hills or mountains.
- A river leads to the sea or to a lake. It does not close into a ring or break into puddles, and its width changes gradually.
- Rivers may cross deserts.
- Lakes of varied sizes lie in hollows of the land, each with its water level with its lowest shore. Mountains hold water high up too, in lakes. No lakes lie in deserts, apart from the water of oases (`BIOMES.md`).
- Mountains form connected ranges, with ridges, foothills and valleys, not single lumps or rings.
- The highest land that generation makes lies well below the top of the world, so the player can build above the highest mountain.
- The land has one surface height at each place: generation makes no overhangs, arches or floating land, so above the ground there is only open sky. Caves and ravines are carved under that surface afterwards (Caves, Ravines). The shape of the land is data in `game-mechanics/WORLD.md` (Land shape).
- The land has plains, hills, mountains and valleys. Its surface is covered by the blocks that suit its biome, such as grass over dirt (`BLOCKS.md`).
- Below the surface the world is mostly stone. Dirt, sand and gravel lie in pockets and layers.
- Trees grow on suitable ground, in numbers that suit the biome.
- Patches of potatoes and carrots are made in some dirt, in every biome, so the player may find them in the world (`BLOCKS.md`). A patch is a small group of plants, and only some chunks hold one. The plants stand on dirt and are made already grown, at their last growth stage (`BLOCKS.md`). The size of a patch and how often patches occur are data in `game-mechanics/CROPS.md` (Wild patches).
- Ore is hidden in the stone: coal, iron, copper, gold and diamond. Each kind lies at the depths and in the amounts where it is meant to be found, so the player must dig down to find the rarer ones. Where each kind lies is data in `game-mechanics/WORLD.md`.

### Caves

- Caves are open spaces under the ground, of varied shapes and sizes. Some reach the surface, so the player can walk in.
- Openings at the surface are rare, and each leads into a cave the player can walk into. Caves leave no shallow scratches and no single-block holes in the ground. A ravine that opens to the surface is a clear, deep cut.
- Caves are carved out of the land after it has been shaped. A cave is a winding tunnel; some caves widen into a larger main room.
- A cave is not limited to one chunk: it stretches across several chunks. How often caves occur is data in `game-mechanics/WORLD.md` (Caves and ravines).
- Besides carved tunnels, rooms and ravines, the world has large open caverns and long thin winding caves.
- The lowest open spaces of the world are filled with lava when the world is made (`FLUIDS.md`). World generation places lava nowhere else in the MVP.
- Caves are part of generation, the same for the same seed.
- Ore is often exposed in cave walls, so exploring caves is a way to find it.

### Ravines

- Ravines are long, deep, narrow cuts in the land. They can open to the surface and reach far down.
- Ravines are carved out of the land after it has been shaped, like caves.
- A ravine is not limited to one chunk: it stretches across several chunks. How often ravines occur is data in `game-mechanics/WORLD.md` (Caves and ravines).
- Ravines are part of generation, the same for the same seed.

### Bedrock

- The bottom layer of the world is bedrock. The player cannot break it, so nobody can dig out of the bottom of the world.
- The bedrock floor is one flat layer at level 0. No bedrock lies above it.
- Bedrock is the same on every platform for the same seed.

### Obsidian

- World generation places no obsidian. Obsidian forms only where water touches still lava (`BLOCKS.md`, Obsidian).

## Saves

- A save holds every player who has been in the world.
- Saved worlds load back exactly as they were saved: blocks, items, the player with the hotbar slot in hand, time of day and settings. Creatures are saved with the world, hostile creatures included, with their places, health and state (`MOBS.md`). The arrows the archer shot are not saved (`MOBS.md`).
- A save's integrity is checked when the world opens and again whenever a chunk loads. A damaged save is never a crash: the game first tries to recover it, and if recovery works, it opens the world with the damaged parts shown as placeholders, and reports to the player which parts were damaged.
- A save names every block and item kind by its full id (`BLOCKS.md`, `ITEMS.md`), never by a number. It stores each block's states with the block, by their names (`game-mechanics/BLOCKS.md`, Ids).
- A save that names a kind that is no longer present, such as a kind of a feature pack that was removed, keeps all the data of those blocks and items. The game shows each of them as a placeholder, never crashes and never deletes their data, so they come back as they were once the kind is present again. A placeholder block can be broken and is then kept as an item (`PACKS.md`, Worlds).
- Every save records two versions. `last_saved_with` is the game version that last wrote the save; the game writes it on every save. `save_format` is the version of the save's layout; it changes only when a newer game version changes that layout in a way an older game cannot read.
- Versions use semantic versioning: three numbers, major, minor and patch. A new major version means a breaking change, such as new block kinds: the save holds something that an older game cannot work with, so the save is newer than that game.
- Counting a version up is always compatible. A newer game always opens a save of an older version, whatever that version is; there is no oldest version it refuses. The only condition for opening a save without asking is that its version is not newer than the game's; a save that is newer opens only if the player agrees (see the next line).
- When the player opens a world whose version is newer than the game, the game asks before the world opens. It tells the player that the world is from a higher version, that the game may not support some features in it, and that saving it will lose those features. The player answers yes, and the world opens, or no, and it does not open.
- The player upgrades a world by opening it with the newer game and saving it. The save then carries the newer version.
- A save is one file with the extension `.wlworld`. Each entry in the archive is compressed on its own, and an index lists every entry, so the game can read one chunk without reading the others. Inside it is a JSON file of metadata: the name, seed, time of day, difficulty, game mode, `last_saved_with`, `save_format`, and the chunk the player was in when the save was made. The metadata file is the first entry, the player's chunk the second, the other chunks follow, and the index is the last entry.
- When the player opens a save, the game loads the chunk the player was in first, so the player can carry on while the rest of the save is read.
- The player saves the world from the in-game menu, with **Save** or **Save and quit** (`MENUS.md`).
- The game can also save the world automatically every few minutes. The player sets how often in the settings (`MENUS.md`); the choices and the starting value are data in `game-mechanics/SAVING.md` (Saving).
- The player's saved worlds, settings and key bindings are kept together in one data folder of the player's own on the computer, in the place each platform sets aside for an application's data. The settings and the key bindings sit at the top of that folder, beside the folder of saved worlds. Packs the player adds later are kept in that place too. Updating or reinstalling the game leaves the worlds where they are. Where the data folder is on each platform is data in `game-mechanics/SAVING.md` (Save locations).
- A development build of the game keeps everything in its own data folder beside the game program, apart from the player's data folder, so it never reads or changes the player's worlds.
- A development build offers a setting that makes it use the player's data folder instead, so it can open the same worlds, settings and key bindings as a release build.
- A data folder that cannot be made or written is never a crash. The player can still play, the pause menu says in red that the world cannot be saved (`MENUS.md`), and a save that fails leaves the last good save of the world untouched.
- The person who starts the game can name another data folder for it.
- Each world has an id of its own, made when the world is made, that never changes and that no other world of the player shares: before the game uses a new id, it checks that no world has it. The id's form is data in `game-mechanics/SAVING.md` (Save locations). The world's name is only what the player sees, so renaming a world keeps it the same world.

## Day and night

Day and night are part of the MVP.

- Each world has a time of day that moves from day to night and back, in a repeating cycle.
- The sky has a sun and a moon. The sun crosses the sky by day and the moon by night, so the player can tell the time of day by looking up.
- The sun and the moon are drawn in the sky, each where its light comes from (see below), so they move across the sky with the time of day as the light does. Each shows only while it stands above the horizon. They are infinitely far away: they keep their place in the sky as the player walks, climbs or flies, the clouds pass in front of them, and neither the distance fog nor the view under water hides them (`FLUIDS.md`). Their shape, sizes and colours are data in `game-mechanics/LIGHT.md` (Sun and moon).
- Light in the open world follows the time of day: bright sunlight by day, dim moonlight by night (`BLOCKS.md`). In the open it is as bright as by day until sunset, gets dark at dusk, stays dark through the night and gets bright again at dawn. The times are data in `game-mechanics/LIGHT.md` (Sky light and time of day).
- In play, the sunlight falls from where the sun stands: from low in the east in the morning, from high above, a little to the south, at noon, and from low in the west in the evening. It is strongest at noon and weakens towards sunrise and sunset. By night the dim light of the moon falls from the side of the sky opposite the sun. The path and the strengths are data in `game-mechanics/LIGHT.md` (Sunlight and shadows).
- With the shadows setting above Off, blocks cast shadows from that light, and the shadows move with it (`MENUS.md`, Settings). The shadows are steady and calm to look at: as the sun or the moon moves, and as the player walks or looks around, their edges glide or stay still and never jump, flicker or crawl. This holds also for the many small patches of light and shade under leaves. The light of the moon is dim enough that hostile creatures appear in the open at night, where the light level falls low enough (`MOBS.md`).
- Sleeping in a bed is possible only at night, and skips to the dawn of the next day (`PLAYER.md`). By day, a bed gives no sleep.
- A new world starts in the morning.
- While the in-game menu is open, the time of day stands still.
- How long a day lasts, when the night is and at what time a new world starts are data in `game-mechanics/`.

## Sky and clouds

Origin: reference.

- In play the colour of the sky follows the time of day: a clear blue by day and a dark blue by night. It changes from one to the other at dusk and back at dawn, over the same times as the brightness in the open. The distance fog always has the colour of the sky, so the land fades into the sky at every time of day (`game-mechanics/WORLD.md`, Distance fog).
- The overworld has one layer of clouds, at a fixed height above the highest land. The clouds are white formations of different shapes and sizes, with open sky between them. Each formation is made of cloud blocks (`BLOCKS.md`, Sky).
- The shapes and places of the clouds come from the world's seed, so the same world shows the same clouds after a save and a load.
- The clouds drift slowly westward as the game's ticks pass. While the game is paused they stand still.
- The clouds are seen from the ground below them and from above them. They are drawn around the player up to a distance of their own, whatever the view distance, and fade into the sky towards it. Neither the distance fog nor the view under water hides them (`FLUIDS.md`).
- The clouds are white by day and dim by night, changing together with the sky. The tops of the clouds are the brightest and their bottoms the darkest.
- Players and creatures pass through clouds. The player cannot break, place or point at clouds.
- The height of the layer, the size of the formations, how much of the sky they cover, how fast they drift and how far they are drawn are data in `game-mechanics/WORLD.md` (Sky and clouds).

## Shading of blocks

Origin: reference.

- In play, each face of a block is drawn with a brightness that depends on the direction it faces: the top is the brightest, the bottom the darkest, and the four sides lie between. The faces towards north and south are brighter than the faces towards east and west, so the edges of hills, steps and walls stand out. The brightness of each direction is data in `game-mechanics/LIGHT.md` (Face shading).
- With corner shading on, the corners of a face are darker where blocks crowd around them, softly, fading across the face, as in the corner of a room. A face corner with more blocks around it is darker. Placing or breaking a block updates the shading of the faces around it at once. The steps of darkness are data in `game-mechanics/LIGHT.md` (Face shading).
- Corner shading is a setting (`MENUS.md`, Settings). With it off, each face shows only the brightness of its direction.
- In play, the top of each grass block shows the grass picture turned or mirrored in one of several ways, and a slightly different shade of green, both chosen from the block's place alone. Neighbouring tops rarely match, so a meadow shows no repeating grid, and the same place always looks the same, on every platform. The sides of the grass block and every other block keep their look. The ways and the shades are data in `game-mechanics/LIGHT.md` (Face shading).
- A block face is matte. It shows its texture lit only by the brightness of its direction, the light of the sun or the moon and the light of the sky. It shows no sheen, no highlight and no reflection at any angle, however shallow, by day or by night, with shadows on or off. Its colour stays that of its texture, lighter or darker by its light, and does not turn towards the colour of the sky; fog fades it into the sky only by distance (`WORLD.md`, Fog).
- Water, lava and fire are not shaded: they keep their own look.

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
- World generation places only block kinds of the base game, so the same seed gives the same world on every platform, whichever feature packs are on. A feature pack never changes how chunks that were already generated were made.
- Creatures are not decided by the seed, even those placed when new land is made. Where creatures appear and how many appear are not linked to the seed, so the same seed need not give the same creatures (`MOBS.md`).

## Terrain

- The world has a sea level, the same set level everywhere. Land below it is under water, so the world has seas, lakes and coasts.
- The highest land that generation makes lies well below the top of the world, so the player can build above the highest mountain.
- The land has plains, hills, mountains and valleys. Its surface is covered by the blocks that suit its biome, such as grass over dirt (`BLOCKS.md`).
- Below the surface the world is mostly stone. Dirt, sand and gravel lie in pockets and layers.
- Trees grow on suitable ground, in numbers that suit the biome.
- Patches of potatoes and carrots are made in some dirt, so the player may find them in the world (`BLOCKS.md`). How often they occur is an open number in `game-mechanics/CROPS.md` (Crops).
- Ore is hidden in the stone: coal, iron, copper, gold and diamond. Each kind lies at the depths and in the amounts where it is meant to be found, so the player must dig down to find the rarer ones. Where each kind lies is data in `game-mechanics/WORLD.md`.

### Caves

- Caves are open spaces under the ground, of varied shapes and sizes. Some reach the surface, so the player can walk in.
- Caves are carved out of the land after it has been shaped. A cave is a winding tunnel; some caves widen into a larger main room.
- Caves are part of generation, the same for the same seed.
- Ore is often exposed in cave walls, so exploring caves is a way to find it.

### Ravines

- Ravines are long, deep, narrow cuts in the land. They can open to the surface and reach far down.
- Ravines are carved out of the land after it has been shaped, like caves.
- Ravines are part of generation, the same for the same seed.

### Bedrock

- The bottom layer of the world is bedrock. The player cannot break it, so nobody can dig out of the bottom of the world.
- Bedrock is the same on every platform for the same seed.

## Saves

- Saved worlds load back exactly as they were saved: blocks, items, the player, time of day and settings. Creatures are saved with the world, hostile creatures included, with their places, health and state (`MOBS.md`). The arrows the archer shot are not saved (`MOBS.md`).
- A save's integrity is checked when the world opens and again whenever a chunk loads. A damaged save is never a crash: the game first tries to recover it, and if recovery works, it opens the world with the damaged parts shown as placeholders, and reports to the player which parts were damaged.
- A save names every block and item kind by its full id (`BLOCKS.md`, `ITEMS.md`), never by a number.
- A save that names a kind that is no longer present, such as a kind of a feature pack that was removed, keeps all the data of those blocks and items. The game shows each of them as a placeholder, never crashes and never deletes their data, so they come back as they were once the kind is present again.
- Every save records two versions. `last_saved_with` is the game version that last wrote the save; the game writes it on every save. `save_format` is the version of the save's layout; it changes only when a newer game version changes that layout in a way an older game cannot read.
- A breaking change in a newer game never applies to a world whose `save_format` is older. A newer game opens an older world with the rules of the world's version, so the world plays as it did in that version; this includes the land the game makes as the player explores it (see Seeds and generation).
- A save whose `save_format` differs from the game's is opened, and the game tells the player which features are not available in that save, because its format does not have them. A change of `last_saved_with` alone never triggers that notice.
- A save is one file with the extension `.wlworld`. Each entry in the archive is compressed on its own, and an index lists every entry, so the game can read one chunk without reading the others. Inside it is a JSON file of metadata: the name, seed, time of day, difficulty, game mode, `last_saved_with`, `save_format`, and the chunk the player was in when the save was made. The metadata file is the first entry, the player's chunk the second, and the other chunks follow.
- When the player opens a save, the game loads the chunk the player was in first, so the player can carry on while the rest of the save is read.
- The player saves the world from the in-game menu, with **Save** or **Save and quit** (`MENUS.md`).
- The game can also save the world automatically every few minutes. The player sets how often in the settings (`MENUS.md`); the choices and the starting value are data in `game-mechanics/SAVING.md` (Saving).
- The player's saved worlds, settings and key bindings are kept together in one data folder of the player's own on the computer, in the place each desktop platform sets aside for an application's data, never in the folder the game is installed in. The settings and the key bindings sit at the top of that folder, beside the folder of saved worlds. Packs the player adds later are kept in that place too, never in the game's folder. Updating or reinstalling the game leaves the worlds where they are. Where the data folder is on each platform is data in `game-mechanics/SAVING.md` (Save locations).
- A development build of the game is the one exception to never writing beside the game: it makes its own data folder beside the game program and keeps everything there, apart from the player's data folder, so it never reads or changes the player's worlds.
- A development build offers a setting that makes it use the player's data folder instead, so it can open the same worlds, settings and key bindings as a release build.
- A data folder that cannot be made or written is never a crash. The player can still play, the pause menu says in red that the world cannot be saved (`MENUS.md`), and a save that fails leaves the last good save of the world untouched.
- The person who starts the game can name another data folder for it.
- Each world has an id of its own, made when the world is made, that never changes and that no other world of the player shares: before the game uses a new id, it checks that no world has it. The id's form is data in `game-mechanics/SAVING.md` (Save locations). The world's name is only what the player sees, so renaming a world keeps it the same world.
- The web build keeps the player's worlds in the browser's storage for the game's site. The player can export a world to a file and import such a file again. The game warns the player that clearing the site's data in the browser deletes the worlds.

## Day and night

Day and night are part of the MVP.

- Each world has a time of day that moves from day to night and back, in a repeating cycle.
- The sky has a sun and a moon. The sun crosses the sky by day and the moon by night, so the player can tell the time of day by looking up.
- Light in the open world follows the time of day: bright sunlight by day, dim moonlight by night (`BLOCKS.md`). The light of the moon is dim enough that hostile creatures appear in the open at night, where the light level falls low enough (`MOBS.md`).
- Sleeping in a bed is possible only at night, and skips to the next day (`PLAYER.md`). By day, a bed gives no sleep.
- How long a day lasts is data in `game-mechanics/README.md`.

## Open questions

- How far back must a newer game open worlds of older versions with their own rules? Is there an oldest version it still opens?
- Which changes count as breaking, so that they do not apply to worlds of older versions, and which changes (such as fixes) apply to every world?
- Can the player move a world to a newer version, so that the newer features become available in it, and if so, does the game ask first and keep a copy of the old world?
- What happens when the player opens a world whose version is newer than the game?
- Besides carved tunnels, rooms and ravines, does the world have large open caverns and long thin winding caves (`game-mechanics/WORLD.md`, Caves and ravines)?
- Is the bedrock floor one flat layer, or does bedrock thin out unevenly over a few layers above it (`game-mechanics/WORLD.md`, Reference heights)?
- Are the lowest open spaces of the world filled with lava when it is made (`FLUIDS.md`)?
- Does the world list also show each world's version (`MENUS.md`, The world list)?
- What form does the version that the game shows take? (Data for `game-mechanics/SAVING.md`, Save versions.)
- How far from the player is the world made? (A number for `game-mechanics/WORLD.md`.)
- Does the world put obsidian anywhere when it is made, and if so where and how much (`BLOCKS.md`, Obsidian)? No rule places it yet.

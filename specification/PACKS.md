# Packs

A pack is a bundle of files that changes or adds to the game. There are two kinds:

- An **asset pack** changes how the game looks and sounds, and nothing else.
- A **feature pack** adds content and behaviour to play with. A feature pack that a player wrote is also called a mod.

The base game is complete and playable without any pack. Packs are not part of the MVP release, except that a server says which packs it needs (`MULTIPLAYER.md`, Packs of the server).

## Every pack

- A pack is one folder, or one archive file of that folder. Both behave the same.
- A pack states its id, version, name, author, licence, kind and the version of the pack rules it was written for. The id is its namespace (`game-mechanics/BLOCKS.md`, Ids). No pack may use the game's own namespace, and no two packs on a computer count under the same id.
- The player adds a pack by putting it into the packs folder of the data folder, and removes it by taking it out. The game never downloads a pack, from a server or from anywhere else.
- A pack holds pictures, models, sounds, fonts, texts and, in a feature pack, scripts. It never holds programs or other code.
- A pack reads nothing and writes nothing outside itself.
- The same pack works on every platform.
- A broken, incomplete or too large pack never crashes the game and never damages a save. The player is told the pack's name and what is wrong.
- A pack written for a version of the pack rules that the game cannot use is left off, and the player is told which pack and why.
- The limits for packs are data in `game-mechanics/PACKS.md`.

## Asset packs

- An asset pack can replace the textures, icons, models, sounds and fonts of the game and of feature packs, and add music.
- An asset pack holds no scripts. It never changes what happens in the game, the shape a player can hit or stand on, or how far a sound is heard.
- The player turns asset packs on and off and orders them. A change applies at once.
- For every asset, the first pack in the order that holds it is used. An asset that no pack holds, or that is broken in a pack, is the one of the game or feature pack it belongs to.
- Asset packs are each player's own choice. Players with different asset packs play together, and no server asks for or forbids one.

## Feature packs

### What a feature pack can add

- Block kinds and item kinds, with their states, drops and how hard they are to break. Not new fluids.
- Recipes for crafting and for the furnace.
- Creatures, with where and when they appear, what they drop and how they behave.
- How its own blocks and items behave, over time and when the player uses them.
- Changes to rules of the base game: its numbers, its recipes, and what its blocks, items and creatures do. The pack states which rules it changes, and the player sees that list before using the pack.
- The textures, icons, models, sounds and names of everything it adds. Its texts may come in several languages, with English shown when a language is missing.

### What a feature pack can never do

- Take over, rename or remove a kind of the base game or of another pack.
- Change how the player moves, how time passes in the game, how the land is generated, how a world is saved or how a game talks to a server.
- Read or change the player's files, reach the network or start other programs.
- Use more memory or time than the game allows (`MENUS.md`, Settings, script memory).

### Scripts

- A feature pack's behaviour is in scripts that run in a sandbox. They can do what the base game's scripts for the same things can do.
- A script gives the same result on every computer, for the same world and the same actions.
- A script that fails or does too much is stopped. The player is told the pack's name; the rest of the game keeps running.
- Two packs that claim the same id, add the same recipe or change the same rule are reported by name, and neither of the clashing entries is used. A pack that adds an id or a recipe of the base game without saying that it changes it is reported the same way.
- Taking a pack out of a world brings back the base rules it changed.

### Dependencies

- A feature pack names the feature packs it needs, with the lowest version of each.
- Turning a pack on turns on what it needs, after the player saw which. A pack whose needs are not met cannot be turned on, and the player is told what is missing.
- Turning a pack off that another one needs also turns that one off, after the player saw which and confirmed.

### Worlds

- The player chooses a world's feature packs when creating it, and can change them later from the world list, with the world closed.
- A world remembers its packs and their versions, and loads with the same ones every time.
- When a pack of a world is missing or has an older version than the world was saved with, the game says so before opening it and lets the player cancel.
- When the player opens a world without one of its packs, what that pack added stays as placeholders, blocks and items alike, and comes back when the pack is back (`WORLD.md`, Saves). Its creatures are kept the same way and are not seen meanwhile.
- A placeholder block breaks at the first hit, in every game mode and with anything in hand. It drops itself as a placeholder item that keeps what the block held. A placeholder item cannot be placed or used.
- A feature pack never changes chunks that were already generated, and the same seed gives the same land with any packs (`WORLD.md`).

## Multiplayer

- The world decides the feature packs: the host's world, or the dedicated server's. A guest installs what is missing, as `MULTIPLAYER.md`, Packs of the server, says.
- A guest's own feature packs are not used there.

## Finding packs in the game

- A packs screen, reached from the main menu's settings, lists the packs on the computer with name, author, version, kind, licence, what each needs and whether it holds scripts.
- There the player turns asset packs on and off and orders them. Feature packs are chosen per world, on the new world screen and in the world list.
- A pack that cannot be used is listed with the reason.

## Licences

- Every pack states its licence. The game shows it and does not judge it.
- Packs that come with the game follow the same originality and licence goals as the built-in assets (`ORIGINALITY.md`, `PRODUCT.md`).

## Open questions

- Does the game ship any official feature packs, and which?

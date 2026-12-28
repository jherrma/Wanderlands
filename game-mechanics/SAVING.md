# Saving

Auto-save interval, save versions, the save file and where saves, settings and key bindings are kept. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Saving

- A new player starts with an auto-save interval of 5 minutes. Status: template.

Open numbers, not yet decided (`specification/MENUS.md`, `specification/WORLD.md`):
- The auto-save intervals, in minutes, that the player can choose in the settings.

## Save versions

Every save records two versions: `last_saved_with`, the game version that last wrote the save, and `save_format`, the version of the save's layout (`specification/WORLD.md`, Saves). Both use semantic versioning, MAJOR.MINOR.PATCH: three numbers separated by dots, such as `4.0.3`. This is also the form of the version the game shows the player. A new major version means a breaking change, such as new block kinds. `last_saved_with` changes on every save; `save_format` changes only with a layout change an older game cannot read. Status: operator.

- A newer game always opens a save of an older version, whatever that version is: there is no oldest version. Counting a version up is always compatible. Status: operator.
- A breaking change means the save holds something an older game cannot work with, so the save is newer than that game. Status: operator.
- The only condition for opening a save without asking is that its version is not newer than the game's. A save that is newer than the game opens only after the player agrees in the dialog of `specification/WORLD.md` (Saves). Status: operator.
- The current game version and the current world version are both `0.1.0`; they are the same version. Status: operator.
- The current `save_format` is `4.0.0`, the chunk layout `WLCS` with block states (Save file), ids of the form `namespace:kind:descriptor` (`BLOCKS.md`, Ids) and ids of any length. It was `3.0.0`, the same layout with ids of at most 64 characters, before that `2.0.0`, the same layout with ids of the earlier form `namespace:name`, and before that `1.0.0`, the chunk layout `WLCK` without states. Each step is a major one: an older game cannot read the longer ids, the newer ids or the `WLCS` layout. A save of an earlier `save_format` opens with its ids read as `BLOCKS.md` (Ids) says. Status: operator.

## Save file

The save is one file, `.wlworld`, that holds every part of the save. Each entry in it is compressed on its own, and an index lists every entry (`specification/WORLD.md`, Saves). Its first entry is a JSON metadata file and its second the player's chunk, and the index is its last entry, so saving writes each entry before the index that lists it (`specification/WORLD.md`, Saves). Integrity is checked when the world opens and when a chunk loads. A damaged save is recovered where possible and opened with placeholders for the damaged parts. Status: operator.

The `.wlworld` file is a tar container: one file, never a folder the player opens. Each entry in it stays compressed on its own, as above. Status: operator.

Each entry is compressed with zstd. Status: operator.

A chunk entry starts with the marker `WLCS` and stores each block's id with its states, by the state names of `BLOCKS.md` (Ids). A chunk that starts with `WLCK`, the earlier layout, still loads, with no states on any block. Status: operator.

Open, not yet decided:
- How much of a damaged save recovery can salvage.

## Save locations

The game keeps everything of the player's under one folder, the data folder (`specification/WORLD.md`, Saves): the saved worlds, the settings and the key bindings, and later the asset packs and feature packs. Which folder that is depends on the platform and on the kind of build. Status: operator.

| Build and platform | Data folder | Status |
|---|---|---|
| Release build, Linux and other Unix systems except macOS | `$XDG_DATA_HOME/wanderlands`; when `XDG_DATA_HOME` is unset, empty or not an absolute path, `~/.local/share/wanderlands` | operator |
| Release build, macOS | `~/Library/Application Support/Wanderlands` | operator |
| Release build, Windows | `%LOCALAPPDATA%\Wanderlands` (the local application data folder, not the roaming one) | operator |
| Debug build (compiled with debug assertions), every platform | `dev-data/`, made in the folder that holds the game's executable | operator |

- A debug build never reads or writes the release data folder unless the setting below points it there, so a world with an unfinished save format never reaches the player's worlds. Status: operator.
- A debug build offers a setting that makes it use the release data folder of its platform instead of `dev-data/`, so it can open the same worlds, settings and key bindings as a release build. Status: operator.
- Every version of the game uses the same data folder. A save carries its own `last_saved_with` and `save_format` (Save versions), so no folder is made per game version. Status: operator.
- The dedicated server (`specification/SERVER.md`) follows the same rules as the client: the same data folders, the same override and the same world ids. Status: operator.

Inside the data folder:

| Entry | Holds | Status |
|---|---|---|
| The settings, at the top level | The player's settings (`specification/MENUS.md`, Settings). | operator |
| The key bindings, at the top level | The player's keys and controller buttons (`specification/CONTROLS.md`). | operator |
| `worlds/` | One `.wlworld` file per saved world (Save file). | operator |
| The server's identity, at the top level | The certificate and the secret key by which others know this game again when it hosts a world, readable by the player's own account only (`PROTOCOL.md`, Connection). | open |
| The known servers, at the top level | The certificate fingerprints of the servers the player has joined (`PROTOCOL.md`, Connection). | open |
| The last played world, at the top level | Which world was played last, and when (`specification/MENUS.md`, The main menu). | operator |

Asset packs and feature packs (`specification/PACKS.md`) are kept in the data folder too, in its packs folder.

Override:

- The person who starts the game can name another data folder; it then replaces the folder of the table, in a debug build too. The MVP has two ways that do the same: the environment variable `WANDERLANDS_DATA_DIR`, holding an absolute path, and a command-line flag. Status: operator.

World ids:

- When a world is made, the game gives it a fixed id of 8 characters, each one of `a` to `z`, `A` to `Z` and `0` to `9`. Before the id is used, the game checks that no world with that id exists, and makes a new id if one does. The world's file is named after its id. Status: operator.
- The world's name is display text only: renaming a world never changes its id or its file. Status: operator.

When the data folder cannot be used:

- The game makes the data folder and a subfolder the first time it needs them; a missing folder is never an error. Status: open.
- When the data folder cannot be made or written, the game still starts, and the player can play but not save. The pause menu shows a red error text at its bottom (`specification/MENUS.md`, The in-game menu). Status: operator.
- The game never saves to another folder in its place. Status: open.
- A save that fails leaves the last saved copy of the world as it was, and the player is told, can keep playing and can try again. Status: operator.

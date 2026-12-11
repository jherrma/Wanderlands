# Saving

Auto-save interval, save versions, the save file and where saves are kept. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Saving

- A new player starts with an auto-save interval of 5 minutes. Status: template.

Open numbers, not yet decided (`specification/MENUS.md`, `specification/WORLD.md`):
- The auto-save intervals, in minutes, that the player can choose in the settings.

## Save versions

Every save records two versions: `last_saved_with`, the game version that last wrote the save, and `save_format`, the version of the save's layout (`specification/WORLD.md`, Saves). Both are written as three numbers separated by dots, such as `4.0.3`. `last_saved_with` changes on every save; `save_format` changes only with a layout change an older game cannot read. Status: operator.

Open, not yet decided:
- How many older save formats a newer game still opens.

## Save file

The save is one file, `.wlworld`, that holds every part of the save. Each entry in it is compressed on its own, and an index lists every entry (`specification/WORLD.md`, Saves). Its first entry is a JSON metadata file and its second the player's chunk (`specification/WORLD.md`, Saves). Integrity is checked when the world opens and when a chunk loads. A damaged save is recovered where possible and opened with placeholders for the damaged parts. Status: operator.

The `.wlworld` file is a tar container: one file, never a folder the player opens. Each entry in it stays compressed on its own, as above. Status: operator.

Open, not yet decided:
- How much of a damaged save recovery can salvage.
- How the index that lists every entry is kept in the tar container, which has no index of its own.

## Save locations

The game keeps the player's saved worlds, and later their asset packs and feature packs, under one folder, the data folder (`specification/WORLD.md`, Saves). Which folder that is depends on the platform and on the kind of build.

| Build and platform | Data folder | Status |
|---|---|---|
| Release build, Linux and other Unix systems except macOS | `$XDG_DATA_HOME/wanderlands`; when `XDG_DATA_HOME` is unset, empty or not an absolute path, `~/.local/share/wanderlands` | operator |
| Release build, macOS | `~/Library/Application Support/Wanderlands` | operator |
| Release build, Windows | `%LOCALAPPDATA%\Wanderlands` (the local application data folder, not the roaming one) | operator |
| Debug build (compiled with debug assertions), every desktop platform | `dev-data/` at the top level of the repository checkout, listed in `.gitignore` | operator |
| Web build, release or debug | No folder: worlds are kept in the browser's storage for the game's site (Web build) | operator |

- A debug build never reads or writes the release data folder, so a world with an unfinished save format never reaches the player's worlds. Status: operator.
- Every version of the game uses the same data folder. A save carries its own `last_saved_with` and `save_format` (Save versions), so no folder is made per game version. Status: open.
- The game never writes into the folder it is installed in or started from, which may be read-only. A copy of the game that keeps its data beside itself uses the override below. Status: open.
- The dedicated server (`proposals/SERVER.md`) follows the same rules as the client: the same data folders, the same override and the same world ids. Status: operator.

Inside the data folder:

All kinds of player data share the one data folder, each in its own subfolder, so that one override moves everything and one folder holds everything to back up. Status: open.

| Subfolder | Holds | Status |
|---|---|---|
| `worlds/` | One `.wlworld` file per saved world (Save file). | open |
| `asset-packs/` | Asset packs, when they arrive (`proposals/PACKS.md`). | open |
| `feature-packs/` | Feature packs, when they arrive (`proposals/FEATURE-PACKS.md`). | open |

Override:

- The person who starts the game can name another data folder; it then replaces the folder of the table, in a debug build too. The MVP has two ways that do the same: the environment variable `WANDERLANDS_DATA_DIR`, holding an absolute path, and a command-line flag. Status: operator.

World ids:

- When a world is made, the game gives it a fixed id. Before the id is used, the game checks that no world with that id exists, and makes a new id if one does. The world's file is named after its id. Status: operator.
- The world's name is display text only: renaming a world never changes its id or its file. Status: operator.

Web build:

- The worlds are kept in the browser's storage for the game's site. The player can export a world to a file and import such a file again. The game warns the player that clearing the site's data in the browser deletes the worlds. Status: operator.

When the data folder cannot be used:

- The game makes the data folder and a subfolder the first time it needs them; a missing folder is never an error. Status: open.
- When the data folder cannot be made or written, the game still starts. It names the folder and the reason in a notice, and the player can play but not save. Status: open.
- The game never saves to another folder in its place. Status: open.
- A save that fails leaves the last saved copy of the world as it was, and the player is told, can keep playing and can try again. Status: open.

Open, not yet decided:
- Whether the save locations belong in `AGENTS.md`, `## This repository`, as a technical choice (rule 24), rather than here beside the save file.
- Where settings and key bindings are stored is open.
- Whether a debug build finds the checkout from where it was built or from the folder it is started in. Recommended: where it was built.
- What form a world's id takes, so that ids never clash on file systems that ignore case.

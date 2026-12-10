# Saving

Auto-save interval and save versions. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Saving

- A new player starts with an auto-save interval of 5 minutes. Status: template.

Open numbers, not yet decided (`specification/MENUS.md`, `specification/WORLD.md`):
- The auto-save intervals, in minutes, that the player can choose in the settings.

## Save versions

Every save records two versions: `last_saved_with`, the game version that last wrote the save, and `save_format`, the version of the save's layout (`specification/WORLD.md`, Saves). Both are written as three numbers separated by dots, such as `4.0.3`. `last_saved_with` changes on every save; `save_format` changes only with a layout change an older game cannot read. Status: operator.

Open, not yet decided:
- How many older save formats a newer game still opens.

## Save file

The save is one file that holds every part of the save, compressed as a whole. The header is the first entry and the player's chunk the second (`specification/WORLD.md`, Saves). Status: operator.

Open, not yet decided:
- The file extension.
- When the game checks a save's integrity: when it opens, when a chunk loads, or both.
- What happens to a damaged save: rejected, or opened with the damaged chunks as placeholders.
- Whether the header is stored uncompressed, at a fixed position, after a fixed marker, so a damaged save can still show the format notice.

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

The save is one file, `.wlworld`, that holds every part of the save. Each entry in it is compressed on its own, and an index lists every entry (`specification/WORLD.md`, Saves). Its first entry is a JSON metadata file and its second the player's chunk (`specification/WORLD.md`, Saves). Integrity is checked when the world opens and when a chunk loads. A damaged save is recovered where possible and opened with placeholders for the damaged parts. Status: operator.

Open, not yet decided:
- How much of a damaged save recovery can salvage.

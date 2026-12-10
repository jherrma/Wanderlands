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

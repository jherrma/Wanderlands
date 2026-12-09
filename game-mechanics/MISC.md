# Miscellaneous

Small definitions that need no file of their own: stacking, trees, world names, sleeping, and the main menu's time of day. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Stacking and inventory

- Every item stacks to 64 (2 to the power of 6). The limit is the same for every kind of item.
- One inventory slot holds up to 64 items of one kind. When a slot holds 64 items it is full, and the next item of that kind needs another slot.

## Trees: leaves and saplings

Open numbers, not yet decided (`specification/BLOCKS.md`):
- The chance and the timing with which leaves decay when they are not connected to any log, and the greatest distance through other leaves at which leaves still count as connected to a log.
- The growth time of a sapling, and how much it varies from one sapling to the next.
- The chance that breaking leaves gives a sapling, and the chance that it gives sticks.

## World names

- A new world's default name is a random string of 8 characters (2 to the power of 3). Each character is one of a to z, A to Z or 0 to 9. The player can keep it or change it.

## Sleeping

- The sleep fade takes 10 seconds from start to finish: from the moment the screen starts to fade to black to the moment it is back in colour (`specification/PLAYER.md`). Not a power of two, because the operator chose it.

## Main menu: time of day

The example world behind the main menu takes its time of day from the system clock (`specification/MENUS.md`).

- Dawn is at 6 am.
- Noon is at 12 pm.
- Dusk is at 6 pm.
- Night is at 9 pm.

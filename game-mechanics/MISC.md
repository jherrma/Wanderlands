# Miscellaneous

Small definitions that need no file of their own: stacking, the hotbar, moving items, picking up, items on the ground, trees, world names, sleeping, the main menu's time of day, and the script memory. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Stacking and inventory

- Every item stacks to 64 (2 to the power of 6). The limit is the same for every kind of item that stacks (see the buckets below; tools and swords never stack: status operator).
- A bucket of water and a bucket of lava, wood or iron, do not stack: one slot holds one of them. The empty buckets stack like every other item. Status: operator.
- One inventory slot holds up to 64 items of one kind. When a slot holds 64 items it is full, and the next item of that kind needs another slot.
- Items of one kind (the same kind and the same state) join into one stack in the inventory, up to 64. Status: operator.
- Items of one kind lying on the ground do not join into one stack: each dropped item stays an item of its own. Status: operator.
- Merging on the inventory screen (`specification/ITEMS.md`, The inventory screen): a stack placed from the pointer on a slot of the same kind and state fills that slot up to 64; the items left over stay on the pointer. The crafting output slot is the exception: nothing can be put into it (`specification/ITEMS.md`, The inventory screen). Status: operator.
- An item still held on the pointer when any screen with slots closes (the inventory, the workbench, the furnace or any other) is dropped into the world (`specification/ITEMS.md`, The inventory screen). Status: operator.
- On any screen with slots, a right click outside the screen's panels while the pointer carries a stack drops the whole stack into the world. Status: operator.
- Dropping from the selected hotbar slot (`specification/CONTROLS.md`): one press of Q drops 1 item; Control and Q together drop the whole stack in that slot. Status: operator.
- Q drops the item in the selected hotbar slot on any screen: while playing, on the inventory screen and on every other screen. Status: operator.
- The hotbar has 9 slots, and the grid of further slots has 3 rows of 9 slots (27 slots). Status: operator.
- The hotbar is always visible during play. Status: operator.
- The keys 1 to 9 choose the hotbar slot. Status: operator.
- The mouse wheel moves the selection to the previous or the next hotbar slot. Status: operator.
- Turning the wheel up moves the selection one slot to the left (the previous slot), turning it down one slot to the right (the next slot), one slot per step of the wheel. The selection wraps around at both ends of the hotbar. The wheel changes the slot only during play with no screen open. Status: operator.
- Take half, put one, put all and swap on the inventory screen behave as in the reference game (Minecraft) (`specification/ITEMS.md`, The inventory screen), except on the crafting output slot, where a left click takes the whole output onto the pointer and any other mouse button takes it into the inventory (`game-mechanics/RECIPES.md`, Recipes: grids). Status: operator.

## Picking up

How an item lying in the world goes into the inventory (`specification/ITEMS.md`, Inventory and stacking).

- An item is picked up when it lies within 1 block of the player's body. Status: operator.
- Pickup is immediate: there is no delay once the item is within that distance. Status: operator.
- Every item that fits into the inventory is picked up; when only part of a stack fits, that part is picked up and the rest stays on the ground. A full inventory picks up nothing that does not fit. Status: operator.
- Items on the ground may overlap (clip into each other); they do not push each other apart. Status: operator.

## Items on the ground

How long an item lying in the world stays before it disappears, if nobody picks it up (`specification/ITEMS.md`, Inventory and stacking; `specification/MOBS.md`, Arrows). Times are in ticks ([Breaking times](BREAKING-TIMES.md), Time). Fire and lava destroy an item on the ground at once, whatever its time left ([Fire](FIRE.md), [Lava](FLUIDS.md)).

| Item | Disappears after | Counted | Status |
|---|---|---|---|
| Any item on the ground (dropped by the player, dropped on death, dropped by a broken block or a creature) | 5 minutes (6000 ticks) | only while its chunk is loaded; the count waits while the chunk is unloaded, and a saved item keeps the ticks it has already lain | operator |
| Arrow that the archer shot | 2 minutes (2400 ticks) | from the moment it comes to rest, while its chunk is loaded; an arrow whose chunk is unloaded is removed at once and does not wait | operator |

An item disappears at the tick its count reaches its time, after it could be picked up at that tick. An item picked up before then goes into the inventory as usual.

An item that a block comes to fill is moved out of it (`specification/ITEMS.md`, Inventory and stacking):
- **How far.** The item moves at most 1 block in each direction: it tries the 26 places around its own place. It tries first the 6 places that share a face with its own, then the 12 that share an edge, then the 8 that share a corner. Among the places of one of these groups, those above come first, then those at the same height, then those below. It moves to the first free place it finds; lava and fire count as free places, and an item moved into them is destroyed as any item there is ([Fire](FIRE.md), [Lava](FLUIDS.md)). Status: operator.
- **No free place.** When none of those places is free, the item stays where it is. It can still be picked up, its time still counts, and it moves out as soon as a place around it becomes free. It is never removed for lack of room. Status: operator.

The times are not powers of two, because the operator chose them.

### Items in water

- An item in water rises to the surface at 1.39 blocks per second and floats there. Status: open, starting value.
- Flowing water carries an item along its flow at 1.39 blocks per second, whatever its level, as it pushes the player. Status: operator.
- Water that falls straight down carries an item down at the same speed. Status: operator.

## Trees: leaves and saplings

Leaves (`specification/BLOCKS.md`, Trees). Times are in ticks ([Breaking times](BREAKING-TIMES.md), Time).
- **Connection distance.** A leaves block counts as connected to a log when a path of steps from face to face, through leaves only, reaches a log of any tree type in at most 6 steps. Leaves next to a log are 1 step from it. Leaves 7 or more steps from every log, or with no such path at all, are not connected. Status: reference.
- **Decay.** At every tick, each leaves block that is not connected to any log decays with a chance of 3 in 4096. So a leaves block that loses its last log decays on average after about 68 seconds (1365 ticks), and half of them within about 47 seconds; each block draws its own chance, so they go one after another, not all at once. Connected leaves never decay. Status: reference.
- **Drops of broken leaves.** Broken with the scissors ([Blocks: drops and tools](BLOCKS.md)), leaves give a sapling of their own tree type with a chance of 5 percent (1 in 20), and sticks with a chance of 2 percent (1 in 50). The two chances are drawn apart, so one leaves block may give both, either or neither. Status: reference; scissors only: operator.
- **Stick count.** Sticks, when they drop, are 1 or 2, each with the same chance. Status: template, to confirm.
- **Drops of decayed leaves.** A leaves block that decays gives the same drops, with the same chances, as leaves broken with the scissors. Status: reference.
- The chances are the same for all four tree types. Status: reference.
- The distance of 6 steps and the chances of 3 in 4096, 1 in 20 and 1 in 50 are not powers of two (except 4096), because they keep the reference game's values.

Open numbers, not yet decided (`specification/BLOCKS.md`):
- The growth time of a sapling, and how much it varies from one sapling to the next.

## World names

- A new world's default name is a random string of 8 characters (2 to the power of 3). Each character is one of a to z, A to Z or 0 to 9. The player can keep it or change it.

## New world: starting choices

- The new world screen opens with survival selected as the game mode (`specification/GAME-MODES.md`) and easy selected as the difficulty (`specification/DIFFICULTY.md`). The player can keep them or change them before the world is made. Status: template, to confirm.

## Sleeping

- The sleep fade takes 10 seconds from start to finish: from the moment the screen starts to fade to black to the moment it is back in colour (`specification/PLAYER.md`). Not a power of two, because the operator chose it.
- The player can sleep from sunset (tick 12,000) to sunrise (tick 23,000) ([Sky light and time of day](LIGHT.md#sky-light-and-time-of-day)). Status: operator.
- The player wakes at the first tick of the next day (06:00). A new world starts at that time too. Status: operator.
- No sleep while a hostile creature is within 3 blocks of the bed. Status: operator.

## Window

- The game's window cannot be made smaller than 854 by 600 logical pixels. Status: operator.

## Script memory

The memory that all scripts may use together (`specification/MENUS.md`, Settings). origin: original. Memory is counted in MiB (1 MiB is 1024 times 1024 bytes).

- The limit is one total for all scripts together, those of the base game and of every mod added up, not a limit for each script. Status: operator.
- The choices are 16, 32, 64, 128, 256, 512, 1024, 2048 and 4096 MiB, each a power of two, up to the largest choice below. Status: operator.
- The recommended minimum is 64 MiB. Status: operator.
- The starting value is 256 MiB. Status: operator.
- The largest choice is the largest of the choices above that is at most one quarter of the computer's memory. Where the game cannot learn how much memory the computer has, the largest choice is the starting value. Status: operator.
- A value in the settings file that is not one of the choices reads as the nearest choice that is not larger than it, and never as more than the largest choice; a value below the smallest choice reads as the smallest choice. Status: operator.

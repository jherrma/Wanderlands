# Player

This file states the basic mechanics of the player. It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `game-mechanics/README.md`, which the operator writes.

## Movement

- The player plays with the keyboard and the mouse, or with a controller. Every action in this file works with both; the keys and buttons are in `CONTROLS.md`.
- The player walks, runs, jumps and swims. How the player moves in water, and air under water, are in `FLUIDS.md`. In creative mode the player can also fly; in survival mode the player cannot fly (`GAME-MODES.md`).
- The player starts running by pressing W twice quickly. When the hunger bar is low, the player cannot run (`FOOD-AND-HUNGER.md`).
- In creative mode the player starts and stops flying by pressing space twice quickly (`CONTROLS.md`, `GAME-MODES.md`). Flying is faster than walking, and the player can run while flying, which is faster still. The player rises and sinks at a speed of its own. The speeds are data in `game-mechanics/PLAYER.md` (Player: movement). The player sees the world from the player's own eyes (a first-person view) and turns by looking around.
- The player is stopped by solid blocks and falls when nothing is below. The player cannot walk up a one-block rise; the player must jump, except onto stairs, which the player can walk up. The keys and buttons are in `CONTROLS.md`.
- The player's size is stated on the scale in `WORLD.md`, in blocks. The player is shorter while ducking and while swimming than while standing; the sizes are data in `game-mechanics/CREATURES.md` (Creatures: sizes).
- The same input gives the same movement on every platform (`PLATFORMS.md`).

## Breaking and placing blocks

- The player breaks the block they look at, within reach. The reach for blocks is longer in creative mode than in survival mode; it is data in `game-mechanics/PLAYER.md` (Reach). Breaking takes time that depends on the block and the tool in hand (`ITEMS.md`).
- A broken block leaves its drop for the player to pick up (`BLOCKS.md`). Stone and ore broken by hand, or with a pickaxe too weak for them, leave nothing (`BLOCKS.md`, Breaking rules).
- The player places the block in hand against the side of the block they look at, within reach, and never where the player stands. When the block they look at is usable, the right mouse button uses it instead and nothing is placed (`CONTROLS.md`). A placed log takes its orientation from where it is placed relative to the player (`BLOCKS.md`, Trees, Log orientation).
- The player can use a block that can be used, such as the workbench (`RECIPES.md`), with the right mouse button (`CONTROLS.md`).

## Hitting creatures

- The player hits the creature they look at, within reach, with the same action that breaks blocks: every left click on a creature hurts it. The reach for hitting is its own value, separate from the reach for blocks: in survival mode it is shorter than the reach for blocks, and in creative mode it is longer than in survival mode. It is data in `game-mechanics/PLAYER.md` (Reach). The damage depends on the item in hand, its kind and its material; the hand hurts the least (`TOOLS-AND-WEAPONS.md`).
- Creatures and how they behave are in `MOBS.md`.

## Light in hand

- When the player holds a torch in hand, the blocks around the player are lit, in the same way a placed torch lights its surroundings (`BLOCKS.md`). The light moves with the player.
- The light of a torch in hand is light from blocks, like that of a placed torch: while the torch is held, it counts for the light level of the places it reaches. So it counts for crops being planted and growing, for hostile creatures appearing and for the light level that the debug overlay shows (`CONTROLS.md`, Debug overlay).
- When the player puts the torch away or swaps the item in hand, the light goes with it.
- A torch held under water gives no light (`BLOCKS.md`).
- How far the light reaches is data in `game-mechanics/LIGHT.md`.

## Inventory

- The player has a hotbar and a grid of slots (`ITEMS.md`). In creative mode the inventory is unlimited (`GAME-MODES.md`).
- E opens the inventory, with the item list next to it; Q drops one item from the selected slot, and Control and Q the whole stack (`CONTROLS.md`, `ITEMS.md`).
- A full inventory accepts no new item from any source; an item that does not fit stays where it is (`ITEMS.md`). A pickup makes a sound; a refused pickup gives no sign (`ITEMS.md`).

## Health

- The player has health. It goes down when the player is hurt, for example by a fall from a height, by running out of air under water (`FLUIDS.md`), by starving (`FOOD-AND-HUNGER.md`) or by a hostile creature (`MOBS.md`). Every kind of damage follows the damage rule in `TOOLS-AND-WEAPONS.md`.
- When health runs out, the player dies.
- The health bar shows health as a row of segments, each segment standing for 2 points of health and a half-filled segment for 1 point. It shows no number. Its look is in `INTERFACE.md` (Hotbar and status bars). The maximum is data in `game-mechanics/PLAYER.md`. The bar is on screen during play, just above the hotbar, over its left half (`ITEMS.md`).
- Health comes back slowly over time while the player is fed well enough; on peaceful it comes back even without food (`FOOD-AND-HUNGER.md`); it does not come back while the player's air is empty under water (`FLUIDS.md`, Air under water). Healing uses up hunger (`FOOD-AND-HUNGER.md`). How fast is data in `game-mechanics/PLAYER.md`; peaceful heals at least as fast as the other levels, and also without food, and easy, medium and hard heal alike (`DIFFICULTY.md`).
- In creative mode the player cannot be hurt at all, and so cannot die (`GAME-MODES.md`).

## Hunger

- The player has a hunger bar. The bar is on screen during play, just above the hotbar, over its right half, next to the health bar (`ITEMS.md`). The bar shows hunger the same way as the health bar shows health: each segment stands for 2 points of hunger and a half-filled segment for 1 point, with no number. It falls over time and with hard work, and eating food fills it (`FOOD-AND-HUNGER.md`). Saturation, the store of food on top of the hunger bar, is shown on the same segments: a segment that has saturation on it gets a thicker yellow-brown border and a soft warm-yellow glow around it, and the glow shows on exactly the segments that have the border. Saturation is counted like hunger: each segment stands for 2 points of saturation, counted from the same end the hunger bar fills from, and a segment with only 1 point of saturation on it gets the border and the glow too. On peaceful neither the hunger bar nor saturation falls (`DIFFICULTY.md`). In creative mode hunger does not fall and has no effect, and the hunger bar is shown as in survival (`GAME-MODES.md`).
- A new player starts with a full hunger bar and empty saturation.

## Air

- The player's air is shown as the air bar, a row of segments just above the hunger bar (`FLUIDS.md`, Air under water). It shows no number. Its look is in `INTERFACE.md` (Hotbar and status bars). How many segments the bar has, and how long the burst and the filling below take, is data in `game-mechanics/PLAYER.md` (Player: falls, air and drowning).
- The bar shows air in whole segments, with no half-filled segments. Each segment stands for an equal part of full air. A segment is filled for as long as any part of its share is left, so the last segment empties at the moment air is empty.
- The bar fills from the left, so the rightmost filled segment is the first to empty.
- A segment that is used up shows a short burst and then shows as empty. The segments that are left keep their places. The burst runs with the game, so it holds while the game is paused.
- When air comes back above water, each returning segment fills, growing from small to full size.
- A segment that comes back while its burst is still showing ends the burst at once and fills like any returning segment.
- A segment that is used up while it is still filling stops filling and bursts at once, like any used-up segment.
- The bar is shown only while air is not full. Once air is full again, the bar hides when the last returning segment has finished filling.

## Death and return

- When the player dies, they see that they died and can return to the world, as the death screen offers (`MENUS.md`, The death screen).
- When the player dies, they drop all their items where they died (`ITEMS.md`).
- The player returns at their spawn point, with full health, a full hunger bar, empty saturation and full air.

## Spawn point

- A new world places the player at a spawn point on dry grass land in the plains biome (`BIOMES.md`), as near to the middle of the world as such land lies. Only the spawn point is chosen this way: where the biomes lie in the rest of the world does not change.
- The player changes their spawn point with a bed: using a placed bed sets the spawn point to that bed (`BLOCKS.md`). After that, the player returns beside the bed, not on top of it, when they die.
- When the bed that holds the player's spawn point has been broken, the player returns at the world's original spawn point.
- When the bed that holds the player's spawn point is blocked, for example walled in, but not broken, the player still returns at that spawn point, even inside a block. The player then overlaps the block and takes damage, as under a falling block that has landed on them, until the player moves out of it (`FALLING-BLOCKS.md`).
- The spawn point is part of the player and is saved with the world (`WORLD.md`).

## Sleeping

- The player can sleep in a placed bed (`BLOCKS.md`), but only at night. By day there is no sleep; using a bed still sets the spawn point to it (see above).
- The player cannot sleep while a hostile creature is close to the bed (`game-mechanics/MISC.md`, Sleeping).
- When the player sleeps at night, the screen fades to black, then fades back to colour, and it is the next day: the world's time of day has moved on past the night (`WORLD.md`). How long the fade takes is in `game-mechanics/MISC.md` (Sleeping).
- Sleep cannot be interrupted: once the player sleeps, nothing wakes, hurts or stops the player before the fade is over. The fade is all the player sees. The player can still open the in-game menu: the fade stands still while it is open, and a player who quits then has not slept yet.
- The player wakes at dawn. Sleeping only moves the time of day on: crops, furnaces and everything else do not move forward as if the night had passed.
- A player in creative mode can sleep too.

## Other players

With several players, each has their own health, hunger, inventory and spawn point (`MULTIPLAYER.md`).

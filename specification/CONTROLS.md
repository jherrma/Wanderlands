# Controls

This file states the controls of the player and the block highlight, as goals. The keys and buttons named here are goals, not an implementation, and they are the keys a new player starts with; the player can change them in the settings (see Changing the keys). It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `GAME-SPEC.md`, which the operator writes.

## Every platform

- For now, the controls are the same on every platform (`PLATFORMS.md`): the keyboard and the mouse as stated here. Controls for other kinds of input, such as a touch screen or a game controller, come later.

## Movement

- W, A, S and D move the player forwards, left, backwards and right. Space makes the player jump.
- Pressing W twice quickly makes the player run, as long as the hunger bar is not low (`PLAYER.md`, `FOOD-AND-HUNGER.md`).
- In creative mode, pressing space twice quickly starts flying, and pressing it twice quickly again stops flying (`GAME-MODES.md`).
- While flying, space makes the player rise and control makes the player sink.
- The player cannot step up a one-block rise by walking; the player must jump. The exception is stairs, which the player can walk up. Stairs are not yet a block of the MVP list; they are an open question in `BLOCKS.md`.
- Holding shift keeps the player from walking off an edge.
- The player cannot jump over a fence, or over a closed fence gate: their collision is too high (`BLOCKS.md`).
- Control makes the player duck (crouch), except while flying, when it makes the player sink.
- The same input gives the same movement on every platform (`PLATFORMS.md`, `PLAYER.md`).

## Breaking, placing, hitting and using

- The left mouse button breaks the block the player points at (`PLAYER.md`).
- The left mouse button on a creature hits it. Every click is a hit (`TOOLS-AND-WEAPONS.md`).
- The right mouse button places a block against the block the player points at (`PLAYER.md`).
- The right mouse button is also the one action for using things. There is no separate use button. With the right mouse button the player places blocks, eats the food in hand (`FOOD-AND-HUNGER.md`), uses a block such as the workbench, the furnace, the bed or a fence gate (`BLOCKS.md`), applies bonemeal to a sapling or a crop (`ITEMS.md`), casts the line of the fishing rod, anywhere (`ITEMS.md`), and, pointing at a creature, feeds it wheat or wheat seeds, gives a wolf bones, makes a tamed wolf sit, makes a sitting wolf stand up again, or takes a sheep's wool with scissors (`MOBS.md`).
- While the line of the fishing rod is cast, the left mouse button pulls it back in (`ITEMS.md`).

## Inventory and menu

- E opens the inventory. Next to it, a panel lists every item of the game (`ITEMS.md`). In survival mode the list is read-only; in creative mode the player picks items from it into the inventory (`GAME-MODES.md`).
- Q drops an item from the selected hotbar slot (`ITEMS.md`). How many items one press drops is an open question below.
- Escape opens the in-game menu (the pause menu), with Resume, Save, Save and quit, and Settings (`MENUS.md`). Save and quit returns to the main menu.

## Changing the keys

- The player can change the keys in the settings (`MENUS.md`). Each action can be given another key or mouse button.

## Block highlight and crosshair

- The block that the centre of the screen points at, within reach, gets a small black border. The border is drawn only on the faces of the block that the player can see.
- A creature that the centre of the screen points at, within reach, gets the same small highlight, so the player can see which creature a click will reach (`MOBS.md`).
- The centre of the screen shows a small crosshair.

## Open questions

- Which keys change the item in hand?
- How many items does one press of Q drop: one item, or the whole stack, or one item with a way to drop the stack?

## Sources

- Operator decision, 2026-12-09 (controls and block highlight).
- Operator answers, 2026-12-09 (open questions): E opens the inventory with the item list; Q drops an item; Escape opens a menu with Resume, Save and Settings; every left click on a creature hurts it.
- Operator answers, 2026-12-09 (second round): the same controls on every platform for now; double W runs; double space starts and stops flying in creative mode; the keys can be changed in the settings; the pause menu offers Save and quit.
- Operator answers, 2026-12-09 (third round): space rises and control sinks while flying; there is no separate use button, the right mouse button places, feeds, tames, makes a wolf sit and uses things; a creature pointed at is highlighted like a block; the player cannot jump over fences; Save and quit is in the pause menu.
- Operator answers, 2026-12-09 (fourth round): Save and quit returns to the main menu; right-clicking a sitting wolf again makes it stand up; the right mouse button throws the fishing rod into the water and the left mouse button pulls it back in; fence gates exist (opening one with the right mouse button follows from the one use action above).
- Operator answer, 2026-12-09 (fifth round): the fishing rod can be cast anywhere; its hook works only in water.
- Operator answer, 2026-12-09 (sixth round): a closed fence gate cannot be jumped over, like a fence.
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

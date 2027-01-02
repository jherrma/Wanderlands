# Controls

This file states the controls of the player and the block highlight, as goals. The keys and buttons named here are goals, not an implementation, and they are the keys and buttons a new player starts with; the player can change them in the settings (see Changing the keys). It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `game-mechanics/README.md`, which the operator writes.

## Every platform

- The controls are the same on every platform (`PLATFORMS.md`). The keyboard and the mouse are the default. A game controller is supported too, on every platform, with the same layout everywhere (see Controller).
- Controls for a touch screen come later.

## Movement

- W, A, S and D move the player forwards, left, backwards and right. Space makes the player jump.
- In water and in lava, holding space swims the player up for as long as it is held, and holding control makes the player sink faster than sinking by itself (`PLAYER.md`, `FLUIDS.md`).
- Pressing W twice quickly makes the player run, as long as the hunger bar is not low (`PLAYER.md`, `FOOD-AND-HUNGER.md`).
- In creative mode, pressing space twice quickly starts flying, and pressing it twice quickly again stops flying (`GAME-MODES.md`).
- While flying, space makes the player rise and control makes the player sink. Pressing W twice quickly while flying makes the player run in the air, faster than flying (`PLAYER.md`).
- The player cannot step up a one-block rise by walking; the player must jump. The exception is stairs, wooden and stone, which the player can walk up without jumping (`BLOCKS.md`). At the edge of water or lava, a player at the surface who holds space while moving against a block one step above that fluid climbs out onto it.
- Holding shift keeps the player from walking off an edge.
- The player cannot jump over a fence, or over a closed fence gate: their collision is too high (`BLOCKS.md`).
- Control makes the player duck (crouch), except in water and in lava and while flying, when it makes the player sink, and while in a boat or on a horse, when it gets the player off.
- The same input gives the same movement on every platform (`PLATFORMS.md`, `PLAYER.md`).

## Breaking, placing, hitting and using

- The left mouse button breaks the block the player points at (`PLAYER.md`).
- The left mouse button on a creature hits it. Every click is a hit (`TOOLS-AND-WEAPONS.md`).
- The right mouse button places a block against the block the player points at (`PLAYER.md`). When the player points at a usable block (`BLOCKS.md`), the right mouse button uses that block and places nothing, even with a placeable block in hand, and likewise eats nothing with food in hand. To place a block, the player points at another block or face.
- With a potato or a carrot in hand, pointing at tilled dirt where it can be planted, the right mouse button plants it and eats nothing, also when the hunger bar is not full: the block pointed at wins, as a usable block wins over placing. Pointing at anything else, a potato or a carrot is food like any other (`FOOD-AND-HUNGER.md`, Eating). Holding it after one food item has been eaten goes on eating the next item (`FOOD-AND-HUNGER.md`, Eating).
- The right mouse button is also the one action for using things. There is no separate use button. With the right mouse button the player places blocks, eats the food in hand (`FOOD-AND-HUNGER.md`), uses a block such as the workbench, the furnace, the bed or a fence gate (`BLOCKS.md`), tills dirt or a grass block with a hoe (`ITEMS.md`), starts a fire with the lighter (`ITEMS.md`, `FIRE.md`), plants wheat seeds, a potato or a carrot on tilled dirt (`BLOCKS.md`), applies bonemeal to a sapling or a crop (`ITEMS.md`), casts the line of the fishing rod, anywhere (`ITEMS.md`), opens the compass screen with the compass (`WAYPOINTS.md`), and, pointing at a creature, feeds it wheat or wheat seeds, gives a wolf bones, makes a tamed wolf sit, makes a sitting wolf stand up again, or takes a sheep's wool with scissors (`MOBS.md`).
- While the line of the fishing rod is cast, the left mouse button pulls it back in (`ITEMS.md`).

## Inventory and menu

- The keys 1 to 9 each choose one slot of the hotbar to be in hand (`ITEMS.md`). The mouse wheel also changes the slot in hand: it moves the selection to the previous or the next hotbar slot. Turning the wheel up, away from the player, moves the selection to the previous slot, to the left; turning it down moves it to the next slot, to the right. Each step of the wheel moves the selection by one slot. The selection wraps around: from the last slot the next step comes to the first, and from the first the previous step comes to the last. The wheel changes the slot during play while no screen is open; on a screen it is left to that screen. The hotbar is always on screen during play.
- E opens the inventory, except while the death screen is open (`MENUS.md`, The death screen). Next to it, a panel lists every item of the game (`ITEMS.md`). In survival mode the list is read-only; in creative mode the player picks items from it into the inventory (`GAME-MODES.md`). E also closes the inventory screen, and it closes the workbench screen while that is open. Closing a screen with E is like any other close of it: the items left in the crafting grid and on the pointer are treated as `RECIPES.md` and `ITEMS.md` say.
- Q drops one item from the selected hotbar slot (`ITEMS.md`); each press drops one more. Control and Q together drop the whole stack in that slot. The items fall straight down from the player to the ground.
- Q works on every screen: while playing, on the inventory screen and on every other screen. On each of them it drops from the selected hotbar slot (`ITEMS.md`, The inventory screen).
- On the inventory screen and every other screen with slots, the mouse takes items onto the pointer and places them in slots: the left mouse button takes or puts a whole stack, the right mouse button takes half a stack or puts one item, and placing on a slot that holds another item swaps the two (`ITEMS.md`, The inventory screen). The crafting output slot is the exception: a left click on it takes the whole output onto the pointer, and a click of any other mouse button takes the output into the inventory (`RECIPES.md`); nothing can be put into it. A right click outside the screen's panels drops the whole stack on the pointer into the world (`ITEMS.md`, The inventory screen).
- While a chest is open, a left click with shift held moves the stack of the slot from the player's slots into the chest, or from the chest into the player's slots. What does not fit stays in its slot.
- Escape opens the in-game menu (the pause menu), with Resume, Save, Difficulty, Settings and Save and Quit (`MENUS.md`). Save and Quit returns to the main menu. Escape does not open it while the death screen is open. On the compass screen, Escape closes that screen (`WAYPOINTS.md`).
- F3 shows and hides the debug overlay during play (see Debug overlay).
- F11 switches between a window and borderless full screen (`MENUS.md`, Settings).
- Enter opens the message area during play, while no screen is open (`MENUS.md`, Messages). On a menu screen Enter keeps its menu meaning: it presses the selected button, as on the death screen (`MENUS.md`, The death screen); it does not open the message area there. Escape closes the opened message area, and then does not open the in-game menu. Once chat exists, Escape closes it without sending what was typed.

## Controller

- A controller can do everything the keyboard and the mouse can, through the same actions. The sections above name each action by its key or mouse button; the table below gives the controller button for the same action, and the action does the same thing with either.
- The player can switch between the keyboard and mouse and the controller at any time, without changing a setting. Both keep working while the other is in use.
- The buttons are named by their place on the controller: the left and right sticks (each can also be pressed in), the left and right triggers, the left and right bumpers, the four face buttons (bottom, right, left and top), the d-pad, the menu button and the view button.

### Default layout

| Action | Keyboard and mouse | Controller |
|---|---|---|
| Move forwards, left, backwards and right | W, A, S, D | Left stick |
| Look around | Mouse | Right stick |
| Jump; while flying, rise | Space | Bottom face button |
| Duck; while flying, sink | Control | Right face button |
| Run | W twice quickly | Press the left stick in |
| Keep from walking off an edge (held) | Shift | D-pad left |
| Break a block; hit a creature; pull the fishing line back in | Left mouse button | Right trigger |
| Place a block; use | Right mouse button | Left trigger |
| Open or close the inventory; close the workbench screen | E | Top face button opens; on the screens it opens, the right face button closes (see below) |
| Drop one item from the selected hotbar slot | Q | D-pad down |
| Drop the whole stack in the selected hotbar slot | Control and Q | See Open questions (postponed) |
| Choose a hotbar slot | Keys 1 to 9 | See Select the previous and the next hotbar slot |
| Select the previous hotbar slot | Mouse wheel | Left bumper |
| Select the next hotbar slot | Mouse wheel | Right bumper |
| Open the pause menu | Escape | Menu button |
| Open the message area | Enter | View button |
| Close the message area | Escape | View button, or the right face button |
| Show or hide the debug overlay | F3 | See Open questions |
| Switch between window and full screen | F11 | None |
| In menus, dialogs and the on-screen keyboard: confirm | Enter or left mouse button | Bottom face button |
| In menus, dialogs and the on-screen keyboard: cancel, or go back one step | Escape | Right face button |
| With a text field selected: show or hide the on-screen keyboard | None, the keyboard types | Left face button |
| Creative mode: start or stop flying | Space twice quickly | Bottom face button twice quickly |

- The bumpers move the selection one slot per press.
- The left face button shows and hides the on-screen keyboard only while a text field is selected (see On-screen keyboard); on the screens with slots it takes and puts, as below.
- Holding the right trigger keeps breaking blocks and keeps hitting. Holding the left trigger keeps placing blocks and using the item in hand, again and again. Holding the left or right mouse button does the same. The pace of held hits, placing and using is in `game-mechanics/CONTROLLER.md`. A held hit counts as a press at that pace would, with the item's recovery (`TOOLS-AND-WEAPONS.md`). A bucket and a usable block, such as a door or a workbench, react once for each press and not again while the button is held.
- Holding a direction of the d-pad or the left stick in a menu or on a screen with slots keeps the selection moving, at the pace in `game-mechanics/CONTROLLER.md`.
- The left stick walks as fast as it is pushed: half pushed is half the walking speed.
- On the inventory screen and every other screen with slots, the left stick and the d-pad move from slot to slot; a stack that has been taken goes with the selection, so it can be moved to another slot with the d-pad. The bottom face button takes or puts a whole stack and the left face button takes half a stack or puts one item, as the left and right mouse buttons do. The top face button moves the stack of the slot between the backpack and the hotbar. The right face button closes the screen. The bumpers do nothing there. Pressing the right stick in does what shift does with the mouse: it crafts as many as possible on a result slot, takes a full stack from the creative item list and, while a chest is open, moves the stack of the slot between the player's slots and the chest. With a stack taken, the view button drops it; the screen stays open.
- The controller has no button of its own for crafting: crafting is done on the inventory screen and at the workbench.
- The controller neither helps with aiming nor vibrates.
- D-pad up, d-pad right have no action by default.

### On-screen keyboard

origin: original.

- The on-screen keyboard is for typing with a controller. It serves every text field: a world's name when it is made or renamed, the seed, a waypoint's name and every other one.
- It appears while the controller is the input in use, when the player selects a text field and presses the confirm button, and at once when a dialog for naming opens, such as a new waypoint or renaming a world.
- While a text field is selected, the left face button shows the keyboard, and pressing it again hides it. Like the other controller buttons, it can be changed (see Changing the keys).
- The keyboard has three pages: small letters, capital letters, and digits with punctuation. The letters stand in the QWERTY order, without accented letters or umlauts. The punctuation is `. , - _ ' " ( ) & + ! ? : ; / @ # % *`.
- Every page has a space, the comma, the full stop, a key that deletes the character before the caret, **Done** and the two keys that lead to the other pages, and these never change place.
- After one capital letter the keyboard goes back to the small letters. In an empty field it opens on the capital letters, except in a field that takes only digits, such as the seed, where it opens on the digits.
- The left stick and the d-pad move from key to key, and the confirm button presses the highlighted key. The typed text appears in the text field as it is typed, under the same rules as text typed on a keyboard, such as the longest length.
- **Done** and the cancel button close the keyboard only. The text stays, and the screen or dialog stays open.
- A real keyboard keeps working while the on-screen keyboard is shown. Using the keyboard or the mouse hides it.

### Looking and aiming

- The right stick turns the view, as the mouse does. The further the stick is pushed, the faster the view turns, up to the turn speed.
- The turn speed is a setting (`MENUS.md`). Its range and its starting value are data in `game-mechanics/CONTROLLER.md`.
- A stick that is almost at rest counts as at rest, so a stick that does not return exactly to its centre does not move the player or turn the view. How far it may be off centre is data in `game-mechanics/CONTROLLER.md`.
- The crosshair stays at the centre of the screen. The block highlight and the creature highlight work as with the mouse (see Block highlight and crosshair).

## Debug overlay

- During play, pressing F3 shows the debug overlay, and pressing it again hides it. Each press switches it.
- What the overlay shows, and where each line stands, is in `INTERFACE.md` (Debug overlay). The y coordinate is the player's level (`WORLD.md`). The values follow the game as it runs: the frame rate as it changes, and the position as the player moves.
- The overlay lies over the view of the world. It does not pause the game and does not take the mouse or the keys from play.
- Showing or hiding the overlay changes nothing in the world.

## Changing the keys

- The player can change the keys and mouse buttons and the controller buttons in the settings, on one screen (`MENUS.md`; its look: `INTERFACE.md`, Keys and buttons).
- Each action of play and of opening a screen can be given another key or mouse button, except these: looking stays on the mouse, and the pause menu stays on Escape. Each action that has a controller button can be given another controller button; move and look stay on the two sticks.
- The keys and mouse buttons of menus and of the screens with slots are fixed, so that menus always work. Their controller buttons can be changed.
- The d-pad and the left stick always both move the selection in menus and on the screens with slots. No action of those screens can be given a d-pad direction.
- Actions made from another follow it: running follows the key that moves forwards (pressed twice), starting and stopping flight follows jumping (twice), dropping a whole stack follows dropping one item (with Control). Running keeps its own controller button.
- A key or button that another action uses, among the actions that can happen at the same moment, swaps the two, so no two such actions share one. Actions that cannot happen at the same moment, as jumping and confirming in a menu, may share one.
- While an action waits for its new key or button, Escape cancels, and Escape cannot be assigned. The old one also stays after 5 seconds, or at once when something of the other device is pressed.
- The player can set everything back to the defaults at once, after confirming.
- The changes work at once and are kept when the game is restarted. Damaged saved bindings fall back to the defaults and are reported.

## Block highlight and crosshair

- The block that the centre of the screen points at, within the reach for blocks (`PLAYER.md`), gets a light outline along its edges, with a thin dark line just outside it and a faint light wash on its faces; it is light, not green and not black (`INTERFACE.md`, Crosshair and block highlight). The outline is drawn only on the faces of the block that the player can see.
- A block that does not fill its whole square gets the outline around its own shape, not around the square: a torch, grass, flowers, saplings and crops, a wooden door (around its panel), and every other such thing, those added later too. Their shapes are data in `game-mechanics/BLOCKS.md`, Blocks: shapes, and `BLOCKS.md`.
- A block that does not fill its whole square is pointed at only where the line of sight meets the block itself. Past it, what lies behind is pointed at, and a click reaches that.
- A creature that the centre of the screen points at, within the reach for hitting (`PLAYER.md`), gets the same small highlight, so the player can see which creature a click will reach (`MOBS.md`). It lies close around the creature as it is seen, never as a box around it with empty room inside.
- The centre of the screen shows a small crosshair of four short arms around a free centre (`INTERFACE.md`, Crosshair and block highlight).

## Open questions

- With a controller alone, how does the player drop a whole stack?
- Debug overlay: which controller button, if any, shows and hides it? Is it hidden when a world starts, or does it keep its last state? How often does the frame rate shown change, and how is it rounded?

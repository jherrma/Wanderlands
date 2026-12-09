# Menus

This file states how the main menu and the other menus look and behave, as goal states. It covers the screens the player sees before and around play. The menus show the game; they do not change it.

## The main menu

- The main menu shows a live example world in the background. It is a small, fixed piece of terrain with trees, a few blocks and a little water, generated from a fixed seed. It is always the same: every player sees the same example, on every platform, the web build included.
- The example world moves slowly, as if a camera drifts around it. The player cannot move, build or break anything in it.
- The example world is only for looking at. It is never saved, and it does not change the player's own worlds.
- The menu column sits on the left side of the screen, on top of the example world. A soft dark fade behind the column keeps the text readable over any part of the example world.
- The column shows, from top to bottom:
  - the game's name;
  - one line describing the game;
  - the buttons **New world** and **Continue**, and **Quit**;
  - under **Continue**, the name and the time of the last saved world, when one exists. With no saved world, **Continue** is shown but cannot be chosen, and no save line is shown.
- The version number sits in a corner of the screen, small and quiet.
- The selected button is the one with the strongest colour. Hovering and pressing a button give visible feedback.
- The player can move through the buttons with the keyboard as well as with the mouse.

## Submenus

- Every submenu (for example the world list, the new world screen, the settings and the pause menu) has a **solid background**. Nothing of the example world or of the game shows through it.
- A submenu has a clear way back to the menu it came from, and the same key that closes a submenu also goes back one step.
- Moving from the main menu into a submenu does not move or restart the example world. It keeps running behind the menu until play starts.

## The in-game menu

- During play, Escape opens the in-game menu (the pause menu, a submenu) (`CONTROLS.md`). It offers **Resume**, **Save**, **Save and quit** and **Settings**.
- **Resume** closes the menu and returns to play. **Save** saves the world (`WORLD.md`). **Save and quit** saves the world and then leaves it. **Settings** opens the settings submenu.
- The pause menu does not open the world list, for now.

## Settings

- The player can change the world's difficulty in the settings at any time (`DIFFICULTY.md`).
- The player can change the keys in the settings (`CONTROLS.md`).
- The player can set the game to save the world automatically every few minutes, and choose how many (`WORLD.md`). The choices and the starting value are open numbers in `GAME-SPEC.md`.
- The player can turn auto-save off in the settings. With auto-save off, the world is saved only when the player chooses **Save** or **Save and quit**.

## The world list

- The world list shows every saved world with its name and its seed, so the player can share the seed (`WORLD.md`).

## Starting and leaving play

- **New world** opens the new world screen, a submenu. There the player chooses a name and a seed, or leaves the seed random, and then starts the world.
- **Continue** opens the last saved world.
- **Quit** closes the game after a short confirmation, so a click by mistake does not lose the player's place.
- Closing the window works the same way as **Quit**.

## Open questions

- Does the example world show a day and night cycle, or one fixed time of day?
- Which settings, besides the difficulty, the keys and the auto-save, does the settings submenu offer in the MVP? Graphics settings are a proposal (`proposals/GRAPHICS.md`).
- Does **Save and quit** return to the main menu or close the game?
- How does the player reach the world list from the main menu, which shows only **New world**, **Continue** and **Quit**?

## Sources

- Operator decision, 2026-12-09 (the main menu over a live example world, and solid submenus).
- Operator answers, 2026-12-09 (open questions): Escape opens a menu with Resume, Save and Settings; the difficulty can be changed in the settings at any time.
- Operator answers, 2026-12-09 (second round): the example world is always the same; the pause menu offers Save and quit; auto-save every few minutes can be set in the settings; the keys can be changed in the settings; the seed is shown in the world list.
- Operator answers, 2026-12-09 (third round): Save and quit goes into the pause menu; auto-save can be turned off; no world list from the pause menu for now.
- Spec writer's own design; no reference material was read or copied.

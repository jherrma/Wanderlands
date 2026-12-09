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
  - first, the **Continue** button, which continues the last played world. Under it, the name of that world and the time it was last played;
  - when no world has been played yet, or the last played world was deleted, **Continue** is replaced by the **New world** button, and no world line is shown;
  - below that, the **Saved worlds** button, which opens the world list, where the player browses the saved worlds;
  - last, the **Quit** button.
- The version number sits in a corner of the screen, small and quiet.
- The selected button is the one with the strongest colour. Hovering and pressing a button give visible feedback.
- The player can move through the buttons with the keyboard as well as with the mouse.

## Submenus

- Every submenu (for example the world list, the new world screen, the settings and the pause menu) has a **solid background**. Nothing of the example world or of the game shows through it.
- A submenu has a clear way back to the menu it came from, and the same key that closes a submenu also goes back one step.
- Moving from the main menu into a submenu does not move or restart the example world. It keeps running behind the menu until play starts.

## The in-game menu

- During play, Escape opens the in-game menu (the pause menu, a submenu) (`CONTROLS.md`). It offers **Resume**, **Save**, **Save and quit** and **Settings**.
- **Resume** closes the menu and returns to play. **Save** saves the world (`WORLD.md`). **Save and quit** saves the world, leaves it and returns to the main menu. **Settings** opens the settings submenu.
- The pause menu does not open the world list, for now.

## Settings

- The player can change the world's difficulty in the settings at any time (`DIFFICULTY.md`).
- The player can change the keys in the settings (`CONTROLS.md`).
- The player can set the game to save the world automatically every few minutes, and choose how many (`WORLD.md`). The choices and the starting value are open numbers in `GAME-SPEC.md`.
- The player can turn auto-save off in the settings. With auto-save off, the world is saved only when the player chooses **Save** or **Save and quit**.

## The world list

- The world list shows every saved world with its name and its seed, so the player can share the seed (`WORLD.md`).
- The player reaches it from the main menu with **Saved worlds**.
- The player can open a world from the world list. It loads as it was saved (`WORLD.md`).
- The player can rename a world in the world list.
- The player can delete a world in the world list. Deleting a world asks the player to confirm first, so a click by mistake does not lose a world.
- The world list offers **New world**, which opens the new world screen. So while the main menu shows **Continue** instead of **New world**, the player starts a new world from the world list.

## Starting and leaving play

- **New world**, in the main menu or in the world list, opens the new world screen, a submenu. There the player chooses a name and a seed, or leaves the seed random, and then starts the world. The name field starts with a random default name, which the player can keep or change; its form is data in `GAME-SPEC.md` (World names). The name can be changed later (see The world list).
- **Continue** opens the last played world, where the player left it.
- **Save and quit**, in the in-game menu, returns to the main menu (see The in-game menu).
- **Quit** closes the game after a short confirmation, so a click by mistake does not lose the player's place.
- Closing the window works the same way as **Quit**.

## Open questions

- Does the example world show a day and night cycle, or one fixed time of day?
- Which settings, besides the difficulty, the keys and the auto-save, does the settings submenu offer in the MVP? Graphics settings are a proposal (`proposals/GRAPHICS.md`).

## Sources

- Operator decision, 2026-12-09 (the main menu over a live example world, and solid submenus).
- Operator answers, 2026-12-09 (open questions): Escape opens a menu with Resume, Save and Settings; the difficulty can be changed in the settings at any time.
- Operator answers, 2026-12-09 (second round): the example world is always the same; the pause menu offers Save and quit; auto-save every few minutes can be set in the settings; the keys can be changed in the settings; the seed is shown in the world list.
- Operator answers, 2026-12-09 (third round): Save and quit goes into the pause menu; auto-save can be turned off; no world list from the pause menu for now.
- Operator answers, 2026-12-09 (fourth round): Save and quit returns to the main menu; the main menu's first button continues the last played world, and is replaced by a new world button when no world has been played or the last played world was deleted; below it, a button to browse the saved worlds. The label **Saved worlds** is the spec writer's choice.
- Operator answers, 2026-12-09 (fifth round): worlds can be deleted in the world list; while **Continue** is shown, the player opens the world list and creates a new world from there.
- Operator answers, 2026-12-09 (sixth round): a world can be opened from the world list; a saved world can be renamed, and its default name is a random string; deleting a world needs confirmation. That renaming happens in the world list is the spec writer's choice.
- Spec writer's own design; no reference material was read or copied.

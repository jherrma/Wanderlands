# Menus

This file states how the main menu and the other menus look and behave, as goal states. It covers the screens the player sees before and around play. The menus show the game; they do not change it.

## The main menu

- The main menu shows a live example world in the background. It is a small, fixed piece of terrain with trees, a few blocks and a little water, generated from a fixed seed, so every player sees the same example.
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

## Starting and leaving play

- **New world** opens the new world screen, a submenu. There the player chooses a name and a seed, or leaves the seed random, and then starts the world.
- **Continue** opens the last saved world.
- **Quit** closes the game after a short confirmation, so a click by mistake does not lose the player's place.
- Closing the window works the same way as **Quit**.

## Open questions

- Is the example world the same on every platform, including the web build, given that each platform has different speeds? (`PLATFORMS.md`)
- Does the example world show a day and night cycle, or one fixed time of day?
- Which settings does the settings submenu offer in the MVP? Graphics settings are a proposal (`proposals/GRAPHICS.md`).
- Does the pause menu offer **Save and quit**, and does it save automatically?
- Is the seed shown in the world list, or only on the new world screen?

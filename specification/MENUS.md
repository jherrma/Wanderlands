# Menus

This file states how the main menu and the other menus look and behave, as goal states. It covers the screens the player sees before and around play. The menus show the game; they do not change it.

## The main menu

- The main menu shows a drawn scene in the background: blocky hills, trees and water under a sky. It is our own picture, a still one, and covers the whole window at every window shape. It shows the scene by day in the Light scheme and by night in the Dark scheme.
- The menu column sits on the left side of the screen, on top of the scene. It is a frosted glass panel, which keeps the text readable over any part of the scene (`INTERFACE.md`, Main menu).
- The column shows, from top to bottom:
  - the game's name, with no line describing the game under it;
  - first, the **Continue** button, which continues the last played world. Under it, the name of that world and the time it was last played, which is when the player last left it;
  - when no world has been played yet, or the last played world was deleted, **Continue** is replaced by the **New world** button, and no world line is shown;
  - below that, the **Saved worlds** button, which opens the world list, where the player browses the saved worlds;
  - then the **Multiplayer** button, which opens the Multiplayer screen (see Multiplayer);
  - then the **Settings** button, which opens the settings (see Settings);
  - last, the **Quit** button.
- The version number sits in a corner of the screen, small and quiet.
- The main action of a screen is its primary button. How it and the selected button look: `INTERFACE.md`, Controls and their states. Hovering and pressing a button give visible feedback (`INTERFACE.md`, Controls and their states).
- The player can move through the buttons with the keyboard as well as with the mouse.
- The player can use every menu with a controller alone (`CONTROLS.md`). The left stick and the d-pad move the selection from one button or field to the next, the confirm button, the bottom face button, presses the selected button, and the cancel button, the right face button, closes the menu or goes back one step, as the key that closes a submenu does. The selected button always shows which one a confirm will press.

## Multiplayer

- The main menu has a **Multiplayer** button below **Saved worlds**.
- The Multiplayer screen lists the open worlds found on the local network. The list fills and changes by itself while the screen is open, and says so when it finds none.
- Under it, the player can enter a server's address and join it. The game remembers servers the player joined, and the player can remove them.
- The player's username is shown on this screen and can be changed there.
- The whole screen works with a controller, with the on-screen keyboard for text.

### The username setting

- A section **Player** holds the username. It shows that none is set when there is none.

### The in-game menu with other players

- In single player: **Open to network** is added below **Difficulty**. It opens a small screen with the optional password. A password shows as dots while it is typed, here and when joining.
- For a host: it becomes **Players**, which lists the players and offers to close the world to the network.
- For a guest: **Save** and **Difficulty** are not shown, and **Save and Quit** is **Leave**.

## Submenus

- Every submenu shows its frosted glass panel over a backdrop: behind the world list, the new world screen and the settings, the main menu's scene or, during play, the game world is softened all over, so only its colours remain and nothing of it can be read as a shape; behind the pause menu and the difficulty screen the game world stays sharp and is only slightly dimmed (`INTERFACE.md`, Backdrops).
- A submenu has a clear way back to the menu it came from, and the same key that closes a submenu also goes back one step.

## The in-game menu

- During play, Escape opens the in-game menu (the pause menu, a submenu) (`CONTROLS.md`). It offers, from top to bottom, **Resume**, **Save**, **Difficulty**, **Settings** and **Save and Quit**.
- **Resume** closes the menu and returns to play. **Save** saves the world (`WORLD.md`). **Save and Quit** saves the world, leaves it and returns to the main menu. **Settings** opens the settings submenu. **Difficulty** shows the world's difficulty and lets the player choose another of the four levels (`DIFFICULTY.md`). The change takes effect at once, without leaving the world, and it is saved with the world (`WORLD.md`). The pause menu marks the world's current level.
- The pause menu does not open the world list, for now.
- When the game cannot write its data folder, the pause menu shows a red error text at its bottom, so the player knows the world cannot be saved (`WORLD.md`, Saves). The player can still resume and play.

## The death screen

Origin: original.

- When the player dies, a screen shows the text "You died" and the button **Return to the world** (`PLAYER.md`, Death and return).
- When the player's spawn point is a bed that is still there, the screen also shows the button **Return to the world's start**, which returns the player at the world's original spawn point (`PLAYER.md`, Spawn point). If that bed goes while the screen is open, **Return to the world's start** goes too, and **Return to the world** has the focus.
- When the screen opens, **Return to the world** has the focus. The player moves between the buttons with the keyboard or a controller as on other menu screens (see The main menu).
- Pressing a button closes the screen and returns the player to the world. The mouse and Enter press a button. Space does not press it, and a Space held or pressed at the moment of death does not close the screen.
- Escape and E do nothing on the death screen. Only its buttons close it, so the player cannot open the in-game menu or the inventory while dead.
- With a controller, the confirm button presses the selected button. The cancel button does nothing on the death screen, as Escape does not. Only its buttons close it.
- For a short moment after the screen opens, neither a mouse click nor a controller button presses one of its buttons. A click or a press that begins in that moment presses no button of the screen, also when it is let go after the moment. A mouse button or controller button already held when the screen opens presses none either and needs a new press. After that moment they press the buttons as usual. The moment does not hold back Enter, and Space never presses a button. In that moment the screen's buttons look dimmed, and after it they look as usual. With a controller, the player can already move the selection between the buttons in that moment. How long the moment lasts is data in `game-mechanics/INTERFACE.md` (Interface: screens).

## Settings

- The settings panel always fits the window (`INTERFACE.md`, The look). A section with more settings than the panel shows scrolls inside the panel, so every setting can be reached at the smallest window the game allows.
- The settings are split into sections by topic, in this order: **Input**, **Sound**, **Graphics**, **Mods** and **Player**. The names of the sections stand in a row at the top of the settings; the settings show the open section's settings only. They open on the first section, and choosing another section's name opens that section. With the keyboard, left and right move along the names and open the section they move to, so the selected name is always the open one. Down goes from the names to the open section's settings and on to **Back**; up from the first setting goes back to the open section's name.
- **Input** holds the mouse sensitivity, the controller turn speed and the keys and buttons. **Sound** holds the loudness and the music settings (`SOUND.md`, Music). **Graphics** holds the colour scheme, the preset, the window mode, the render resolution, the frame rate limit, vertical sync, the view distance, the field of view, anti-aliasing, shadows, corner shading and the item list, in that order. **Mods** holds the script memory. **Player** holds the username. Settings added later go into the section of their topic.
- The player can choose the colour scheme of the interface, **Light** or **Dark**, in the first row of the **Graphics** section (`INTERFACE.md`, Colour schemes). A change applies at once, to every screen, without leaving the world, and is kept between sessions. The scheme a new player starts with is data in `game-mechanics/INTERFACE.md` (Interface: colour scheme setting).
- **Preset.** The player can choose **Low**, **Medium**, **High** or **Ultra**, which sets every setting that trades quality for speed at once. Each of those settings can still be changed on its own; the preset then shows **Custom**. On the first start the game picks **Low** on integrated graphics and **High** with a separate graphics card; it never picks **Ultra** by itself. What each preset sets is data in `game-mechanics/GRAPHICS.md`.
- **Window mode.** The player can choose a window or borderless full screen, in the settings or with a key (`CONTROLS.md`).
- **Render resolution.** The player can set how finely the world is drawn, as a share of the window's resolution: below the full share the picture is softer and the game faster, above it cleaner and slower. The interface stays sharp at every share.
- **Frame rate limit.** The player can limit how many pictures a second the game draws, or leave it unlimited. In menus, the game draws fewer pictures on its own. A window that loses the focus changes nothing about how often the game draws.
- **Vertical sync** is off for a new player.
- The steps and starting values of these settings are data in `game-mechanics/GRAPHICS.md`.
- The player can set the field of view in the settings: how wide an angle of the world the view shows, measured from the bottom to the top of the picture, in degrees. A wider angle shows more of the world and makes things look smaller and farther away; a narrower angle looks zoomed in. The range and the starting value are data in `game-mechanics/PLAYER.md` (Field of view). A change applies at once, without leaving the world, and is kept between sessions.
- The player can set the mouse sensitivity in the settings: how far the view turns for one movement of the mouse. A higher sensitivity turns the view further for the same movement, in proportion; the lowest still turns it. A new player starts at the turn the view had before the setting existed. A change applies at once, without leaving the world. The range and the starting value are open (see Open questions).
- The player can change the world's difficulty at any time in the in-game menu (see The in-game menu; `DIFFICULTY.md`). The settings do not hold it.
- The player can change the keys and the controller buttons in the settings, on one screen (`CONTROLS.md`).
- The player can set how fast the right stick of a controller turns the view (`CONTROLS.md`). The range and the starting value are data in `game-mechanics/CONTROLLER.md`.
- The player can set the game to save the world automatically every few minutes, and choose how many (`WORLD.md`). The choices and the starting value are data in `game-mechanics/SAVING.md`.
- The player can set the view distance in the settings: how far from the player the world is shown. It is a performance setting, and the only distance the player sets: the settings show one distance slider. The choices and the starting value are in `game-mechanics/WORLD.md` (Simulation distance).
- The simulation distance, how far from the player the world keeps working while the player is away, as a burning furnace does (`BLOCKS.md`), is not a setting of its own in the game: it follows the view distance (`game-mechanics/WORLD.md`, Simulation distance).
- The player can turn corner shading on and off in the settings: the soft darkening of face corners where blocks meet (`WORLD.md`, Shading of blocks). It is on for a new player. A change applies at once, without leaving the world.
- The player can turn the item list beside the inventory (`ITEMS.md`, The item list) on and off in the settings. It is on for a new player. A change applies at once.
- Graphics settings that trade quality for speed have a switch, on or off, and a ladder of three steps: **Low**, **Medium** and **High**. Each step looks better than the one below and costs the graphics chip more. Off draws the setting's lowest behaviour, nothing; on draws the chosen step. Turning a setting off keeps its step, so turning it on again draws the step last chosen. Each setting is switched and set on its own, without changing any other setting, so a player on a weak machine can turn one setting off or lower it and keep another. The row shows **Off** while the setting is off and its step while it is on, a switch with the three steps, the chosen step on its thumb, and a toggle for on and off; while the setting is off, the switch of steps is dimmed and keeps its step (`INTERFACE.md`, Settings). Choosing the toggle turns the setting on or off; choosing a step chooses that step; with the keyboard, left and right step it down and up. The switch and the step are both kept in the settings. The defaults suit a machine with integrated graphics. A change applies at once, without leaving the world.
- The player can set the shadows in the settings: blocks then shade the land behind them from the sun and the moon (`WORLD.md`, Day and night). Off draws no shadows; higher steps draw sharper shadows that reach farther from the player. They are off for a new player, at **Low**. What each step draws is data in `game-mechanics/LIGHT.md` (Shadow quality).
- The player can set the anti-aliasing in the settings: how the jagged edges of blocks are smoothed. Off smooths nothing; **Low** is a light smoothing of the finished picture, cheap on any machine; **Medium** is a sharper smoothing that also smooths the edges of leaves and plants; **High** draws every edge with several samples, the smoothest and the costliest. A new player starts with it on, at **Low**. Smoothing never blurs the block look away from its pixel style (`proposals/GRAPHICS.md`, Rules for every setting).
- The player can set the **Loudness** of all sounds in the settings, from silent to full (`SOUND.md`). The range and the starting value are data in `game-mechanics/SOUND.md` (Loudness setting). A change applies at once, without leaving the world.
- The player can turn auto-save off in the settings. With auto-save off, the world is saved only when the player chooses **Save** or **Save and Quit**.
- The player can set the script memory in the settings: how much memory all scripts may use together, those of the base game and of every mod added up, not each script on its own. origin: original. The setting shows the recommended minimum. The player may choose less than the recommended minimum, and the setting then warns that scripts may be stopped. The largest choice always stays safely below the memory of the player's computer, so scripts can never use up the computer's memory and take it down. The choices, the recommended minimum, the starting value and the largest choice are data in `game-mechanics/MISC.md` (Script memory). A change applies at once: the memory the scripts may use is the new value as soon as the player has set it.
- When the scripts together would use more than the script memory, the game stops the script that asked for more memory and goes on; it never crashes. The player sees a message that names the mod the stopped script belongs to, or the base game, and says that the script was stopped because the scripts ran out of script memory and that the script memory setting can raise the limit. What that mod adds is not used; the other mods and the base game are not affected.

## The world list

- The world list shows every saved world with its name, its seed, so the player can share the seed, and its version (`WORLD.md`, Saves).
- The world list shows, for every saved world, a label with the date and time the world was last saved. The label reads "Last saved:" followed by the date as year-month-day and the time on a 24-hour clock without seconds, in the player's time zone, whatever the language. The time is that of the world's file, so a world copied to another computer shows when it arrived there. When the time is not known, the label reads "Last saved: unknown" and the world is listed after all others.
- The world list orders the saved worlds by the date they were last saved, the most recently saved first.
- The player reaches it from the main menu with **Saved worlds**.
- The player can open a world from the world list. It loads as it was saved (`WORLD.md`).
- The player can rename a world in the world list. With a controller, the name is typed on the on-screen keyboard (`CONTROLS.md`, On-screen keyboard).
- The player can delete a world in the world list. Deleting a world asks the player to confirm first, so a click by mistake does not lose a world.
- The world list offers **New world**, which opens the new world screen. So while the main menu shows **Continue** instead of **New world**, the player starts a new world from the world list.

## Messages

- The game has a message area in the world, where text messages appear as lines the player can read. It is the one area for messages and chat. In single player it shows messages from the game itself, such as a stopped script, a bed that became the player's spawn point, or a bed that is gone when the player returns after death (`PLAYER.md`, Spawn point). Chat between players in multiplayer is a later feature that uses the same area, so the area can also show chat lines. How it looks is in `INTERFACE.md` (Message area).
- A message stays readable for 8 seconds and then fades away over 1 second. The player opens the area with the Enter key (`CONTROLS.md`) to read the older messages of the current session; the area keeps the last 100 messages. Status: open, starting values.
- Playing is not blocked by a message, and a message never covers the controls the player needs.
- When a script is stopped, for example because it went over the script memory (see Settings) or because a mod fails, a message appears in the area. It names the mod the script belongs to, or says it is the base game, says what happened (out of memory, out of time or an error) and says that the rest of the game keeps running.
- A message from before a world is open, for example from a script stopped while the game starts, is shown in the area as soon as a world is opened. The main menu shows no messages.

## Starting and leaving play

- **New world**, in the main menu or in the world list, opens the new world screen, a submenu. There the player chooses a name, a seed (or leaves the seed random), the game mode (`GAME-MODES.md`) and the difficulty (`DIFFICULTY.md`), and then starts the world with **Start**. The name field starts with a random default name, which the player can keep or change; its form is data in `game-mechanics/MISC.md` (World names). The name can be changed later (see The world list). The game mode and the difficulty start on the choices in `game-mechanics/MISC.md` (New world: starting choices), which the player can keep or change. The world is made in the mode and at the difficulty shown when the player starts it.
- **Continue** opens the last played world, where the player left it.
- **Save and Quit**, in the in-game menu, returns to the main menu (see The in-game menu).
- **Quit** closes the game after a short confirmation, so a click by mistake does not lose the player's place.
- Closing the window works the same way as **Quit**. While a world is open, closing the window instead closes the game at once, without saving.
- A save the player has already started finishes first: closing the window while it runs closes the game once the world is saved.

## Debug world generation

Origin: original. A tool for tuning world generation. It exists only in debug builds; a release build does not show it or offer it in any way.

- In a debug build the main menu's column shows one more button, **Debug Worldgeneration**, at the bottom, under **Quit**. The keyboard reaches it like the other buttons.
- **Debug Worldgeneration** makes a new world with a random seed, in creative mode, and starts play in it at once, without the new world screen.
- In this world the player flies from the first moment, and keeps flying: space rises, control sinks, and the movement keys move the player through the air at the flying speed (`PLAYER.md`, `GAME-MODES.md`).
- G opens and closes a side panel at the right edge of the screen. While it is open, the mouse pointer is free and the player does not move or look around; the world keeps running.
- The panel has one slider for each input of world generation: the sea level, the height of the land, the height of hills and mountains, the size of biomes, how many trees grow, and how many caves are carved. Each slider shows its name and its value. The value is a level or a count of blocks, or a share of the game spec's own value. Each slider starts on the game spec's own value.
- A slider can be dragged or clicked with the mouse. With the keyboard, the up and down keys choose a slider and the left and right keys move its value one step.
- When a value changes, the whole world is made again with the new values: the chunks that were already made are made again, and every chunk made later uses the new values too. Changes made to the world before are lost. A player who would end up inside the new land is lifted on top of it.
- **Reset** sets every slider back to the game spec's value, and the world is made again.
- This world is never saved. **Save and Quit** in the in-game menu returns to the main menu without saving it, and it does not appear in the world list.

## Open questions

- What range, steps and starting value does the mouse sensitivity have? They are to become data in the game spec (issue #653).
- Which settings, besides the keys and controller buttons, the controller turn speed, the auto-save and the view distance, does the settings submenu offer in the MVP? Graphics settings are a proposal (`proposals/GRAPHICS.md`).
- Script memory: are the choices, the recommended minimum, the starting value and the rule for the largest choice in `game-mechanics/MISC.md` (Script memory) right? Does the setting belong in a section **Mods** of its own? Where does the player see the message about a stopped script: on the main menu, in the world, or both?

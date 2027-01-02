# Interface

This file states how the interface looks, as goal states: the two colour schemes, the frosted glass, the controls and their states, the slots, the hotbar and the status bars, the screens with slots, the menus' layout, the message area, the debug overlay, the crosshair, the block highlight and the icons. origin: original. What each menu offers and does is in `MENUS.md`; the keys are in `CONTROLS.md`. Every colour, size, opacity and blur is data in `game-mechanics/INTERFACE.md`; the headings named below in brackets are its sections.

## The look

- Every panel, button, slot row, status bar and small sheet of text looks like a sheet of frosted glass: what lies behind it shows through only as soft, blurred colour, never as sharp detail or a shape that can be read. The panels are mostly opaque (Interface: colour schemes, Interface: glass).
- A glass sheet has a thin light edge that is brighter at its top than at its bottom, and a soft shadow below it, so it seems to float a little above what lies behind it.
- Corners are rounded. Panels have the largest corners, inner cards smaller ones, buttons, fields and slots smaller still (Interface: shapes).
- One accent colour, a saturated dark green, marks the main action of a screen, the selected hotbar slot, the result slot of a crafting grid, the filled part of a slider, switched-on toggles and checkboxes, the chosen side of a switch, and the keyboard or controller focus.
- Text stays readable over any world scene, by day and by night, in both colour schemes (Interface: contrast).
- All interface text uses one proportional typeface, in the sizes and weights of Interface: text. The debug overlay uses a fixed-width typeface.
- Every size of the interface grows and shrinks together with the interface's scale (Interface: units).
- Every panel fits fully inside the window, down to the smallest window the game allows (`game-mechanics/MISC.md`, Window). Where a panel would be larger than the window, the panel is drawn smaller until it fits; the panel itself never scrolls and is never cut off. Panels that stand side by side are fitted together as one.
- The hotbar and its bars at the bottom of the screen are the same size at every time they show: a screen that is drawn smaller to fit leaves them as they are.
- No screen shows a line that says which keys choose, confirm, go back or close: not the main menu, the submenus, the screens with slots or the message area.

## Colour schemes

- The interface has two colour schemes, **Light** and **Dark**. Light has light glass and dark text; Dark has dark, green-black glass and light text. Both use the same dark green accent family and the same layout (Interface: colour schemes).
- The player chooses the scheme in the settings: it is the first row of the Graphics section, a switch with the two sides Light and Dark (`MENUS.md`, Settings). The current scheme is the side on the green thumb.
- Choosing the other side changes every screen at once, the screen the player is on included, without leaving the world. The choice is kept between sessions.
- A new player starts with the scheme named in Interface: colour scheme setting.
- The scheme is the player's choice only; it does not follow the time of day.

## Controls and their states

Every control has the states normal, hover, pressed, focused and disabled, unless a line below says otherwise. Focused means that the keyboard or the controller would act on it: it shows the focus ring around the control, in the accent's ring colour, as well as its other state. Disabled controls are dimmed and do not react (Interface: shapes).

- **Selected button**: the focused button is filled entirely with the accent colour, with a white label and a soft green glow, inside its focus ring. Hover is lighter, pressed is darker and moves down a little, without the glow.
- **Button**: every button that is not selected is glass with a label in the text colour. Hover is brighter glass, pressed is dimmer glass and moves down a little. A **secondary button** is any button that is not the primary one.
- **Primary button**: the main action of a screen. It is selected when the screen opens, unless a screen below names another button or row. A screen has at most one.
- **Danger button**: filled as the selected button is, but in the danger colour, also while not selected. Used only for the final step of deleting a world. **Danger text**, in the danger colour, marks the Delete label of a world list row and the error lines of the pause menu.
- **Slider**: a thin track, filled from the left in the accent colour up to a white knob with a green edge; the value is written beside it. While it is focused or dragged, a ring shows around the knob.
- **Toggle**: a track with a knob. Off: grey track, knob at the left. On: green track, knob at the right.
- **Checkbox**: off is an empty glass box; on is a green box with a white tick.
- **Text field**: empty, it shows a hint in the secondary text colour. Focused, it has a green edge, the focus ring and a green text caret.
- **Switch** (two or more choices, such as the colour scheme, game mode, difficulty, a quality step, the settings sections): a recessed glass track holding the choices side by side. The chosen one sits on a sliding thumb in the accent colour with a white label. Hovering an unchosen choice gives it brighter glass. Focused, the ring is around the whole track. While the setting it belongs to is switched off, the switch is dimmed and keeps its choice.
- **List row** (a saved world, a difficulty level): an inner card. The selected or current row has brighter glass and a ring in the focus colour.
- **Scrollbar**: a narrow rounded track at the right of a scrolling area, with a thumb. It shows whenever the area holds more than fits.
- **Warning box**: a box tinted in the warning colour, with a small warning mark, one bold line and one hint line.
- **Dialog**: a small glass panel in the middle of the screen, over the screen it came from, which is dimmed.

- **On-screen keyboard** (`CONTROLS.md`, On-screen keyboard): a glass panel along the bottom of the screen, above everything else, with its keys in rows. The highlighted key is filled green inside the focus ring, like a selected button; the other keys, **Done** included, are glass. The text field being typed in keeps its green edge and caret, without the ring. No line or badge names a controller button. In a small window the keyboard keeps its size and covers the lower part of a panel until it closes. The text field being typed in stays visible above it; where needed, its panel or dialog moves up. It comes and goes with a short, fast, snappy movement: it slides up from the bottom edge when shown and back down when hidden, and what moves up to make room moves with it (Interface: motion). It takes input from the moment it starts to appear.

## Backdrops

- **Main menu**: the drawn scene (`MENUS.md`, The main menu) lies behind the menu column, sharp.
- **Submenus** (the world list, the new world screen, the settings): the scene behind them, the main menu's scene or, during play, the game world, is softened all over under a veil, so only its colours remain and nothing behind the panel can be read as a shape (Interface: glass, Interface: colour schemes).
- **Pause menu, difficulty screen, death screen**: the game world stays sharp behind them and is only slightly dimmed. The death screen lays a dark red wash over it.
- **Inventory, workbench and every other screen with slots**: the world behind is slightly dimmed (Dark) or slightly lightened (Light), so the panel stands out.

## Slots

- A slot is a small recessed glass square (Interface: shapes).
- A filled slot shows its item's picture in the middle and, for a stack of more than one, the count on a small plate at its bottom right. A single item shows no count.
- Hovered, a slot has brighter glass. The result slot of a crafting grid has a green ring, also while hovered.
- An empty equipment slot shows a faint outline of what belongs in it: head, body, legs or feet. Until armour exists (`proposals/ARMOUR.md`), the equipment slots are shown empty and greyed, and nothing can be put into them.

## Item tooltip

- On any screen with slots (the inventory, the workbench, the furnace and every later one), resting the pointer on a slot that holds an item shows a small glass tooltip with that item's name. An empty slot shows none.
- The tooltip shows the item's name and nothing else: one line, no count, no other detail.
- It follows the pointer, just below and to the right of its tip. Where that would push it past the right or bottom edge of the screen, it moves to the left of or above the pointer, so it is always fully inside the screen. It may reach outside the panel and lies above everything else on the screen (Interface: tooltip).
- It disappears as soon as the pointer leaves the slot, the item leaves the slot or the screen closes. It does not show while the pointer carries a stack.
- The tooltip is the only place where a screen with slots names an item: no label under a result slot names it.
- During play, outside the screens, no item name is shown, also not for the selected hotbar slot, neither all the time nor after a change of slot.

## Carried stack

- While the player carries a stack on the pointer on a screen with slots (`ITEMS.md`, The inventory screen), its item picture hangs centred on the pointer, with its count plate at the lower right and a soft shadow below it. The slot it came from shows as it now is: empty, when the whole stack was taken.

## Hotbar and status bars

- The hotbar is one glass sheet holding all its slots, centred at the bottom of the screen (Interface: HUD). No slot shows a number.
- While the inventory, the workbench, the furnace or another screen with slots is open, the hotbar is the lowest row inside its panel (see Screens with slots), and neither the hotbar nor its bars show at the bottom of the screen.
- The selected slot has a thick green ring with a soft green glow.
- The hotbar shows no name plate for the selected item.
- Directly above the hotbar, together as wide as it, sit the health bar at the left and the hunger bar at the right (`PLAYER.md`, Health and Hunger). The air bar appears above the hunger bar, and only while air is not full (`PLAYER.md`, Air).
- Each status bar is a small rounded glass sheet with its icon at the left, a row of segments in its colour (how many: `PLAYER.md`, Health, Hunger and Air; `game-mechanics/INTERFACE.md`, Interface: HUD) (health red, hunger orange, air blue), which fills the rest of the sheet. No status bar shows a number. Segments that are not filled show in the empty segment colour (Interface: colour schemes).

## Compass screen

- A panel titled "Waypoints" (`WAYPOINTS.md`). Each waypoint is a list row with its name; at the right of every row stand **Track** and **Delete**, Delete in danger text. The tracked row has the ring, and its button reads **Stop tracking**. A scrollbar shows when there are more waypoints than fit.
- Below the rows: **Close** at the left, **New waypoint** as the primary button at the right.
- New waypoint opens a dialog with a text field, **Name**, focused at first, then **Cancel** and **Add** (primary). Delete opens a dialog that asks "Delete" followed by the waypoint's name and a question mark, with **Keep it** (secondary, focused at first) and **Delete** (danger).
- The world behind is dimmed or lightened as behind the screens with slots.

## Screens with slots

- The screen of a block, such as a chest, a furnace or a workbench, closes when its player gets out of reach of that block. This holds for every player, also when playing alone.
- The inventory, the workbench and the furnace are one panel: the same size, in the same place (Interface: screens), so that the parts they share stay where they are when the player goes from one to another. Only the inventory stands further to the left, because it is centred together with the item list beside it.
- Each holds, from the top: its title; a top row whose three parts are equally high; below it the **Backpack**, the grid of further slots (its size: `game-mechanics/MISC.md`, Stacking and inventory), across the whole inner width; and lowest the hotbar.
- Top row: at the left the **Character** preview, the player's figure in a frosted well; next to it the four equipment slots as one upright column (head, body, legs, feet from top to bottom); then, filling the rest of the row, one inner card that differs from screen to screen.
- The hotbar row is set apart from the backpack by a small gap. It has no label and no numbers, its slots are plain slots of the panel, and the selected slot keeps its accent ring.
- Every screen with slots has the same width, the same slots, labels, tooltip and carried stack, and the backpack and hotbar as its lowest rows. All these screens end at the same bottom edge, the one the large chest has when it stands centred, so these rows stay where they are when the player goes from one screen to another.

## Inventory screen

- The panel is titled "Inventory". Its card is **Quick crafting**: the small crafting grid (`RECIPES.md`; its size: `game-mechanics/RECIPES.md`, Recipes: grids), an arrow pointing right and the result slot, centred in the card as one group.
- No label stands under the result slot.
- At the right of the panel's title stands the button **Show waypoints**, which switches the waypoint markers on and off (`WAYPOINTS.md`, Waypoints in the HUD) and shows which of the two it is. A controller reaches it like a slot.
- The item list (`ITEMS.md`, The item list) is a second glass panel titled "Items", to the right of the inventory panel, as high as it; the two are centred together. From the top: the search field, its hint "Search", then the list as a grid of slots, four to a row, one entry to a slot, showing its item picture only. A name shows only in the item tooltip. The list scrolls, with a scrollbar. In creative mode the slot under the pointer is highlighted. No other screen shows the list.

## Chest screens

- The panel is titled "Chest" or "Large chest". Above the Backpack stand the chest's slots in rows as wide as the backpack's (`BLOCKS.md`, Chest; their number: `game-mechanics/BLOCKS.md`), with no label of their own. It has no character preview, equipment slots or card.

## Workbench screen

- The panel is titled "Workbench". Its card is **Crafting**: the workbench's larger grid, an arrow pointing right and the larger result slot under the label "Result".
- The workbench screen has no quick crafting grid; that grid is only in the inventory.
- No label stands under the result slot.

## Furnace screen

- The panel is titled "Furnace". Its card is **Smelting**: the input slot, labelled "Input", above the fuel slot, labelled "Fuel", with a small flame between them; then an arrow pointing right and, where the workbench has it, the larger result slot under the label "Result".
- The flame shows while the furnace burns, and the arrow fills in the accent colour as the piece being smelted progresses.

## Main menu

- The menu column (`MENUS.md`, The main menu) is a glass column at the left of the screen, over the scene. It is only as tall as what it holds needs and stands centred from top to bottom. From the top: the game's name; the **Continue** button as the primary button, with under it the name of the last played world and "Last played:" with the date and time; then **Saved worlds**, **Settings** and **Quit** as secondary buttons, all of the same width (Interface: screens).
- When **New world** takes the place of **Continue**, it is the primary button, and no world line shows.
- No line under the game's name describes the game.
- The version number is small and white, in the bottom right corner of the screen.
- At first the primary button has the focus.

## World list

- A panel titled "Saved worlds". Each saved world is a list row: its name, then its seed and its version, then its "Last saved:" label (`MENUS.md`, The world list). At the right of every row stand two round buttons without a label: **Rename** with a pencil and **Delete** with a trash can, the trash can in the danger colour. The selected row also has the ring and, before them, a round primary **Play** button with a play triangle.
- A scrollbar shows at the right when there are more worlds than fit.
- Below the rows: **Back** at the left, **New world** as the primary button at the right.

## Rename dialog

- **Rename** opens a dialog over the dimmed world list, titled "Rename world": the world's name in a field, then two buttons of the same width, **Cancel** (secondary) and **Save**.

## Delete confirmation

- A dialog over the dimmed world list asks "Delete" followed by the world's name and a question mark, and says in one line that the world will be gone for good. Two buttons of the same width: **Keep it** (secondary, focused at first) and **Delete** (danger).

## New world screen

- A panel titled "New world": **Name** (a text field, focused at first, holding the default name), **Seed** (a text field whose hint says that empty means a random seed), **Game mode** (a switch: Survival, Creative), **Difficulty** (a switch: Peaceful, Easy, Medium, Hard), then **Back** and **Start** (primary).

## Settings

- A panel titled "Settings". Under the title, the section names, Input, Sound, Graphics and Mods, stand in one switch row (`MENUS.md`, Settings).
- Each setting is one row: its name and, where useful, a hint line at the left, its control at the right, a hairline under it.
- Input: mouse sensitivity, a slider with its value. Sound: the loudness, a slider with its value. Graphics, from the top: colour scheme (the Light and Dark switch), preset (a Low, Medium, High, Ultra switch that reads "Custom" after a change), window mode (a Window and Full screen switch), render resolution (a slider with its value), frame rate limit (a slider with its value), vertical sync (a toggle), view distance (a slider with its value), field of view (a slider with its value), anti-aliasing and shadows (each a Low, Medium, High switch and a toggle; while the toggle is off, the switch is dimmed and keeps its step, and the row's hint line reads "Off"), corner shading (a toggle).
- Mods: the script memory, a slider with one stop for each choice, labelled with its value in MiB, the chosen value at the right, the recommended minimum named below and its stop marked in the accent colour. While the choice is below the recommended minimum, a warning box says that scripts may be stopped.
- A section taller than the panel scrolls, with a scrollbar at the right; a row cut off at the edge of the scrolling area is cut off there, not squeezed.
- **Back** stands at the bottom left.
- The settings that have no picture of their own yet, the keys and the controller buttons, the controller turn speed and the auto-save, use the same rows, sliders, switches, toggles and buttons as the settings above.

## Keys and buttons

- The last row of the Input section is "Keys and buttons", with a hint line and the button **Change**. It opens a screen of its own; **Back** leads to the Input section with **Change** selected.
- The panel is the settings panel, in the same place. Its first line names the two columns, "Keyboard and mouse" and "Controller", and stays while the list scrolls. **Back** is at the bottom left and **Reset to defaults** at the bottom right.
- The list has the groups Moving, Blocks and items, Hotbar, Screens, In menus and On screens with slots, one action to a row.
- A binding that can be changed is a button with a small picture and the name of the key or button; left and right change the column, up and down the row. A fixed one is no button: secondary text with a small lock, and the selection passes over it. A dash means the action has nothing on that side.
- Controller buttons are named and drawn by their place on the controller, in our own pictures.
- A binding waiting for a new key or button is a field with a green edge and the focus ring, reading "Press a key" or "Press a button", counting down with a number and a thin line.
- **Reset to defaults** asks first, in a dialog like the delete dialog, with **Keep mine**, selected at first, and **Reset**.


## Pause menu

- A panel titled "Paused" with five buttons of the same width, in this order: **Resume** (primary, focused at first), **Save**, **Difficulty**, **Settings**, **Save and quit** (`MENUS.md`, The in-game menu). The label of Difficulty also names the world's current level, as in "Difficulty: Medium".
- When the data folder cannot be written, two centred lines of danger text under the buttons say that the data folder cannot be written and that the world cannot be saved. The buttons stay usable.

## Difficulty screen

- A panel titled "Difficulty", with one hint line and the four levels as list rows, each with a round mark at the left. The world's current level has the ring and a filled green mark with a white dot. **Back** below.

## Death screen

- A panel with "You died" and the primary button **Return to the world**, with the focus ring. When the screen offers **Return to the world's start**, that button lies below it (`MENUS.md`, The death screen).

## Message area

- The message area (`MENUS.md`, Messages) lies at the lower left of the screen and ends left of the hotbar and the status bars (Interface: HUD).
- Each message is its own small glass sheet with its text wrapped to the area's width, the newest at the bottom. A message about to disappear fades out.
- Opened (`CONTROLS.md`), the area becomes one glass panel in the same place, titled "Messages", that lists the messages of the session, the oldest at the top, each with the time it arrived at its left, on a 24-hour clock without seconds, and a hairline between messages. It scrolls, with a scrollbar.

## Debug overlay

- The debug overlay (`CONTROLS.md`, Debug overlay) shows its lines in the top left and top right corners of the screen, directly over the world with no sheet or other background behind them, in the fixed-width typeface (Interface: HUD). The text is large and bold, easy to read from the usual distance on a large, finely resolved screen. It is light with a dark edge around each letter, the same in both colour schemes, so it reads over bright and over dark ground.
- The left corner holds, one line each and in this order: the game's name and version; the frame rate in frames per second; the player's position as its x, y and z coordinates to one decimal place; the block the player is in, as whole coordinates; the chunk the player is in, as its two numbers; the direction the player faces, as north, east, south or west; the biome at the player; and the light level at the player.
- The right corner holds, one line each and in this order: the world's seed; the view distance in chunks; the number of chunks drawn; the game ticks per second; and the script memory used, of the script memory limit.

## Crosshair and block highlight

- The crosshair is four short white arms around a free centre, with a soft dark halo, so it shows on bright and on dark ground.
- The block highlight (`CONTROLS.md`, Block highlight and crosshair) is a light outline along the edges of the block the player points at, with a thin dark line just outside it and a faint light wash on its faces. It is light, not the accent green. Its lines keep the same width on screen, however far away the block is.

## Icons

- Every icon of the interface, item pictures, status icons, equipment outlines and marks, is drawn in one style: flat areas of colour with a few square-cornered marks and slightly rounded outer corners, no outlines, no gradients, no noise.
- An item that is a block shows one face of its block, flat, in the colours and marks of that block's texture, so the block in the world and its icon read as the same thing (`game-mechanics/ART-STYLE.md`, Block textures: look). Each block's icon and its texture are drawn from one shared source, so a change to one changes the other.
- Every existing icon is redrawn in this style.
- Icon sizes are in Interface: icons.
- The wear of a tool or sword is shown in every slot by a level bar along the bottom, below the picture of the item, with clear room to the picture and to the edges of the slot. No part of it is cut off.

## Open questions

- None at present.

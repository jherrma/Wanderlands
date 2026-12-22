# Interface redesign: frosted glass, light and dark

Status: mockup notes, not a spec. Origin of the look: original. Every shape, icon and
background in the mockups was drawn for them from plain rectangles, ellipses and polygons.
The goal states are in `specification/INTERFACE.md` and the values in
`game-mechanics/INTERFACE.md`; where these notes or the drawings differ from them, the spec wins.

## Decisions after review (the drawings were not redrawn for these, except where noted)

- The inventory and the workbench show no label about how to close them. The drawings show
  this.
- No label stands under the result slot of the inventory's quick crafting. As on the
  workbench, the item's name shows only in the tooltip. The drawings show this.
- The inventory and the workbench have no hotbar row of their own and no "Hotbar" label: the
  hotbar of play stays at the bottom of the screen with the health and hunger bars above it,
  and the panel is centred in the room above them. The drawings show this. The operator has
  since changed this: see Hotbar in the menu, which is drawn but not approved yet.
- The main menu has no line describing the game: the drawn tagline is not wanted.
- No screen shows a line about which keys to press. The drawings show this: the lines at the
  foot of the main menu, on the submenus and on the opened message area are removed.
- The inventory has the layout and the size of the workbench: the top row with the character,
  the equipment column and the quick crafting card, the backpack below. The drawings show
  this.
- All menus are one family (see One family of panels). The drawings show the rules listed
  there as drawn; the points listed as open are not drawn.
- No status bar shows a number; the segments fill the bar. The drawings show this.
- The message area is the chat and message area; Enter opens it, Escape closes it.
- A new player starts with the light scheme; the scheme does not follow the time of day.
- Equipment slots are empty and greyed until armour exists.
- The interface is drawn smaller where a panel would not fit the window.
- The block highlight keeps its line width on screen at every distance.
- The debug overlay holds position, direction and world information at the left, performance
  numbers at the right.
- Interface text uses the typeface of the mockups; the debug overlay uses the fixed-width one.

## What the player sees

- Every panel, button, slot row and status bar looks like a sheet of frosted glass: the world
  behind it stays visible as soft blurred colour, never as sharp detail.
- A glass sheet has a thin light edge that is brighter at the top than at the bottom, and a
  soft shadow below it, so it seems to float a little above the world.
- There are two colour schemes, light and dark. The player picks one; every screen follows it.
- One accent colour, a saturated dark green, marks the main action of a screen, the selected
  hotbar slot, the result slot of a crafting grid, filled sliders, switched-on toggles and
  checkboxes, and the keyboard or controller focus.
- Text stays readable over any world scene, day or night, in both schemes.
- When a menu screen is open (inventory, workbench), the world behind is slightly dimmed
  (dark scheme) or slightly lightened (light scheme) so that the panel stands out.

## Palette

| Role | Light scheme | Dark scheme |
|---|---|---|
| Accent (primary button, fills) | `#0B7A3B` | `#0D8540` |
| Accent, hover | `#0E8F46` | `#11994A` |
| Accent, pressed | `#075C2C` | `#0A6A33` |
| Focus ring, selected-slot ring, caret | `#0B7A3B` | `#3DDC84` |
| Text on accent | `#FFFFFF` | `#FFFFFF` |
| Panel tint | white `#FFFFFF` at 78 % | green-black `#0E1512` at 80 % |
| Panel edge highlight (top to bottom) | white 90 % to white 30 % | white 20 % to white 6 % |
| Panel shadow | `#0B2A1A` at 22 %, 12 down, 32 soft | black at 45 %, 12 down, 32 soft |
| Inner card tint (crafting area, quick crafting) | white at 35 % | white at 6 % |
| Slot tint | white at 45 % | black at 38 % |
| Slot edge | `#0B2A1A` at 14 % | white at 12 % |
| Slot inner shadow | `#0B2A1A` at 12 %, 2 down, 4 soft | black at 35 %, 2 down, 4 soft |
| Secondary button tint: normal / hover / pressed | white 45 % / white 65 % / `#DDE7E1` 65 % | white 10 % / white 18 % / black 30 % |
| Secondary button edge | white at 80 % | white at 20 % |
| Slider and toggle track (off part) | `#0B2A1A` at 18 % | white at 15 % |
| Primary text | `#10201A` | `#F2F7F4` |
| Secondary text (labels, hints) | `#45534C` | `#A9B8B0` |
| Disabled text | primary text at 40 % | primary text at 40 % |
| Stack count plate | white at 70 %, text `#10201A` | `#0E1512` at 70 %, text `#F2F7F4` |
| Screen dim behind an open menu | white at 12 % | black at 25 % |
| Health | `#D2343F` | `#F0525C` |
| Hunger | `#C77A1A` | `#E59A3A` |
| Air | `#2B8FD6` | `#4FB0F0` |
| Empty bar segment | `#0B2A1A` at 15 % | white at 14 % |

Blur strength: large panels and the hotbar 24; small glass pieces (status bars, name plate,
tooltip, buttons placed straight over the world) 16; buttons that sit on a panel 8.

The panels are mostly opaque: the world shows through only as a faint blurred wash of colour,
and the blur, the light edge and the shadow keep the frosted look.

Text contrast on a panel, worked out for the panel tint laid over the hardest possible
backdrop and over the scenes of the mockups:

| Backdrop behind the panel | Light: primary / secondary text | Dark: primary / secondary text |
|---|---|---|
| Hardest case (pure black for light, pure white for dark) | 10.0 / 4.8 to 1 | 9.2 / 4.8 to 1 |
| Day sky | 14.2 / 6.8 to 1 | 11.9 / 6.3 to 1 |
| Dirt | 12.4 / 5.9 to 1 | 14.5 / 7.6 to 1 |
| Night sky | 10.4 / 5.0 to 1 | 17.1 / 9.0 to 1 |

So primary and secondary text stay above 4.5 to 1 on a panel over any world scene. White text
on the accent has a contrast of about 5.4 to 1 (light) and 4.7 to 1 (dark). Small glass pieces
that are not panels (secondary buttons placed straight over the world) keep their lighter
tint and are not covered by this table.

## Sizes (at a 1280 by 720 view; all scale together with the interface scale)

| Thing | Value |
|---|---|
| Panel corner radius | 20 |
| Inner card corner radius | 14 |
| Button, text field corner radius | 12 |
| Slot corner radius | 10 |
| Panel padding | 24 |
| Slot size | 52 (result slot of the workbench and the furnace 72, of quick crafting 64) |
| Gap between slots | 6 |
| Item picture in a slot | 32, centred |
| Button height | 44; widths 132 to 240 in the mockups |
| Text field height | 44 |
| Slider | track 6 thick, knob 20 across |
| Toggle | 48 by 26, knob 20 |
| Checkbox | 22, corner 6 |
| Status bar | 28 high, fully rounded; ten segments 8 high with 3 between |
| Hotbar | nine slots in one glass sheet with 10 padding; 28 above the bottom edge |
| Gap between hotbar, status bars and air bar | 10 and 8 |
| Focus ring | 2 thick, 4 outside the control |
| Selected-slot ring | 3 thick, with a soft green glow |
| Text sizes | panel title 20 semi-bold; button 15 semi-bold; label 13 medium; hint 12; stack count 12 bold |

Typeface in the mockups: Inter (SIL Open Font License 1.1), as bundled with the design tool.
The game's own pixel-grid interface font may replace it; the layout does not depend on Inter.

## Components and their states

- **Primary button** (accent fill, white label): normal (soft green shadow); hover (lighter
  green, larger shadow); pressed (darker green, moves 1 down, inner shadow, no outer shadow);
  focused (as normal plus the focus ring); disabled (45 % opacity, no shadow).
- **Secondary button** (glass, text-coloured label): normal; hover (brighter glass); pressed
  (dimmer glass, moves 1 down, inner shadow); focused (focus ring); disabled (45 % opacity).
- **Slider**: normal; focused or dragged (ring around the knob); disabled. The filled part is
  accent green, the knob white with a green edge, the value is written beside or below.
- **Toggle**: off (grey track, knob left); on (green track, knob right); focused; disabled.
- **Checkbox**: off (empty glass box); on (green box, white tick); focused; disabled.
- **Text field**: empty with a hint in secondary text; focused (green edge, focus ring, green
  caret); filled; disabled.
- **Slot**: empty; filled (item picture, stack count on a small plate bottom right; no count
  for a single item); hover (brighter glass); selected (green ring and glow, hotbar only);
  result (green ring, crafting output); equipment slot when empty shows a faint outline of
  what belongs there.
- **Tooltip**: see the next section.

## Item tooltip

- While a menu with slots is open (inventory, workbench, and every later screen that has
  slots, such as a furnace or a chest), resting the pointer on a slot that holds an item shows
  a small tooltip with that item's name. An empty slot shows no tooltip.
- The hovered slot is drawn in its hover state (brighter glass) for as long as the tooltip
  shows. A hovered result slot keeps its green ring and gets the brighter glass as well.
- The tooltip follows the pointer: its top left corner sits 14 to the right of and 18 below
  the pointer's tip. Where that would push it past the right or bottom edge of the screen, it
  flips to the left of or above the pointer, so it is always fully inside the screen. It may
  reach outside the panel and it lies above everything else in the menu.
- The tooltip shows the item's name and nothing else: one line, 13 semi-bold, in the primary
  text colour. It shows no stack count and no other detail.
- Look: the same frosted glass as the panels, with the panel tint at the panel's opacity
  (white at 78 % light, green-black at 80 % dark), blur 16, the panel's edge highlight, corner
  radius 10, and a soft shadow (6 down, 16 soft, in the panel's shadow colour).
- Size: 32 high; padding 12 left and right and 8 above and below; as wide as the name plus
  the padding.
- The tooltip disappears as soon as the pointer leaves the slot, the item leaves the slot, or
  the menu closes. It does not show while the player carries a stack on the pointer.
- During play, outside menus, no item name is shown: the hotbar shows no name for the
  selected item, neither all the time nor after a slot change.
- The name of a crafting result is not written under the workbench's result slot; the tooltip
  is where the player reads it.
- Mockups: `inventory-*.png` (stone in the backpack) and `crafting-*.png` (the wood pickaxe in
  the result slot).

## Screens

- **Hotbar and status** (`hotbar-*.png`): the hotbar is centred at the bottom; each slot shows
  no key number. Directly above it, as wide as the hotbar together, sit the health
  bar (left) and the hunger bar (right); each has a small icon and ten segments that can be half
  filled, and shows no number. The air bar appears above the hunger bar only while the
  air is not full. The hotbar shows no item name. The crosshair marks the screen centre (see Crosshair and block highlight).
- **Inventory** (`inventory-*.png`): one panel of the same size and layout as the workbench.
  Top row, all three parts equally high (the height of four slots): at the left the character
  preview; next to it the four equipment slots as one narrow upright column (head, body,
  legs, feet from top to bottom); then, filling the rest of the row, the quick crafting card
  with the 2 by 2 grid, an arrow pointing right and the result slot, all three on the card's
  middle line and centred in the card as one group (no label above or under the result).
  Below the top row the backpack (3 rows of 9) runs across the whole inner width of the panel.
  The labels "Character", "Quick crafting" and "Backpack" stand above their parts; there is
  no "Equipment" label. The panel has no hotbar row: the hotbar of play stays at the bottom
  of the screen, with the health and hunger bars above it, exactly as in `hotbar-*.png`, and
  the place of the air bar above the hunger bar stays free. The panel is centred in the room
  above that place. Mockup sizes: panel 564 by 546, preview 118 by 226, quick crafting card
  326 by 226, 10 between the parts of the top row; in the card, 16 between grid, arrow and
  result.
- **Workbench** (`crafting-*.png`): the same panel. Title, character preview, equipment
  column, card and backpack stand exactly where the inventory has them, so nothing but the
  card's content and the two words "Workbench" and "Crafting" changes between the two
  screens. The card holds the 3 by 3 grid, an arrow and a larger result slot under the label
  "Result" (no name under it). The workbench screen shows no 2 by 2 quick crafting; that
  grid appears only in the inventory. Mockup sizes: as the inventory; crafting card 326 by
  226.
- **Furnace** (`furnace-*.png`): the same panel again, titled "Furnace", its card labelled
  "Smelting". In the card, at the left, the input slot above the fuel slot, with the small
  labels "Input" and "Fuel" to their left and a small fire between them, lit while fuel
  burns. The arrow and the result slot (72, under the label "Result") stand exactly where
  the workbench has them; the arrow fills with the accent colour from the left as the input
  gets on towards its result. The input and fuel column is centred where the workbench's
  grid is. Character, equipment and backpack are those of the inventory. The mockup shows a
  log as input, planks as fuel and charcoal as result.
- **Item list** (`item-list-*`, built by `item_list.py` into `item-list.figcraft`): a second
  panel 288 wide, 12 to the right of the inventory panel and as high as it (546); the two
  are centred together. Title "Items", the search field in the first row of the panel (60
  below its top), 8 below it the list, four slots to a row, with the scrollbar 8 to its
  right. The frames show windows of 1280 by 720, 854 by 480 and 1920 by 1080. At 1280 by 720
  the two panels are drawn at full size. In a smaller window the two panels are drawn
  smaller together until they fit the room above the hotbar, 16 free at the left and right
  window edges, and the hotbar and its bars keep their size.
- **Buttons and controls** (`buttons-*.png`): every state listed above, plus three buttons
  placed straight over the world as in a pause menu (back to game, options, save and quit).

## On-screen keyboard

For typing with a controller (`specification/CONTROLS.md`, On-screen keyboard). Built by
`on_screen_keyboard.py` into `on_screen_keyboard.json` and `on-screen-keyboard.figcraft`
(frame ids in `on_screen_keyboard_frames.json`). Status: approved.

- **Panel**: one glass panel, 784 by 216, centred, 10 above the bottom edge of the window,
  padding 16. It has the tint, edge, shadow and blur of every panel and lies above everything
  else, a dialog included.
- **Keys**: glass like a secondary button, without a shadow; 68 by 40, 8 apart, corner 12.
  The keys at both ends of the two lower rows are 106 wide, Space is 372. Characters are 17,
  words 15 semi-bold.
- **Three pages**: small letters, capital letters, digits with punctuation. Delete, Done, Space,
  the comma, the full stop and the two page keys never change place. A page key is labelled
  with what it leads to: "ABC", "abc" or "123". Digits page: `1` to `0`, then
  `- _ ' " ( ) & + ! ?`, then `: ; / @ # % *`.
- **Highlighted key**: the selected button of every other screen, green with a white label
  inside the focus ring. Done is plain glass until it is highlighted, so only one key is green.
- **Text field**: keeps its green edge and caret; the focus ring moves to the highlighted key.
- **Making room**: a panel moves up only when it would come closer than 12 to the keyboard, and
  no higher than 10 below the top edge. At 1280 by 720 the new world panel moves up by 114 and
  stays whole; the rename dialog does not move. At 854 by 600 the keyboard keeps its size, the
  new world panel moves up by 54, and the keyboard covers its Difficulty switch in part and its
  buttons.
- **Show animation** (`osk-show-animation-light`): at 0, 30, 60 and 120 milliseconds, the
  distance still to go falling with the cube of the time left. The new world panel moves by the
  same curve.
- No line and no badge names a controller button.
- Frames: `osk-lower-new-world-*`, `osk-upper-rename-*`, `osk-digits-rename-*`, each light and
  dark, and `osk-lower-new-world-light-854x600`.
- The rename dialog (420 by 218: "Rename world", Name, Cancel, Save) is drawn for these frames,
  after the new waypoint dialog; its title is not in `FEATURE-NAMES.md` yet.

## Keys and buttons

Where the player changes the keys, mouse buttons and controller buttons
(`specification/CONTROLS.md`, Changing the keys). Built by `key_bindings.py` into
`key_bindings.json` and `key-bindings.figcraft` (frame ids in `key_bindings_frames.json`).
Status: approved.

- **Way in**: the last row of the Input section, "Keys and buttons" with a hint line and the
  button "Change" (140 wide) at the right. It opens a screen of its own; Back leads to the
  Input section, with "Change" selected.
- **Panel**: the settings panel, 800 by 600, in the same place. The first line, 60 below the
  top edge, names the two columns, "Keyboard and mouse" and "Controller", and stays while the
  list scrolls. The list is 428 high and ends where the settings page ends. Back at the
  bottom left, "Reset to defaults" (180 wide, plain glass) at the bottom right.
- **List**: six groups: Moving, Blocks and items, Hotbar, Screens, In menus, On screens with
  slots. A group's name is 13 semi-bold in the accent text colour, in a line 40 high; an
  action's row is 52 high. `keys-whole-list-light` shows the whole list unrolled; it is not a
  screen of the game.
- **Binding**: a button 190 by 36, 12 apart, with a picture 18 across and the name of the key
  or button (13 semi-bold). The selected one is the selected button of every screen: green
  inside the focus ring. Left and right change the column, up and down the row.
- **Fixed binding**: no button, secondary text and a small lock; the selection passes over it.
  Fixed are move and look on the two sticks, look on the mouse, the bindings made from
  another one (W twice, Space twice, Control and Q, bottom face button twice), which follow
  that one, Escape for the pause menu, and the keys and mouse buttons of menus and of
  screens with slots. A dash
  means that the action has no binding on that side.
- **Pictures**: named by place only. Face buttons: four circles, the one meant filled. D-pad:
  a cross with one arm filled. Triggers and bumpers: the pair, tall or flat, one filled.
  Stick: a disc in a ring, with an arrow down when it is pressed in. Menu and view button: a
  controller with two small buttons in the middle, right and left, one filled. Keys: a key
  cap. Mouse: its outline with the button or the wheel filled.
- **Waiting for a new key or button** (`keys-waiting-key-*`, `keys-waiting-button-*`): the
  binding turns into a field with a green edge and the ring, reads "Press a key" or "Press a
  button", and counts down 5 seconds with a number and a thin line. Escape cancels, so it
  cannot be chosen for an action. The old binding also stays when the time runs out, or at
  once when something of the other device is pressed.
- **Already used**: a key or button that another action has, where both can be used at the
  same moment, swaps the two: the other action gets the old binding of the changed one. No
  two such actions ever share a binding, so there is no mark and no screen for it. The bottom
  face button jumps in play and confirms in menus: those are never used at the same moment,
  so nothing is swapped.
- **Reset** (`keys-reset-*`): a dialog like the delete dialog, 420 by 196, "Keep mine"
  selected at first, "Reset" in plain glass.
- In a window of 854 by 600 the whole panel is drawn smaller, 16 free at the edges, as the
  game does with every panel (`keys-bindings-light-854x600`).
- The labels of this screen are not in `FEATURE-NAMES.md` yet.

## Hotbar in the menu, and the chests

The operator's later decision: on every screen with slots the hotbar is the lowest row inside
the panel, and it is not also drawn at the bottom of the screen. During play nothing changes.
Built by `hotbar_in_menu.py` into `hotbar_in_menu.json` and `hotbar-in-menu.figcraft` (frame
ids, scales and top edges in `hotbar_in_menu_frames.json`). Status: drawn, not approved. The
older frames of the inventory, the workbench, the furnace and the item list still show the
hotbar at the bottom of the screen; they and the specs change once this is approved.

- **Hotbar row**: the nine hotbar slots, directly under the backpack's three rows, 12 below
  them (the rows of the backpack are 6 apart). Plain slots of the panel, without a glass sheet
  of their own, without a label and without numbers. The selected slot keeps its green ring,
  which also tells the row apart as the hotbar.
- **Foot of every screen with slots**: the label "Backpack", its three rows, the gap, the hotbar
  row, 24 padding. It is the same on every such screen.
- **Standard panel** (inventory, workbench, furnace): 564 by 610, which is the former panel
  plus 64. Nothing above the backpack moved. It is centred in the window; at 1280 by 720 its
  top edge is 55 below the top of the window.
- **Item list**: as before, 288 wide and 12 to the right of the inventory, now 610 high.
- **Chest** (`chest-*`): the same width, 564 by 528. Title "Chest", then at once the 9 by 3
  chest slots (60 below the top edge, no label, the title names them), 20 below them the foot.
- **Large chest** (`large-chest-*`): 564 by 702. Title "Large chest", 9 by 6 slots, the foot.
- **Same place**: every screen with slots has the bottom edge of the standard panel, so the
  backpack and the hotbar row do not move from one screen to another; a lower panel (the
  chest) only begins further down. The large chest is the one exception: in a window lower
  than 810 it has no room above for that, so it is centred in the window, and at 1280 by 720
  its rows stand 46 lower than those of the other screens (9 free above and below it).
- **Small windows**: every screen with slots is drawn at one scale, the one at which the
  standard panel with the item list beside it fits, 16 free at the side edges and 8 above and
  below. At 854 by 600 that is 0.953 (slots 50 across). The large chest alone needs less: there
  its ten rows fit at 0.832 (slots 43 across), 8 free above and below
  (`large-chest-854x600-*`). The 8 is a proposal.
- **Status bars**: hidden while a screen with slots is open (a recommendation, not confirmed).
  `inventory-bars-shown-*` shows the other choice for comparison: the two bars 16 above the
  bottom edge and the panel centred in the room above them, 27 higher. With the bars kept, the
  large chest would be drawn smaller at 1280 by 720 as well (about 0.93).
- **Frames**, each light and dark: `play`, `inventory`, `inventory-item-list`, `workbench`,
  `furnace`, `chest`, `large-chest`, `large-chest-854x600`, `chest-854x600`,
  `inventory-item-list-854x600`, `inventory-bars-shown`.

## One family of panels

Every menu follows the same rules, so that a part two screens share stays in its place when
the player goes from one to the other.

Drawn in the mockups:

- Panel padding 24 on every side. The title stands 24 from the left edge and 20 from the top,
  20 semi-bold. The first row of a panel begins 60 below its top edge. Buttons at the foot of
  a panel are 44 high and end 24 above its bottom edge; Back is 140 wide at the left, the
  main action 180 wide at the right.
- Three panel widths: 420 (pause menu, difficulty, death screen, delete dialog), 564
  (inventory, workbench, furnace, new world) and 800 (world list, settings). The item list
  (288) is the only other width, as it stands beside a panel.
- World list and settings are both 800 by 600, so the panel does not move between them.
- Inventory, workbench and furnace are the same panel, 564 by 546, in the same place; only
  the card of the top row differs.
- Screens with slots are centred in the room above the hotbar; every other panel is centred
  in the window.
- A scrollbar is 6 wide and stands 8 from what it scrolls (item list, world list, settings).

Open, not drawn (each with a proposal):

1. The pause menu's title is centred, 24 bold; every other panel's title is at the left, 20
   semi-bold. From the pause menu the player goes to Difficulty and Settings, where the
   title jumps. Proposal: the pause title at the left like the others, or keep it centred
   as the mark of a menu that is only a column of buttons (the death screen is the other).
2. Button height is 44, but 48 on the main menu and the death screen, and 36 in a world
   list row. Proposal: 44 on the death screen; keep 48 on the main menu (the first screen)
   and 36 inside list rows.
3. Gaps in a column: pause buttons 10 apart, main menu buttons 12, difficulty rows 8, world
   rows 8. Proposal: 8 everywhere in a panel, 12 only on the main menu.
4. Switches are 36 high in a settings row, 40 as the settings tabs and 44 in the new world
   form. Proposal: 44 wherever a switch stands alone like a field (tabs, new world), 36
   inside a row.
5. The pause menu, the difficulty screen and the death screen are drawn without the hotbar
   and its bars. Proposal: say whether the hotbar stays visible behind them; if so, these
   panels should be centred in the room above it like the screens with slots.
6. The difficulty screen has a line of small text under its title; no other panel has one.
   Proposal: keep, as its first row.
7. The delete dialog and the death screen are both 420 by 196, but the death title is 32
   bold and centred. Proposal: keep; it is the one screen meant to stand apart.
8. The main menu still shows the tagline that is not wanted (Decisions after review).
   Proposal: remove it and move the buttons up by its height.

## Further components

- **Two-state and many-state switch** (colour scheme, game mode, difficulty, quality step,
  settings sections): a recessed glass track (slot tint, slot edge, corner 10) holding the
  choices side by side with their labels (13 semi-bold). The chosen one sits on a sliding thumb
  in the accent colour with a white label, a light top edge and a soft green shadow (corner 8,
  3 inside the track). States: each choice selected; hover (the hovered, unchosen choice gets
  brighter glass); focused (focus ring around the whole track); dimmed at 45 % while the
  setting it belongs to is switched off. Heights: 36 in a settings row, 40 for the section
  row, 44 on the new world screen.
- **Colour scheme switch**: the switch above with the two labels "Light" and "Dark"; the
  current scheme is the one on the green thumb. Choosing the other side changes every screen
  at once. States: Light selected, Dark selected, hover, focused.
- **List row** (saved world, difficulty level): an inner card (corner 14 or 12); the selected
  or current row has brighter glass and a 2 thick ring in the focus colour.
- **Danger button**: as the primary button, but red (the health colour) with a white label;
  used only for the final "Delete".
- **Danger text**: the health colour, semi-bold; used for the "Delete" label of a row button
  and for the error line of the pause menu.
- **Warning box**: a box tinted with the hunger colour at 15 %, a 1 thick edge in that
  colour, a small warning triangle, one bold line and one hint line.
- **Scrollbar**: a 6 wide rounded track in the slider-track colour at the right of the
  scrolling area, with a thumb in the secondary text colour at 75 %.
- **Dialog**: a small glass panel in the middle of the screen over a dimmed page
  (`#0B2A1A` at 30 % light, black at 50 % dark).
- **Submenu backdrop**: on submenu pages the day or night scene lies behind the panel,
  softened all over (blur 12) under a veil (white at 20 % light, black at 35 % dark), so only
  soft colour remains of it and nothing behind the panel can be read as a shape.

## Further screens

All at 1280 by 720; file names end in `-light.png` and `-dark.png`.

- **Main menu** (`main-menu-*`): a glass column at the left (380 wide, 56 from the left
  edge) over the scene, only as tall as what it holds (32 below the last button) and centred
  from top to bottom. From top to bottom: the game's name (40 bold), one line describing
  the game, Continue as the primary button with the focus ring, under it the name of the last
  world and "Last played:" with date and time, then Saved worlds, Settings and Quit as
  secondary buttons (all 316 wide, 48 high, 12 apart). A hint line at the foot of the column.
  The version number is small, white, in the bottom right corner. The small sheet at the top
  right shows the other case: before a world exists, New world stands where Continue was and
  no world line shows. Reuses: glass panel, primary and secondary buttons, focus ring.
- **World list** (`world-list-*`): a panel 800 by 600 titled "Saved worlds" on the submenu
  backdrop. Five rows are visible (84 high, 8 apart), newest first; each row shows the world's
  name (16 semi-bold), then seed and version, then "Last saved:" with year-month-day and
  24-hour time, or "Last saved: unknown", which is listed last. At the right of every row:
  two round buttons without a label, 36 across and 8 apart, each with a picture 16 wide:
  Rename with a pencil, then Delete with a trash can in the danger colour. The selected row
  also has the ring and, before the two, a round primary Play button with a white play
  triangle. The three pictures are flat shapes like the other icons. A scrollbar at the right. Below: Back at the left, New world (primary)
  at the right. Reuses: panel, list row, buttons, scrollbar.
- **Delete confirmation** (`world-delete-*`): the world list dimmed, and a dialog 420 by 196
  asking "Delete Old Mine?" with one line saying the world will be gone for good, and two
  buttons of the same width: "Keep it" (secondary, focused at first) and "Delete" (danger).
- **New world** (`new-world-*`): a panel 564 by 472. Name (a text field, focused, with the
  default name), Seed (a text field whose hint says that empty means a random seed), Game
  mode (switch: Survival, Creative), Difficulty (switch: Peaceful, Easy, Medium, Hard), then
  Back and Start (primary). Reuses: text field, switch, buttons.
- **Settings** (`settings-input-*`, `settings-sound-*`, `settings-graphics-*`,
  `settings-mods-*`): a panel 800 by 600. Under the title, the four section names in one
  switch row (Input, Sound, Graphics, Mods); only the open section's settings show. Each
  setting is one row 66 high: its name (15 medium) and, where useful, a hint line at the
  left; its control at the right; a hairline under it. Input: mouse sensitivity (slider and
  value). Sound: loudness (slider and value). Graphics, from the top: colour scheme
  (Light/Dark switch, first so that it is easy to find), vertical sync (toggle), view
  distance (slider, value), field of view (slider, value), anti-aliasing and shadows (each a
  Low/Medium/High switch plus a toggle; while the toggle is off the switch is dimmed, keeps
  its step, and the row's hint line reads "Off"), corner shading (toggle). The Graphics
  section is taller than the panel: it scrolls, the last visible row is cut off at the edge
  of the scrolling area and a scrollbar shows at the right. Mods: script memory as a slider
  with nine stops labelled 16 to 4096 (MiB), the chosen value at the right, the recommended
  minimum named below and its stop marked in the accent colour; when the choice is below it,
  a warning box says that scripts may be stopped. Back at the bottom left. Reuses: panel,
  switch, slider, toggle, scrollbar, warning box, button.
- **Pause menu** (`pause-menu-*`, `pause-menu-error-*`): over the world, which stays sharp
  and is only slightly dimmed. A panel 420 wide with "Paused" and five buttons 372 wide, 10
  apart: Resume (primary, focused), Save, Difficulty (its label also names the current
  level, as in "Difficulty: Medium"), Settings, Save and quit. The error variant adds two
  centred lines of danger text under the buttons saying that the data folder cannot be
  written and the world cannot be saved; the buttons stay usable.
- **Difficulty** (`difficulty-*`): over the world. A panel 420 wide with the title, one hint
  line, and the four levels as list rows 52 high, 8 apart, each with a round mark at the
  left. The world's current level has the ring and a filled green mark with a white dot. Back below.
- **Death screen** (`death-*`): the world under a dark red wash (`#7A1212` at 30 %), a panel
  420 by 196 with "You died" (32 bold) and one primary button, "Return to the world", with
  the focus ring.
- **Message area** (`messages-*`, `messages-open-*`): at the lower left, 20 from the left
  edge and 24 from the bottom, 336 wide, so it ends left of the hotbar and status bars. Each
  message is its own small glass sheet (panel tint, blur 16, corner 10, text 12 medium,
  wrapped), the newest at the bottom, 6 apart; a message about to disappear is faded. Opened,
  the area becomes one glass panel 336 by 470 in the same place, titled "Messages", listing
  the older messages oldest at the top, each with its time at the left and a hairline
  between them, with a scrollbar.
- **Debug overlay** (`debug-overlay-*`): two small glass sheets (250 wide, corner 10, blur
  16), 16 from the top left and top right corners, with lines of fixed-width text (11, line
  height 16). Typeface in the mockup: Liberation Mono (SIL Open Font License 1.1).
- **Crosshair and block highlight** (`world-pointer-*`): the crosshair is four short white
  arms (7 long, 2 thick) around a free centre of 3 on each side, with a soft dark halo so it
  shows on bright and dark ground. The block the player points at carries a 2 thick light
  outline along its edges, a thin dark line just outside it and a faint light wash on its
  face.
- **Carried stack** (`inventory-carry-*`): while the player carries a stack in a menu, its
  item picture hangs centred on the pointer with its count plate at the lower right and a
  soft shadow below; the slot it came from is empty; no tooltip shows.
- **Icon sheet** (`icons-*`): every item picture, status icon and equipment outline of the
  mockups in slots, with names. Single pictures on a clear ground are in `png/icons/`.
- **Scenes** (`scene-day.png`, `scene-night.png`): the two backgrounds without any interface.

## Open points for the operator

1. The mockups show the light scheme over a day scene and the dark scheme over a night scene.
   Should the scheme be a player setting only, or may it also follow the time of day?
2. Status bars are drawn as ten-segment bars, not as rows of single icons.
   `FEATURE-NAMES.md` describes air as "a row of bubble icons"; if the bar form is wanted,
   that wording needs a spec change.
3. Equipment slots (head, body, legs, feet) are shown although armour is not in the MVP; the
   column can be left out until then.
4. "Backpack", "Quick crafting", "Character", and on the furnace "Smelting", "Input", "Fuel"
   and "Result", are label proposals and are not yet in `FEATURE-NAMES.md`. The fire between
   the furnace's input and fuel slots is a proposal too.
5. In the tooltip, the
   flip at the screen edge and hiding it while a stack is carried are proposals too.
6. The values shown in the further screens are examples, not facts: world names, seeds,
   version, percentages, "12 chunks", "70°", the chosen levels, the debug overlay's lines and
   the message texts other than the one given. The tagline under the game's name is a
   proposal.
7. `specification/MENUS.md` lists Continue, Saved worlds and Quit for the main menu, without
   Settings, and says submenus have a solid background through which nothing shows. The
   mockups add Settings to the main menu and show the softened scene behind submenus, as the
   operator asked; both need a spec change.
8. The block highlight is light, not green: a green outline is hard to see on grass and
   leaves. Say if it should be the accent colour all the same.
9. The key that opens the message area is not shown.
10. Auto-save, a setting the spec names, has no mockup yet.

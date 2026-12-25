# Interface

The colours, sizes and timings of the interface: the two colour schemes, the frosted glass, the controls, the slots, the hotbar and status bars, the screens, the crosshair and the block highlight (`specification/INTERFACE.md`). origin: original. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

Status of every value in this file: operator, unless its line says otherwise. The sizes and colours are not powers of two, because the operator chose them.

## Interface: units

- Sizes are in interface units. At a window of 1280 by 720 logical pixels and the starting interface scale, one interface unit is one logical pixel. Every size in this file, text sizes, blur and shadow sizes included, grows and shrinks together when the interface is drawn larger or smaller.
- An opacity is written as a percentage: 100 % hides what lies behind, 0 % is clear.
- A shadow is written as its colour, how far it lies below the shape, and how soft it is (the width of its soft edge).

## Interface: colour schemes

The two colour schemes, light and dark. Each role has one value per scheme.

| Role | Light | Dark |
|---|---|---|
| Accent: selected button, filled part of a slider, switched-on toggle and checkbox, chosen side of a switch | `#0B7A3B` | `#0D8540` |
| Accent, hover | `#0E8F46` | `#11994A` |
| Accent, pressed | `#075C2C` | `#0A6A33` |
| Focus ring, selected-slot ring, text caret, accent text | `#0B7A3B` | `#3DDC84` |
| Text on the accent | `#FFFFFF` | `#FFFFFF` |
| Primary text | `#10201A` | `#F2F7F4` |
| Secondary text (labels, hints) | `#45534C` | `#A9B8B0` |
| Disabled text | primary text at 40 % | primary text at 40 % |
| Panel tint | `#FFFFFF` at 78 % | `#0E1512` at 80 % |
| Panel edge, from top to bottom | `#FFFFFF` from 90 % to 30 % | `#FFFFFF` from 20 % to 6 % |
| Panel shadow | `#0B2A1A` at 22 %, 12 below, 32 soft | `#000000` at 45 %, 12 below, 32 soft |
| Inner card tint | `#FFFFFF` at 35 % | `#FFFFFF` at 6 % |
| Slot tint | `#FFFFFF` at 45 % | `#000000` at 38 % |
| Slot edge | `#0B2A1A` at 14 % | `#FFFFFF` at 12 % |
| Slot inner shadow | `#0B2A1A` at 12 %, 2 below, 4 soft | `#000000` at 35 %, 2 below, 4 soft |
| Secondary button tint: normal | `#FFFFFF` at 45 % | `#FFFFFF` at 10 % |
| Secondary button tint: hover | `#FFFFFF` at 65 % | `#FFFFFF` at 18 % |
| Secondary button tint: pressed | `#DDE7E1` at 65 % | `#000000` at 30 % |
| Secondary button edge | `#FFFFFF` at 80 % | `#FFFFFF` at 20 % |
| Track of a slider or toggle (off part), scrollbar track | `#0B2A1A` at 18 % | `#FFFFFF` at 15 % |
| Scrollbar thumb | secondary text at 75 % | secondary text at 75 % |
| Stack count plate | `#FFFFFF` at 70 %, text `#10201A` | `#0E1512` at 70 %, text `#F2F7F4` |
| Health; danger button; danger text | `#D2343F` | `#F0525C` |
| Hunger; warning | `#C77A1A` | `#E59A3A` |
| Warning text | `#8A4F0A` | `#F0B866` |
| Air | `#2B8FD6` | `#4FB0F0` |
| Empty segment of a status bar | `#0B2A1A` at 15 % | `#FFFFFF` at 14 % |
| World behind an open inventory or workbench, the pause menu or the difficulty screen | lightened by `#FFFFFF` at 12 % | dimmed by `#000000` at 25 % |
| Screen behind a dialog | `#0B2A1A` at 30 % | `#000000` at 50 % |
| Veil of the softened scene behind a submenu | `#FFFFFF` at 20 % | `#000000` at 35 % |
| Wash over the world on the death screen | `#7A1212` at 30 % | `#7A1212` at 30 % |

- A warning box is tinted with the warning colour at 15 % and has a 1 wide edge in the warning colour.
- The selected-slot ring and the selected button carry a soft glow in the accent colour.
- Every glass sheet has the panel shadow, the small ones over the world too, unless a line here gives it another.

## Interface: colour scheme setting

- A new player starts with the light scheme. Status: operator.

## Interface: contrast

- Primary and secondary text on a panel keep a contrast of at least 4.5 to 1 against the panel as it looks over any backdrop, in both schemes.
- Text on the accent keeps a contrast of at least 4.5 to 1.

## Interface: glass

How strongly the world behind a glass piece is blurred (the blur radius).

| Glass piece | Blur |
|---|---|
| Panel, hotbar | 24 |
| Small glass piece over the world: status bar, tooltip, message, button placed straight over the world | 16 |
| Button on a panel | 8 |
| Scene behind a submenu (softened all over) | 32 |

## Interface: shapes

| Thing | Size |
|---|---|
| Panel corner radius | 20 |
| Inner card corner radius | 14 (list rows of the difficulty screen: 12) |
| Button and text field corner radius | 12 |
| Slot corner radius | 10 |
| Small glass sheet corner radius (tooltip, message) | 10 |
| Panel padding | 24 |
| Slot size | 52 |
| Result slot of the workbench | 72 |
| Result slot of the inventory's quick crafting | 64 |
| Gap between slots | 6 |
| Item picture in a slot | 32, centred |
| Button height | 44 |
| Round button of a world list row | 36 across, 8 apart, its picture 16 |
| Text field height | 44 |
| Slider | track 6 thick, knob 20 across |
| Toggle | 48 by 26, knob 20 across |
| Checkbox | 22, corner radius 6 |
| Switch | track with the slot tint and slot edge, corner radius 10; thumb corner radius 8, 3 inside the track; 36 high in a settings row, 40 in the row of settings sections, 44 on the new world screen |
| Focus ring | 2 thick, 4 outside the control |
| Ring of a selected list row | 2 thick |
| Selected-slot ring | 3 thick |
| Scrollbar | 6 wide, fully rounded, 8 from what it scrolls |
| Pressed button | moves 1 down |
| Disabled control, dimmed switch | 45 % opacity |

## Interface: text

| Text | Size and weight |
|---|---|
| Game's name in the main menu | 40, bold |
| "You died" | 32, bold |
| Panel title | 20, semi-bold |
| World name in a world list row | 16, semi-bold |
| Button label | 15, semi-bold |
| Name of a setting | 15, medium |
| Character on a keyboard key (its words are button labels) | 17 |
| Label, switch label, tooltip | 13 (tooltip and switch: semi-bold; label: medium) |
| Hint line | 12 |
| Message | 12, medium |
| Stack count | 12, bold |
| Debug overlay | 20, fixed width, bold, line height 28 |

## Interface: icons

- Item pictures in slots, in the hotbar and on the pointer: 32 across.
- Equipment outlines: 32 across.
- Status icons of the bars and small marks (warning): 16 across.

## Interface: HUD

| Thing | Value |
|---|---|
| Hotbar | 9 slots in one glass sheet with 10 padding, centred, its slots 28 above the bottom edge of the screen |
| Gap between the hotbar and the health and hunger bars | 10 |
| Gap between the hunger bar and the air bar | 8 |
| Status bar | 28 high, fully rounded; 10 segments, each 8 high, 3 apart |
| Crosshair | four arms, each 7 long and 2 thick, around a free centre of 3 on each side, white with a soft dark halo |
| Block highlight | a light outline 2 thick on screen at every distance, along the block's edges, a thin dark line just outside it, a faint light wash on the faces |
| Message area | 20 from the left edge, 24 from the bottom edge, 336 wide; messages 6 apart |
| Opened message area | one panel 336 by 470 in the same place |
| Debug overlay | no background; white text with a dark edge 2 thick, 16 from the top left and top right corners |

## Interface: tooltip

- The tooltip's top left corner sits 14 to the right of and 18 below the tip of the pointer.
- It is 32 high, with 12 padding left and right and 8 above and below, and as wide as the item's name plus the padding.
- It has the panel tint, the panel edge, and a shadow in the panel's shadow colour, 6 below and 16 soft.

## Interface: motion

Status: the values are proposed.

| Movement | Time and curve |
|---|---|
| On-screen keyboard shown | 120 milliseconds, fast at the start and settling at the end |
| On-screen keyboard hidden | 90 milliseconds, speeding up towards the end |

## Interface: screens

Sizes of the panels, at the units above.

| Screen | Size |
|---|---|
| Main menu column | 380 wide, 56 from the screen edges; its buttons 316 wide, 48 high, 12 apart |
| World list | panel 800 by 600; rows 84 high, 8 apart |
| Delete dialog | 420 by 196 |
| Rename dialog | 420 by 218 |
| Keys and buttons | the settings panel; list 428 high; group line 40 high, its name 13 semi-bold in the accent text colour; row 52 high; binding button 190 by 36, 12 apart, its picture 18 across, its name 13 semi-bold; Change 140 wide; Reset to defaults 180 wide |
| On-screen keyboard | panel 784 by 216, centred, 10 above the bottom edge, padding 16; keys 68 by 40, 8 apart, corner radius 12; the end keys of the two lower rows 106 wide, the space 372; a panel moves up where it would come closer than 12 to the keyboard, and no higher than 10 below the top edge |
| New world | panel 564 by 472 |
| Settings | panel 800 by 600; each setting one row 66 high |
| Pause menu | panel 420 wide; buttons 372 wide, 10 apart |
| Difficulty | panel 420 wide; rows 52 high, 8 apart |
| Death screen | panel 420 by 196; with a second button 420 by 250, the two buttons 10 apart (status of the size with a second button: open, starting value) |
| Inventory, workbench and furnace | panel 564 by 610, its bottom edge where the large chest's is; character preview 118 by 226; inner card 326 by 226; 10 between the parts of the top row |
| Hotbar row in a screen with slots | 12 below the backpack |
| Chest | panel 564 by 528, its bottom edge where the large chest's is |
| Large chest | panel 564 by 702, centred |
| Room left above and below a screen with slots that is drawn smaller to fit | 8 |
| Item list | panel 288 wide, 12 from the inventory panel, padding 24; slots and gaps as in the inventory; scrollbar as in every panel |
| Every panel with a title | its first row begins 60 below its top edge |
| Panels side by side | at least 16 free at each window edge |

On the death screen, a mouse click and a controller button press no button for 0.7 seconds after the screen opens (status: open, starting value).

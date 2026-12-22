# Signals

Numbers and data for copper wire, the devices that send a signal and the blocks that answer it (`specification/SIGNALS.md`). Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md). Times are in ticks ([Breaking times](BREAKING-TIMES.md), Time): 20 ticks are one second.

## Signals: strength and timing

| What | Value | Status |
|---|---|---|
| Highest signal strength, sent by every device | 15 | operator |
| Strength lost from one piece of wire to the next, level or one block up or down | 1 | operator |
| Pieces of wire a signal reaches, counting the piece beside the device | 15 | operator |
| Time for a signal to run along wire and move a door or gate | none: all within the same tick | template |
| Wooden button stays down | 30 ticks | template |
| Stone button stays down | 20 ticks | template |
| Pressure plate stays down after the last thing leaves it | 20 ticks | open |
| Light of a powered wire | half its signal strength, rounded up: 1 to 8 ([Light sources](LIGHT.md)) | operator |
| Wire items one place holds | 1 | operator |

## Signals: ids and states

| Block | Id | States | Status |
|---|---|---|---|
| Copper wire | `wanderlands:block:copper_wire` | strength 0 to 15; the faces it lies on: the ground, the four walls and the ceiling; its joins follow from the blocks around it | open |
| Lever | `wanderlands:block:lever` | facing: `up`, `down`, `north`, `south`, `east`, `west`; on: yes or no; on a floor or ceiling, orientation along x or along z | open |
| Wooden button, stone button | `wanderlands:block:wooden_button`, `wanderlands:block:stone_button` | facing, as the lever; pressed: yes or no | open |
| Wooden and stone pressure plate | `wanderlands:block:wooden_pressure_plate`, `wanderlands:block:stone_pressure_plate` | pressed: yes or no | open |
| Wooden door, fence gate | as in [Blocks: ids and states](BLOCKS.md) | also powered: yes or no | open |

The item of each block above has the same descriptor with the kind `item`.

## Signals: recipes

Each is made in the inventory grid or at the workbench. Grid letters as in [Recipes: grids and counts](RECIPES.md).

| Recipe | Pattern or inputs | Gives | Status |
|---|---|---|---|
| Copper wire | 1 copper ingot, in any slot | 8 copper wire | operator |
| Lever | S / C (a stick above a cobblestone) | 1 lever | template |
| Wooden button | 1 plank of any tree type | 1 wooden button | template |
| Stone button | 1 stone | 1 stone button | template |
| Wooden pressure plate | PP (2 planks side by side) | 1 wooden pressure plate | open |
| Stone pressure plate | 2 stone side by side | 1 stone pressure plate | open |

## Signals: breaking, fuel and sound

| Block | Drop | Hardness | Time by hand and with every tool | Sound material | Status |
|---|---|---|---|---|---|
| Copper wire | 1 copper wire | 0 | at once | Stone | open |
| Lever | itself | 0.5 | 0.75 s | Wood | template |
| Wooden button | itself | 0.5 | 0.75 s | Wood | open |
| Stone button | itself | 0.5 | 0.75 s | Stone | open |
| Wooden pressure plate | itself | 0.5 | 0.75 s | Wood | open |
| Stone pressure plate | itself | 0.5 | 0.75 s | Stone | open |

Only powered wire gives light. None of these blocks has a faster tool class.

| Fuel | Ticks | Items smelted | Status |
|---|---|---|---|
| Wooden button | 100 | 0.5 | open |
| Wooden pressure plate | 300 | 1.5 | open |

| Sound | Level | Length | Variants | Status |
|---|---|---|---|---|
| Lever switched on or off (higher when switched on) | -10 dB | 0.05 to 0.15 s | 2 | open |
| Button goes down or comes up | -12 dB | 0.03 to 0.1 s | 2 each | open |
| Pressure plate goes down or comes up | -12 dB | 0.05 to 0.12 s | 2 each | open |

# Glass

Making, breaking and lighting glass blocks and glass panes. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Glass

`specification/BLOCKS.md` (Glass), `specification/RECIPES.md`.

- One sand block turns into one glass block in the furnace in 10 seconds. It burns fuel as every other furnace recipe does. Status: operator.
- Six glass blocks give 16 glass panes at the workbench ([Recipes: grids and counts](RECIPES.md)). 16 is 2 to the power of 4; the input of 6 is not a power of two, because the operator chose it. Status: operator.
- The glass block and the glass pane break in 0.45 seconds with the hand and with every tool ([Breaking times](BREAKING-TIMES.md)). The glass block gives itself back as its drop. The glass pane gives nothing: its drop needs Silk Touch, which the MVP does not have, as in the reference game. Status: block operator; pane reference game.
- The glass block and the glass pane give no light: light level 0 ([Light](LIGHT.md)). Light passes through both with no loss. Status: operator.
- How many sand blocks one fuel item turns into glass is the Items smelted value of that fuel ([Furnace](FURNACE.md)).

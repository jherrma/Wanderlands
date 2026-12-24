# Recipes

Crafting grids, recipe patterns and counts. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Recipes: planks

- One log of any tree type (oak log, birch log, beech log or pine log) gives 4 planks of its own tree type (2 to the power of 2).
- Every recipe that takes planks takes the fixed count given in Recipes: grids and counts below.

## Recipes: grids

- The inventory grid is 2 by 2 slots. Status: reference.
- The workbench grid is 3 by 3 slots. The dough recipe (three wheat in a row and one bucket of water) needs it, as does every recipe below whose grid is 3 by 3. Status: reference.
- Every 2 by 2 recipe also works in the 3 by 3 grid at the workbench. The 2 by 2 grid of the inventory cannot make a 3 by 3 recipe. Status: reference.
- A recipe whose pattern is smaller than the grid may be placed anywhere in the grid where it fits; only where its inputs lie relative to each other counts. Status: reference.
- Items left in a crafting grid when its screen closes go back into the player's inventory if there is room. Status: reference.
- Items for which the inventory has no room are dropped into the world. Status: operator.
- A grid that holds a recipe's inputs and any other item as well makes nothing: the output slot stays empty, except while output is left in it (see below). Only the empty slots around a pattern do not matter. This holds for the inventory grid and the workbench grid alike. Status: operator.
- One craft uses exactly the inputs the recipe names, with the counts in Recipes: grids and counts below: one item from each slot the pattern uses. With 5 logs in one slot, one craft uses 1 log, 4 stay in the grid, and the output is shown again, except while output is left in the output slot (see below). Status: operator.
- In creative mode crafting uses up no input (`specification/GAME-MODES.md`). Status: operator.
- The player takes the output with a click on the output slot. A left click takes the whole output onto the pointer; when the pointer carries the same item kind in the same state, the output joins that stack, and when the pointer carries another item or has no room for the whole output, nothing is made and nothing moves. A click of any other mouse button puts the output into the player's inventory, onto stacks of the same item kind in the same state first, then into empty slots. Each take is one craft, except a take from output left in the output slot (see below): the player can take again and again while the inputs last. Status: operator.
- When a click of a mouse button other than the left one finds room in the inventory for only part of the output, the craft is made and its inputs are used. The part that fits goes into the inventory (stacks first, as above), and the rest stays in the output slot. While output is left in the output slot, a click takes only from it and crafts nothing; once the slot is empty, the next click crafts again. Status: operator.
- While output is left in the output slot, the slot keeps showing it until the player has taken all of it, whatever the player changes in the grid; only then does the slot show the output of what lies in the grid. Status: operator.
- Output left in the output slot when the screen closes is treated like the items left in the crafting grid: it goes into the player's inventory if there is room, and what does not fit is dropped into the world. Status: operator.
- On a click of a mouse button other than the left one, a recipe output that the inventory has no room for at all is not made; its inputs stay in the grid. Status: operator.
- A left click on the output slot with shift held crafts again and again in one go, onto the pointer, until the grid holds too few inputs for another craft: 4 logs in the grid give 16 planks on the pointer and an empty grid. Inputs too few for another craft stay in their slots; items a recipe leaves behind are left at each craft. Status: operator.
- When the pointer cannot take the whole output of the next craft (it carries another item, or the craft would take its stack above the stack limit), crafting stops before that craft and its inputs stay in the grid; when not even the first craft fits, nothing is made and nothing moves. While output is left in the output slot, a shift click takes only from it, as a plain left click does. Status: open.

## Recipes: grids and counts

The recipes of `specification/RECIPES.md`, as data. A pattern is written row by row from the top, rows separated by "/", one letter per slot, "." for an empty slot. Letters: P planks (of any tree type, mixed or not, except where a row says otherwise: `specification/RECIPES.md`, Tree types in recipes), S stick, C cobblestone, M the tool material, I iron ingot, W wool, T string, K coal or charcoal, G glass block, N snowball.

Mirrored patterns are accepted: every pattern below also works mirrored left to right, and gives the same output (`specification/RECIPES.md`). For example the axe and the hoe work with the material on the right, and the stairs rise the other way.

Status: "operator" means confirmed by the operator. "Reference" means the grid and count follow the reference game's recipe, from public wiki research. "Open" means not yet decided. Where a row differs from the reference game, the row says so.

| Recipe | Grid | Pattern or inputs | Gives | Status |
|---|---|---|---|---|
| Planks | 2 by 2 | 1 log of one tree type, in any slot | 4 planks of that tree type | operator |
| Sticks | 2 by 2 | P / P (2 planks, one above the other) | 4 sticks | reference |
| Workbench | 2 by 2 | PP / PP (4 planks) | 1 workbench | reference |
| Torch | 2 by 2 | K / S (coal or charcoal above a stick) | 4 torches, from coal and from charcoal alike | reference |
| Furnace | 3 by 3 | CCC / C.C / CCC (8 cobblestone, the centre empty) | 1 furnace | reference |
| Chest | 3 by 3 | PPP / P.P / PPP (8 planks of any tree type, the centre empty) | 1 chest | reference |
| Boat | 3 by 3 | P.P / PPP / ... (5 planks of any tree type) | 1 boat | reference |
| Saddle | 3 by 3 | LLL / L.L / ... (5 leather) | 1 saddle | original, proposed |
| Pickaxe | 3 by 3 | MMM / .S. / .S. (3 material, 2 sticks) | 1 pickaxe | reference |
| Axe | 3 by 3 | MM. / MS. / .S. (3 material, 2 sticks) | 1 axe | reference |
| Shovel | 3 by 3 | .M. / .S. / .S. (1 material, 2 sticks) | 1 shovel | reference |
| Hoe | 3 by 3 | MM. / .S. / .S. (2 material, 2 sticks) | 1 hoe | reference |
| Sword | 3 by 3 | .M. / .M. / .S. (2 material, 1 stick) | 1 sword | reference |
| Wooden stairs | 3 by 3 | P.. / PP. / PPP (6 planks, all of one tree type; planks of different tree types make no stairs) | 4 wooden stairs of that tree type | reference; the stairs keep the tree type of their planks, as a tree-type state of the one wooden stairs kind, and mixed planks make no stairs: operator |
| Stone stairs | 3 by 3 | C.. / CC. / CCC (6 cobblestone) | 4 stone stairs | reference |
| Fishing rod | 3 by 3 | ..S / .ST / S.T (3 sticks, 2 string) | 1 fishing rod | reference |
| Scissors | 2 by 2 | .I / I. (2 iron ingots) | 1 scissors | operator (2 ingots); arrangement reference |
| Lighter | 2 by 2 | any arrangement (1 iron ingot, 1 flint) | 1 lighter | operator |
| Compass | 3 by 3 | .O. / OIO / .O. (4 copper ingots, O, around 1 iron ingot) | 1 compass | operator; differs from the reference game |
| Iron bucket | 3 by 3 | I.I / .I. / ... (3 iron ingots) | 1 iron bucket | reference |
| Wood bucket | 3 by 3 | P.P / .P. / ... (3 planks, the same arrangement as the iron bucket) | 1 wood bucket | operator; the reference game has no such recipe |
| Fence | 3 by 3 | PSP / PSP (4 planks, 2 sticks) | 3 fences | operator |
| Wooden door | 3 by 3 | PP. / PP. / PP. (6 planks, two columns, three rows) | 3 wooden doors | reference |
| Fence gate | 3 by 3 | SPS / SPS (4 sticks, 2 planks) | 1 fence gate | operator |
| Bed | 3 by 3 | ... / WWW / PPP (3 white wool, 3 planks) | 1 bed | reference |
| Bonemeal | any grid | 1 bone, in any slot | 1 bonemeal | operator; differs from the reference game, where one bone gives 3 |
| Dough | 3 by 3 | 3 wheat side by side in one row, and 1 bucket of water in any other slot; the bucket is left empty | 3 dough | operator; differs from the reference game, where 3 wheat give bread directly |
| Bread | furnace | 1 dough | 1 bread | operator; differs from the reference game, as for dough |
| Glass block | furnace | 1 sand | 1 glass block | operator |
| Glass pane | 3 by 3 | GGG / GGG (6 glass blocks) | 16 glass panes | operator (6 glass blocks give 16 panes); arrangement reference |
| Snow block | 3 by 3 | NNN / NNN / NNN (9 snowballs) | 1 snow block | operator: 9; reference: 4 (the reference game takes 4 snowballs in a 2 by 2 grid, NN / NN). Broken with a shovel, the snow block gives back the 9 snowballs it was made of ([Blocks: snow](BLOCKS.md)): operator |
| Tilled dirt | none | no recipe: a hoe turns dirt or a grass block into tilled dirt | | operator |

Tool materials (M): wood is planks; stone is cobblestone; copper is copper ingot; iron is iron ingot; gold is gold ingot; diamond is diamond. The same pattern and counts hold for every material. Copper tools use the same pattern and counts as iron tools, with copper ingots in place of iron ingots.

Every furnace recipe, with its time, is in [Furnace](FURNACE.md).

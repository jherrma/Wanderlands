# Furnace

Furnace recipes, smelting time and fuel. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Furnace

`specification/RECIPES.md` (The furnace), `specification/BLOCKS.md` (Furnace). Times are given in seconds and in ticks ([Breaking times](BREAKING-TIMES.md), Time). The times are not powers of two, because they are the reference game's times, kept one to one.

Status: "reference" means the value is the reference game's value, one to one. "Operator" means our own value, where the reference game has no such recipe or fuel; the row says how it differs. "Open" means not yet decided.

Speed:
- There is one kind of furnace, with one speed. Every furnace recipe takes 10 seconds (200 ticks), and one input gives one output. Status: reference.

Furnace recipes:

| Input (1) | Output (1) | Seconds | Ticks | Status |
|---|---|---|---|---|
| Raw iron | Iron ingot | 10 | 200 | reference |
| Raw gold | Gold ingot | 10 | 200 | reference |
| Raw copper | Copper ingot | 10 | 200 | reference |
| Iron ore | Iron ingot | 10 | 200 | reference |
| Gold ore | Gold ingot | 10 | 200 | reference |
| Copper ore | Copper ingot | 10 | 200 | reference |
| Sand | Glass block | 10 | 200 | reference |
| Cobblestone | Stone | 10 | 200 | reference |
| Log (any tree type) | Charcoal | 10 | 200 | reference; one log gives one charcoal, and planks, sticks and other wooden items give no charcoal |
| Raw beef | Cooked beef | 10 | 200 | reference |
| Raw pork | Cooked pork | 10 | 200 | reference |
| Raw chicken | Cooked chicken | 10 | 200 | reference |
| Raw mutton | Cooked mutton | 10 | 200 | reference |
| Fish | Cooked fish | 10 | 200 | reference |
| Potato | Baked potato | 10 | 200 | reference |
| Egg | Boiled egg | 10 | 200 | operator; the reference game does not cook eggs |
| Dough | Bread | 10 | 200 | operator; differs from the reference game, where bread is crafted from wheat and not baked |

Fuel: how long one fuel item burns, and how many items it smelts in that time. Items smelted is the burn time divided by 10 seconds; a fraction means the fuel item covers only part of one item's 10 seconds.

| Fuel | Seconds | Ticks | Items smelted | Status |
|---|---|---|---|---|
| Coal | 80 | 1600 | 8 | reference |
| Charcoal | 80 | 1600 | 8 | reference |
| Log (any tree type) | 15 | 300 | 1.5 | reference |
| Planks (any tree type) | 15 | 300 | 1.5 | reference |
| Wooden stairs (any tree type) | 15 | 300 | 1.5 | reference |
| Fence | 15 | 300 | 1.5 | reference |
| Fence gate | 15 | 300 | 1.5 | reference |
| Wooden door | 10 | 200 | 1 | reference |
| Workbench | 15 | 300 | 1.5 | reference |
| Chest | 15 | 300 | 1.5 | operator; burns as long as the workbench |
| Wood pickaxe, shovel, axe, hoe or sword | 10 | 200 | 1 | reference |
| Stick | 5 | 100 | 0.5 | reference |
| Sapling (any tree type) | 5 | 100 | 0.5 | reference |
| Wool | 5 | 100 | 0.5 | reference |
| Fishing rod | open | open | open | open (`specification/RECIPES.md`, Open questions) |

- A worn wood tool or sword burns as long as a new one. Status: reference.
- Stone, copper, iron, gold and diamond tools and swords are not fuel. Status: reference.
- The bed is not fuel. Status: reference.

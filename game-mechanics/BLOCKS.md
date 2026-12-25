# Blocks

Block and item ids, block states, block properties, drops and tools, block shapes, and snow. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Ids

`specification/BLOCKS.md`, `specification/ITEMS.md`.

- Every block, item, fluid and creature kind and every recipe has exactly one id, written `namespace:kind:descriptor`, which never changes. Saves, network messages and data files always store the full id, never a number or an id without its namespace or kind. Status: operator.
- The kinds are `block` (a block in the world), `item` (an item in a slot, held or dropped), `fluid` (a fluid in the world), `recipe` (a crafting or furnace recipe) and `creature` (a creature kind). A new kind is added only by a change to this list. Status: operator.
- The namespace and the descriptor each use only lower-case `a` to `z`, `0` to `9` and `_`, and are at least one character long. The kind is one of the kinds above. The three parts are joined by exactly two `:`. An id has no upper limit on its length. A descriptor is unique within its namespace and kind. Status: operator.
- A feature pack's namespace is its manifest id; a feature pack MUST NOT use `wanderlands`. A mod's ids follow the same form in its own namespace. Status: operator.
- A save or message that names an id that is not present is kept and reported, never a crash and never a deletion (`AGENTS.md` rule 28). Status: operator.
- The base game's namespace is `wanderlands`. The base game's dirt block is `wanderlands:block:dirt`, the dirt item is `wanderlands:item:dirt` and water is `wanderlands:fluid:water`. Status: operator.
- A block and the item that stands for it are always two ids of two kinds, even when their descriptors match: the dirt block is `wanderlands:block:dirt` and the dirt item `wanderlands:item:dirt`. An item that is placed as a block has the descriptor of that block. Status: operator.
- Water is `wanderlands:fluid:water` and lava is `wanderlands:fluid:lava`. Still and flowing are levels of one fluid kind, never separate ids. Other blocks, obsidian included, are of the kind `block`. Status: operator.
- No descriptor carries a prefix or suffix that repeats its kind, such as `fluid_`, `_item` or `_recipe`, for any id. Status: operator.
- An id of the earlier form `namespace:name`, which a save or settings file written before may hold, is read as the kind its place names: in a block position the block `namespace:block:name`, in an item position the item `namespace:item:name`; a name `fluid_x` in a block position is the fluid `namespace:fluid:x`. Saving writes the form `namespace:kind:descriptor`. A mod that defines an id of the earlier form, a recipe id included, or names a recipe of the earlier form as the one it replaces, gets an error that names the mod and the id. Status: operator.
- A recipe's id is of the kind `recipe`, such as `wanderlands:recipe:planks`. A creature kind's id is of the kind `creature`, such as `wanderlands:creature:placeholder_cube`. Status: operator.
- The names that find textures and sounds are not ids: changing an id changes no texture or sound. Status: operator.
- Tree type, facing, growth stage, wet tilled dirt and an open fence gate are states of one kind, never separate ids. Status: operator.
- The side a torch is set on is its state `facing`, the same state name as stairs use. Its values are `up` (the torch stands on top of a block, upright) and `north`, `south`, `east` and `west`. A side value names the side of the supporting block that the torch is set on, and also the direction the torch leans: its top points away from the supporting block toward that direction. A torch with `facing` `north` is on the north side of its supporting block, sits in the space north of it, and leans north. Status: operator.
- State names, as the save stores them (`SAVING.md`, Save file): `tree_type`, `orientation` (log), `grown` (log; a save without it reads as no), `facing` (stairs, torch, furnace, chest, wooden door and bed), `lit` (furnace), `joined` (chest), `growth_stage` (crops), `wet` (tilled dirt), `half` (wooden door and bed), `hinge` (wooden door), `open` (fence gate and wooden door) and `layers` (snow). Status: operator.

## Blocks: ids and states

The block kinds of the MVP (`specification/BLOCKS.md`). The descriptor of each id is proposed, not yet confirmed: status open, unless a row says otherwise. Every id is in the `wanderlands` namespace and, except water and lava, of the kind `block`.

| Block | Id | States | Status |
|---|---|---|---|
| Air | `wanderlands:block:air` | none | open |
| Dirt | `wanderlands:block:dirt` | none | open |
| Grass block | `wanderlands:block:grass_block` | none | open |
| Tilled dirt | `wanderlands:block:tilled_dirt` | wet: yes or no | id open; one kind with a wet state: operator |
| Stone | `wanderlands:block:stone` | none | open |
| Cobblestone | `wanderlands:block:cobblestone` | none | open |
| Sand | `wanderlands:block:sand` | none | open |
| Gravel | `wanderlands:block:gravel` | none | open |
| Bedrock | `wanderlands:block:bedrock` | none | open |
| Coal ore | `wanderlands:block:coal_ore` | none | open |
| Copper ore | `wanderlands:block:copper_ore` | none | open |
| Iron ore | `wanderlands:block:iron_ore` | none | open |
| Gold ore | `wanderlands:block:gold_ore` | none | open |
| Diamond ore | `wanderlands:block:diamond_ore` | none | open |
| Log (oak log, birch log, beech log, pine log) | `wanderlands:block:log` | tree type: oak, birch, beech or pine; orientation: upright, along x or along z ([Blocks: log orientation](#blocks-log-orientation)); grown: yes or no | id open; one kind with a tree-type state: operator; orientation state: open |
| Leaves (oak leaves, birch leaves, beech leaves, pine needles) | `wanderlands:block:leaves` | tree type | id open; one kind with a tree-type state: operator |
| Sapling | `wanderlands:block:sapling` | tree type | id open; one kind with a tree-type state: operator |
| Planks | `wanderlands:block:planks` | tree type | id open; one kind with a tree-type state: operator |
| Grass | `wanderlands:block:grass` | none | open |
| High grass | `wanderlands:block:high_grass` | none | open |
| Flowers (small) | one id per flower kind (see [Flowers](FLOWERS.md)) | none | open |
| Flowers (tall) | one id per flower kind (see [Flowers](FLOWERS.md)) | open: whether the lower and upper block are a state | open |
| Potato crop | `wanderlands:block:potato_crop` | growth stage | id open; one kind with a growth-stage state: operator; 8 growth stages ([Crops](CROPS.md)): operator |
| Carrot crop | `wanderlands:block:carrot_crop` | growth stage | as the potato crop |
| Wheat crop | `wanderlands:block:wheat_crop` | growth stage | as the potato crop |
| Water | `wanderlands:fluid:water` | level (see [Water](FLUIDS.md)) | operator |
| Lava | `wanderlands:fluid:lava` | level (see [Lava](FLUIDS.md)) | operator |
| Obsidian | `wanderlands:block:obsidian` | none | operator |
| Fire | `wanderlands:block:fire` | its age, 0 to 15 ([Fire](FIRE.md)) | reference |
| Workbench | `wanderlands:block:workbench` | none | open |
| Furnace | `wanderlands:block:furnace` | facing: `north`, `south`, `east`, `west`; lit: yes or no | state: operator; id open |
| Chest | `wanderlands:block:chest` | facing: `north`, `south`, `east`, `west`; joined: `none`, `left` or `right` | operator |
| Torch | `wanderlands:block:torch` | facing: `up`, `north`, `south`, `east`, `west` | state: operator; id open |
| Bed | `wanderlands:block:bed` | facing: `north`, `south`, `east`, `west`, the way the bed lies (`specification/BLOCKS.md`); half: `near` or `far`, the square nearer the player who placed it or the one further away | id open; one kind with these states: operator |
| Fence | `wanderlands:block:fence` | none; it joins to the blocks next to it | open |
| Wooden door | `wanderlands:block:wooden_door` | facing; half: lower or upper; open: yes or no; hinge: left or right | id open; one kind with these states: operator |
| Fence gate | `wanderlands:block:fence_gate` | open: yes or no; its direction is open | id open; one kind with an open state: operator |
| Wooden stairs | `wanderlands:block:wooden_stairs` | tree type; facing | id open; one kind with a tree-type state and a facing state: operator |
| Stone stairs | `wanderlands:block:stone_stairs` | facing | id open; one kind with a facing state: operator |
| Glass block | `wanderlands:block:glass` | none | open: proposed, to confirm |
| Glass pane | `wanderlands:block:glass_pane` | open: whether holding water is a state; it joins to the blocks next to it | open: proposed, to confirm |
| Snow | `wanderlands:block:snow` | layers: 1 to 8 ([Blocks: snow](#blocks-snow)) | id open; one kind with a layers state of 1 to 8: operator |
| Snow block | `wanderlands:block:snow_block` | none | open |
| Cloud | `wanderlands:block:cloud` | none | open: proposed, to confirm |

Items with a state (`specification/ITEMS.md`): the log, leaves, sapling, planks and wooden stairs items are each one item kind with a tree-type state. Status: operator. Every other MVP item has no state. A block item's id is its block's id with the kind `item`, such as `wanderlands:item:planks` (see Ids); the descriptor of every other item is open.

## Blocks: properties

`specification/BLOCKS.md` (Properties a block can have, The MVP block kinds, Light), `specification/FIRE.md`, `specification/FLUIDS.md`, `specification/FALLING-BLOCKS.md`, `specification/ITEMS.md`.

Every MVP block kind with each property of `specification/BLOCKS.md`, the light it gives and its origin. Each cell restates those goal states; a cell marked open is a property they do not settle, and it is listed under the open questions below. Tree types differ only in their look and in the sapling they drop (`specification/BLOCKS.md`, Trees), so one row holds for every tree type.

How to read the table:
- "Full" means the block fills its whole square, for its look and for collision. A block for which the goal states name no other shape is full, because most blocks fill their whole square (`specification/BLOCKS.md`, Shape and collision). A full solid block blocks light and sight, as any solid block does, unless the row says it is transparent.
- "Placeable: yes" for a block that is not crafted means the goal states name an item of it: a broken block that drops itself, or a furnace result (stone, the glass block).
- "Light" is the light level the block gives ([Light sources](LIGHT.md)). Every block not listed there gives light level 0. Not a power of two, because light levels follow the reference game one to one.
- "Origin" is as rule 15 of `AGENTS.md` asks: `reference`, `meowlands` or `original`.

| Block | Breakable | Placeable | Solid or passable | Shape and collision | Transparent | Replaceable | Usable | Holds items | Light | Origin |
|---|---|---|---|---|---|---|---|---|---|---|
| Air | no | no | passable | empty space | yes | yes | no | no | 0 | reference |
| Dirt | yes | yes | solid | full | no | no | no | no | 0 | reference |
| Grass block | yes | open | solid | full | no | no | no | no | 0 | reference |
| Tilled dirt | yes | no: made only with a hoe | solid | open | open | no | no | no | 0 | reference |
| Stone | yes | yes | solid | full | no | no | no | no | 0 | reference |
| Cobblestone | yes | yes | solid | full | no | no | no | no | 0 | reference |
| Sand | yes | yes | solid; falls (`specification/FALLING-BLOCKS.md`) | full | no | no | no | no | 0 | reference |
| Gravel | yes | yes | solid; falls | full | no | no | no | no | 0 | reference |
| Bedrock | no | no | solid | full | no | no | no | no | 0 | reference |
| Coal ore, copper ore, iron ore, gold ore, diamond ore | yes | open | solid | full | no | no | no | no | 0 | reference |
| Log (every tree type) | yes | yes; its orientation follows where it is placed ([Blocks: log orientation](#blocks-log-orientation)) | solid | full | no | no | no | no | 0 | reference |
| Leaves (every tree type) | yes | yes | open | open | in part | open | no | no | 0 | reference |
| Sapling (every tree type) | yes | yes, on a grass block or dirt | passable | a small plant | open | no | no | no | 0 | reference |
| Planks (every tree type) | yes | yes | solid | full | no | no | no | no | 0 | reference |
| Grass | yes | open | passable | a small plant ([Blocks: plants](#blocks-plants)) | yes ([Blocks: plants](#blocks-plants)) | yes | no | no | 0 | reference |
| High grass | yes | open | passable | a taller plant ([Blocks: plants](#blocks-plants)) | yes ([Blocks: plants](#blocks-plants)) | yes | no | no | 0 | reference |
| Flowers (each kind) | yes | yes | passable | a small plant; a tall flower is two blocks high ([Flowers](FLOWERS.md)) | yes ([Blocks: plants](#blocks-plants)) | no ([Blocks: plants](#blocks-plants)) | no | no | 0 | reference |
| Potato crop, carrot crop, wheat crop | yes | yes: planted on tilled dirt from a potato, a carrot or wheat seeds | passable: operator | open; it shows its growth stage | open | open | no | no | 0 | reference |
| Water | no | open | passable; the player swims | a fluid with a level ([Water](FLUIDS.md)) | in part | yes | no | no | 0 | reference |
| Lava | no | open | passable | a fluid with a level ([Lava](FLUIDS.md)) | open | open | no | no | 15 | reference |
| Obsidian | yes | yes | solid | full | no | no | no | no | 0 | reference |
| Fire | yes: hitting it puts it out | no: started by the lighter, by lava or by spreading fire | passable | open | open | yes: a block placed in its place puts it out | no | no | 15 | reference |
| Workbench | yes | yes | solid | full | no | no | yes: opens the 3 by 3 crafting grid | no | 0 | reference |
| Furnace | yes | yes | solid | full | no | no | yes: opens its screen | yes: one input, one fuel and one output slot | 13 while it burns, 0 otherwise | reference |
| Chest | yes | yes | solid | a box 14 of 16 wide and deep and 14 of 16 high; a large chest is one box over both places | no | no | yes: opens its screen | yes: 27 slots (9 by 3); a large chest 54 (9 by 6) | 0 | reference |
| Torch | yes | yes, on the side or top of a solid block | passable | a small block | yes | no | no | no | 14 | reference |
| Bed | yes | yes, where both squares are free, both stand on a solid block, nothing in the space over them would stop the player and that space does not reach above the top of the world (`specification/BLOCKS.md`, Space over a bed) | solid | 2 by 1 squares; see [Blocks: shapes](#blocks-shapes) | light: in part; sight: open | no | yes: sets the spawn point; sleeping at night | no | 0 | reference |
| Fence | yes | yes, on a solid block | solid | joins to the solid blocks next to it; see [Blocks: shapes](#blocks-shapes) | light: yes; sight: open | no | no | no | 0 | reference |
| Wooden door | yes | yes, on a solid block; two blocks high | only its thin panel is solid, open or closed (see [Blocks: shapes](#blocks-shapes)) | a thin panel on one edge of each of its two blocks | light: in part, open or closed; sight: open | no | yes: opens and closes | no | 0 | reference |
| Fence gate | yes | yes, on a solid block | solid while closed, passable while open | as the fence while closed; see [Blocks: shapes](#blocks-shapes) | light: yes, open or closed; sight: open | no | yes: opens and closes | no | 0 | reference |
| Wooden stairs (every tree type) | yes | yes; faces the player who placed it | solid | a step | light: no; sight: open | no | no | no | 0 | reference |
| Stone stairs | yes | yes; faces the player who placed it | solid | a step | light: no; sight: open | no | no | no | 0 | reference |
| Glass block | yes | yes | solid | full | yes, with no loss of light | no | no | no | 0 | original |
| Glass pane | yes | yes; it can share its place with water | solid where its sheet is; the open part of its square is passable | a thin upright post that joins sideways to panes, glass blocks and full solid blocks | yes | no | no | no | 0 | original |
| Snow | yes | yes, on a solid block; placed on snow, it adds one layer, up to 8 | open | a layer as high as its number of layers, in eighths of a block; 8 layers as high as a full block ([Blocks: snow](#blocks-snow)) | light: yes up to 7 layers, no at 8 ([Light sources](LIGHT.md#light-sources)); sight: open | open | no | no | 0 | reference |
| Snow block | yes | yes | solid | full | no | no | no | no | 0 | reference |
| Cloud | no | no | passable | full for its look; no collision: it lies only in the cloud layer of the sky ([Sky and clouds](WORLD.md)) | no | no | no | no | 0 | reference |

Open questions:
- Can the player place a grass block, an ore block, grass or high grass? The goal states name no item of a grass block, grass or high grass. An ore block is a furnace input (`specification/RECIPES.md`), so an item of it exists, but no goal state says how a player in survival mode gets one, since a broken ore gives its ore item, not the block.
- Are leaves solid, are they full, and are they replaceable? `specification/FLUIDS.md` says leaves stop water; no goal state says whether the player stands on them or walks through them.
- The shape of tilled dirt, and whether it lets light through.
- The shape of fire.
- Are crops replaceable, and what shape do they have at each growth stage?
- Is lava replaceable, so that placing a block in still or flowing lava removes it?
- Is snow solid or passable, how high is its collision at each number of layers, and is a single layer replaceable (`specification/BLOCKS.md`, Open questions)?
- Which of these let light and sight pass: lava, saplings, crops and fire? Tilled dirt is listed above.
- Does sight pass through snow, the bed, the fence, the wooden door, the fence gate and both stairs?

## Blocks: drops and tools

`specification/BLOCKS.md` (Breaking rules, The MVP block kinds), `specification/ITEMS.md` (Tools, Tool tiers), [Breaking times](BREAKING-TIMES.md).

What each block kind drops, which tool it needs to drop anything, which tool class breaks it faster, its hardness and its time by hand. The time with each tool of each material is in the table of [Breaking times](BREAKING-TIMES.md), which also states the rule that makes each time from the hardness and the tool's speed. Times are in seconds and are not powers of two ([Breaking times](BREAKING-TIMES.md) says why). Items are named by their plain names; the id of a block item is its block's id (see Ids) and the id of every other item is open; they belong to the item list (`specification/ITEMS.md`). "Itself" means the item of the same block kind and, for the tree-type blocks, of the same tree type. A drop is one item unless the row gives a count. In creative mode every breakable block breaks at once (`specification/GAME-MODES.md`).

| Block | Drop | Needs, to give its drop | Faster with | Hardness | Time by hand |
|---|---|---|---|---|---|
| Dirt | itself | nothing: the hand gives it | shovel | 0.5 | 0.75 |
| Grass block | dirt | nothing | shovel | 0.6 | 0.9 |
| Tilled dirt | dirt | nothing | shovel | 0.5 | 0.75 |
| Stone | cobblestone | a pickaxe of any material | pickaxe | 1.5 | 7.5, no drop |
| Cobblestone | itself | a pickaxe of any material | pickaxe | 2 | 10, no drop |
| Sand | itself | nothing | shovel | 0.5 | 0.75 |
| Gravel | itself, or with a chance of 1 in 10 one flint instead | nothing | shovel | 0.6 | 0.9 |
| Bedrock | cannot be broken | | | | |
| Coal ore | coal; the count is open | a pickaxe of any material | pickaxe | 3 | 15, no drop |
| Copper ore | raw copper; the count is open | a pickaxe of any material | pickaxe | 3 | 15, no drop |
| Iron ore | raw iron; the count is open | a pickaxe of any material | pickaxe | 3 | 15, no drop |
| Gold ore | raw gold; the count is open | an iron, gold or diamond pickaxe | pickaxe | 3 | 15, no drop |
| Diamond ore | diamond; the count is open | an iron, gold or diamond pickaxe | pickaxe | 3 | 15, no drop |
| Log (every tree type) | itself | nothing | axe | 2 | 3 |
| Leaves (every tree type) | with the scissors only: by chance a sapling of its tree type, sticks, both or nothing; by hand or any other tool, nothing ([Trees: leaves and saplings](MISC.md)) | the scissors for the drop; no tool for the time: every breaker takes the hand time | none | 0.2 | 0.3 |
| Sapling (every tree type) | open: itself, to confirm | nothing | none | 0 | at once |
| Planks (every tree type) | open: itself, to confirm | nothing | axe | 2 | 3 |
| Grass | nothing ([Blocks: plants](#blocks-plants)) | nothing | none | 0 | at once |
| High grass | 1 wheat seeds with a chance of 50 percent, otherwise nothing ([Crops](CROPS.md)) | nothing | none | 0 | at once |
| Flowers (each kind) | itself | nothing | none | 0 | at once |
| Potato crop | grown: 3 to 4 potatoes ([Crops](CROPS.md)); not grown: nothing | nothing | none | 0 | at once |
| Carrot crop | grown: 3 to 4 carrots; not grown: nothing | nothing | none | 0 | at once |
| Wheat crop | grown: 2 to 3 wheat seeds and 2 to 3 wheat; not grown: 1 wheat seeds | nothing | none | 0 | at once |
| Water, lava | cannot be broken | | | | |
| Obsidian | itself ([Obsidian](OBSIDIAN.md)) | a diamond pickaxe | pickaxe | 50 | 250, no drop |
| Fire | nothing | nothing | none | 0 | at once |
| Workbench | itself, always | nothing | axe | 2.5 | 3.75 |
| Furnace | itself, and every item in its slots | nothing | pickaxe | 3.5 | 5.25 |
| Chest | itself, and every item in its slots | nothing | axe | 2.5 | 3.75 |
| Torch | itself | nothing | none | 0 | at once |
| Bed | itself | nothing | none | 0.2 | 0.3 |
| Fence | itself | nothing | axe | 2 | 3 |
| Fence gate | itself | nothing | axe | 2 | 3 |
| Wooden door | itself | nothing | axe | 3 | 4.5 |
| Wooden stairs (every tree type) | itself | nothing | axe | 2 | 3 |
| Stone stairs | itself with a pickaxe; nothing otherwise | a pickaxe of any material | pickaxe | 1.5 | 7.5, no drop |
| Glass block | nothing, whatever breaks it | nothing | none | 0.3 | 0.45 |
| Glass pane | nothing, whatever breaks it (Silk Touch is not in the MVP) | nothing | none | 0.3 | 0.45 |
| Snow | 1 snowball for each layer, with a shovel only; nothing otherwise | a shovel of any material | shovel | 0.1 | instant, no drop |
| Snow block | 9 snowballs, with a shovel only; nothing otherwise (Silk Touch is not in the MVP) | a shovel of any material | shovel | 0.2 | 1, no drop |

"Nothing" in the Needs column means the hand gives the drop, and a tool of the faster class only makes it quicker. A tool of another class, the hoe, the scissors and the sword included, works like the hand. A pickaxe too weak for a block breaks it in the time of its own material and gives no drop ([Breaking times](BREAKING-TIMES.md)). "None" in the Faster column means every tool takes the hand time (`specification/ITEMS.md`, Tools).

Open questions:
- Do planks and saplings drop themselves? The goal states call them soft blocks that give their drop by hand, but do not name the drop.
- How many items does each ore drop? The goal states name the item, not the count.
- How does a player get a leaves block as an item? `specification/ITEMS.md` lists leaves among the block items, but broken leaves give only a sapling or sticks.
- Resolved: the axe breaks wooden stairs, the fence and the fence gate faster, as it does logs and planks. Status: operator.
- Which tool class, if any, breaks tilled dirt faster? `specification/ITEMS.md` (Tools) says every block it does not list takes the same time with every tool; `specification/BLOCKS.md` (Open questions) asks this for tilled dirt.
- Resolved: stone stairs are faster with the pickaxe and give their drop only to a pickaxe, as the table above says. Status: operator.
- Resolved: a placed furnace has a front, the side that faces the player who placed it, kept as its state `facing`. Whether it burns is its state `lit`: yes while it burns, no otherwise. Status: operator.

## Blocks: log orientation

`specification/BLOCKS.md` (Trees, Log orientation), `specification/PLAYER.md` (Breaking and placing blocks). Status of this section: operator.

- A log has one of three orientations: upright (along y), along x or along z.
- Faces: the two faces of the log that face along its orientation show the rings (the log's top texture); the other four faces show the bark (the log's side texture), with the bark running along the orientation. An upright log shows rings on its top and bottom and bark on its four upright faces.
- The logs of a grown tree are upright.
- Placing: compare the block place the log is placed in with the block place of the player's feet. If both are in the same column (the same x and the same z), the log is upright: it is placed straight above or below the player. Otherwise it lies along x if its place is farther from the player along x than along z, and along z if it is farther along z.
- Tie: when its place is as far from the player along x as along z, the log lies along x. Status: open.
- A placed log keeps its orientation; nothing turns it.

## Blocks: shapes

- A block is 1 by 1 by 1 metre (`specification/WORLD.md`). Status: reference.
- The fence's collision is 1.5 blocks high; its model is 1 block high. Status: reference.
- The fence's post is 1/4 block wide and deep, in the middle of its square. Status: operator.
- Where a fence joins (`specification/BLOCKS.md`, Fence), two level rails run from its post to the edge of its square, 1/8 block wide and 3/16 block high, their tops at 15/16 and 9/16 of the block's height. Status: open, proposed.
- A fence gate is two posts 1/4 block wide at the two ends of its line, with the two rails between them; open, the rails swing aside to the posts. Status: open, proposed.
- Stairs are a base half a block high over the whole square, and on it a step half a block high over the half of the square further from the player who placed them. Status: operator.
- A closed fence gate's collision is 1.5 blocks high, like the fence's.
- A wooden door's panel is 1/8 block thick and as high as its two blocks; its collision is the panel only, open or closed. Status: operator.
- The bed's footprint is 2 by 1 squares; its model is 0.5 blocks high, and its collision fills the full block height of 1.
- The space kept free over a bed (`specification/BLOCKS.md`, Space over a bed) is 2 blocks high over each of its two squares. Status: operator.
- The torch's shape is a thin stick 1/8 block wide and deep (2 to the power of -3) and 7/8 block high, its foot at the bottom of its square; it is not a power of two because the torch reaches nearly to the top of its square. Status: open, proposed value.
- A torch placed on the ground, on top of a block (`facing` `up`), stands upright in the centre of that block's top face: the middle of its foot is above the middle of the face, and its top is straight above its foot. Status: operator.
- A torch on the side of a block stands with its foot against that block: the side of its foot touches the block's face, in the middle of that face's width. It leans away from the block: its top is 1/4 block (2 to the power of -2) further from the block than its foot. Status: open, proposed value.
- The block highlight of a wooden door is the border of its panel, where the panel stands closed or open, not of its whole square. Status: operator.
- The block highlight of a torch is the border of this shape, leaning with it, not of its whole square. Status: open.
- A torch needs the block it is set on: when that block is broken, the torch breaks with it and gives its drop, as if the player had broken it, like a plant on the block under it ([Blocks: plants](#blocks-plants)). Status: open, proposed.
- When the block a torch is set on is sand or gravel and starts to fall (`specification/FALLING-BLOCKS.md`), the torch breaks and gives its drop where it stood, as if the player had broken it. Status: operator.

## Blocks: plants

Grass, high grass and the small flowers (`specification/BLOCKS.md`, Plants). Status of every line: open, starting value, subject to calibration (a draft by the implementer of issue #512, for the operator to confirm or change).

- Look: a plant is drawn as two upright pictures that cross in the middle of its square, so it looks the same from every side; it is not a cube. Grass is a low tuft in the lower half of its square; high grass fills its square up to the top; a small flower is a stem with a bloom. The pictures have clear parts, through which the blocks behind show.
- Grass and high grass take the colour of the grass block under them where that colour varies from place to place.
- Light and sight pass through grass, high grass and flowers: they do not hide the faces of the blocks beside them and do not darken the corners of the ground they stand on.
- A plant has no collision: the player, creatures and lying items pass through it. The player can still point at it, so it can be broken; it stops the line of pointing like a block.
- Flowers are not replaceable: placing a block where a flower stands is refused, as for a sapling. Grass and high grass are replaceable.
- Grass drops nothing.
- A plant needs the block under it: when that block is broken, the plant on top of it breaks with it and gives its drop, as if the player had broken it.

## Blocks: snow

`specification/BLOCKS.md` (Ground, Crafted blocks), `specification/BIOMES.md` (The MVP biomes, How biomes change with the world).

- Snow is a layer that lies on top of a solid block. It does not change the block it lies on: snow never turns a block into another block kind, and a grass block under snow stays a grass block. Status: operator.
- Snow has 1 to 8 layers. A layer of snow is as high as its number of layers in eighths of a block, so 8 layers are as high as a full block (2 to the power of 3). Eight layers of snow stay snow; they are not the snow block. Status: operator.
- Placing snow on snow adds one layer, up to 8. Status: operator.
- Snow breaks instantly with any tool and by hand. Status: operator.
- Snow gives its drop only to a shovel: broken with a shovel of any material, it drops 1 snowball for each layer, 1 to 8 snowballs; broken by hand or with another tool, it drops nothing. Status: operator.
- The snow block is crafted from 9 snowballs in a 3 by 3 grid ([Recipes: grids and counts](RECIPES.md)). Status: operator; the reference game takes 4 snowballs in a 2 by 2 grid. Status of that fact: reference.
- The snow block, broken with a shovel, drops 9 snowballs, so it gives back what it was made of; this follows from its recipe. Broken by hand or with another tool, it drops nothing. Status: operator.
- Hardness: snow block 0.2, status operator; snow 0.1, status reference, to verify against the live wiki page. The snow block's times follow the rule in [Breaking times](BREAKING-TIMES.md); snow breaks instantly (see above).
- The reference wiki's breaking times for snow do not fit its own hardness values: for example 10.5 seconds for snow by hand, and 11 seconds for the snow block by hand. Status: reference, to verify against the live wiki page. They are recorded only; they are not used.
- Where world generation places snow: where the climate says so ([Climate and snow](BIOMES.md)), that is on the tops of the mountains above their snow line at about level 120; the conifer forest is green for now. No rule forbids snow in the desert; the climate decides it. Status: operator. How many layers lie there, and whether snow lies on the leaves of trees where snow lies, are open. The MVP has no weather, so snow never falls (`proposals/WEATHER.md`). Status: operator; layers and leaves: open.

Open questions:
- How many layers of snow does world generation place where the climate says so: always one, or more?
- Does world generation place snow on the leaves of trees that stand where snow lies?

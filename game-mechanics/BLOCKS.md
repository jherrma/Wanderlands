# Blocks

Block and item ids, block states, block properties, drops and tools, and block shapes. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Ids

`specification/BLOCKS.md`, `specification/ITEMS.md`; the id format is in `AGENTS.md` (`## This repository`, Block and item ids).

- The base game's namespace is `wanderlands`. Every block and item kind of the base game has an id of the form `wanderlands:name`. Status: operator.
- Tree type, facing, growth stage, wet tilled dirt and an open fence gate are states of one kind, never separate ids. Status: operator.
- A block and the item of the same kind have different ids: a block item has its own id, not its block's id. Status: operator.
- Every item id ends in the suffix `_item`, not only the id of a block's item: items that have no block of the same kind, such as tools, food and materials, end in `_item` too. So the id of an item differs from the id of the block of the same kind and shows which of the two it names; for example the block `wanderlands:dirt` and its item `wanderlands:dirt_item`. The suffix uses an underscore, because the id rule (`AGENTS.md`, Block and item ids) allows no hyphen. Status: operator.

## Blocks: ids and states

The block kinds of the MVP (`specification/BLOCKS.md`). The name part of each id is proposed, not yet confirmed: status open, unless a row says otherwise. Every id is in the `wanderlands` namespace.

| Block | Id | States | Status |
|---|---|---|---|
| Air | `wanderlands:air` | none | open |
| Dirt | `wanderlands:dirt` | none | open |
| Grass block | `wanderlands:grass_block` | none | open |
| Tilled dirt | `wanderlands:tilled_dirt` | wet: yes or no | id open; one kind with a wet state: operator |
| Stone | `wanderlands:stone` | none | open |
| Cobblestone | `wanderlands:cobblestone` | none | open |
| Sand | `wanderlands:sand` | none | open |
| Gravel | `wanderlands:gravel` | none | open |
| Bedrock | `wanderlands:bedrock` | none | open |
| Coal ore | `wanderlands:coal_ore` | none | open |
| Copper ore | `wanderlands:copper_ore` | none | open |
| Iron ore | `wanderlands:iron_ore` | none | open |
| Gold ore | `wanderlands:gold_ore` | none | open |
| Diamond ore | `wanderlands:diamond_ore` | none | open |
| Log (oak wood, birch wood, beech wood, pine wood) | `wanderlands:log` | tree type: oak, birch, beech or pine; orientation: upright, along x or along z ([Blocks: log orientation](#blocks-log-orientation)) | id open; one kind with a tree-type state: operator; orientation state: open |
| Leaves (oak leaves, birch leaves, beech leaves, pine needles) | `wanderlands:leaves` | tree type | id open; one kind with a tree-type state: operator |
| Sapling | `wanderlands:sapling` | tree type | id open; one kind with a tree-type state: operator |
| Planks | `wanderlands:planks` | tree type | id open; one kind with a tree-type state: operator |
| Grass | `wanderlands:grass` | none | open |
| High grass | `wanderlands:high_grass` | none | open |
| Flowers (small) | one id per flower kind (see [Flowers](FLOWERS.md)) | none | open |
| Flowers (tall) | one id per flower kind (see [Flowers](FLOWERS.md)) | open: whether the lower and upper block are a state | open |
| Potato crop | `wanderlands:potato_crop` | growth stage | id open; one kind with a growth-stage state: operator; 8 growth stages ([Crops](CROPS.md)): operator |
| Carrot crop | `wanderlands:carrot_crop` | growth stage | as the potato crop |
| Wheat crop | `wanderlands:wheat_crop` | growth stage | as the potato crop |
| Water | `wanderlands:water` | level (see [Water](FLUIDS.md)) | open |
| Lava | `wanderlands:lava` | level (see [Lava](FLUIDS.md)) | open |
| Obsidian | `wanderlands:obsidian` | none | open: proposed, to confirm |
| Fire | `wanderlands:fire` | open: whether how long it has burned is a state | open |
| Workbench | `wanderlands:workbench` | none | open |
| Furnace | `wanderlands:furnace` | open: whether burning is a state | open |
| Torch | `wanderlands:torch` | yes: the side it is set on is a state | open |
| Bed | `wanderlands:bed` | open: its direction and which of its two squares | open |
| Fence | `wanderlands:fence` | none; it joins to the blocks next to it | open |
| Fence gate | `wanderlands:fence_gate` | open: yes or no; its direction is open | id open; one kind with an open state: operator |
| Wooden stairs | `wanderlands:wooden_stairs` | tree type; facing | id open; one kind with a tree-type state and a facing state: operator |
| Stone stairs | `wanderlands:stone_stairs` | facing | id open; one kind with a facing state: operator |
| Glass block | `wanderlands:glass` | none | open: proposed, to confirm |
| Glass pane | `wanderlands:glass_pane` | open: whether holding water is a state; it joins to the blocks next to it | open: proposed, to confirm |

Items with a state (`specification/ITEMS.md`): the log, leaves, sapling, planks and wooden stairs items are each one item kind with a tree-type state. Status: operator. Every other MVP item has no state. Every item id ends in `_item` (see Ids); the rest of each item id is open.

Open questions:
- Does the item of a placeable block share the block's id, or have an id of its own?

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
| Grass | yes | open | passable | a small plant | open | yes | no | no | 0 | reference |
| High grass | yes | open | passable | a taller plant | open | yes | no | no | 0 | reference |
| Flowers (each kind) | yes | yes | passable | a small plant; a tall flower is two blocks high ([Flowers](FLOWERS.md)) | open | open | no | no | 0 | reference |
| Potato crop, carrot crop, wheat crop | yes | yes: planted on tilled dirt from a potato, a carrot or wheat seeds | open | open; it shows its growth stage | open | open | no | no | 0 | reference |
| Water | no | open | passable; the player swims | a fluid with a level ([Water](FLUIDS.md)) | in part | yes | no | no | 0 | reference |
| Lava | no | open | passable | a fluid with a level ([Lava](FLUIDS.md)) | open | open | no | no | 15 | reference |
| Obsidian | yes | yes | solid | full | no | no | no | no | 0 | reference |
| Fire | open | open | passable | open | open | open | no | no | 15 | reference |
| Workbench | yes | yes | solid | full | no | no | yes: opens the 3 by 3 crafting grid | no | 0 | reference |
| Furnace | yes | yes | solid | full | no | no | yes: opens its screen | yes: one input, one fuel and one output slot | 13 while it burns, 0 otherwise | reference |
| Torch | yes | yes, on the side or top of a solid block | passable | a small block | yes | no | no | no | 14 | reference |
| Bed | yes | yes, on a solid block, where both squares are free | solid | 2 by 1 squares; see [Blocks: shapes](#blocks-shapes) | open | no | yes: sets the spawn point; sleeping at night | no | 0 | reference |
| Fence | yes | yes, on a solid block | solid | joins to the solid blocks next to it; see [Blocks: shapes](#blocks-shapes) | open | no | no | no | 0 | reference |
| Fence gate | yes | yes, on a solid block | solid while closed, passable while open | as the fence while closed; see [Blocks: shapes](#blocks-shapes) | open | no | yes: opens and closes | no | 0 | reference |
| Wooden stairs (every tree type) | yes | yes; faces the player who placed it | solid | a step | open | no | no | no | 0 | reference |
| Stone stairs | yes | yes; faces the player who placed it | solid | a step | open | no | no | no | 0 | reference |
| Glass block | yes | yes | solid | full | yes, with no loss of light | no | no | no | 0 | original |
| Glass pane | yes | yes; it can share its place with water | solid where its sheet is; the open part of its square is passable | a thin upright post that joins sideways to panes, glass blocks and full solid blocks | yes | no | no | no | 0 | original |

Open questions:
- Can the player place a grass block, an ore block, grass or high grass? The goal states name no item of a grass block, grass or high grass. An ore block is a furnace input (`specification/RECIPES.md`), so an item of it exists, but no goal state says how a player in survival mode gets one, since a broken ore gives its ore item, not the block.
- Can the player place water or lava, by pouring a bucket? `specification/ITEMS.md` (Open questions) leaves pouring open; [Lava](FLUIDS.md) says lava is placed only from a bucket (status: reference). The cells stay open until pouring is decided.
- Can the player break fire, and place a block in its place (`specification/FIRE.md`, Open questions)? Can the player place fire at all (no tool lights fire yet)?
- Are leaves solid, are they full, and are they replaceable? `specification/FLUIDS.md` says leaves stop water; no goal state says whether the player stands on them or walks through them.
- The shape of tilled dirt, and whether it lets light through.
- Are crops passable and replaceable, and what shape do they have at each growth stage?
- Are flowers replaceable, as high grass is?
- Is lava replaceable, so that placing a block in still or flowing lava removes it?
- Which of these let light and sight pass: lava, grass, high grass, flowers, saplings, crops, fire, the bed, the fence, the fence gate and both stairs? Tilled dirt is listed above.

## Blocks: drops and tools

`specification/BLOCKS.md` (Breaking rules, The MVP block kinds), `specification/ITEMS.md` (Tools, Tool tiers), [Breaking times](BREAKING-TIMES.md).

What each block kind drops, which tool it needs to drop anything, which tool class breaks it faster, its hardness and its time by hand. The time with each tool of each material is in the table of [Breaking times](BREAKING-TIMES.md), which also states the rule that makes each time from the hardness and the tool's speed. Times are in seconds and are not powers of two ([Breaking times](BREAKING-TIMES.md) says why). Items are named by their plain names; their ids end in `_item` (see Ids) and are otherwise open; they belong to the item list (`specification/ITEMS.md`). "Itself" means the item of the same block kind and, for the tree-type blocks, of the same tree type. A drop is one item unless the row gives a count. In creative mode every breakable block breaks at once (`specification/GAME-MODES.md`).

| Block | Drop | Needs, to give its drop | Faster with | Hardness | Time by hand |
|---|---|---|---|---|---|
| Dirt | itself | nothing: the hand gives it | shovel | 0.5 | 0.75 |
| Grass block | dirt | nothing | shovel | 0.6 | 0.9 |
| Tilled dirt | dirt | nothing | shovel | 0.5 | 0.75 |
| Stone | cobblestone | a pickaxe of any material | pickaxe | 1.5 | 7.5, no drop |
| Cobblestone | itself | a pickaxe of any material | pickaxe | 2 | 10, no drop |
| Sand | itself | nothing | shovel | 0.5 | 0.75 |
| Gravel | itself | nothing | shovel | 0.6 | 0.9 |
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
| Grass | open | nothing | none | 0 | at once |
| High grass | 1 wheat seeds with a chance of 50 percent, otherwise nothing ([Crops](CROPS.md)) | nothing | none | 0 | at once |
| Flowers (each kind) | itself | nothing | none | 0 | at once |
| Potato crop | grown: 3 to 4 potatoes ([Crops](CROPS.md)); not grown: open | nothing | none | 0 | at once |
| Carrot crop | grown: 3 to 4 carrots; not grown: open | nothing | none | 0 | at once |
| Wheat crop | grown: 2 to 3 wheat seeds and 2 to 3 wheat; not grown: 1 wheat seeds | nothing | none | 0 | at once |
| Water, lava | cannot be broken | | | | |
| Obsidian | itself ([Obsidian](OBSIDIAN.md)) | a diamond pickaxe | pickaxe | 50 | 250, no drop |
| Fire | nothing | nothing | none | 0 | at once |
| Workbench | itself, always | nothing | axe | 2.5 | 3.75 |
| Furnace | itself, and every item in its slots | nothing | pickaxe | 3.5 | 5.25 |
| Torch | itself | nothing | none | 0 | at once |
| Bed | itself | nothing | none | 0.2 | 0.3 |
| Fence | itself | nothing | axe | 2 | 3 |
| Fence gate | itself | nothing | axe | 2 | 3 |
| Wooden stairs (every tree type) | itself | nothing | axe | 2 | 3 |
| Stone stairs | itself with a pickaxe; nothing otherwise | a pickaxe of any material | pickaxe | 1.5 | 7.5, no drop |
| Glass block | itself, whatever breaks it | itself | none | 0.3 | 0.45 |
| Glass pane | nothing, whatever breaks it (Silk Touch is not in the MVP) | nothing | none | 0.3 | 0.45 |

"Nothing" in the Needs column means the hand gives the drop, and a tool of the faster class only makes it quicker. A tool of another class, the hoe, the scissors and the sword included, works like the hand. A pickaxe too weak for a block breaks it in the time of its own material and gives no drop ([Breaking times](BREAKING-TIMES.md)). "None" in the Faster column means every tool takes the hand time (`specification/ITEMS.md`, Tools).

Open questions:
- Do planks and saplings drop themselves? The goal states call them soft blocks that give their drop by hand, but do not name the drop.
- What does grass drop, if anything?
- How many items does each ore drop? The goal states name the item, not the count.
- How does a player get a leaves block as an item? `specification/ITEMS.md` lists leaves among the block items, but broken leaves give only a sapling or sticks.
- Resolved: the axe breaks wooden stairs, the fence and the fence gate faster, as it does logs and planks. Status: operator.
- Which tool class, if any, breaks tilled dirt faster? `specification/ITEMS.md` (Tools) says every block it does not list takes the same time with every tool; `specification/BLOCKS.md` (Open questions) asks this for tilled dirt.
- Resolved: stone stairs are faster with the pickaxe and give their drop only to a pickaxe, as the table above says. Status: operator.

## Blocks: log orientation

`specification/BLOCKS.md` (Trees, Log orientation), `specification/PLAYER.md` (Breaking and placing blocks). Status of this section: open, awaiting the operator's confirmation.

- A log has one of three orientations: upright (along y), along x or along z.
- Faces: the two faces of the log that face along its orientation show the rings (the log's top texture); the other four faces show the bark (the log's side texture), with the bark running along the orientation. An upright log shows rings on its top and bottom and bark on its four upright faces.
- The logs of a grown tree are upright.
- Placing: compare the block place the log is placed in with the block place of the player's feet. If both are in the same column (the same x and the same z), the log is upright: it is placed straight above or below the player. Otherwise it lies along x if its place is farther from the player along x than along z, and along z if it is farther along z.
- Tie: when its place is as far from the player along x as along z, the log lies along x. Status: open.
- A placed log keeps its orientation; nothing turns it.

## Blocks: shapes

- A block is 1 by 1 by 1 metre (`specification/WORLD.md`). Status: reference.
- The fence's collision is 1.5 blocks high; its model is 1 block high. Status: reference.
- A closed fence gate's collision is 1.5 blocks high, like the fence's.
- The bed's footprint is 2 by 1 squares; its model is 0.5 blocks high, and its collision fills the full block height of 1.

# Blocks

Block and item ids, block states, and block shapes. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Ids

`specification/BLOCKS.md`, `specification/ITEMS.md`; the id format is in `AGENTS.md` (`## This repository`, Block and item ids).

- The base game's namespace is `wanderlands`. Every block and item kind of the base game has an id of the form `wanderlands:name`. Status: operator.
- Tree type, facing, growth stage, wet tilled dirt and an open fence gate are states of one kind, never separate ids. Status: operator.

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
| Log (oak wood, birch wood, beech wood, pine wood) | `wanderlands:log` | tree type: oak, birch, beech or pine | id open; one kind with a tree-type state: operator |
| Leaves (oak leaves, birch leaves, beech leaves, pine needles) | `wanderlands:leaves` | tree type | id open; one kind with a tree-type state: operator |
| Sapling | `wanderlands:sapling` | tree type | id open; one kind with a tree-type state: operator |
| Planks | `wanderlands:planks` | tree type | id open; one kind with a tree-type state: operator |
| Grass | `wanderlands:grass` | none | open |
| High grass | `wanderlands:high_grass` | none | open |
| Flowers | one id per flower kind (see [Flowers](WORLD.md)) | none | open |
| Potato crop | `wanderlands:potato_crop` | growth stage | id open; one kind with a growth-stage state: operator; the number of stages is open |
| Carrot crop | `wanderlands:carrot_crop` | growth stage | as the potato crop |
| Wheat crop | `wanderlands:wheat_crop` | growth stage | as the potato crop |
| Water | `wanderlands:water` | level (see [Water](FLUIDS.md)) | open |
| Lava | `wanderlands:lava` | level (see [Lava](FLUIDS.md)) | open |
| Obsidian | `wanderlands:obsidian` | none | open: proposed, to confirm |
| Fire | `wanderlands:fire` | open: whether how long it has burned is a state | open |
| Workbench | `wanderlands:workbench` | none | open |
| Furnace | `wanderlands:furnace` | open: whether burning is a state | open |
| Torch | `wanderlands:torch` | open: whether the side it is set on is a state | open |
| Bed | `wanderlands:bed` | open: its direction and which of its two squares | open |
| Fence | `wanderlands:fence` | none; it joins to the blocks next to it | open |
| Fence gate | `wanderlands:fence_gate` | open: yes or no; its direction is open | id open; one kind with an open state: operator |
| Wooden stairs | `wanderlands:wooden_stairs` | tree type; facing | id open; one kind with a tree-type state and a facing state: operator |
| Stone stairs | `wanderlands:stone_stairs` | facing | id open; one kind with a facing state: operator |
| Glass block | `wanderlands:glass` | none | open: proposed, to confirm |
| Glass pane | `wanderlands:glass_pane` | open: whether holding water is a state; it joins to the blocks next to it | open: proposed, to confirm |

Items with a state (`specification/ITEMS.md`): the log, leaves, sapling, planks and wooden stairs items are each one item kind with a tree-type state. Status: operator. Every other MVP item has no state. The item ids are open.

Open questions:
- Does the item of a placeable block share the block's id, or have an id of its own?

## Blocks: shapes

- A block is 1 by 1 by 1 metre (`specification/WORLD.md`). Status: reference.
- The fence's collision is 1.5 blocks high; its model is 1 block high. Status: reference.
- A closed fence gate's collision is 1.5 blocks high, like the fence's.
- The bed's footprint is 2 by 1 squares; its model is 0.5 blocks high, and its collision fills the full block height of 1.

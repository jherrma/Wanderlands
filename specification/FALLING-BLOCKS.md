# Falling blocks

This file states which blocks fall, when they fall, how they land and stack, and what happens when they are broken or fall into water. It is part of the MVP (`SPECIFICATION.md`). Numbers, such as how fast a block falls, live in `game-mechanics/`; its index is `game-mechanics/README.md`.

## Which blocks fall

- In the MVP two block kinds fall: sand and gravel (`BLOCKS.md`).
- Every other MVP block stays where it is placed or made, whatever is below it.

## When a block falls

- A falling block falls when the place directly below it holds air, water or a replaceable block such as grass.
- It starts to fall when that happens: when the player breaks the block below it, or places sand or gravel over such a place.
- A freshly made world is at rest. Sand or gravel that world generation leaves over a cave or other open space stays where it is until a block next to it changes; then it falls.
- While it falls, the block moves down visibly and smoothly. It is not in the grid while it falls, and the place it left is air.
- When a block that a torch is set on starts to fall, on its top or on one of its sides, the torch breaks and leaves its drop as an item where it stood, as if the player had broken it (`BLOCKS.md`, Torch). No torch is left hanging in the air.

## Columns

- When a block in a column of sand or gravel starts to fall, every falling block resting on it falls too. The column comes down together and lands in the same order, one block on top of the other.
- A column never loses or gains blocks by falling.

## How a block lands

- A falling block passes through air and water and through replaceable blocks, which it removes.
- It lands in the last free place above the first block it cannot pass, such as a solid block or bedrock, and becomes a placed block again. Bedrock is always at the bottom, so every falling block lands (`WORLD.md`).
- If the first block it cannot pass is a bed, or is passable but not replaceable, such as a torch or a sapling, the falling block does not land. It breaks and leaves its drop as an item, as if the player had broken it (`BLOCKS.md`). The bed, torch or sapling stays.
- A landed block stacks like any placed block. Sand on sand, gravel on sand and sand on gravel are all allowed.

## Breaking falling blocks

- Sand and gravel are broken like any other block: by hand, or faster with a shovel (`ITEMS.md`). Sand drops itself. Gravel drops itself or, now and then, a flint instead (`ITEMS.md`, Flint); the chance is in `game-mechanics/BLOCKS.md` (Blocks: drops and tools).
- Breaking a block under a column makes the whole column above it fall by one or more places, as above.
- A block cannot be broken while it is falling.

## Falling into water

- Water does not hold up a falling block (`FLUIDS.md`). Sand or gravel that falls into water sinks through it.
- Where it comes to rest, the block takes the place of the water, whether still or flowing. Water around it does not flow into its place.
- Flowing water that the landed block cut off from its still water dries up (`FLUIDS.md`).

## The player and falling blocks

- The player can stand on a falling block before it falls. When it falls, the player falls too, as with any block that disappears from under them (`PLAYER.md`).
- A falling block that lands on the player hurts the player. The block and the player then overlap, and the player keeps taking damage until the player moves out of the block that landed on them. How much damage is data in `game-mechanics/FALLING-BLOCKS.md`.

## Rules

- Falling blocks behave the same in survival and in creative mode (`GAME-MODES.md`).
- A block that is falling when the world is saved is never lost or doubled: after the world is loaded it goes on falling or has landed where it would have landed (`WORLD.md`).
- A falling block saved between two places is stored at the next whole block up from where it is. Saved at 3.54 above the floor, it is stored at 4, and after the world is loaded it is at 4 and goes on falling from there, since nothing holds it up (`WORLD.md`).
- The same blocks and the same changes give the same result on every platform (`PLATFORMS.md`).

## Open questions

- None open.

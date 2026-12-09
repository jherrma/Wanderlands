# Blocks

This file states what blocks are, which properties a block can have and which block kinds the MVP has. It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `GAME-SPEC.md`, which the operator writes.

## What a block is

- The world is made of blocks of the same size, set in a grid (`WORLD.md`).
- Every place in the world holds one block. Empty space is air.
- Every block kind has a name of our own or a plain word (`ORIGINALITY.md`).

## Properties a block can have

Each block kind states which of these properties it has.

- **Breakable:** the player can break it. In survival mode breaking takes time, which depends on the block and the tool (`ITEMS.md`). In creative mode every breakable block breaks at once (`GAME-MODES.md`). Some blocks, such as the bottom of the world, cannot be broken.
- **Drops:** what a broken block leaves behind. Some blocks drop nothing unless the right tool is used (see Breaking rules below).
- **Placeable:** the player can place it from the inventory. A block is placed against a side of another block, never inside the player. In creative mode placing a block does not use up the item (`GAME-MODES.md`).
- **Solid or passable:** the player stands on solid blocks and cannot walk through them. Passable blocks, such as grass and high grass, can be walked through.
- **Shape and collision:** most blocks fill their whole square. Some blocks look smaller or larger than the space they block, as the bed and the fence do (see Crafted blocks below); for the player and for creatures, a block blocks the space its collision fills, whatever its look.
- **Transparent:** light and sight pass through it, fully or in part.
- **Replaceable:** placing a block in its place removes it, as with high grass.
- **Usable:** using it does something, as the workbench and the furnace open a screen (`RECIPES.md`), the bed sets the spawn point (`PLAYER.md`) and a fence gate opens and closes. The player uses a block with the right mouse button (`CONTROLS.md`).
- **Holds items:** it keeps items in its own slots after the player closes its screen and walks away, as the furnace does. The items are saved with the world (`WORLD.md`).

## Breaking rules

These goals say which blocks the hand can break, which blocks need a pickaxe to give their drop, and which pickaxe material each ore needs. How long each tool takes on each block is data in `GAME-SPEC.md` (Breaking times); which tool class is faster on which block kind is in `ITEMS.md`.

- **The hand breaks every breakable block**, slowly or fast according to the block.
- **Soft blocks give their drop by hand.** Dirt, grass block, tilled dirt, grass, high grass, flowers, crops, leaves, sand, gravel, the logs and planks of every tree type, saplings, torches, the workbench, the furnace, the bed, the fence and the fence gate give their drop when broken by hand. A shovel, an axe or a pickaxe only makes it faster.
- **Stone and ores give their drop only to a pickaxe.** Stone and cobblestone broken by hand take very long and give nothing, not even cobblestone. An ore broken by hand takes very long and gives nothing.
- **A pickaxe too weak breaks the block, with no drop.** A pickaxe too weak for the block breaks it in the time that its material has in the Breaking times table of `GAME-SPEC.md`, and gives no drop. A tool of another class than the block's works like the hand.
- **Which pickaxe an ore needs.** A wood, stone or copper pickaxe gives the drop of stone, cobblestone, coal ore, copper ore and iron ore, but not of gold ore or diamond ore; it breaks those in the time of its own material and gives no drop. An iron, gold or diamond pickaxe gives the drop of every ore. The tiers are in `ITEMS.md`.
- **Never broken:** bedrock and water cannot be broken.

## The MVP block kinds

These are goals; the full list and every number are data in `GAME-SPEC.md`.

### Ground

- **Dirt.** Solid and breakable. Drops itself. A hoe turns it into tilled dirt (`ITEMS.md`).
- **Grass block.** Dirt with grass on top. It makes up the surface of green land. Breaking it gives dirt. A hoe turns it into tilled dirt.
- **Tilled dirt.** A soil block: dirt worked with a hoe. It is the hoe's result, made from dirt or a grass block. Crops are planted on it (see Plants below). It does not occur in the world by itself.
- **Stone.** The main block under the ground. It needs a pickaxe to give cobblestone. Broken by hand, it takes very long and gives nothing.
- **Cobblestone.** Broken stone. Solid, placeable. It needs a pickaxe to give itself; broken by hand it gives nothing. It is the block the player builds with and crafts stone tools from. It does not occur in the world by itself.
- **Sand.** Found on beaches and in deserts. It falls when nothing holds it up (`FALLING-BLOCKS.md`).
- **Gravel.** Found in pockets under the ground and on sea floors. It falls when nothing holds it up (`FALLING-BLOCKS.md`).
- **Bedrock.** The bottom layer of the world. It cannot be broken, and it cannot be placed (`WORLD.md`).

### Ores

Ores are hidden in stone and are found by digging and in caves (`WORLD.md`). Each needs a pickaxe of a suitable material to give its drop (`ITEMS.md`).

- **Coal ore.** Drops coal. A pickaxe of any material gives the drop.
- **Copper ore.** Drops raw copper. A pickaxe of any material gives the drop.
- **Iron ore.** Drops raw iron. A pickaxe of any material gives the drop.
- **Gold ore.** Drops raw gold. An iron, gold or diamond pickaxe gives the drop.
- **Diamond ore.** Drops diamond, a rare gem. An iron, gold or diamond pickaxe gives the drop.

Broken by hand, an ore block takes very long and gives no drop. Broken with a pickaxe too weak for it, it breaks in the time of that pickaxe's material and gives no drop (see Breaking rules).

### Trees

A tree is a trunk of log blocks with a crown of leaf blocks. Trees grow on grass and dirt. The MVP has four tree types: the oak, the birch, the beech and the pine. A tree has no name shown to the player; its wood and planks do (see below). Which biome grows which tree type is in `BIOMES.md`.

- **Tree type rule.** Every tree type has its own four blocks: a log, planks, leaves and a sapling. Each looks like its tree, so the player can tell the woods apart in the world and in the inventory. Tree types differ only in their look and in the sapling they drop. In everything else, their blocks behave the same way.
- **Names.** The log of each tree type is named for its tree: oak wood, birch wood, beech wood and pine wood. The planks are oak planks, birch planks, beech planks and pine planks.
- **Oak.** Its blocks are oak wood, oak planks, leaves and the sapling below.
- **Log.** The trunk block. Breaking it drops the log itself, from which planks are crafted (`RECIPES.md`).
- **Leaves.** Passable to light in part. Breaking leaves may give saplings or sticks. Leaves decay with some randomness, so that they do not all vanish at the same moment. They decay only when they are not connected to any log through other leaves; leaves that are connected stay. When leaves decay, they are removed like broken leaves. The chance and the connection distance are open numbers in `GAME-SPEC.md`.
- **Sapling.** A small passable plant. Placed on grass block or dirt, it grows into a tree after a while. The growth time has some randomness, so that saplings planted together do not all grow at the same moment. The growth time is an open number in `GAME-SPEC.md`. Bonemeal applied to a sapling turns it at once into a grown tree of the sapling's own tree type (`ITEMS.md`).
- **A tree with no room.** When a sapling grows into a tree, by time or by bonemeal, and other blocks are in the way, the tree still grows, but it fills only the empty space (air and other replaceable space). It never destroys or replaces another block. Bonemeal used this way is used up.
- **Birch.** A slim tree with a pale trunk and a light crown. Its blocks are birch wood, birch planks, birch leaves and the birch sapling.
- **Beech.** A broad tree with a smooth grey trunk and a dense, wide crown. Its blocks are beech wood, beech planks, beech leaves and the beech sapling.
- **Pine.** A tall, narrow tree with a dark trunk and a pointed crown of needles. Its blocks are pine wood, pine planks, pine needles (its leaves) and the pine sapling.
- **Logs of every tree type** behave the same: breaking one drops the log itself, and planks of the same tree type are crafted from it (`RECIPES.md`). A log of any tree type burns to charcoal in the furnace (`RECIPES.md`).
- **Leaves of every tree type** behave the same: breaking them may give a sapling of their own tree type or sticks, and they decay in the same way.
- **Saplings of every tree type** behave the same, with the same randomness in their growth time. Each tree type has its own sapling, which grows into a tree of its own type (`BIOMES.md`).

### Plants

- **Grass.** A passable plant that grows on a grass block. The player can walk through it and break it by hand.
- **High grass.** A taller plant like grass. It is a plant, not a block of ground: passable, replaceable and broken by hand.
- **Flowers.** Small passable plants of some kinds, each with its own look. A flower can be placed and broken. Which kinds the MVP has is data in `GAME-SPEC.md`.
- **Crops: potatoes, carrots and wheat.** origin: reference (crops planted on worked soil). A crop is planted on tilled dirt. Wheat is planted from wheat seeds (`ITEMS.md`). It grows over time through stages the player can see, and when it is grown the player harvests it by breaking it, which gives its produce (`ITEMS.md`). What a crop gives when it is broken before it is grown is an open question below. The growth time is an open number in `GAME-SPEC.md`; whether a crop needs water nearby is an open question below. Bonemeal applied to a crop, planted wheat seeds included, makes it fully grown at once, and the bonemeal is used up (`ITEMS.md`).

### Water

- **Water.** Fills seas and lakes up to sea level. The player swims in it. It is a fluid: it flows into openings next to it and spreads (`FLUIDS.md`). It is passable, transparent in part and replaceable, and cannot be broken. Whether and how the player takes water up with a bucket is an open question in `ITEMS.md`.

### Crafted blocks

- **Planks.** Crafted from logs. Placeable and used for building and crafting. Each tree type has its own planks (see Trees), crafted from its own log; they look different, do not stack together, and are used in the same recipes.
- **Workbench.** Crafted from planks. Usable: using it opens the larger crafting grid (`RECIPES.md`). It is the one crafting station of the MVP, and the place where every tool is made.
- **Furnace.** The furnace: the station that uses heat. origin: reference (a smelting station). Crafted from cobblestone at the workbench (`RECIPES.md`). The player places it like any block, on or against a solid block; it is solid and a soft block: the hand breaks it and gets it back, and a pickaxe breaks it faster (`ITEMS.md`). Usable: using it opens its screen. It has exactly three slots: one input slot (the thing to be heated: raw metal, a log, dough or food), one fuel slot and one output slot (the result: an ingot, charcoal, bread or cooked food). The fuel slot holds a whole stack of fuel. The output slot stacks results of the same kind, up to the stack limit of that item (`ITEMS.md`). It burns every burnable item as fuel, not only coal and charcoal (`RECIPES.md`). While it burns, it uses up fuel, turns the input into the output over time, looks lit and gives light like a torch (see Light). Its screen shows a progress indicator for how far the current burn has got. If the player takes the item out of the furnace before the burn is complete, the progress of that burn is discarded. It keeps its items, and keeps burning, after the player closes its screen and walks away (see the open questions). When the furnace is broken, the items in it are dropped. It is not a crafting grid; what it makes is in `RECIPES.md`.
- **Torch.** A small, passable, placeable block the player sets on the side or top of a solid block. It is a light source: it lights the blocks around it, so caves and the night are not fully dark, and hostile creatures do not appear on the blocks it lights (`MOBS.md`). It is breakable at once by hand and drops itself. A torch placed in water is destroyed, and the water drops the torch as an item. Crafted from coal or charcoal and a stick (`RECIPES.md`).
- **Bed.** origin: reference (a bed that sets where the player returns). Crafted from planks and wool at the workbench (`RECIPES.md`). The player places it like any block, on a solid block. It is breakable by hand and drops itself. Usable: using it sets the player's spawn point to the bed (`PLAYER.md`). Its footprint is two by one squares: it takes two squares of the grid side by side, so the player can place it only where both squares are free. A placed bed goes out in a straight line in front of the player: it lies in the direction the player faces when placing it, from the square the player points at to the next square further away from the player. Its model is half a block high, but for collision it fills the entire block height, so the player and creatures cannot pass through it or over it as if it were a half block. It burns as fuel in the furnace (`RECIPES.md`). Whether the player can sleep in it is an open question below.
- **Fence.** origin: reference (a fence that pens animals in). Crafted from sticks and planks at the workbench (`RECIPES.md`). There is one fence, whatever the tree type of its planks: fences made from different woods are the same block and the same item. The player places it like any block, on a solid block. It is breakable by hand and drops itself. Its model is one block high, but its collision is higher than one block, so neither the player nor any creature can jump over it (`CONTROLS.md`, `MOBS.md`). How high its collision reaches is in `GAME-SPEC.md` (Blocks: shapes). A fence joins only to solid blocks next to it: to another fence, so a row of fences forms one connected fence, and to other solid blocks and walls. It does not join to blocks that are not solid, such as a torch or a plant, and it does not join to doors or chests. It burns as fuel in the furnace (`RECIPES.md`).
- **Fence gate.** origin: reference (a gate in a fence). A gate set in a line of fences. Usable: the player opens and closes it with the right mouse button (`CONTROLS.md`); while it is open, the player and creatures can walk through it (`MOBS.md`). While it is closed, no creature can pass through it, and neither the player nor any creature can jump over it, as with a fence (`CONTROLS.md`, `MOBS.md`). It is made of wood. There is one fence gate, whatever wood it is made from. The player places it like any block, on a solid block. It is breakable by hand and drops itself. It burns as fuel in the furnace (`RECIPES.md`). It is crafted at the workbench from sticks and planks (`RECIPES.md`).

### Light

- The world is lit from the sky by a sun by day and a moon by night (`WORLD.md`). Daylight from the sun is bright; the light of the moon at night is dim, so the night is dark but not black. Under the ground and indoors, sky light does not reach.
- Every place in the world has a light level: how brightly it is lit, by the sky and by blocks that give light. Hostile creatures appear only where the light level falls below a certain value, and only when the difficulty is easy or higher (`MOBS.md`, `DIFFICULTY.md`). That value is an open number in `GAME-SPEC.md`.
- Light is also a property of a block. A block that gives light lights the blocks around it, the more strongly the nearer they are. The MVP has two such blocks: the torch, and the furnace while it burns. How far their light reaches is data in `GAME-SPEC.md`.
- A torch in the player's hand lights the blocks around the player in the same way (`PLAYER.md`).
- A torch under water gives no light, whether placed or held. A placed torch is destroyed by water (see Torch above); a held torch gives no light while the player is under water (`PLAYER.md`).

## Rules for every block

- Breaking and placing a block changes the world for the player at once, and the change is saved (`WORLD.md`).
- Breaking or placing a block can set water flowing or sand and gravel falling next to it (`FLUIDS.md`, `FALLING-BLOCKS.md`).
- A block never changes by itself in the MVP, except a sapling that grows (filling only empty space), a crop that grows, leaves that decay, a burning furnace whose items change as it works, water that flows (`FLUIDS.md`) and sand and gravel that fall (`FALLING-BLOCKS.md`).

## Not in the MVP

The blocks of station cooking, crops beyond potatoes, carrots and wheat, soil beyond tilled dirt, storage, travel, decoration and puzzles are in `proposals/FOOD-AND-MEOWLANDS-FEATURES.md`.

## Open questions

- Does the MVP need a lit-up block other than the torch and the furnace, such as a lantern? (Torches are in the MVP; this asks about further light sources.)
- Stairs: the player can walk up stairs without jumping (`CONTROLS.md`), but stairs are not yet a block of the MVP list. Are they in the MVP, and what do they look like and cost?
- Are the oak's leaves and sapling shown to the player as "leaves" and "sapling", or as "oak leaves" and "oak sapling", like those of the other tree types?
- Does a furnace keep working while no player is near, or only while its part of the world is loaded?
- Does a crop need water nearby to grow? How long does it take to grow? (A number for `GAME-SPEC.md`.)
- Wheat is planted from wheat seeds. What does the player plant to grow potatoes and carrots (for example a potato or a carrot itself)? Where does the player get wheat seeds, and where does the player find the first seeds, potatoes and carrots?
- What does a crop give when it is broken before it is grown?
- What do high grass and flowers drop when broken?
- What does tilled dirt drop when broken, does it turn back into dirt by itself, and which tool class breaks it faster?
- Can the player sleep in the bed to pass the night, or does using it only set the spawn point?

## Sources

- Operator brief, 2026-12-09, and the MVP decision of the operator (basic resources).
- Operator decision, 2026-12-09: birch, beech and pine are in the MVP, each with its own log, planks, sapling and leaves.
- Operator decision, 2026-12-09: a furnace is in the MVP; it smelts ore into ingots and burns wood into charcoal; torches are made from coal or charcoal.
- Operator decisions, 2026-12-09 (later): a pickaxe too weak breaks a block in its material's time with no drop; a torch in water is destroyed and dropped by the water; leaves decay with some randomness when not connected to a log; saplings grow with some randomness; the furnace has one input, one fuel and one output slot, shows burn progress, discards progress when an item is taken out early, and drops its items when broken.
- Operator answers, 2026-12-09 (open questions): broken stone is named cobblestone; trees have no shown name, their wood and planks are named per tree type; tree types differ only in look and sapling; flowers, high grass, potatoes, carrots, wheat, the hoe and tilled dirt are in the MVP; sun, moon, day and night are in the MVP; the furnace breaks by hand, gives light while burning, takes a whole stack of fuel and stacks its output; a gold pickaxe reaches gold and diamond ore; copper reaches what stone reaches; creative mode breaks blocks at once and placing uses up nothing.
- Operator answers, 2026-12-09 (second round): bonemeal turns a sapling into a tree of its own type and makes a crop grown at once; the bed, from planks and wool at the workbench, sets the spawn point; a torch under water gives no light.
- Operator answers, 2026-12-09 (third round): the bed's footprint is two by one squares, its model half a block high, and its collision the full block height; the bed burns as fuel; a tree with no room fills only the empty space and destroys nothing; fences cannot be jumped over, with a collision higher than their one-block model; fences are made from sticks and planks at the workbench; bonemeal on saplings and seeds is used up.
- Operator answers, 2026-12-09 (fourth round): fence gates exist; a fence next to another fence joins to it; fences and fence gates burn as fuel; a placed bed goes out in a straight line in front of the player, in the direction the player faces; hostile creatures appear when the light level falls below a value, on easy or higher.
- Operator answers, 2026-12-09 (fifth round): the fence is made from sticks and planks in the reference game's fence arrangement (the amounts are in `GAME-SPEC.md`); there is one fence and one fence gate, whatever the wood; fences join to other blocks and walls; creatures cannot pass through a closed fence gate.
- Operator answers, 2026-12-09 (sixth round): a fence joins only to solid blocks, not to doors or chests; a closed fence gate cannot be jumped over, like a fence, and creatures can walk through an open one; the fence gate's inputs and arrangement follow the reference game's fence gate recipe (Minecraft), to be confirmed in `GAME-SPEC.md`.
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

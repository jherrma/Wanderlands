# Blocks

This file states what blocks are, which properties a block can have and which block kinds the MVP has. It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `game-mechanics/README.md`, which the operator writes.

## What a block is

- The world is made of blocks of the same size, set in a grid (`WORLD.md`).
- Every place in the world holds one block. Empty space is air.
- Every block kind has a name of our own or a plain word (`ORIGINALITY.md`).
- Every block kind has exactly one stable id that never changes. Saves, the network and data files always name a block kind by its full id: its namespace and its name. The namespace belongs to whatever defines the kind, the base game or a feature pack, and a name is unique within its namespace. The ids of the MVP block kinds are data in `game-mechanics/BLOCKS.md` (Ids, Blocks: ids and states).
- A block kind can have states: variants of the one kind, such as the tree type of a log, the orientation of a log, the facing of a stair, the growth stage of a crop, wet or dry tilled dirt, and an open or closed fence gate. A variant is a state of its kind, never a separate kind with its own id.

## Properties a block can have

Each block kind states which of these properties it has.

- **Breakable:** the player can break it. In survival mode breaking takes time, which depends on the block and the tool (`ITEMS.md`). In creative mode every breakable block breaks at once (`GAME-MODES.md`). Some blocks, such as the bottom of the world, cannot be broken.
- **Drops:** what a broken block leaves behind, named by the full id of each item (`ITEMS.md`). Some blocks drop nothing unless the right tool is used (see Breaking rules below).
- **Placeable:** the player can place it from the inventory. A block is placed against a side of another block, never inside the player. In creative mode placing a block does not use up the item (`GAME-MODES.md`).
- **Solid or passable:** the player stands on solid blocks and cannot walk through them. Passable blocks, such as grass and high grass, can be walked through.
- **Shape and collision:** most blocks fill their whole square. Some blocks look smaller or larger than the space they block, as the bed and the fence do (see Crafted blocks below); for the player and for creatures, a block blocks the space its collision fills, whatever its look.
- **Transparent:** light and sight pass through it, fully or in part.
- **Replaceable:** placing a block in its place removes it, as with high grass.
- **Usable:** using it does something, as the workbench and the furnace open a screen (`RECIPES.md`), the bed sets the spawn point (`PLAYER.md`) and a fence gate opens and closes. The player uses a block with the right mouse button (`CONTROLS.md`).
- **Holds items:** it keeps items in its own slots after the player closes its screen and walks away, as the furnace does. The items are saved with the world (`WORLD.md`).

## Breaking rules

These goals say which blocks the hand can break, which blocks need a pickaxe to give their drop, and which pickaxe material each ore needs. How long each tool takes on each block is data in `game-mechanics/BREAKING-TIMES.md` (Breaking times); which tool class is faster on which block kind is in `ITEMS.md`.

- **The hand breaks every breakable block**, slowly or fast according to the block.
- **Every block has a hardness.** Each block kind has its own hardness, and the harder a block is, the longer it takes to break, by hand and with every tool. Every breaking time follows from the block's hardness and what breaks it, by one rule for all blocks; no block has a time of its own outside that rule. A block with no hardness breaks at once. The hardness of each block kind and the rule are data in `game-mechanics/BREAKING-TIMES.md` (Hardness and tool speed).
- **Breaking without the needed tool is much slower.** A block that needs a tool to give its drop takes much longer to break, and gives nothing, when the hand or a tool that cannot collect it breaks it.
- **Each tool material has one speed.** A tool of the block's faster class breaks it faster in proportion to its material's speed, which is the same for the pickaxe, the axe, the shovel and the hoe of that material. On a block of another class, a tool is no faster than the hand.
- **Breaking ends on a whole tick.** A breaking time is never shorter than the rule gives: it is rounded up to the next game tick.
- **Some tools break some blocks faster than the hand.** The pickaxe breaks stone and ores faster than the hand, the axe breaks wood blocks faster, and the shovel breaks dirt, sand and the snow block faster (snow breaks at once, by hand and with any tool). Within each of these tool classes, each material breaks its blocks faster than the material below it: a stone tool is faster than a wood tool, a copper tool faster than a stone tool, an iron tool faster than a copper tool, and a diamond tool faster than an iron tool (`ITEMS.md`, Tool tiers).
- **Soft blocks give their drop by hand.** Dirt, grass block, tilled dirt, grass, high grass, flowers, crops, sand, gravel, the logs and planks of every tree type, saplings, torches, the workbench, the furnace, the bed, the fence, the fence gate and the wooden stairs give their drop when broken by hand. Leaves give their drop only to the scissors, and stone stairs only to a pickaxe; the hand or another tool breaks them and they give nothing. A shovel, an axe or a pickaxe only makes it faster.
- **Snow and the snow block give their drop only to a shovel.** Snow and the snow block broken by hand or with another tool give nothing. A shovel of any material gives their drop.
- **Stone and ores give their drop only to a pickaxe.** Stone and cobblestone broken by hand take very long and give nothing, not even cobblestone. An ore broken by hand takes very long and gives nothing.
- **A pickaxe too weak breaks the block, with no drop.** A pickaxe too weak for the block breaks it in the time that its material has in the Breaking times table of `game-mechanics/BREAKING-TIMES.md`, and gives no drop. A tool of another class than the block's works like the hand.
- **Which pickaxe an ore needs.** A wood, stone or copper pickaxe gives the drop of stone, cobblestone, coal ore, copper ore and iron ore, but not of gold ore or diamond ore; it breaks those in the time of its own material and gives no drop. An iron, gold or diamond pickaxe gives the drop of every ore. The tiers are in `ITEMS.md`.
- **Obsidian needs a diamond pickaxe.** The diamond pickaxe is the only tool that gives the drop of obsidian. The hand and every other tool, the other pickaxes included, break obsidian very slowly and give no drop. The times are in the Breaking times table of `game-mechanics/BREAKING-TIMES.md`.
- **Glass block drops itself.** A glass block broken by hand or with any tool breaks in the same short time and gives itself back, so broken glass can be recovered. A glass pane breaks in the same time and gives nothing, as in the reference game (its drop needs Silk Touch, which the MVP does not have). No tool breaks glass faster (`game-mechanics/BREAKING-TIMES.md`, Breaking times).
- **The player sees how far a break has come.** While the player is breaking a block, the block shows how far it is from breaking, in steps that grow until it breaks (`game-mechanics/BREAKING-TIMES.md`, Break progress).
- **Never broken:** bedrock cannot be broken. Fluids, water and lava, are not broken by hand or with any tool; the player's reach passes through them (`FLUIDS.md`).

## The MVP block kinds

These are goals; the full list and every number are data in `game-mechanics/BLOCKS.md`.

### Ground

- **Dirt.** Solid and breakable. Drops itself. A hoe turns it into tilled dirt (`ITEMS.md`).
- **Grass block.** Dirt with grass on top. It makes up the surface of green land. Breaking it gives dirt. A hoe turns it into tilled dirt.
- **Snow.** A layer of snow that lies on top of a solid block. Snow does not change the block it lies on: a grass block under snow stays a grass block. Snow is one block kind with a layers state: it is one to eight layers thick, and a layer of snow is as high as its number of layers in eighths of a block, so eight layers are as high as a full block. Eight layers of snow are still snow, not a snow block. The player places snow on a solid block; placing snow on snow adds one layer to it, so the thicker snow replaces the thinner, up to eight layers. World generation places snow where the climate is cold enough (`BIOMES.md`): on the tops of the mountains and on high desert ground; how many layers, and whether it places snow on leaves, are open. The MVP has no weather, so snow never falls (`proposals/WEATHER.md`). Snow breaks at once, by hand and with any tool. Only a shovel gives its drop: broken with a shovel, it gives snowballs, one for each of its layers (`ITEMS.md`); broken by hand or with another tool, it gives nothing.
- **Tilled dirt.** A soil block: dirt worked with a hoe. It is the hoe's result, made from dirt or a grass block. Crops are planted on it (see Plants below). It does not occur in the world by itself. It is one block kind with a wet state: wet and dry tilled dirt are the same kind. It is wet only while it is connected to water: water wets the tilled dirt within a certain distance of it, and tilled dirt farther away stays dry. The distance is in `game-mechanics/CROPS.md` (Crops). Broken, it drops dirt. When a player jumps on it or runs across it, it turns back into dirt.
- **Stone.** The main block under the ground. It needs a pickaxe to give cobblestone. Broken by hand, it takes very long and gives nothing.
- **Cobblestone.** Broken stone. Solid, placeable. It needs a pickaxe to give itself; broken by hand it gives nothing. It is the block the player builds with and crafts stone tools from. It does not occur in the world by itself.
- **Sand.** Found on the shores of the sea and in deserts. It falls when nothing holds it up (`FALLING-BLOCKS.md`). Burned in the furnace, it becomes a glass block (`RECIPES.md`).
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

- **Tree type rule.** Every tree type has its own log, planks, leaves and sapling. Each of these four is one block kind with a tree-type state, not one kind per tree type. Its planks also make its own wooden stairs (see Crafted blocks). Each looks like its tree, so the player can tell the woods apart in the world and in the inventory. Tree types differ only in their look and in the sapling they drop. In everything else, their blocks behave the same way.
- **Names.** The log of each tree type is named for its tree: oak wood, birch wood, beech wood and pine wood. The planks are oak planks, birch planks, beech planks and pine planks. The leaves are named for their tree: oak leaves, birch leaves, beech leaves and pine needles. The saplings are named for their tree: oak sapling, birch sapling, beech sapling and pine sapling.
- **Oak.** Its blocks are oak wood, oak planks, oak leaves and the oak sapling.
- **Log.** The trunk block. Breaking it drops the log itself, from which planks are crafted (`RECIPES.md`).
- **Log orientation.** A log runs along one of three directions: upright, or lying along one of the two horizontal directions of the grid. Which one is a state of the log, its orientation. A log shows rings on its two ends and bark on its four faces along it, with the bark running the length of the log; an upright log has its rings on top and bottom. The logs of a grown tree stand upright. A placed log takes its orientation from where it is placed relative to the player: a log placed straight above or below the player, in the player's own column, stands upright; any other placed log lies along the horizontal direction in which its place is farther from the player. Changing the orientation of a placed log is not part of the MVP.
- **Leaves.** Passable to light in part. Breaking leaves may give saplings or sticks. Leaves decay with some randomness, so that they do not all vanish at the same moment. They decay only when they are not connected to any log through other leaves; leaves that are connected stay. When leaves decay, they are removed like broken leaves. The chances, the timing and the connection distance are numbers in `game-mechanics/MISC.md`.
- **Sapling.** A small passable plant. Placed on grass block or dirt, it grows into a tree after a while. The growth time has some randomness, so that saplings planted together do not all grow at the same moment. The growth time is an open number in `game-mechanics/MISC.md`. Bonemeal applied to a sapling turns it at once into a grown tree of the sapling's own tree type (`ITEMS.md`).
- **A tree with no room.** When a sapling grows into a tree, by time or by bonemeal, and other blocks are in the way, the tree still grows, but it fills only the empty space (air and other replaceable space). It never destroys or replaces another block. Bonemeal used this way is used up.
- **Birch.** A slim tree with a pale trunk and a light crown. Its blocks are birch wood, birch planks, birch leaves and the birch sapling.
- **Beech.** A broad tree with a smooth grey trunk and a dense, wide crown. Its blocks are beech wood, beech planks, beech leaves and the beech sapling.
- **Pine.** A tall, narrow tree with a dark trunk and a pointed crown of needles. Its blocks are pine wood, pine planks, pine needles (its leaves) and the pine sapling.
- **Logs of every tree type** behave the same: breaking one drops the log itself, and planks of the same tree type are crafted from it (`RECIPES.md`). A log of any tree type burns to charcoal in the furnace (`RECIPES.md`).
- **Leaves of every tree type** behave the same: breaking them may give a sapling of their own tree type or sticks, and they decay in the same way.
- **Saplings of every tree type** behave the same, with the same randomness in their growth time. Each tree type has its own sapling, which grows into a tree of its own type (`BIOMES.md`).

### Plants

- **Grass.** A passable plant that grows on a grass block. The player can walk through it and break it by hand.
- **High grass.** A taller plant like grass. It is a plant, not a block of ground: passable, replaceable and broken by hand. Broken, it sometimes drops wheat seeds (`ITEMS.md`); how many and how often is in `game-mechanics/CROPS.md` (Crops).
- **Flowers.** Passable plants of several kinds, each with its own look. There are small flowers, one block high, and tall flowers, two blocks high. A flower can be placed and broken, and it breaks at once. Broken, a flower drops itself; flowers give no seeds. A flower stands only on soil, such as a grass block or dirt. Which kinds the MVP has, where each grows and which blocks count as soil are data in `game-mechanics/FLOWERS.md`.
- **Crops: potatoes, carrots and wheat.** origin: reference (crops planted on worked soil). A crop is planted on tilled dirt. Wheat is planted from wheat seeds (`ITEMS.md`). Potatoes and carrots are planted as they are: a potato or a carrot placed on tilled dirt grows into its crop. Each crop (potatoes, carrots, wheat) is one block kind with a growth-stage state. A crop grows over time through stages the player can see, and when it is grown the player harvests it by breaking it, which gives its produce (`ITEMS.md`). A grown potato or carrot crop gives several potatoes or carrots, and a grown wheat crop gives both wheat seeds and wheat; how many is in `game-mechanics/CROPS.md` (Crops). A wheat crop broken before it is ripe gives wheat seeds back; what a potato or carrot crop gives when broken before it is ripe is open. How many is in `game-mechanics/CROPS.md` (Crops). A crop takes some minutes to grow, within a range given in `game-mechanics/CROPS.md` (Crops). Tilled dirt is wet only near water (see Tilled dirt above). A crop on dry tilled dirt does not grow. A crop needs light: it can be planted and it grows only where it is light enough; how much light is in `game-mechanics/CROPS.md` (Crops). Bonemeal applied to a crop, planted wheat seeds included, moves it forward by a few growth stages, chosen at random, and the bonemeal is used up (`ITEMS.md`); how many stages is in `game-mechanics/CROPS.md` (Crops).
- **Wild potatoes and carrots.** Potatoes and carrots may appear in some dirt: the player may find patches of them in the world, and so finds the first potatoes and carrots without planting them. Where the patches are made is in `WORLD.md`; their size and how often they occur are in `game-mechanics/CROPS.md` (Wild patches).

### Water and lava

- **Water.** Fills seas and lakes up to sea level. The player swims in it. It is a fluid: it flows into openings next to it and spreads (`FLUIDS.md`). It is passable, transparent in part and replaceable, and cannot be broken. The player fills an empty bucket with still water by using the right mouse button on it (`ITEMS.md`, `FLUIDS.md`).
- **Lava.** A fluid, like water, that spreads a shorter way and more slowly than water (`FLUIDS.md`). It cannot be broken. It gives light (see Light). It hurts the player and creatures in it and sets them burning (`FLUIDS.md`, `FIRE.md`). Where flowing lava meets water, the flowing lava turns into cobblestone, and where it flows down onto water from above, the water turns into stone (`FLUIDS.md`, Lava and water). Where water touches still lava on its top or on one of its sides, the still lava turns into obsidian (see Obsidian below). It starts fires on flammable blocks near it (`FIRE.md`) and destroys items that lie in it. Only the iron bucket can hold lava; the wood bucket cannot (`ITEMS.md`).

### Obsidian

- **Obsidian.** origin: reference (a dark block of volcanic glass made where water meets lava). A solid, opaque block that fills its whole square: the player stands on it and cannot walk through it, creatures stand on its top as on any solid block, and it blocks light and sight as any solid block does. Where creatures appear on it follows the rules for every solid block (`MOBS.md`). It gives no light itself (see Light). It is not flammable (`FIRE.md`), and lava and fire never change or destroy it. Water and lava never flow into or through it (`FLUIDS.md`). Nothing in the game moves it from its place; only breaking it removes it. The player places it like any block.
- **How it forms.** Where water, still or flowing, touches still lava on the lava's top or on one of its sides, that still lava turns into obsidian (`FLUIDS.md`). Flowing lava never turns into obsidian: where flowing lava meets water, it makes cobblestone or stone, as stated for lava above.
- **No recipe.** No recipe makes obsidian. It forms only where water touches still lava: world generation places none (`WORLD.md`).
- **Breaking.** Broken with a diamond pickaxe, it drops itself. The hand and every other tool break it very slowly and give no drop (see Breaking rules).

### Fire

- **Fire.** A block that sits in an empty place above a solid block or on the side of a flammable block. It burns the wooden blocks next to it, spreads only to blocks that burn, gives light, hurts the player and creatures, and goes out when nothing is left to burn or when it has no solid block beneath it. Which blocks burn, and how fire spreads and goes out, are in `FIRE.md`.

### Crafted blocks

- **Planks.** Crafted from logs. Placeable and used for building and crafting. Each tree type has its own planks, a tree-type state of the one planks kind (see Trees), crafted from its own log; they look different, do not stack together, and are used in the same recipes.
- **Workbench.** Crafted from planks in the inventory grid (`RECIPES.md`; the pattern is in `game-mechanics/RECIPES.md`, Recipes: grids and counts). Usable: using it opens the larger crafting grid, which also makes every recipe of the inventory grid (`RECIPES.md`). It is the one crafting station of the MVP, and the place where every tool is made.
- **Furnace.** The furnace: the station that uses heat. origin: reference (a smelting station). Crafted from cobblestone at the workbench (`RECIPES.md`). The player places it like any block, on or against a solid block; it is solid and a soft block: the hand breaks it and gets it back, and a pickaxe breaks it faster (`ITEMS.md`). Usable: using it opens its screen. It has exactly three slots: one input slot (the thing to be heated: raw metal, an ore block, cobblestone, a log, sand, dough or food), one fuel slot and one output slot (the result: an ingot, stone, charcoal, a glass block, bread or cooked food). It takes only one input at a time: the input slot holds one item, not a stack. The fuel slot holds a whole stack of fuel. The output slot stacks results of the same kind, up to the stack limit of that item (`ITEMS.md`). It burns every burnable item as fuel, not only coal and charcoal (`RECIPES.md`). How long each recipe takes and how long each fuel burns are data in `game-mechanics/FURNACE.md` (Furnace). While it burns, it uses up fuel, turns the input into the output over time, looks lit and gives light like a torch (see Light). A fuel item leaves the fuel slot as soon as the furnace starts to burn it, and the furnace then burns for that item's burn time (`RECIPES.md`). Its screen shows a progress indicator for the cooking progress of the item in the input slot. If the player takes the input out of the furnace before it is done, its progress is discarded. It keeps its items after the player closes its screen and walks away. It keeps burning while the player is away, as long as it lies within the simulation distance of the player (`game-mechanics/WORLD.md`, Simulation distance). When the furnace is broken, the items in it are dropped. It is not a crafting grid; what it makes is in `RECIPES.md`.
- **Torch.** A small, passable, placeable block the player sets on the side or top of a solid block. It is a light source: it lights the blocks around it, so caves and the night are not fully dark, and hostile creatures do not appear on the blocks it lights (`MOBS.md`). It is breakable at once by hand and drops itself. A torch placed in water is destroyed, and the water drops the torch as an item. Crafted from coal or charcoal and a stick (`RECIPES.md`).
- **Bed.** origin: reference (a bed that sets where the player returns). Crafted from planks and wool at the workbench (`RECIPES.md`). The player places it like any block, on a solid block. It is breakable by hand and drops itself. Breaking either of its two squares removes the whole bed, and it drops as one bed item on the ground. Usable: using it sets the player's spawn point to the bed. At night, sleeping in it skips to the next day; by day, lying in it does nothing (`PLAYER.md`). Its footprint is two by one squares: it takes two squares of the grid side by side, so the player can place it only where both squares are free. A placed bed goes out in a straight line in front of the player: it lies in the direction the player faces when placing it, from the square the player points at to the next square further away from the player. Its model is half a block high, but for collision it fills the entire block height, so the player and creatures cannot pass through it or over it as if it were a half block. It is not a fuel: the furnace does not burn it (`RECIPES.md`).
- **Fence.** origin: reference (a fence that pens animals in). Crafted from sticks and planks at the workbench (`RECIPES.md`). There is one fence, whatever the tree type of its planks: fences made from different woods are the same block and the same item. The player places it like any block, on a solid block. It is breakable by hand and drops itself. Its model is one block high, but its collision is higher than one block, so neither the player nor any creature can jump over it (`CONTROLS.md`, `MOBS.md`). How high its collision reaches is in `game-mechanics/BLOCKS.md` (Blocks: shapes). A fence joins only to solid blocks next to it: to another fence, so a row of fences forms one connected fence, and to other solid blocks and walls. It does not join to blocks that are not solid, such as a torch or a plant, and it does not join to doors or chests. It burns as fuel in the furnace (`RECIPES.md`).
- **Fence gate.** origin: reference (a gate in a fence). A gate set in a line of fences. It is one block kind with an open state: open and closed are the same kind. Usable: the player opens and closes it with the right mouse button (`CONTROLS.md`); while it is open, the player and creatures can walk through it (`MOBS.md`). While it is closed, no creature can pass through it, and neither the player nor any creature can jump over it, as with a fence (`CONTROLS.md`, `MOBS.md`); its collision reaches as high as the fence's (`game-mechanics/BLOCKS.md`, Blocks: shapes). It is made of wood. There is one fence gate, whatever wood it is made from. The player places it like any block, on a solid block. It is breakable by hand and drops itself. It burns as fuel in the furnace (`RECIPES.md`). It is crafted at the workbench from sticks and planks (`RECIPES.md`).
- **Stairs: wooden stairs and stone stairs.** A block shaped as a step, which the player walks up without jumping (`CONTROLS.md`, `PLAYER.md`). Wooden stairs are crafted from planks, and stone stairs from cobblestone, at the workbench (`RECIPES.md`). The player places them like any block. A placed stair faces the player who placed it. Wooden stairs are one block kind with a tree-type state and a facing state; stone stairs are one block kind with a facing state. Creatures can climb stairs, as the player does. The hand and every tool break wooden stairs, and they drop themselves. Stone stairs drop themselves only when broken with a pickaxe; the hand or another tool breaks them and they give nothing. Each tree type has its own wooden stairs, a tree-type state of the one wooden stairs kind, crafted from its own planks, as with planks (see Trees); they look different and do not stack together. The wooden stairs are named for their tree: oak stairs, birch stairs, beech stairs and pine stairs. Wooden stairs are made of wood, so they burn as fuel in the furnace (`RECIPES.md`).

- **Snow block.** A full block of snow, a kind of its own, apart from snow. It is crafted from snowballs (`RECIPES.md`). The player places it like any block. Broken with a shovel, it gives snowballs back, as many as its recipe takes; broken by hand or with another tool, it gives nothing.

### Glass

- **Glass block.** A clear block. It is made by burning sand in the furnace (`RECIPES.md`); it does not occur in the world by itself. It is solid and fills its whole square: the player stands on it and cannot walk through it, and it stops water and lava as any solid block does (`FLUIDS.md`). Water and lava never change or destroy it. It is transparent: the player sees through it, and light passes through it with no loss, so a place behind or below glass is as bright as it would be in the open. It gives no light itself (see Light). It is not flammable (`FIRE.md`). The player places it like any block. The hand and every tool break it in the same short time, and it gives itself back whatever breaks it, by hand or with any tool (see Breaking rules).
- **Glass pane.** A thin upright sheet of glass. Six glass blocks make sixteen glass panes at the workbench (`RECIPES.md`). The player places it like any block. A pane with nothing beside it is a thin post in the middle of its square. It joins sideways to whatever stands next to it on its four sides, if that is another glass pane, a glass block or a full solid block, and so forms a straight wall, a corner, a T or a cross. It does not join to blocks that are not solid, such as a torch or a plant. It always stands upright, never flat. Its collision follows its shape, so the player and creatures cannot walk through the sheet; where a pane joins nothing on a side, the open part of its square can be passed. It is transparent and gives no light, as the glass block. It can share its place with water: a pane placed in water keeps the water around it (`FLUIDS.md`). It is not flammable (`FIRE.md`). The hand and every tool break it in the same short time as a glass block, and it gives no drop.

### Sky

- **Cloud.** A plain white block that the clouds of the sky are made of (`WORLD.md`, Sky and clouds). It lies only in the sky's cloud layer, never among the blocks of the land. It is drawn as a full block, white on every face, but nothing bumps into it: players and creatures pass through it. The player cannot break, place, point at or use it, and it has no item.

### Light

- The world is lit from the sky by a sun by day and a moon by night (`WORLD.md`). Daylight from the sun is bright; the light of the moon at night is dim, so the night is dark but not black. Under the ground and indoors, sky light does not reach.
- Every place in the world has a light level: how brightly it is lit, by the sky and by blocks that give light. The light level of a place is the higher of its light from the sky and its light from blocks. Hostile creatures appear only where the light level is at or below a certain value and no light from blocks reaches the place, and only when the difficulty is easy or higher (`MOBS.md`, `DIFFICULTY.md`). That value is data in `game-mechanics/CREATURES.md` (Creatures: appearing and vanishing).
- Light is also a property of a block. A block that gives light lights the blocks around it, the more strongly the nearer they are. The blocks that give light are the torch, the furnace while it burns, lava (still and flowing) and fire. There are no other light sources, such as lanterns. Their light levels and how far their light reaches are data in `game-mechanics/LIGHT.md` (Light sources).
- A torch in the player's hand lights the blocks around the player in the same way (`PLAYER.md`).
- A torch under water gives no light, whether placed or held. A placed torch is destroyed by water (see Torch above); a held torch gives no light while the player is under water (`PLAYER.md`).

## Rules for every block

- Breaking and placing a block changes the world for the player at once, and the change is saved (`WORLD.md`).
- Breaking or placing a block can set water flowing or sand and gravel falling next to it (`FLUIDS.md`, `FALLING-BLOCKS.md`).
- A block never changes by itself in the MVP, except a sapling that grows (filling only empty space), a crop that grows, tilled dirt that turns wet or dry as water comes near or goes, leaves that decay, a burning furnace whose items change as it works, water and lava that flow, flowing water that turns into still water (`FLUIDS.md`, New still water), flowing lava that turns into cobblestone and water that turns into stone where they meet, passable blocks that flowing water sweeps away, still lava that turns into obsidian where water touches it (`FLUIDS.md`), fire that spreads and goes out, wooden blocks that burn down (`FIRE.md`) and sand and gravel that fall (`FALLING-BLOCKS.md`).

## Not in the MVP

The blocks of station cooking, crops beyond potatoes, carrots and wheat, soil beyond tilled dirt, storage, travel, decoration and puzzles are in `proposals/FOOD-AND-MEOWLANDS-FEATURES.md`.

## Open questions

- Which way does a placed log lie when its place is as far from the player in both horizontal directions?
- Which tool class breaks tilled dirt faster?
- Does a glass pane join to a fence, a fence gate or stairs beside it?
- Can creatures see the player through a glass block or a glass pane? (Hostile creatures never appear on top of glass, `MOBS.md`.)
- Does bonemeal used on a grass block spread small flowers around it, and does bonemeal used on a tall flower make one more of it (`game-mechanics/FLOWERS.md`, Bonemeal on flowers)? Today bonemeal works only on saplings and crops (`ITEMS.md`).
- Does flowing lava wash a flower away? (Flowing water does: `FLUIDS.md`, How water spreads.)
- What happens to the other half of a tall flower when one half is broken?
- How many layers of snow does world generation place where the climate is cold enough (`BIOMES.md`, `game-mechanics/BLOCKS.md`, Blocks: snow)?
- Does world generation place snow on leaves?
- Is snow solid or passable, how much of its square does its collision fill at each number of layers, and can a block be placed in the place of a single layer of snow, as with high grass?

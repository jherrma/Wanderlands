# Items

This file states what items are for and which items the MVP has. It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `game-mechanics/README.md`, which the operator writes.

## What an item is

- An item is anything a player can carry in their inventory: blocks to place, materials, tools, weapons and food.
- Every item has a name (`ORIGINALITY.md`), an icon, and a purpose the player can find out.
- Every item kind has one id. The id rules and the ids of the MVP item kinds are data in `game-mechanics/BLOCKS.md` (Ids).
- An item kind can have states, such as the tree type of planks (`game-mechanics/BLOCKS.md`, Ids). Items of one kind with different states look different and do not stack together.
- Items come from breaking blocks, from crafting (`RECIPES.md`), from the furnace, from creatures that die, from sheep whose wool is taken with scissors, from chickens, which lay eggs (`MOBS.md`), from arrows the archer shot, which stay in the world (`MOBS.md`), and from fishing with the fishing rod (see Fishing rod below).

## Inventory and stacking

- In survival mode the player has an inventory with a limited number of slots (creative mode is the exception: `GAME-MODES.md`). It is a hotbar of the items the player uses most, and a grid of further slots. The sizes of both are data in `game-mechanics/MISC.md` (Stacking and inventory).
- The hotbar is always on screen during play.
- The player chooses which hotbar slot is in hand, with the number keys or the mouse wheel (`CONTROLS.md`).
- Items of the same kind and the same state join into one stack in the inventory and share one slot, up to the stack limit; only the items beyond the limit take another slot. Every item stacks up to the same limit, except a bucket of water, a bucket of lava, the tools (the hoe, the axe, the pickaxe, the shovel, the scissors, the lighter and the fishing rod) and the swords: these never stack, and each one takes a slot of its own, new ones too. The limit is data in `game-mechanics/MISC.md` (Stacking and inventory).
- Breaking a block makes its drop appear as an item the player can pick up by walking to it.
- The player picks up an item lying in the world by coming close to it. The distance is data in `game-mechanics/MISC.md` (Picking up). Pickup happens at once: there is no wait once the player is close enough.
- When the inventory has room for only part of a stack lying in the world, the player picks up the part that fits, and the rest stays on the ground.
- Items lying in the world do not join into one stack, even items of the same kind and the same state lying side by side: each dropped item stays an item of its own.
- Items lying in the world may overlap: they do not push each other apart.
- An item lying in the world is never left inside a block. When a block comes to fill the place where an item lies, whether the player places it there or it comes there another way, the item moves out to the nearest free place, upward first: to the place above when that place is free, otherwise to the nearest other free place. A free place is one that holds nothing the player would bump into; lava and fire are free places too. How far the item may move, and what happens when no free place lies within that distance, are data in `game-mechanics/MISC.md` (Items on the ground).
- An item moved out of a block stays visible and can be picked up as before. It keeps its stack and the time it has already lain; it is never lost or destroyed by being moved. The one exception is an item moved into lava or fire: it is destroyed there as any item lying in lava or fire is (`FIRE.md`, `FLUIDS.md`, Lava and items).
- An item inside a block that fills only the lower part of its place, such as a layer of snow, comes to lie on that block's top.
- Several items in one place each move out in the same way.
- So items lying in a pit rise as the player fills the pit with blocks, and end up lying on the new surface, not buried.
- This does not change where the player can place a block: never where the player stands (`PLAYER.md`).
- An item lying in the world does not rest on the block below: it hovers above it, bobs up and down and spins. This is only how it looks: where the item lies for pickup and collision does not change.
- The bob is a sine wave with a period of pi seconds. The item's bottom moves between 0.0625 and 0.2625 blocks above the block below, around a hover height of 0.1625 blocks. These are chosen values.
- The item spins about its upright axis at 1 radian per second. This is a chosen value.
- Each item starts its bob and its spin at a phase of its own, so items do not move in step.
- Items lying in one spot are drawn overlapping, inside one another, each at its own place. They are not drawn side by side and not drawn as one.
- Picking up an item makes a sound. A pickup that does not happen gives no sound and no other sign.
- A full inventory accepts no new item from any source: not one picked up from the ground, not a caught fish, not wool taken with scissors, not the output of a recipe, and not one that comes in any other way. An item that does not fit stays where it is: in the world, or in the crafting grid or its output slot while the screen is open (`RECIPES.md`). When the screen closes, the closing rules of `RECIPES.md` (Crafting) apply.
- The player can drop items from the selected hotbar slot, one at a time or the whole stack at once (`CONTROLS.md`). A dropped item falls straight down from where the player stands to the ground below; it is not thrown away from the player. It comes to lie above the ground, and the player can pick it up again.
- When the player dies, they drop all their items where they died (`PLAYER.md`).
- An item lying in the world that nobody picks up disappears after some time. Its time runs only while the chunk it lies in is loaded, and waits while that chunk is unloaded. An item that is saved keeps the time it has already lain: when its chunk is loaded again, or the world is opened again, it disappears after only the time it had left. The time is data in `game-mechanics/MISC.md` (Items on the ground). Arrows that the archer shot have a time of their own, and are removed at once when their chunk is unloaded (`MOBS.md`, Arrows).
- Fire and lava destroy an item lying in the world (`FIRE.md`, `FLUIDS.md`).

## The inventory screen

- On the inventory screen, the player moves items by taking them from a slot onto the pointer and placing them in another slot.
- With the left mouse button the player takes a whole stack from a slot onto the pointer, and puts the whole stack on the pointer into a slot.
- With the right mouse button the player takes half of a stack from a slot onto the pointer; when the stack cannot be split evenly, the pointer gets the larger half. With a stack on the pointer, the right mouse button puts one item from it into a slot that is empty or holds the same item kind in the same state, up to the stack limit.
- Placing the stack on the pointer on a slot that holds another item kind, or the same kind in another state, swaps the two: the slot's stack goes onto the pointer.
- The crafting output slot is the exception to the clicks above. A left click on it takes the whole output onto the pointer, or adds it to the same item on the pointer; when the pointer carries another item or has no room for the whole output, the click does nothing (`RECIPES.md`). A click of any other mouse button takes the output into the inventory, and a stack on the pointer stays on the pointer. Nothing can be put into the output slot.
- Q drops the item in the selected hotbar slot on this screen too, as it does while playing and on every other screen (`CONTROLS.md`).
- Placing a stack from the pointer on a slot that holds the same item kind in the same state merges the two, up to the stack limit (`game-mechanics/MISC.md`, Stacking and inventory). The items that do not fit stay on the pointer.
- An item still held on the pointer when any screen with slots closes is dropped into the world, as an item the player drops. This holds for the inventory screen, the workbench screen, the furnace screen and every other screen with slots.
- On any screen with slots, when the pointer carries a stack and the player clicks the right mouse button outside the screen's panels, the whole stack is dropped into the world, as items the player drops (`CONTROLS.md`).
- How the player moves items on these screens with a controller is in `CONTROLS.md` (Controller).

## The item list

- When the player opens the inventory, a panel next to it lists every item of the game, unless the player has turned the item list off in the settings (`MENUS.md`). With the list off, the inventory panel stands centred on its own.
- In survival mode the list is read-only: the player can look through it but takes nothing from it.
- In creative mode the player picks items from the list onto the pointer (`GAME-MODES.md`): a click puts one of the item on the pointer, and a shift click a full stack of it. A click on the item already carried adds one to it, and a shift click fills it to a full stack. A click on another item replaces the carried one with it.
- The list shows blocks first, then the other items. It has no group headings.
- A search field stands above the list. While text is in it, the list shows only the entries whose name contains that text, in capital or small letters. It takes typing once the player clicks into it, not from the opening of the inventory. While the player types in it, the keys type and do nothing else.

## Boat

- **Boat.** origin: reference. A wooden boat, crafted from planks at the workbench (`RECIPES.md`). There is one boat, whatever the tree type of its planks.
- Using it on water places it, floating. Using a placed boat boards it. The player steers it with the movement keys and the view, and Control leaves it.
- A boat is clearly faster on water than swimming. On land it does not get anywhere.
- Hitting an empty boat breaks it, and it drops the boat item. A placed boat stays where it is left and is saved with the world.

## Tools

- The right tool breaks a block faster than the hand or the wrong tool.
- Some blocks give their drop only when broken with a suitable tool (`BLOCKS.md`): stone, cobblestone, stone stairs and the ores need a pickaxe, gold ore and diamond ore need a pickaxe of a better material, obsidian gives its drop only to the diamond pickaxe (see the tool tiers below), and snow and the snow block give their drop only to a shovel. By hand, stone, cobblestone, stone stairs, ores, obsidian, snow and the snow block give nothing.
- Which tool class is faster on which block kind: the pickaxe on stone, cobblestone, stone stairs, ore, obsidian and the furnace; the axe on logs, planks, wooden stairs, the fence, the fence gate, the wooden door, the workbench and the chest; the shovel on dirt, grass block, sand, gravel and the snow block. Each of these tools breaks its blocks faster than the hand. Snow breaks at once, by hand and with any tool. Every other block, such as leaves, takes the same time with every tool. The hoe makes no block break faster.
- Tools made of better materials work faster and reach harder blocks.
- Tool speeds are data in `game-mechanics/BREAKING-TIMES.md`.
- Tools and swords wear out with use and cannot be repaired (`TOOLS-AND-WEAPONS.md`). The fishing rod is the exception: it does not wear out.

## The MVP items

These are goals; the full list and every number are data in `game-mechanics/README.md`.

### Materials

- **Logs and planks, one per tree type.** The logs are oak log, birch log, beech log and pine log; the planks are oak planks, birch planks, beech planks and pine planks (`BLOCKS.md`). Logs come from trees; planks are crafted from a log and are of the same tree type as the log. The logs of every tree type are one item kind with a tree-type state, and so are the planks: planks of different tree types each look different and do not stack together. How recipes treat tree types is in `RECIPES.md` (Tree types in recipes).
- **Sticks.** Crafted from planks. Sticks have no tree type (`RECIPES.md`, Tree types in recipes).
- **Coal.** From coal ore. A fuel for the furnace and a crafting material, used for torches.
- **Charcoal.** Made by burning a log of any tree type in the furnace (`RECIPES.md`). origin: reference. It does what coal does: it is a fuel for the furnace and a crafting material for torches. Coal and charcoal are separate items.
- **Raw copper, raw iron and raw gold.** From their ores. Each is smelted into an ingot of its metal in the furnace (`RECIPES.md`).
- **Copper ingot, iron ingot and gold ingot.** The metal materials that metal tools are crafted from. Made in the furnace.
- **Diamond.** A rare gem from diamond ore. Diamond tools are crafted from it directly.
- **Saplings, one per tree type.** One item kind with a tree-type state. Named for their tree: oak sapling, birch sapling, beech sapling and pine sapling (`BLOCKS.md`). From the leaves of their tree type; planted to grow a tree of that type.
- **Wheat.** Harvested from the wheat crop (`BLOCKS.md`). Three wheat in a row and a bucket of water make dough at the workbench (`RECIPES.md`). Held in hand, it makes nearby friendly creatures of the land follow the player; fed to them with the right mouse button, it makes them breed, and each feeding uses up one wheat (`MOBS.md`).
- **Wheat seeds.** origin: reference. Dropped now and then by high grass when it is broken (`BLOCKS.md`); flowers give no seeds. Planted on tilled dirt with the right mouse button, they grow into the wheat crop (`BLOCKS.md`). Fed to a fish with the right mouse button, they make it breed, and each feeding uses up one wheat seeds (`MOBS.md`).
- **Bones.** Dropped by wolves and by the hostile creatures (`MOBS.md`). origin: reference. Given to a wolf with the right mouse button, they tame it, and each bone given is used up (`MOBS.md`). A single bone is crafted into bonemeal in any crafting grid (`RECIPES.md`).
- **Flint.** origin: reference. A sharp stone that gravel now and then gives instead of itself when it is broken (`BLOCKS.md`). A crafting material, used for the lighter.
- **String.** Dropped by the archer, a hostile creature (`MOBS.md`). origin: reference. A crafting material, used for the fishing rod (`RECIPES.md`).
- **Bonemeal.** Crafted from a bone (`RECIPES.md`). origin: reference. It is a fertilizer. The player applies it to a sapling or a crop in the world (planted wheat seeds included) with the right mouse button, and one bonemeal is used up when it works. Applied to a sapling, it turns the sapling at once into a grown tree of the sapling's own tree type. Applied to a crop that is not yet grown, it moves the crop forward by a few growth stages, chosen at random (`BLOCKS.md`); this works in any light, also in the dark. Where a growing tree has no room, it fills only the empty space (`BLOCKS.md`). Used on a grown crop, or on any block that is neither a sapling nor a crop, it does nothing and is not used up.
- **Wool.** Dropped by a sheep that is killed, and taken from a living sheep with scissors; it grows back on the sheep (`MOBS.md`). origin: reference. A crafting material, used for the bed (`RECIPES.md`). It burns as fuel in the furnace (`RECIPES.md`). Wool is white: one colour only, for now.
- **Snowball.** origin: reference. Snow broken with a shovel gives one snowball for each of its layers, and a snow block broken with a shovel gives back all the snowballs it was crafted from (`BLOCKS.md`); broken without a shovel, neither gives a snowball. Snowballs are crafted into a snow block at the workbench (`RECIPES.md`). They are not a fuel.
- **Dough.** Made from wheat and a bucket of water at the workbench (`RECIPES.md`). Baked in the furnace, it becomes bread.
- **Arrow.** origin: reference. An item. The archer, a hostile creature, shoots arrows at the player; an arrow that hits the player hurts them (`MOBS.md`, `TOOLS-AND-WEAPONS.md`). An arrow that the archer shot stays in the world where it comes to rest (an arrow that misses sticks in the block it hit), and the player can pick it up, like any item, and carry it in the inventory. An arrow that is not picked up disappears after some time, or at once when its chunk is unloaded, and arrows lying in the world are not saved with it (`MOBS.md`). The player has no bow in the MVP (an open question in `TOOLS-AND-WEAPONS.md`).
- **Block items.** Every placeable block of `BLOCKS.md` is also an item, torches, cobblestone, flowers (a broken flower drops itself), the leaves and logs of every tree type, the workbench, the chest, the furnace, the bed, the fence, the fence gate, the wooden door, wooden stairs, stone stairs, the glass block, the glass pane, obsidian, snow and the snow block included.
- **Obsidian.** The item of the obsidian block (`BLOCKS.md`). It comes from obsidian broken with a diamond pickaxe; no recipe makes it. It does not burn as fuel.
- **Wooden stairs and stone stairs.** The items of the stairs blocks, named like the blocks (`BLOCKS.md`). Wooden stairs are crafted from planks and stone stairs from cobblestone, at the workbench (`RECIPES.md`). Each tree type has its own wooden stairs, made from planks of that tree type only (`RECIPES.md`, Tree types in recipes); like planks, wooden stairs are one item kind with a tree-type state, and the wooden stairs of different tree types each look different and do not stack together. Wooden stairs burn as fuel in the furnace (`RECIPES.md`).
- **Bed.** The item of the bed block (`BLOCKS.md`), crafted from planks and wool at the workbench (`RECIPES.md`). Placed and used, it sets the player's spawn point (`PLAYER.md`). It is not a fuel: the furnace does not burn it (`RECIPES.md`).
- **Wooden door.** origin: reference. The item of the wooden door block (`BLOCKS.md`), crafted from planks at the workbench (`RECIPES.md`). Placed, it fills two blocks one above the other (`BLOCKS.md`). There is one wooden door item, whatever the tree type of its planks. It stacks as other building blocks do (`game-mechanics/ITEMS.md`). It burns as fuel in the furnace (`RECIPES.md`).
- **Fence.** origin: reference. The item of the fence block (`BLOCKS.md`), crafted from sticks and planks at the workbench (`RECIPES.md`). Placed, it is a barrier that neither the player nor any creature can jump over (`BLOCKS.md`, `MOBS.md`). A fence joins only to the solid blocks next to it: other fences, other solid blocks and walls, not doors or chests (`BLOCKS.md`). There is one fence item, whatever the tree type of its planks. It burns as fuel in the furnace (`RECIPES.md`).
- **Fence gate.** origin: reference. The item of the fence gate block (`BLOCKS.md`): a gate in a fence that the player can open and walk through. Creatures can walk through it while it is open. While it is closed, no creature can pass through it, and neither the player nor any creature can jump over it (`BLOCKS.md`, `MOBS.md`). There is one fence gate item, whatever wood it is made from. It is crafted at the workbench from sticks and planks (`RECIPES.md`). It burns as fuel in the furnace (`RECIPES.md`).
- **Glass block.** The item of the glass block (`BLOCKS.md`). It comes from the furnace, which turns sand into it (`RECIPES.md`). A placed glass block that is broken gives nothing back, so the item is only made, never picked up from a broken block. It does not burn as fuel.
- **Glass pane.** The item of the glass pane block (`BLOCKS.md`). Six glass blocks make sixteen glass panes at the workbench (`RECIPES.md`). A broken pane gives nothing back. It does not burn as fuel.
- **Furnace.** The item of the furnace block (`BLOCKS.md`), crafted from cobblestone at the workbench (`RECIPES.md`). Placed, it is the station that smelts ore, burns wood to charcoal, turns sand into glass, bakes bread, cooks meat, fish and potatoes and boils eggs, and it burns every burnable item as fuel (`RECIPES.md`). Its three slots are one input, one fuel and one output; when it is broken, the items in it are dropped (`BLOCKS.md`).
- **Torch.** The item of the torch block. Placed, it is a light source. Held in hand, it lights the blocks around the player (`PLAYER.md`).

### Containers

- **Wood bucket and iron bucket.** origin: reference (a bucket for water). Each is crafted at the workbench (`RECIPES.md`). A bucket filled with water is an input of the dough recipe; that recipe does not use the bucket up, but leaves it empty (`RECIPES.md`). The wood bucket holds water only: it can never hold lava. The iron bucket can hold water or lava (`FLUIDS.md`). The player fills an empty bucket, wood or iron, with water by holding it and using the right mouse button while pointing at still water (`FLUIDS.md`, Buckets). Filling uses up that still water, and the bucket becomes a water bucket. A bucket cannot be filled from flowing water. The iron bucket is filled with lava the same way, by pointing at still lava, and becomes a lava bucket. The wood bucket cannot take lava: if the player uses it on still lava, the wood bucket is consumed. The player empties a filled bucket by using the right mouse button again, which places its fluid in the place next to the block the player points at within reach, on the side the player faces, the same place a placed block would go. Placing a fluid does not replace an existing block. If that place is not empty, nothing is placed and the bucket stays full. The bucket becomes empty again when the fluid is placed. Filled buckets are items the player can hold: the empty bucket, the water bucket and the lava bucket. The wooden bucket has no lava form: the empty wooden bucket and the wooden water bucket are its two forms. In creative mode the bucket in hand stays as it is when it is filled or emptied and when a wood bucket is used on still lava, and the dough recipe leaves a water bucket full (`GAME-MODES.md`).

### Food

The foods of the MVP are raw and cooked beef, pork, chicken and mutton, fish and cooked fish, the boiled egg, potatoes, baked potatoes, carrots and bread (`FOOD-AND-HUNGER.md`).

- **Raw beef, raw pork, raw chicken and raw mutton.** Dropped by the cow, the pig, the chicken and the sheep when they die (`MOBS.md`); one that dies while burning drops its meat cooked instead (`FIRE.md`). Mutton is the sheep's meat. The player can eat them as they are, but each fills the hunger bar far less than its cooked form. Raw pork, raw chicken and raw mutton can poison the player; raw beef cannot (`FOOD-AND-HUNGER.md`). They are not crafted.
- **Cooked beef, cooked pork, cooked chicken and cooked mutton.** Raw beef, raw pork, raw chicken and raw mutton cooked in the furnace (`RECIPES.md`), or dropped by a creature that dies while burning (`FIRE.md`). Each fills the hunger bar far more than its raw form.
- **Fish.** origin: reference. The raw fish that the player catches with the fishing rod (see Fishing rod below). The fish creature of the sea also drops it when it dies (`MOBS.md`). It is a food the player can eat as it is, and eating it can poison the player, as raw pork and raw chicken can (`FOOD-AND-HUNGER.md`). A fish caught with the rod is not the fish creature of the sea: catching one takes no creature out of the water (`MOBS.md`).
- **Cooked fish.** origin: reference. Fish cooked in the furnace (`RECIPES.md`). It is a food.
- **Egg.** origin: reference. Laid now and then by a chicken (`MOBS.md`). A raw egg placed in the furnace becomes a boiled egg (`RECIPES.md`). A raw egg cannot be eaten. No other recipe uses the egg.
- **Boiled egg.** An egg cooked in the furnace (`RECIPES.md`). It is a food, and the player can eat it.
- **Bread.** Baked from dough in the furnace (`RECIPES.md`). It fills the hunger bar (`FOOD-AND-HUNGER.md`).
- **Potatoes and carrots.** Harvested from their crops (`BLOCKS.md`). They are foods, eaten as they are. They are also planted as they are: a potato or a carrot placed on tilled dirt grows into its crop (`BLOCKS.md`).
- **Baked potato.** A potato cooked in the furnace (`RECIPES.md`). It is a food, and the player can eat it (`FOOD-AND-HUNGER.md`).
- There are no apples in the MVP.

### Basic tools

The MVP has four kinds of tool, each in six materials: wood, stone, copper, iron, gold and diamond. That is twenty-four tools.

- **Pickaxe.** Breaks stone, cobblestone, stone stairs, ore, obsidian and the furnace faster. Without a pickaxe, stone, cobblestone, stone stairs and ore give nothing. Obsidian gives its drop only to the diamond pickaxe.
- **Shovel.** Breaks dirt, grass block, sand, gravel and the snow block faster. Snow breaks at once with any tool and by hand. Only a shovel gives the drop of snow and of the snow block: without a shovel, they give nothing.
- **Axe.** Breaks the logs and planks of every tree type, wooden stairs, the fence, the fence gate, the wooden door, the workbench and the chest faster. It also hurts creatures (`TOOLS-AND-WEAPONS.md`).
- **Hoe.** Used with the right mouse button, it turns dirt or a grass block into tilled dirt, on which crops are planted, only when the place above is empty (`BLOCKS.md`, Tilled dirt). origin: reference (a tool that works soil). On other blocks it works like the hand. It hurts creatures like the other tools; it is not a weapon (`TOOLS-AND-WEAPONS.md`). The hoe tills alike in every material: a better material only makes it last longer (`TOOLS-AND-WEAPONS.md`, Wear).

Besides these four, the MVP has three more tools, each in one material only:

- **Scissors.** origin: reference (a tool that takes wool from a sheep). Made in iron only. Crafted from iron ingots in the inventory grid (`RECIPES.md`). Used on a sheep with the right mouse button, they take its wool without killing it, and the wool drops as an item (`MOBS.md`). Scissors give wool; on blocks they work like the hand. They wear out like the other tools (`TOOLS-AND-WEAPONS.md`).
- **Lighter.** origin: reference (a tool that starts fire). Crafted from an iron ingot and a flint in the inventory grid (`RECIPES.md`). Used on a block with the right mouse button, it starts a fire there (`FIRE.md`); on blocks it otherwise works like the hand. It wears out like the other tools.
- **Fishing rod.** origin: reference (a rod and line for catching fish). Crafted from sticks and string (`RECIPES.md`). On blocks it works like the hand. It does not wear out with use (`TOOLS-AND-WEAPONS.md`). It burns as fuel in the furnace (`RECIPES.md`).
  - **How fishing works** (a goal state). With the right mouse button, the player casts the line of the rod (`CONTROLS.md`). The player can cast it anywhere, but the hook works only where it lands in water; a hook that lands anywhere else catches nothing.
  - While the hook lies in water, a fish bites after a random wait. When a fish bites, a catch window opens: if the player pulls the rod back in with the left mouse button within that window, the player collects a fish, which goes into the inventory as the item fish (see Food above). A rod pulled in before a fish bites, or after the window has closed, catches nothing. When the window closes and the line stays in the water, a new wait begins.
  - The catch is based on luck, apart from pulling in within the window: nothing else the player does changes the wait. The wait and the length of the catch window are data in `game-mechanics/FISHING.md`.
  - A caught fish comes from the rod. It is not a fish creature taken out of the sea, and no fish creature needs to be near (`MOBS.md`).

Wood tools and the wood sword are one material, "wood", whatever planks made them (`RECIPES.md`, Tree types in recipes).

Using a tool on blocks of another class than its own works like the hand. A pickaxe too weak for a block breaks it in the time of its own material (`game-mechanics/BREAKING-TIMES.md`, Breaking times) and gives no drop.

### Compass

- **Compass.** origin: reference (an item that helps find the way). Crafted at the workbench (`RECIPES.md`). Held in hand, the right mouse button opens the compass screen (`WAYPOINTS.md`). On blocks it works like the hand. It does not wear out and does not burn as fuel.

### Weapons

- **Sword.** The one weapon of the MVP, in the same six materials as the tools: wood, stone, copper, iron, gold and diamond. That is six swords. A sword hurts creatures more than the hand, and more than a pickaxe, a shovel or a hoe of the same material; an axe hurts more. Used on blocks, it works like the hand. How swords hurt, their tiers and the damage rule are in `TOOLS-AND-WEAPONS.md`.

### Tool tiers

A material sets two things: how fast its tools work, and which ores its pickaxe can break. The tiers are goals; exact speeds are data in `game-mechanics/BREAKING-TIMES.md`.

- **Speed.** From slowest to fastest: wood, then stone, then copper, then iron, then diamond. Gold is the fastest of all. Copper tools are faster than stone tools on every block of their class. A material has one speed, the same for its pickaxe, axe, shovel and hoe; the speed counts only on the blocks of the tool's own class. For the pickaxe, the axe and the shovel, each material breaks its blocks faster than the material below it: stone faster than wood, copper faster than stone, iron faster than copper, diamond faster than iron (`BLOCKS.md`, Breaking rules).
- **Reach** (which blocks give their drop to a pickaxe; the hand is listed for comparison):
  - Hand: no stone, cobblestone, stone stairs, ore or obsidian drop. It breaks them very slowly and gives nothing.
  - Wood pickaxe: stone, cobblestone, stone stairs, coal ore, copper ore and iron ore. Not gold ore, diamond ore or obsidian.
  - Stone pickaxe: the same as the wood pickaxe.
  - Copper pickaxe: the same as the stone pickaxe. For reach, copper is at the level of stone; it is faster than stone (see Speed).
  - Iron pickaxe: every ore, gold ore and diamond ore included. Not obsidian.
  - Gold pickaxe: the same as the iron pickaxe.
  - Diamond pickaxe: every ore, and obsidian. The diamond pickaxe is the only tool that gives the drop of obsidian.
- A pickaxe too weak for a block breaks it in the time that its material has in `game-mechanics/BREAKING-TIMES.md` (Breaking times), with no drop.
- So the player progresses in order: wood, then stone or copper, then iron for gold ore and diamond ore, then diamond for obsidian.
- Shovel, axe and hoe of every material do their work; a better material only makes the shovel and the axe faster.

## Leather and saddle

- **Leather.** origin: reference. Dropped by a killed cow (`MOBS.md`).
- **Saddle.** origin: reference. Crafted from leather at the workbench (`RECIPES.md`) and put on a tamed horse (`MOBS.md`, Horses). One saddle does not stack.

## Not in the MVP

Armour is in `proposals/ARMOUR.md`. Station cooking, cooked dishes, crops beyond potatoes, carrots and wheat, soil beyond tilled dirt, the carry sack, glider, diving gear and other Meowlands-derived items are in `proposals/FOOD-AND-MEOWLANDS-FEATURES.md`.

## Open questions

- Can the player do anything with picked-up arrows in the MVP, which has no bow?
- Can the player throw a snowball, and does it do anything when it hits?

# Game mechanics: numbers and data

This directory holds the numbers and data that the goal states in `specification/` refer to. The operator writes it, section by section. The goal states themselves never contain numbers (`specification/SPECIFICATION.md`).

Each file answers one question. Load the one file that holds the fact you need: the dictionary below maps every term and every heading to its file.

## Status words

Values carry a status word. The full legend, and the separate legend of the recipe and furnace tables, is in [CONVENTIONS.md](CONVENTIONS.md) (Status of values). In short:

- `operator`: confirmed by the operator.
- `reference`: follows the reference game one to one and is decided.
- `template`: a public-reference value that the operator must still confirm.
- `open`: not yet decided.

## Files

| File | Question it answers |
|---|---|
| [CONVENTIONS.md](CONVENTIONS.md) | Which conventions do the numbers follow, and what do the status words mean? |
| [WORLD.md](WORLD.md) | How high is the world, what shape is the land, how high does it rise where, where are rivers cut, how large are the noise regions, how is it divided, where do bedrock and ore lie, and how large are caves and ravines? |
| [WORLD-GENERATION.md](WORLD-GENERATION.md) | In which order are the steps of world generation run, and in which order are features placed? |
| [BIOMES.md](BIOMES.md) | Which six biomes does the MVP have, what does each hold, which tree types grow where, where does snow lie, and which terrain parameters place them (open: starting values)? |
| [FLOWERS.md](FLOWERS.md) | Which flowers does the MVP have, where does each grow, and on which ground? |
| [BLOCKS.md](BLOCKS.md) | What ids, states and properties do blocks have, what does each drop and which tool does it need, and what shapes do blocks have? |
| [RECIPES.md](RECIPES.md) | What does each crafting recipe take and give, and in which grid? |
| [FURNACE.md](FURNACE.md) | What does the furnace smelt, how long does it take, and how long does each fuel burn? |
| [BREAKING-TIMES.md](BREAKING-TIMES.md) | How hard is each block, how long does it take to break, and how does a break show its progress? |
| [ART-STYLE.md](ART-STYLE.md) | How large are textures, and how are models built? |
| [LIGHT.md](LIGHT.md) | Which blocks give light, and how much, how bright is each block face drawn, and how does sky light follow the time of day? |
| [FIRE.md](FIRE.md) | How does fire start, spread, burn, go out and hurt? |
| [FLUIDS.md](FLUIDS.md) | How do water and lava spread, what does lava do to the player, and where is lava found? |
| [FALLING-BLOCKS.md](FALLING-BLOCKS.md) | The fall speed of sand and gravel, and the damage of a falling block that lands on the player. |
| [GLASS.md](GLASS.md) | How is glass made and broken, and how does light pass through it? |
| [OBSIDIAN.md](OBSIDIAN.md) | How does obsidian form, how hard is it, and what mines it? |
| [PLAYER.md](PLAYER.md) | How much health does the player have, how fast does the player move, and how far can the player reach? |
| [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) | How much do hits hurt, how is a hit's damage worked out, how fast does an item recover after a hit, and how long do tools last? |
| [FOOD.md](FOOD.md) | How much does each food fill the hunger bar, how do saturation and exhaustion work, how long does eating take, and how does poisoning work? |
| [CREATURES.md](CREATURES.md) | How much health do creatures have, where do they appear and vanish, and how large are they? |
| [CROPS.md](CROPS.md) | How do crops grow, and what do they give, with the reference game's crop numbers for comparison? |
| [FISHING.md](FISHING.md) | When does a fish bite, and how long is there to catch it? |
| [CONTROLLER.md](CONTROLLER.md) | What numbers does the game controller use? |
| [SAVING.md](SAVING.md) | How often does the game save, which versions does a save record, what is the save file, and where are saves, settings and key bindings kept on each platform? |
| [SOUND.md](SOUND.md) | How loud, how long, how far and how varied is each group of sounds, how often do repeating sounds play, what range does the volume setting have, and which material does each block sound like? |
| [MISC.md](MISC.md) | Small definitions: stacking, the hotbar, picking up, items on the ground, trees, world names, the new world's starting choices, sleeping, the main menu's time of day. |

## Dictionary

Every heading of every file in this directory, and the terms they define. Headings are marked "(heading)".

| Term or topic | File | Summary |
|---|---|---|
| Air (block) | [BLOCKS.md](BLOCKS.md) | Block id and states of air. |
| Air under water | [PLAYER.md](PLAYER.md) | How long air lasts under water, when it runs down (eyes under water; not in creative mode), how fast it comes back above water (empty to full in 4 seconds), full air after dying, the row of 10 bubble icons (a bubble for each tenth of full air, rounded up, filling from the left; a 0.25 second burst when a bubble is used up; a 0.25 second growth when one returns; a bubble that returns during its burst ends the burst and grows, and a bubble used up while growing bursts at once; the row hides when air is full again and the last bubble has grown), drowning damage with the first hit at the moment air runs out, drowning hits at least 1 second apart, and no healing while air is empty under water. |
| Archer | [CREATURES.md](CREATURES.md) | Health, size and open numbers of the archer. |
| Arrows on the ground | [MISC.md](MISC.md) | A landed arrow disappears after 2 minutes in a loaded chunk, and at once when its chunk is unloaded. |
| Art style (heading) | [ART-STYLE.md](ART-STYLE.md) | Pixels per block, texture sizes, box models. |
| Attack cooldown (heading) | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) | Cooldown time T = 20 / attack speed in ticks; damage multiplier clamp(0.2 + ((t + 0.5) / T)² × 0.8, 0.2, 1); attack speed of the hand 4 and the sword 1.6; open: other tools. |
| Attack speed | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) | Hand 4, sword 1.6; other tools open. |
| Look turn speed, dead zone, double-tap windows | [CONTROLLER.md](CONTROLLER.md) | Controller numbers, mostly open. |
| Auto-save interval | [SAVING.md](SAVING.md) | Default auto-save interval and the open choices. |
| Bed | [BLOCKS.md](BLOCKS.md), [RECIPES.md](RECIPES.md) | Bed id and states, footprint and height; bed recipe. |
| Bedrock | [WORLD.md](WORLD.md), [BREAKING-TIMES.md](BREAKING-TIMES.md) | Bedrock level; the reference game's partial bedrock layers; bedrock cannot be broken. |
| Biome list (heading) | [BIOMES.md](BIOMES.md) | The six MVP biomes (plains, forest, desert, ocean, mountains, conifer forest), their surface, trees, flowers and snow; the sandy shore is not a biome of its own. |
| Biome placement (heading) | [BIOMES.md](BIOMES.md) | One biome per place, biome size; the terrain parameters that place biomes are starting values in Terrain parameters (open, issue #27). |
| Biomes (title) | [BIOMES.md](BIOMES.md) | Biome placement, the biome list, climate and snow, tree types per biome, and the terrain parameters. |
| Bonemeal on flowers (heading) | [FLOWERS.md](FLOWERS.md) | Spreading small flowers and copying tall flowers (template; whether the MVP has it is open). |
| Blast resistance | [OBSIDIAN.md](OBSIDIAN.md) | Obsidian's blast resistance. |
| Block ids and states | [BLOCKS.md](BLOCKS.md) | Every MVP block kind with its id, states and status. |
| Block properties, drops, origin | [BLOCKS.md](BLOCKS.md) | Properties, light, origin, drops and the tool each block kind needs. |
| Blocks: plants (heading) | [BLOCKS.md](BLOCKS.md) | The look of grass, high grass and flowers, light through them, no collision, replacing, the grass drop, and breaking with their ground (draft, open). |
| Block light, sky light | [LIGHT.md](LIGHT.md) | The two kinds of light; block light drops 1 per block of taxicab distance. |
| Block size | [BLOCKS.md](BLOCKS.md) | A block is 1 by 1 by 1 metre. |
| Blocks: ids and states (heading) | [BLOCKS.md](BLOCKS.md) | Table of block ids and states; item states. |
| Blocks: properties (heading) | [BLOCKS.md](BLOCKS.md) | Every MVP block kind: breakable, placeable, solid or passable, shape, transparent, replaceable, usable, holds items, light and origin. |
| Blocks: drops and tools (heading) | [BLOCKS.md](BLOCKS.md) | Every MVP block kind: its drop, the tool it needs to drop anything, the faster tool class, hardness and time by hand. |
| Blocks: log orientation (heading) | [BLOCKS.md](BLOCKS.md) | The three orientations of a log, which faces show rings and bark, and the placing rule. |
| Blocks: snow (heading) | [BLOCKS.md](BLOCKS.md) | Snow lies on top of a block and changes nothing under it; layers 1 to 8, each an eighth of a block; instant breaking; snowballs per layer, shovel only; the snow block's 9 snowballs; snow hardness and the unverified wiki times; snow where the climate says so (mountain tops; no rule forbids snow in the desert), its layers open. |
| Blocks: shapes (heading) | [BLOCKS.md](BLOCKS.md) | Block size, fence, fence gate and bed collision and model sizes. |
| Bonemeal | [RECIPES.md](RECIPES.md) | One bone gives one bonemeal. |
| Bread, dough | [RECIPES.md](RECIPES.md), [FURNACE.md](FURNACE.md), [FOOD.md](FOOD.md) | Dough recipe, baking dough into bread, hunger points of bread. |
| Break progress (heading) | [BREAKING-TIMES.md](BREAKING-TIMES.md) | Up to 15 visible crack stages over a block being broken; the block breaks on the tick its breaking time ends (tick *T* − 1 for *T* ticks), stage *k* starts at (*k* − 1) fifteenths of the breaking time rounded up, and a stage that would start on or after the break tick is dropped; stage 1 from the start for every break of 2 ticks or more; dropped on stopping and not restored on coming back (operator); none for blocks that break at once (operator). |
| Breaking times (heading) | [BREAKING-TIMES.md](BREAKING-TIMES.md) | The table of times by hand and tool, each cell made by the rule in Hardness and tool speed. |
| Breeding | [CREATURES.md](CREATURES.md) | Open numbers for following wheat and breeding again. |
| Burn value, spread value | [FIRE.md](FIRE.md) | Flammability of each flammable block kind. |
| Burning (damage) | [FIRE.md](FIRE.md), [FLUIDS.md](FLUIDS.md) | Damage while burning, after fire and after lava; the player's burning time after fire is open. |
| Catch window | [FISHING.md](FISHING.md) | Open: how long the player has to pull the rod in. |
| Caves and ravines (heading) | [WORLD.md](WORLD.md) | How often caves and ravines occur; sizes and levels of ravines, cave tunnels and main rooms; the noise-made cave kinds. |
| Charcoal | [FURNACE.md](FURNACE.md) | One log smelts into one charcoal; charcoal as fuel. |
| Chunks (heading) | [WORLD.md](WORLD.md) | A chunk is 16 by 16 blocks, the full world height of 256 blocks. |
| Cloud, clouds | [BLOCKS.md](BLOCKS.md), [WORLD.md](WORLD.md) | The cloud block's id and properties; the cloud layer's height, squares, cover, drift and reach. |
| Climate and snow (heading) | [BIOMES.md](BIOMES.md) | Snow below temperature 0.15; temperature falls 0.00125 per block above level 80; snow line jittered by up to 8 blocks (reference); mountain snow line about level 120; conifer forest green for now; no rule forbids snow in the desert, but with the starting values desert ground (at most level 116) stays below its snow line; base temperatures in Terrain parameters (open). |
| Collision height | [BLOCKS.md](BLOCKS.md) | Fence, fence gate and bed collision heights. |
| Conventions and status words (title) | [CONVENTIONS.md](CONVENTIONS.md) | Powers of two and the status legend. |
| Convention: powers of two (heading) | [CONVENTIONS.md](CONVENTIONS.md) | Sizes, counts and limits are powers of two where the game allows it. |
| Critical hit | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) | Multiplier 1.5 in the damage formula; when a hit is critical is open (issue #382). |
| Cow, pig, sheep, chicken | [CREATURES.md](CREATURES.md), [FOOD.md](FOOD.md) | Health, sizes, drops (open); hunger points of their meat. |
| Creative mode values | [PLAYER.md](PLAYER.md), [BREAKING-TIMES.md](BREAKING-TIMES.md) | Flying speeds and reach in creative mode; instant breaking. |
| Creatures (heading) | [CREATURES.md](CREATURES.md) | Open creature numbers: appearing, breeding, taming, drops, damage, fading. |
| Creatures: appearing and vanishing (heading) | [CREATURES.md](CREATURES.md) | Light, distance and block rules for hostile creatures appearing and vanishing. |
| Creatures: health (heading) | [CREATURES.md](CREATURES.md) | Maximum health of each creature. |
| Creatures: sizes (heading) | [CREATURES.md](CREATURES.md) | Width and height of each creature and of the player. |
| Crops (heading) | [CROPS.md](CROPS.md) | Wetting range and pace, harvests, growth time, light to plant and to grow, bonemeal, unripe drops, seeds from high grass. |
| Crops: reference values (heading) | [CROPS.md](CROPS.md) | The reference game's growth stages, light, harvests, bonemeal and food values for potato, carrot and wheat. |
| Damage from hits | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) | Hit damage: the hand 1; swords by material (wood and gold 4, stone and copper 5, iron 6, diamond 7); axe, pickaxe, shovel and hoe by material; open: other items and the scissors. |
| Damage formula (heading) | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) | (base damage + effects) × critical + sharpness; critical 1.5; effect values open. |
| Data folder, debug data folder (`dev-data/`), world id | [SAVING.md](SAVING.md) | Where worlds, settings, key bindings and packs are kept per platform and build; a world's fixed id of 8 characters, which names its file (Save locations). |
| Dawn, noon, dusk, night | [MISC.md](MISC.md), [LIGHT.md](LIGHT.md) | Clock times of the main menu's example world; sunrise, noon, sunset and midnight in ticks. |
| Day length | [LIGHT.md](LIGHT.md) | A full day lasts 24,000 ticks (1,200 seconds). |
| Despawning, fading | [CREATURES.md](CREATURES.md), [MISC.md](MISC.md) | When hostile creatures vanish or fade; when items and arrows on the ground disappear. |
| Difficulty values | [PLAYER.md](PLAYER.md), [CREATURES.md](CREATURES.md), [FIRE.md](FIRE.md) | Starving by difficulty; peaceful heals 2 points per second, easy, medium and hard heal alike; no hostile creatures on peaceful; fire is the same on every level (the reference game's difficulty effect is open). |
| Distance fog (heading) | [WORLD.md](WORLD.md) | In play the land fades into the sky colour before the edge of the shown world; where the fog begins and where it is whole. |
| Drowning | [PLAYER.md](PLAYER.md) | Damage once air runs out. |
| Egg, boiled egg | [FURNACE.md](FURNACE.md), [FOOD.md](FOOD.md), [CREATURES.md](CREATURES.md) | Boiling an egg; hunger points (4); laying rate (open). |
| Exhaustion | [FOOD.md](FOOD.md), [PLAYER.md](PLAYER.md) | Exhaustion that removes saturation and hunger, the steady rate over time, exhaustion per activity; cost of healing. |
| Face shading (heading), corner shading, grass tops | [LIGHT.md](LIGHT.md) | Brightness of each face direction (top 1.0, north and south 0.8, east and west 0.6, bottom 0.5); corner brightness by the blocks around a corner; corner shading starts on; grass tops turned in one of 8 ways and up to a tenth darker, by place. |
| Fall damage | [PLAYER.md](PLAYER.md), [FLUIDS.md](FLUIDS.md) | Safe fall height and damage per block; lava reduces fall distance. |
| Fence, fence gate | [BLOCKS.md](BLOCKS.md), [RECIPES.md](RECIPES.md) | Ids, states, collision; recipes. |
| Fire (heading) | [FIRE.md](FIRE.md) | Spread, age, going out, water and rain, flammability, items destroyed by fire. |
| Fire: damage (heading) | [FIRE.md](FIRE.md) | Damage in fire and while burning. |
| Fire: open numbers (heading) | [FIRE.md](FIRE.md) | Burn-away time, lava ignition rate, unverified spread values, difficulty and spread. |
| Fire: starting (heading) | [FIRE.md](FIRE.md) | What starts fire; where lava can start a fire. |
| Fish (creature) | [CREATURES.md](CREATURES.md) | Health, size and drops (open). |
| Fishing (heading) | [FISHING.md](FISHING.md) | Open: bite chance, wait range and catch window. |
| Fishing rod | [RECIPES.md](RECIPES.md), [FURNACE.md](FURNACE.md) | Recipe; burn time as fuel (open). |
| Feature order (heading) | [WORLD-GENERATION.md](WORLD-GENERATION.md) | The eleven groups in which features are placed. |
| Flower kinds (heading) | [FLOWERS.md](FLOWERS.md) | The small and tall flowers of the MVP and their biomes. |
| Flower pots (heading) | [FLOWERS.md](FLOWERS.md) | Tall flowers cannot be potted in the reference game; no pot in the MVP. |
| Ids, Where flowers grow (headings) | [FLOWERS.md](FLOWERS.md) | The id of each small flower; flower patches in the plains, rare tulip patches (draft, open). |
| Flowers (title) | [FLOWERS.md](FLOWERS.md) | Flower kinds, biomes, ground and bonemeal. |
| Flowers not in the MVP (heading) | [FLOWERS.md](FLOWERS.md) | The reference game's other flowers, listed only as open questions. |
| Flying speed | [PLAYER.md](PLAYER.md) | Flying, running while flying, rising and sinking in creative mode. |
| Food (heading) | [FOOD.md](FOOD.md) | Hunger bar size, running limit, eating time; healing cost is in [PLAYER.md](PLAYER.md). |
| Food: saturation (heading) | [FOOD.md](FOOD.md) | Saturation size, how it is used up and filled, its start value and its display. |
| Food: exhaustion and falling hunger (heading) | [FOOD.md](FOOD.md) | Exhaustion per saturation and hunger point, the steady rate over time, exhaustion per activity. |
| Food: values (heading) | [FOOD.md](FOOD.md) | Hunger points per food, and poisoning. |
| Fuel | [FURNACE.md](FURNACE.md) | Burn time and items smelted for each fuel. |
| Generation steps (heading) | [WORLD-GENERATION.md](WORLD-GENERATION.md) | The ten steps that make a chunk, in order. |
| Ground (heading) | [FLOWERS.md](FLOWERS.md) | The blocks a flower stands on. |
| Grass per biome (heading) | [BIOMES.md](BIOMES.md) | The share of grass and high grass on the grass blocks of each biome (draft, open). |
| Furnace (heading) | [FURNACE.md](FURNACE.md) | Smelting speed, furnace recipes and fuel table. |
| Furnace (block) | [BLOCKS.md](BLOCKS.md), [RECIPES.md](RECIPES.md), [LIGHT.md](LIGHT.md) | Id and states; recipe; light level 13 while burning. |
| Glass (heading) | [GLASS.md](GLASS.md) | Glass block and pane: making, breaking, light. |
| Gloomer, murkling | [CREATURES.md](CREATURES.md) | Our own creatures: health and size set by the operator (open). |
| Ignition odds | [FIRE.md](FIRE.md) | Unverified values from a summary; open. |
| Hardness | [BREAKING-TIMES.md](BREAKING-TIMES.md), [BLOCKS.md](BLOCKS.md) | Hardness of every block with a decided value; per block kind in Blocks: drops and tools. |
| Hardness and tool speed (heading) | [BREAKING-TIMES.md](BREAKING-TIMES.md) | The one rule that makes every breaking time: hardness, the 1.5 and 5 multipliers, tool speed per material, rounding up to a tick. |
| Healing | [PLAYER.md](PLAYER.md) | Healing while fed, fast healing and its cost; peaceful 2 points per second; easy, medium and hard heal alike. |
| Health (player) | [PLAYER.md](PLAYER.md) | Maximum health of 20 points. |
| High grass | [CROPS.md](CROPS.md), [BLOCKS.md](BLOCKS.md) | Wheat seeds from high grass; block id. |
| Hitting creatures (heading) | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) | Hit damage of the hand, the swords and the tools by material; open: other items, the scissors, protection after damage, and the hoe's damage to confirm. |
| Hotbar | [MISC.md](MISC.md) | 9 slots, plus a grid of 3 rows of 9; always visible during play; keys 1 to 9 choose the slot; the mouse wheel moves to the previous (up) or next (down) slot and wraps around at the ends. |
| Hunger bar | [FOOD.md](FOOD.md) | 20 points; no running at 6 or below; falls 1 point every 60 seconds with saturation empty. |
| Ids (heading) | [BLOCKS.md](BLOCKS.md) | The `wanderlands` namespace; fluid ids carry the `fluid_` prefix (`wanderlands:fluid_water`, `wanderlands:fluid_lava`); states are not separate ids; the state names `tree_type`, `orientation`, `facing`, `growth_stage`, `wet`, `open`, `layers`; a block and the item of the same kind share one id; no item id carries an `_item` suffix. |
| Item states | [BLOCKS.md](BLOCKS.md) | Which items carry a tree-type state. |
| Items on the ground (heading) | [MISC.md](MISC.md) | Items disappear after 5 minutes in a loaded chunk; landed arrows after 2 minutes, or at once when their chunk is unloaded. |
| Jump height, step height | [PLAYER.md](PLAYER.md) | Jump and step heights. |
| Lava (heading) | [FLUIDS.md](FLUIDS.md) | Lava spread (3 blocks every 30 ticks in the surface world; the reference game's other worlds for comparison), levels, light, collecting, items in lava (destroyed, not pushed), the table of lava and water meeting (obsidian, cobblestone, stone), damage, burning, movement. |
| Lava: where it is found (heading) | [FLUIDS.md](FLUIDS.md) | Where the reference game puts lava; the MVP uses only the deep lava, at level 10 and below. |
| Lava and water meeting | [FLUIDS.md](FLUIDS.md) | Table: which meeting makes obsidian, cobblestone or stone, and which block changes. |
| Lava and fire | [FIRE.md](FIRE.md) | Lava starts fires in the 3 by 1 by 3 area above it; difficulty plays no part (Fire: starting). |
| Leaf decay, sapling growth | [MISC.md](MISC.md) | Open: decay, growth time, sapling and stick chances. |
| Land shape (heading) | [WORLD.md](WORLD.md) | The land is a 2D height map with no overhangs; rivers are cut in the valleys. |
| Level rule | [WORLD.md](WORLD.md) | This world's levels are the reference game's levels from before its world grew taller, bedrock at level 0 in both. |
| Light (heading) | [LIGHT.md](LIGHT.md) | Light levels 0 to 15; shown light is the higher of sky light and block light. |
| Light sources (heading) | [LIGHT.md](LIGHT.md) | Torch 14, burning furnace 13, lava 15, fire 15; block light drops 1 per block; reach is the light level minus 1 (torch: 13 blocks). |
| Light level for hostile creatures | [CREATURES.md](CREATURES.md), [LIGHT.md](LIGHT.md) | Hostile creatures appear only at sky light 7 or less and block light 0. |
| Log orientation | [BLOCKS.md](BLOCKS.md) | Upright, along x or along z; rings on the two ends, bark on the four faces along it; set on placing by where the log is placed relative to the player; open. |
| Main menu: time of day (heading) | [MISC.md](MISC.md) | Clock times of dawn, noon, dusk and night. |
| Movement speeds | [PLAYER.md](PLAYER.md) | Walking, running, ducking and flying speeds. |
| Movement in lava | [FLUIDS.md](FLUIDS.md) | Speed in lava, no running. |
| Obsidian (heading) | [OBSIDIAN.md](OBSIDIAN.md) | Hardness, blast resistance, light, mining, flammability. |
| Obsidian: forming (heading) | [OBSIDIAN.md](OBSIDIAN.md) | Water touching or flowing into still lava makes obsidian; world generation places none. |
| Neighbouring biomes (heading) | [BIOMES.md](BIOMES.md) | No neighbour rule in the MVP. |
| New world: starting choices (heading) | [MISC.md](MISC.md) | The new world screen starts on survival and easy. |
| Ore (heading) | [WORLD.md](WORLD.md) | Levels and largest vein of each ore; vein size, tries per chunk and spread; pockets of dirt, gravel and other stone. |
| Other damage rules: open (heading) | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) | Sweep, knockback, short protection, armour, damage reduction, damage types and creature rules: all open. |
| Picking up (heading) | [MISC.md](MISC.md) | Pickup within 1 block of the player's body, at once; the part of a stack that fits is taken; items on the ground may overlap. |
| Planks | [RECIPES.md](RECIPES.md) | One log gives 4 planks of its tree type. |
| Player: falls, air and drowning (heading) | [PLAYER.md](PLAYER.md) | Fall damage, air and drowning. |
| Player: health and healing (heading) | [PLAYER.md](PLAYER.md) | Maximum health, healing (peaceful 2 points per second), starving by difficulty. |
| Player: movement (heading) | [PLAYER.md](PLAYER.md) | Walking, running, ducking, jumping, flying. |
| Player: swimming (heading) | [PLAYER.md](PLAYER.md) | Swimming speeds and sinking; running in water is faster (its speed is open). |
| Player size | [CREATURES.md](CREATURES.md) | Width and height standing, ducking and swimming. |
| Poisoning | [FOOD.md](FOOD.md) | Duration, damage, cannot kill; chances open. |
| Reach (heading) | [PLAYER.md](PLAYER.md) | Reach for blocks and for hitting creatures. |
| Recipes: grids (heading) | [RECIPES.md](RECIPES.md) | Inventory and workbench grid sizes and placement rules; a grid with an extra item beside a recipe's inputs makes nothing; one craft uses one item from each slot the pattern uses; a left click on the output slot takes the whole output onto the pointer, any other mouse button takes it into the inventory, stacks first; with room for only part of the output the rest stays in the output slot, which shows it until it is taken; output left in the output slot when the screen closes is treated like grid items; grid items with no room are dropped. |
| Recipes: grids and counts (heading) | [RECIPES.md](RECIPES.md) | Table of every crafting recipe, tool materials. |
| Recipes: planks (heading) | [RECIPES.md](RECIPES.md) | Planks from logs. |
| Rivers | [WORLD.md](WORLD.md), [BIOMES.md](BIOMES.md) | Cut where the land's valleys are; width and depth: starting values in Rivers (open, issue #27). |
| Saturation | [FOOD.md](FOOD.md), [CROPS.md](CROPS.md) | Up to 10 points; empties twice as fast as hunger; eating adds the food's hunger points; starts at 0; shown as a border and a glow on the hunger icons. |
| Save file (heading) | [SAVING.md](SAVING.md) | One `.wlworld` file per save, a tar container with entries compressed one by one with zstd and an index as its last entry; metadata first, the player's chunk second; chunk entries marked `WLCS` with block states, `WLCK` chunks still load with no states; integrity checks and recovery. |
| Save locations (heading) | [SAVING.md](SAVING.md) | The data folder per platform (Linux: `$XDG_DATA_HOME/wanderlands`, else `~/.local/share/wanderlands`; macOS: `~/Library/Application Support/Wanderlands`; Windows: `%LOCALAPPDATA%\Wanderlands`), holding the settings and key bindings at its top level beside `worlds/`; debug builds' `dev-data/` beside the executable, a debug build's setting to use the release folder instead; the web build's browser storage with export, import and a warning; the override `WANDERLANDS_DATA_DIR` or a command-line flag; world ids of 8 characters from `a`-`z`, `A`-`Z`, `0`-`9`; the dedicated server follows the same rules; an unwritable folder shows a red error text in the pause menu. |
| Save versions (heading) | [SAVING.md](SAVING.md) | Every save records `last_saved_with` and `save_format`, in semantic versioning; a newer game opens every older save; a save newer than the game opens only after the player agrees; the current game and world version is `0.1.0`; the current `save_format` is `2.0.0` (chunk layout `WLCS`, with block states), after `1.0.0` (`WLCK`, no states). |
| Saving (heading) | [SAVING.md](SAVING.md) | Auto-save interval. |
| Shadow quality (heading) | [LIGHT.md](LIGHT.md) | What each step of the shadows setting draws, Off to High: shadow bands, map size, edges and reach. |
| Reference heights (heading) | [WORLD.md](WORLD.md) | The level rule (this world's levels are the reference game's levels from before its world grew taller), the reference height limits that do not apply, bedrock layers and deep lava. |
| Snow, snow block, snowball | [BLOCKS.md](BLOCKS.md), [BREAKING-TIMES.md](BREAKING-TIMES.md), [RECIPES.md](RECIPES.md) | Ids, layers, drops, hardness and times; the snow block recipe from 9 snowballs in a 3 by 3 grid. |
| Sea level | [WORLD.md](WORLD.md), [BIOMES.md](BIOMES.md), [FLUIDS.md](FLUIDS.md) | Level 62. |
| Sharpness (heading) | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) | A level-based flat bonus on the weapon, added after the critical multiplier; values per level open. |
| Sky and clouds (heading) | [WORLD.md](WORLD.md) | The sky's colour by day and by night; the cloud layer from level 208, 4 blocks high, squares of 8 by 8 blocks, about a third covered, drifting west at 1 block a second, drawn to 512 blocks. |
| Sky light and time of day (heading) | [LIGHT.md](LIGHT.md) | Sky light 15 by day and 4 at midnight; day length and times of day; moonlight (open). |
| Simulation distance (heading) | [WORLD.md](WORLD.md) | View distances the player can choose; the simulation distance follows the view distance. |
| Sleeping (heading) | [MISC.md](MISC.md) | The sleep fade takes 10 seconds. |
| Smelting time | [FURNACE.md](FURNACE.md) | Every furnace recipe takes 10 seconds. |
| Snow line | [BIOMES.md](BIOMES.md) | Mountains: about level 120 (operator); the climate rule that sets it. |
| Stacking and inventory (heading) | [MISC.md](MISC.md) | Every item stacks to 64; items of one kind join into one stack in the inventory (on the ground: open); merging stacks on the inventory screen; the pointer's stack dropped when any screen closes or on a right click outside it; Q drops 1 item, Control and Q the stack; Q works on any screen; take half, put one, put all and swap as in the reference game, except on the crafting output slot, which takes nothing and gives its output to the pointer on a left click and to the inventory on any other mouse button. |
| Sound (title) | [SOUND.md](SOUND.md) | Loudness, length and variants of every sound, variation, reach and timing, the volume setting, block materials (all open, starting values). |
| Sound: block materials (heading) | [SOUND.md](SOUND.md) | Which material (earth, grass, sand, gravel, snow, stone, wood, plant, glass, cloth or none) each block kind sounds like. |
| Sound: loudness and length (heading) | [SOUND.md](SOUND.md) | Relative loudness in dB (hits 0 dB, steps -18 dB), length and number of variants of every sound. |
| Sound: reach and timing (heading) | [SOUND.md](SOUND.md) | Full loudness to 2 blocks, silent from 16; a step every 1.6 blocks; a dig tap every 4 ticks; how often fire, lava and creatures sound. |
| Sound: variation (heading) | [SOUND.md](SOUND.md) | Pitch up to 5% and loudness up to 2 dB up or down; no variant twice in a row. |
| Starving | [PLAYER.md](PLAYER.md) | Starving damage; it stops at 10 health on easy only. |
| Status of values (heading) | [CONVENTIONS.md](CONVENTIONS.md) | Legend of `operator`, `template`, `reference`, `open`. |
| Sun and moon (heading) | [LIGHT.md](LIGHT.md) | The sun and the moon drawn as squares where their light comes from; the sun about 6 degrees wide, the moon about 5; shown only above the horizon. |
| Sunlight, moonlight, shadows | [LIGHT.md](LIGHT.md) | Where the light of the world comes from through the day (east at 06:00, highest at noon, west at sunset, the moon across from the sun by night); shadows start off and are desktop only. |
| Taming (wolf) | [CREATURES.md](CREATURES.md) | Open: bones needed to tame a wolf. |
| Terrain parameters (heading) | [BIOMES.md](BIOMES.md) | Starting values, open, subject to calibration (issue #27): the five noise values and peaks and valleys (Noise values), their bands (Bands), the ordered rule that gives each place one biome (Biome choice), each biome's base temperature and bands (Biome bands), trees per chunk and tree mix (Trees per biome), and sample places with their biome and snow (Check table). |
| Terrain height (heading) | [WORLD.md](WORLD.md) | Starting values, open: surface level from base height (continentalness), inland share, relief (erosion) and peak share (peaks and valleys); sea floor at 60 or lower, usual surface 64 to 72, mountains to 136 and 192; the sandy shore. |
| Rivers (heading) | [WORLD.md](WORLD.md) | Starting values, open: cut where peaks and valleys is below -0.85; bed at level 58; width about 8 to 16 blocks of water. |
| Noise scales (heading) | [WORLD.md](WORLD.md) | Starting values, open: blocks per cycle of continentalness, erosion, weirdness, temperature and humidity. |
| Textures | [ART-STYLE.md](ART-STYLE.md) | Block, item and creature texture sizes. |
| Tick | [FURNACE.md](FURNACE.md), [BREAKING-TIMES.md](BREAKING-TIMES.md) | One tick lasts 0.05 second; 20 ticks make 1 second. |
| Tilled dirt | [BLOCKS.md](BLOCKS.md), [CROPS.md](CROPS.md), [RECIPES.md](RECIPES.md) | Wet state; wetting range and pace; made with a hoe, no recipe. |
| Tool materials and tiers | [RECIPES.md](RECIPES.md), [BREAKING-TIMES.md](BREAKING-TIMES.md) | Tool recipes by material; tool speeds by material. |
| Torch | [RECIPES.md](RECIPES.md), [LIGHT.md](LIGHT.md), [BLOCKS.md](BLOCKS.md) | Recipe; light level 14; the state `facing` (`up`, `north`, `south`, `east`, `west`). |
| Trees: leaves and saplings (heading) | [MISC.md](MISC.md) | Open numbers for leaves and saplings. |
| Tree types (heading) | [BIOMES.md](BIOMES.md) | Which tree type grows in which MVP biome: oak, birch, beech and pine. |
| Volume setting (heading) | [SOUND.md](SOUND.md) | 0% to 100% in steps of 5%, starting at 80%. |
| View distance | [WORLD.md](WORLD.md) | View distances the player can choose. |
| New still water | [FLUIDS.md](FLUIDS.md) | Flowing water with 2 or more still water blocks beside it, over a block water cannot flow into, turns into still water. |
| View under water (heading) | [FLUIDS.md](FLUIDS.md) | Dark blue view under water, thick at first and clearing with time; the eyes count, not the feet. |
| Water (heading) | [FLUIDS.md](FLUIDS.md) | Water spread (7 blocks, one block every 5 ticks, evenly, unlimited fall), levels, new still water between two still water blocks, blocks swept away by water. |
| Wear (heading) | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) | Hoe uses by material; open: uses of the other tools and the swords. |
| Wild patches (heading) | [CROPS.md](CROPS.md) | Size of the wild patches of potatoes and carrots, how often a chunk holds one, in which biomes, and that its crops are grown and do not grow. |
| Wolf | [CREATURES.md](CREATURES.md) | Health wild and tamed, size, bite (open). |
| Workbench | [RECIPES.md](RECIPES.md) | Recipe; 3 by 3 grid. |
| World height (heading) | [WORLD.md](WORLD.md) | 256 blocks tall: lowest level 0 (bedrock), highest level 255; surface at 64, sea level at 62; land up to level 192 on the highest mountains. |
| World names (heading) | [MISC.md](MISC.md) | Default name: 8 random characters. |
| Fluids: water and lava (title) | [FLUIDS.md](FLUIDS.md) | Water and lava. |
| Tools and weapons (title) | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) | Hit damage, damage formula, sharpness, attack cooldown and wear. |
| Miscellaneous (title) | [MISC.md](MISC.md) | Small definitions. |
| Blocks (title) | [BLOCKS.md](BLOCKS.md) | Ids, states and shapes. |
| Player (title) | [PLAYER.md](PLAYER.md) | Health, movement, falls, air and reach. |
| Recipes (title) | [RECIPES.md](RECIPES.md) | Crafting grids and recipes. |
| World (title) | [WORLD.md](WORLD.md) | Height, land shape, terrain height, rivers, noise scales, chunks, distances, ore, caves and ravines. |
| World generation (title) | [WORLD-GENERATION.md](WORLD-GENERATION.md) | Generation steps and feature order. |

# Game mechanics: numbers and data

This directory holds the numbers and data that the goal states in `specification/` refer to. The operator writes it, section by section. The goal states themselves never contain numbers (`specification/SPECIFICATION.md`).

Each file answers one question. Load the one file that holds the fact you need: the dictionary below maps every term and every heading to its file.

## Status words

Values carry a status word, defined in [CONVENTIONS.md](CONVENTIONS.md) (Status of values).

## Files

| File | Question it answers |
|---|---|
| [CONVENTIONS.md](CONVENTIONS.md) | Which conventions do the numbers follow, and what do the status words mean? |
| [WORLD.md](WORLD.md) | How high is the world, what shape is the land, how high does it rise where, where are rivers cut, how large are the noise regions, how is it divided, where do bedrock and ore lie, and how large are caves and ravines? |
| [WORLD-GENERATION.md](WORLD-GENERATION.md) | In which order are the steps of world generation run, and in which order are features placed? |
| [PACKS.md](PACKS.md) | How many packs may a world use, and how large may a pack and its files be? |
| [MULTIPLAYER.md](MULTIPLAYER.md) | How long may a username be, how many players fit a world, and how long does a sign-in last? |
| [BIOMES.md](BIOMES.md) | Which biomes does the MVP have, what does each hold, which tree types grow where, where does snow lie, and which terrain parameters place them (open: starting values)? |
| [FLOWERS.md](FLOWERS.md) | Which flowers does the MVP have, where does each grow, and on which ground? |
| [BLOCKS.md](BLOCKS.md) | What ids, states and properties do blocks have, what does each drop and which tool does it need, and what shapes do blocks have? |
| [RECIPES.md](RECIPES.md) | What does each crafting recipe take and give, and in which grid? |
| [FURNACE.md](FURNACE.md) | What does the furnace smelt, how long does it take, and how long does each fuel burn? |
| [BREAKING-TIMES.md](BREAKING-TIMES.md) | How hard is each block, how long does it take to break, and how does a break show its progress? |
| [ART-STYLE.md](ART-STYLE.md) | How large are textures, how are models built, and how are block textures drawn and coloured? |
| [INTERFACE.md](INTERFACE.md) | What colours, opacities, blur, corner radii, sizes and text sizes does the interface use, in the light and the dark colour scheme, and which scheme does a new player start with? |
| [LIGHT.md](LIGHT.md) | Which blocks give light, and how much, how bright is each block face drawn, and how does sky light follow the time of day? |
| [SIGNALS.md](SIGNALS.md) | How far does a signal run along copper wire, how long do buttons and plates stay down, and what are the signal blocks made of? |
| [FIRE.md](FIRE.md) | How does fire start, spread, burn, go out and hurt? |
| [FLUIDS.md](FLUIDS.md) | How do water and lava spread, what does lava do to the player, and where is lava found? |
| [FALLING-BLOCKS.md](FALLING-BLOCKS.md) | The fall speed of sand and gravel, and the damage of a falling block that lands on the player. |
| [GLASS.md](GLASS.md) | How is glass made and broken, and how does light pass through it? |
| [OBSIDIAN.md](OBSIDIAN.md) | How does obsidian form, how hard is it, and what mines it? |
| [PLAYER.md](PLAYER.md) | How much health does the player have, how fast does the player move, and how far can the player reach? |
| [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) | How much do hits hurt, how is a hit's damage worked out, how fast does an item recover after a hit, and how long do tools last? |
| [FOOD.md](FOOD.md) | How much does each food fill the hunger bar, how do saturation and exhaustion work, how long does eating take, and how does poisoning work? |
| [CREATURES.md](CREATURES.md) | How much health do creatures have, where do they appear and vanish, and how large are they? |
| [BIRDS.md](BIRDS.md) | How large are the birds, when do they appear and leave, how do they move and how often do they call? |
| [CROPS.md](CROPS.md) | How do crops grow, and what do they give, with the reference game's crop numbers for comparison? |
| [FISHING.md](FISHING.md) | When does a fish bite, and how long is there to catch it? |
| [WAYPOINTS.md](WAYPOINTS.md) | How near must a waypoint be to show its marker, how faint is a marker, how long may a waypoint name be, and how many waypoints may a player have? |
| [GRAPHICS.md](GRAPHICS.md) | What steps do the graphics settings have, what do the presets set, and how fast must the game run? |
| [CONTROLLER.md](CONTROLLER.md) | What numbers does the game controller use? |
| [SAVING.md](SAVING.md) | How often does the game save, which versions does a save record, what is the save file, and where are saves, settings and key bindings kept on each platform? |
| [SOUND.md](SOUND.md) | How loud, how long, how far and how varied is each group of sounds, how often do repeating sounds play, what range does the loudness setting have, how much music is there, and which material does each block sound like? |
| [MISC.md](MISC.md) | Small definitions: stacking, the hotbar, picking up, items on the ground, trees, world names, the new world's starting choices, sleeping, the script memory. |

## Dictionary

Every heading of every file in this directory, and the terms they define, with the file that defines each. Headings are marked "(heading)".

| Term or topic | Defined in |
|---|---|
| Air (block) | [BLOCKS.md](BLOCKS.md) |
| Air under water, air bar | [PLAYER.md](PLAYER.md) |
| Archer | [CREATURES.md](CREATURES.md) |
| Arrows on the ground | [MISC.md](MISC.md) |
| Art style (heading) | [ART-STYLE.md](ART-STYLE.md) |
| Attack cooldown (heading) | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) |
| Attack speed | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) |
| Look turn speed, dead zone, double-tap windows, repeat pace of a held trigger | [CONTROLLER.md](CONTROLLER.md) |
| Auto-save interval | [SAVING.md](SAVING.md) |
| Bed | [BLOCKS.md](BLOCKS.md), [RECIPES.md](RECIPES.md) |
| Bedrock | [WORLD.md](WORLD.md), [BREAKING-TIMES.md](BREAKING-TIMES.md) |
| Biome list (heading) | [BIOMES.md](BIOMES.md) |
| Biome placement (heading) | [BIOMES.md](BIOMES.md) |
| Biomes (title) | [BIOMES.md](BIOMES.md) |
| Bonemeal on flowers (heading) | [FLOWERS.md](FLOWERS.md) |
| Block highlight (look) | [INTERFACE.md](INTERFACE.md) |
| Block textures: look (heading) | [ART-STYLE.md](ART-STYLE.md) |
| Block textures: palette (heading) | [ART-STYLE.md](ART-STYLE.md) |
| Blast resistance | [OBSIDIAN.md](OBSIDIAN.md) |
| Block ids and states | [BLOCKS.md](BLOCKS.md) |
| Block properties, drops, origin | [BLOCKS.md](BLOCKS.md) |
| Blocks: plants (heading) | [BLOCKS.md](BLOCKS.md) |
| Block light, sky light | [LIGHT.md](LIGHT.md) |
| Block size | [BLOCKS.md](BLOCKS.md) |
| Blocks: ids and states (heading) | [BLOCKS.md](BLOCKS.md) |
| Blocks: properties (heading) | [BLOCKS.md](BLOCKS.md) |
| Blocks: drops and tools (heading) | [BLOCKS.md](BLOCKS.md) |
| Blocks: log orientation (heading) | [BLOCKS.md](BLOCKS.md) |
| Blocks: snow (heading) | [BLOCKS.md](BLOCKS.md) |
| Blocks: shapes (heading) | [BLOCKS.md](BLOCKS.md) |
| Bonemeal | [RECIPES.md](RECIPES.md) |
| Bread, dough | [RECIPES.md](RECIPES.md), [FURNACE.md](FURNACE.md), [FOOD.md](FOOD.md) |
| Felling a tree (heading) | [BREAKING-TIMES.md](BREAKING-TIMES.md) |
| Break progress (heading) | [BREAKING-TIMES.md](BREAKING-TIMES.md) |
| Breaking times (heading) | [BREAKING-TIMES.md](BREAKING-TIMES.md) |
| Breeding | [CREATURES.md](CREATURES.md) |
| Burn value, spread value | [FIRE.md](FIRE.md) |
| Burning (damage) | [FIRE.md](FIRE.md), [FLUIDS.md](FLUIDS.md) |
| Catch window | [FISHING.md](FISHING.md) |
| Caves and ravines (heading) | [WORLD.md](WORLD.md) |
| Charcoal | [FURNACE.md](FURNACE.md) |
| Chest, large chest | [BLOCKS.md](BLOCKS.md), [RECIPES.md](RECIPES.md) |
| Chunks (heading) | [WORLD.md](WORLD.md) |
| Cloud, clouds | [BLOCKS.md](BLOCKS.md), [WORLD.md](WORLD.md) |
| Climate and snow (heading) | [BIOMES.md](BIOMES.md) |
| Collision height | [BLOCKS.md](BLOCKS.md) |
| Colour schemes, light and dark | [INTERFACE.md](INTERFACE.md) |
| Conventions and status words (title) | [CONVENTIONS.md](CONVENTIONS.md) |
| Convention: powers of two (heading) | [CONVENTIONS.md](CONVENTIONS.md) |
| Crosshair, message area, debug overlay (sizes) | [INTERFACE.md](INTERFACE.md) |
| Critical hit | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) |
| Cow, pig, sheep, chicken | [CREATURES.md](CREATURES.md), [FOOD.md](FOOD.md) |
| Creative mode values | [PLAYER.md](PLAYER.md), [BREAKING-TIMES.md](BREAKING-TIMES.md) |
| Creatures (heading) | [CREATURES.md](CREATURES.md) |
| Creatures: appearing and vanishing (heading) | [CREATURES.md](CREATURES.md) |
| Creatures: health (heading) | [CREATURES.md](CREATURES.md) |
| Creatures: sizes (heading) | [CREATURES.md](CREATURES.md) |
| Crops (heading) | [CROPS.md](CROPS.md) |
| Crops: reference values (heading) | [CROPS.md](CROPS.md) |
| Damage from hits | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) |
| Damage formula (heading) | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) |
| Data folder, debug data folder (`dev-data/`), world id | [SAVING.md](SAVING.md) |
| Dawn, noon, dusk, night | [MISC.md](MISC.md), [LIGHT.md](LIGHT.md) |
| Day length | [LIGHT.md](LIGHT.md) |
| Despawning, fading | [CREATURES.md](CREATURES.md), [MISC.md](MISC.md) |
| Difficulty values | [PLAYER.md](PLAYER.md), [CREATURES.md](CREATURES.md), [FIRE.md](FIRE.md) |
| Distance fog (heading) | [WORLD.md](WORLD.md) |
| Drowning | [PLAYER.md](PLAYER.md) |
| Egg, boiled egg | [FURNACE.md](FURNACE.md), [FOOD.md](FOOD.md), [CREATURES.md](CREATURES.md) |
| Exhaustion | [FOOD.md](FOOD.md), [PLAYER.md](PLAYER.md) |
| Face shading (heading), corner shading, grass tops | [LIGHT.md](LIGHT.md) |
| Fall damage | [PLAYER.md](PLAYER.md), [FLUIDS.md](FLUIDS.md) |
| Fence, fence gate, wooden door | [BLOCKS.md](BLOCKS.md), [RECIPES.md](RECIPES.md) |
| Fire (heading) | [FIRE.md](FIRE.md) |
| Fire: damage (heading) | [FIRE.md](FIRE.md) |
| Fire: difficulty (heading) | [FIRE.md](FIRE.md) |
| Fire: starting (heading) | [FIRE.md](FIRE.md) |
| Fish (creature) | [CREATURES.md](CREATURES.md) |
| Fishing (heading) | [FISHING.md](FISHING.md) |
| Fishing rod | [RECIPES.md](RECIPES.md), [FURNACE.md](FURNACE.md) |
| Feature order (heading) | [WORLD-GENERATION.md](WORLD-GENERATION.md) |
| Flower kinds (heading) | [FLOWERS.md](FLOWERS.md) |
| Flower pots (heading) | [FLOWERS.md](FLOWERS.md) |
| Ids, Where flowers grow (headings) | [FLOWERS.md](FLOWERS.md) |
| Flowers (title) | [FLOWERS.md](FLOWERS.md) |
| Flowers not in the MVP (heading) | [FLOWERS.md](FLOWERS.md) |
| Field of view | [PLAYER.md](PLAYER.md) |
| Flying speed | [PLAYER.md](PLAYER.md) |
| Food (heading) | [FOOD.md](FOOD.md) |
| Food: saturation (heading) | [FOOD.md](FOOD.md) |
| Food: exhaustion and falling hunger (heading) | [FOOD.md](FOOD.md) |
| Food: values (heading) | [FOOD.md](FOOD.md) |
| Fuel | [FURNACE.md](FURNACE.md) |
| Generation steps (heading) | [WORLD-GENERATION.md](WORLD-GENERATION.md) |
| Ground (heading) | [FLOWERS.md](FLOWERS.md) |
| Grass per biome (heading) | [BIOMES.md](BIOMES.md) |
| Furnace (heading) | [FURNACE.md](FURNACE.md) |
| Furnace (block) | [BLOCKS.md](BLOCKS.md), [RECIPES.md](RECIPES.md), [LIGHT.md](LIGHT.md) |
| Glass (heading) | [GLASS.md](GLASS.md) |
| Gloomer, murkling, cackler | [CREATURES.md](CREATURES.md) |
| Ignition odds | [FIRE.md](FIRE.md) |
| Hardness | [BREAKING-TIMES.md](BREAKING-TIMES.md), [BLOCKS.md](BLOCKS.md) |
| Hardness and tool speed (heading) | [BREAKING-TIMES.md](BREAKING-TIMES.md) |
| Healing | [PLAYER.md](PLAYER.md) |
| Health (player) | [PLAYER.md](PLAYER.md) |
| High grass | [CROPS.md](CROPS.md), [BLOCKS.md](BLOCKS.md) |
| Hitting creatures (heading) | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) |
| Hotbar | [MISC.md](MISC.md), [INTERFACE.md](INTERFACE.md) |
| Hunger bar | [FOOD.md](FOOD.md) |
| Ids (heading) | [BLOCKS.md](BLOCKS.md) |
| Interface (title) | [INTERFACE.md](INTERFACE.md) |
| Interface: units, colour schemes, colour scheme setting, contrast, glass, shapes, text, icons, HUD, tooltip, screens (headings) | [INTERFACE.md](INTERFACE.md) |
| Item states | [BLOCKS.md](BLOCKS.md) |
| Items on the ground (heading) | [MISC.md](MISC.md) |
| Jump height, step height | [PLAYER.md](PLAYER.md) |
| Lakes | [WORLD.md](WORLD.md) |
| Lava (heading) | [FLUIDS.md](FLUIDS.md) |
| Lava: where it is found (heading) | [FLUIDS.md](FLUIDS.md) |
| Lava and water meeting | [FLUIDS.md](FLUIDS.md) |
| Lava and fire | [FIRE.md](FIRE.md) |
| Leaf decay, sapling growth | [MISC.md](MISC.md) |
| Land shape (heading) | [WORLD.md](WORLD.md) |
| Level rule | [WORLD.md](WORLD.md) |
| Light (heading) | [LIGHT.md](LIGHT.md) |
| Light sources (heading) | [LIGHT.md](LIGHT.md) |
| Light level for hostile creatures | [CREATURES.md](CREATURES.md), [LIGHT.md](LIGHT.md) |
| Log orientation | [BLOCKS.md](BLOCKS.md) |
| Loudness setting (heading) | [SOUND.md](SOUND.md) |
| Movement speeds | [PLAYER.md](PLAYER.md) |
| Movement in lava | [FLUIDS.md](FLUIDS.md) |
| Oases | [BIOMES.md](BIOMES.md) |
| Obsidian (heading) | [OBSIDIAN.md](OBSIDIAN.md) |
| Obsidian: forming (heading) | [OBSIDIAN.md](OBSIDIAN.md) |
| Neighbouring biomes (heading) | [BIOMES.md](BIOMES.md) |
| New world: starting choices (heading) | [MISC.md](MISC.md) |
| Ore (heading) | [WORLD.md](WORLD.md) |
| Short protection and push back (heading) | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) |
| Other damage rules: open (heading) | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) |
| Picking up (heading) | [MISC.md](MISC.md) |
| Planks | [RECIPES.md](RECIPES.md) |
| Player: death and return (heading) | [PLAYER.md](PLAYER.md) |
| Player: falls, air and drowning (heading) | [PLAYER.md](PLAYER.md) |
| Player: health and healing (heading) | [PLAYER.md](PLAYER.md) |
| Player: movement (heading) | [PLAYER.md](PLAYER.md) |
| Player: swimming (heading) | [PLAYER.md](PLAYER.md) |
| Player size | [CREATURES.md](CREATURES.md) |
| Poisoning | [FOOD.md](FOOD.md) |
| Reach (heading) | [PLAYER.md](PLAYER.md) |
| Recipes: grids (heading) | [RECIPES.md](RECIPES.md) |
| Recipes: grids and counts (heading) | [RECIPES.md](RECIPES.md) |
| Recipes: planks (heading) | [RECIPES.md](RECIPES.md) |
| Rivers | [WORLD.md](WORLD.md), [BIOMES.md](BIOMES.md) |
| Saturation | [FOOD.md](FOOD.md), [CROPS.md](CROPS.md) |
| Save file (heading) | [SAVING.md](SAVING.md) |
| Save locations (heading) | [SAVING.md](SAVING.md) |
| Save versions (heading) | [SAVING.md](SAVING.md) |
| Saving (heading) | [SAVING.md](SAVING.md) |
| Script memory (heading) | [MISC.md](MISC.md) |
| Shadow quality (heading) | [LIGHT.md](LIGHT.md) |
| Reference heights (heading) | [WORLD.md](WORLD.md) |
| Snow, snow block, snowball | [BLOCKS.md](BLOCKS.md), [BREAKING-TIMES.md](BREAKING-TIMES.md), [RECIPES.md](RECIPES.md) |
| Sea level | [WORLD.md](WORLD.md), [BIOMES.md](BIOMES.md), [FLUIDS.md](FLUIDS.md) |
| Sharpness (heading) | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) |
| Sky and clouds (heading) | [WORLD.md](WORLD.md) |
| Sky light and time of day (heading) | [LIGHT.md](LIGHT.md) |
| Simulation distance (heading) | [WORLD.md](WORLD.md) |
| Sleeping (heading) | [MISC.md](MISC.md) |
| Smelting time | [FURNACE.md](FURNACE.md) |
| Snow line | [BIOMES.md](BIOMES.md) |
| Stacking and inventory (heading) | [MISC.md](MISC.md) |
| Sound (title) | [SOUND.md](SOUND.md) |
| Sound: music (heading) | [SOUND.md](SOUND.md) |
| Sound: block materials (heading) | [SOUND.md](SOUND.md) |
| Sound: loudness and length (heading) | [SOUND.md](SOUND.md) |
| Sound: reach and timing (heading) | [SOUND.md](SOUND.md) |
| Sound: variation (heading) | [SOUND.md](SOUND.md) |
| Starving | [PLAYER.md](PLAYER.md) |
| Status of values (heading) | [CONVENTIONS.md](CONVENTIONS.md) |
| Sun and moon (heading) | [LIGHT.md](LIGHT.md) |
| Sunlight, moonlight, shadows | [LIGHT.md](LIGHT.md) |
| Taming (wolf) | [CREATURES.md](CREATURES.md) |
| Terrain parameters (heading) | [BIOMES.md](BIOMES.md) |
| Terrain height (heading) | [WORLD.md](WORLD.md) |
| Rivers (heading) | [WORLD.md](WORLD.md) |
| Noise scales (heading) | [WORLD.md](WORLD.md) |
| Textures, texture palette per material and tree type | [ART-STYLE.md](ART-STYLE.md) |
| Tooltip | [INTERFACE.md](INTERFACE.md) |
| Tick | [BREAKING-TIMES.md](BREAKING-TIMES.md) |
| Tilled dirt | [BLOCKS.md](BLOCKS.md), [CROPS.md](CROPS.md), [RECIPES.md](RECIPES.md) |
| Tool materials and tiers | [RECIPES.md](RECIPES.md), [BREAKING-TIMES.md](BREAKING-TIMES.md) |
| Torch | [RECIPES.md](RECIPES.md), [LIGHT.md](LIGHT.md), [BLOCKS.md](BLOCKS.md) |
| Trees: leaves and saplings (heading) | [MISC.md](MISC.md) |
| Tree types (heading) | [BIOMES.md](BIOMES.md) |
| View distance | [WORLD.md](WORLD.md) |
| New still water | [FLUIDS.md](FLUIDS.md) |
| View under water (heading) | [FLUIDS.md](FLUIDS.md) |
| Water (heading) | [FLUIDS.md](FLUIDS.md) |
| Wear (heading) | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) |
| Wild patches (heading) | [CROPS.md](CROPS.md) |
| Wolf | [CREATURES.md](CREATURES.md) |
| Waypoint markers (heading) | [WAYPOINTS.md](WAYPOINTS.md) |
| Waypoint names (heading) | [WAYPOINTS.md](WAYPOINTS.md) |
| Number of waypoints (heading) | [WAYPOINTS.md](WAYPOINTS.md) |
| Waypoints (title) | [WAYPOINTS.md](WAYPOINTS.md) |
| Compass (recipe) | [RECIPES.md](RECIPES.md) |
| Workbench | [RECIPES.md](RECIPES.md) |
| World height (heading) | [WORLD.md](WORLD.md) |
| World names (heading) | [MISC.md](MISC.md) |
| Fluids: water and lava (title) | [FLUIDS.md](FLUIDS.md) |
| Tools and weapons (title) | [TOOLS-AND-WEAPONS.md](TOOLS-AND-WEAPONS.md) |
| Miscellaneous (title) | [MISC.md](MISC.md) |
| Blocks (title) | [BLOCKS.md](BLOCKS.md) |
| Player (title) | [PLAYER.md](PLAYER.md) |
| Recipes (title) | [RECIPES.md](RECIPES.md) |
| World (title) | [WORLD.md](WORLD.md) |
| World generation (title) | [WORLD-GENERATION.md](WORLD-GENERATION.md) |
| Button, pressure plate, lever | [SIGNALS.md](SIGNALS.md) |
| Copper wire | [SIGNALS.md](SIGNALS.md) |
| Signal strength | [SIGNALS.md](SIGNALS.md) |
| Signals (title) | [SIGNALS.md](SIGNALS.md) |
| Signals: breaking, fuel and sound (heading) | [SIGNALS.md](SIGNALS.md) |
| Signals: ids and states (heading) | [SIGNALS.md](SIGNALS.md) |
| Signals: recipes (heading) | [SIGNALS.md](SIGNALS.md) |
| Signals: strength and timing (heading) | [SIGNALS.md](SIGNALS.md) |

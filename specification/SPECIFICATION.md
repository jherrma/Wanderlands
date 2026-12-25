# Wanderlands specification

This directory states what Wanderlands and its releases must be, as goal states. This file is the entry point. It says what each file covers and in which order to read them.

## What the files contain

- Every file states goal states only: what the player can observe, what must always be true, and what the server decides.
- No file says how the game is built. Technical choices and the rules for building the game are in `AGENTS.md`, `TOOLS.md` and `PROTOCOL.md`.
- No file holds game data such as complete lists of blocks, items or recipes, or numbers such as durations, amounts and chances. Data and numbers belong in the game spec, `game-mechanics/`, which the operator writes.
- Detailed behaviour specs for single features are in `specs/`. They must agree with the goal states here.
- Each file lists its open questions in an `Open questions` section at its end. Files state goals only, with no justification; the reasons for a change are in its pull request and git history.

## What is in the MVP

The specification is limited to a Minecraft-like MVP. The MVP contains exactly:

- World generation: terrain, sea level, caves, ravines and bedrock, the same from the same seed.
- Day and night: a sun and a moon, and a day and night cycle (`WORLD.md`).
- Biomes: the small set the terrain needs: plains, forest, desert, ocean, mountains with snow on their tops, and conifer forest (`BIOMES.md`).
- The player and the basic player mechanics: movement, breaking and placing blocks, health.
- Game modes: survival and creative (flight, an unlimited inventory, no damage, hunger that does not fall, instant breaking).
- Difficulty: peaceful, easy, medium and hard, changeable in the settings.
- Fluids and falling blocks: water that flows and spreads, lava that makes cobblestone or stone where it flows into water, turns into obsidian where water touches still lava, and starts fires, and sand and gravel that fall.
- Fire: a block that burns wooden blocks, spreads to them, hurts the player and creatures and goes out (`FIRE.md`).
- Food and hunger: a hunger bar, eating, raw beef, pork, chicken and mutton hunted from creatures and cooked in the furnace, fish caught with a fishing rod and cooked in the furnace (raw pork, raw chicken, raw mutton and raw fish can poison, but poisoning cannot kill), eggs boiled in the furnace, potatoes, eaten raw or baked in the furnace, carrots, and bread made from wheat.
- Creatures: friendly animals (cow, pig, sheep, chicken and horse, and one fish creature of the sea, which is not the fish caught with a fishing rod), bred with wheat or wheat seeds, with young that grow up; the wolf, a neutral creature tamed with bones that follows, defends and sits; and hostile creatures that appear where the light level is low and drop bones: the gloomer, which strikes, the archer, which shoots arrows and drops string, the murkling, which climbs walls, and the cackler, which explodes.
- Bones, bonemeal that grows saplings at once and moves crops forward, wool, scissors, flint, the lighter, string, arrows, the fishing rod, fences that cannot be jumped over, fence gates, wooden and stone stairs, and the bed that sets the spawn point and skips the night.
- Tools and weapons: the basic tools (pickaxe, shovel, axe and hoe), the sword, wear, and one damage rule shared by the player and creatures.
- Simple recipes, the workbench, buckets, and the furnace, which smelts ore into ingots, burns wood into charcoal, turns sand into glass, bakes bread and cooks food.
- Signals: copper wire that carries a signal, levers, buttons and pressure plates that send it, and wooden doors and fence gates that answer it (`SIGNALS.md`).
- Glass: the glass block, made from sand in the furnace, and the glass pane, made from glass blocks (`BLOCKS.md`).
- Compass and waypoints: a crafted compass that opens the list of the player's named waypoints, to add, track and delete them, and, while the compass is in hand, markers in the HUD that show where they are (`WAYPOINTS.md`).
- Menus: the main menu over a drawn scene, with Continue (or New world when no world has been played), Saved worlds, Settings and Quit, and submenus whose frosted panels lie over the softened scene (`MENUS.md`).
- Interface: the frosted glass look in a light and a dark colour scheme, the controls, the hotbar and the status bars, the screens with slots, the message area and the icons (`INTERFACE.md`).
- Controls and the block highlight: the keys and mouse buttons, the controller layout, the on-screen keyboard for typing with a controller, the crosshair and the outline of the block the player points at (`CONTROLS.md`).
- Basic resources: coal, iron, gold, diamond and copper ore, dirt, grass block, snow, grass, high grass, flowers, trees with wood and leaves (oak, birch, beech and pine), stone, cobblestone, sand, gravel, water and bedrock.
- Crops: potatoes, carrots and wheat, planted on tilled dirt made with the hoe.
- Travel: a boat to cross water, and the horse, tamed with wheat, saddled and ridden (`MOBS.md`, Horses; `ITEMS.md`, Boat).
- Multiplayer: playing alone, opening a world to the local network, joining a dedicated server, and signing in through the browser (`MULTIPLAYER.md`, `SERVER.md`).
- Sound: our own sounds for blocks, items, hits, water, fire and lava, fishing, creatures and the interface, heard from where they happen, and a loudness setting; no music (`SOUND.md`).

Everything else is an additional feature. Each one has its own file in `proposals/`, where it is refined first. A feature moves into `specification/` only after the operator approves it. The list of those files is in `proposals/README.md`.

## Reading order

Read the files in this order. Each file builds on the ones before it.

1. `PRODUCT.md`: what Wanderlands is, the MVP, the originality goal and the licence goal.
2. `ORIGINALITY.md`: where the originality goal is defined.
3. `PLATFORMS.md`: the three platforms, and the same world playing the same on each.
4. `RELEASES.md`: what the MVP release contains.
5. `WORLD.md`: scale, seeds, terrain, caves, ravines, bedrock, saves, and day and night with the sun and the moon.
6. `BIOMES.md`: the small set of MVP biomes.
7. `BLOCKS.md`: what blocks are, their properties and the MVP block kinds.
8. `ITEMS.md`: the inventory, stacking, basic tools, the sword and the MVP items.
9. `RECIPES.md`: simple recipes, the workbench and the furnace.
10. `PLAYER.md`: movement, breaking and placing blocks, health, death and return.
11. `TOOLS-AND-WEAPONS.md`: tools and the sword, fighting, wear, and the damage rule for the player and creatures.
12. `FLUIDS.md`: water and lava, how water spreads, where lava meets water, and how the player swims and runs out of air.
13. `FIRE.md`: fire, which blocks burn, how fire starts, spreads and goes out, and how it hurts.
14. `FALLING-BLOCKS.md`: sand and gravel that fall, land and stack.
15. `FOOD-AND-HUNGER.md`: the hunger bar, saturation, food, eating, and how hunger and health depend on each other.
16. `MOBS.md`: friendly, neutral and hostile creatures, where they appear, what they do and what they drop, breeding and taming.
    - `BIRDS.md`: the birds in the trees, when they come and go, how they behave and what they sound like.
17. `GAME-MODES.md`: survival and creative.
18. `DIFFICULTY.md`: peaceful, easy, medium and hard.
19. `MENUS.md`: the main menu, the submenus, the settings and the message area.
20. `CONTROLS.md`: the keys and mouse buttons, the controller, the crosshair and the block highlight.
21. `INTERFACE.md`: how the interface looks: the colour schemes, the frosted glass, the controls, the HUD, the screens with slots, the menus' layout and the icons.
22. `SOUND.md`: which events make a sound, how the sounds relate, and the loudness setting.
23. `SIGNALS.md`: copper wire, levers, buttons, pressure plates and the blocks that answer a signal.
24. `WAYPOINTS.md`: the compass, the compass screen, waypoints and their markers in the HUD.
25. `MULTIPLAYER.md`: playing alone and together, usernames, sign-in, joining and packs of a server.
26. `SERVER.md`: the dedicated server.

Fluids and falling blocks have one file each, because they are separate features that only meet where a block falls into water.

Everything else is in `proposals/`: graphics settings and ray tracing, admin commands, asset packs (which only change how the game looks and sounds), feature packs (which add content, new block and item kinds included), statistics, weather, armour, other languages, and the Meowlands-derived features.

## When a file is missing or silent

- `game-mechanics/` is written by the operator, section by section. Until a section exists, the data it will hold is not decided.
- When a goal here needs data or a number that `game-mechanics/` does not have yet, nobody fills the gap with a guess or a remembered value. Add an item to `WORK.md` that asks the question (`AGENTS.md` rule 11), and stop work on that part.
- When a file named here is missing, or a goal is unclear, ask the operator through `WORK.md` in the same way.
- When a spec in `specs/` or `game-mechanics/` disagrees with a goal here, do not pick one silently. Add an item to `WORK.md`.

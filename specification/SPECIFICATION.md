# Wanderlands specification

This directory states what Wanderlands and its releases must be, as goal states. This file is the entry point. It says what each file covers and in which order to read them.

## What the files contain

- Every file states goal states only: what the player can observe, what must always be true, and what the server decides.
- No file says how the game is built. Technical choices and the rules for building the game are in `AGENTS.md` and `TOOLS.md`.
- No file holds game data such as complete lists of blocks, items or recipes, or numbers such as durations, amounts and chances. Data and numbers belong in the game spec, `GAME-SPEC.md`, which the operator writes.
- Detailed behaviour specs for single features are in `specs/`. They must agree with the goal states here.
- Every file ends with a `Sources` section. Open questions are listed in an `Open questions` section just before it.

## What is in the MVP

The specification is limited to a Minecraft-like MVP. The MVP contains exactly:

- World generation: terrain, sea level, caves, ravines and bedrock, the same from the same seed.
- Day and night: a sun and a moon, and a day and night cycle (`WORLD.md`).
- Biomes: the small set the terrain needs.
- The player and the basic player mechanics: movement, breaking and placing blocks, health.
- Game modes: survival and creative (flight, an unlimited inventory, no damage, no hunger, instant breaking).
- Difficulty: peaceful, easy, medium and hard, changeable in the settings.
- Fluids and falling blocks: water that flows and spreads, and sand and gravel that fall.
- Food and hunger: a hunger bar, eating, raw beef, pork, chicken and mutton hunted from creatures and cooked in the furnace, fish caught with a fishing rod and cooked in the furnace (raw pork, raw chicken and raw fish can poison), eggs boiled in the furnace, potatoes, carrots, and bread made from wheat.
- Creatures: friendly animals (cow, pig, sheep and chicken, and one fish creature of the sea, which is not the fish caught with a fishing rod), bred with wheat or wheat seeds, with young that grow up; the wolf, a neutral creature tamed with bones that follows, defends and sits; and hostile creatures that appear where the light level is low and drop bones, among them the archer, which shoots arrows and drops string.
- Bones, bonemeal that grows saplings and crops at once, wool, scissors, string, arrows, the fishing rod, fences that cannot be jumped over, fence gates, and the bed that sets the spawn point.
- Tools and weapons: the basic tools (pickaxe, shovel, axe and hoe), the sword, wear, and one damage rule shared by the player and creatures.
- Simple recipes, the workbench, buckets, and the furnace, which smelts ore into ingots, burns wood into charcoal, bakes bread and cooks food.
- Menus: the main menu over a live example world, with Continue (or New world when no world has been played), Saved worlds and Quit, and submenus with solid backgrounds (`MENUS.md`).
- Controls and the block highlight: the keys and mouse buttons, the crosshair and the outline of the block the player points at (`CONTROLS.md`).
- Basic resources: coal, iron, gold, diamond and copper ore, dirt, grass block, grass, high grass, flowers, trees with wood and leaves (oak, birch, beech and pine), stone, cobblestone, sand, gravel, water and bedrock.
- Crops: potatoes, carrots and wheat, planted on tilled dirt made with the hoe.

Everything else is an additional feature. Each one has its own file in `proposals/`, where it is refined first. A feature moves into `specification/` only after the operator approves it. The list of those files is in `proposals/README.md`.

## Reading order

Read the files in this order. Each file builds on the ones before it.

1. `PRODUCT.md`: what Wanderlands is, the MVP, the originality goal and the licence goal.
2. `ORIGINALITY.md`: our own art, sound, names and text; how names are chosen; what Meowlands may contribute.
3. `PLATFORMS.md`: the four platforms, and the same world playing the same on each.
4. `RELEASES.md`: what the MVP release contains.
5. `WORLD.md`: scale, seeds, terrain, caves, ravines, bedrock, saves, and day and night with the sun and the moon.
6. `BIOMES.md`: the small set of MVP biomes.
7. `BLOCKS.md`: what blocks are, their properties and the MVP block kinds.
8. `ITEMS.md`: the inventory, stacking, basic tools, the sword and the MVP items.
9. `RECIPES.md`: simple recipes, the workbench and the furnace.
10. `PLAYER.md`: movement, breaking and placing blocks, health, death and return.
11. `TOOLS-AND-WEAPONS.md`: tools and the sword, fighting, wear, and the damage rule for the player and creatures.
12. `FLUIDS.md`: water, how it spreads, and how the player swims and runs out of air.
13. `FALLING-BLOCKS.md`: sand and gravel that fall, land and stack.
14. `FOOD-AND-HUNGER.md`: the hunger bar, food, eating, and how hunger and health depend on each other.
15. `MOBS.md`: friendly, neutral and hostile creatures, where they appear, what they do and what they drop, breeding and taming.
16. `GAME-MODES.md`: survival and creative.
17. `DIFFICULTY.md`: peaceful, easy, medium and hard.
18. `MENUS.md`: the main menu over a live example world, and the solid submenus.
19. `CONTROLS.md`: the keys and mouse buttons, the crosshair and the block highlight.

Fluids and falling blocks have one file each, because they are separate features that only meet where a block falls into water.

Everything else is in `proposals/`: graphics settings and ray tracing, local network hosting, multiplayer and the dedicated server, accounts, admin commands, asset packs, statistics, weather, armour, other languages, and the Meowlands-derived features.

## When a file is missing or silent

- `GAME-SPEC.md` is written by the operator, section by section. Until a section exists, the data it will hold is not decided.
- When a goal here needs data or a number that `GAME-SPEC.md` does not have yet, nobody fills the gap with a guess or a remembered value. Add an item to `WORK.md` that asks the question (`AGENTS.md` rule 11), and stop work on that part.
- When a file named here is missing, or a goal is unclear, ask the operator through `WORK.md` in the same way.
- When a spec in `specs/` or `GAME-SPEC.md` disagrees with a goal here, do not pick one silently. Add an item to `WORK.md`.

## Sources

- The MVP decision of the operator: the specification is limited to the MVP; other features moved to `proposals/`.
- Operator brief, 2026-12-09 (split of the former single specification file into this directory, and the new goal states).
- The former root specification file, agreed by the operator on 2026-12-09.
- Operator decision, 2026-12-09: fluids, falling blocks, and food and hunger are part of the MVP (moved from `proposals/`).
- Operator decision, 2026-12-09: creatures (friendly and hostile), and tools and weapons, are part of the MVP (moved from `proposals/`); armour is not.
- Operator answers, 2026-12-09 (open questions): day and night, flowers, high grass, crops, the hoe, buckets, bread and furnace cooking are part of the MVP; the creative-mode and difficulty rules above.
- Operator answers, 2026-12-09 (second round): the MVP foods, breeding, the wolf, the fish, sheep, wool, scissors, bones, bonemeal and the bed are part of the MVP.
- Operator answers, 2026-12-09 (third round): cows, pigs, sheep and chickens are the MVP animals (replacing the deer and the hare); eggs, the boiled egg, the raw and cooked meats, poisoning, young creatures, the archer, arrows, string, the fishing rod and fences are part of the MVP.
- Operator answers, 2026-12-09 (fourth round): mutton, the caught fish and cooked fish, fence gates and picking up arrows are part of the MVP; the main menu continues the last played world and opens the saved worlds.

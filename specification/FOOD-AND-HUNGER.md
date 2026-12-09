# Food and hunger

This file states the player's hunger, the food of the MVP, how eating works, and how hunger and health depend on each other. It is part of the MVP (`SPECIFICATION.md`). Numbers, such as how fast hunger falls and how much a food fills, are data in `GAME-SPEC.md`, which the operator writes and which does not exist yet.

## Hunger

- The player has hunger, shown as a hunger bar next to health (`PLAYER.md`). A full bar means the player is well fed; an empty bar means the player is starving.
- A new player in a new world starts with a full hunger bar. A player who returns after death starts with a full hunger bar, as with full health.
- Hunger is part of the player and is saved with the world (`WORLD.md`).
- Hunger applies in survival mode. Whether it applies in creative mode is an open question below and in `GAME-MODES.md`.

## How hunger falls

- Hunger falls slowly over time while game time passes. It does not fall while the game is paused.
- It falls faster while the player works hard: running, jumping, swimming, breaking blocks and hitting creatures (`TOOLS-AND-WEAPONS.md`). Standing still or walking costs the least.
- Hunger never falls below empty.
- How fast hunger falls, and how much each activity adds, are data in `GAME-SPEC.md`. A harder difficulty never makes hunger fall more slowly than an easier one (`DIFFICULTY.md`).

## Food

- Food is an item the player can eat (`ITEMS.md`). Eating it fills the hunger bar.
- Each kind of food fills the bar by its own amount. The amounts are data in `GAME-SPEC.md`.
- The MVP has two foods:
  - the **apple**: breaking leaves sometimes gives an apple (`BLOCKS.md`);
  - **meat**: friendly creatures, the deer and the hare, drop it when they die (`MOBS.md`). The MVP has no cooking, so meat is eaten as it is.
- No MVP recipe makes food (`RECIPES.md`).
- Apples come back: a sapling grows into a new tree with new leaves, so a player who plants trees always has a source of food. Whether friendly creatures, and so meat, come back is an open question in `MOBS.md`.
- Food stacks in the inventory like other items, up to the limit for its kind (`ITEMS.md`).

## Eating

- The player eats by holding food in hand and using it.
- Eating takes a short moment, which the player can see and hear. When it ends, one food item is used up and the hunger bar fills by that food's amount.
- The player can stop eating before it ends, by letting go of the use action or changing the item in hand. Nothing is used up and the bar does not change.
- A player whose hunger bar is full cannot start eating.
- Food that would fill the bar beyond full fills it to full; the rest is lost.

## When hunger is low or empty

- When the hunger bar is low, the player's health stops coming back (see below).
- When the hunger bar is empty, the player is starving and is hurt over time, as far as the difficulty allows (`DIFFICULTY.md`). Starving hurts by the damage rule in `TOOLS-AND-WEAPONS.md`:
  - on peaceful, hunger never hurts the player;
  - on easy and medium, starving hurts the player but never kills them;
  - on hard, starving can kill the player.
- Eating ends starving at once.

## Hunger and health

- The player's health comes back over time while the player is fed well enough: while the hunger bar is above a level stated in `GAME-SPEC.md`.
- When the hunger bar falls below that level, health stops coming back. It starts again as soon as the player has eaten enough.
- On peaceful, health comes back even when the player has not eaten (`DIFFICULTY.md`).
- How fast health comes back is data in `GAME-SPEC.md`. A harder difficulty never makes it faster than an easier one.

## Not in the MVP

Cooking, raw and cooked food, crops, food freshness and the other Meowlands-derived food are in `proposals/FOOD-AND-MEOWLANDS-FEATURES.md`. Food from creatures beyond the meat of the MVP, such as milk and eggs, is in the same proposal.

## Open questions

- Does hunger apply in creative mode? (Same question as in `GAME-MODES.md`.)
- Does hunger fall at all on peaceful, or does the bar stay full or fill up by itself there?
- Does health coming back use up some hunger, so that healing costs food?
- Does a low hunger bar stop the player from running, as a warning before starving?
- Are the apple and meat enough food for the MVP? Other sources could be a berry bush, mushrooms in caves or fish in water (`MOBS.md`); crops and cooking stay outside the MVP.
- Does eating meat as it is, without cooking, have any downside? (Same question as in `MOBS.md`.)
- Do apples come only from the leaves of the oak-style tree, or also from the leaves of the birch, beech and pine (`BLOCKS.md`, `BIOMES.md`)? And only when leaves are broken, or also when leaves decay? (Leaf decay is an open question in `BLOCKS.md`.)
- Can the furnace (`BLOCKS.md`, `RECIPES.md`), cook food, for example meat? The operator has allowed food cooking in the furnace, but this file states that the MVP has no cooking and meat is eaten as it is. Until the operator decides, the furnace cooks nothing and the goals above stand.
- Does the MVP need any way to regain health other than time passing while fed?

## Sources

- Operator decision, 2026-12-09: food and hunger are part of the MVP.
- Operator decision, 2026-12-09: creatures are part of the MVP, so meat from friendly creatures is an MVP food.
- Operator brief, 2026-12-09.
- Operator decision, 2026-12-09: a furnace and more tree types are in the MVP; furnace cooking is carried as an open question because it conflicts with "no cooking in the MVP".
- The former proposal `proposals/FOOD-AND-HUNGER.md` (removed; its goals are restated here).
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

# Food and hunger

This file states the player's hunger, the food of the MVP, how eating works, and how hunger and health depend on each other. It is part of the MVP (`SPECIFICATION.md`). Numbers, such as how fast hunger falls and how much a food fills, are data in `GAME-SPEC.md`, which the operator writes and which does not exist yet.

## Hunger

- The player has hunger, shown as a hunger bar next to health (`PLAYER.md`). A full bar means the player is well fed; an empty bar means the player is starving.
- A new player in a new world starts with a full hunger bar. A player who returns after death starts with a full hunger bar, as with full health.
- Hunger is part of the player and is saved with the world (`WORLD.md`).
- Hunger applies in survival mode. In creative mode there is no hunger: the hunger bar does not apply (`GAME-MODES.md`).
- On peaceful, hunger does not fall: the hunger bar stays full (`DIFFICULTY.md`).

## How hunger falls

- Hunger falls slowly over time while game time passes. It does not fall while the game is paused.
- It falls faster while the player works hard: running, jumping, swimming, breaking blocks and hitting creatures (`TOOLS-AND-WEAPONS.md`). Standing still or walking costs the least.
- Healing uses up hunger: while the player's health comes back, the hunger bar falls by an amount for each step of health regained (see Hunger and health below). How much is data in `GAME-SPEC.md`.
- Hunger never falls below empty.
- How fast hunger falls, and how much each activity adds, are data in `GAME-SPEC.md`. A harder difficulty never makes hunger fall more slowly than an easier one (`DIFFICULTY.md`).

## Food

- Food is an item the player can eat (`ITEMS.md`). Eating it fills the hunger bar.
- Each kind of food fills the bar by its own amount. The amounts are data in `GAME-SPEC.md`.
- The foods of the MVP are meat, potatoes, carrots and bread.
- **Meat** comes as two items: raw meat and cooked meat.
  - **Raw meat** is dropped by the friendly creatures of the land, such as the deer, the hare and the sheep, when they die (`MOBS.md`). The player can eat it as it is, but it fills the hunger bar far less than cooked meat.
  - **Cooked meat** is raw meat cooked in the furnace (`RECIPES.md`). It fills the hunger bar far more than raw meat. Cooking food is in the MVP.
- **Potatoes and carrots** are foods. They are harvested from their crops (`BLOCKS.md`), and the player can eat them as they are.
- **Bread** is a food. Three wheat and a bucket of water make dough, and the furnace bakes dough into bread (`RECIPES.md`). Wheat is a crop (`BLOCKS.md`).
- **Fish.** The one kind of fish in the sea gives a food when the player catches or kills it (`MOBS.md`). Which food that is, is an open question in `MOBS.md`.
- How much each food fills the bar is an open number in `GAME-SPEC.md`.
- There are no apples in the MVP.
- New friendly creatures appear in the world from time to time, and friendly creatures can be bred with wheat, so meat does not run out where the player hunts (`MOBS.md`).
- Food stacks in the inventory like other items, up to the limit for its kind (`ITEMS.md`).

## Eating

- The player eats by holding food in hand and using it.
- Eating takes a short moment, which the player can see and hear. When it ends, one food item is used up and the hunger bar fills by that food's amount.
- The player can stop eating before it ends, by letting go of the use action or changing the item in hand. Nothing is used up and the bar does not change.
- A player whose hunger bar is full cannot start eating.
- Food that would fill the bar beyond full fills it to full; the rest is lost.

## When hunger is low or empty

- When the hunger bar is low, the player's health stops coming back (see below).
- When the hunger bar is low, the player cannot run (`PLAYER.md`). This warns the player before starving. The level is data in `GAME-SPEC.md`.
- When the hunger bar is empty, the player is starving and is hurt over time, as far as the difficulty allows (`DIFFICULTY.md`). Starving hurts by the damage rule in `TOOLS-AND-WEAPONS.md`:
  - on peaceful, hunger never hurts the player;
  - on easy and medium, starving hurts the player but never kills them;
  - on hard, starving can kill the player.
- Eating ends starving at once.

## Hunger and health

- The player's health comes back over time while the player is fed well enough: while the hunger bar is above a level stated in `GAME-SPEC.md`.
- When the hunger bar falls below that level, health stops coming back. It starts again as soon as the player has eaten enough.
- Health that comes back uses up hunger (see How hunger falls above), so healing costs food.
- On peaceful, health comes back even when the player has not eaten (`DIFFICULTY.md`). Because hunger does not fall on peaceful, healing there leaves the hunger bar full.
- How fast health comes back, and how much hunger it uses, are data in `GAME-SPEC.md`. A harder difficulty never makes it faster than an easier one.

## Not in the MVP

Station cooking, cooked dishes, crops beyond potatoes, carrots and wheat, food freshness and the other Meowlands-derived food are in `proposals/FOOD-AND-MEOWLANDS-FEATURES.md`. Food from creatures beyond the meat of the MVP, such as milk and eggs, is in the same proposal.

## Open questions

- Does the furnace cook any food besides raw meat, for example potatoes, and if so into what?
- Does the MVP need any way to regain health other than time passing while fed?

## Sources

- Operator decision, 2026-12-09: food and hunger are part of the MVP.
- Operator decision, 2026-12-09: creatures are part of the MVP, so meat from friendly creatures is an MVP food.
- Operator brief, 2026-12-09.
- Operator decision, 2026-12-09: a furnace and more tree types are in the MVP.
- Operator decision, 2026-12-09 (later): no apples in the MVP.
- Operator answers, 2026-12-09 (open questions): no hunger in creative mode; on peaceful hunger does not fall; the furnace cooks food; wheat, potatoes and carrots are crops in the MVP; bread, baked from dough, is a food.
- Operator answers, 2026-12-09 (second round): healing uses up hunger; low hunger stops running; the foods are meat, potatoes, carrots and bread; raw meat fills far less than cooked meat, which comes from the furnace; new friendly creatures appear and are bred with wheat; one fish in the sea gives food.
- The former proposal `proposals/FOOD-AND-HUNGER.md` (removed; its goals are restated here).
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

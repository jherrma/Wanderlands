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
- The foods of the MVP are raw and cooked beef, raw and cooked pork, raw and cooked chicken, raw and cooked mutton, fish and cooked fish, the boiled egg, potatoes, carrots and bread.
- **Meat** comes from four animals, each as a raw and a cooked item.
  - **Raw beef, raw pork, raw chicken and raw mutton** are dropped by the cow, the pig, the chicken and the sheep when they die (`MOBS.md`). Mutton is the sheep's meat. The player can eat them as they are, but each fills the hunger bar far less than its cooked form.
  - **Cooked beef, cooked pork, cooked chicken and cooked mutton** are the raw meats cooked in the furnace (`RECIPES.md`). Each fills the hunger bar far more than its raw form. Cooking food is in the MVP.
- **Fish.** The fish that the player catches with the fishing rod is a food (`ITEMS.md`). The player can eat it raw, or cook it in the furnace into cooked fish (`RECIPES.md`), which is also a food. The fish creature of the sea also drops the fish item when it dies (`MOBS.md`); a fish caught with the rod takes no creature out of the sea.
- **Poisoning.** Eating raw pork, raw chicken, raw mutton or raw fish has a chance to poison the player. Raw beef never poisons, and cooked food never poisons. The chance is an open number in `GAME-SPEC.md`.
  - A poisoned player takes damage, by the damage rule (`TOOLS-AND-WEAPONS.md`), and the poisoning wears off after some time. How much damage it does and how long it lasts are open numbers in `GAME-SPEC.md`.
  - Poisoning can kill the player: a poisoned player whose health is too low can die of it.
- **Boiled egg.** A chicken lays an egg now and then (`MOBS.md`). A raw egg cannot be eaten. A raw egg placed in the furnace becomes a boiled egg (`RECIPES.md`), which the player can eat.
- **Potatoes and carrots** are foods. They are harvested from their crops (`BLOCKS.md`), and the player can eat them as they are.
- **Bread** is a food. Three wheat and a bucket of water make dough, and the furnace bakes dough into bread (`RECIPES.md`). Wheat is a crop (`BLOCKS.md`).
- How much each food fills the bar is an open number in `GAME-SPEC.md`.
- There are no apples in the MVP.
- New friendly creatures appear in the world from time to time, and friendly creatures can be bred with wheat, so meat and eggs do not run out where the player hunts (`MOBS.md`).
- Food stacks in the inventory like other items, up to the limit for its kind (`ITEMS.md`).

## Eating

- The player eats by holding food in hand and using it with the right mouse button (`CONTROLS.md`).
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

Station cooking, cooked dishes, crops beyond potatoes, carrots and wheat, food freshness and the other Meowlands-derived food are in `proposals/FOOD-AND-MEOWLANDS-FEATURES.md`. Food from creatures beyond the meat and eggs of the MVP, such as milk, is in the same proposal.

## Open questions

- Does the furnace cook any food besides the raw meats, the fish and the egg, for example potatoes, and if so into what?
- Does the difficulty change poisoning, for example whether it can kill the player? Does poisoning do anything besides damage, such as making hunger fall faster? (That it can kill a player whose health is too low is stated above.)
- Does the MVP need any way to regain health other than time passing while fed?

## Sources

- Operator decision, 2026-12-09: food and hunger are part of the MVP.
- Operator decision, 2026-12-09: creatures are part of the MVP, so meat from friendly creatures is an MVP food.
- Operator brief, 2026-12-09.
- Operator decision, 2026-12-09: a furnace and more tree types are in the MVP.
- Operator decision, 2026-12-09 (later): no apples in the MVP.
- Operator answers, 2026-12-09 (open questions): no hunger in creative mode; on peaceful hunger does not fall; the furnace cooks food; wheat, potatoes and carrots are crops in the MVP; bread, baked from dough, is a food.
- Operator answers, 2026-12-09 (second round): healing uses up hunger; low hunger stops running; the foods are meat, potatoes, carrots and bread; raw meat fills far less than cooked meat, which comes from the furnace; new friendly creatures appear and are bred with wheat; one fish in the sea gives food.
- Operator answers, 2026-12-09 (third round): the MVP animals are cows, pigs, sheep and chickens; raw beef, raw pork and raw chicken are cooked in the furnace into cooked beef, cooked pork and cooked chicken (replacing raw meat and cooked meat); raw pork and raw chicken can poison the player, raw beef cannot; chickens lay eggs, which the furnace turns into an edible boiled egg; the fish gives no food for now.
- Operator answers, 2026-12-09 (fourth round): a killed sheep drops mutton, raw and cooked like the other meats; a caught fish gives the item fish, which can be eaten raw or cooked, and raw fish can poison like raw pork and raw chicken; poisoning damages the player and wears off after some time; a raw egg cannot be eaten, the boiled egg can.
- Operator answers, 2026-12-09 (fifth round): poisoning can kill the player if health is too low; raw mutton can poison; the fish creature drops the fish item; a raw egg in the furnace becomes a boiled egg.
- The former proposal `proposals/FOOD-AND-HUNGER.md` (removed; its goals are restated here).
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

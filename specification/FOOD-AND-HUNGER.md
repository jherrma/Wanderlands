# Food and hunger

This file states the player's hunger, the food of the MVP, how eating works, how saturation works, and how hunger and health depend on each other. It is part of the MVP (`SPECIFICATION.md`). Numbers, such as how fast hunger falls and how much a food fills, are data in `game-mechanics/FOOD.md`, which the operator writes.

## Hunger

- The player has hunger, shown as a hunger bar next to health (`PLAYER.md`). A full bar means the player is well fed; an empty bar means the player is starving.
- A new player in a new world starts with a full hunger bar. A player who returns after death starts with a full hunger bar, as with full health.
- Hunger is part of the player and is saved with the world (`WORLD.md`).
- Hunger applies in survival mode. In creative mode hunger does not fall and has no effect, and the hunger bar is shown as in survival (`GAME-MODES.md`).
- On peaceful, hunger does not fall: the hunger bar stays full (`DIFFICULTY.md`).

## Saturation

- Saturation is a store of food on top of the hunger bar. It is used up before the hunger bar falls: while saturation is left, the hunger bar stays where it is.
- Saturation is at most half the size of the hunger bar. Its size and the numbers below are data in `game-mechanics/FOOD.md`.
- Saturation empties twice as fast as hunger: work that would cost 1 hunger point costs 2 saturation points.
- Eating a food adds saturation equal to the food's hunger points, up to the most saturation can hold. Saturation is saved with the world, with the player.
- A new player in a new world starts with empty saturation. A player who returns after death starts with empty saturation.
- Saturation is shown on the hunger bar (`PLAYER.md`, Hunger).
- Saturation does not fall in creative mode or on peaceful, as hunger does not.

## How hunger falls

- Hunger falls slowly over time while game time passes, also while the player stands still. It does not fall while the game is paused.
- It falls faster while the player works hard: running, jumping, swimming, breaking blocks and hitting creatures (`TOOLS-AND-WEAPONS.md`). Standing still or walking costs the least.
- Time and work both add exhaustion. Exhaustion uses up saturation first, and the hunger bar only once saturation is empty (see Saturation above).
- Healing uses up food: each step of health regained adds exhaustion, which uses up saturation first and then the hunger bar (see Hunger and health below). How much is data in `game-mechanics/PLAYER.md`.
- Hunger never falls below empty.
- How fast hunger falls, and how much each activity adds, are data in `game-mechanics/FOOD.md` (Food: exhaustion and falling hunger). A harder difficulty never makes hunger fall more slowly than an easier one (`DIFFICULTY.md`).

## Food

- Food is an item the player can eat (`ITEMS.md`). Eating it fills the hunger bar.
- Each kind of food fills the bar by its own amount, and adds the same amount of saturation. The amounts are data in `game-mechanics/FOOD.md`.
- The foods of the MVP are raw and cooked beef, raw and cooked pork, raw and cooked chicken, raw and cooked mutton, fish and cooked fish, the boiled egg, potatoes, baked potatoes, carrots and bread.
- **Meat** comes from four animals, each as a raw and a cooked item.
  - **Raw beef, raw pork, raw chicken and raw mutton** are dropped by the cow, the pig, the chicken and the sheep when they die (`MOBS.md`); one that dies while burning drops its meat cooked instead (`FIRE.md`). Mutton is the sheep's meat. The player can eat them as they are, but each fills the hunger bar far less than its cooked form.
  - **Cooked beef, cooked pork, cooked chicken and cooked mutton** are the raw meats cooked in the furnace (`RECIPES.md`), or dropped by a creature that dies while burning (`FIRE.md`). Each fills the hunger bar far more than its raw form. Cooking food is in the MVP.
- **Fish.** The fish that the player catches with the fishing rod is a food (`ITEMS.md`). The player can eat it raw, or cook it in the furnace into cooked fish (`RECIPES.md`), which is also a food. The fish creature of the sea also drops the fish item when it dies (`MOBS.md`); a fish caught with the rod takes no creature out of the sea.
- **Poisoning.** Eating raw pork, raw chicken, raw mutton or raw fish has a chance to poison the player. Raw beef never poisons, and cooked food never poisons. The chance is data in `game-mechanics/FOOD.md`.
  - A poisoned player takes damage, by the damage rule (`TOOLS-AND-WEAPONS.md`), and the poisoning wears off after some time. How much damage it does and how long it lasts are data in `game-mechanics/FOOD.md`.
  - Difficulty does not change poisoning: the same chance, damage and duration on every difficulty.
  - Poisoning cannot kill the player. It stops hurting the player when health is down to the last point, and never lowers health below it (`game-mechanics/FOOD.md`, Poisoning).
  - For a short time after returning from death, the player cannot be poisoned (`PLAYER.md`, Death and return).
- **Boiled egg.** A chicken lays an egg now and then (`MOBS.md`). A raw egg cannot be eaten. A raw egg placed in the furnace becomes a boiled egg (`RECIPES.md`), which the player can eat.
- **Potatoes and carrots** are foods. They are harvested from their crops (`BLOCKS.md`), and the player can eat them as they are.
- **Baked potato.** A potato cooked in the furnace becomes a baked potato (`RECIPES.md`), which the player can eat.
- **Bread** is a food. Three wheat and a bucket of water make dough, and the furnace bakes dough into bread (`RECIPES.md`). Wheat is a crop (`BLOCKS.md`).
- How much each food fills the bar is data in `game-mechanics/FOOD.md`.
- There are no apples in the MVP.
- New friendly creatures appear in the world from time to time, and friendly creatures can be bred with wheat, so meat and eggs do not run out where the player hunts (`MOBS.md`).
- Food stacks in the inventory like other items, up to the limit for its kind (`ITEMS.md`).

## Eating

- The player eats by holding food in hand and using it with the right mouse button (`CONTROLS.md`). Pointing at a usable block, such as the workbench or the furnace, uses that block and eats nothing (`BLOCKS.md`).
- Eating takes a short moment, which the player can see and hear. The time is data in `game-mechanics/FOOD.md`. When it ends, one food item is used up and the hunger bar fills by that food's amount, and saturation grows by the same amount.
- While the player eats, the food being eaten is shown at the bottom of the view, moving up and down, with crumbs flying from it. A progress ring shows how far the eating has come.
- When one food item has been eaten and the player still holds the use action and the hunger bar is not full, eating starts again at once with the next item of the stack. It goes on until the player lets go of the use action, the hunger bar is full, or the stack runs out.
- A potato or a carrot in hand is planted, not eaten, when the player points at tilled dirt where it can be planted. This holds also when the hunger bar is not full. Pointing at anything else, it is food like any other and is used as this section says (`CONTROLS.md`, `BLOCKS.md`).
- The player can stop eating before it ends, by letting go of the use action or changing the item in hand. Nothing is used up and the bar does not change.
- A player whose hunger bar is full cannot start eating.
- Food that would fill the bar beyond full fills it to full; the rest of the hunger points is lost. Saturation grows by the food's full amount, up to the most it can hold.

## When hunger is low or empty

- When the hunger bar is low, the player's health stops coming back (see below).
- When the hunger bar is low, the player cannot run (`PLAYER.md`). This warns the player before starving. The level is data in `game-mechanics/FOOD.md`.
- When the hunger bar is empty, the player is starving and is hurt over time, as far as the difficulty allows (`DIFFICULTY.md`). Starving hurts by the damage rule in `TOOLS-AND-WEAPONS.md`:
  - on peaceful, hunger never hurts the player;
  - on easy, starving hurts the player but never kills them;
  - on medium and hard, starving can kill the player.
- Eating ends starving at once.

## Hunger and health

- The player's health comes back over time while the player is fed well enough: while the hunger bar is above a level stated in `game-mechanics/PLAYER.md`. When the hunger bar is full and saturation is left, it comes back faster.
- When the hunger bar falls below that level, health stops coming back. It starts again as soon as the player has eaten enough.
- While the player's air is empty and their eyes are under water, health does not come back on any difficulty, whatever the hunger bar (`FLUIDS.md`, Air under water).
- Health that comes back uses up hunger (see How hunger falls above), so healing costs food: it adds exhaustion for each step of health regained, which uses up saturation first.
- On peaceful, health comes back even when the player has not eaten (`DIFFICULTY.md`). Because hunger does not fall on peaceful, healing there leaves the hunger bar full.
- How fast health comes back, and how much hunger it uses, are data in `game-mechanics/PLAYER.md`. A harder difficulty never makes it faster than an easier one. Easy, medium and hard heal by the same rules.

## Not in the MVP

Station cooking, cooked dishes, crops beyond potatoes, carrots and wheat, food freshness and the other Meowlands-derived food are in `proposals/FOOD-AND-MEOWLANDS-FEATURES.md`. Food from creatures beyond the meat and eggs of the MVP, such as milk, is in the same proposal.

## Open questions

- Does the furnace cook any food besides the raw meats, the fish, the egg and the potato?
- Does poisoning do anything besides damage, such as making hunger fall faster?
- Does the MVP need any way to regain health other than time passing while fed?

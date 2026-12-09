# Food and hunger

Status: proposal, not in the MVP. Refine here before it moves into `specification/`; it moves only after the operator approves it.

Depends on (MVP feature): the player's health (PLAYER.md), items and the inventory (ITEMS.md), crops and creatures for food sources (FOOD-AND-MEOWLANDS-FEATURES.md, MOBS.md in this directory).

This text was moved out of `specification/PLAYER.md` and `specification/ITEMS.md`.

## Hunger

- The player has hunger, shown next to health.
- Hunger falls over time, and faster when the player works hard, such as running, jumping or fighting.
- Eating food fills hunger.
- When hunger is low, health stops coming back. When hunger is empty, the player is hurt over time, as far as the difficulty allows (DIFFICULTY.md in this directory).
- Health comes back over time while the player is fed well enough. On peaceful it comes back even without food.
- Hunger applies in survival mode.

## Food

- Eating food fills the player's hunger.
- Some food fills more hunger than other food. Cooked food is better than raw food of the same kind.
- Eating takes a short moment and can be stopped.
- A player whose hunger is full cannot eat ordinary food.
- Hunger values are numbers in `GAME-SPEC.md`.

## Open questions

- Does the MVP need any way to regain health other than time passing?

## Sources

- Operator brief, 2026-12-09.
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

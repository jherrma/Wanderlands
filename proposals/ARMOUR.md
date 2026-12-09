# Armour

Status: proposal, not in the MVP. Refine here before it moves into `specification/`; it moves only after the operator approves it.

Depends on (MVP feature): the damage rule, tools and weapons (`specification/TOOLS-AND-WEAPONS.md`), the creatures that hurt the player (`specification/MOBS.md`), and items and recipes (`specification/ITEMS.md`, `specification/RECIPES.md`).

`specification/ITEMS.md` listed armour with the former proposal on tool wear and weapons. Tools and weapons moved into the MVP on 2026-12-09; armour did not, because the operator's MVP list does not include it.

## Goals

- The player can wear armour, which lowers the damage the player takes from hits.
- Armour of a better material protects more.
- Worn armour is visible on the player.
- Armour fits into the damage rule of `specification/TOOLS-AND-WEAPONS.md`: it changes only how much damage reaches health, never the rest of the rule.

## Open questions

- Is armour wanted in the first release after the MVP?
- Which parts of the body does armour cover, and is it one item or several?
- Does armour lower damage from falls, from running out of air and from starving, or only from hits?
- Does armour wear out, as tools may (`specification/TOOLS-AND-WEAPONS.md`)?
- Can creatures wear armour?

## Sources

- Operator decision, 2026-12-09: tools and weapons are in the MVP; armour is not in the operator's MVP list.
- The former proposal `proposals/TOOLS-AND-WEAPONS.md` (removed), under which `specification/ITEMS.md` listed armour.
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

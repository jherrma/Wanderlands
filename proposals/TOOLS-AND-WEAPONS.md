# Tool wear, weapons and detailed inventory

Status: proposal, not in the MVP. Refine here before it moves into `specification/`; it moves only after the operator approves it.

Depends on (MVP feature): items, the inventory and the basic tools (ITEMS.md in `specification/`), and creatures (MOBS.md in this directory) for weapons.

This text was moved out of `specification/ITEMS.md`.

## Inventory detail

- Items that carry their own state, such as a worn tool, do not stack.
- A player can drop items, and anyone nearby can pick them up.
- When the inventory is full, a picked-up item stays where it is. No item is ever lost without the player seeing why.
- In creative mode the inventory is unlimited (CREATIVE-MODE.md in this directory).

## Tools and weapons

- Tools made of better materials work faster and last longer.
- Tools wear out with use and break when they are worn out.
- Weapons deal more damage to creatures than the hand or other items.

## Open questions

- Does the MVP need tools to wear out, or do tools last forever?

## Sources

- Operator brief, 2026-12-09.
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

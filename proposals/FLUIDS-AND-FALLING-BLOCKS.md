# Flowing fluids and falling blocks

Status: proposal, not in the MVP. Refine here before it moves into `specification/`; it moves only after the operator approves it.

Depends on (MVP feature): blocks (BLOCKS.md in `specification/`); in the MVP, water is a fixed body of water and sand and gravel stay in place.

This text was moved out of `specification/BLOCKS.md`.

## Fluids

- A fluid block flows and spreads, and players and creatures swim in it.

## Falling blocks

- A falling block falls when nothing holds it up from below, and lands on the next solid block.

## Rules

- A block that changes the blocks around it, by falling or flowing, does so the same way for every player.

## Open questions

- Which MVP blocks (water, sand, gravel) should turn into fluids or falling blocks first?

## Sources

- Operator brief, 2026-12-09.
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

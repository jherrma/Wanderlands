# Falling blocks

The fall speed of sand and gravel, and the damage a falling block does when it lands on the player. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Fall speed

- Gravity on a falling block: 0.04 blocks per tick squared. Status: reference [wiki: Falling Block, Entity].
- Vertical drag: 0.98 per tick. Status: reference [wiki: Entity].
- Terminal speed: 1.96 blocks per tick, which is 39.2 blocks per second. Status: reference [wiki: Entity].
- The tick is the game's tick, 0.05 seconds. Status: operator.

## Landing damage

- A falling block that lands on the player hurts the player, and keeps hurting while the player is inside it, until the player moves out. Status: operator (`specification/FALLING-BLOCKS.md`).
- The reference game deals no damage from sand or gravel: vanilla falling blocks default to 0 damage on landing. Status: reference [wiki: Falling Block].
- How much damage a landing block deals, and how often it hurts while the player stays inside. Status: open, operator decision.

## Open questions

- How much damage a landing sand or gravel block deals, and its repeat interval while the player stays inside it.

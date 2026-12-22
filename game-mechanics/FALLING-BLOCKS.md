# Falling blocks

The fall speed of sand and gravel, and the damage a falling block does when it lands on the player. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Fall speed

- Gravity on a falling block: 0.04 blocks per tick squared. Status: reference [wiki: Falling Block, Entity].
- Vertical drag: 0.98 per tick. Status: reference [wiki: Entity].
- Terminal speed: 1.96 blocks per tick, which is 39.2 blocks per second. Status: reference [wiki: Entity].
- The tick is the game's tick ([Breaking times](BREAKING-TIMES.md), Time). Status: operator.

## Landing damage

- A falling block that lands on the player hurts the player, and keeps hurting while the player is inside it, until the player moves out. Status: operator (`specification/FALLING-BLOCKS.md`).
- The reference game deals no damage from sand or gravel: vanilla falling blocks default to 0 damage on landing. Status: reference [wiki: Falling Block]. The operator's rule above replaces that default.
- The landing hit: 1 segment of the health bar (2 HP) for each block fallen. Status: operator.
- The landing hit is at most 20 segments of the health bar (40 HP). Status: operator.
- While the player stays inside the block: 1 HP every 10 ticks (half a second), the reference game's suffocation rate. Status: operator, value borrowed from reference [wiki: Damage, suffocation]. Armor does not reduce it; Protection and Resistance do.
- The reference game counts suffocation from the eye level only. This game's rule is the operator's: the whole body inside the block counts.

## Open questions

- None.

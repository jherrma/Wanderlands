# World statistics

Status: proposal, not in the MVP. Refine here before it moves into `specification/`; it moves only after the operator approves it.

Depends on (MVP feature): the world scale (WORLD.md) and the player (PLAYER.md).

This file states which statistics a world keeps about what has happened in it, and what the player can see.

## What is counted

- **Distance travelled.** The total distance the player has moved, in kilometres, measured on the scale in `WORLD.md`. Walking, running, climbing, swimming, gliding and flying all count.
- **Blocks mined.** The number of blocks the player has broken, in total and for each kind of block.
- **Creatures killed.** The number of creatures the player has killed, in total and for each kind of creature (`specification/MOBS.md`). Every kind of creature has its own count.
- **Hours played.** The time the player has spent in the world, in hours, counted while the world is running for that player.
- **Area generated.** The area of the world that has been generated so far, in square kilometres. It grows as the player explores.

## What the player sees

- The player can see every statistic above in one place, and can see the count for each kind of block and each kind of creature.
- The player sees the statistics of the world they are in. Each player in a multiplayer world sees their own statistics.
- Statistics update while the player plays. They do not need a save or a restart to be shown.

## Where the statistics are kept

- A single-player world keeps its statistics with the world, so they load back as the world was saved (`WORLD.md`).
- In a multiplayer world the server keeps each player's statistics and decides their values (`MULTIPLAYER.md`). A client cannot change its own statistics.
- A statistic is never reduced by the game, except when the player or server resets it on purpose.

## Design choices (not yet confirmed by the operator)

- Changes made by admin commands (`ADMIN-COMMANDS.md`), such as giving items or changing the time, are not counted as blocks mined or creatures killed.
- Area generated counts each part of the world once, however many times the player passes it.

## Open questions

- Does travel by a vehicle or a mount count as distance travelled, and at what speed does it count?
- Can a player reset their statistics, and is the reset per world or per player?
- Are statistics shown to other players, or only to the player they belong to?
- Does hours played pause while the game is paused or the window is in the background?
- Are the design choices above correct?

## Sources

- Operator brief, 2026-12-09: the list of statistics (kilometres travelled, blocks mined, creatures killed with a count for each kind, hours played, square kilometres generated).
- Scale and units: `WORLD.md`, Scale section (operator brief, 2026-12-09).
- The design choices in this file are the spec writer's own, marked above for the operator to confirm. No reference-game material was used.

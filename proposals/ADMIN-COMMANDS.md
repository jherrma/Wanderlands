# Admin commands

Status: proposal, not in the MVP. Refine here before it moves into `specification/`; it moves only after the operator approves it.

Depends on (MVP feature): the player (PLAYER.md); meaningful with MULTIPLAYER.md in this directory.

This file states which commands count as admin commands and who may use them.

## Goals

- Each world has a game rule that allows or forbids admin commands.
- Admin commands change gameplay for others, for example giving items, moving players, changing the time, changing the game mode, changing the difficulty or spawning creatures.
- When the rule forbids admin commands, nobody can use them in that world.
- The server decides who may use admin commands. A client cannot grant itself that permission.
- In a world opened to the local network, the host's game is the server and makes this decision.
- The game rule and its default are data in `game-mechanics/README.md`.

## Sources

- The former root specification file, agreed by the operator on 2026-12-09 (section Admin commands).
- Operator brief, 2026-12-09 (difficulty as a world setting that can change).

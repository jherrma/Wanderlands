# Single-player and multiplayer

Status: proposal, not in the MVP. Refine here before it moves into `specification/`; it moves only after the operator approves it.

Depends on (MVP feature): the world, blocks and the player (WORLD.md, BLOCKS.md, PLAYER.md in `specification/`). The MVP is single-player only.

This file states how players play alone and together, and who decides what happens. The local network option is in LAN.md and the dedicated server is in SERVER.md.

## Playing alone

- Players can play alone in a world on their own machine.

## Joining a server

- Players can join a world hosted on a server and play together.
- Every platform, the web included, can join servers.

## Server authority

- In multiplayer the server is the authority on world state, inventories, game modes, difficulty and game rules.
- Clients ask for actions. The server checks each request and decides the result.

## Untrusted input

- The game never trusts a message from another player, an asset pack, a feature pack, a mod or a file.
- Bad input is rejected without crashing the game or damaging a save.

## Open questions

- None open in this section.

## Sources

- The former root specification file, agreed by the operator on 2026-12-09 (section Single-player and multiplayer).
- Operator brief, 2026-12-09.

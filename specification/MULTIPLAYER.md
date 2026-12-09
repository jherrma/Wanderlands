# Single-player and multiplayer

This file states how players play alone and together, and who decides what happens.

## Playing alone

- Players can play alone in a world on their own machine.

## Joining a server

- Players can join a world hosted on a server and play together.
- Every platform, the web included, can join servers.

## Open to the local network

- A player can open a single-player world to the local network, so other players on that network can join it.
- A world opened to the local network is played as a multiplayer world, with the host's game as the server.
- The web build does not offer the option to open a world to the local network. A player in the web build can join servers but cannot host a local network session.

## Server authority

- In multiplayer the server is the authority on world state, inventories, game modes, difficulty and game rules.
- Clients ask for actions. The server checks each request and decides the result.

## Untrusted input

- The game never trusts a message from another player, a pack, a mod or a file.
- Bad input is rejected without crashing the game or damaging a save.

## Sources

- The former root specification file, agreed by the operator on 2026-12-09 (section Single-player and multiplayer).
- Operator brief, 2026-12-09 (open to the local network; not in the web build).

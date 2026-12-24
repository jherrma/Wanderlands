# Single-player and multiplayer

This file states how players play alone and together, and who decides what happens.

## Playing alone

- Players can play alone in a world on their own machine.

## Joining a server

- Players can join a world hosted on a server and play together.
- Every platform can join servers.

## Open to the local network

- A player can open a single-player world to the local network, so other players on that network can join it.
- A world opened to the local network is played as a multiplayer world, with the host's game as the server.

## Server authority

- In multiplayer the server is the authority on world state, inventories, game modes, difficulty and game rules.
- Commands that change the game for others, such as giving items, moving players, changing the time or the game mode, and spawning creatures, are allowed per world by a game rule. The server checks the permission; a player cannot grant it to themselves.
- Clients ask for actions. The server checks each request and decides the result.

## Untrusted input

- The game never trusts a message from another player, an asset pack, a feature pack, a mod or a file.
- Bad input is rejected without crashing the game or damaging a save.
- A failing or malicious mod never crashes the game or damages a save, and its error names the mod.

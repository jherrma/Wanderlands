# The dedicated server

This file states what the dedicated server must be. It is part of the MVP (`SPECIFICATION.md`). Who players are and how they join is in `MULTIPLAYER.md`.

## The server

- Anyone can run a server on their own machine, on every platform the game supports, without a screen, a graphics chip or sound. No official server is needed.
- Every release includes the server.
- The server reads its settings from a settings file when it starts. A first start without one writes it, with every setting and its starting value, so that the owner can change it. A change takes effect at the next start.
- The person who runs it sets there: the server's name, the world's name, seed, game mode and difficulty, the player limit, the largest view distance, the simulation distance, the port, the packs, who may join, how often the world saves on its own, the world's game rules, and whether the server is shown on the local network. Starting values are in `game-mechanics/MULTIPLAYER.md`.
- Seed and game mode are used only when the server makes a new world. A difficulty in the file holds for the world; without one, the world keeps its own.
- They choose between plain usernames and sign-in. With either, they can also require a password or let in only players on a list.
- They can see who is there, send a message, remove a player, ban and unban one, save and stop.
- A new server without sign-in starts only with a password, a list of players or an explicit setting that it is open to everyone.
- The world stands still while nobody is on the server.
- A wrong setting is reported by name, and the server does not start with it.
- Stopping the server saves the world and tells the players.
- The server saves on its own at an interval. A crash loses at most what happened since the last save.
- A world from single player can be used on a server, and the other way round.
- The server's rules for joining and talking to it are written down and versioned, so that others can build tools for it.
- Setup instructions cover configuration, data location, ports, sign-in, packs, updating and backup.

## Open questions

- None open.

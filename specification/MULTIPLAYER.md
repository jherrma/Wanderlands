# Single-player and multiplayer

This file states how players play alone and together, and who decides what happens. It is part of the MVP (`SPECIFICATION.md`). The dedicated server is in `SERVER.md`; numbers are in `game-mechanics/MULTIPLAYER.md`.

## Ways to play

origin: reference (playing alone, opening a world, servers); original (sign-in per server).

- A player can play alone in a world on their own machine. This needs no network, no username and no sign-in, and nobody else can join or see the world.
- A player can open the world they are playing to the local network. Others on that network can then join it.
- A player can join a world on a dedicated server.
- The same world plays by the same rules in all three. Only the points in this file differ.
- Every platform can host and join, and players on different platforms play together.

## Who a player is

### Username

- The player sets a username in the settings. A new player has none.
- A username is asked for only when it is needed: when the player first joins a multiplayer world, or first opens a world to the network. The player can cancel, and then nothing is joined or opened.
- Other players see the username above the player's figure, in the player list and in chat.
- Two players in one world never have the same username at the same time. Names that differ only in upper and lower case count as the same.
- A username is saved and shown as the player typed it, upper and lower case included.
- The form of a username is data in `game-mechanics/`.

### Without sign-in

- In a world without sign-in, the username is how a player is recognised. A player who comes back under the same username gets their place, inventory and everything else of theirs back.
- So anyone who uses another player's username there is taken for that player. This is a known limitation. The game says so where a player opens a world, and so do the server's instructions.
- Nobody can join under the username of the world's host.
- A player who changes their username is a new player in worlds without sign-in. The host keeps their own character in their own world, whatever their username.

### With sign-in

- The person who runs a server chooses whether it accepts plain usernames or requires sign-in, and which sign-in services it accepts.
- When a player joins a server that requires sign-in, their browser opens on the service's page. The game shows that it is waiting, and the player can cancel. After signing in, the player is taken into the world without typing anything into the game.
- The game never asks for or sees the password of a sign-in service.
- The account is the player's identity on that server. Changing the username there keeps the character. A username belongs to the account that first used it on that server.
- An identity on one server says nothing about the player on another.
- A player who signed in stays signed in on that server for a time, and can sign out of it in the game.
- A server learns no more from the sign-in service than it needs to recognise the player.

## Opening a world to the local network

- The in-game menu of a single-player world offers **Open to network**. The world keeps running, without a reload.
- Anyone on the local network can join. The host can set a password when opening the world; then only those who enter it can join.
- From then on it is a multiplayer world: the host's game is the server and decides.
- The host's settings are the server's: the host's view distance is the largest view distance a guest gets, the simulation distance follows it for everyone, and the world saves as the host's game saves. A change by the host takes effect for everyone at once. The same holds when playing alone.
- The world then no longer stops while the host has the in-game menu open.
- The host sees that the world is open and who is in it, and can remove a player or close the world to the network again. Closing it sends the guests away with a message and leaves the host playing.
- When the host leaves, the world is saved and closes for everyone. When a visit ends, the guest sees the Multiplayer screen, which says why it ended.
- What guests did is saved with the world. A guest who returns to it finds their character as they left it.
- A world is never open to the network unless the host chose it in that session.

## Joining

- A player can choose a world found on the local network, or enter a server's address.
- Before joining, the player sees the world's name, how many players are in it, whether it needs a password or sign-in, and whether their game can join it.
- A game that cannot join says why in plain words: another game version, full, wrong password, not allowed, name in use, or not reachable.
- While joining, the player sees what the game is doing and can cancel. The player enters the world once the land around them is there.
- When a server cannot prove it is the one the player used before, the game warns the player and does not connect unless the player agrees.
- When the connection breaks, the player returns to the menu with a message and can join again. Nothing they had in the world is lost.

### Packs of the server

- A server, dedicated or hosted, says which feature packs its world uses. The game never downloads a pack; the player installs packs themselves (`PACKS.md`).
- A player who has every one of them, in the same version and with the same content, joins without being asked anything.
- Otherwise the game shows the list of the server's packs with name, version, author and licence, marks which are missing or differ, says which hold scripts, and does not join.
- On a server the server's feature packs are used and no other feature packs of the player.
- A pack whose scripts fail or run too long never crashes the game. The player is told which pack it was.
- The player's own asset packs keep working on a server. They cannot change the rules there.

## Playing together

- The server decides the state of the world, inventories, game modes, difficulty and rules. A player's game asks; the server checks and answers.
- A player's own movement feels as direct as in single player. When the server disagrees with it, the player is put right smoothly where possible.
- When the server refuses an action, the world and the inventory show the server's state again. Items are never doubled or lost by it.
- When two players want the same item or place, one gets it, and both see the same result.
- Players see each other's figure, movement, held item, and signs of being hurt and dying.
- A player's username stands above their figure and shows through blocks. It is hidden while that player ducks or holds the key that keeps them from walking off an edge (`CONTROLS.md`).
- Players pass through each other.
- Several players can use one chest or furnace at once, and each sees the others' changes.
- The world works around every player as it does around one: land is made, creatures appear and furnaces burn within the simulation distance of each.
- The view distance a player gets is the smaller of their own setting and the server's limit.
- Players in survival mode can hurt each other. A player in creative mode can neither hurt another player nor be hurt by one (`TOOLS-AND-WEAPONS.md`, Fighting).
- In a world with several players, the night passes when all living players sleep.
- Commands that change the game for others, such as giving items, moving players, changing the time or the game mode, and spawning creatures, are allowed per world by a game rule. The server checks the permission; a player cannot grant it to themselves.
- On a server without sign-in, only the server's console or the host has admin rights.
- One difficulty holds for the whole world, and only the host or an admin can change it.
- Each player has their own health, hunger, inventory, spawn point and waypoints. Death affects only the player who died, apart from the hostile creatures that vanish when that player returns (`MOBS.md`, Where creatures vanish).
- One player's menu, inventory or death screen never stops the world for others.
- Players can write to each other in the message area. Messages from players look different from messages of the game.

## Untrusted input and personal data

- The game never trusts a message from another player or a server, a pack, a script or a file. Bad input is refused without crashing the game or damaging a save.
- A game that sends too much is slowed or disconnected; other players do not notice.
- A pack's script on a player's computer may define content and show an expected result early; the server's result always counts.
- A failing or malicious mod never crashes the game or damages a save, and its error names the mod.
- A player's network address and account are shown to nobody but the person who runs the server.

## Later: appearance

Not part of the MVP.

- The player can change how their figure looks in the settings, with or without a server.
- In multiplayer, the others see it. A change shows to them without rejoining.
- A server can refuse an appearance; the player then has the standard one there, and is told.
- Appearance changes only looks: never the figure's size or reach, or whether creatures notice it.
- The player chooses from fixed parts and colours; no pictures are uploaded.
- What can be changed is a spec of its own.

## Open questions

- None open.

# Running a Wanderlands server

A server holds a world that others join, also while nobody plays at its computer. It needs no screen, graphics chip or sound. `wanderlands-server` (on Windows `wanderlands-server.exe`) is beside the game; README.md, Building, says how to build both.

## First start

1. Start `wanderlands-server` in a terminal. It writes its settings file, says where that is, and stops, as nobody has said yet who may join.
2. Open the file `server.toml` and set a `password`, list the `players`, or set `open_to_everyone = true`.
3. Start it again. It makes a world and says at which port players can join.

Players choose **Multiplayer** in the main menu and enter the address of your computer. Their game must have the same version as the server.

## Settings

`server.toml` holds every setting with an explanation. A change takes effect at the next start. If a setting is wrong, the server names it and does not start.

- The server replaces a password in the file by a hash, from which nobody can read it. To change it, write a new one in its place.
- **There is no sign-in yet.** Whoever enters another player's username is taken for that player and gets everything they carry. With a password, only people you gave it to can do so. Tell players not to use a password they use elsewhere.
- `world` names a saved world of the data folder, or a new one. A world you played alone works: your own character stays in the save and is there again when you open the world in the game. On the server you begin as a new player.

## Data

Everything is in the data folder, the same as the game's:

| System | Folder |
|---|---|
| Linux | `~/.local/share/wanderlands` (or `wanderlands` in `$XDG_DATA_HOME`) |
| Windows | `%LOCALAPPDATA%\Wanderlands` |
| macOS | `~/Library/Application Support/Wanderlands` |

To use another one, start the server with `--data-dir FOLDER` or set `WANDERLANDS_DATA_DIR` to an absolute path. Give each server a folder of its own if you run several, or play on the same computer. Never open a world in the game while a server has it open: the last one to save wins.

| File | Holds |
|---|---|
| `server.toml` | the settings |
| `worlds/` | the worlds, one file each |
| `mods/` | the mods |
| `banned_players.json` | the banned usernames |
| `server_certificate.json` | what players' games know the server by; keep it secret |

## Port

Players reach the server at UDP port 28473, or the `port` you set, over IPv4. Allow it in the firewall of the computer. For players outside your network, forward it in your router to this computer.

## Orders

Type an order and press Enter:

| Order | What it does |
|---|---|
| `players` | shows who is there |
| `say TEXT` | sends everybody a message |
| `remove NAME` | sends a player away, who can join again |
| `ban NAME`, `unban NAME` | keeps a username out, or lets it in again |
| `bans` | shows the banned usernames |
| `save` | saves the world |
| `stop` | saves the world and stops the server |

Without sign-in, a banned player can come back under another username. To keep somebody out, use the list of `players` or a new password.

Ctrl+C, closing the terminal and the stop signal of the system do the same as `stop`. The server also saves by itself every `save_interval` minutes. The world stands still while nobody is there.

As a service, for example with systemd, set `ExecStart` to the program and `WANDERLANDS_DATA_DIR` in `Environment`. It then takes no orders; it still saves by itself and when it is stopped.

## Mods

Put the mod's `.lua` file into `mods/` and its name without `.lua` into `packs`. Every player needs the same file in the `mods` folder of their own data folder; their game says which are missing and never downloads one. If you take a mod out, what it added stays as placeholders until it is back.

## Updating

1. Stop the server and make a backup.
2. Replace the program and start it. Your settings stay; a new setting has its starting value until you add it to the file.

Players need the new version at the same time.

## Backup

Stop the server and copy the whole data folder. While it runs, you can also copy a world's file: a save replaces the file at once, so a copy is never half of one. To go back, stop the server and put the copy in place.

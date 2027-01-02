# Running a Wanderlands server

A server holds a world that others join, also while nobody plays at its computer. It needs no screen, graphics chip or sound. `wanderlands-server` (on Windows `wanderlands-server.exe`) is beside the game; README.md, Building, says how to build both.

## First start

1. Start `wanderlands-server` in a terminal. It writes its settings file, says where that is, and stops, as nobody has said yet who may join.
2. Open the file `server.toml` and set a `password`, list the `players`, set `open_to_everyone = true`, or let players sign in (Sign-in, below).
3. Start it again. It makes a world and says at which port players can join.

Players choose **Multiplayer** in the main menu and enter the address of your computer. Their game must have the same version as the server.

## Settings

`server.toml` holds every setting with an explanation. A change takes effect at the next start. If a setting is wrong, the server names it and does not start.

- The server replaces a password in the file by a hash, from which nobody can read it. To change it, write a new one in its place.
- **Without sign-in,** whoever enters another player's username is taken for that player and gets everything they carry. With a password, only people you gave it to can do so. Tell players not to use a password they use elsewhere.
- `world` names a saved world of the data folder, or a new one. A world you played alone works: your own character stays in the save and is there again when you open the world in the game. On the server you begin as a new player.

## Sign-in

With sign-in, players prove who they are at a service you choose, in their browser. The server and the game never see their password there. It works with every service that speaks OpenID Connect, such as Google, or Keycloak or Authentik on a server of your own. You register your server there yourself; nobody else is involved.

1. Add the service to `sign_in` in `server.toml`. Write any text as the `client_id` for now:

   ```toml
   sign_in = [
     { name = "Google", issuer = "https://accounts.google.com", client_id = "later", secret_file = "sign_in_secret.txt" },
   ]
   ```

   Put any text into the file `sign_in_secret.txt` in the data folder.
2. Start the server. It says its redirect address, such as `http://127.0.0.1:28473/` and 32 digits. The browser of a player comes back there, to the game on their own computer.
3. Register the server at the service and stop the server.
4. Write the client id into `server.toml` and the secret into `sign_in_secret.txt`, which only you should be able to read. A service that gives no secret needs no `secret_file`. Instead of a file you can name an environment variable with `secret_variable`. Start the server again.

What to register:

| Service | How |
|---|---|
| Google | In the Google Cloud console, an OAuth client of the type "Desktop app". It asks for no redirect address. The issuer is `https://accounts.google.com`. |
| Keycloak | An OpenID Connect client with the standard flow. Valid redirect URI: the redirect address without `:28473`, as Keycloak takes every port of `127.0.0.1` then. The issuer is `https://your.server/realms/your-realm`. |
| Authentik | An OAuth2/OpenID provider with a signing key. Redirect URI, as a regular expression: the redirect address with `\.` for each `.` and `\d+` for `28473`. The issuer is `https://your.server/application/o/your-application/`. |
| Others | A client for the authorization code flow with PKCE, and the redirect address. If the service takes only one port, 28473 works unless another program of the player uses it. |

- A service has to be reached over `https`. Only one on the computer of the server itself can do with `http`.
- The account is the player. They keep their character when they change their username, and a username belongs to the account that used it first. One account can use 8 usernames.
- If players were on the server before you asked for sign-in, the first account that uses a username gets the character of that name. Let your players sign in before others can, for example with a password.
- A password and the list of `players` count besides the sign-in.
- A player stays signed in for 32 days after they were last there, on at most 8 computers.
- The server asks the service only who the account is, not for a name or an e-mail address, and keeps a number worked out from it.
- If you delete `server_certificate.json`, the redirect address changes and has to be registered again.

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
| `accounts.json` | with sign-in, which usernames belong to which account; without it, anybody can take them |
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

With sign-in, a ban counts for the account with all its usernames. Without it, a banned player can come back under another one. To keep somebody out, use the list of `players` or a new password.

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

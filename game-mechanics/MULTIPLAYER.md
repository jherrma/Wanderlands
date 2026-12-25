# Multiplayer

Numbers for `specification/MULTIPLAYER.md` and `specification/SERVER.md`. Status of every line: original.

| What | Value |
|---|---|
| Username length | 2 to 64 characters |
| Username characters | `A-Z`, `a-z`, `0-9`, `_`, `-` |
| Players in a world opened to the local network | 8 |
| Players on a server, at most | 16 |
| How long a player stays signed in | 32 days |
| Fetched packs of one server, at most | 256 MiB |
| Largest view distance on a server, starting value | 169 chunks |
| Simulation distance on a server, starting value | 25 chunks |
| Simulation distance on a server | one of the view distances of [WORLD.md](WORLD.md), not above the largest view distance |
| Server shown on the local network, starting value | no |

# Wanderlands

Wanderlands is a voxel sandbox game. Explore, gather, build and craft in a world made of blocks, alone or with others. It rebuilds the core mechanics of a well-known block game from scratch and adds original features, with ideas from the author's earlier game, Meowlands.

The game is built with Bevy (Rust) and targets Windows, macOS, Linux and the web. Every release includes a client and a server that anyone can self-host.

## Status

The project is in the specification and setup phase. The game spec is still being written, and there is no playable build yet.

## Where to read

- [`specification/SPECIFICATION.md`](specification/SPECIFICATION.md): what the game and its releases must be, as goal states. Start here.
- [`AGENTS.md`](AGENTS.md): the rules for everyone who works on the project, human or AI agent.
- [`WORK.md`](WORK.md): the ranked work list, grouped into lanes that can run in parallel.
- [`CLAIMS.md`](CLAIMS.md): who is working on which item. Claim an item before you start it.
- [`TOOLS.md`](TOOLS.md): which tool makes which kind of asset.

## Contributing

1. Read `AGENTS.md`, especially the clean-room rules. Work is split into spec writers and implementers, and one session takes one role per feature.
2. Pick an open item in `WORK.md` whose dependencies are done, and claim it in `CLAIMS.md`.
3. Keep each change small, and add a dev log fragment under `log/fragments/`.

## Licence

Wanderlands is free software, licensed under the GNU General Public License v3.0 (see [`LICENSE`](LICENSE)). Dependencies and assets must use licences compatible with it, as set out in `AGENTS.md`.

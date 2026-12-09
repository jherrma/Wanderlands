# Wanderlands

Wanderlands is a voxel sandbox game. Explore, gather, build and craft in a world made of blocks, alone. It rebuilds the core mechanics of a well-known block game from scratch and adds original features, with ideas from the author's earlier game, Meowlands.

The game is built with Bevy (Rust) and targets Windows, macOS, Linux and the web. The first goal is a Minecraft-like MVP: world generation, biomes, the player, simple recipes and the workbench, and basic resources. Every other feature is a proposal in `proposals/` until the operator approves it.

## Where to read

- [`specification/SPECIFICATION.md`](specification/SPECIFICATION.md): what the game and its releases must be, as goal states. Start here.
- [`proposals/README.md`](proposals/README.md): features outside the MVP, refined before they move into the specification.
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

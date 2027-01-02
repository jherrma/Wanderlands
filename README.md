# Wanderlands

Wanderlands is a voxel sandbox game. Explore, gather, build and craft in a world made of blocks, alone. It rebuilds the core mechanics of a well-known block game from scratch and adds original features, with ideas from the author's earlier game, Meowlands.

The game is built with Bevy (Rust) and targets Windows, macOS and Linux. The first goal is a Minecraft-like MVP: world generation, biomes, the player, simple recipes and the workbench, and basic resources. Every other feature is a proposal in `proposals/` until the operator approves it.

## Where to read

- [`specification/SPECIFICATION.md`](specification/SPECIFICATION.md): what the game and its releases must be, as goal states. Start here.
- [`proposals/README.md`](proposals/README.md): features outside the MVP, refined before they move into the specification.
- [`AGENTS.md`](AGENTS.md): the rules for everyone who works on the project, human or AI agent.
- [`WORK.md`](WORK.md): the ranked work list, grouped into lanes that can run in parallel.
- [`TESTING.md`](TESTING.md): how to mitigate slow builds and tests, and which tests are wanted.
- [`TOOLS.md`](TOOLS.md): which tool makes which kind of asset.

## Building

Each platform is built on that platform, from the repository root. The Rust toolchain is installed by `rustup` from `rust-toolchain.toml`.

- Linux: `cargo build --release`. Output: `target/release/wanderlands`. Needs the usual Bevy system libraries (ALSA, udev, and X11 or Wayland development packages).
- Windows: `cargo build --release`. Output: `target\release\wanderlands.exe`.
- macOS: `cargo build --release`. Output: `target/release/wanderlands`.

The same command builds the dedicated server, `wanderlands-server`, beside the game. [`SERVER-SETUP.md`](SERVER-SETUP.md) says how to run it.

## Contributing

[`CONTRIBUTING.md`](CONTRIBUTING.md) walks through it: picking and claiming an issue, recording the work on it, writing an issue, pull requests and reviews. In short:

1. Read `AGENTS.md`, especially the clean-room rules (rules 5 to 22).
2. Pick and claim an item as `CONTRIBUTING.md` says.
3. Open a pull request as `CONTRIBUTING.md` says.

## Licence

Wanderlands is free software, licensed under the GNU General Public License v3.0 (see [`LICENSE`](LICENSE)). Dependencies and assets must use licences compatible with it, as set out in `AGENTS.md`.

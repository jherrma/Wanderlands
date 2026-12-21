# Wanderlands

Wanderlands is a voxel sandbox game. Explore, gather, build and craft in a world made of blocks, alone. It rebuilds the core mechanics of a well-known block game from scratch and adds original features, with ideas from the author's earlier game, Meowlands.

The game is built with Bevy (Rust) and targets Windows, macOS, Linux and the web. The first goal is a Minecraft-like MVP: world generation, biomes, the player, simple recipes and the workbench, and basic resources. Every other feature is a proposal in `proposals/` until the operator approves it.

## Where to read

- [`specification/SPECIFICATION.md`](specification/SPECIFICATION.md): what the game and its releases must be, as goal states. Start here.
- [`proposals/README.md`](proposals/README.md): features outside the MVP, refined before they move into the specification.
- [`AGENTS.md`](AGENTS.md): the rules for everyone who works on the project, human or AI agent.
- [`WORK.md`](WORK.md): the ranked work list, grouped into lanes that can run in parallel.
- [`TESTING.md`](TESTING.md): how to build and test on a small machine, and which tests are wanted.
- [`TOOLS.md`](TOOLS.md): which tool makes which kind of asset.

## Building

Each platform is built on that platform, from the repository root. The Rust toolchain is installed by `rustup` from `rust-toolchain.toml`.

- Linux: `cargo build --release`. Output: `target/release/wanderlands`. Needs the usual Bevy system libraries (ALSA, udev, and X11 or Wayland development packages).
- Windows: `cargo build --release`. Output: `target\release\wanderlands.exe`.
- macOS: `cargo build --release`. Output: `target/release/wanderlands`.
- Web (on any of the three): `scripts/build/web.sh`. Once per machine it needs `rustup target add wasm32-unknown-unknown` and `cargo install wasm-bindgen-cli --version 0.2.130 --locked` (the version must equal the `wasm-bindgen` version in `Cargo.lock`). Without a Bash shell, run its two steps directly: `cargo build --profile wasm-release --target wasm32-unknown-unknown`, then `wasm-bindgen --target web --no-typescript --out-dir web/pkg target/wasm32-unknown-unknown/wasm-release/wanderlands.wasm`. Serve `web/` with a static file server, for example `python3 -m http.server --directory web 8080`, and open `http://localhost:8080/` in a browser with WebGL2.
- Web tests: `scripts/test-web.sh` runs the tests from `src/` in the web version (in a headless browser when `geckodriver` or `chromedriver` is found, otherwise in Node.js) and lists each test that does not run there, with its reason. It needs the same web target and wasm-bindgen CLI as the web build, and no network. `scripts/check` runs it after `cargo test`.

## Contributing

[`CONTRIBUTING.md`](CONTRIBUTING.md) walks through it: picking and claiming an issue, recording the work on it, writing an issue, pull requests and reviews. In short:

1. Read `AGENTS.md`, especially the clean-room rules. Work is split into spec writers and implementers, and one session takes one role per feature.
2. Pick an open item in `WORK.md` whose dependencies are done, and assign yourself to its GitHub issue.
3. Keep each change small, and describe it in the pull request.
4. Every pull request is approved by someone other than its author before it merges.

## Licence

Wanderlands is free software, licensed under the GNU General Public License v3.0 (see [`LICENSE`](LICENSE)). Dependencies and assets must use licences compatible with it, as set out in `AGENTS.md`.

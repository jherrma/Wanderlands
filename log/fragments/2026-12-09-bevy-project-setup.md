# Bevy project setup (ENG-01)

- Added the Cargo project at the repository root with the client in `src/main.rs`. It opens a window titled "Wanderlands" and has the app states `MainMenu` and `InGame`, starting on `MainMenu`.
- Pinned Rust 1.100.1 (`rust-toolchain.toml`) and Bevy 0.20.1 (`Cargo.toml`, exact pin).
- Lints: `unsafe_code` forbidden; `unwrap`, `expect` and `panic` denied in clippy (rule 28).
- Licence check with cargo-deny 0.22.3 (`deny.toml`). Allowed MIT-0 because Bevy's dependency tree uses it (`encase`); permissive, GPL-3.0 compatible; added to rule 22's examples.
- Verified: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (one test: the game starts on the main menu), `cargo deny check licenses`.
- Not yet done: web and macOS builds (ENG-02), and the continuous integration check (ENG-06).

# Platform builds (ENG-02, issue #7)

- The client is a hello-world: a window titled "Wanderlands" that shows "Hello, Wanderlands!" on the main menu. On the web it draws into the `#wanderlands` canvas of `web/index.html`.
- Each platform is built on that platform; no cross-compiling. Linux, Windows and macOS: `cargo build --release`. Web: `scripts/build/web.sh` (wasm32-unknown-unknown and the wasm-bindgen CLI 0.2.130, matching `Cargo.lock`). Commands are in `README.md`, Building.
- No Bevy feature changes were needed for the web: Bevy 0.20.1's default features include WebGL2.
- Verified on Linux: the Linux release build and the web build. The Windows and macOS builds were not run.

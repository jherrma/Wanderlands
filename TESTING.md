# Building and testing Wanderlands

Slow builds and slow tests have been observed on development machines with limited memory. This file gives instructions to mitigate that, and says which tests the project wants in its early stage. `AGENTS.md` (rules 39 to 41 and 50 to 57) still applies; the early-stage policy below is the one this file adds.

## Building and testing quickly

A test build links the whole engine into every test program. The dev and test profiles carry no debug information (`Cargo.toml`), which keeps one program near 0.2 GB instead of 2 GB and the build near 6 GB of memory instead of 17 GB.

The two profiles differ in how the game's own code is compiled; the dependencies are lightly optimised in both:
- **dev** (`cargo build`, `cargo run`): lightly optimised (`opt-level = 1`), so the game ticks, opens and saves worlds fast. A rebuild after a one-line change takes about 15 seconds instead of 7.
- **test** (`cargo test`): not optimised, because the tests are built far more often than they need to run fast. With `opt-level = 1` the full suite ran in 8 seconds instead of 24, but building it took 29 seconds instead of 13 after a one-line change, and about 2 minutes instead of 50 seconds after the whole crate changed. To run the tests on optimised code, for example for a slow test you repeat often, set `CARGO_PROFILE_TEST_OPT_LEVEL=1` for that command.

Instructions:

1. **One building agent or person at a time.** Two builds at once exhaust the memory, and the lock file only orders them. Others may read, write code and run `cargo check`.
2. **One shared target folder on disk**, for example `export CARGO_TARGET_DIR=$HOME/.cache/wanderlands-target`, used by every worktree. A fresh target folder costs about 6 minutes to compile the dependencies. Do not put a target folder in `/tmp`: it is often memory-backed.
3. **Worktrees may live in `/tmp`** (sources are small), without their own target folder.
4. **Use the smallest check while working:**
   - `cargo check` for "does it compile".
   - `cargo test --lib <filter>` for the tests of the area you changed.
   - `cargo clippy --all-targets -- -D warnings` once before the pull request.
   - `scripts/check` once before the pull request; it builds the engine several times (clippy, test, release). The automatic check on the pull request runs it on every platform, so a pull request may leave the release build to that run and say so (rule 42).
5. **Keep jobs low:** `[build] jobs = 4` in `~/.cargo/config.toml` is enough. Do not add more parallel links.
6. **New integration tests join `tests/specs/`** (one program) unless they must not link the engine. Do not add a new file at the top of `tests/` that uses the `wanderlands` crate: each such file is another link of the whole engine.
7. To use a debugger, turn debug information on in an uncommitted `.cargo/config.toml` (`[profile.dev] debug = true`), and turn it off again after.

## Tests wanted in the early stage

The game changes fast. A test earns its place by failing when the player-visible behaviour breaks, and by surviving a harmless change. Write few tests, each at the highest level that can fail for the right reason.

**Wanted (keep and write these):**
- Determinism: the same seed and the same input give the same world and the same movement.
- Malformed input: a cut-off, damaged or hostile save, message or data file returns an error and never crashes.
- Round trips: what is saved and loaded, or encoded and decoded, comes back unchanged.
- Core rules, one test per rule, through the public behaviour: break, place, craft, smelt, fluids, falling blocks, hunger, damage, inventory moves.
- Relations from the spec ("above sea level", "inside the chunk", "wet next to water"), not exact tuned numbers.
- One smoke test per screen and per mode: the screen opens, and entering a world works and shows the player and the world.
- A bug fix keeps its test that fails without the fix (rule 40).

**Not wanted (do not write; remove when found):**
- A constant compared with itself or with a copy of itself, and a test that re-implements the code under test.
- A test of the engine, the standard library or a derive (defaults, debug text, window title, flag values).
- Duplicates: the same rule checked at several layers, or the same check repeated for each field, screen or block kind. Keep one at the layer where it can fail for the right reason, or one table-driven test.
- Pinned layout and tuning details: pixel positions, colours, slider thumbs, icon borders, key order in a menu, system order, internal call counts, "asked once" performance internals.
- A test that needs seconds to run when a smaller sample proves the same thing (see below).

**Spec numbers:** a number from `game-mechanics/` is a requirement and may be checked (rule 50), but check each rule once, in one place, through its public behaviour. Do not check a whole table cell by cell in several layers.

**Speed:** a test of the lib takes under a second. A test that builds many worlds or many chunks uses the smallest sample that shows the relation (a few chunks, a few seeds, a few distances, every Nth byte offset), and says so in its name or message.

**Removing tests:** the early-stage policy allows removing a test that falls under "Not wanted". Do it in a pull request of its own per area, listing every removed test and the reason (duplicate of which test, constant pin, tests the engine, and so on). A test is never removed to make a failing check pass (rule 41); a failing test is fixed or the behaviour is fixed.

When the project leaves the early stage, the operator replaces this section.

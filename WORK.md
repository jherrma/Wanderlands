# Wanderlands work list

Note (MVP scope): the specification is limited to the MVP (world generation, biomes, the player, simple recipes and the workbench, basic resources). Items for features that now live in `proposals/` are deferred. The existing items remain as written until the operator reviews them. Where an item names a file that moved from `specification/` to `proposals/`, read the path as `proposals/<same name>` (`GAME-MODES.md` is now `proposals/CREATIVE-MODE.md`).

## How to use this file

1. Pick the highest open item in the ranked lanes below whose "depends on" items are all done, whose blocker is gone, whose role is yours, and that no one is assigned to on GitHub. Its lane MUST NOT already have an assigned open issue for your role, by anyone (rule 37).
2. Assign yourself to its GitHub issue and set the issue status to **in progress** before any work starts. Status words for items in this file are `open`, `in-progress` and `done`; `in-progress` matches the issue status **in progress**.
3. Do the item, and only the item: one item, one pull request (rule 38). Describe the change in the pull request.
4. Set the status to `done` when the change is merged. If you stop early, unassign yourself from the issue and set the issue status back to **todo** (`open` in this file).
5. If you find more work, add a new item at the end of the right lane with status `open`. Do not widen the item you hold.

A spec change and the implementation that follows it are always two separate items, done by two different sessions (rules 5, 10 and 11). The implementation item depends on the spec item. A spec writer never takes the implementation item for the same feature, and an implementer never writes the spec it builds from.

Asset items (textures, icons, sounds, music, models, animations) are implementer items: the maker works from the specs and the game spec, and MUST NOT look at the reference game's assets (rule 19, `TOOLS.md` "Not allowed"). Items for `original` features (rule 16) still keep one role per item.

## Fields
- **Role:** `spec writer` or `implementer`. Every behaviour spec is its own item in the lane that implements it; there are no combined items.
- **Depends on:** items that must be merged first. **Blocked by:** `game-mechanics/` when the item needs a section of the game spec that is not written yet (the matching `SPC` item names the section).
- **Parallel with:** lanes whose open items can run at the same time without touching the same files. `all` means every lane; `all but X` names the exceptions.
- **Paths:** where the item will likely write. The code layout is set by ENG-01; until then the paths follow the examples in `AGENTS.md` (`src/`, `server/`, `assets/`). Gameplay data from the game spec goes in `data/`, not `assets/`, because asset packs may replace assets but never gameplay (`proposals/PACKS.md`).

## Shared files

These files are written by many lanes. To keep parallel pull requests from conflicting:
- `ATTRIBUTION.md` has one section per asset lane (created by LIC-01). Add your line only in your lane's section.
- `FEATURE-NAMES.md` has one section per area (created by SPC-01). Add names only in your area's section.
- `game-mechanics/` is written section by section by the `SPC` items, one at a time.
- `AGENTS.md` (`## This repository`) is changed by ENG-01, SAV-01 and NET-01 only, one at a time.
- The app entry point and the dependency list: add one line to register your part, nothing else.

## Ranking and what can start now

Lanes are ranked so that work that unblocks the most other work comes first: the engine foundation, the test and build setup, the asset lookup, then the game spec sections for blocks, items and recipes.
- **Can start now (no game spec needed):** ENG, PAK, SPC, LIC, TEX, SND, MDL. Each has at least one item with no dependencies. These come first. The spec items of BLK, WLD, REN, PLR, UI, LAN, INV, REC and MOB also have no dependencies and can start now.
- **Can start soon after:** TST and I18N (after ENG-01, and PAK-02 for I18N), ICO (after TEX-01 and LIC-01), ANI (after MDL-02, or ENG-01 and PAK-02 for ANI-03).
- **Can start after the foundation (most items need no game spec):** BLK, WLD, REN, SAV, PLR, AUD, UI, NET, SRV, SP, LAN. Their items that need the game spec are marked.
- **Mostly blocked by game-mechanics/:** INV, REC, MOB, ADM. Their behaviour specs can still be written now.
- **Goal states:** each lane below names the files in `specification/` it must meet. Data and numbers come from `game-mechanics/`.

## 1. ENG: engine foundation and build

Sets up the Bevy project, the code layout, the four build targets (Windows, macOS, Linux, web), the command registry (rule 30) and config loading. Needs nothing from other lanes. Every code lane needs ENG-01. Goal states: `specification/PLATFORMS.md`, `specification/RELEASES.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| ENG-01 | Create the project with a pinned Bevy version, the code layout and app states; fill in code paths and checks in `## This repository`| implementer | none | none | SPC, LIC, TEX, ICO, SND, MDL | dependency list, `src/`, `AGENTS.md` (`## This repository`), `.gitignore` | open |
| ENG-02 | Build for Windows, macOS, Linux and web, each as a check | implementer | ENG-01 | none | all but TST | `scripts/build/`, `web/` | open |
| ENG-03 | Command registry that UI, chat, tests and automation all call | implementer | ENG-01 | none | all | `src/commands/` | open |
| ENG-04 | Settings and config files, read with checked input (rule 28) | implementer | ENG-01 | none | all | `src/config/` | open |
| ENG-05 | Client release packages for the four targets, with licence files | implementer | ENG-02, LIC-01 | none | all but SRV | `scripts/release/` | open |
| ENG-06 | Continuous integration: runs the build for each target and the licence check (LIC-02) on Linux; macOS builds need a macOS runner | implementer | ENG-02, TST-01, LIC-02 | none | all but ENG | `ci/` | open |

## 2. TST: test infrastructure

One check command, and the harnesses for seed determinism across targets and thread counts (rule 27), malformed input (rules 28, 40) and save round trips. Needs ENG-01 and ENG-02; the determinism harness needs the first terrain (WLD-02), the round-trip harness the first save code (SAV-02).

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| TST-01 | One check command that runs unit tests, builds and the other checks | implementer | ENG-01 | none | all but ENG | `tests/`, `scripts/check` | open |
| TST-02 | Malformed-input harness for save, network, pack and config readers | implementer | TST-01 | none | all | `tests/malformed/` | open |
| TST-03 | Seed-determinism test: same seed gives the same terrain on every target and thread count | implementer | TST-01, ENG-02, WLD-02 | none | all | `tests/determinism/` | open |
| TST-04 | Save round-trip test: a world is unchanged after save and load | implementer | TST-01, SAV-02 | none | all | `tests/save/` | open |
| TST-05 | Run the tests in the web build as well | implementer | TST-01, ENG-02 | none | all but ENG | `tests/web/`, `scripts/check` | open |

## 3. PAK: asset pack system

The single asset lookup with asset packs in priority order and fallback to built-in assets (rule 48), the pack manifest (rule 49), and the report that names a broken asset or pack. Needs ENG-01. Every lane that loads an asset (REN, UI, AUD, ANI, I18N fonts) needs PAK-02. Goal states: `proposals/PACKS.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| PAK-01 | Spec: pack manifest, priority order, fallback and problem report (reference) | spec writer | none | none | all | `specs/asset-packs.md` | open |
| PAK-02 | Asset lookup with fallback to the built-in asset; no direct asset paths in code | implementer | ENG-01, PAK-01 | none | all but ENG | `src/packs/` | open |
| PAK-03 | Read pack manifests with checked input, including the licence field | implementer | PAK-02, TST-02 | none | all but ENG | `src/packs/`, `tests/malformed/packs/` | open |
| PAK-04 | Problem report: name each broken or missing pack asset, never crash | implementer | PAK-03 | none | all but ENG | `src/packs/` | open |
| PAK-05 | Pack choice and priority order on the client only; nothing sent to the server | implementer | PAK-03, ENG-04 | none | all but ENG | `src/packs/` | open |
| PAK-06 | Example texture, icon and music pack used by tests | implementer | PAK-03 | none | all | `packs/example/` | open |

## 4. SPC: game spec and names

The goal-state specs start at `specification/SPECIFICATION.md`, the entry point of the `specification/` directory; the `game-mechanics/` sections below hold the data and numbers those files leave to the game spec.
The game spec (`game-mechanics/`): blocks, items, recipes, creatures, player stats and game modes, game rules, difficulty levels and biomes. Written by the operator and spec writers. Also creates `FEATURE-NAMES.md`. Needs nothing. Unblocks every item marked `game-mechanics/`. The sections are split across the topic files in `game-mechanics/`, listed in `game-mechanics/README.md`; behaviour specs in `specs/` live in the lanes that implement them and can run in parallel.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| SPC-01 | Create `FEATURE-NAMES.md` with one section per area | spec writer | none | none | all | `FEATURE-NAMES.md` | open |
| SPC-02 | Game spec skeleton and the block list (properties, origin of each block) | spec writer | SPC-01 | none | all | `game-mechanics/BLOCKS.md`, `FEATURE-NAMES.md` | open |
| SPC-03 | Game spec: items and tools | spec writer | SPC-02 | none | all | `game-mechanics/`, `FEATURE-NAMES.md` | open |
| SPC-04 | Game spec: recipes and crafting stations | spec writer | SPC-03 | none | all | `game-mechanics/RECIPES.md`, `game-mechanics/FURNACE.md` | open |
| SPC-05 | Game spec: creatures (kinds, where they spawn, what they drop) | spec writer | SPC-03 | none | all | `game-mechanics/CREATURES.md`, `FEATURE-NAMES.md` | open |
| SPC-06 | Game spec: player stats and game modes | spec writer | SPC-02 | none | all | `game-mechanics/PLAYER.md` | open |
| SPC-07 | Game spec: game rules, including the admin-command rule (rule 32) | spec writer | SPC-02 | none | all | `game-mechanics/` | open |
| SPC-08 | Game spec: difficulty levels (hostile creatures, damage, health regeneration and hunger numbers per level) | spec writer | SPC-05, SPC-06 | none | all | `game-mechanics/` | open |
| SPC-09 | Game spec: biomes (our names, climate, terrain, plants, weather, creatures and resources per biome) | spec writer | SPC-02, SPC-05 | none | all | `game-mechanics/`, `FEATURE-NAMES.md` | open |

## 5. LIC: licence and attribution checks

`ATTRIBUTION.md`, the dependency licence check with cargo-deny (rule 22) and the asset provenance check (rule 21). Needs ENG-01 and TST-01 for the checks; LIC-01 needs nothing and should go first, because every asset lane writes to `ATTRIBUTION.md`. Goal states: `specification/PRODUCT.md` (Licence), `specification/ORIGINALITY.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| LIC-01 | Create `ATTRIBUTION.md` with one section per asset lane | implementer | none | none | all | `ATTRIBUTION.md` | open |
| LIC-02 | Dependency licence check with cargo-deny, as rule 22 says, in the check command; its configuration in the repository root | implementer | TST-01 | none | all but ENG | cargo-deny configuration (repository root), `scripts/check` | open |
| LIC-03 | Asset provenance check: every asset has an attribution line or a licence file | implementer | LIC-01, TST-01 | none | all | `scripts/licence-check/` | open |
| LIC-04 | Ship `LICENSE`, `ATTRIBUTION.md` and font licences in client and server releases | implementer | ENG-05, SRV-06 | none | all but ENG, SRV | `scripts/release/` | open |

## 6. TEX: textures

Block, item, creature, sky and overlay textures, made with the tools in `TOOLS.md`, PNG at real size. Starts now with an art direction and plain-word materials (stone, soil, sand, wood and similar). Needs the block, item and creature lists (SPC-02, SPC-03, SPC-05) for the rest, and creature models (MDL-04) for creature textures.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| TEX-01 | Art direction: pixel size, palette rules, light direction, our own style (original) | spec writer | none | none | all | `specs/art-direction.md` | open |
| TEX-02 | Placeholder texture used when no asset can be found | implementer | LIC-01 | none | all | `assets/textures/placeholder/`, `ATTRIBUTION.md` (TEX) | open |
| TEX-03 | Starter textures for plain-word materials | implementer | TEX-01, LIC-01 | none | all | `assets/textures/blocks/`, `assets-src/textures/blocks/`, `ATTRIBUTION.md` (TEX) | open |
| TEX-04 | Sky, cloud and block-breaking overlay textures | implementer | TEX-01, LIC-01 | none | all | `assets/textures/env/`, `assets-src/textures/env/` | open |
| TEX-05 | Textures for the rest of the block list | implementer | TEX-03, SPC-02 | game-mechanics/ | all | `assets/textures/blocks/`, `assets-src/textures/blocks/` | open |
| TEX-06 | Item textures | implementer | TEX-01, SPC-03 | game-mechanics/ | all | `assets/textures/items/`, `assets-src/textures/items/` | open |
| TEX-07 | Creature textures | implementer | MDL-04 | game-mechanics/ | all | `assets/textures/mobs/`, `assets-src/textures/mobs/` | open |

## 7. ICO: icons and UI art

Menu and interface art, the logo, HUD icons, item icons and the interface font (Ark Pixel Font, English build). Needs the art direction (TEX-01) and `ATTRIBUTION.md` (LIC-01). HUD and item icons need SPC-06 and SPC-03.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| ICO-01 | Interface frames: buttons, panels, slots, cursor, crosshair | implementer | TEX-01, LIC-01 | none | all | `assets/ui/`, `assets-src/ui/` | open |
| ICO-02 | Menu and settings icons (audio, video, controls, language, packs) | implementer | TEX-01, LIC-01 | none | all | `assets/ui/icons/`, `assets-src/ui/icons/` | open |
| ICO-03 | Game logo of our own | implementer | TEX-01, LIC-01 | none | all | `assets/ui/logo/`, `assets-src/ui/` | open |
| ICO-04 | Add the Ark Pixel Font (English build) with its `OFL.txt` | implementer | LIC-01 | none | all | `assets/fonts/ark-pixel-12px/`, `ATTRIBUTION.md` (ICO) | open |
| ICO-05 | HUD icons for player stats | implementer | ICO-01, SPC-06 | game-mechanics/ | all | `assets/ui/hud/`, `assets-src/ui/hud/` | open |
| ICO-06 | Item icons | implementer | ICO-01, SPC-03 | game-mechanics/ | all | `assets/ui/icons/items/`, `assets-src/ui/icons/items/` | open |

## 8. SND: sounds

Sound effects and music tracks, made with SoundCraft. Files are WAV until the operator settles OGG encoding (`TOOLS.md`). Needs `ATTRIBUTION.md` (LIC-01). Creature and item sounds need SPC-05 and SPC-03.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| SND-01 | Sound direction: loudness, length, naming, file format (original) | spec writer | none | none | all | `specs/sound-direction.md` | open |
| SND-02 | Interface sounds: click, open, close, error | implementer | SND-01, LIC-01 | none | all | `assets/sounds/ui/`, `assets-src/sounds/` | open |
| SND-03 | Step, break and place sounds for the starter materials | implementer | SND-01, LIC-01 | none | all | `assets/sounds/blocks/`, `assets-src/sounds/` | open |
| SND-04 | Ambient sounds: wind, water, caves | implementer | SND-01, LIC-01 | none | all | `assets/sounds/ambient/`, `assets-src/sounds/` | open |
| SND-05 | Music: a menu theme and a first set of world tracks | implementer | SND-01, LIC-01 | none | all | `assets/music/`, `assets-src/sounds/music/` | open |
| SND-06 | Item and tool sounds | implementer | SND-03, SPC-03 | game-mechanics/ | all | `assets/sounds/items/` | open |
| SND-07 | Creature sounds | implementer | SND-01, SPC-05 | game-mechanics/ | all | `assets/sounds/mobs/` | open |

## 9. MDL: 3D models (Blender)

The player, creature and item models, exported as GLB by our own export script (`TOOLS.md`, Blender). The player model needs the player size from the movement spec (PLR-01). Creature and item models need SPC-05 and SPC-03.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| MDL-01 | Our own Blender export script (GPL-3.0 header) | implementer | none | none | all | `tools/blender/` | open |
| MDL-02 | Player model, rigged | implementer | MDL-01, TEX-01, PLR-01 | none | all | `assets-src/models/player.blend`, `assets/models/player.glb` | open |
| MDL-03 | Item models for items that are not flat | implementer | MDL-01, SPC-03 | game-mechanics/ | all | `assets-src/models/items/`, `assets/models/items/` | open |
| MDL-04 | Creature models, rigged | implementer | MDL-01, SPC-05 | game-mechanics/ | all | `assets-src/models/mobs/`, `assets/models/mobs/` | open |

## 10. ANI: animations

Animation clips for the player and creatures, kept in their own Blender files so they do not touch the model files, and the code that plays them. Needs rigged models (MDL-02, MDL-04) and the asset lookup (PAK-02).

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| ANI-01 | Player animations: idle, walk, run, jump, swing, place | implementer | MDL-02 | none | all | `assets-src/animations/player/`, `assets/animations/player.glb` | open |
| ANI-02 | First-person hand and held-item animations | implementer | MDL-02 | none | all | `assets-src/animations/hand/`, `assets/animations/hand.glb` | open |
| ANI-03 | Play and blend animation clips loaded through the lookup | implementer | ENG-01, PAK-02 | none | all but ENG | `src/animation/` | open |
| ANI-04 | Creature animations | implementer | MDL-04 | game-mechanics/ | all | `assets-src/animations/mobs/`, `assets/animations/mobs/` | open |

## 11. I18N: translation infrastructure

Translation keys with English as the fallback (rule 29), so a language can be added without code changes. English only in the first release; no other language files are added. Needs ENG-01, PAK-02 and the font (ICO-04). Goal states: `specification/LANGUAGE.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| I18N-01 | Translation keys and the English strings file; a missing key shows English | implementer | ENG-01, PAK-02 | none | all but ENG | `src/i18n/`, `assets/lang/en/` | open |
| I18N-02 | Font lookup per language (English uses Ark Pixel Font) | implementer | I18N-01, ICO-04 | none | all but ENG | `src/i18n/` | open |
| I18N-03 | Test: adding a language file needs no code change; missing keys never fail | implementer | I18N-01, TST-01 | none | all | `tests/i18n/` | open |

## 12. BLK: blocks and world data

Chunk storage, the block registry loaded from game spec data, breaking and placing blocks, and fluids. Needs ENG-01 and ENG-03. Block definitions need SPC-02; drops need SPC-03. Goal states: `specification/BLOCKS.md`.
Bootstrap: until the block types are specified, the first world uses two blocks, air and stone; this is replaced when `game-mechanics/BLOCKS.md` defines the block types (SPC-02, BLK-03).

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| BLK-01 | Spec: breaking and placing blocks (timing, reach, drops, order of events) | spec writer | none | none | all | `specs/block-interaction.md` | open |
| BLK-02 | Chunk storage and a data-driven block registry | implementer | ENG-01 | none | all but ENG | `src/world/` | open |
| BLK-03 | Load block definitions from game spec data | implementer | BLK-02, SPC-02 | game-mechanics/ | all but ENG | `data/blocks/`, `src/world/blocks/` | open |
| BLK-04 | Break and place blocks through the command registry | implementer | BLK-01, BLK-03, ENG-03, PLR-04, SPC-03 | game-mechanics/ | all but ENG | `src/world/interaction/` | open |
| BLK-05 | Spec: fluids (how water spreads and stops) | spec writer | none | none | all | `specs/fluids.md` | open |
| BLK-06 | Fluids | implementer | BLK-05, BLK-03 | game-mechanics/ | all but ENG | `src/world/fluids/` | open |
| BLK-07 | Spec: falling blocks (when a block falls, where it lands, what happens to what it lands on) | spec writer | none | none | all | `specs/falling-blocks.md` | open |
| BLK-08 | Falling blocks | implementer | BLK-07, BLK-03 | game-mechanics/ | all but ENG | `src/world/falling/` | open |

## 13. WLD: world generation and terrain

Deterministic terrain from the seed (rule 27): landforms, caves, biomes, then which blocks, ores and plants go where, and chunk loading around the player. Needs BLK-02. Block placement needs SPC-02; biome contents need SPC-09. Goal states: `specification/WORLD.md`, `specification/BIOMES.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| WLD-01 | Spec: landforms, caves, biomes and sea level | spec writer | none | none | all | `specs/world-generation.md` | open |
| WLD-02 | Named seeded generator and base terrain | implementer | WLD-01, BLK-02 | none | all but ENG | `src/worldgen/` | open |
| WLD-03 | Caves and biomes | implementer | WLD-02 | none | all but ENG | `src/worldgen/` | open |
| WLD-04 | Surface blocks, ores, trees and plants per biome | implementer | WLD-03, BLK-03, SPC-09 | game-mechanics/ | all but ENG | `src/worldgen/features/`, `data/worldgen/` | open |
| WLD-05 | Generate and unload chunks around players | implementer | WLD-02 | none | all but ENG | `src/world/streaming/` | open |
| WLD-06 | Spec: weather per biome (rain, snow, what the player sees and what it changes) | spec writer | none | none | all | `specs/weather.md` | open |
| WLD-07 | Weather per biome | implementer | WLD-06, WLD-03, REN-04, SPC-09 | game-mechanics/ | all but ENG | `src/world/weather/` | open |
| WLD-08 | Biome creatures: which creatures appear in which biome, from game spec data | implementer | WLD-03, MOB-03, SPC-09 | game-mechanics/ | all but ENG | `data/worldgen/`, `src/mobs/spawning/` | open |

## 14. REN: world rendering

Chunk meshes, block textures through the lookup, crisp pixel sampling, light, sky and the day-night cycle. Not in the requested list, but the goals need a visible world. Needs BLK-02, PAK-02 and TEX textures. Goal states: `specification/GRAPHICS.md`; day and night in `specification/WORLD.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| REN-01 | Chunk meshes with block textures from the lookup, nearest-neighbour sampling | implementer | BLK-02, PAK-02, TEX-02 | none | all but ENG | `src/render/` | open |
| REN-02 | Spec: light (sky light, block light) and the day-night cycle | spec writer | none | none | all | `specs/light.md` | open |
| REN-03 | Light | implementer | REN-01, REN-02 | none | all but ENG | `src/render/light/` | open |
| REN-04 | Sky and day-night cycle | implementer | REN-03, TEX-04 | none | all but ENG | `src/render/sky/` | open |
| REN-05 | Render distance and video settings | implementer | REN-01, ENG-04 | none | all but ENG | `src/render/settings/` | open |
| REN-06 | Spec: graphics presets and settings, the low-end reference machine and the optional ray-traced tier (original) | spec writer | none | none | all | `specs/graphics-settings.md` | open |
| REN-07 | Graphics presets and settings; lowest preset playable on integrated graphics, highest uses a top-end card | implementer | REN-05, REN-06, REN-03 | none | all but ENG | `src/render/settings/` | open |
| REN-08 | Optional ray-traced top tier, only on hardware that supports it (lowest priority of the graphics goal) | implementer | REN-07 | none | all but ENG | `src/render/raytrace/` | open |

## 15. SAV: saving and loading worlds

The save format, world and player saves on desktop and in the browser, versioning, and rejecting damaged saves without crashing (rule 28). Needs BLK-02; player saves need INV-03. Goal states: `specification/WORLD.md` (Saves).

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| SAV-01 | State the save format choice in `## This repository` (operator approves, rule 24) | implementer | ENG-01 | none | all but ENG, NET | `AGENTS.md` (`## This repository`) | open |
| SAV-02 | Save and load chunks and world settings on desktop | implementer | SAV-01, BLK-02 | none | all but ENG | `src/save/` | open |
| SAV-03 | Save and load in the web build | implementer | SAV-02, ENG-02 | none | all but ENG | `src/save/web/` | open |
| SAV-04 | Save versions; damaged saves are rejected with a message | implementer | SAV-02, TST-02 | none | all but ENG | `src/save/`, `tests/malformed/save/` | open |
| SAV-05 | Save and load player data (position, inventory) | implementer | SAV-02, INV-03 | game-mechanics/ | all but ENG | `src/save/player/` | open |

## 16. PLR: player controls and movement

Movement, collision with blocks, the camera, block targeting, rebindable keys, game modes, health regeneration and hunger. Needs BLK-02, ENG-04 and I18N-01 (key names). Game modes, health and hunger need SPC-06. Goal states: `specification/GAME-MODES.md`, `specification/PLAYER.md`, `specification/DIFFICULTY.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| PLR-01 | Spec: movement (walk, sprint, jump, fall, swim, player size, reach) | spec writer | none | none | all | `specs/movement.md` | open |
| PLR-02 | Rebindable keys, key names through translation keys | implementer | ENG-04, I18N-01 | none | all but ENG | `src/input/` | open |
| PLR-03 | Movement and collision with blocks | implementer | PLR-01, BLK-02 | none | all but ENG | `src/player/` | open |
| PLR-04 | First-person camera and block targeting | implementer | PLR-03 | none | all but ENG | `src/player/camera/` | open |
| PLR-05 | Game modes | implementer | PLR-03, SPC-06 | game-mechanics/ | all but ENG | `src/player/modes/` | open |
| PLR-06 | Spec: creative mode (flight, unlimited inventory) and the default game mode per world | spec writer | none | none | all | `specs/game-modes.md` | open |
| PLR-07 | Creative flight and unlimited inventory | implementer | PLR-05, PLR-06, INV-03 | game-mechanics/ | all but ENG | `src/player/modes/` | open |
| PLR-08 | Spec: hunger, eating, health regeneration, death and return to the world | spec writer | none | none | all | `specs/hunger.md` | open |
| PLR-09 | Hunger, eating, health regeneration, death and return | implementer | PLR-08, MOB-05, INV-03, INV-05, SPC-06 | game-mechanics/ | all but ENG | `src/player/needs/` | open |
| PLR-10 | Health regeneration and hunger follow the world difficulty | implementer | PLR-09, ADM-04, SPC-08 | game-mechanics/ | all but ENG | `src/player/needs/` | open |

## 17. AUD: music and sound playback

Plays sounds and music through the lookup, so music packs can replace them, with volume settings. Needs PAK-02, ENG-04 and sounds from SND.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| AUD-01 | Sound and music playback through the lookup, with volume groups | implementer | PAK-02, ENG-04 | none | all but ENG | `src/audio/` | open |
| AUD-02 | Positional sounds for steps, breaking and placing | implementer | AUD-01, PLR-03, SND-03 | none | all but ENG | `src/audio/` | open |
| AUD-03 | Music player for the menu and the world | implementer | AUD-01, SND-05 | none | all but ENG | `src/audio/music/` | open |

## 18. UI: user interface

Menus, settings, the HUD, inventory and crafting screens, chat, the pack screen and the join screen. Layouts are our own (rule 19). Needs ICO art and font, I18N-01 and PAK-02. HUD and inventory screens need SPC-06, INV-03 and REC-03.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| UI-01 | Spec: screens and how they connect (reference; the layouts are our own) | spec writer | none | none | all | `specs/ui.md` | open |
| UI-02 | UI widgets from ICO art, pixel font at whole multiples, translated text | implementer | ICO-01, ICO-04, I18N-02, PAK-02 | none | all but ENG | `src/ui/widgets/` | open |
| UI-03 | Main menu, world list, new world and settings screens | implementer | UI-01, UI-02, ENG-04 | none | all but ENG | `src/ui/menus/` | open |
| UI-04 | Chat and command input | implementer | UI-02, ENG-03 | none | all but ENG | `src/ui/chat/` | open |
| UI-05 | Pack screen: choose packs, order them, see the problem report | implementer | UI-03, PAK-04, PAK-05 | none | all but ENG | `src/ui/packs/` | open |
| UI-06 | Join screen: connect to a server by address | implementer | UI-03, NET-03 | none | all but ENG | `src/ui/join/` | open |
| UI-07 | HUD: crosshair, hotbar, player stats | implementer | UI-02, INV-03, ICO-05 | game-mechanics/ | all but ENG | `src/ui/hud/` | open |
| UI-08 | Inventory and crafting screens | implementer | UI-02, REC-03, ICO-06 | game-mechanics/ | all but ENG | `src/ui/inventory/` | open |

## 19. NET: multiplayer protocol and server authority

The network model, messages with checked size, type and rate, joining, world and player sync, and server checks of every request (rule 31). Needs ENG-01; authority needs BLK-04, INV-03 and REC-03. Goal states: `specification/MULTIPLAYER.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| NET-01 | State the network model in `## This repository` (operator approves, rule 24); the web client can join servers but cannot host a LAN session | implementer | ENG-01 | none | all but ENG, SAV | `AGENTS.md` (`## This repository`) | open |
| NET-02 | Messages with checked size, type and rate | implementer | NET-01, TST-02 | none | all but ENG | `src/net/protocol/`, `tests/malformed/net/` | open |
| NET-03 | Connect, version check and join | implementer | NET-02 | none | all but ENG | `src/net/session/` | open |
| NET-04 | Sync chunks and players; no pack data in the protocol | implementer | NET-03, WLD-05 | none | all but ENG | `src/net/sync/` | open |
| NET-05 | Server checks every block, inventory and crafting request | implementer | NET-04, BLK-04, INV-03, REC-03 | game-mechanics/ | all but ENG | `src/net/authority/` | open |
| NET-06 | Sync creatures | implementer | NET-04, MOB-04 | game-mechanics/ | all but ENG | `src/net/sync/mobs/` | open |
| NET-07 | Test: two clients with different packs play in one world | implementer | NET-04, PAK-06 | none | all | `tests/net/` | open |

## 20. SRV: dedicated server

The headless server build, its configuration (world name, seed, player limit, port), data directory, container image and the self-hosting guide (a root file, rule 47). Needs ENG-02, NET-03 and SAV-02. Game rules in the config come from ADM-01. Goal states: `specification/RELEASES.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| SRV-01 | Headless server build: no window, no audio, no assets | implementer | ENG-02, NET-03 | none | all but ENG | `server/` | open |
| SRV-02 | Server config: world name, seed, player limit, port, with checked input | implementer | SRV-01, ENG-04 | none | all but ENG | `server/config/` | open |
| SRV-03 | Server data directory and world saving | implementer | SRV-01, SAV-02 | none | all but ENG | `server/data/` | open |
| SRV-04 | Container image | implementer | SRV-03 | none | all | `container/` | open |
| SRV-05 | Self-hosting guide: configuration, data location, ports, updating | implementer | SRV-02, SRV-03, SRV-04 | none | all | `SERVER.md` | open |
| SRV-06 | Server release packages | implementer | SRV-04, ENG-05 | none | all but ENG | `scripts/release/server/` | open |

## 21. SP: single-player

Starting, saving and quitting a world on one's own machine, from a chosen or random seed. Needs SAV-02, WLD-02, UI-03 and NET-03, so a single-player world runs the same way a LAN world does. Goal states: `specification/MULTIPLAYER.md`, `specification/WORLD.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| SP-01 | New world from a chosen or random seed; load from the world list | implementer | SAV-02, WLD-02, UI-03, NET-03 | none | all but ENG | `src/singleplayer/` | open |
| SP-02 | Pause, save and quit | implementer | SP-01 | none | all but ENG | `src/singleplayer/` | open |

## 22. LAN: open to the local network

A single-player world opened to the local network, played as a multiplayer world with the host's game as the server. The web build does not offer it: the web client can join servers but cannot host a LAN session (`specification/MULTIPLAYER.md`). Needs SP-01 and NET-05.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| LAN-01 | Spec: opening a world to the network, what the host and guests see (reference) | spec writer | none | none | all | `specs/open-to-lan.md` | open |
| LAN-02 | Open a single-player world to the local network; web builds do not offer it | implementer | LAN-01, SP-01, NET-05 | game-mechanics/ | all but ENG | `src/lan/` | open |
| LAN-03 | Find worlds on the local network and list them on the join screen; web builds do not offer it | implementer | LAN-02, UI-06 | game-mechanics/ | all but ENG | `src/lan/discovery/` | open |

## 23. INV: items and inventory

The item registry from the game spec, the inventory and hotbar, stacking, dropping and picking up items. Behaviour specs can start now; the rest needs SPC-03. Goal states: `specification/ITEMS.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| INV-01 | Spec: inventory, hotbar, stacking and moving items | spec writer | none | none | all | `specs/inventory.md` | open |
| INV-02 | Load item definitions from game spec data | implementer | ENG-01, SPC-03 | game-mechanics/ | all but ENG | `data/items/`, `src/items/` | open |
| INV-03 | Inventory and hotbar through the command registry | implementer | INV-01, INV-02, ENG-03 | game-mechanics/ | all but ENG | `src/inventory/` | open |
| INV-04 | Dropped items and pickup | implementer | INV-03, BLK-04 | game-mechanics/ | all but ENG | `src/inventory/drops/` | open |
| INV-05 | Spec: tools (speed, suitable tool for a drop, wear), weapons and food (eating, effect on hunger) | spec writer | none | none | all | `specs/tools-and-food.md` | open |
| INV-06 | Tools, tool wear and weapons | implementer | INV-05, INV-03, BLK-04, MOB-05, SPC-03 | game-mechanics/ | all but ENG | `src/items/tools/` | open |

## 24. REC: crafting and recipes

Recipe data from the game spec, crafting, crafting stations, smelting and the recipe list. Behaviour specs can start now; the rest needs SPC-04 and INV-03. Goal states: `specification/RECIPES.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| REC-01 | Spec: crafting (grid, shaped and shapeless recipes, stations) | spec writer | none | none | all | `specs/crafting.md` | open |
| REC-02 | Load recipes from game spec data | implementer | INV-02, SPC-04 | game-mechanics/ | all but ENG | `data/recipes/`, `src/crafting/` | open |
| REC-03 | Crafting through the command registry | implementer | REC-01, REC-02, INV-03 | game-mechanics/ | all but ENG | `src/crafting/` | open |
| REC-04 | Crafting stations named in the game spec | implementer | REC-03, BLK-04 | game-mechanics/ | all but ENG | `src/crafting/stations/` | open |
| REC-05 | Spec: smelting (station, fuel, time) and the recipe list (when a recipe appears, filling the grid from it) | spec writer | none | none | all | `specs/smelting-and-recipe-list.md` | open |
| REC-06 | Smelting | implementer | REC-05, REC-04, SPC-04 | game-mechanics/ | all but ENG | `src/crafting/smelting/` | open |
| REC-07 | Recipe list: recipes appear once an input was held; fill the grid in one step | implementer | REC-05, REC-03, UI-08 | game-mechanics/ | all but ENG | `src/crafting/recipe_list/`, `src/ui/inventory/` | open |

## 25. MOB: creatures and mob behaviour

Spawning, movement on blocks, behaviour per creature, damage, health and death. Behaviour specs can start now; the rest needs SPC-05 and SPC-06, the models (MDL-04) and animations (ANI-04); spawning by difficulty needs SPC-08. Goal states: `specification/MOBS.md`, `specification/DIFFICULTY.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| MOB-01 | Spec: spawning, wandering, fleeing, attacking, despawning | spec writer | none | none | all | `specs/creatures.md` | open |
| MOB-02 | Spec: damage, health and death of players and creatures | spec writer | none | none | all | `specs/damage.md` | open |
| MOB-03 | Creature registry and spawning from game spec data | implementer | MOB-01, WLD-05, SPC-05 | game-mechanics/ | all but ENG | `data/creatures/`, `src/mobs/` | open |
| MOB-04 | Pathfinding and movement on blocks, behaviour per creature | implementer | MOB-03, PLR-03, ANI-03, ANI-04 | game-mechanics/ | all but ENG | `src/mobs/behaviour/` | open |
| MOB-05 | Damage, health and death | implementer | MOB-02, MOB-04, SPC-06 | game-mechanics/ | all but ENG | `src/combat/` | open |
| MOB-06 | Spec: difficulty levels and what each changes (hostile creatures, health regeneration, hunger) | spec writer | none | none | all | `specs/difficulty.md` | open |
| MOB-07 | Hostile creature spawning and damage follow the world difficulty; none on peaceful | implementer | MOB-03, MOB-05, ADM-04, SPC-08 | game-mechanics/ | all but ENG | `src/mobs/spawning/` | open |

## 26. ADM: admin commands and their game rule

The per-world game rule that allows or forbids admin commands, the server's permission check, and the commands themselves (give, teleport, time, game mode, spawn). The world difficulty is set here as well. Needs SPC-07, ENG-03, NET-05 and the systems each command changes; difficulty needs SPC-08. Goal states: `specification/ADMIN-COMMANDS.md`, `specification/DIFFICULTY.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| ADM-01 | Game rules from game spec data, set per world and in the server config | implementer | SPC-07, SRV-02 | game-mechanics/ | all but ENG | `data/gamerules/`, `src/rules/` | open |
| ADM-02 | Admin-command rule and server-side permission check; the client never decides | implementer | ADM-01, ENG-03, NET-05 | game-mechanics/ | all but ENG | `src/admin/` | open |
| ADM-03 | Commands: give, teleport, time, game mode, spawn | implementer | ADM-02, INV-03, REN-04, PLR-05, MOB-03 | game-mechanics/ | all but ENG | `src/admin/commands/` | open |
| ADM-04 | World difficulty: chosen with a new world, set in the server config, changed by an admin command; the server decides | implementer | ADM-02, MOB-06, SPC-08 | game-mechanics/ | all but ENG | `src/rules/difficulty/` | open |

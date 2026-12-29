# Wanderlands work list

Note (MVP scope): the specification is limited to the MVP (world generation, biomes, the player, simple recipes and the workbench, basic resources). Items for features that now live in `proposals/` are deferred. The existing items remain as written until the operator reviews them. Where an item names a file that moved from `specification/` to `proposals/`, read the path as `proposals/<same name>` (`GAME-MODES.md` is now `proposals/CREATIVE-MODE.md`).

## How to use this file

1. Pick the highest open item in the ranked lanes below that `CONTRIBUTING.md` (Picking an issue) allows (check the GitHub issues, see `scripts/progress`). Its lane MUST NOT already have an assigned open issue for your role, by anyone (rule 37).
2. Claim its GitHub issue before any work starts (`CONTRIBUTING.md`, Claiming and recording the work). The status lives only on GitHub; this file records no status.
3. Do the item, and only the item: one item, one pull request (rule 38). Describe the change in the pull request.
4. When the change is merged, the issue closes through the pull request (`Closes #N`). If you stop early, release the claim (`CONTRIBUTING.md`).
5. If you find more work, add a new item at the end of the right lane. Do not widen the item you hold.

A spec change and the implementation that follows it are always two separate items, done by two different sessions (rules 5, 10 and 11). The implementation item depends on the spec item. A spec writer never takes the implementation item for the same feature, and an implementer never writes the spec it builds from.

Asset items (textures, icons, sounds, music, models, animations) are implementer items: the maker works from the specs and the game spec, and MUST NOT look at the reference game's assets (rule 19, `TOOLS.md` "Not allowed"). Items for `original` features (rule 16) still keep one role per item.

## Fields
- **Role:** `spec writer` or `implementer`. Every behaviour spec is its own item in the lane that implements it; there are no combined items.
- **Depends on:** items that must be merged first. **Blocked by:** `game-mechanics/` when the item needs a section of the game spec that is not written yet (the matching `SPC` item names the section).
- **Parallel with:** lanes whose open items can run at the same time without touching the same files. `all` means every lane; `all but X` names the exceptions.
- **Paths:** where the item will likely write. The code layout is in `AGENTS.md` (`## This repository`).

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

Sets up the Bevy project, the code layout, the three build targets (Windows, macOS, Linux), the command registry (rule 30) and config loading. Needs nothing from other lanes. Every code lane needs ENG-01. Goal states: `specification/PLATFORMS.md`, `specification/RELEASES.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| ENG-01 | Create the project with a pinned Bevy version, the code layout and app states; fill in code paths and checks in `## This repository`| implementer | none | none | SPC, LIC, TEX, ICO, SND, MDL | dependency list, `src/`, `AGENTS.md` (`## This repository`), `.gitignore` |
| ENG-02 | Build for Windows, macOS and Linux, each as a check | implementer | ENG-01 | none | all but TST | `scripts/build/` |
| ENG-03 | Command registry that UI, chat, tests and automation all call | implementer | ENG-01 | none | all | `src/commands/` |
| ENG-04 | Settings and config files, read with checked input (rule 28) | implementer | ENG-01 | none | all | `src/config/` |
| ENG-05 | Client release packages for the three targets, with licence files | implementer | ENG-02, LIC-01 | none | all but SRV | `scripts/release/` |
| ENG-06 | Continuous integration: runs the build for each target and the licence check (LIC-02) on Linux; macOS builds need a macOS runner | implementer | ENG-02, TST-01, LIC-02 | none | all but ENG | `ci/` |

## 2. TST: test infrastructure

One check command, and the harnesses for seed determinism across targets and thread counts (rule 27), malformed input (rules 28, 40) and save round trips. Needs ENG-01 and ENG-02; the determinism harness needs the first terrain (WLD-02), the round-trip harness the first save code (SAV-02).

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| TST-01 | One check command that runs unit tests, builds and the other checks | implementer | ENG-01 | none | all but ENG | `tests/`, `scripts/check` |
| TST-02 | Malformed-input harness for save, network, pack and config readers | implementer | TST-01 | none | all | `tests/malformed/` |
| TST-03 | Seed-determinism test: same seed gives the same terrain on every target and thread count | implementer | TST-01, ENG-02, WLD-02 | none | all | `tests/determinism/` |
| TST-04 | Save round-trip test: a world is unchanged after save and load | implementer | TST-01, SAV-02 | none | all | `tests/save/` |

## 3. PAK: asset pack system

The single asset lookup with asset packs in priority order and fallback to built-in assets (rule 48), the pack manifest (`specification/PACKS.md`), and the report that names a broken asset or pack. Needs ENG-01. Every lane that loads an asset (REN, UI, AUD, ANI, I18N fonts) needs PAK-02. Goal states: `specification/PACKS.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| PAK-01 | Spec: pack manifest, priority order, fallback and problem report (reference) | spec writer | none | none | all | `specification/PACKS.md` |
| PAK-02 | Asset lookup with fallback to the built-in asset; no direct asset paths in code | implementer | ENG-01, PAK-01 | none | all but ENG | `src/packs/` |
| PAK-03 | Read pack manifests with checked input, including the licence field | implementer | PAK-02, TST-02 | none | all but ENG | `src/packs/`, `tests/malformed/packs/` |
| PAK-04 | Problem report: name each broken or missing pack asset, never crash | implementer | PAK-03 | none | all but ENG | `src/packs/` |
| PAK-05 | Pack choice and priority order on the client only; nothing sent to the server | implementer | PAK-03, ENG-04 | none | all but ENG | `src/packs/` |
| PAK-06 | Example texture, icon and music pack used by tests | implementer | PAK-03 | none | all | `packs/example/` |

## 4. SPC: game spec and names

The goal-state specs start at `specification/SPECIFICATION.md`, the entry point of the `specification/` directory; the `game-mechanics/` sections below hold the data and numbers those files leave to the game spec.
The game spec (`game-mechanics/`): blocks, items, recipes, creatures, player stats and game modes, game rules, difficulty levels and biomes. Written by the operator and spec writers. Also creates `FEATURE-NAMES.md`. Needs nothing. Unblocks every item marked `game-mechanics/`. The sections are split across the topic files in `game-mechanics/`, listed in `game-mechanics/README.md`; behaviour specs in `specs/` live in the lanes that implement them and can run in parallel.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| SPC-01 | Create `FEATURE-NAMES.md` with one section per area | spec writer | none | none | all | `FEATURE-NAMES.md` |
| SPC-02 | Game spec skeleton and the block list (properties, origin of each block) | spec writer | SPC-01 | none | all | `game-mechanics/BLOCKS.md`, `FEATURE-NAMES.md` |
| SPC-03 | Game spec: items and tools | spec writer | SPC-02 | none | all | `game-mechanics/`, `FEATURE-NAMES.md` |
| SPC-04 | Game spec: recipes and crafting stations | spec writer | SPC-03 | none | all | `game-mechanics/RECIPES.md`, `game-mechanics/FURNACE.md` |
| SPC-05 | Game spec: creatures (kinds, where they spawn, what they drop) | spec writer | SPC-03 | none | all | `game-mechanics/CREATURES.md`, `FEATURE-NAMES.md` |
| SPC-06 | Game spec: player stats and game modes | spec writer | SPC-02 | none | all | `game-mechanics/PLAYER.md` |
| SPC-07 | Game spec: game rules, including the admin-command rule (`specification/MULTIPLAYER.md`) | spec writer | SPC-02 | none | all | `game-mechanics/` |
| SPC-08 | Game spec: difficulty levels (hostile creatures, damage, health regeneration and hunger numbers per level) | spec writer | SPC-05, SPC-06 | none | all | `game-mechanics/` |
| SPC-09 | Game spec: biomes (our names, climate, terrain, plants, weather, creatures and resources per biome) | spec writer | SPC-02, SPC-05 | none | all | `game-mechanics/`, `FEATURE-NAMES.md` |

## 5. LIC: licence and attribution checks

`ATTRIBUTION.md`, the dependency licence check with cargo-deny (rule 22) and the asset provenance check (rule 21). Needs ENG-01 and TST-01 for the checks; LIC-01 needs nothing and should go first, because every asset lane writes to `ATTRIBUTION.md`. Goal states: `specification/PRODUCT.md` (Licence), `specification/ORIGINALITY.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| LIC-01 | Create `ATTRIBUTION.md` with one section per asset lane | implementer | none | none | all | `ATTRIBUTION.md` |
| LIC-02 | Dependency licence check with cargo-deny, as rule 22 says, in the check command; its configuration in the repository root | implementer | TST-01 | none | all but ENG | cargo-deny configuration (repository root), `scripts/check` |
| LIC-03 | Asset provenance check: every asset has an attribution line or a licence file | implementer | LIC-01, TST-01 | none | all | `scripts/licence-check/` |
| LIC-04 | Ship `LICENSE`, `ATTRIBUTION.md` and font licences in client and server releases | implementer | ENG-05, SRV-06 | none | all but ENG, SRV | `scripts/release/` |

## 6. TEX: textures

Block, item, creature, sky and overlay textures, made with the tools in `TOOLS.md`, PNG at real size. Starts now with an art direction and plain-word materials (stone, soil, sand, wood and similar). Needs the block, item and creature lists (SPC-02, SPC-03, SPC-05) for the rest, and creature models (MDL-04) for creature textures.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| TEX-01 | Art direction: pixel size, palette rules, light direction, our own style (original) | spec writer | none | none | all | `specs/art-direction.md` |
| TEX-02 | Placeholder texture used when no asset can be found | implementer | LIC-01 | none | all | `assets/textures/placeholder/`, `ATTRIBUTION.md` (TEX) |
| TEX-03 | Starter textures for plain-word materials | implementer | TEX-01, LIC-01 | none | all | `assets/textures/blocks/`, `assets-src/textures/blocks/`, `ATTRIBUTION.md` (TEX) |
| TEX-04 | Sky, cloud and block-breaking overlay textures | implementer | TEX-01, LIC-01 | none | all | `assets/textures/env/`, `assets-src/textures/env/` |
| TEX-05 | Textures for the rest of the block list | implementer | TEX-03, SPC-02 | game-mechanics/ | all | `assets/textures/blocks/`, `assets-src/textures/blocks/` |
| TEX-06 | Item textures | implementer | TEX-01, SPC-03 | game-mechanics/ | all | `assets/textures/items/`, `assets-src/textures/items/` |
| TEX-07 | Creature textures | implementer | MDL-04 | game-mechanics/ | all | `assets/textures/mobs/`, `assets-src/textures/mobs/` |

## 7. ICO: icons and UI art

Menu and interface art, the logo, HUD icons, item icons and the interface fonts (Inter, and Liberation Mono for the debug overlay). Needs the art direction (TEX-01) and `ATTRIBUTION.md` (LIC-01). HUD and item icons need SPC-06 and SPC-03.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| ICO-01 | Interface frames: buttons, panels, slots, cursor, crosshair | implementer | TEX-01, LIC-01 | none | all | `assets/ui/`, `assets-src/ui/` |
| ICO-02 | Menu and settings icons (audio, video, controls, language, packs) | implementer | TEX-01, LIC-01 | none | all | `assets/ui/icons/`, `assets-src/ui/icons/` |
| ICO-03 | Game logo of our own | implementer | TEX-01, LIC-01 | none | all | `assets/ui/logo/`, `assets-src/ui/` |
| ICO-04 | Add Inter (interface) and Liberation Mono (debug overlay), each with its `OFL.txt`; the Ark Pixel Font stays in the repository, not loaded | implementer | LIC-01 | none | all | `assets/fonts/inter/`, `assets/fonts/liberation-mono/`, `assets/fonts/ark-pixel-12px/`, `ATTRIBUTION.md` (ICO) |
| ICO-05 | HUD icons for player stats | implementer | ICO-01, SPC-06 | game-mechanics/ | all | `assets/ui/hud/`, `assets-src/ui/hud/` |
| ICO-06 | Item icons | implementer | ICO-01, SPC-03 | game-mechanics/ | all | `assets/ui/icons/items/`, `assets-src/ui/icons/items/` |

## 8. SND: sounds

Sound effects, made with SoundCraft, and music tracks, made by our own script (`TOOLS.md`, Music). Sound effects are WAV until the game loads OGG (`TOOLS.md`, FFmpeg); music is OGG. Needs `ATTRIBUTION.md` (LIC-01). Creature and item sounds need SPC-05 and SPC-03.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| SND-01 | Sound direction: loudness, length, naming, file format (original) | spec writer | none | none | all | `specs/sound-direction.md` |
| SND-02 | Interface sounds: click, open, close, error | implementer | SND-01, LIC-01 | none | all | `assets/sounds/ui/`, `assets-src/sounds/` |
| SND-03 | Step, break and place sounds for the starter materials | implementer | SND-01, LIC-01 | none | all | `assets/sounds/blocks/`, `assets-src/sounds/` |
| SND-04 | Ambient sounds: wind, water, caves | implementer | SND-01, LIC-01 | none | all | `assets/sounds/ambient/`, `assets-src/sounds/` |
| SND-05 | Music: a menu theme and a first set of world tracks | implementer | SND-01, LIC-01 | none | all | `assets/music/`, `assets-src/sounds/music/` |
| SND-06 | Item and tool sounds | implementer | SND-03, SPC-03 | game-mechanics/ | all | `assets/sounds/items/` |
| SND-07 | Creature sounds | implementer | SND-01, SPC-05 | game-mechanics/ | all | `assets/sounds/mobs/` |

## 9. MDL: 3D models (Blender)

The player, creature and item models, exported as GLB by our own scripts (`TOOLS.md`, Creature models and Blender). The player model needs the player size from the movement spec (PLR-01). Creature and item models need SPC-05 and SPC-03.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| MDL-01 | Our own Blender export script (GPL-3.0 header) | implementer | none | none | all | `tools/blender/` |
| MDL-02 | Player model, rigged | implementer | MDL-01, TEX-01, PLR-01 | none | all | `assets-src/models/player.blend`, `assets/models/player.glb` |
| MDL-03 | Item models for items that are not flat | implementer | MDL-01, SPC-03 | game-mechanics/ | all | `assets-src/models/items/`, `assets/models/items/` |
| MDL-04 | Creature models, with parts that turn | implementer | SPC-05 | game-mechanics/ | all | `assets-src/creatures/`, `assets/models/creatures/` |

## 10. ANI: animations

Animation clips for the player and creatures, kept in their own Blender files so they do not touch the model files, and the code that plays them. Needs rigged models (MDL-02, MDL-04) and the asset lookup (PAK-02).

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| ANI-01 | Player animations: idle, walk, run, jump, swing, place | implementer | MDL-02 | none | all | `assets-src/animations/player/`, `assets/animations/player.glb` |
| ANI-02 | First-person hand and held-item animations | implementer | MDL-02 | none | all | `assets-src/animations/hand/`, `assets/animations/hand.glb` |
| ANI-03 | Play and blend animation clips loaded through the lookup | implementer | ENG-01, PAK-02 | none | all but ENG | `src/animation/` |
| ANI-04 | Creature animations | implementer | MDL-04 | game-mechanics/ | all | `assets-src/animations/mobs/`, `assets/animations/mobs/` |

## 11. I18N: translation infrastructure

Translation keys with English as the fallback (rule 29), so a language can be added without code changes. English only in the first release; no other language files are added. Needs ENG-01, PAK-02 and the font (ICO-04). Goal states: `specification/LANGUAGE.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| I18N-01 | Translation keys and the English strings file; a missing key shows English | implementer | ENG-01, PAK-02 | none | all but ENG | `src/i18n/`, `assets/lang/en/` |
| I18N-02 | Font lookup per language (English uses Inter) | implementer | I18N-01, ICO-04 | none | all but ENG | `src/i18n/` |
| I18N-03 | Test: adding a language file needs no code change; missing keys never fail | implementer | I18N-01, TST-01 | none | all | `tests/i18n/` |

## 12. BLK: blocks and world data

Chunk storage, the block registry loaded from game spec data, breaking and placing blocks, and fluids. Needs ENG-01 and ENG-03. Block definitions need SPC-02; drops need SPC-03. Goal states: `specification/BLOCKS.md`.
Bootstrap: until the block types are specified, the first world uses two blocks, air and stone; this is replaced when `game-mechanics/BLOCKS.md` defines the block types (SPC-02, BLK-03).

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| BLK-01 | Spec: breaking and placing blocks (timing, reach, drops, order of events) | spec writer | none | none | all | `specs/block-interaction.md` |
| BLK-02 | Chunk storage and a data-driven block registry | implementer | ENG-01 | none | all but ENG | `src/world/` |
| BLK-03 | Load block definitions from game spec data | implementer | BLK-02, SPC-02 | game-mechanics/ | all but ENG | `data/blocks/`, `src/world/blocks/` |
| BLK-04 | Break and place blocks through the command registry | implementer | BLK-01, BLK-03, ENG-03, PLR-04, SPC-03 | game-mechanics/ | all but ENG | `src/world/interaction/` |
| BLK-05 | Spec: fluids (how water spreads and stops) | spec writer | none | none | all | `specs/fluids.md` |
| BLK-06 | Fluids | implementer | BLK-05, BLK-03 | game-mechanics/ | all but ENG | `src/world/fluids/` |
| BLK-07 | Spec: falling blocks (when a block falls, where it lands, what happens to what it lands on) | spec writer | none | none | all | `specs/falling-blocks.md` |
| BLK-08 | Falling blocks | implementer | BLK-07, BLK-03 | game-mechanics/ | all but ENG | `src/world/falling/` |

## 13. WLD: world generation and terrain

Deterministic terrain from the seed (rule 27): landforms, caves, biomes, then which blocks, ores and plants go where, and chunk loading around the player. Needs BLK-02. Block placement needs SPC-02; biome contents need SPC-09. Goal states: `specification/WORLD.md`, `specification/BIOMES.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| WLD-01 | Spec: landforms, caves, biomes and sea level | spec writer | none | none | all | `specs/world-generation.md` |
| WLD-02 | Named seeded generator and base terrain | implementer | WLD-01, BLK-02 | none | all but ENG | `src/worldgen/` |
| WLD-03 | Caves and biomes | implementer | WLD-02 | none | all but ENG | `src/worldgen/` |
| WLD-04 | Surface blocks, ores, trees and plants per biome | implementer | WLD-03, BLK-03, SPC-09 | game-mechanics/ | all but ENG | `src/worldgen/features/`, `data/worldgen/` |
| WLD-05 | Generate and unload chunks around players | implementer | WLD-02 | none | all but ENG | `src/world/streaming/` |
| WLD-06 | Spec: weather per biome (rain, snow, what the player sees and what it changes) | spec writer | none | none | all | `specs/weather.md` |
| WLD-07 | Weather per biome | implementer | WLD-06, WLD-03, REN-04, SPC-09 | game-mechanics/ | all but ENG | `src/world/weather/` |
| WLD-08 | Biome creatures: which creatures appear in which biome, from game spec data | implementer | WLD-03, MOB-03, SPC-09 | game-mechanics/ | all but ENG | `data/worldgen/`, `src/mobs/spawning/` |

## 14. REN: world rendering

Chunk meshes, block textures through the lookup, crisp pixel sampling, light, sky and the day-night cycle. Not in the requested list, but the goals need a visible world. Needs BLK-02, PAK-02 and TEX textures. Goal states: `specification/GRAPHICS.md`; day and night in `specification/WORLD.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| REN-01 | Chunk meshes with block textures from the lookup, nearest-neighbour sampling | implementer | BLK-02, PAK-02, TEX-02 | none | all but ENG | `src/render/` |
| REN-02 | Spec: light (sky light, block light) and the day-night cycle | spec writer | none | none | all | `specs/light.md` |
| REN-03 | Light | implementer | REN-01, REN-02 | none | all but ENG | `src/render/light/` |
| REN-04 | Sky and day-night cycle | implementer | REN-03, TEX-04 | none | all but ENG | `src/render/sky/` |
| REN-05 | Render distance and video settings | implementer | REN-01, ENG-04 | none | all but ENG | `src/render/settings/` |
| REN-06 | Spec: graphics presets and settings, the low-end reference machine and the optional ray-traced tier (original) | spec writer | none | none | all | `specs/graphics-settings.md` |
| REN-07 | Graphics presets and settings; lowest preset playable on integrated graphics, highest uses a top-end card | implementer | REN-05, REN-06, REN-03 | none | all but ENG | `src/render/settings/` |
| REN-08 | Optional ray-traced top tier, only on hardware that supports it (lowest priority of the graphics goal) | implementer | REN-07 | none | all but ENG | `src/render/raytrace/` |

## 15. SAV: saving and loading worlds

The save format, world and player saves, versioning, and rejecting damaged saves without crashing (rule 28). Needs BLK-02; player saves need INV-03. Goal states: `specification/WORLD.md` (Saves).

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| SAV-01 | State the save format choice in `## This repository` (operator approves, rule 24) | implementer | ENG-01 | none | all but ENG, NET | `AGENTS.md` (`## This repository`) |
| SAV-02 | Save and load chunks and world settings on desktop | implementer | SAV-01, BLK-02 | none | all but ENG | `src/save/` |
| SAV-04 | Save versions; damaged saves are rejected with a message | implementer | SAV-02, TST-02 | none | all but ENG | `src/save/`, `tests/malformed/save/` |
| SAV-05 | Save and load player data (position, inventory) | implementer | SAV-02, INV-03 | game-mechanics/ | all but ENG | `src/save/player/` |

## 16. PLR: player controls and movement

Movement, collision with blocks, the camera, block targeting, rebindable keys, game modes, health regeneration and hunger. Needs BLK-02, ENG-04 and I18N-01 (key names). Game modes, health and hunger need SPC-06. Goal states: `specification/GAME-MODES.md`, `specification/PLAYER.md`, `specification/DIFFICULTY.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| PLR-01 | Spec: movement (walk, sprint, jump, fall, swim, player size, reach) | spec writer | none | none | all | `specs/movement.md` |
| PLR-02 | Rebindable keys, key names through translation keys | implementer | ENG-04, I18N-01 | none | all but ENG | `src/input/` |
| PLR-03 | Movement and collision with blocks | implementer | PLR-01, BLK-02 | none | all but ENG | `src/player/` |
| PLR-04 | First-person camera and block targeting | implementer | PLR-03 | none | all but ENG | `src/player/camera/` |
| PLR-05 | Game modes | implementer | PLR-03, SPC-06 | game-mechanics/ | all but ENG | `src/player/modes/` |
| PLR-06 | Spec: creative mode (flight, unlimited inventory) and the default game mode per world | spec writer | none | none | all | `specs/game-modes.md` |
| PLR-07 | Creative flight and unlimited inventory | implementer | PLR-05, PLR-06, INV-03 | game-mechanics/ | all but ENG | `src/player/modes/` |
| PLR-08 | Spec: hunger, eating, health regeneration, death and return to the world | spec writer | none | none | all | `specs/hunger.md` |
| PLR-09 | Hunger, eating, health regeneration, death and return | implementer | PLR-08, MOB-05, INV-03, INV-05, SPC-06 | game-mechanics/ | all but ENG | `src/player/needs/` |
| PLR-10 | Health regeneration and hunger follow the world difficulty | implementer | PLR-09, ADM-04, SPC-08 | game-mechanics/ | all but ENG | `src/player/needs/` |

## 17. AUD: music and sound playback

Plays sounds and music through the lookup, so music packs can replace them, with volume settings. Needs PAK-02, ENG-04 and sounds from SND.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| AUD-01 | Sound and music playback through the lookup, with volume groups | implementer | PAK-02, ENG-04 | none | all but ENG | `src/audio/` |
| AUD-02 | Positional sounds for steps, breaking and placing | implementer | AUD-01, PLR-03, SND-03 | none | all but ENG | `src/audio/` |
| AUD-03 | Music player for the menu and the world | implementer | AUD-01, SND-05 | none | all but ENG | `src/audio/music/` |

## 18. UI: user interface

Menus, settings, the HUD, inventory and crafting screens, chat, the pack screen and the join screen. Layouts are our own (rule 19). Needs ICO art and font, I18N-01 and PAK-02. HUD and inventory screens need SPC-06, INV-03 and REC-03.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| UI-01 | Spec: screens and how they connect (reference; the layouts are our own) | spec writer | none | none | all | `specs/ui.md` |
| UI-02 | UI widgets from ICO art, text in Inter in the sizes and weights of the game spec, translated text | implementer | ICO-01, ICO-04, I18N-02, PAK-02 | none | all but ENG | `src/ui/widgets/` |
| UI-03 | Main menu, world list, new world and settings screens | implementer | UI-01, UI-02, ENG-04 | none | all but ENG | `src/ui/menus/` |
| UI-04 | Chat and command input | implementer | UI-02, ENG-03 | none | all but ENG | `src/ui/chat/` |
| UI-05 | Pack screen: choose packs, order them, see the problem report | implementer | UI-03, PAK-04, PAK-05 | none | all but ENG | `src/ui/packs/` |
| UI-06 | Join screen: connect to a server by address (replaced: #1239) | implementer | UI-03, NET-03 | none | all but ENG | `src/ui/join/` |
| UI-07 | HUD: crosshair, hotbar, player stats | implementer | UI-02, INV-03, ICO-05 | game-mechanics/ | all but ENG | `src/ui/hud/` |
| UI-08 | Inventory and crafting screens | implementer | UI-02, REC-03, ICO-06 | game-mechanics/ | all but ENG | `src/ui/inventory/` |

## 19. NET: multiplayer protocol and server authority

Multiplayer, the dedicated server, local network play and admin commands are tracked in the issues #1229 to #1243, which replace the NET, SRV, LAN, ADM and UI-06 items below. The ids stay, as other items name them.

The network model, messages with checked size, type and rate, joining, world and player sync, and server checks of every request (`specification/MULTIPLAYER.md`). Needs ENG-01; authority needs BLK-04, INV-03 and REC-03. Goal states: `specification/MULTIPLAYER.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| NET-01 | State the network model in `## This repository` (operator approves, rule 24) (replaced: done (`TOOLS.md`, Networking)) | implementer | ENG-01 | none | all but ENG, SAV | `AGENTS.md` (`## This repository`) |
| NET-02 | Messages with checked size, type and rate (replaced: #1233) | implementer | NET-01, TST-02 | none | all but ENG | `src/net/protocol/`, `tests/malformed/net/` |
| NET-03 | Connect, version check and join (replaced: #1234) | implementer | NET-02 | none | all but ENG | `src/net/session/` |
| NET-04 | Sync chunks and players; no pack data in the protocol (replaced: #1235) | implementer | NET-03, WLD-05 | none | all but ENG | `src/net/sync/` |
| NET-05 | Server checks every block, inventory and crafting request (replaced: #1236) | implementer | NET-04, BLK-04, INV-03, REC-03 | game-mechanics/ | all but ENG | `src/net/authority/` |
| NET-06 | Sync creatures (replaced: #1237) | implementer | NET-04, MOB-04 | game-mechanics/ | all but ENG | `src/net/sync/mobs/` |
| NET-07 | Test: two clients with different packs play in one world (replaced: #1235, #1238) | implementer | NET-04, PAK-06 | none | all | `tests/net/` |

## 20. SRV: dedicated server

The headless server build, its configuration (world name, seed, player limit, port), data directory, container image and the self-hosting guide (a root file, rule 47). Needs ENG-02, NET-03 and SAV-02. Game rules in the config come from ADM-01. Goal states: `specification/RELEASES.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| SRV-01 | Headless server build: no window, no audio, no assets (replaced: #1229, #1240) | implementer | ENG-02, NET-03 | none | all but ENG | `server/` |
| SRV-02 | Server config: world name, seed, player limit, port, with checked input (replaced: #1240) | implementer | SRV-01, ENG-04 | none | all but ENG | `server/config/` |
| SRV-03 | Server data directory and world saving (replaced: #1240) | implementer | SRV-01, SAV-02 | none | all but ENG | `server/data/` |
| SRV-04 | Container image (replaced: #1240) | implementer | SRV-03 | none | all | `container/` |
| SRV-05 | Self-hosting guide: configuration, data location, ports, updating (replaced: #1240) | implementer | SRV-02, SRV-03, SRV-04 | none | all | `SERVER.md` |
| SRV-06 | Server release packages (replaced: #1240) | implementer | SRV-04, ENG-05 | none | all but ENG | `scripts/release/server/` |

## 21. SP: single-player

Starting, saving and quitting a world on one's own machine, from a chosen or random seed. Needs SAV-02, WLD-02, UI-03 and NET-03, so a single-player world runs the same way a LAN world does. Goal states: `specification/MULTIPLAYER.md`, `specification/WORLD.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| SP-01 | New world from a chosen or random seed; load from the world list | implementer | SAV-02, WLD-02, UI-03, NET-03 | none | all but ENG | `src/singleplayer/` |
| SP-02 | Pause, save and quit | implementer | SP-01 | none | all but ENG | `src/singleplayer/` |

## 22. LAN: open to the local network

A single-player world opened to the local network, played as a multiplayer world with the host's game as the server. Needs SP-01 and NET-05.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| LAN-01 | Spec: opening a world to the network, what the host and guests see (reference) (replaced: done (`specification/MULTIPLAYER.md`)) | spec writer | none | none | all | `specs/open-to-lan.md` |
| LAN-02 | Open a single-player world to the local network (replaced: #1239) | implementer | LAN-01, SP-01, NET-05 | game-mechanics/ | all but ENG | `src/lan/` |
| LAN-03 | Find worlds on the local network and list them on the join screen (replaced: #1239) | implementer | LAN-02, UI-06 | game-mechanics/ | all but ENG | `src/lan/discovery/` |

## 23. INV: items and inventory

The item registry from the game spec, the inventory and hotbar, stacking, dropping and picking up items. Behaviour specs can start now; the rest needs SPC-03. Goal states: `specification/ITEMS.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| INV-01 | Spec: inventory, hotbar, stacking and moving items | spec writer | none | none | all | `specs/inventory.md` |
| INV-02 | Load item definitions from game spec data | implementer | ENG-01, SPC-03 | game-mechanics/ | all but ENG | `data/items/`, `src/items/` |
| INV-03 | Inventory and hotbar through the command registry | implementer | INV-01, INV-02, ENG-03 | game-mechanics/ | all but ENG | `src/inventory/` |
| INV-04 | Dropped items and pickup | implementer | INV-03, BLK-04 | game-mechanics/ | all but ENG | `src/inventory/drops/` |
| INV-05 | Spec: tools (speed, suitable tool for a drop, wear), weapons and food (eating, effect on hunger) | spec writer | none | none | all | `specs/tools-and-food.md` |
| INV-06 | Tools, tool wear and weapons | implementer | INV-05, INV-03, BLK-04, MOB-05, SPC-03 | game-mechanics/ | all but ENG | `src/items/tools/` |

## 24. REC: crafting and recipes

Recipe data from the game spec, crafting, crafting stations, smelting and the recipe list. Behaviour specs can start now; the rest needs SPC-04 and INV-03. Goal states: `specification/RECIPES.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| REC-01 | Spec: crafting (grid, shaped and shapeless recipes, stations) | spec writer | none | none | all | `specs/crafting.md` |
| REC-02 | Load recipes from game spec data | implementer | INV-02, SPC-04 | game-mechanics/ | all but ENG | `data/recipes/`, `src/crafting/` |
| REC-03 | Crafting through the command registry | implementer | REC-01, REC-02, INV-03 | game-mechanics/ | all but ENG | `src/crafting/` |
| REC-04 | Crafting stations named in the game spec | implementer | REC-03, BLK-04 | game-mechanics/ | all but ENG | `src/crafting/stations/` |
| REC-05 | Spec: smelting (station, fuel, time) and the recipe list (when a recipe appears, filling the grid from it) | spec writer | none | none | all | `specs/smelting-and-recipe-list.md` |
| REC-06 | Smelting | implementer | REC-05, REC-04, SPC-04 | game-mechanics/ | all but ENG | `src/crafting/smelting/` |
| REC-07 | Recipe list: recipes appear once an input was held; fill the grid in one step | implementer | REC-05, REC-03, UI-08 | game-mechanics/ | all but ENG | `src/crafting/recipe_list/`, `src/ui/inventory/` |

## 25. MOB: creatures and mob behaviour

Spawning, movement on blocks, behaviour per creature, damage, health and death. Behaviour specs can start now; the rest needs SPC-05 and SPC-06, the models (MDL-04) and animations (ANI-04); spawning by difficulty needs SPC-08. Goal states: `specification/MOBS.md`, `specification/DIFFICULTY.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| MOB-01 | Spec: spawning, wandering, fleeing, attacking, despawning | spec writer | none | none | all | `specs/creatures.md` |
| MOB-02 | Spec: damage, health and death of players and creatures | spec writer | none | none | all | `specs/damage.md` |
| MOB-03 | Creature registry and spawning from game spec data | implementer | MOB-01, WLD-05, SPC-05 | game-mechanics/ | all but ENG | `data/creatures/`, `src/mobs/` |
| MOB-04 | Pathfinding and movement on blocks, behaviour per creature | implementer | MOB-03, PLR-03, ANI-03, ANI-04 | game-mechanics/ | all but ENG | `src/mobs/behaviour/` |
| MOB-05 | Damage, health and death | implementer | MOB-02, MOB-04, SPC-06 | game-mechanics/ | all but ENG | `src/combat/` |
| MOB-06 | Spec: difficulty levels and what each changes (hostile creatures, health regeneration, hunger) | spec writer | none | none | all | `specs/difficulty.md` |
| MOB-07 | Hostile creature spawning and damage follow the world difficulty; none on peaceful | implementer | MOB-03, MOB-05, ADM-04, SPC-08 | game-mechanics/ | all but ENG | `src/mobs/spawning/` |

## 26. ADM: admin commands and their game rule

The per-world game rule that allows or forbids admin commands, the server's permission check, and the commands themselves (give, teleport, time, game mode, spawn). The world difficulty is set here as well. Needs SPC-07, ENG-03, NET-05 and the systems each command changes; difficulty needs SPC-08. Goal states: `specification/ADMIN-COMMANDS.md`, `specification/DIFFICULTY.md`.

| ID | Title | Role | Depends on | Blocked by | Parallel with | Paths |
| --- | --- | --- | --- | --- | --- | --- |
| ADM-01 | Game rules from game spec data, set per world and in the server config (replaced: #1242) | implementer | SPC-07, SRV-02 | game-mechanics/ | all but ENG | `data/gamerules/`, `src/rules/` |
| ADM-02 | Admin-command rule and server-side permission check; the client never decides (replaced: #1242) | implementer | ADM-01, ENG-03, NET-05 | game-mechanics/ | all but ENG | `src/admin/` |
| ADM-03 | Commands: give, teleport, time, game mode, spawn (replaced: #1242) | implementer | ADM-02, INV-03, REN-04, PLR-05, MOB-03 | game-mechanics/ | all but ENG | `src/admin/commands/` |
| ADM-04 | World difficulty: chosen with a new world, set in the server config, changed by an admin command; the server decides (replaced: #1240, #1242) | implementer | ADM-02, MOB-06, SPC-08 | game-mechanics/ | all but ENG | `src/rules/difficulty/` |

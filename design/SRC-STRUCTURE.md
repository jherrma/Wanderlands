# Proposed structure for `src/`

Status: proposal, 2026-12-10. Nothing under `src/` was moved or changed. The measurements behind this proposal are in [dependency-report.md](dependency-report.md).

## What the proposal changes, in short

1. **One folder per game area**, named as the specs name the area: `blocks`, `items`, `world`, `player`, `creatures`, `fluids`, `menu` and so on. Every area the specification plans has its folder now, also when it holds only a plan.
2. **All game code moves into the library** (`lib.rs`). `main.rs` shrinks to one call. Today the library holds only `worldgen` and the binary holds the other 20 modules.
3. **`AppState` and `WINDOW_TITLE` leave `main.rs`.** This one cut removes all 9 cycles found.
4. **One list of plugins**, in `src/app.rs`. Each area exposes one plugin.
5. **`blocks.rs` is split.** It is imported by 12 modules, but mostly for things that are not blocks: tool types, the game mode and the id rules. Each goes to the area that owns it.
6. **Two seams for packs** are fixed now, so that asset packs and feature packs can be added later without moving code.

The work is three steps, each its own pull request (rule 38): move files, split files, add the registration seams. Only step 3 writes new code.

## The tree

`[plan]` marks a folder that holds only `mod.rs` with a doc comment: the area's spec files, its layer and what it may import. `[later]` marks a file that does not exist after the move and is named only to show where it will go.

```
src/
├── main.rs              The entry point. Calls `wanderlands::app::run()`. Nothing else.
├── lib.rs               The list of areas: one `pub mod` line each. Holds no items of its own.
├── app.rs               The window and THE plugin list: one line per area. The only file that names every area.
├── app_state.rs         `AppState` (main menu, in game) and `WINDOW_TITLE`.
├── ids.rs               The id rules: `BASE_NAMESPACE`, `is_valid_id`.
├── tick.rs              The game tick: `TICK` (0.05 s) and `TICKS_PER_SECOND`.
│
├── assets/              The one asset lookup (rule 48). Assets are asked for by logical name, never by path.
│   ├── mod.rs           `AssetLookupPlugin`.
│   ├── lookup.rs        `AssetSource`, `AssetLookup`, `AssetProblem`, decoding of textures and fonts.
│   ├── built_in.rs      `BuiltIn` and its tables. The only file that names files in `assets/`.
│   └── placeholder.rs   The placeholder texture.
├── biomes/              [plan] The MVP biomes and the tree types each grows.
├── blocks/              Block kinds: ids, states, properties, drops, breaking times.
│   ├── mod.rs           `BlocksPlugin` [later], and the modules below.
│   ├── def.rs           `BlockDef`, `break_time`, `drops`: the shape and rules shared by simple kinds.
│   ├── tree_type.rs     `TreeType`: the state shared by logs, planks, leaves, saplings and stairs.
│   ├── registry.rs      [later] The block kinds the running game knows. The registration point for blocks.
│   └── kinds/           One file per block kind or family of kinds.
│       ├── mod.rs       One `pub mod` line and one registration line per kind.
│       ├── ground.rs    Dirt, grass block, sand, gravel.
│       ├── stone.rs     Stone, cobblestone, the five ores.
│       ├── bedrock.rs   Bedrock.
│       ├── wood.rs      Logs and planks.
│       ├── leaves.rs    Leaves and their connection to a log.
│       ├── sapling.rs   Saplings and growing into a tree.
│       ├── plants.rs    Grass and high grass.
│       ├── stairs.rs    Wooden and stone stairs.
│       ├── fence.rs     Fence and fence gate.
│       ├── bed.rs       The bed.
│       ├── workbench.rs The workbench block.
│       └── furnace.rs   The furnace block and what it holds.
├── combat/              [plan] Hitting, the one damage rule for the player and creatures, wear, arrows.
├── commands/            [plan] The command registry (rule 30).
├── controls/            [plan] Keys, mouse buttons, the controller, changing the keys.
├── crafting/            [plan] Recipes, the crafting grids, smelting and fuel.
│   └── recipes.rs       [later] From pull request #345 (`src/recipes.rs`).
├── creatures/           [plan] Creature kinds, how they move, appear, vanish, breed, tame and attack.
│   └── kinds/           [later] One file per creature kind, with a registration line in its `mod.rs`.
├── day_night/           [plan] The time of day, the sun and the moon, sky light by time.
├── difficulty/          [plan] Peaceful, easy, medium, hard, and what each changes.
├── falling/             [plan] Sand and gravel that fall, land and stack.
├── farming/             [plan] Tilled dirt, crops, growth, bonemeal.
├── fire/                [plan] Fire: starting, spreading, going out, burning.
├── fishing/             [plan] The fishing rod, bites, the catch.
├── fluids/              [plan] Water and lava: spreading, meeting, buckets, swimming.
├── food/                [plan] Hunger, food values, eating, poisoning.
├── hud/                 What is drawn over the world while playing.
│   ├── mod.rs           `HudPlugin`.
│   ├── crosshair.rs     The crosshair.
│   └── block_highlight.rs  [later] From pull request #343 (`src/block_highlight.rs`).
├── inventory/           [plan] Slots, stacking, the hotbar, picking up and dropping.
├── items/               Item kinds, tools, stacks.
│   ├── mod.rs
│   ├── tools.rs         `ToolClass`, `Material`, `Tool`.
│   ├── stack.rs         `ItemStack`.
│   └── kinds/           [later] One file per item kind or family, with a registration line in its `mod.rs`.
├── light/               [plan] Light levels, block light, sky light, how light spreads.
├── menu/                The menus outside play.
│   ├── mod.rs           `MenuPlugin`.
│   └── main_menu.rs     The main menu.
├── modes/               Game modes.
│   ├── mod.rs           `GameMode`.
│   ├── survival.rs      [later] What survival mode sets.
│   └── creative.rs      [later] What creative mode sets.
├── multiplayer/         [plan] Joining a server, server authority, untrusted messages.
├── packs/               [plan] Asset packs and feature packs. The only area that reads a pack.
│   ├── asset_packs.rs   [later] An `AssetSource` for each active asset pack.
│   ├── feature_packs.rs [later] Reads a feature pack's data and registers its kinds.
│   └── manifest.rs      [later] Reads and checks a pack manifest.
├── player/              The player.
│   ├── mod.rs           `PlayerPlugin`: the systems of every file below.
│   ├── movement.rs      `Body`, `MoveInput`, `tick`, sizes and speeds: walking, falling, collision.
│   ├── input.rs         `move_input`: keys to `MoveInput`.
│   ├── view.rs          `look`, `eye_position`, the camera between ticks.
│   ├── cursor.rs        Holding and releasing the mouse pointer.
│   └── pointing.rs      What the player points at, and reach.
├── render/              Drawing the world.
│   ├── mod.rs           `RenderPlugin`.
│   └── flat_world.rs    The mesh of the flat test world.
├── save/                [plan] Saving and loading worlds; `last_saved_with`, `save_format`.
├── screens/             [plan] In-game screens: inventory, workbench, furnace, the in-game menu.
├── settings/            [plan] Settings and config files, read with checked input.
├── sound/               [plan] Sound effects and music, found through the asset lookup.
├── text/                Interface text.
│   ├── mod.rs
│   ├── font.rs          The interface font and whole-pixel text sizes.
│   └── translation.rs   [later] Translation keys with English as the fallback (rule 29).
├── world/               The world as data. No drawing.
│   ├── mod.rs
│   ├── block_world.rs   `BlockWorld`, chunks, world height, `CHUNK_WIDTH`.
│   ├── registry.rs      `BlockRegistry`, `BlockKind`, `AIR`: which id has which number in a world.
│   ├── flat.rs          `FlatWorld`, `ShownWorld`: the flat test world.
│   └── simulation.rs    `SimulationDistance`.
└── worldgen/            World generation from the seed.
    ├── mod.rs
    └── seed.rs          `WorldSeed`, `SeedStream`.
```

Conventions:

- A folder's entry file is `mod.rs`, as `worldgen/` has today, so that everything of an area is inside its folder.
- Top-level files (`ids.rs`, `tick.rs`, `app_state.rs`) are the small foundations that every area may import. They are files because each is one small thing.
- A `[plan]` folder is a `mod.rs` with only a doc comment. It compiles, costs nothing, and shows in `ls -R src` and in the generated documentation. See "Open questions" for the alternative.

### Where each spec file lives

| Spec | Folder |
|---|---|
| `specification/BLOCKS.md`, `game-mechanics/BLOCKS.md`, `BREAKING-TIMES.md`, `GLASS.md`, `OBSIDIAN.md` | `blocks/` |
| `specification/ITEMS.md`, `game-mechanics/MISC.md` (stacking) | `items/`, `inventory/` |
| `specification/RECIPES.md`, `game-mechanics/RECIPES.md`, `FURNACE.md` | `crafting/` |
| `specification/WORLD.md` (scale, chunks), `game-mechanics/WORLD.md` (height, chunks, simulation distance) | `world/` |
| `specification/WORLD.md` (seeds, terrain, caves, ravines, bedrock), `game-mechanics/WORLD.md` (ore, caves, flowers) | `worldgen/` |
| `specification/WORLD.md` (saves), `game-mechanics/SAVING.md` | `save/` |
| `specification/WORLD.md` (day and night), `game-mechanics/LIGHT.md` (sky light and time of day) | `day_night/` |
| `game-mechanics/LIGHT.md` (light, light sources), `specification/BLOCKS.md` (Light) | `light/` |
| `specification/BIOMES.md` | `biomes/` |
| `specification/PLAYER.md`, `game-mechanics/PLAYER.md` | `player/` |
| `specification/TOOLS-AND-WEAPONS.md`, `game-mechanics/TOOLS-AND-WEAPONS.md` | `items/tools.rs`, `combat/` |
| `specification/FLUIDS.md`, `game-mechanics/FLUIDS.md` | `fluids/` |
| `specification/FIRE.md`, `game-mechanics/FIRE.md` | `fire/` |
| `specification/FALLING-BLOCKS.md` | `falling/` |
| `specification/FOOD-AND-HUNGER.md`, `game-mechanics/FOOD.md` | `food/` |
| `game-mechanics/CROPS.md`, `specification/BLOCKS.md` (Plants: crops, tilled dirt) | `farming/` |
| `game-mechanics/FISHING.md` | `fishing/` |
| `specification/MOBS.md`, `game-mechanics/CREATURES.md` | `creatures/` |
| `specification/GAME-MODES.md` | `modes/` |
| `specification/DIFFICULTY.md` | `difficulty/` |
| `specification/MENUS.md` (main menu, submenus, world list, settings) | `menu/`, `settings/` |
| `specification/MENUS.md` (in-game menu), inventory, workbench and furnace screens | `screens/` |
| `specification/CONTROLS.md`, `game-mechanics/CONTROLLER.md` | `controls/` |
| `specification/CONTROLS.md` (block highlight and crosshair) | `hud/` |
| `specification/MULTIPLAYER.md` | `multiplayer/` |
| `game-mechanics/ART-STYLE.md`, `TOOLS.md` (assets, fonts, sound) | `assets/`, `render/`, `sound/`, `text/` |
| `proposals/PACKS.md`, `proposals/FEATURE-PACKS.md`, rules 48 and 49 | `packs/` |

## Which way dependencies point

An area may import only areas in a lower layer, and only those its row in the table below allows. The layers are not chosen by hand: they are computed from the table (an area's layer is one more than the highest layer it imports). The table has 38 areas and 199 allowed edges and was checked to have no cycle.

Bottom to top:

| Layer | Areas | What it is |
|---|---|---|
| 0 | `ids`, `tick`, `modes`, `difficulty`, `app_state`, `settings`, `commands`, `assets` | Foundations. They import nothing of the game. |
| 1 | `items`, `world`, `day_night`, `controls`, `text` | Data that knows only the foundations. |
| 2 | `blocks`, `inventory`, `combat`, `food` | Rules over items and the world. |
| 3 | `fluids`, `light`, `crafting`, `biomes` | Rules over blocks. |
| 4 | `player`, `falling`, `fire`, `farming`, `worldgen` | |
| 5 | `creatures`, `fishing`, `hud`, `screens` | |
| 6 | `save`, `packs`, `render`, `sound` | Storage, packs and what is drawn and heard. |
| 7 | `menu`, `multiplayer` | |
| 8 | `app` | The plugin list. Imports every area. |
| 9 | `main` | Imports `app` only. |

The same thing as four rules that are easy to remember:

1. **Rules and data are below wiring.** `ids`, `items`, `world`, `blocks` and the rule areas know nothing of drawing, sound, menus, saving or packs.
2. **`world` is below `blocks`.** The world stores numbered kinds and does not know what a kind is. Block rules read and change the world (a sapling grows into it). Drawing reads both, from `render/`.
3. **`items` is below `blocks`.** Blocks need the tool types for breaking times. Items refer to a block only by its id, never by a Rust path.
4. **`player` is below `creatures`.** A creature may chase the player. The player points at creatures through boxes it is handed (`pointing.rs` already works this way) and hits through `combat`.

### Allowed imports per area

| Area | May import |
|---|---|
| `ids`, `tick`, `modes`, `difficulty`, `app_state`, `settings`, `commands`, `assets` | nothing |
| `items` | `ids` |
| `world` | `ids` |
| `day_night` | `tick` |
| `controls` | `settings` |
| `text` | `assets`, `settings` |
| `blocks` | `ids`, `tick`, `modes`, `items`, `world` |
| `inventory` | `ids`, `items` |
| `combat` | `tick`, `modes`, `difficulty`, `items` |
| `food` | `ids`, `tick`, `modes`, `difficulty`, `items` |
| `fluids` | `ids`, `tick`, `world`, `blocks` |
| `light` | `world`, `blocks`, `day_night` |
| `crafting` | `ids`, `tick`, `items`, `blocks`, `inventory` |
| `biomes` | `ids`, `blocks` |
| `falling` | `tick`, `world`, `blocks`, `fluids` |
| `fire` | `tick`, `difficulty`, `world`, `blocks`, `fluids` |
| `farming` | `ids`, `tick`, `items`, `world`, `blocks`, `fluids` |
| `worldgen` | `ids`, `world`, `blocks`, `biomes` |
| `player` | `app_state`, `tick`, `modes`, `difficulty`, `commands`, `controls`, `world`, `blocks`, `fluids`, `light`, `day_night`, `items`, `inventory`, `combat`, `food` |
| `creatures` | `ids`, `tick`, `modes`, `difficulty`, `commands`, `world`, `blocks`, `fluids`, `light`, `day_night`, `biomes`, `items`, `combat`, `player` |
| `fishing` | `ids`, `tick`, `items`, `inventory`, `world`, `fluids`, `player` |
| `hud` | `app_state`, `assets`, `text`, `modes`, `world`, `inventory`, `food`, `player` |
| `screens` | `app_state`, `assets`, `text`, `controls`, `items`, `inventory`, `crafting`, `blocks`, `player` |
| `save` | `ids`, `modes`, `difficulty`, `commands`, `world`, `blocks`, `day_night`, `inventory`, `player`, `creatures` |
| `packs` | `ids`, `assets`, `items`, `blocks`, `crafting`, `food`, `creatures` |
| `render` | `app_state`, `settings`, `assets`, `world`, `blocks`, `light`, `day_night`, `fluids`, `fire`, `falling`, `player`, `creatures` |
| `sound` | `app_state`, `settings`, `assets`, `blocks`, `player`, `creatures` |
| `menu` | `app_state`, `assets`, `text`, `settings`, `controls`, `commands`, `modes`, `difficulty`, `worldgen`, `save`, `packs` |
| `multiplayer` | `ids`, `commands`, `world`, `blocks`, `inventory`, `player`, `creatures`, `save` |
| `app` | every area |
| `main` | `app` |

The rows of areas that hold code today were checked against the code: every import that today's code would have after the move is in its row. The rows of `[plan]` areas are a first design from the specs. They are upper bounds: an area that needs less imports less, and a row grows only by a reviewed change to the table.

Three rules that the table cannot express:

- No file imports an item from the crate root. `lib.rs` holds none. This is what keeps the cycle found today from coming back.
- Inside a folder, files may import each other, without a cycle. `kinds/` files import the folder's shared files (`def.rs`, `tree_type.rs`), not the other way round.
- A plugin is the only place in an area that names Bevy schedules, systems and resources. Rule files hold plain functions and types and may use Bevy's maths types.

### Test-only edges

Tests follow the same table, with two exceptions that exist today and stay:

| Edge | Why |
|---|---|
| `blocks` tests to `assets` | Five block files test that each texture they name is among the built-in assets. `assets` is a foundation, so the edge points down. |
| `blocks` tests to `worldgen::seed` | `sapling` and `plants` tests take a seed to make a draw. `seed.rs` imports nothing. See "Open questions": the seed may belong in a foundation file. |

One test moves to keep the table: `bed.rs` has one test that walks a player's body against a bed (`the_player_cannot_walk_through_or_step_over_a_bed`). It imports `player`, which is above `blocks`. It moves, unchanged, into the tests of `player/movement.rs`, which may import `blocks`.

## The cycles and their cuts

The report found one group of six modules and nine cycles. All nine pass through `main`:

| Cycle | Edge to cut | How |
|---|---|---|
| `main` → `crosshair` → `main` | `crosshair` → `main` | `AppState` moves to `app_state.rs`. |
| `main` → `menu` → `main` | `menu` → `main` | `AppState` and `WINDOW_TITLE` move to `app_state.rs`. |
| `main` → `player` → `main` | `player` → `main` | `AppState` moves. |
| `main` → `pointing` → `main` | `pointing` → `main` | `AppState` moves. |
| `main` → `world` → `main` | `world` → `main` | `AppState` moves. |
| `main` → `player` → `world` → `main` | `world` → `main` | Cut by the row above. |
| `main` → `pointing` → `player` → `main` | `player` → `main` | Cut above. |
| `main` → `pointing` → `world` → `main` | `world` → `main` | Cut above. |
| `main` → `pointing` → `player` → `world` → `main` | `world` → `main` | Cut above. |

So five edges are cut by one change: the two items that five modules need leave the file that holds the plugin list. After it, `app_state.rs` imports nothing and `app.rs` is imported by `main.rs` only.

The cut is made hard to undo in two ways. First, the game code is in the library and the plugin list is at the top of it; `main.rs` is the binary, and a library cannot import its binary. Second, `lib.rs` holds no items, so `use crate::Something` cannot compile.

Pull request #343 adds `block_highlight`, which imports `crate::AppState` as the others do. It joins the same group on `main` and is cut by the same change.

## One place for plugins

`src/app.rs` holds the window and a plugin group with one line per area:

- `assets::AssetLookupPlugin`
- `text::InterfaceFontPlugin`
- `menu::MenuPlugin` (adds the main menu)
- `render::RenderPlugin` (adds the flat world's drawing and its `ShownWorld`)
- `hud::HudPlugin` (adds the crosshair, later the block highlight)
- `player::PlayerPlugin` (adds movement, the view, the cursor and pointing)

An area's plugin adds the plugins of its files. Today's seven plugins become six areas because `PointingPlugin` is added by `PlayerPlugin`. No ordering between today's plugins is declared in the code, so the grouping changes no order that is defined today.

In step 1 the list is today's seven plugins, in today's order, only in a new file. The grouping into one plugin per area is step 2.

## Extending the game

| To add | Touch | Registration line |
|---|---|---|
| A block kind | one new file in `blocks/kinds/` | `blocks/kinds/mod.rs`: the `pub mod` line and one line in its registration function |
| An item kind | one new file in `items/kinds/` | `items/kinds/mod.rs`, the same way |
| A creature kind | one new file in `creatures/kinds/` | `creatures/kinds/mod.rs`, the same way |
| A recipe | one entry in `crafting/` | none: recipes are entries of one list |
| A game mode | one new file in `modes/` | `modes/mod.rs`: one variant of `GameMode` and one line that maps it to its file |
| A whole area | one new folder | `lib.rs`: one `pub mod` line; `app.rs`: one plugin line; one row in the table of allowed imports |

Three things are needed for this to be true. They are step 3 and are new code, not moves:

1. **A registration function per `kinds/` folder.** Today no block kind is registered anywhere: each kind is a `const` table with its own struct (`BedDef`, `FenceDef`, `StoneDef`), and `BlockRegistry` knows only air and stone. Step 3 adds `blocks/registry.rs` and makes `blocks/kinds/mod.rs` register every kind in it, one line per kind.
2. **Mode values in the mode's file.** Today a rule asks `if mode == GameMode::Creative` (breaking times) or matches on the mode (reach in `pointing.rs`). A new mode would need a change at each such place. Step 3 gives each mode one file that states what the mode sets (instant breaking, the two reaches, and later flight, damage and hunger), and rules read those values.
3. **A kind lives with the area that owns its rule.** `blocks/kinds/` holds the kinds that are only blocks. Water and lava are registered by `fluids/`, fire by `fire/`, crops and tilled dirt by `farming/`, through the same registry. So adding a fluid touches `fluids/` only. This is the same path a feature pack takes.

## Packs

Asset packs and feature packs are not written yet (`proposals/PACKS.md`, `proposals/FEATURE-PACKS.md`; rules 48 and 49). The tree has two seams so that they can be added without moving code. The boundary is the `packs/` folder: it is the only area that reads a pack, and it reaches the rest of the game only through the two seams.

### Seam 1: assets, for asset packs

This seam exists today. `AssetSource` is a trait in `src/assets.rs`; `AssetLookup::new(sources)` asks the given sources in order and the built-in assets last. Every area asks for an asset by its logical name (`wanderlands:block/grass_block`) and never by a file.

- Later, `packs/asset_packs.rs` implements `AssetSource` for an asset pack, and `app.rs` hands the active packs to the lookup in priority order.
- `assets/` never imports `packs/`. It knows the trait, not who implements it.
- Sounds, music, models, icons and translation files go through the same lookup as textures and fonts do today, each as a new kind in the logical name. So `sound/`, `render/` and `text/` need no change when packs arrive.
- `tests/no_built_in_asset_paths.rs` keeps this true: no file but the built-in table may name an asset file.

### Seam 2: registries, for feature packs

A feature pack adds block kinds, item kinds, recipes and creatures as data, under its own namespace (rule 49). It plugs in at the same point as a built-in kind: the registry of the area.

- Each area that has kinds owns one registry with one way to add a definition: `blocks/registry.rs`, and the same in `items/`, `crafting/`, `creatures/` and `food/`. The world's `BlockRegistry` (`world/registry.rs`), which gives each id a number, exists today and already works at run time and returns an error for a bad or repeated id.
- The base game registers its kinds through that call, from the `kinds/mod.rs` of each area, with the namespace `wanderlands`.
- Later, `packs/feature_packs.rs` reads a pack's data and makes the same calls with the pack's namespace, after the base game and before a world opens. The registry checks the id (`ids.rs`) and refuses a repeated id or the namespace `wanderlands` from a pack, and returns an error that names the pack (rules 28 and 35).
- A definition that goes into a registry is plain data, because a pack holds no code. A kind that needs behaviour picks it by name from the behaviours the base game ships. The shape of that data is not designed here; see "Open questions".

### Modules that never know about packs

Only `packs/`, `menu/` (the screen where the player chooses packs) and `app.rs` may import `packs/`. In the table of allowed imports no other area has `packs` in its row; the check confirms it.

In particular:

- `worldgen/` never imports `packs/` and uses only the base game's kinds, so the same seed gives the same world with or without feature packs (`proposals/FEATURE-PACKS.md`).
- `save/` never imports `packs/`. It stores full ids and keeps an id it does not know (`AGENTS.md`, Block and item ids). The list of feature packs a world uses is handed to it as plain ids by `menu/`.
- `multiplayer/` never imports `packs/`. What a server states about its packs is handed to it as data.
- `assets/` and every rule area (`blocks`, `items`, `crafting`, `creatures`, `fluids`, `fire`, `farming`, `food`, `player` and the rest) see only their registry and the asset lookup. They cannot tell a built-in kind from a pack's kind except by its namespace.

## The plan for moving code

Start only when pull requests #343, #345, #346, #347 and the work on #47 are merged, or agree with their authors that they rebase. Each step is one pull request. Steps 1 and 2 change no behaviour.

### Step 1: move whole files, cut the cycles

Files are moved with `git mv` so that history follows them. The only code that is taken apart is `main.rs`.

| Current path | New path | What changes |
|---|---|---|
| `src/main.rs` | `src/main.rs` | Keeps only `fn main`, which calls `wanderlands::app::run()`. The 20 `mod` lines move to `lib.rs` as `pub mod` lines for the areas. |
| `src/main.rs` (`AppState`, `WINDOW_TITLE`) | `src/app_state.rs` | New file. The test `the_game_starts_on_the_main_menu` moves with it. |
| `src/main.rs` (window, plugin list) | `src/app.rs` | New file. `primary_window` and the test `the_window_is_titled_wanderlands` move with it. Imports `crate::app_state::{AppState, WINDOW_TITLE}`. |
| `src/lib.rs` | `src/lib.rs` | Gains the `pub mod` lines. |
| `src/assets.rs` | `src/assets/mod.rs` | No `use` change. `tests/no_built_in_asset_paths.rs`: `LOOKUP` becomes `"assets/mod.rs"`. |
| `src/fonts.rs` | `src/text/font.rs` | Importers: `crate::fonts::` becomes `crate::text::font::` (`menu`, `crosshair` tests, `app.rs`). New `src/text/mod.rs`. |
| `src/menu.rs` | `src/menu/main_menu.rs` | `use crate::{AppState, WINDOW_TITLE, fonts::interface_text}` becomes `use crate::app_state::{AppState, WINDOW_TITLE}` and `use crate::text::font::interface_text`. New `src/menu/mod.rs`. |
| `src/crosshair.rs` | `src/hud/crosshair.rs` | `crate::AppState` becomes `crate::app_state::AppState`. New `src/hud/mod.rs`. |
| `src/player.rs` | `src/player/mod.rs` | `crate::AppState` becomes `crate::app_state::AppState`; `crate::world::ShownWorld` becomes `crate::world::flat::ShownWorld`. |
| `src/pointing.rs` | `src/player/pointing.rs` | `crate::AppState` and `crate::world::ShownWorld` as above. `crate::player::{Body, EYE_HEIGHT}` and `crate::blocks::GameMode` stay. |
| `src/world.rs` | `src/world/flat.rs` | `use crate::{AppState, assets::AssetLookup}` becomes `use crate::app_state::AppState` and `use crate::assets::AssetLookup`. New `src/world/mod.rs`. |
| `src/block_world.rs` | `src/world/block_world.rs` | Importers: `crate::block_world::` becomes `crate::world::block_world::` (`sapling`, `plants` tests). |
| `src/blocks.rs` | `src/blocks/mod.rs` | No `use` change: `crate::blocks::` stays valid for its 12 importers. Gains `pub mod kinds;`. |
| `src/stone.rs` | `src/blocks/kinds/stone.rs` | Importer: `crate::stone::STONE_BLOCKS` becomes `crate::blocks::kinds::stone::STONE_BLOCKS` (`furnace` tests). |
| `src/wood.rs` | `src/blocks/kinds/wood.rs` | Importers: `crate::wood::` becomes `crate::blocks::kinds::wood::` (`leaves`, `sapling`, `stairs`; `recipes` once #345 is merged). |
| `src/leaves.rs` | `src/blocks/kinds/leaves.rs` | Importer: `crate::leaves::ID` becomes `crate::blocks::kinds::leaves::ID` (`sapling` tests). |
| `src/sapling.rs` | `src/blocks/kinds/sapling.rs` | Tests: `wanderlands::worldgen::WorldSeed` becomes `crate::worldgen::WorldSeed`. |
| `src/plants.rs` | `src/blocks/kinds/plants.rs` | Tests: `wanderlands::worldgen::WorldSeed` becomes `crate::worldgen::WorldSeed`. |
| `src/bedrock.rs` | `src/blocks/kinds/bedrock.rs` | None. |
| `src/bed.rs` | `src/blocks/kinds/bed.rs` | None. |
| `src/fence.rs` | `src/blocks/kinds/fence.rs` | None. |
| `src/stairs.rs` | `src/blocks/kinds/stairs.rs` | Only the `wood` path above. |
| `src/furnace.rs` | `src/blocks/kinds/furnace.rs` | Only the `stone` path above. |
| `src/workbench.rs` | `src/blocks/kinds/workbench.rs` | None. |
| `src/worldgen/mod.rs`, `src/worldgen/seed.rs` | unchanged | None. |
| `src/block_highlight.rs` (from #343) | `src/hud/block_highlight.rs` | `crate::AppState` and `crate::world::ShownWorld` as above. |
| `src/recipes.rs` (from #345) | `src/crafting/recipes.rs` | `crate::wood::` becomes `crate::blocks::kinds::wood::`. |
| none | `mod.rs` in each `[plan]` folder | New files with a doc comment only. |

Counts: 20 files move (every module of the binary). `main.rs` is taken apart into three files. `lib.rs` and the two `worldgen` files stay. With the two files of the open pull requests, 22 move.

Also in step 1, outside `src/`:

| File | Change |
|---|---|
| `scripts/test-web.sh` | `cargo test ... --bins` becomes `--lib --bins`. Without this the web run would lose 274 tests, because they move from the binary to the library. With it the web run gains the 12 `seed` tests that it does not run today. |
| `tests/no_built_in_asset_paths.rs` | `LOOKUP` names the new path. The check itself is unchanged. |
| `tests/world_making_reads_no_clock.rs` | No change; `src/worldgen/` stays. |
| `AGENTS.md`, `## This repository` | The paths `src/assets.rs`, `src/fonts.rs` and `src/player.rs`, and the sentence on the entry point. This needs the operator's approval (rule 2). |
| `WORK.md`, Paths column | See "Open questions". |
| Module doc comments | Mentions such as "beside the tables of `blocks`, `stone` and `wood`" name the new places. |

Other effects of step 1:

- Visibility: the modules become `pub mod` in the library. Items that other modules use are `pub` already. The items of `main.rs` that move (`primary_window`) stay private to `app.rs`.
- The 14 `#![allow(dead_code)]` lines are no longer needed, because a public item of a library is not dead code. Removing them can be its own small change.
- After step 1, `world/flat.rs` still imports `assets` and `app_state`, which the table does not allow for `world`. Step 2 removes both.

### Step 2: split files, remove copies

Each row moves items between files. No function body changes.

| From (after step 1) | Items | To | `use` paths that change |
|---|---|---|---|
| `blocks/mod.rs` | `ToolClass`, `Material`, `Tool` | `items/tools.rs` | `crate::blocks::{Tool, ToolClass, Material}` becomes `crate::items::tools::{...}` in 10 `kinds/` files (all but `bedrock.rs`) |
| `blocks/mod.rs` | `GameMode` | `modes/mod.rs` | `crate::blocks::GameMode` becomes `crate::modes::GameMode` in 8 `kinds/` files, the tests of `kinds/workbench.rs`, and `player/pointing.rs` |
| `blocks/mod.rs` | `BASE_NAMESPACE`, `is_valid_id` | `ids.rs` | `crate::blocks::{BASE_NAMESPACE, is_valid_id}` becomes `crate::ids::{...}` in `world/registry.rs` and the tests of the `kinds/` files |
| `blocks/mod.rs` | `BlockDef`, `break_time`, `drops` | `blocks/def.rs` | `kinds/workbench.rs` |
| `blocks/mod.rs` | `BLOCKS`, `block` | `blocks/kinds/ground.rs` | tests of `kinds/stone.rs` and `kinds/furnace.rs` |
| `blocks/kinds/wood.rs` | `TreeType` | `blocks/tree_type.rs` | `kinds/leaves.rs`, `kinds/sapling.rs`, `kinds/stairs.rs`, `kinds/wood.rs`, `crafting/recipes.rs` |
| `blocks/kinds/furnace.rs` | `ItemStack` | `items/stack.rs` | `kinds/furnace.rs` |
| `blocks/kinds/furnace.rs` | `SimulationDistance`, `chunk_of` | `world/simulation.rs` | `kinds/furnace.rs` |
| `world/block_world.rs` | `BlockKind`, `AIR`, `AIR_ID`, `STONE_ID`, `BlockRegistry`, `RegistryError` | `world/registry.rs` | `kinds/sapling.rs`, tests of `kinds/plants.rs` |
| `world/flat.rs` | `FlatWorldPlugin`, `spawn_flat_world`, `block_mesh`, the face tables | `render/flat_world.rs` | `app.rs` |
| `player/mod.rs` | `Body`, `MoveInput`, `tick`, sizes and speeds, `move_along`, `walk_step`, `within_footing` | `player/movement.rs` | `player/pointing.rs`; `hud/block_highlight.rs` |
| `player/mod.rs` | `move_input` | `player/input.rs` | none outside `player/` |
| `player/mod.rs` | `look`, `eye_position`, `camera_transform`, `MOUSE_TURN_PER_PIXEL` | `player/view.rs` | none outside `player/` |
| `player/mod.rs` | the three cursor systems | `player/cursor.rs` | none outside `player/` |
| `assets/mod.rs` | `AssetSource`, `AssetLookup`, `AssetProblem`, decoding | `assets/lookup.rs` | `text/font.rs`, `render/flat_world.rs`, block tests |
| `assets/mod.rs` | `BuiltIn`, `BUILT_IN`, `BUILT_IN_FONTS` | `assets/built_in.rs` | block tests; `tests/no_built_in_asset_paths.rs`: `LOOKUP` becomes `"assets/built_in.rs"` |
| `assets/mod.rs` | the placeholder texture | `assets/placeholder.rs` | none outside `assets/` |
| `blocks/kinds/bed.rs` | the one test that walks a body | tests of `player/movement.rs` | imports `crate::blocks::kinds::bed` |

Copies removed in step 2:

| Copy | Kept in | Removed from |
|---|---|---|
| `TICK` (50 ms), 6 copies | `tick.rs` | `blocks`, `furnace`, `leaves`, `stairs`, `stone`, `wood` |
| `TICKS_PER_SECOND` | `tick.rs` | `player` |
| `CHUNK_WIDTH`, 3 copies | `world/block_world.rs` | `furnace`, `world` (the flat world) |
| `"wanderlands:air"`, 2 copies | `world/registry.rs` | `plants` |

Also in step 2: each area gets its one plugin (`MenuPlugin`, `HudPlugin`, `RenderPlugin`; `PlayerPlugin` adds `PointingPlugin`), and `app.rs` lists those.

Tests move with the code they test. A test file is never split in a way that changes a test body.

### Step 3: the registration seams

New code, behaviour unchanged for the player. Each part is its own issue and pull request:

1. `blocks/registry.rs` and the registration function in `blocks/kinds/mod.rs`.
2. The values of each mode in `modes/survival.rs` and `modes/creative.rs`.
3. A test, `tests/modules_depend_one_way.rs`, that reads the `use crate::` lines of `src/`, as the script of the report does, and fails when an import is not in the table of allowed imports, when a file imports from the crate root, or when the files form a cycle. It is written like the two source-reading tests that exist.

### Tests that must still pass

Nothing was run for this proposal, because no code changed. The counts below are `#[test]` attributes counted in the source on `main`, not results of a run.

| File today | Tests | Where they are after step 2 |
|---|---|---|
| `src/main.rs` | 2 | `app_state.rs` (1), `app.rs` (1) |
| `src/assets.rs` | 17 | `assets/lookup.rs`, `assets/built_in.rs`, `assets/placeholder.rs` |
| `src/fonts.rs` | 3 | `text/font.rs` |
| `src/menu.rs` | 5 | `menu/main_menu.rs` |
| `src/crosshair.rs` | 6 | `hud/crosshair.rs` |
| `src/player.rs` | 35 | `player/movement.rs`, `player/input.rs`, `player/view.rs`, `player/mod.rs` |
| `src/pointing.rs` | 15 | `player/pointing.rs` |
| `src/world.rs` | 5 | `world/flat.rs` (4), `render/flat_world.rs` (1, the face textures) |
| `src/block_world.rs` | 12 | `world/block_world.rs`, `world/registry.rs` |
| `src/blocks.rs` | 16 | `blocks/def.rs`, `blocks/kinds/ground.rs`, `ids.rs` |
| `src/stone.rs` | 17 | `blocks/kinds/stone.rs` |
| `src/wood.rs` | 16 | `blocks/kinds/wood.rs`, `blocks/tree_type.rs` |
| `src/leaves.rs` | 20 | `blocks/kinds/leaves.rs` |
| `src/sapling.rs` | 16 | `blocks/kinds/sapling.rs` |
| `src/plants.rs` | 14 | `blocks/kinds/plants.rs` |
| `src/stairs.rs` | 18 | `blocks/kinds/stairs.rs` |
| `src/fence.rs` | 15 | `blocks/kinds/fence.rs` |
| `src/bed.rs` | 11 | `blocks/kinds/bed.rs` (10), `player/movement.rs` (1) |
| `src/bedrock.rs` | 4 | `blocks/kinds/bedrock.rs` |
| `src/workbench.rs` | 9 | `blocks/kinds/workbench.rs` |
| `src/furnace.rs` | 18 | `blocks/kinds/furnace.rs`, `items/stack.rs`, `world/simulation.rs` |
| `src/worldgen/seed.rs` | 12 | unchanged |
| `tests/no_built_in_asset_paths.rs` | 1 | unchanged but for `LOOKUP` |
| `tests/fonts_ship_with_their_licence.rs` | 2 | unchanged |
| `tests/world_making_reads_no_clock.rs` | 3 | unchanged |
| **Total** | **292** | 286 in `src/`, 6 in `tests/` |

How to prove that no test was lost (rule 41): before and after each step, list the test names with `cargo test -- --list`, drop the module path from each name, sort, and compare. The two lists must be equal. The same comparison is made for the web run of `scripts/test-web.sh`, where the list may only grow (by the 12 `seed` tests).

The checks of `AGENTS.md` all apply to each step: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `scripts/test-web.sh`, `cargo deny check licenses`, the native build and the web build. The replay test in `player` that compares a final position to the bit is the one that shows that movement did not change.

## Open questions

Questions for the operator. None is answered here.

1. **Library or binary.** The proposal moves all game code into the library, which changes the sentence on the entry point in `AGENTS.md` and the web test command. The alternative keeps the code in the binary and gives up the hard guarantee against the cycle, the calls from `tests/`, and the removal of the `dead_code` lines. Which is wanted? And when the server is added: one crate, or a workspace where `render`, `sound`, `hud`, `screens`, `menu` and `controls` are client only?
2. **Folder names against `WORK.md`.** The Paths column of `WORK.md` plans other names: `src/mobs/`, `src/ui/hud/`, `src/ui/menus/`, `src/world/blocks/`, `src/world/fluids/`, `src/packs/` for the asset lookup, `src/config/`, `src/input/`, `src/audio/`, `src/i18n/`, `src/net/`, `src/rules/difficulty/`. This proposal follows the brief (game areas at the top, `creatures`, `menu`, `fluids`). `WORK.md` says the layout is set by ENG-01. Which names win, and is `WORK.md` then updated?
3. **`creatures` or `mobs`.** The spec file is `specification/MOBS.md`, its title is "Creatures" and `game-mechanics/CREATURES.md` uses that word. The proposal uses `creatures/`.
4. **Areas that are only proposals.** Weather, armour, accounts, admin commands, statistics, local network play, the dedicated server and further languages are in `proposals/`, and `proposals/README.md` says no code depends on a proposal. They have no folder here. Packs have one, because the brief asks for it. Should the others get a `[plan]` folder too?
5. **Where the seed lives.** `SeedStream` is used for draws outside world generation (sapling and plant tests today, later growth, drops and creatures). It sits in `worldgen/`, which will later import `blocks`, so block code that needs a draw would import upward. Moving it to a foundation file is cleaner, but `tests/world_making_reads_no_clock.rs` scans only `src/worldgen/`, so the test would have to scan the new file too. That is a change to a test, which the operator should decide.
6. **Block definitions as data.** `AGENTS.md` names `data/` for gameplay data and `WORK.md` (BLK-03) plans to load block definitions from it. How much of `blocks/kinds/*.rs` then stays code, what a definition looks like as data, and how a pack's kind picks behaviour are not decided, and the pack proposals are not approved. Step 3 fixes only where registration happens, not the shape of what is registered.
7. **Kinds of rule areas.** The proposal lets `fluids/`, `fire/` and `farming/` register their own block kinds. The furnace and the workbench stay in `blocks/kinds/` and their recipes go to `crafting/`. Is that the split the operator wants, or should every block kind be found in `blocks/kinds/`?
8. **Farming.** `proposals/FEATURE-PACKS.md` leaves open whether a farming pack takes the crop and soil ideas. `farming/` here holds only the MVP crops (potatoes, carrots, wheat, tilled dirt, bonemeal).
9. **Movement shared with creatures.** `specification/MOBS.md` says how creatures move, and the collision code is in `player`. When creatures arrive, the shared part needs a home below both. It is not chosen here, because no creature code exists to measure.
10. **The form of a plan folder.** The proposal uses a `mod.rs` with a doc comment. A Markdown file per folder is the alternative, but then the folder is not a Rust module and rule 47 on documentation directories may apply. The `design/` directory of this proposal is itself not named in `AGENTS.md`, `## This repository`.
11. **The table of allowed imports for `[plan]` areas** is a first design from the specs, not a measurement. Each row should be reviewed when its area gets its first code.

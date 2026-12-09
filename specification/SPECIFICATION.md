# Wanderlands specification

This directory states what Wanderlands and its releases must be, as goal states. This file is the entry point. It says what each file covers and in which order to read them.

## What the files contain

- Every file states goal states only: what the player can observe, what must always be true, and what the server decides.
- No file says how the game is built. Technical choices and the rules for building the game are in `AGENTS.md` and `TOOLS.md`.
- No file holds game data such as lists of blocks, items, recipes or creatures, or numbers such as durations, amounts and chances. Data and numbers belong in the game spec, `GAME-SPEC.md`, which the operator writes.
- Detailed behaviour specs for single features are in `specs/`. They must agree with the goal states here.
- Every file ends with a `Sources` section. Open questions are listed in an `Open questions` section just before it.

## Reading order

Read the files in this order. Each file builds on the ones before it.

1. `PRODUCT.md`: what Wanderlands is, the originality goal, the Meowlands inspiration, the language goal and the licence goal.
2. `ORIGINALITY.md`: our own art, sound, names and text; how names are chosen; what Meowlands may contribute.
3. `PLATFORMS.md`: the four platforms, and the same world playing the same on each.
4. `RELEASES.md`: a client and a self-hostable server in every release, and what a server operator can set.
5. `WORLD.md`: seeds, the same world from the same seed, new worlds, saves, and day and night.
6. `BIOMES.md`: regions of the world with their own terrain, plants, weather, creatures and resources.
7. `BLOCKS.md`: what blocks are and the properties a block can have.
8. `ITEMS.md`: what items are for, stacking, tools and food.
9. `RECIPES.md`: crafting and smelting, and how the player finds and uses recipes.
10. `PLAYER.md`: the player's health, hunger, death and return to the world.
11. `MOBS.md`: friendly, neutral and hostile creatures, and how difficulty changes them.
12. `GAME-MODES.md`: survival and creative.
13. `DIFFICULTY.md`: the four difficulty levels and what each one changes.
14. `MULTIPLAYER.md`: playing alone, joining a server, opening a world to the local network, and server authority.
15. `ADMIN-COMMANDS.md`: the per-world rule for admin commands and who may use them.
16. `PACKS.md`: texture, icon and music packs.
17. `GRAPHICS.md`: graphics settings, from an old low-end computer to a top-end graphics card.
18. `ACCOUNTS.md`: no login in the first release, and personal data if login comes later.
19. `LANGUAGE.md`: English in the first release, and readiness for more languages.
20. `STATS.md`: world statistics, such as distance travelled, blocks mined, creatures killed, hours played and area generated.

## When a file is missing or silent

- `GAME-SPEC.md` is written by the operator, section by section. Until a section exists, the data it will hold is not decided.
- When a goal here needs data or a number that `GAME-SPEC.md` does not have yet, nobody fills the gap with a guess or a remembered value. Add an item to `WORK.md` that asks the question (`AGENTS.md` rule 11), and stop work on that part.
- When a file named here is missing, or a goal is unclear, ask the operator through `WORK.md` in the same way.
- When a spec in `specs/` or `GAME-SPEC.md` disagrees with a goal here, do not pick one silently. Add an item to `WORK.md`.

## Sources

- Operator brief, 2026-12-09 (split of the former single specification file into this directory, and the new goal states).
- The former root specification file, agreed by the operator on 2026-12-09.

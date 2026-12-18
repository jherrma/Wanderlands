# Proposals

Every feature outside the MVP is refined here first. A file in this directory is a proposal: its goal-state text is kept, but it is not part of the specification yet.

A proposal moves to `specification/` only after the operator approves it. Until then, nothing in `specification/`, `game-mechanics/` or the code depends on it.

Each file starts with its status and the MVP feature it depends on, and ends with its open questions. The same rules as for `specification/` apply: goals only, no numbers, no implementation details, clean room (`AGENTS.md`).

The MVP is in `specification/SPECIFICATION.md`: world generation, biomes, the player and basic player mechanics, game modes, difficulty, fluids and falling blocks, food and hunger, creatures, tools and weapons, simple recipes and the workbench, and the basic resources. Fluids, falling blocks, food and hunger, creatures, and tools and weapons were proposals here and moved to `specification/` on 2026-12-09 (`specification/FLUIDS.md`, `specification/FALLING-BLOCKS.md`, `specification/FOOD-AND-HUNGER.md`, `specification/MOBS.md`, `specification/TOOLS-AND-WEAPONS.md`).

## Files

- `ACCOUNTS.md`: login and personal data.
- `BIOMES.md`: biomes beyond the MVP: Lofoten, the Nordic forest, the Danish dune landscape, the steppe and the Tuscan cypress landscape.
- `ADMIN-COMMANDS.md`: admin commands.
- `ARMOUR.md`: armour that lowers the damage the player takes.
- `FEATURE-PACKS.md`: feature packs, optional packs that add content such as machines, farming or vehicles, which the player turns on or off. Not the same as `PACKS.md`.
- `FOOD-AND-MEOWLANDS-FEATURES.md`: cooking, food freshness, crops, soil, glider, diving gear, carry sack and the other Meowlands-derived blocks, items and recipes.
- `GRAPHICS.md`: graphics settings and ray tracing.
- `LAN.md`: opening a world to the local network.
- `LANGUAGE.md`: languages beyond English.
- `MODDING.md`: mods written in Lua, which add content and rules to the game.
- `MULTIPLAYER.md`: joining a server and server authority.
- `PACKS.md`: asset packs (texture, icon and music packs), which never change gameplay.
- `SERVER.md`: the dedicated server.
- `STATS.md`: world statistics.
- `WEATHER.md`: rain and snow.

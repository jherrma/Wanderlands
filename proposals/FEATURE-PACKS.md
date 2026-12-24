# Feature packs

Status: proposal, not in the MVP. Refine here before it moves into `specification/`; it moves only after the operator approves it.

Depends on (MVP feature): the whole MVP. A feature pack adds to the base game; the base game must be complete and playable without any feature pack.

Not to be confused with `PACKS.md`, which covers asset packs (textures, icons, music). A feature pack adds new things to play with; an asset pack only changes how existing things look or sound, and never changes gameplay.

## Goals

- The game has a base: the MVP, with no feature packs enabled. It is complete and playable on its own.
- A feature pack is a named bundle of new game content that the player can turn on or off. Examples: an industrial pack with machines and automation, a farming pack with crops and animals, a vehicles pack with boats and carts.
- A feature pack may add new block and item kinds, as data. Each feature pack has its own namespace, and every kind it adds has a stable id in that namespace, as the base game's kinds have in theirs (`specification/BLOCKS.md`, `specification/ITEMS.md`). A feature pack never takes over or renames a kind of the base game or of another feature pack.
- Turning a feature pack on adds its content: its items, blocks, recipes, creatures or rules. Turning it off hides that content from play; it does not delete it from saved worlds (see below).
- Each feature pack states what it depends on. A feature pack that needs another one cannot be turned on without it, and turning off a feature pack that another one needs is refused, or turns that one off too; the choice is an open question below.
- Each feature pack states which base features it changes. A feature pack may add to the base but may not replace a base rule without saying so in its own file.
- The player chooses the feature packs when a world is created. Feature packs can be turned on later only if that is decided (open question below).
- A world remembers which feature packs it uses, so that it loads the same way every time.
- Content from a feature pack that is turned off is not shown in the item list, the recipe list or the creative inventory.
- A saved world that holds blocks or items of a feature pack that is turned off or missing keeps all their data. In the world and in the inventory they show as placeholders. Loading such a world never crashes and never deletes that data, so turning the feature pack back on brings the blocks and items back as they were.
- World generation uses only the base game's block kinds, so the same seed gives the same world on every platform, with or without feature packs (`specification/WORLD.md`). A feature pack never changes how chunks that were already generated were made.
- A feature pack must not give gameplay advantages in the base game that can only be earned by using it. The base game stays the same for every player.
- A feature pack supplies the textures, icons, sounds and logic of its content. Its logic is scripts that run in the sandbox, never other code.
- A feature pack's manifest names its id (which is its namespace), version, name, author, licence and the feature packs it depends on.
- A feature pack cannot change how the game loads its world, saves it or talks to a server, beyond the rules its own file states.
- Each feature pack follows the same clean-room rules as the base game (`AGENTS.md`): spec writers may study reference games for behaviour; implementers write from the feature pack's spec only.
- In multiplayer, the server states which feature packs it runs, and a player who lacks a feature pack the server needs is told so before joining (open question below).

## Examples

These are candidate feature packs, not decisions. Each one needs its own file in this directory before it is planned.

- **Industrial:** machines that run without the player, belts or pipes that move items, and automation that follows rules set by the player.
- **Farming:** crops, soil that changes over time, and animals that the player raises. It could take the Meowlands-derived crop and soil ideas in `FOOD-AND-MEOWLANDS-FEATURES.md`; that decision is open.
- **Vehicles:** boats, carts and similar things the player rides.

## Open questions

- Are feature packs chosen only when a world is created, or can they be turned on and off in an existing world?
- When a feature pack that another one depends on is turned off, is the whole chain refused or turned off together?
- Are feature packs chosen per world or per player in multiplayer?
- How does a server tell a joining player which feature packs it needs, and what happens if the player does not have one?
- Does the farming pack include the Meowlands-derived cooking, crops and soil items, or do those stay in the base game?
- Is there a limit on how many feature packs a world can use?
- Can the player break, pick up or move a placeholder block or item while its feature pack is missing?
- Who decides which feature packs are part of the official game, and which are community packs?

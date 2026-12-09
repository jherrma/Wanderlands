# Feature packs

Status: proposal, not in the MVP. Refine here before it moves into `specification/`; it moves only after the operator approves it.

Depends on (MVP feature): the whole MVP. A feature pack adds to the base game; the base game must be complete and playable without any pack.

Not to be confused with `PACKS.md`, which covers asset packs (textures, icons, music). A feature pack adds new things to play with; an asset pack only changes how existing things look or sound.

## Goals

- The game has a base: the MVP, with no feature packs enabled. It is complete and playable on its own.
- A feature pack is a named bundle of new game content that the player can turn on or off. Examples: an industrial pack with machines and automation, a farming pack with crops and animals, a vehicles pack with boats and carts.
- Turning a pack on adds its content: its items, blocks, recipes, creatures, biomes or rules. Turning it off removes that content from the game.
- Each pack states what it depends on. A pack that needs another pack cannot be turned on without it, and turning off a pack that another pack needs is refused, or turns that pack off too; the choice is an open question below.
- Each pack states which base features it changes. A pack may add to the base but may not replace a base rule without saying so in its own file.
- The player chooses the packs when a world is created. Packs can be turned on later only if that is decided (open question below).
- A world remembers which packs it uses, so that it loads the same way every time.
- Content from a pack that is turned off is not shown in the item list, the recipe list or the creative inventory.
- If a world has items or blocks from a pack that is then turned off, those items and blocks are not lost silently. The game states what happens to them (open question below).
- A pack must not give gameplay advantages in the base game that can only be earned by using the pack. The base game stays the same for every player.
- Packs are data and rules, not code that the player runs. A pack cannot change how the game loads its world, saves it or talks to a server, beyond the rules its own file states.
- Each pack follows the same clean-room rules as the base game (`AGENTS.md`): spec writers may study reference games for behaviour; implementers write from the pack's spec only.
- In multiplayer, the server states which packs it runs, and a player who lacks a pack the server needs is told so before joining (open question below).

## Examples

These are candidate packs, not decisions. Each one needs its own file in this directory before it is planned.

- **Industrial:** machines that run without the player, belts or pipes that move items, and automation that follows rules set by the player.
- **Farming:** crops, soil that changes over time, and animals that the player raises. It could take the Meowlands-derived crop and soil ideas in `FOOD-AND-MEOWLANDS-FEATURES.md`; that decision is open.
- **Vehicles:** boats, carts and similar things the player rides.

## Open questions

- Are packs chosen only when a world is created, or can they be turned on and off in an existing world?
- If a pack is turned off, what happens to its items and blocks already in the world: are they kept (locked, not usable), converted, or removed?
- When a pack that another pack depends on is turned off, is the whole chain refused or turned off together?
- Are packs chosen per world or per player in multiplayer?
- How does a server tell a joining player which packs it needs, and what happens if the player does not have one?
- Does the farming pack include the Meowlands-derived cooking, crops and soil items, or do those stay in the base game?
- Is there a limit on how many packs a world can use?
- Can a pack add a new biome or change world generation, and if so, what happens to chunks already generated?
- Who decides which packs are part of the official game, and which are community packs?

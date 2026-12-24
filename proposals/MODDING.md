# Modding

Status: proposal, not in the MVP. Refine here before it moves into `specification/`; it moves only after the operator approves it.

Depends on (MVP feature): the whole MVP. Mods add to the base game; the base game must be complete and playable without any mod.

Mods are different from feature packs (`FEATURE-PACKS.md`) and asset packs (`PACKS.md`). A feature pack is a named bundle of content that the operator ships. A mod is written by players and can add behaviour, not only content. An asset pack changes looks and sounds only.

## Goals

- Players can write mods in Lua, a small scripting language that is widely used in games and runs the same on every platform the game targets.
- A mod can add content (items, blocks, recipes, creatures) and rules (what happens when something is placed, broken, or when a creature is near the player).
- Asset packs and feature packs are also called mods. When any of them are available to the player, the game offers a browser of the available packs. The browser shows each pack's name, author, version, kind (asset pack or feature pack), what it depends on and what it changes, and the player chooses which of the packs to enable and which to disable.
- A pack the player enables or disables in the browser takes effect as the world's rules say: a world remembers its packs and requires them, and in multiplayer the server decides which packs are required, so the browser never lets a player change a pack that the world or the server fixes. It shows such a pack as required, with the reason.
- What a mod may rely on is versioned; a change that breaks mods gets a new version.
- A mod has its own namespace. Every kind it adds has a stable id in that namespace, as the base game's kinds have in theirs (`specification/BLOCKS.md`, `specification/ITEMS.md`). A mod never takes over or renames a kind of the base game or of another mod.
- A mod runs in a sandbox. By default it cannot read or write files outside its own folder, open network connections, or start other programs. Any access beyond that is granted by the player in writing, per mod.
- Mods run the same way on every platform. A mod that works on Windows works on macOS and Linux unless its own file says otherwise.
- A mod states what it depends on, what game version it was written for, and which base rules it changes. A mod cannot change a base rule without saying so.
- A world remembers which mods it uses, so that it loads the same way every time. Loading a world with a mod missing keeps the mod's data, as feature packs do (`FEATURE-PACKS.md`).
- A mod cannot change how the game saves a world, how it generates chunks that already exist, or how it talks to a server, beyond what the mod's own file states.
- A mod that fails does not crash the game. The player is told which mod failed and why, and the base game keeps running.
- The base game is the same for every player. A mod gives no advantage in the base game that only the mod's users can earn, unless the server operator allows it (`MULTIPLAYER.md`).
- Mods follow the clean-room rules of the base game (`AGENTS.md`), as far as the operator's own mod examples are concerned.

## Examples

These are candidate uses, not decisions.

- A new food with its own effects.
- A creature that follows the player, with its own rules.
- A machine that moves items on a set schedule.
- A changed recipe for a tool, stated as a change to a base rule.

## Open questions

- Which parts of the game can a mod reach? Is it content and rules only, or can it also change how the screen looks?
- Does a mod run on the server, on the player's computer, or both? How does a server tell a joining player which mods it needs (`MULTIPLAYER.md`)?
- Is a mod a player-run program, or does the game only load mods the operator has checked? Who decides which mods are shared?
- How is a mod shared and installed, and does the game check that a mod is unchanged since it was published?
- Feature packs say they are "data and rules, not code that the player runs" (`FEATURE-PACKS.md`). Mods run code. Do feature packs keep that rule, or are they written as mods? This decision must be made before either file moves to `specification/`.
- Where does the player open the browser of packs: in the main menu, when creating a world, in the pause menu, or in each? Can it search, sort or show packs the player has not installed yet?
- Is there a limit on how much time a mod may use per game tick, and what happens when it goes over?

# Blocks

This file states what blocks are and which properties a block can have. The list of blocks and their numbers are data in `GAME-SPEC.md`, which the operator writes.

## What a block is

- The world is made of blocks of the same size, set in a grid.
- Every place in the world holds one block. Empty space is air.
- Every block kind has a name of our own or a plain word (`ORIGINALITY.md`).

## Properties a block can have

Each block kind states which of these properties it has.

- **Breakable:** the player can break it. Breaking takes time, which depends on the block and the tool (`ITEMS.md`). Some blocks, such as the bottom of the world, cannot be broken in survival.
- **Drops:** what a broken block leaves behind. Some blocks drop nothing unless the right tool is used.
- **Placeable:** the player can place it from the inventory. A block is placed against a side of another block, never inside a player or a creature.
- **Solid or passable:** players and creatures stand on solid blocks and cannot walk through them. Passable blocks, such as tall plants, can be walked through.
- **Transparent:** light and sight pass through it, fully or in part.
- **Light-giving:** it gives off light, at a brightness of its own.
- **Falls:** it falls when nothing holds it up from below, and lands on the next solid block.
- **Fluid:** it flows and spreads, and players and creatures swim in it.
- **Replaceable:** placing a block in its place removes it, as with tall grass.
- **Usable:** using it opens a screen or does something, as a crafting station does (`RECIPES.md`).

## Rules for every block

- Breaking and placing a block is decided by the server in multiplayer, and every player sees the result.
- A block that changes the blocks around it, by falling or flowing, does so the same way for every player.

## Sources

- Operator brief, 2026-12-09 (blocks and their properties as part of the core mechanics).
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

## From Meowlands

origin: meowlands

These block kinds are restated from the operator's earlier game in our own words. Names are working names until recorded in `FEATURE-NAMES.md`. Sizes, slot counts, times and speeds are numbers in `GAME-SPEC.md`. In multiplayer the server decides what every block below does, and every player sees the same state.

### Cooking stations

- **Cooking stove.** The player places it and faces it. Its top holds one cooking tool (a skillet or a pot) and its inside is an oven; it also has a fuel slot. While something is cooking it looks lit. The player can leave and come back. The top and the oven share the fuel. When fuel runs out, progress stops and shows as cooling. Related to the smelting station in `RECIPES.md`, but for food.
- **Chopping board.** The player places food on it and uses a knife by hand to cut it. The board shows that food lies on it. When broken, the food is dropped.
- **Toaster.** Two slots. Items are toasted for a short time and then pop out as dropped items. Needs no fuel.
- **Kitchen counter.** A cabinet with storage and a small crafting surface on top. It is a crafting station for small recipes and a container at once.
- **Sink.** When connected to water, it fills empty buckets and bottles, and washes items.
- **Tool rack.** A wall board that holds a few tools and shows them in the world.

### Food storage

- **Cold box.** A chest-like container with an extra slot for ice or snow. While it holds ice or snow, food inside ages much more slowly. The ice melts over time.
- **Deep chiller.** The best cold storage. It needs no ice; it needs a rare cold creature part to craft. Food inside ages very slowly.
- **Cool shelf and cupboard.** Open shelves and a cupboard (placeable on the floor or on a wall). Food ages a little slower than in the open, more so in the dark or in a cool cellar.
- Rule for all of them: the freshness of food is decided by the place it is kept (`ITEMS.md`), and the server decides it.

### Soil and growing

- **Compost bin.** The player fills it with plant matter and food scraps; it shows its fill in visible layers, then composts for a while, then shows that it is ripe, and gives compost when emptied. It is faster in warm places and slow in frost. Boosters speed it up (`ITEMS.md`). When broken, it drops itself, and the compost if ripe.
- **Enriched soil and enriched farmland.** Dirt worked through with compost. A hoe turns it into enriched farmland. A crop on it grows faster and gives a bigger harvest. It dries out and gets wet like ordinary farmland.
- **Water-loving crops.** Some crops grow in stages like other crops, but only while water is next to them.

### Carrying and storing

- **Placed carry sack.** A carry sack set down as a block. It keeps its contents and its colour, and drops as the item with its contents when broken (`ITEMS.md`).

### Travel and places

- **Waypoint shrine.** A tall block of two parts. When the player first visits it, they attune to it. The player can later travel from one attuned shrine to another. Each player has their own list of attuned shrines. The server decides whether the trip is allowed.
- **Climbable rope.** Hangs down from a block and can be climbed, like a ladder, but hangs freely.
- **Memorial stone.** Placed by the game where a player died when the world rule for death keeps items there. It holds the player's dropped items. Only the owner may open it for a while; after that anyone may, or never, as set by the world rule in `GAME-SPEC.md`. The server decides who may open it.
- **Wall calendar.** A wall block. Using it shows the date, the season and the coming festivals of the world calendar.

### Decoration and light

- **Variant blocks by chisel.** A chisel turns a block into a decorative variant of itself (carved, polished, patterned). The result is a separate block kind that can be placed.
- **Bright lamps from finds.** A lamp block crafted from a sea treasure gives strong light. Other lamps give light of their own brightness, in several styles (paper, metal, clay, sea, frost).

### Trap and puzzle blocks (structures)

- **Giving-way block.** Looks nearly like sand or sandstone; it gives way a very short time after a player stands on it and drops them into a pit.
- **Warded block.** Cannot be broken in survival; used for vaults and puzzle rooms. A hidden hatch opens when a puzzle is solved in the right order and the world records it for every player.
- **Crumbling ceiling.** Falls away when the player makes a wrong move in a puzzle room.

Sources: Meowlands paths read: README.md; ARCHITECTURE.md (searched); src/blocks/defs/ (all files, display names and header comments, in particular kitchen, pantry, compost, storage, travel, rules, structures, seasons); docs/kitchen.md, docs/pantry.md, docs/compost.md, docs/storage.md, docs/travel.md, docs/rules.md, docs/structures.md, docs/seasons.md, docs/decor.md. Restated in our own words; no code, data, assets or names reused.

Trap and puzzle blocks are not part of the first release. They may come in a later release.

## Open questions

- Should the cold box and the cooking stove be separate from the existing smelting station and chest, or share their screens? (Deferred.)
- Should the waypoint shrine have a cooldown or a cost per trip? (Deferred.)

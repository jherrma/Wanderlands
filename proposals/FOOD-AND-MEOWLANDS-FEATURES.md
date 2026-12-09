# Food, crops and other Meowlands-derived features

Status: proposal, not in the MVP. Refine here before it moves into `specification/`; it moves only after the operator approves it.

Depends on (MVP feature): blocks, items and recipes (BLOCKS.md, ITEMS.md, RECIPES.md in `specification/`) and the player's health (PLAYER.md). Cooking and crops also depend on food and hunger (FOOD-AND-HUNGER.md in `specification/`) and the smelting station.

This file holds everything that was marked `origin: meowlands` in the former block, item and recipe files, unchanged. The names are working names; see `FEATURE-NAMES.md`. The text below was moved out of `specification/BLOCKS.md`, `specification/ITEMS.md` and `specification/RECIPES.md`.

## Blocks (moved from BLOCKS.md)

origin: meowlands

These block kinds are restated from the operator's earlier game in our own words. Names are working names until recorded in `FEATURE-NAMES.md`. Sizes, slot counts, times and speeds are numbers in `game-mechanics/README.md`. In multiplayer the server decides what every block below does, and every player sees the same state.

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
- **Memorial stone.** Placed by the game where a player died when the world rule for death keeps items there. It holds the player's dropped items. Only the owner may open it for a while; after that anyone may, or never, as set by the world rule in `game-mechanics/README.md`. The server decides who may open it.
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

## Items (moved from ITEMS.md)

origin: meowlands

These item kinds are restated from the operator's earlier game in our own words. Names are working names; none is final until it is recorded in `FEATURE-NAMES.md`. Quantities (food values, wear, stack sizes, slot counts, times) are numbers in `game-mechanics/README.md`.

Note on what exists above: the former food and hunger proposal said that cooked food is better than raw food; the MVP has no cooking (`specification/FOOD-AND-HUNGER.md`). The cooking items below add steps between raw and cooked, and a freshness effect. Meowlands has a related idea for tools and weapons, but its kinds are reference-derived and are not added here.

### Cooking tools

- **Chopping knife.** Used by hand on a chopping board to cut ingredients. Crafted from metal and a stick. It wears out with each cut and breaks when worn out. The server decides the cut and the wear.
- **Skillet.** A pan the player puts into the top of a cooking stove to fry. Crafted from metal. It does not wear out. The server decides which cooking it allows (`RECIPES.md`).
- **Cooking pot.** A pot the player puts into the top of a cooking stove to boil. Crafted from metal. The server decides which cooking it allows.

### Prepared ingredients and made food

- **Flour, dough, butter, cheese, sliced bread, chopped vegetables, cooked rice, a cooking sauce.** Ingredients the player makes from raw produce at the stations in `BLOCKS.md` or by hand. They are food on their own, with a low value, and are mainly inputs for meals.
- **Meals.** Sandwiches, salads, soups, stews, bowls, pies, cakes and similar dishes. The more steps a dish takes, the more hunger it fills. The player obtains meals by crafting and by cooking at a station. The server decides the result.
- **Rule for all made food:** made food never counts as a raw ingredient of other dishes. A dish cannot be turned into an ingredient, and chopped food cannot be chopped again.

### Food freshness and preserving

- **Freshness.** Food in an inventory or a container slowly loses food value over game time, in visible steps from fresh to old. It never becomes inedible, never disappears and never turns into another item. When two stacks of different age join, the result has the fair average age. The server keeps the age; every player sees the same freshness.
- **Where food is kept changes how fast it ages.** Cold storage and cool, dark places slow it down; warm places do not (`BLOCKS.md`).
- **Dried fruit.** Fruit dried at a smelting station (`RECIPES.md`). It keeps better than fresh fruit.

### Crops and farm produce

- **More crops.** Vegetables, grains and fruits that the player plants and harvests: for example tomato, onion, rice, corn, cabbage, chili, strawberry and garlic. A crop is harvested for food and for seeds. Some crops need water next to them to grow. This depends on the open question about farming below.
- **Creature produce.** Milk, eggs, raw and cooked ham, and hide from farm animals. Hide is crafted into a cloth block. The server decides drops.

### Soil

- **Compost.** Made in a compost bin from plant matter and food scraps (`BLOCKS.md`). It is the input for enriched soil and fertilizer.
- **Fertilizer.** The player uses it on a crop to help it grow. Crafted from compost and bone.
- **Compost boosters.** Soil worms (found when digging soil), animal manure (dropped by farm animals) and a crafted booster. Each kind speeds up one batch of compost once, and the total speed-up has an upper limit.

### Carrying more: sack and add-ons

- **Carry sack.** A container the player wears or carries in the inventory and opens from anywhere. It has its own slots, can be dyed, and can be placed in the world as a block that keeps its contents. It cannot hold another carry sack. When the sack is picked up again, the contents stay inside.
- **Sack tiers.** Better materials make the sack bigger, one step at a time. Upgrading and dyeing keep the contents (`RECIPES.md`).
- **Sack add-ons.** Small patches fitted to a sack: one sends picked-up items into the sack (optionally only matching kinds), one pulls nearby items in, one feeds the player a snack when hungry. The server decides where each picked-up item goes.

### Travel gear

- **Glider.** Worn or held, lets the player glide down from a height. Two grades: a basic one made from cloth and sticks, and a better one made by upgrading the basic one. The server decides speed and fall damage.
- **Diving gear.** A helmet with a visor and an air tank that together let the player stay under water longer. The server decides the air supply.

### Creature drops

- **Monster scraps.** A poor food dropped by a night creature, made better by cooking.
- **Lucky tokens.** Dropped by a thieving creature; several of them can be crafted into a gold ingot.
- **Membrane.** Dropped by a flying night creature; a crafting material whose use is not yet decided (open question).

### Finds from structures and the sea

- **Sea treasures.** A pearl-like gem and sea glass found in wrecks and shallows. They are crafted into a bright lamp block and a decorative glass block (`BLOCKS.md`).
- **Cold-creature parts.** A fang and a fur dropped by lair guardians. The fang is the core of a self-cooling food cabinet (`BLOCKS.md`); the fur and a claw give a weapon and a cooked food.

### Festival items

- **Festival goods.** On festival days the world offers one-use celebration items (for example rockets and a confetti popper), worn festive headwear, gift envelopes and seasonal sweets. They are obtained from villagers or from the festival itself. The server decides the festival date from the world calendar. This depends on the open question about festivals below.

### Tool for shaping blocks

- **Shaping chisel.** The player uses it on a block to open a small screen listing decorative variants of that block, and picks one. It wears out. See `BLOCKS.md`.

Sources: Meowlands paths read: README.md; ARCHITECTURE.md (searched); docs/kitchen.md, docs/pantry.md, docs/compost.md, docs/storage.md, docs/travel.md, docs/villages.md, docs/hostile.md, docs/structures.md, docs/festivals.md, docs/decor.md; src/items/defs/ (all files, display names and comments); src/items/recipeDefs/ (kitchen, compost, pantry, storage, travel, combat, villages, farming). Restated in our own words; no code, data, assets or names reused.

## Recipes (moved from RECIPES.md)

origin: meowlands

These recipe ideas are restated from the operator's earlier game in our own words. The exact recipes, quantities and times are data in `game-mechanics/README.md`. Where "any of a kind" appears, the recipe accepts any item of that kind (for example any vegetable).

### Kinds of recipe added

1. **Station cooking in steps.** Cooking has several kinds, each at a station (`BLOCKS.md`): chopping by hand with a knife on a chopping board, frying with a skillet on a stove, boiling with a pot on a stove, baking in an oven, and toasting in a toaster. Each kind turns a small set of inputs into one output. Example: chop vegetables, then combine them with fruit into a salad. Example: boil milk to get cheese.
2. **Hand-mixed dishes.** Some dishes are put together by hand in a crafting grid with no heat, in any arrangement: dough from flour and eggs or butter, sandwiches, salads, bowls.
3. **Changing an item and keeping its contents.** Some crafting takes an item the player owns and changes it instead of making a new one: dyeing a carry sack, or upgrading it a tier with a better material. The result keeps the contents and the other state of the input. The recipe list shows a short note that this happens (`ITEMS.md`).
4. **Upgrade by consuming a lesser item.** The better glider is crafted from the basic glider plus extra parts, and the basic glider is used up.
5. **Compost and soil recipes.** Plant matter and food scraps become compost over time in a compost bin (`BLOCKS.md`). Compost plus dirt gives enriched soil. Compost plus bone gives fertilizer. Compost plus clay, a grain and a fruit gives compost boosters.
6. **Preserving.** Smelting turns fresh fruit into dried fruit, which ages more slowly (`ITEMS.md`).
7. **Splitting a block back.** A packed storage block (such as bundled hay) can be turned back into its parts in a single craft.
8. **Crafting stations that are also furniture.** The kitchen counter is a station for small crafting and a container in one (`BLOCKS.md`).

### Rules for station cooking

- A station only cooks when every non-empty input slot is used by one recipe. A stray item stops it, so a dish is never a surprise.
- When several recipes could match, a recipe that uses more distinct inputs wins over a simpler one, and a specific item wins over "any of a kind".
- Made food never counts as an "any of a kind" ingredient. A dish cannot become an ingredient of another dish.
- Used-up liquid buckets leave an empty bucket in their slot.
- The stove's top and its oven share fuel. Fuel burns only while something is cooking.
- Cooking tools in the top slot decide which kind of cooking happens there. A tool used by hand wears with each use.
- The player can leave while cooking runs. The server finishes it from the world time, including after the player comes back.
- Cooking times and wear are numbers in `game-mechanics/README.md`.

### Finding recipes (adds to "How the player finds recipes")

- From any item, the player can ask two questions: "how do I get this?" (crafting, cooking, smelting, mining, creature drops, found in chests) and "what is this used in?". The answers cover the station recipes above.
- When a crafting grid is open, the player can fill it from the inventory with one action. They can also rotate the arrangement, spread the items evenly and clear the grid.
- The player can search the item list.

### Data

- Which recipe belongs to which station, and how long each takes, are data in `game-mechanics/README.md`. Adding a new cooking recipe never changes the rules above.

Sources: Meowlands paths read: README.md; ARCHITECTURE.md (searched); docs/kitchen.md, docs/pantry.md, docs/compost.md, docs/storage.md, docs/travel.md; src/items/recipeDefs/ (kitchen, compost, pantry, storage, travel, villages, farming, combat). Restated in our own words; no code, data, assets or names reused.

Cooking food is not limited to the cooking stove: the smelting station (the furnace) can also cook food.

## Open questions

- Is farming, planting and harvesting crops, part of the first release? (Moved from ITEMS.md; answered in the affirmative there before the MVP scope. Needs the operator's decision again.)
- What should the dropped membrane of a flying night creature be used for? (Deferred: no use is decided yet.)
- Should the cold box and the cooking stove be separate from the existing smelting station and chest, or share their screens? (Deferred.)
- Should the waypoint shrine have a cooldown or a cost per trip? (Deferred.)

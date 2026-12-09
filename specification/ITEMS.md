# Items

This file states what items are for and how they behave. The list of items and their numbers are data in `GAME-SPEC.md`, which the operator writes.

## What an item is

- An item is anything a player can carry in their inventory: blocks to place, materials, tools, weapons and food.
- Every item has a name of our own or a plain word (`ORIGINALITY.md`), an icon, and a purpose the player can find out.
- Items come from breaking blocks, from creatures, from crafting and smelting (`RECIPES.md`), and from the world.

## Inventory and stacking

- Each player has an inventory with a limited number of slots, and a hotbar for the items they use most.
- Items of the same kind and the same state share one slot, up to a limit for that kind of item.
- Items that carry their own state, such as a worn tool, do not stack.
- A player can drop items, and anyone nearby can pick them up.
- When the inventory is full, a picked-up item stays where it is. No item is ever lost without the player seeing why.
- In creative mode the inventory is unlimited (`GAME-MODES.md`).

## Tools and weapons

- The right tool breaks a block faster than the hand or the wrong tool.
- Some blocks give their drop only when broken with a suitable tool (`BLOCKS.md`).
- Tools made of better materials work faster and last longer.
- Tools wear out with use and break when they are worn out.
- Weapons deal more damage to creatures than the hand or other items.

## Food and hunger

- Eating food fills the player's hunger (`PLAYER.md`).
- Some food fills more hunger than other food. Cooked food is better than raw food of the same kind.
- Eating takes a short moment and can be stopped.
- A player whose hunger is full cannot eat ordinary food.

## Data

- Stack limits, tool speeds and wear, weapon damage and how much hunger each food fills are numbers in `GAME-SPEC.md`.

Extra crops and festival items are part of the first release, in addition to the base farming above.

## Open questions

- Is farming, planting and harvesting crops, part of the first release? (Answered in the affirmative above; confirm the base farming is complete.)
- What should the dropped membrane of a flying night creature be used for? (Deferred: no use is decided yet.)

## Sources

- Operator brief, 2026-12-09 (items and hunger as part of the core mechanics).
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

## From Meowlands

origin: meowlands

These item kinds are restated from the operator's earlier game in our own words. Names are working names; none is final until it is recorded in `FEATURE-NAMES.md`. Quantities (food values, wear, stack sizes, slot counts, times) are numbers in `GAME-SPEC.md`.

Note on what exists above: "Food and hunger" already says that cooked food is better than raw food. The cooking items below add steps between raw and cooked, and a freshness effect. Meowlands has a related idea for tools and weapons, but its kinds are reference-derived and are not added here.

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

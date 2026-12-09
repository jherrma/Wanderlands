# Biomes

This file states what biomes are, how they are placed in the world, and what each one gives the player. It is part of the MVP (`SPECIFICATION.md`). The MVP keeps the set of biomes small.

## What a biome is

- A biome is a region of the world with its own character: the shape of its land, the blocks on its surface, and its trees and plants.
- A player can tell which biome they are in by looking around.
- Every biome gives the player a reason to visit it: a material, a plant or a view that is rare or missing elsewhere.

## How biomes are placed

- Biomes are part of world generation. The same seed and game version give the same biomes in the same places (`WORLD.md`).
- The world has a climate that changes slowly across the land, from cold to warm and from dry to wet. Each biome sits where the climate suits it.
- Neighbouring biomes fit together. A cold region does not border a hot, dry one directly; the change between them is gradual.
- Borders between biomes look natural. The land, plants and colours blend across a border instead of changing in a straight line.
- Biomes are large enough to feel like places, and varied enough that a player who travels meets several kinds.

## The MVP biomes

The MVP has five biomes, all on land or at the shore, none with snow. Each is described by what the player sees.

- **Plains:** flat to gently rolling land. The surface is grass block over dirt, with grass (the plant) scattered over it. Trees are few and far apart: oaks and birches. Water lies only in lakes and at the sea.
- **Forest:** the same ground as the plains, with many trees close together, so the sky is partly hidden by leaves. Its trees are oaks and beeches, mixed. Grass grows between the trunks. Saplings can be found here.
- **Desert:** dry land. The surface is sand over more sand, with stone below. There is no grass and there are no trees. Lakes do not form in it.
- **Mountains:** high, steep land. Low slopes may hold grass block and a few trees, which are pines, but the upper land is bare stone, with gravel in places. Ore is often exposed in cliffs. Trees thin out with height and stop above it.
- **Ocean and beach:** where land lies below sea level, water fills the space up to sea level over a floor of sand and gravel, with dirt in places. Where land meets water the shore is sand, which makes the beach. Lakes inland follow the same look. One kind of fish lives in the sea as a creature (`MOBS.md`). The fish that the player catches with a fishing rod is an item that comes from the rod, not this creature (`ITEMS.md`).

Under the surface layer, every biome is stone with ore, caves and ravines, and bedrock at the bottom (`WORLD.md`). The exact set and the numbers are data in `GAME-SPEC.md`. Weather is not part of the MVP; it is in `proposals/`. Creatures appear in the biomes that suit them (`MOBS.md`). Meat and eggs come from the friendly creatures of the land: the cow, the pig, the sheep and the chicken (`FOOD-AND-HUNGER.md`). Cows, pigs and chickens live on the plains and in the forest; sheep live on the plains and the slopes of the mountains; wolves live in the forest and on the slopes of the mountains (`MOBS.md`).

## Tree types

- The MVP has four tree types: the oak, the birch, the beech and the pine. Each looks different, so the player can tell them apart at a glance, and each gives its own log, planks, leaves and sapling (`BLOCKS.md`). Tree types differ only in their look and in the sapling they drop; their wood and planks are named for the tree (oak wood, oak planks and so on), but the trees themselves have no name shown to the player.
- When the world is made, each tree type grows only in the biomes that suit it:
  - **Oak:** plains and forest.
  - **Birch:** plains.
  - **Beech:** forest.
  - **Pine:** the low slopes of the mountains.
- The desert and the ocean and beach have no trees.
- So every tree type has at least one biome, and a player who wants a certain wood has a place to travel to.
- A sapling grows into a tree of its own type, wherever the player plants it on suitable ground (`BLOCKS.md`). A planted tree does not need its home biome.

## How biomes change with the world

- Height changes a biome. High ground is bare stone in the mountains.
- Water shapes biomes. Seas, lakes and coasts have their own surface blocks.
- Underground, caves and ravines are the same in every biome (`WORLD.md`).
- After generation, biomes stay where they are. Only the player changes the blocks in them.

## Names and data

- Biome names are our own and are recorded in `FEATURE-NAMES.md` (`ORIGINALITY.md`). Plain words such as forest, desert or plains may be used to describe a biome.
- The list of biomes is data in `GAME-SPEC.md`, which the operator writes.

## Open questions

- Is snow, with cold biomes, part of the MVP? This file chooses no snow for now; the operator confirms.
- Does the desert hold any plant at all, such as a dry shrub, or none?
- Do mountains hold a lake or other water high up, or is water only at sea level and in low lakes?
- Are rivers part of the MVP?
- Does the first release have biomes underground and in the sea, or only on land? (Carried from the former file.)
- Does a sapling grow anywhere it is planted on suitable ground, as this file says, or only in a biome that suits its tree type?
- Should a tree type ever grow outside its home biomes, rarely, so that the borders blend?
- In which biomes do flowers and high grass grow (`BLOCKS.md`)? Do wheat, potatoes or carrots grow wild anywhere, so the player can find their first crop?

## Sources

- Operator brief, 2026-12-09 (biomes like those of the reference game, in our own words), and the MVP decision of the operator.
- Operator decision, 2026-12-09: birch, beech and pine are in the MVP besides the oak, each with its own log, planks, sapling and leaves. Which biome grows which tree is the spec writer's choice.
- Operator answers, 2026-12-09 (open questions): tree types differ only in look and in the sapling they drop; trees have no shown name; flowers and high grass are in the MVP.
- Operator answer, 2026-12-09 (second round): one kind of fish in the sea.
- Operator answers, 2026-12-09 (third round): the fish gives no food for now and is caught with a fishing rod; the MVP animals are cows, pigs, sheep and chickens; sheep live on plains and mountain slopes, wolves in forests and on mountain slopes.
- Operator answers, 2026-12-09 (fourth round): cows, pigs and chickens live in plains and forests; a killed sheep drops mutton; the caught fish is an item from the fishing rod, not the fish creature of the sea.
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

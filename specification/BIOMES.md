# Biomes

This file states what biomes are, how they are placed in the world, and what each one gives the player. It is part of the MVP (`SPECIFICATION.md`). The MVP keeps the set of biomes small.

## What a biome is

- A biome is a region of the world with its own character: the shape of its land, the blocks on its surface, and its trees and plants.
- A player can tell which biome they are in by looking around.
- Every biome gives the player a reason to visit it: a material, a plant or a view that is rare or missing elsewhere.

## How biomes are placed

- Biomes are part of world generation. The same seed and game version give the same biomes in the same places (`WORLD.md`).
- The world has a climate that changes slowly across the land, from cold to warm and from dry to wet. Each biome sits where the climate suits it.
- Besides the climate, the place a biome takes depends on the land: how far inland it lies, how worn down it is, how unusual its shape is, and how deep below the surface it is. These values also change slowly across the land.
- Every place in the world has exactly one biome. Where no biome suits a place exactly, the place takes the biome that suits it most nearly.
- The values and the biomes they place are data in `game-mechanics/BIOMES.md`.
- Borders between biomes look natural. The land, plants and colours blend across a border instead of changing in a straight line.
- Biomes are large enough to feel like places, and varied enough that a player who travels meets several kinds.

## The MVP biomes

The MVP has six biomes, all on land or at the shore; one of them is cold and covered in snow. The first release has no biome under the ground and no biome of the open or deep sea besides the ocean and beach. Each is described by what the player sees.

- **Plains:** flat to gently rolling land. The surface is grass block over dirt, with grass (the plant) scattered over it. Trees are few and far apart: oaks and birches. High grass and flowers of several kinds, small and tall, grow in the grass, some of them only rarely. The plains are the only biome with high grass and flowers. Water lies only in lakes and at the sea.
- **Forest:** the same ground as the plains, with many trees close together, so the sky is partly hidden by leaves. Its trees are oaks and beeches, mixed. Grass grows between the trunks. Saplings can be found here.
- **Desert:** dry land. The surface is sand over more sand, with stone below. There is no grass and there are no trees. Lakes do not form in it.
- **Mountains:** high, steep land. Low slopes may hold grass block and a few trees, which are pines, but the upper land is bare stone, with gravel in places. Ore is often exposed in cliffs. Trees thin out with height and stop above it.
- **Ocean and beach:** where land lies below sea level, water fills the space up to sea level over a floor of sand and gravel, with dirt in places. Where land meets water the shore is sand, which makes the beach. Lakes inland follow the same look. One kind of fish lives in the sea as a creature (`MOBS.md`). The fish that the player catches with a fishing rod is an item that comes from the rod, not this creature (`ITEMS.md`).
- **Snowy plains:** cold, flat to gently rolling land, where the climate is coldest. The surface is snowy grass block over dirt, covered by a layer of snow, so the land is white (`BLOCKS.md`). It is the only biome where world generation places snow. Snow does not fall, because the MVP has no weather.

Under the surface layer, every biome is stone with ore, caves and ravines, and bedrock at the bottom (`WORLD.md`). The exact set and the numbers are data in `game-mechanics/WORLD.md`. Weather is not part of the MVP; it is in `proposals/`. Creatures appear in the biomes that suit them (`MOBS.md`). Meat and eggs come from the friendly creatures of the land: the cow, the pig, the sheep and the chicken (`FOOD-AND-HUNGER.md`). Cows, pigs and chickens live on the plains and in the forest; sheep live on the plains and the slopes of the mountains; wolves live in the forest and on the slopes of the mountains (`MOBS.md`).

## Tree types

- The MVP has four tree types: the oak, the birch, the beech and the pine. Each looks different, so the player can tell them apart at a glance, and each gives its own log, planks, leaves and sapling (`BLOCKS.md`). Tree types differ only in their look and in the sapling they drop; their wood, planks and saplings are named for the tree (oak wood, oak planks, oak sapling and so on), but the trees themselves have no name shown to the player.
- When the world is made, each tree type grows only in the biomes that suit it:
  - **Oak:** plains and forest.
  - **Birch:** plains.
  - **Beech:** forest.
  - **Pine:** the low slopes of the mountains.
- The desert and the ocean and beach have no trees. Whether the snowy plains have trees is an open question below.
- So every tree type has at least one biome, and a player who wants a certain wood has a place to travel to.
- A sapling grows into a tree of its own type, wherever the player plants it on suitable ground (`BLOCKS.md`). A planted tree does not need its home biome.

## How biomes change with the world

- Height changes a biome. High ground is bare stone in the mountains.
- Water shapes biomes. Seas, lakes and coasts have their own surface blocks. Rivers run through the land, and the mountains hold lakes high up (`WORLD.md`).
- Underground, caves and ravines are the same in every biome (`WORLD.md`).
- After generation, biomes stay where they are. Only the player changes the blocks in them.

## Names and data

- Biome names are our own and are recorded in `FEATURE-NAMES.md` (`ORIGINALITY.md`). Plain words such as forest, desert or plains may be used to describe a biome.
- The list of biomes is data in `game-mechanics/BIOMES.md`, which the operator writes. Which flowers grow in which biome is data in `game-mechanics/FLOWERS.md`.

## Open questions

- Does the desert hold any plant at all, such as a dry shrub, or none?
- Does a sapling grow anywhere it is planted on suitable ground, as this file says, or only in a biome that suits its tree type?
- Should a tree type ever grow outside its home biomes, rarely, so that the borders blend?
- Does wheat grow wild anywhere, so the player can find it without seeds from high grass? (Potatoes and carrots grow wild in patches, `WORLD.md`, Terrain.)
- Snowy plains: does water freeze there, which trees grow there, if any, and which creatures live there?

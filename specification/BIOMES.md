# Biomes

This file states what biomes are, how they are placed in the world, and what each one gives the player. It is part of the MVP (`SPECIFICATION.md`). The MVP keeps the set of biomes small.

## What a biome is

- A biome is a region of the world with its own character: the shape of its land, the blocks on its surface, and its trees and plants.
- A player can tell which biome they are in by looking around.
- Every biome gives the player a reason to visit it: a material, a plant or a view that is rare or missing elsewhere.

## How biomes are placed

- Biomes are part of world generation. The same seed and game version give the same biomes in the same places (`WORLD.md`).
- Where each biome lies follows from the terrain parameters of the world, which change slowly across the land. The parameters and how they place each biome are data in `game-mechanics/BIOMES.md`.
- Every place in the world has exactly one biome.
- Borders between biomes look natural. The land, plants and colours blend across a border instead of changing in a straight line.
- Biomes are large enough to feel like places, and varied enough that a player who travels meets several kinds.

## The MVP biomes

The MVP has six biomes, the ocean among them. The first release has no biome under the ground, and the ocean is its only biome of the sea. The sandy shore of the sea is not a biome of its own. Each is described by what the player sees.

- **Plains:** flat to gently rolling land. The surface is grass block over dirt, with grass (the plant) scattered over it. Trees are few and far apart: oaks, beeches and birches. High grass and flowers of several kinds, small and tall, grow in the grass, some of them only rarely. The plains are the only biome with high grass and flowers. Water lies in rivers, in lakes and at the sea.
- **Forest:** the same ground as the plains, with many trees, so the sky is partly hidden by leaves. It has dense parts, thin parts and clearings. Its trees are oaks, beeches and birches, mixed. Grass grows between the trunks. Saplings can be found here.
- **Desert:** dry land. The surface is sand over more sand, with stone below. There are no trees. Lakes do not form in it. Rivers may cross it. Here and there lies an oasis: a small pool of water ringed by grass blocks with grass (the plant) on them. Away from oases there is no grass. An oasis has no palm trees.
- **Ocean:** where land lies below sea level, water fills the space up to sea level over a floor of sand and gravel, with dirt in places. Where land meets the sea the shore is sand. Lakes inland follow the same look. One kind of fish lives in the sea as a creature (`MOBS.md`). The fish that the player catches with a fishing rod is an item that comes from the rod, not this creature (`ITEMS.md`).
- **Mountains:** high, steep land. Low slopes may hold grass block and a few trees, which are pines, but the upper land is bare stone, with gravel in places. Ore is often exposed in cliffs. Trees thin out with height and stop above it. Above the snow line of the mountains, their tops are covered in snow, which lies on the blocks there (`BLOCKS.md`), so the peaks are white.
- **Conifer forest:** land covered by pines standing close together, tall and dark, under a roof of needles. Its ground is green, not snowy. Pine saplings can be found here.

Under the surface layer, every biome is stone with ore, caves and ravines, and bedrock at the bottom (`WORLD.md`). The exact set and the numbers are data in `game-mechanics/WORLD.md`. Weather is not part of the MVP; it is in `proposals/`, so snow never falls: snow is only where world generation places it. Creatures appear in the biomes that suit them (`MOBS.md`). Meat and eggs come from the friendly creatures of the land: the cow, the pig, the sheep and the chicken (`FOOD-AND-HUNGER.md`). Cows, pigs and chickens live on the plains and in the forest; sheep live on the plains and the slopes of the mountains; wolves live in the forest and on the slopes of the mountains (`MOBS.md`).

## Tree types

- The MVP has four tree types: the oak, the birch, the beech and the pine. Each looks different, so the player can tell them apart at a glance, and each gives its own log, planks, leaves and sapling (`BLOCKS.md`). Tree types differ only in their look and in the sapling they drop; their wood, planks and saplings are named for the tree (oak wood, oak planks, oak sapling and so on), but the trees themselves have no name shown to the player.
- When the world is made, each tree type grows only in the biomes that suit it:
  - **Oak:** plains and forest.
  - **Birch:** plains and forest.
  - **Beech:** plains and forest.
  - **Pine:** the conifer forest and the low slopes of the mountains.
- The desert and the ocean have no trees.
- So every tree type has at least one biome, and a player who wants a certain wood has a place to travel to.
- Trees stand irregularly: no rows, lanes or repeating spacing can be seen, from the ground or from above. The plains have single trees and small groups. Towards a biome border the trees thin out or mix over some tens of blocks.
- Two neighbouring trees of one type rarely look the same: trunk height, crown size and crown outline vary from tree to tree, and crowns are slightly uneven. Each type stays recognisable. Forests mix young, usual and a few towering trees.
- A sapling grows into a tree of its own type, wherever the player plants it on suitable ground (`BLOCKS.md`). A planted tree does not need its home biome.

## How biomes change with the world

- Height changes a biome. High ground is bare stone in the mountains, and the tops of the mountains are covered in snow.
- Snow follows the climate. Every place has a climate, set by its biome and its height: the higher a place lies, the colder it is. Snow lies where the climate is cold enough, so the snow line is a height above which the land is white, and its edge is ragged, not flat. The climate rule and its numbers are data in `game-mechanics/BIOMES.md` (Climate and snow).
- Water shapes biomes. Seas, lakes and coasts have their own surface blocks. Rivers run through the land along its valleys, and the mountains hold lakes high up (`WORLD.md`).
- Underground, caves and ravines are the same in every biome (`WORLD.md`).
- After generation, biomes stay where they are. Only the player changes the blocks in them.

## Names and data

- Biome names follow `ORIGINALITY.md`.
- The list of biomes is data in `game-mechanics/BIOMES.md`, which the operator writes. Which flowers grow in which biome is data in `game-mechanics/FLOWERS.md`.

## Open questions

- Does the desert hold any plant away from its oases, such as a dry shrub, or none?
- Does a sapling grow anywhere it is planted on suitable ground, as this file says, or only in a biome that suits its tree type?
- Should a tree type ever grow outside its home biomes, rarely, so that the borders blend?
- Does wheat grow wild anywhere, so the player can find it without seeds from high grass? (Potatoes and carrots grow wild in patches, `WORLD.md`, Terrain.)
- How thick does the snow lie where world generation places it (`BLOCKS.md`)?
- Does world generation place snow on the leaves of trees that stand where snow lies (`BLOCKS.md`)?
- What is the ground of the conifer forest: grass block over dirt, as in the forest, or something else?
- Which creatures live in the conifer forest and in the desert?

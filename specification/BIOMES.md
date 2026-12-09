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

The MVP has only the few biomes needed for the terrain in `WORLD.md`:

- **Plains:** flat to gently rolling land with grass and a few trees.
- **Forest:** land with many trees.
- **Desert:** dry land with sand on the surface and few plants.
- **Mountains:** high, steep land with bare stone on top.
- **Ocean and beach:** water above the sea floor, and a sand shore where land meets it.

The exact list, and what each one holds, are data in `GAME-SPEC.md`, which the operator writes. Weather, creatures and food are not part of the MVP; they are in `proposals/`.

## How biomes change with the world

- Height changes a biome. High ground is bare stone in the mountains.
- Water shapes biomes. Seas, lakes and coasts have their own surface blocks.
- Underground, caves and ravines are the same in every biome (`WORLD.md`).
- After generation, biomes stay where they are. Only the player changes the blocks in them.

## Names and data

- Biome names are our own and are recorded in `FEATURE-NAMES.md` (`ORIGINALITY.md`). Plain words such as forest, desert or plains may be used to describe a biome.
- The list of biomes is data in `GAME-SPEC.md`, which the operator writes.

## Open questions

- Is snow, with cold biomes, part of the MVP, or are all MVP biomes without snow?
- Are rivers part of the MVP?
- Does the first release have biomes underground and in the sea, or only on land? (Carried from the former file.)

## Sources

- Operator brief, 2026-12-09 (biomes like those of the reference game, in our own words), and the MVP decision of the operator.
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

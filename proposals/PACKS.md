# Asset packs

Status: proposal, not in the MVP. Refine here before it moves into `specification/`; it moves only after the operator approves it.

Depends on (MVP feature): blocks and items with textures and icons (BLOCKS.md, ITEMS.md).

This file states what texture, icon and music packs can and cannot do.

## What packs replace

- Texture packs, icon packs and music packs can replace every built-in asset.
- Texture packs can replace block, item, creature and interface textures.
- Icon packs can replace item, in-game display and menu icons.
- Music packs can replace background music and sound effects.

## What packs never do

- Packs change how the game looks and sounds, and nothing else.
- Packs never change gameplay or the world.
- A pack holds no code that runs in the game.
- Two players with different packs can play in the same world on the same server.
- A server never requires a player to use a pack.

## Broken packs

- A broken or incomplete pack never crashes the game. The built-in asset is used instead and the problem is reported by name.

## Licences

- Packs state a licence, and packs follow the same originality and licence goals as built-in assets.

## Sources

- The former root specification file, agreed by the operator on 2026-12-09 (section Asset packs).
- Operator brief, 2026-12-09.

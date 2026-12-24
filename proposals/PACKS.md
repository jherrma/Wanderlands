# Asset packs

Status: proposal, not in the MVP. Refine here before it moves into `specification/`; it moves only after the operator approves it.

Depends on (MVP feature): blocks and items with textures and icons (BLOCKS.md, ITEMS.md).

This file states what asset packs (texture, icon and music packs) can and cannot do. Feature packs, which add new content, are the other kind of pack (`FEATURE-PACKS.md`).

## What asset packs replace

- Texture packs, icon packs and music packs are asset packs. Together they can replace every built-in asset.
- Texture packs can replace block, item, creature and interface textures.
- Icon packs can replace item, in-game display and menu icons.
- Music packs can replace background music and sound effects.

## What asset packs never do

- Asset packs change how the game looks and sounds, and nothing else.
- Asset packs never change gameplay or the world. They add no block or item kinds; only feature packs do that (`FEATURE-PACKS.md`).
- An asset pack holds no code that runs in the game.
- Every asset is looked up in the active asset packs in their order of priority, and falls back to that of the base game or feature pack that defines the kind.
- A pack's manifest names its id, version, name, author, licence and the assets it replaces.
- Two players with different asset packs can play in the same world on the same server.
- A server never requires a player to use an asset pack.

## Broken asset packs

- A broken or incomplete asset pack never crashes the game. The built-in asset is used instead and the problem is reported by name.

## Licences

- Asset packs state a licence, and they follow the same originality and licence goals as built-in assets.

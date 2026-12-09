# Controls

This file states the controls of the player and the block highlight, as goals. The keys and buttons named here are goals, not an implementation; the player may later change them. It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `GAME-SPEC.md`, which the operator writes.

## Movement

- W, A, S and D move the player forwards, left, backwards and right. Space makes the player jump.
- The player cannot step up a one-block rise by walking; the player must jump. The exception is stairs, which the player can walk up. Stairs are not yet a block of the MVP list; they are an open question in `BLOCKS.md`.
- Holding shift keeps the player from walking off an edge.
- Control makes the player duck (crouch).
- The same input gives the same movement on every platform (`PLATFORMS.md`, `PLAYER.md`).

## Breaking and placing

- The left mouse button breaks the block the player points at (`PLAYER.md`).
- The right mouse button places a block against the block the player points at (`PLAYER.md`).

## Block highlight and crosshair

- The block that the centre of the screen points at, within reach, gets a small black border. The border is drawn only on the faces of the block that the player can see.
- The centre of the screen shows a small crosshair.

## Open questions

- Which controls do the other platforms use, such as a touch screen or a game controller (`PLATFORMS.md`)?
- Which keys open the inventory, change the item in hand and drop an item?
- Which key makes the player run, and is there a key to fly in creative mode (`GAME-MODES.md`)?
- Can the player change the keys?

## Sources

- Operator decision, 2026-12-09 (controls and block highlight).
- Spec writer's own design, inspired by the reference game; no reference material was read or copied.

# Creatures

Status: proposal, not in the MVP. Refine here before it moves into `specification/`; it moves only after the operator approves it.

Depends on (MVP feature): world generation and biomes (WORLD.md, BIOMES.md) and the player's health (PLAYER.md).

This file states what creatures do in the world and how difficulty changes them.

## Kinds of creature

- **Friendly creatures** never attack the player. Many can be a source of food (`specification/FOOD-AND-HUNGER.md`) or materials.
- **Neutral creatures** leave the player alone until the player or a friend of theirs is attacked, then fight back.
- **Hostile creatures** attack the player on sight.
- Each kind of creature has its own look, sounds, movement and behaviour. The list of creatures and their numbers are data in `GAME-SPEC.md`.

## Where creatures appear

- Creatures appear in the biomes that suit them (`BIOMES.md`).
- Friendly creatures appear mainly on the surface, in daylight biomes that suit them, and stay in the world once they are there.
- Hostile creatures appear in the dark: at night in the open, and in caves and other unlit places at any time (`WORLD.md`). Light that the player places keeps them from appearing nearby.
- Hostile creatures far from every player may vanish, so the world does not fill up with them.

## What creatures do

- Creatures walk, swim (`specification/FLUIDS.md`), climb or fly as suits their kind, and move around blocks instead of through them.
- Creatures can be hurt and can die. When a creature dies, it may drop items (`ITEMS.md`).
- In multiplayer the server decides where creatures appear, where they go and what damage they deal. Every player sees the same creatures in the same places.

## Difficulty

- On peaceful, no hostile creatures appear, and the ones already in the world vanish (`specification/DIFFICULTY.md`).
- On easy, medium and hard, hostile creatures appear. A harder level never has fewer of them than an easier one, and they never deal less damage.
- Difficulty does not change friendly creatures.
- How many creatures appear and how much damage they deal at each level are numbers in `GAME-SPEC.md`.

## Open questions

- Can players breed or tame friendly creatures in the first release?

## Sources

- Operator brief, 2026-12-09 (difficulty changes enemy creatures).
- The kinds of creature and where they appear: spec writer's own design, inspired by the reference game; no reference material was read or copied.

# Graphics

Status: proposal, not in the MVP. Refine here before it moves into `specification/`; it moves only after the operator approves it.

Depends on (MVP feature): the world and its blocks (WORLD.md, BLOCKS.md) and PLATFORMS.md.

This file states how the game must look and run across very different computers, and which graphics settings the player gets.

## Scale

- The game is playable on a low-end computer: an old machine with integrated graphics and no separate graphics card. On such a machine, with the lowest settings, the game runs smoothly enough to play, and every part of the gameplay is available.
- The game uses the power of a high-end graphics card when one is present. With the highest settings on a top-end card, the world looks clearly better than on lower settings: the player sees farther, light and shadows look richer, and the picture is sharper.
- Low-end play comes first. A graphics feature that makes the game unplayable on a low-end machine at the lowest settings is not acceptable.

## Ray tracing

- The highest tier, above all other settings, adds ray tracing: light, shadows and reflections that follow how light really travels.
- This tier is optional. It is offered only on hardware that supports it, and the game is complete without it.
- It is the lowest-priority item of the whole graphics goal. Every other goal in this file comes first.

## Presets

- The game offers a small set of presets that run from lowest to highest. A preset sets every graphics setting at once.
- On first start, the game picks a preset that suits the machine. The player can change it at any time.
- After picking a preset, the player can still change each setting on its own.

## Settings

Each setting below says what it changes for the player. The set may grow, but every setting must say what the player gains and what it costs in speed.

- **View distance:** how far the player can see the world. Farther shows more of the landscape but needs more power.
- **Light and shadow quality:** how soft, detailed and accurate light and shadows look. Higher looks more natural; lower keeps the game fast on weak machines.
- **Render resolution:** how sharp the picture is compared to the screen. Lower makes the picture softer but faster; the interface stays sharp.
- **Smooth edges:** removes jagged edges on block outlines. Costs speed on weak machines.
- **Effects:** clouds, weather, particles and similar detail. Lower shows fewer of them, so weak machines stay fast.
- **Frame rate limit:** caps how many pictures per second the game draws, to save power and heat, or leaves it free.
- **Interface scale:** how large menus and text appear. Pixel text always stays crisp.

## Rules for every setting

- Graphics settings change only what the player sees and how fast the game runs. They never change what happens in the world, the rules, or the result of any action.
- One player's settings never affect other players.
- A changed setting takes effect at once, or the game says that a restart is needed.
- The block look stays crisp at every setting: settings change light, distance and detail, never the pixel style of the art.

## Platforms

- Every platform offers the lowest preset and plays the same world in the same way (`PLATFORMS.md`).
- A platform may offer fewer of the highest settings when its hardware or browser cannot support them.

## Open questions

- Which old machine counts as the low-end reference, and what smallest frame rate counts as playable on it?
- Which settings and tiers does the web build offer, and does it ever offer ray tracing?

## Sources

- Operator brief, 2026-12-09: playable on a low-end computer, uses a top-end graphics card when present (the operator named a current top-end consumer card as the example), ray tracing as the least important part. The operator named view distance, lighting and resolution as examples of settings, not as a fixed list.
- The set of settings, the presets and the rules for settings: spec writer's own design; no reference material was read or copied.

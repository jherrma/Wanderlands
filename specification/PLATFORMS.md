# Platforms

This file states where the game runs.

## Goals

- The game runs on Windows, macOS and Linux. It has no web version.
- A change that breaks one of these platforms is not acceptable for release.
- The same world plays the same on every platform: the same seed gives the same terrain, and the same rules give the same results.
- Platforms may differ in how the world looks, never in how the world plays.
- The three-platform goal is a standing requirement. It applies to the MVP too.
- The controls are the same on every platform (`CONTROLS.md`). The keyboard and the mouse are the default. A game controller is supported on every one of the three platforms, with the same layout on each. Controls for a touch screen come later.
- The controllers that must work have two sticks, two triggers, two bumpers, four face buttons and a d-pad.

## Speed

- The game plays smoothly on a computer with integrated graphics, and uses the power of a strong graphics card when there is one.
- With the **Low** preset it reaches the target frame rate on the weak reference machine. The machine, the frame rate and the view distance are data in `game-mechanics/GRAPHICS.md`.

## Open questions


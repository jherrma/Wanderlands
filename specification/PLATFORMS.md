# Platforms

This file states where the game runs.

## Goals

- The game runs on Windows, macOS, Linux and the web.
- A change that breaks one of these platforms is not acceptable for release.
- The same world plays the same on every platform: the same seed gives the same terrain, and the same rules give the same results.
- Platforms may differ in how the world looks, never in how the world plays. The web version draws no shadows and does not offer the shadows setting (`MENUS.md`, Settings).
- The four-target goal is a standing requirement. It applies to the MVP too.
- The controls are the same on every platform (`CONTROLS.md`). The keyboard and the mouse are the default. A game controller is supported on every one of the four platforms, with the same layout on each. Controls for a touch screen come later.

## Open questions

- Which controllers must work: only controllers with two sticks, two triggers, two bumpers, four face buttons and a d-pad, or also controllers with fewer buttons, or two halves used together as one controller? What happens when a controller lacks a button the layout needs?

# Code structure

This file states the shape the game's code must have: the tree of `src/` and the ideas the tree rests on. It states ideas, not a map. It does not say which area holds which feature, and it does not say which area may use which.

## The tree

```
src/
├── the entry point      Starts the game. Nothing else.
├── the library root     The list of areas. Holds nothing of its own.
├── the start            Puts the game together: the one place that names every area.
├── foundations          A few small files, each one small thing that every area may use.
└── one folder per area  Everything of an area is inside its folder.
```

- The code is a set of areas. An area is one part of the game, such as blocks, the player or the menus.
- Each area has one folder directly under `src/`. The folder is named as the specification names that part of the game.
- Everything that belongs to an area is inside its folder. Nothing of an area lies beside its folder or in another area's folder.
- The areas are side by side at the top level. The directory tree alone shows which parts the game has.
- A foundation is one small thing that many areas need and that needs none of them. Foundations are single files at the top level. A foundation that grows beyond one small thing becomes an area.
- The library root lists the areas and holds nothing else.
- Exactly one place names every area. It puts the areas together into the running game. No area names that place.

## How the game is started

- All game code is in the library. The binary holds no game code.
- The entry point does one thing: it asks the library to start the game.
- The library never uses anything from the binary.
- Each area offers one way to join the running game. The start uses that one way for every area, so adding an area to the game is one line in one place.
- Tests can reach every part of the game through the library, without the binary.

## Areas own their features

- The area is the unit of ownership. Every piece of code belongs to exactly one area or is a foundation.
- A feature belongs to one area: the area that owns its rule. Its data, its rules and its tests are found there.
- A feature that seems to belong to two areas is placed in one of them, and the other area uses it. It is never split across both and never copied.
- A value or a rule is stated in one place. Other areas use it from there and do not repeat it.
- A part of the game that fits no area becomes a new area. Adding an area changes no other area.
- A kind of thing, such as a block kind, is added by adding to the area that owns it, without changes to the areas that only use such kinds.

## Dependency direction

- When one area uses another, the use points one way. If area A uses area B, then B does not use A, neither directly nor through other areas.
- There are no cycles: not between areas, not between the files inside an area, and not when the tests are counted.
- Foundations use no area.
- The rules and data of the game do not depend on how the game is shown, heard, stored or put together. Drawing, sound, menus, saving and the start depend on the rules and data, never the other way round.
- An area uses as few other areas as it needs.
- Which area uses which is not written in this file. It is read from the code, and it may change during development as long as the goals in this section hold.

## Registries

- An area that has kinds, such as kinds of blocks, items or creatures, owns one registry of them: the set of kinds the running game knows.
- A registry has one way to add a kind. The base game adds its own kinds that way.
- Code that works with kinds asks the registry. It does not name single kinds where a rule over all kinds is meant.
- A registry checks what it is given. A wrong or repeated entry is refused with an error that names where it came from.

## Packs

- Packs reach the game at two points only: the asset lookup and the registries.
- An asset pack is one more source that the asset lookup asks. Code asks for an asset by its logical name and cannot tell which source gave it.
- A feature pack adds its kinds to the registries in the same way the base game adds its own. Code cannot tell a pack's kind from a built-in kind except by its namespace.
- Reading packs is the work of one area. No other area reads a pack.
- The areas that hold rules and data do not know that packs exist. They see only their registry and the asset lookup.
- Packs can be added to the game later without moving code.

## What stays true when the code changes

- Moving code between files or areas does not change what the game does.
- A new feature or a changed feature is placed by the ideas in this file, and this file does not change for it.
- This file changes only when the tree itself or one of its ideas changes.

## Open questions

- Does a part of the game that is planned but has no code yet get its folder already, or only when its first code is written?

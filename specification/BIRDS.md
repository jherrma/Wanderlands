# Birds

This file states the small wild birds that live in the trees: what the player sees and hears of them. Origin: original. Numbers are data in `game-mechanics/BIRDS.md`.

## The birds

- Four kinds of day bird: the sparrow, the robin, the blackbird and the blue tit. One night bird: the owl.
- Each kind has its own look and its own voice. Its look is in the style of the other creatures (`MOBS.md`). Birds are small beside the player.
- Birds are real creatures in the world: they can be seen, pointed at, hit and killed. A killed bird drops nothing.

## When they come and go

- Day birds appear at dawn, in the crowns of trees near a player, and leave at dusk. A new world has its day birds from the start. A player who comes near trees later in the day finds day birds there too.
- At dusk there is a slight chance that an owl appears in a tree near a player. It leaves at dawn.
- Where there are no trees, no birds appear.
- Birds are saved with the world (`WORLD.md`).

## How they behave

- A bird sits in a tree for a while, then flies to another.
- A bird flies off when the player comes close or hurts it.
- A bird whose seat is broken away flies to another. One that finds no tree flies away and is gone.
- Flying birds do not fly through blocks.

## What the player hears

- A sitting bird calls now and then: the day birds chirp, the owl hoots. A flying bird does not call.
- Each call comes from where the bird sits, and is heard from farther off than the sounds of blocks and steps.
- A bird that is hit or killed makes a sound of its own.

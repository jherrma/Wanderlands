# Sound

This file states what the player hears in the MVP: which events make a sound, how the sounds relate to each other, and that every sound is our own. Origin: original. The loudness, length, reach and variety of each group of sounds are data in `game-mechanics/SOUND.md`.

## Goals

- Every sound is our own, made for this game (`ORIGINALITY.md`), or permissively licensed and credited (`PRODUCT.md`).
- A sound in the world sounds like the real thing it belongs to: stone sounds like stone, wood like wood, grass like grass, water like water. No sound in the world is a plain tone or a beep. Interface sounds are short, soft and plain.
- Every block sounds like its material. Steps, breaking and placing use the sounds of the block's material. Which block has which material is data in `game-mechanics/SOUND.md`.
- Sounds heard over and over while building and mining are dull and soft, never sharp, so that they stay pleasant for hours. Stone, logs and planks sound solid: no rubble, grit or crumbling, and no hollow ring for wood. Logs sound deeper and heavier than planks, and both keep a woody tone that tells them from stone.
- Placing a block, of any material, makes a very dull and heavy sound.
- Each group of sounds has a fixed loudness relative to the others, so that no group drowns the rest. A hit that lands is the loudest sound of play; steps and interface sounds are among the quietest.
- A sound that is heard often does not sound like one recording played again and again. Each such sound has several variants, and each time it plays it varies a little in pitch and loudness.
- A sound in the world comes from where it happens. The player hears it from its direction and quieter the farther away it is, and does not hear it beyond the reach of its group.
- Interface sounds, the pickup, eating and the player being hurt are heard as the player's own: at the same loudness wherever the player looks.
- While the game is paused, no new sound starts in the world. Sounds of the interface still play.
- The player can set the loudness of all sounds in the settings, from silent to full (`MENUS.md`). The starting value is in `game-mechanics/SOUND.md`. A change applies at once.
- The MVP has no music and no background sound of wind, water or caves.

## Which events make a sound

These are the events of the MVP that make a sound, by group. A creature's sounds come with that creature.

- **Interface.** Pressing a button in a menu. Opening and closing the inventory, the workbench and the furnace.
- **Steps.** The player's and the creatures' steps on a block, by the material of the block under their feet. Landing on a block after a fall or a jump.
- **Blocks.** Hitting a block while it is being broken, by its material, again and again until it breaks. A block breaking, by its material; glass shatters. A block being placed, by its material. A fence gate and a wooden door opening and closing. A chest opening and closing: a sound of its own, like an old wooden door creaking, not that of the inventory, the workbench or the furnace. Everyone near the chest hears it from the chest; a large chest makes one sound, not two. A lever, a button and a pressure plate (`SIGNALS.md`).
- **Items.** Picking up an item (`ITEMS.md`). A tool or a sword wearing out and breaking (`TOOLS-AND-WEAPONS.md`). Eating, bite by bite, while it lasts (`FOOD-AND-HUNGER.md`). Filling and emptying a bucket.
- **Hits.** A hit that lands on the player or on a creature (`TOOLS-AND-WEAPONS.md`). The player being hurt, by any source of damage (`TOOLS-AND-WEAPONS.md`, the damage rule). An arrow being shot, and an arrow hitting.
- **Water.** The player or a creature falling into water. Swimming. The player's eyes going under the water's surface, and coming back out (`FLUIDS.md`).
- **Fire and lava.** A fire crackling while it burns (`FIRE.md`). Lava bubbling now and then. Lava and water meeting and hardening, with a hiss (`FLUIDS.md`).
- **Fishing.** Casting the line, the hook landing in water, and a fish biting (`ITEMS.md`).
- **Creatures.** Each kind of creature has its own sounds: a sound it makes now and then, a sound when it is hurt and a sound when it dies (`MOBS.md`). A creature that attacks up close makes a sound as it strikes, before the hit lands (`MOBS.md`, Attacking); the archer's is the arrow being shot. The cackler laughs before its blast, and the blast has a sound of its own. The murkling's sound while it hunts is its chitter, which it makes besides its sound now and then.

## Sounds of nature

- By day, while the player is near trees, birds chirp now and then.
- By night, while the player is near trees, an owl calls now and then.
- By night, while the player is near high grass, crickets chirp.
- These sounds come from where the trees and the high grass are, are quiet, and stop when the player moves away.

## Open questions

- None open in this section.

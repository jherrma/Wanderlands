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
- The MVP has no background sound of wind, water or caves.

## Music

### The game's music

- The game comes with a small soundtrack of its own: one theme for the main menu and a few calm tracks for play in the world.
- The main menu theme is played in the main menu and its submenus, and nowhere else. No other track is played there. It plays again and again without silence between.
- In the world, tracks play one after another with a stretch of silence between them. Music goes on while the game is paused.
- Music never starts or stops abruptly. A track fades in as it starts and fades out as it ends. Music that stops early, because the player enters or leaves a world or switches it off, fades out. The main menu theme repeats without a fade between its rounds.

### The player's own music

- The data folder (`WORLD.md`, Saves) holds a music folder. The player puts music files into it, also in folders within it, and the game plays them in the world among its tracks.
- The game plays files in the OGG Vorbis, MP3, FLAC and WAV formats.
- The game reads the music folder when it starts and when the player chooses **Refresh music** in the settings.
- A file that cannot be played, because it is broken, too large or of another kind, is passed over and never crashes the game.
- The player's music is heard only by the player, also in a world with others.

### Shuffle

- Tracks in the world are always played shuffled. The game's tracks and the player's tracks, those of the two that are on, form one pool.
- Every track of the pool is played once before any track is played again, and no track is played twice in a row. A track added by a refresh joins the tracks still to be played. A track that is gone or switched off is left out.

### Settings

- In the **Sound** section (`MENUS.md`, Settings), the player can switch the game's music and their own music on or off, each on its own. Both are on for a new player.
- The game's music includes the main menu theme. With the game's music off, the main menu is silent. With nothing in the pool, the world has no music.
- The player sets the loudness of music apart from the loudness of sounds.
- The section names the music folder and holds **Refresh music**.
- A change applies at once: a track whose source is switched off stops.
- Music that an asset pack adds counts as the game's music (`PACKS.md`).

## Which events make a sound

These are the events of the MVP that make a sound, by group. A creature's sounds come with that creature.

- **Interface.** Pressing a button in a menu. Opening and closing the inventory, the workbench and the furnace.
- **Steps.** The player's and the creatures' steps on a block, by the material of the block under their feet. Landing on a block after a fall or a jump.
- **Blocks.** Hitting a block while it is being broken, by its material, again and again until it breaks. A block breaking, by its material; glass shatters. A block being placed, by its material. A fence gate and a wooden door opening and closing. A chest opening and closing: a sound of its own, like an old wooden door creaking, not that of the inventory, the workbench or the furnace. Everyone near the chest hears it from the chest; a large chest makes one sound, not two. While others are in the world, a chest that closes because a player opens the game menu sounds too. A lever, a button and a pressure plate (`SIGNALS.md`).
- **Items.** Picking up an item (`ITEMS.md`). A tool or a sword wearing out and breaking (`TOOLS-AND-WEAPONS.md`). Eating, bite by bite, while it lasts (`FOOD-AND-HUNGER.md`). Filling and emptying a bucket.
- **Hits.** A hit that lands on the player or on a creature (`TOOLS-AND-WEAPONS.md`). The player being hurt, by any source of damage (`TOOLS-AND-WEAPONS.md`, the damage rule). An arrow being shot, and an arrow hitting.
- **Water.** The player or a creature falling into water. Swimming. The player's eyes going under the water's surface, and coming back out (`FLUIDS.md`).
- **Fire and lava.** A fire crackling while it burns (`FIRE.md`). Lava bubbling now and then. Lava and water meeting and hardening, with a hiss (`FLUIDS.md`).
- **Fishing.** Casting the line, the hook landing in water, and a fish biting (`ITEMS.md`).
- **Creatures.** Each kind of creature has its own sounds: a sound it makes now and then, a sound when it is hurt and a sound when it dies (`MOBS.md`). A creature that attacks up close makes a sound as it strikes, before the hit lands (`MOBS.md`, Attacking); the archer's is the arrow being shot. The cackler laughs before its blast, and the blast has a sound of its own. The murkling's sound while it hunts is its chitter, which it makes besides its sound now and then.

## Sounds of nature

- Birds and owls are creatures, heard where they sit (`BIRDS.md`). There is no birdsong without a bird.
- Crickets are not in the MVP.

## Open questions

- None open in this section.

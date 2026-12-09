# Creatures

This file states which creatures live in the MVP world, where and when they appear and vanish, how they move, flee, attack and die, what they drop, and how difficulty and game mode change them. It is part of the MVP (`SPECIFICATION.md`). The exact list of creatures and every number, such as how many appear, how fast they move and how much they hurt, are data in `GAME-SPEC.md`, which the operator writes and which does not exist yet.

How damage, health and death work for the player and for creatures alike is stated once, in `TOOLS-AND-WEAPONS.md` (the damage rule). This file only says what each creature does.

## Kinds of creature

- **Friendly creatures** never attack. They are animals the player can hunt for food. The word "friendly" is used instead of "peaceful", so that they are not confused with the peaceful difficulty level (`DIFFICULTY.md`).
- **Hostile creatures** belong to the dark. They attack the player when they notice them.
- Every kind of creature has its own look, its own sounds and its own way of moving, so the player can tell the kinds apart by sight and by ear.
- The names below are our own or plain words for real animals (`ORIGINALITY.md`, `FEATURE-NAMES.md`).

## The MVP creatures

These are goals; the full list and every number are data in `GAME-SPEC.md`.

### Friendly creatures

origin: reference (animals hunted for food). The deer and the hare are our own choice of animals.

- **Deer.** A slender, long-legged animal of the plains and the forest (`BIOMES.md`), usually seen in small groups. It wanders and grazes. It is shy: when a player runs towards it and comes close, it bolts away. Killed, it drops meat.
- **Hare.** A small, quick animal of the plains, the desert and the low slopes of the mountains, usually seen alone or in pairs. It hops about and stops often. It is very shy: it bolts as soon as any player comes close, walking or running. Killed, it drops less meat than a deer.

### Hostile creatures

origin: reference (creatures of the dark that attack the player). The gloomer and the murkling, their looks, names and behaviour are original.

- **Gloomer.** A hunched creature about the player's height, that shuffles along slowly and strikes hard at close range. It appears at night in the open and in dark places underground at any time. It makes a low sound now and then, so the player can hear it coming before it is near.
- **Murkling.** A small, fast creature of the deep dark, about half the player's height. It appears only underground, in unlit caves and ravines (`WORLD.md`), often in a small group. It scurries and leaps at the player and bites; each bite hurts less than a gloomer's blow. Because it is small, it can follow the player through a gap one block high. It makes a sharp chittering sound while it hunts.

## Where and when creatures appear

### Friendly creatures

- Friendly creatures appear on the surface of the biomes that suit them, on grass block, grass or sand, in daylight places with room to stand. They never appear in caves, in ravines or in water.
- They are placed when a part of the land is first made, in small groups, so a player who travels finds them.
- They stay in the world: they never vanish on their own, and they are saved with the world (`WORLD.md`). A friendly creature leaves the world only by dying.
- Whether new friendly creatures appear later, so that hunting does not empty the land, is an open question below.

### Hostile creatures

- Hostile creatures appear only in the dark: in the open at night, and in caves, ravines and other unlit places at any time of day (`WORLD.md`).
- Light keeps them away. No hostile creature appears on a block lit by a torch (`BLOCKS.md`) or by daylight. A player who lights up an area makes it safe from new hostile creatures. How much light is enough is data in `GAME-SPEC.md`.
- They appear around the player, never right next to the player and never far away. They appear only on a solid block, with room for their size, and never in water.
- Only a limited number of hostile creatures are near the player at any time, so the dark is dangerous but never crowded. The limit is data in `GAME-SPEC.md` and depends on the difficulty (`DIFFICULTY.md`).
- Each kind appears where it belongs: the gloomer in the open at night and underground, the murkling only underground.

## Where creatures vanish

- A hostile creature far from the player vanishes, so the world does not fill up with them. A hostile creature that has not come near the player for a long while may also vanish.
- At dawn, a gloomer that stands in daylight in the open fades away over a short time. A gloomer in a dark place stays.
- Hostile creatures are not kept when their part of the world is unloaded or the world is saved and loaded: they vanish, and the dark makes new ones.
- When the world's difficulty is peaceful, every hostile creature vanishes at once (`DIFFICULTY.md`).
- A creature that vanishes drops nothing. Only death gives drops.

## How creatures move

- Creatures walk on blocks. They are stopped by solid blocks, fall when nothing is below, and climb a one-block step, as the player does (`PLAYER.md`). They never pass through a solid block.
- Creatures find their way around blocks to where they want to go. When there is no way, they stay or wander instead of pushing against a wall.
- Friendly creatures avoid walking off a high drop and avoid walking into water on their own.
- A creature that ends up in water swims at the surface and makes for the nearest shore (`FLUIDS.md`). Flowing water pushes creatures as it pushes the player.
- No MVP creature flies, climbs walls, digs, or breaks or places blocks. Creatures never change the world.
- Creatures do not walk through each other or through the player; they push each other aside a little.

## Wandering and fleeing

- A friendly creature that is not disturbed wanders slowly around where it is, stops, grazes and looks about. It keeps to its own area and does not travel far.
- A friendly creature flees when it is hurt: it runs away from whatever hurt it, faster than it wanders, for a short while, and then calms down and wanders again.
- The deer and the hare also flee before they are hurt, when a player comes close as stated above.
- Friendly creatures never fight back.

## Attacking

- A hostile creature notices the player when the player is within a certain distance and in its sight. It does not see through solid blocks. It also notices a player who hurts it.
- When it has noticed the player, it follows them, finding its way around blocks, and attacks when it is close enough to reach them.
- An attack is a hit as stated in the damage rule (`TOOLS-AND-WEAPONS.md`). How much each kind of creature hurts is data in `GAME-SPEC.md` and depends on the difficulty (`DIFFICULTY.md`).
- Before each hit the player can see the creature strike, and can hear it.
- A hostile creature gives up when the player gets far enough away or stays out of its sight for a while, and then wanders in the dark.
- Hostile creatures attack only the player. They never attack friendly creatures or each other.

## Health and death

- Every creature has health. The player hurts a creature by hitting it with the hand, a tool or a weapon (`TOOLS-AND-WEAPONS.md`). Creatures are also hurt by long falls. How damage lowers health is the damage rule in `TOOLS-AND-WEAPONS.md`; the amounts are data in `GAME-SPEC.md`.
- A creature that is hurt shows it at once, by sight and by sound, and is pushed back a little.
- When a creature's health runs out, it dies. The player sees it fall and fade away, and it leaves its drops where it died as items to pick up (`ITEMS.md`).
- A creature dies only when its health runs out. It never dies by vanishing, and vanishing never gives drops.

## What creatures drop

- **Deer and hare** drop **meat**, a food (`ITEMS.md`, `FOOD-AND-HUNGER.md`). A deer gives more meat than a hare. The MVP has no cooking, so meat is eaten as it is.
- **Gloomer and murkling** drop only items that already have a use in the MVP, and not every time. Which items and how often is data in `GAME-SPEC.md`. Whether hostile creatures should drop an item of their own is an open question below.
- Drops are the same whatever killed the creature: the hand, a tool, a weapon or a fall.

## Difficulty

- On peaceful, no hostile creatures appear, and every hostile creature in the world vanishes when the world is set to peaceful (`DIFFICULTY.md`).
- On easy, medium and hard, hostile creatures appear. A harder level never has fewer of them than an easier one, and they never hurt the player less.
- Difficulty does not change friendly creatures: where they appear, how many there are, how they behave and what they drop are the same on every level.
- Difficulty does not change how much the player hurts a creature.
- How many hostile creatures appear and how much they hurt at each level are numbers in `GAME-SPEC.md`.

## Game modes

- Friendly creatures appear and behave the same in survival and in creative mode (`GAME-MODES.md`).
- Whether hostile creatures appear in creative mode, and whether they attack a player in creative mode, is not decided. It depends on the open questions in `GAME-MODES.md` (whether the player can be hurt and whether difficulty applies in creative mode). See the open questions below.

## Rules

- Creatures are part of the world: the friendly creatures, their places and their health are saved with the world (`WORLD.md`).
- In multiplayer, the server decides where creatures appear, where they go, what they attack and how much they hurt (`MULTIPLAYER.md`). Every player sees the same creatures in the same places.
- The same creatures behave the same way on every platform (`PLATFORMS.md`).

## Open questions

- Do new friendly creatures appear after the land is made, for example by slowly returning to empty land or by breeding, so that hunting does not empty a region? Without this, meat runs out where the player hunts, and the apple stays the one food that always comes back (`FOOD-AND-HUNGER.md`).
- Can players breed or tame friendly creatures in the MVP? (Carried from the former proposal.)
- Does the MVP have neutral creatures, which leave the player alone until they are hurt and then fight back? The former proposal had them; this file has none.
- Do hostile creatures appear in creative mode, and do they attack a player in creative mode? (`GAME-MODES.md`)
- Should a hostile creature drop an item of its own, and if so, what is it used for? An item with no use breaks the rule that every item has a purpose (`ITEMS.md`).
- Must the friendly creatures placed with new land be the same for the same seed, as the terrain is (`WORLD.md`)?
- Does a creature's health come back over time, as the player's does?
- Can creatures run out of air under water, or does swimming at the surface keep them safe?
- Does meat need a downside because it is eaten raw, for example filling less hunger than it will once cooking exists (`proposals/FOOD-AND-MEOWLANDS-FEATURES.md`)?
- Does the gloomer fade at dawn, as this file says, or does it stay and look for shade? The operator confirms.
- Does the ocean have a creature in the MVP, such as fish that the player can catch for food?

## Sources

- Operator decision, 2026-12-09: creatures (friendly and hostile) are part of the MVP.
- Operator brief, 2026-12-09 (difficulty changes enemy creatures; peaceful has no hostile creatures).
- The former proposal `proposals/MOBS.md` (removed; its goals are restated here).
- The deer, hare, gloomer and murkling and their behaviour: spec writer's own design, inspired by the reference game; no reference material was read or copied. No Meowlands material was used.

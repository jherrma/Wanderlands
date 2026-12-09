# Creatures

This file states which creatures live in the MVP world, where and when they appear and vanish, how they move, flee, attack and die, what they drop, how the player breeds and tames them, and how difficulty and game mode change them. It is part of the MVP (`SPECIFICATION.md`). The exact list of creatures and every number, such as how many appear, how fast they move and how much they hurt, are data in `GAME-SPEC.md`, which the operator writes and which does not exist yet.

How damage, health and death work for the player and for creatures alike is stated once, in `TOOLS-AND-WEAPONS.md` (the damage rule). This file only says what each creature does.

## Kinds of creature

- **Friendly creatures** never attack. They are animals the player can hunt for food. The word "friendly" is used instead of "peaceful", so that they are not confused with the peaceful difficulty level (`DIFFICULTY.md`).
- **Neutral creatures** leave the player alone until the player hurts them; then they fight back. The wolf is the one neutral creature of the MVP.
- **Hostile creatures** belong to the dark. They attack the player when they notice them.
- Every kind of creature has its own look, its own sounds and its own way of moving, so the player can tell the kinds apart by sight and by ear.
- The names below are our own or plain words for real animals (`ORIGINALITY.md`, `FEATURE-NAMES.md`).

## The MVP creatures

These are goals; the full list and every number are data in `GAME-SPEC.md`.

### Friendly creatures

origin: reference (animals hunted for food, sheep that give wool, fish in the sea). The deer and the hare are our own choice of animals.

- **Deer.** A slender, long-legged animal of the plains and the forest (`BIOMES.md`), usually seen in small groups. It wanders and grazes. It is shy: when a player runs towards it and comes close, it bolts away. Killed, it drops raw meat.
- **Hare.** A small, quick animal of the plains, the desert and the low slopes of the mountains, usually seen alone or in pairs. It hops about and stops often. It is very shy: it bolts as soon as any player comes close, walking or running. Killed, it drops less raw meat than a deer.
- **Sheep.** A woolly, calm animal of the plains and the low slopes of the mountains, usually seen in small flocks. It wanders and grazes and is not shy. The player takes its wool with scissors without killing it (`ITEMS.md`). Killed, it drops raw meat and wool.
- **Fish.** One kind of fish lives in the sea (`BIOMES.md`). It swims about in the water and never leaves it. The player catches or kills it, and it gives a food (`FOOD-AND-HUNGER.md`). Which food that is, and how the player catches it, are open questions below.

### Neutral creatures

origin: reference (a wild animal that fights back when hurt and can be tamed).

- **Wolf.** A grey, lean animal of the forest and the low slopes of the mountains, usually seen in small packs. It roams more widely than the friendly creatures and leaves the player alone. When the player hurts it, it fights back: it follows and bites the player who hurt it, as a hostile creature attacks (see Attacking below), until that player gets far enough away or it calms down. Killed, it drops bones (`ITEMS.md`).
- A wolf is tamed by giving it bones (see Taming below).
- How much health a wolf has and how much its bite hurts are open numbers in `GAME-SPEC.md`.

### Hostile creatures

origin: reference (creatures of the dark that attack the player). The gloomer and the murkling, their looks, names and behaviour are original.

- **Gloomer.** A hunched creature about the player's height, that shuffles along slowly and strikes hard at close range. It appears at night in the open and in dark places underground at any time. It makes a low sound now and then, so the player can hear it coming before it is near.
- **Murkling.** A small, fast creature of the deep dark, about half the player's height. It appears only underground, in unlit caves and ravines (`WORLD.md`), often in a small group. It scurries and leaps at the player and bites; each bite hurts less than a gloomer's blow. Because it is small, it can follow the player through a gap one block high. It makes a sharp chittering sound while it hunts.

## Where and when creatures appear

### Friendly and neutral creatures

- Friendly creatures of the land and wolves appear on the surface of the biomes that suit them, on grass block, grass or sand, in daylight places with room to stand. They never appear in caves, in ravines or in water.
- The fish appears only in the water of the sea.
- They are placed when a part of the land is first made, in small groups, so a player who travels finds them.
- New friendly creatures also appear in the world from time to time, so that hunting does not empty the land for good. How often is data in `GAME-SPEC.md`.
- They stay in the world: they never vanish on their own, and they are saved with the world (`WORLD.md`). A friendly or neutral creature leaves the world only by dying.

### Hostile creatures

- Hostile creatures appear only in the dark: in the open at night, and in caves, ravines and other unlit places at any time of day (`WORLD.md`).
- Light keeps them away. No hostile creature appears on a block lit by a torch or a burning furnace (`BLOCKS.md`) or by daylight. A player who lights up an area makes it safe from new hostile creatures. How much light is enough is data in `GAME-SPEC.md`.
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

- Creatures of the land walk on blocks. They are stopped by solid blocks, fall when nothing is below, and climb a one-block step, as the player does (`PLAYER.md`). They never pass through a solid block.
- Creatures find their way around blocks to where they want to go. When there is no way, they stay or wander instead of pushing against a wall.
- Friendly creatures avoid walking off a high drop and avoid walking into water on their own.
- A creature of the land that ends up in water swims at the surface and makes for the nearest shore (`FLUIDS.md`). Flowing water pushes creatures as it pushes the player.
- The fish swims in the water and stays in it.
- No MVP creature flies, climbs walls, digs, or breaks or places blocks. Creatures never change the world.
- Creatures do not walk through each other or through the player; they push each other aside a little.

## Wandering and fleeing

- A friendly creature that is not disturbed wanders slowly around where it is, stops, grazes and looks about. It keeps to its own area and does not travel far.
- A friendly creature flees when it is hurt: it runs away from whatever hurt it, faster than it wanders, for a short while, and then calms down and wanders again.
- The deer and the hare also flee before they are hurt, when a player comes close as stated above.
- Friendly creatures never fight back.

## Following wheat

- When the player holds wheat in hand, nearby friendly creatures of the land follow the player, keeping close to them. While they follow the wheat they are not shy: the deer and the hare do not bolt from the player who holds it.
- When the player puts the wheat away, or moves too far from them, they stop following and wander again. How near "nearby" is, is data in `GAME-SPEC.md`.

## Breeding

origin: reference (breeding animals by feeding them).

- The player breeds friendly creatures of the land by feeding them wheat. When two creatures of the same kind have each been fed wheat, they come together and a new creature of their kind appears next to them. Each feeding uses up one wheat.
- A creature that has bred cannot breed again for a while. How long is data in `GAME-SPEC.md`.
- A bred creature is a friendly creature like any other: it stays in the world and is saved with it.

## Taming

origin: reference (taming a wild animal).

- The player tames a wolf by giving it bones. Each bone given is used up. Whether one bone is enough, or how many it takes, is data in `GAME-SPEC.md`.
- A wolf that has been tamed shows it by its look. It belongs to the player who tamed it: it follows that player, never attacks them, and never vanishes.
- A wolf that is already fighting the player cannot be tamed until it has calmed down.
- Only wolves can be tamed in the MVP.

## Attacking

- A hostile creature notices the player when the player is within a certain distance and in its sight. It does not see through solid blocks. It also notices a player who hurts it.
- When it has noticed the player, it follows them, finding its way around blocks, and attacks when it is close enough to reach them.
- A wild wolf attacks in the same way, but only a player who hurt it.
- An attack is a hit as stated in the damage rule (`TOOLS-AND-WEAPONS.md`). How much each kind of creature hurts is data in `GAME-SPEC.md`; for hostile creatures it depends on the difficulty (`DIFFICULTY.md`).
- Before each hit the player can see the creature strike, and can hear it.
- A hostile creature gives up when the player gets far enough away or stays out of its sight for a while, and then wanders in the dark.
- Hostile creatures attack only the player. They never attack friendly creatures or each other.

## Health and death

- Every creature has health. The player hurts a creature by hitting it with the hand, a tool or a weapon (`TOOLS-AND-WEAPONS.md`). Creatures are also hurt by long falls and by running out of air under water (see Air below). How damage lowers health is the damage rule in `TOOLS-AND-WEAPONS.md`; the amounts are data in `GAME-SPEC.md`.
- A creature's health comes back slowly over time, up to its maximum. How fast is data in `GAME-SPEC.md`.
- A creature that is hurt shows it at once, by sight and by sound, and is pushed back a little.
- When a creature's health runs out, it dies. The player sees it fall and fade away, and it leaves its drops where it died as items to pick up (`ITEMS.md`).
- A creature dies only when its health runs out. It never dies by vanishing, and vanishing never gives drops.

## Air

- Creatures of the land have air, as the player does (`FLUIDS.md`). While a creature's head is under water, its air runs down; when the air is empty, it is hurt over time and can drown. A creature that swims at the surface keeps its head out of the water and does not drown.
- How long a creature's air lasts is data in `GAME-SPEC.md`.

## What creatures drop

- **Deer and hare** drop **raw meat**, a food (`ITEMS.md`, `FOOD-AND-HUNGER.md`). A deer gives more raw meat than a hare.
- **Sheep** drop **raw meat** and **wool** when killed. Scissors take wool from a living sheep without killing it (`ITEMS.md`).
- **Fish** give a food (see The MVP creatures above).
- **Wolves** drop **bones** (`ITEMS.md`).
- **Gloomer and murkling** drop only **bones**, for now, and not every time. How often is data in `GAME-SPEC.md`.
- Drops are the same whatever killed the creature: the hand, a tool, a weapon, a fall or drowning.

## Difficulty

- On peaceful, no hostile creatures appear, and every hostile creature in the world vanishes when the world is set to peaceful (`DIFFICULTY.md`).
- On easy, medium and hard, hostile creatures appear. A harder level never has fewer of them than an easier one, and they never hurt the player less.
- Difficulty does not change friendly creatures: where they appear, how many there are, how they behave and what they drop are the same on every level.
- Difficulty does not change how much the player hurts a creature.
- How many hostile creatures appear and how much they hurt at each level are numbers in `GAME-SPEC.md`.

## Game modes

- Friendly and neutral creatures appear and behave the same in survival and in creative mode (`GAME-MODES.md`).
- Hostile creatures appear in creative mode as the difficulty allows, as in survival (`DIFFICULTY.md`), but they cannot hurt a player in creative mode (`GAME-MODES.md`). Whether they still notice and follow such a player is an open question in `GAME-MODES.md`.

## Rules

- Creatures are part of the world: the friendly and neutral creatures, their places, their health, whether a sheep has its wool, and which player tamed a wolf are saved with the world (`WORLD.md`).
- In multiplayer, the server decides where creatures appear, where they go, what they attack and how much they hurt (`MULTIPLAYER.md`). Every player sees the same creatures in the same places.
- The same creatures behave the same way on every platform (`PLATFORMS.md`).

## Open questions

- Must the friendly creatures placed with new land be the same for the same seed, as the terrain is (`WORLD.md`)?
- Which food does the fish give: raw meat, or a food of its own (`FOOD-AND-HUNGER.md`)?
- How does the player catch a fish: by hitting it, by hand from the water, or with a tool? What happens to a fish that ends up out of the water?
- Does the fish follow wheat and breed like the friendly creatures of the land?
- Does a bred creature start young and grow up, or appear full-grown?
- Does a sheep's wool grow back after it is taken with scissors? (How long is a number for `GAME-SPEC.md`.)
- Which colour is wool, and does the MVP have wool of more than one colour?
- Does a tamed wolf only follow its player, or does it also fight the creatures that attack that player? Can a tamed wolf be told to stay?
- Do wolves appear on peaceful, and does the difficulty change how hard a wolf bites?
- Do wolves hunt friendly creatures?

## Sources

- Operator decision, 2026-12-09: creatures (friendly and hostile) are part of the MVP.
- Operator brief, 2026-12-09 (difficulty changes enemy creatures; peaceful has no hostile creatures).
- The former proposal `proposals/MOBS.md` (removed; its goals are restated here).
- Operator answers, 2026-12-09 (open questions): hostile creatures appear by difficulty in creative mode but cannot hurt the player; the furnace gives light and cooks food.
- Operator answers, 2026-12-09 (second round): new friendly creatures appear from time to time; friendly creatures are bred with wheat and follow a player who holds wheat; wolves are neutral, fight back when hurt, are tamed with bones and drop bones; hostile creatures drop only bones for now; a creature's health comes back over time; creatures can drown; the gloomer fades at dawn; one fish in the sea gives food; sheep give wool, taken with scissors without killing.
- The deer, hare, gloomer and murkling and their behaviour, and where the sheep and the wolf live and how they behave: spec writer's own design, inspired by the reference game; no reference material was read or copied. No Meowlands material was used.

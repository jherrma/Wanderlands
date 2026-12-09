# Creatures

This file states which creatures live in the MVP world, where and when they appear and vanish, how they move, flee, attack and die, what they drop, how the player breeds and tames them, and how difficulty and game mode change them. It is part of the MVP (`SPECIFICATION.md`). The exact list of creatures and every number, such as how many appear, how fast they move and how much they hurt, are data in `GAME-SPEC.md`, which the operator writes and which does not exist yet.

How damage, health and death work for the player and for creatures alike is stated once, in `TOOLS-AND-WEAPONS.md` (the damage rule). This file only says what each creature does.

## Kinds of creature

- **Friendly creatures** never attack. They are animals the player can hunt for food. The word "friendly" is used instead of "peaceful", so that they are not confused with the peaceful difficulty level (`DIFFICULTY.md`).
- **Neutral creatures** leave the player alone until the player hurts them; then they fight back. The wolf is the one neutral creature of the MVP.
- **Hostile creatures** belong to the dark. They attack the player when they notice them, and they fight back when attacked.
- Every kind of creature has its own look, its own sounds and its own way of moving, so the player can tell the kinds apart by sight and by ear.
- The names below are our own or plain words for real animals (`ORIGINALITY.md`, `FEATURE-NAMES.md`).

## The MVP creatures

These are goals; the full list and every number are data in `GAME-SPEC.md`.

### Friendly creatures

origin: reference (farm animals hunted for food, sheep that give wool, chickens that lay eggs, fish in the sea).

The friendly animals of the land in the MVP are the cow, the pig, the sheep and the chicken. Besides them, one kind of fish lives in the sea.

- **Cow.** A large, calm animal of the plains and the forest (`BIOMES.md`), usually seen in small herds. It wanders and grazes. Killed, it drops raw beef (`ITEMS.md`).
- **Pig.** A stout, calm animal of the plains and the forest, usually seen in small groups. It wanders and roots about. Killed, it drops raw pork.
- **Sheep.** A woolly, calm animal of the plains and the slopes of the mountains (`BIOMES.md`), usually seen in small flocks. It wanders and grazes. The player takes its wool with scissors without killing it (`ITEMS.md`), and the wool grows back over time. Wool is white: the MVP has wool of one colour only, for now. Killed, it drops wool and raw mutton (mutton is the sheep's meat; `ITEMS.md`, `FOOD-AND-HUNGER.md`).
- **Chicken.** A small bird of the land, of the plains and the forest, usually seen in small groups. It walks about and pecks at the ground. It does not fly (see How creatures move). Now and then it lays an egg, which appears next to it as an item to pick up (`ITEMS.md`). Killed, it drops raw chicken.
- **Fish.** One kind of fish lives in the sea (`BIOMES.md`). It is a creature of the sea: it swims about in the water and never leaves it on its own. A fish that is out of the water dies. Killed, it drops the fish item, the same food that the fishing rod catches (`ITEMS.md`).
- **The fish creature is not the caught fish.** The fish item that the player catches with a fishing rod comes from the rod, not from this creature (`ITEMS.md`). Catching a fish with the rod does not take a fish creature out of the sea, and the fish creature is not needed nearby for a catch. The fish creature is a second source of the same item: it drops it when it dies.

### Young creatures

origin: reference (young animals that grow up).

- Every friendly creature has a young form: a smaller version of its kind. It looks like the grown-up creature of its kind, but cuter and smaller, with a head that is larger in proportion to its body. A creature born from breeding starts young (see Breeding below).
- Young creatures may also appear in the wild, among the creatures placed with new land and those that appear from time to time (see Where and when creatures appear). How many of them are young is an open number in `GAME-SPEC.md`.
- A young creature drops nothing when it dies, and it cannot breed.
- A young creature grows up over time into a full-grown creature of its kind. How long that takes is an open number in `GAME-SPEC.md`.

### Neutral creatures

origin: reference (a wild animal that fights back when hurt and can be tamed).

- **Wolf.** A grey, lean animal of the forest and the slopes of the mountains, usually seen in small packs. It roams more widely than the friendly creatures and leaves the player alone. It does not hunt: it never attacks friendly creatures on its own (a tamed wolf joins in when its player attacks one; see Taming). When the player hurts it, it fights back, on every difficulty level, peaceful included: it follows and bites the player who hurt it, and its bite damages the player by the damage rule (`TOOLS-AND-WEAPONS.md`), as a hostile creature attacks (see Attacking below), until that player gets far enough away or it calms down. Killed, it drops bones (`ITEMS.md`).
- A wolf is tamed by giving it bones (see Taming below).
- How much health a wolf has and how much its bite hurts are open numbers in `GAME-SPEC.md`. The difficulty does not change how hard a wolf bites (see Difficulty below).

### Hostile creatures

origin: reference (creatures of the dark that attack the player, one of them from a distance with arrows). The gloomer and the murkling, their looks, names and behaviour are original.

- **Gloomer.** A hunched creature about the player's height, that shuffles along slowly and strikes hard at close range. It appears at night in the open and in dark places underground at any time. It makes a low sound now and then, so the player can hear it coming before it is near.
- **Murkling.** A small, fast creature of the deep dark, about half the player's height. It appears only underground, in unlit caves and ravines (`WORLD.md`), often in a small group. It scurries and leaps at the player and bites; each bite hurts less than a gloomer's blow. Because it is small, it can follow the player through a gap one block high. It makes a sharp chittering sound while it hunts.
- **Archer.** origin: reference. Its name is "archer". A hostile creature that carries a bow and shoots arrows at the player from a distance. An arrow is an item that the archer shoots (`ITEMS.md`); an arrow that hits the player hurts them by the damage rule (`TOOLS-AND-WEAPONS.md`). The player can see the archer draw and hear it shoot, and can see the arrow fly, so the player can dodge it or take cover behind a block. An arrow does not pass through solid blocks. Killed, the archer drops string (`ITEMS.md`). Arrows that the archer shot stay in the world where they come to rest, and the player can pick them up (`ITEMS.md`; see Arrows below). It appears where the light falls low enough, like every hostile creature (see Where and when creatures appear), and it fades in daylight like every hostile creature (see Where creatures vanish). Its look is decided in an issue, not in this spec; how far it shoots and how much an arrow hurts are open numbers in `GAME-SPEC.md`.

## Where and when creatures appear

### Friendly and neutral creatures

- Friendly creatures of the land and wolves appear on the surface of the biomes that suit them, on grass block, grass or sand, in daylight places with room to stand. They never appear in caves, in ravines or in water.
- The fish appears only in the water of the sea.
- They are placed when a part of the land is first made, in small groups, so a player who travels finds them.
- New friendly creatures also appear in the world from time to time, so that hunting does not empty the land for good. How often is data in `GAME-SPEC.md`.
- Creatures are not decided by the seed, as the terrain is (`WORLD.md`); this holds for those placed with new land too. Where creatures appear and how many appear are not linked to the seed: the same seed need not give the same creatures in the same places.
- They stay in the world: they never vanish on their own, and they are saved with the world (`WORLD.md`). A friendly or neutral creature leaves the world only by dying.

### Hostile creatures

- Hostile creatures appear only where the light level falls below a certain value, and only when the difficulty is easy or higher (`DIFFICULTY.md`). The archer follows the same rule. That value is an open number in `GAME-SPEC.md`.
- So they appear in the open at night, and in caves, ravines and other unlit places at any time of day (`WORLD.md`).
- Light keeps them away. No hostile creature appears on a block that a torch, a burning furnace (`BLOCKS.md`) or daylight lights above that value. A player who lights up an area makes it safe from new hostile creatures.
- They appear around the player, never right next to the player and never far away. They appear only on a solid block, with room for their size, and never in water.
- Only a limited number of hostile creatures are near the player at any time, so the dark is dangerous but never crowded. The limit is data in `GAME-SPEC.md` and depends on the difficulty (`DIFFICULTY.md`).
- Each kind appears where it belongs: the gloomer in the open at night and underground, the murkling only underground, and the archer wherever the light level is low enough, in the open at night and underground alike.

## Where creatures vanish

- A hostile creature far from the player vanishes, so the world does not fill up with them. A hostile creature that has not come near the player for a long while may also vanish.
- In daylight, every hostile creature that stands in the open, the gloomer, the murkling and the archer alike, fades away over a short time. They fade one after another, not all at once, with some randomness in when each one goes. A hostile creature in a dark place stays. The timing and its randomness are open numbers in `GAME-SPEC.md`.
- Hostile creatures are not kept when their part of the world is unloaded or the world is saved and loaded: they vanish, and the dark makes new ones.
- When the world's difficulty is peaceful, every hostile creature vanishes at once (`DIFFICULTY.md`).
- A creature that vanishes drops nothing. Only death gives drops.

## Arrows

- An arrow that the archer shot stays in the world where it comes to rest, whether it missed or not, and the player can pick it up like any item (`ITEMS.md`).
- An arrow that misses sticks in the block it hit, and stays there until the player picks it up or it disappears.
- An arrow that is not picked up disappears after some time. How long is an open number in `GAME-SPEC.md`.
- Arrows lying in the world are not part of a saved game: they are not saved with the world and are gone when it is loaded again (`WORLD.md`).

## How creatures move

- Creatures of the land walk on blocks. They are stopped by solid blocks, fall when nothing is below, and climb a one-block step, as the player does (`PLAYER.md`). They never pass through a solid block.
- A fence is too high for any creature to jump over (`BLOCKS.md`), so the player can pen animals in with fences. No creature can pass through or jump over a closed fence gate, as with a fence (`BLOCKS.md`). Creatures can walk through an open fence gate.
- Creatures find their way around blocks to where they want to go. When there is no way, they stay or wander instead of pushing against a wall.
- Friendly creatures avoid walking off a high drop and avoid walking into water on their own.
- A creature of the land that ends up in water swims at the surface and makes for the nearest shore (`FLUIDS.md`). Flowing water pushes creatures as it pushes the player.
- The fish swims in the water and stays in it.
- No MVP creature flies, climbs walls, digs, or breaks or places blocks. Creatures never change the world.
- Creatures do not walk through each other or through the player; they push each other aside a little.

## Wandering and fleeing

- A friendly creature that is not disturbed wanders slowly around where it is, stops, grazes and looks about. It keeps to its own area and does not travel far.
- A friendly creature tries to run away when it is attacked: it runs away from whatever hurt it, faster than it wanders, for a short while, and then calms down and wanders again.
- Friendly creatures never fight back. Hostile creatures and wild wolves fight back when attacked (see Attacking).

## Pointing at a creature

- The creature that the crosshair points at, within reach, is highlighted in the same way as a block (`CONTROLS.md`), so the player can see which creature an action will reach.
- The player uses an item on a creature with the right mouse button while pointing at it (`CONTROLS.md`): feeding wheat or wheat seeds, giving bones to a wolf, making a tamed wolf sit or stand up again, and taking wool with scissors.

## Following wheat

- When the player holds wheat in hand, nearby friendly creatures of the land follow the player, keeping close to them.
- When the player puts the wheat away, or moves too far from them, they stop following and wander again. How near "nearby" is, is data in `GAME-SPEC.md`.
- The fish does not follow the player.

## Breeding

origin: reference (breeding animals by feeding them).

- The player breeds friendly creatures of the land by feeding them wheat, and the fish by feeding it wheat seeds (`ITEMS.md`). The player feeds a creature by pointing at it and using the right mouse button with the food in hand (see Pointing at a creature). Each feeding uses up one wheat or one wheat seeds.
- When two creatures of the same kind have each been fed, they come together and a young creature of their kind appears next to them (see Young creatures).
- Only full-grown creatures breed. A young creature cannot breed.
- A creature that has bred cannot breed again for a while. How long is data in `GAME-SPEC.md`.
- A bred creature is a friendly creature like any other: it stays in the world and is saved with it.

## Taming

origin: reference (taming a wild animal).

- The player tames a wolf by giving it bones, with the right mouse button while pointing at it. Each bone given is used up. Whether one bone is enough, or how many it takes, is data in `GAME-SPEC.md`.
- A wolf that has been tamed shows it by its look. It belongs to the player who tamed it: it never attacks that player, and never vanishes.
- A tamed wolf follows its player wherever the player goes.
- A tamed wolf helps its player fight. When a creature attacks the player, or the player attacks a creature, the player's tamed wolf attacks that creature too. This includes a friendly creature that the player attacks.
- A sitting wolf does not join in. Only a tamed wolf that is not sitting helps its player fight.
- The player makes a tamed wolf sit by pointing at it and using the right mouse button. A sitting wolf stays where it is and does not follow. Using the right mouse button on a sitting wolf again makes it stand up, and it follows its player again.
- A wolf that is already fighting the player cannot be tamed until it has calmed down.
- Only wolves can be tamed in the MVP.

## Attacking

- A hostile creature notices the player when the player is within a certain distance and in its sight. It does not see through solid blocks. It also notices a player who hurts it.
- When it has noticed the player, it follows them, finding its way around blocks, and attacks when it is close enough to reach them. The archer attacks from a distance by shooting arrows, and needs a clear line of flight to the player.
- A wild wolf attacks in the same way, but only a player who hurt it, on every difficulty level, peaceful included. A tamed wolf that is not sitting attacks a creature that attacks its player or that its player attacks, a friendly creature included (see Taming).
- A hostile creature fights back when it is attacked: it attacks whatever attacked it, a tamed wolf included. A friendly creature that is attacked tries to run away instead (see Wandering and fleeing).
- An attack is a hit as stated in the damage rule (`TOOLS-AND-WEAPONS.md`). How much each kind of creature hurts is data in `GAME-SPEC.md`; for hostile creatures it depends on the difficulty (`DIFFICULTY.md`).
- Before each hit the player can see the creature strike, and can hear it.
- A hostile creature gives up when the player gets far enough away or stays out of its sight for a while, and then wanders in the dark.
- Hostile creatures seek out only the player. They never attack friendly creatures or each other; the one exception is fighting back against what attacked them, such as a tamed wolf. Wolves do not hunt friendly creatures on their own; a tamed wolf attacks one only when its player attacks it.

## Health and death

- Every creature has health. The player hurts a creature by hitting it with the hand, a tool or a weapon (`TOOLS-AND-WEAPONS.md`). Creatures are also hurt by long falls and by running out of air under water (see Air below). How damage lowers health is the damage rule in `TOOLS-AND-WEAPONS.md`; the amounts are data in `GAME-SPEC.md`.
- A creature's health comes back slowly over time, up to its maximum. How fast is data in `GAME-SPEC.md`.
- A creature that is hurt shows it at once, by sight and by sound, and is pushed back a little.
- When a creature's health runs out, it dies. The player sees it fall and fade away, and it leaves its drops where it died as items to pick up (`ITEMS.md`).
- A creature dies only when its health runs out. It never dies by vanishing, and vanishing never gives drops.
- A fish out of the water dies.

## Air

- Creatures of the land have air, as the player does (`FLUIDS.md`). While a creature's head is under water, its air runs down; when the air is empty, it is hurt over time and can drown. A creature that swims at the surface keeps its head out of the water and does not drown.
- How long a creature's air lasts is data in `GAME-SPEC.md`.

## What creatures drop

- **Cows** drop **raw beef**, **pigs** drop **raw pork** and **chickens** drop **raw chicken**, foods (`ITEMS.md`, `FOOD-AND-HUNGER.md`).
- **Chickens** also lay **eggs** now and then while alive (see The MVP creatures above). How often is data in `GAME-SPEC.md`.
- **Sheep** drop **wool** and **raw mutton** when killed. Scissors take wool from a living sheep without killing it, and the wool grows back (`ITEMS.md`).
- The **fish** creature drops the **fish** item, a food (`ITEMS.md`, `FOOD-AND-HUNGER.md`). The same item also comes from the fishing rod. How many is data in `GAME-SPEC.md`.
- **Young creatures** drop nothing.
- **Wolves** drop **bones** (`ITEMS.md`).
- **Hostile creatures** drop **bones**, for now, and not every time. The **archer** drops **string** besides. How often and how many are data in `GAME-SPEC.md`.
- Drops are the same whatever killed the creature: the hand, a tool, a weapon, a fall or drowning.

## Difficulty

- On peaceful, no hostile creatures appear, and every hostile creature in the world vanishes when the world is set to peaceful (`DIFFICULTY.md`).
- On easy, medium and hard, hostile creatures appear where the light level is low enough (see Where and when creatures appear). A harder level never has fewer of them than an easier one, and they never hurt the player less.
- Difficulty does not change friendly creatures: where they appear, how many there are, how they behave and what they drop are the same on every level.
- Wolves appear on every level, peaceful included, and a wolf that the player hurts fights back on every level, peaceful included.
- Difficulty does not change how hard a wolf bites: a wolf's bite hurts the same on every level.
- Difficulty does not change how much the player hurts a creature.
- How many hostile creatures appear and how much they hurt at each level are numbers in `GAME-SPEC.md`.

## Game modes

- Friendly and neutral creatures appear and behave the same in survival and in creative mode (`GAME-MODES.md`).
- Hostile creatures appear in creative mode as the difficulty allows, as in survival (`DIFFICULTY.md`), but they cannot hurt a player in creative mode (`GAME-MODES.md`). Whether they still notice and follow such a player is an open question in `GAME-MODES.md`.

## Rules

- Creatures are part of the world: the friendly and neutral creatures, their places, their health, whether they are young, whether a sheep has its wool, which player tamed a wolf and whether it sits are saved with the world (`WORLD.md`).
- In multiplayer, the server decides where creatures appear, where they go, what they attack and how much they hurt (`MULTIPLAYER.md`). Every player sees the same creatures in the same places.
- The same creatures behave the same way on every platform (`PLATFORMS.md`).

## Open questions

- None open in this section.

## Sources

- Operator decision, 2026-12-09: creatures (friendly and hostile) are part of the MVP.
- Operator brief, 2026-12-09 (difficulty changes enemy creatures; peaceful has no hostile creatures).
- The former proposal `proposals/MOBS.md` (removed; its goals are restated here).
- Operator answers, 2026-12-09 (open questions): hostile creatures appear by difficulty in creative mode but cannot hurt the player; the furnace gives light and cooks food.
- Operator answers, 2026-12-09 (second round): new friendly creatures appear from time to time; friendly creatures are bred with wheat and follow a player who holds wheat; wolves are neutral, fight back when hurt, are tamed with bones and drop bones; hostile creatures drop only bones for now; a creature's health comes back over time; creatures can drown; the gloomer fades at dawn; one fish in the sea; sheep give wool, taken with scissors without killing.
- Operator answers, 2026-12-09 (third round): the MVP animals are cows, pigs, sheep and chickens (this replaces the deer and the hare of the earlier draft); cows drop raw beef, pigs raw pork, chickens raw chicken, and chickens lay eggs; the fish gives no food for now, is caught with a fishing rod, dies out of the water, does not follow, and breeds with wheat seeds; every friendly creature has a young form that grows up; wool grows back and is white only for now; a hostile archer shoots arrows and drops string, and hostile creatures drop bones; a tamed wolf follows its player everywhere, attacks whatever attacks its player, and sits when right-clicked; wolves appear on peaceful and do not hunt; wolves live in forests and on mountain slopes, sheep on plains and mountain slopes; fences cannot be jumped over; right click on a highlighted creature feeds, tames and makes a wolf sit, and each feeding or taming uses one wheat or one bone.
- Operator answers, 2026-12-09 (fourth round): cows, pigs and chickens live in plains and forests; a killed sheep drops wool and mutton; a caught fish is an item from the fishing rod, and the fish creature of the sea is not its source; young creatures may appear in the wild, drop nothing and cannot breed; hostile creatures, the archer included, appear when the light level falls below a value, on easy or higher; the archer is named "archer"; the player can pick up its arrows; a sitting wolf stands up when right-clicked again; hostile creatures fight back when attacked and friendly creatures try to run away; a hurt wolf fights back on peaceful.
- Operator answers, 2026-12-09 (fifth round): the fish creature drops the fish item; young creatures look like their grown-up kind, cuter and smaller, with a larger head for their body; hostile creatures fade in sunlight one after another, with some randomness; the archer's look is decided in an issue; shot arrows stay in the world, can be picked up, disappear after some time and are not saved; a wolf's bite damages the player; a tamed wolf helps the player fight; creatures cannot pass through a closed fence gate.
- Operator answers, 2026-12-09 (sixth round): a missed arrow sticks in the block it hit; a tamed wolf also joins in when the player attacks a friendly creature, and only when it is not sitting; the difficulty does not change how hard a wolf bites; creatures need not spawn the same for the same seed, and where and how many appear are not linked to the seed; a closed fence gate cannot be jumped over, like a fence, and creatures can walk through an open one.
- The gloomer and murkling and their behaviour, and how the cow, pig, chicken, sheep and wolf behave: spec writer's own design, inspired by the reference game; no reference material was read or copied. No Meowlands material was used.

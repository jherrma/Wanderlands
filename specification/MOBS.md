# Creatures

This file states which creatures live in the MVP world, where and when they appear and vanish, how they move, flee, attack and die, what they drop, how the player breeds and tames them, and how difficulty and game mode change them. It is part of the MVP (`SPECIFICATION.md`). The exact list of creatures and every number, such as how many appear, how fast they move and how much they hurt, are data in `game-mechanics/CREATURES.md`, which the operator writes.

How damage, health and death work for the player and for creatures alike is stated once, in `TOOLS-AND-WEAPONS.md` (the damage rule). This file only says what each creature does.

## Kinds of creature

- **Friendly creatures** never attack. They are animals the player can hunt for food. The word "friendly" is used instead of "peaceful", so that they are not confused with the peaceful difficulty level (`DIFFICULTY.md`).
- **Neutral creatures** leave the player alone until the player hurts them; then they fight back. The wolf is the one neutral creature of the MVP.
- **Hostile creatures** belong to the dark. They attack the player when they see them, and they fight back when attacked.
- Every kind of creature has its own look, its own sounds and its own way of moving, so the player can tell the kinds apart by sight and by ear.
- The names below follow `ORIGINALITY.md`.

## The MVP creatures

These are goals; the full list and every number are data in `game-mechanics/CREATURES.md`.

### Friendly creatures

origin: reference (farm animals hunted for food, sheep that give wool, chickens that lay eggs, fish in the sea).

The friendly animals of the land in the MVP are the cow, the pig, the sheep, the chicken and the horse. Besides them, one kind of fish lives in the sea.

- **Cow.** A large, calm animal of the plains and the forest (`BIOMES.md`), usually seen in small herds. It wanders and grazes. Killed, it drops raw beef and leather (`ITEMS.md`).
- **Pig.** A stout, calm animal of the plains and the forest, usually seen in small groups. It wanders and roots about. Killed, it drops raw pork.
- **Sheep.** A woolly, calm animal of the plains and the slopes of the mountains (`BIOMES.md`), usually seen in small flocks. It wanders and grazes. The player takes its wool with scissors without killing it (`ITEMS.md`), and the wool grows back over time. Wool is white: the MVP has wool of one colour only, for now. Killed, it drops wool and raw mutton (mutton is the sheep's meat; `ITEMS.md`, `FOOD-AND-HUNGER.md`).
- **Chicken.** A small bird of the land, of the plains and the forest, usually seen in small groups. It walks about and pecks at the ground. It does not fly (see How creatures move). Now and then it lays an egg, which appears next to it as an item to pick up (`ITEMS.md`). Killed, it drops raw chicken.
- **Horse.** A tall, swift animal of the plains, usually seen in small herds. It wanders and grazes. It can be tamed, saddled and ridden (see Horses).
- **Fish.** One kind of fish lives in the sea (`BIOMES.md`). It is a creature of the sea: it swims about in the water and never leaves it on its own. A fish that is out of the water dies. Killed, it drops the fish item, the same food that the fishing rod catches (`ITEMS.md`).
- **The fish creature is not the caught fish.** The fish item that the player catches with a fishing rod comes from the rod, not from this creature (`ITEMS.md`). Catching a fish with the rod does not take a fish creature out of the sea, and the fish creature is not needed nearby for a catch. The fish creature is a second source of the same item: it drops it when it dies.

### Young creatures

origin: reference (young animals that grow up).

- Every friendly creature has a young form: a smaller version of its kind. It looks like the grown-up creature of its kind, but cuter and smaller, with a head that is larger in proportion to its body. A creature born from breeding starts young (see Breeding below).
- Young creatures may also appear in the wild, among the creatures placed with new land and those that appear from time to time (see Where and when creatures appear). How many of them are young is data in `game-mechanics/CREATURES.md`.
- A young creature drops nothing when it dies, and it cannot breed.
- A young creature grows up over time into a full-grown creature of its kind. How long that takes is data in `game-mechanics/CREATURES.md`.

### Neutral creatures

origin: reference (a wild animal that fights back when hurt and can be tamed).

- **Wolf.** A grey, lean animal of the forest and the slopes of the mountains, usually seen in small packs. It roams more widely than the friendly creatures and leaves the player alone. It does not hunt: it never attacks friendly creatures on its own (a tamed wolf joins in when its player attacks one; see Taming). When the player hurts it, it fights back, on every difficulty level, peaceful included: it follows and bites the player who hurt it, and its bite damages the player by the damage rule (`TOOLS-AND-WEAPONS.md`), as a hostile creature attacks (see Attacking below), until that player gets far enough away or it calms down. Killed, it drops bones (`ITEMS.md`).
- A wolf is tamed by giving it bones (see Taming below).
- How much health a wolf has and how much its bite hurts are data in `game-mechanics/CREATURES.md`. The difficulty does not change how hard a wolf bites (see Difficulty below).

### Hostile creatures

origin: reference (creatures of the dark that attack the player, one of them from a distance with arrows, one that explodes). The gloomer, the murkling and the cackler, their looks, names and behaviour are original.

There are four hostile creatures, and each has one thing of its own: the gloomer strikes, the archer shoots, the murkling climbs and the cackler explodes. All four can appear wherever it is dark enough (see Where and when creatures appear).

- **Gloomer.** A hunched creature the player's height, that shuffles along and strikes hard at close range. Striking is all it does. While it hunts it is faster than the player walks, so the player has to run to get away. It makes a low sound now and then, so the player can hear it coming before it is near.
- **Murkling.** A small, fast creature of the dark, low and long: less than half the player's height, and as long as the player is tall. It does not come in groups. It climbs walls (see Climbing). It scurries and leaps at the player and bites (see Leaping); each bite hurts less than a gloomer's blow. Because it is small, it can follow the player through a gap one block high, and its long body bends around corners, so it can turn in a passage one block wide. It makes a sharp chittering sound while it hunts.
- **Archer.** origin: reference. Its name is "archer". A hostile creature that carries a bow and shoots arrows at the player from a distance. An arrow is an item that the archer shoots (`ITEMS.md`); an arrow that hits the player hurts them by the damage rule (`TOOLS-AND-WEAPONS.md`). The player can see the archer draw and hear it shoot, and can see the arrow fly, so the player can dodge it or take cover behind a block. An arrow does not pass through solid blocks. Killed, the archer drops string (`ITEMS.md`). Arrows that the archer shot stay in the world where they come to rest, and the player can pick them up (`ITEMS.md`; see Arrows below). It appears where the light falls low enough, like every hostile creature (see Where and when creatures appear), and it fades in daylight like every hostile creature (see Where creatures vanish). Its look is decided in an issue, not in this spec; how far it shoots and how much an arrow hurts are data in `game-mechanics/CREATURES.md`.
- **Cackler.** A manic creature that carries its own explosive and laughs about it. Its only attack is to blow itself up (see The cackler's blast). While it hunts it is faster than the player walks, so the player has to run to get away from it. The player hears its laugh before the blast, and can get away in time. Its look, voice and laugh are our own.

## Where and when creatures appear

### Friendly and neutral creatures

- Friendly creatures of the land and wolves appear on the surface of the biomes that suit them, on grass block, grass or sand, in daylight places with room to stand. They never appear in caves, in ravines or in water.
- The fish appears only in the water of the sea.
- They are placed when a part of the land is first made, in small groups, so a player who travels finds them.
- New friendly creatures also appear in the world from time to time, so that hunting does not empty the land for good. How often is data in `game-mechanics/CREATURES.md`.
- Creatures are not decided by the seed, as the terrain is (`WORLD.md`); this holds for those placed with new land too. Where creatures appear and how many appear are not linked to the seed: the same seed need not give the same creatures in the same places.
- They stay in the world: they never vanish on their own, and they are saved with the world (`WORLD.md`). A friendly or neutral creature leaves the world only by dying.

### Hostile creatures

- Hostile creatures appear only where the light is low, and only when the difficulty is easy or higher (`DIFFICULTY.md`). The archer follows the same rule.
- Where the rules below allow, a hostile creature appears only by chance, from time to time, not all at once. The chance is data in `game-mechanics/CREATURES.md` (Creatures: appearing and vanishing).
- **The light rule.** The light level of a place is the higher of its light from the sky and its light from blocks (`BLOCKS.md`, Light). A hostile creature appears only in a place whose light level is at or below a certain value, and only where no light from blocks reaches at all. That value is data in `game-mechanics/CREATURES.md` (Creatures: appearing and vanishing).
- So they appear in the open at night, and in caves, ravines and other unlit places at any time of day (`WORLD.md`).
- Light keeps them away. No hostile creature appears in a place that a torch, a burning furnace, lava, fire or powered copper wire (`BLOCKS.md`) lights at all, or that daylight lights above that value. A player who lights up an area makes it safe from new hostile creatures.
- **The ground rule.** A hostile creature appears only on top of a solid block that is a full block with a full top: never on glass, leaves, stairs, a fence, a fence gate, a bed or any other block that does not fill its whole square, and never in water. The place where it appears has room for its size (`game-mechanics/CREATURES.md`, Creatures: sizes).
- **The distance rule.** Hostile creatures appear around the player: never within a certain distance of any player, and never farther than a certain greater distance from the nearest player. Both distances are data in `game-mechanics/CREATURES.md` (Creatures: appearing and vanishing).
- Only a limited number of hostile creatures are near the player at any time, so the dark is dangerous but never crowded. The limit is data in `game-mechanics/CREATURES.md` and depends on the difficulty (`DIFFICULTY.md`).
- No kind of hostile creature is tied to a place: the gloomer, the archer, the murkling and the cackler each appear wherever the rules above allow, in the open at night and underground alike.

## Where creatures vanish

Four rules make hostile creatures vanish. Each one applies on its own, in the case it names; whichever applies first makes the creature vanish. The distances, times and chances are data in `game-mechanics/CREATURES.md` (Creatures: appearing and vanishing).

- **Far away.** A hostile creature that is farther than the far distance from every player vanishes at once, in any light, so the world does not fill up with them.
- **Left alone.** A hostile creature that has had no player within the near distance for longer than a set time may vanish, in any light: from then on, at every tick, it vanishes with a small chance. As soon as a player comes within the near distance, the wait starts over.
- **Daylight.** In daylight, every hostile creature that stands in the open, whatever its kind, fades away over a short time, however near or far the player is. They fade one after another, not all at once, with some randomness in when each one goes. The timing and its randomness are data in `game-mechanics/CREATURES.md` (Hostile creatures: daylight fade).
  - A creature stands in the open when there is nothing but air between it and the sky. A roof protects it, and so do leaves.
  - A creature in water does not fade.
  - A creature that gets into shade or water while it is fading stops fading and stays.
- **The player returns.** origin: original. When a player returns after death, every hostile creature close to the place where that player returns vanishes at once.
- A hostile creature in a dark place, with a player within the near distance, stays: the Far away, Left alone and Daylight rules do not apply to it.
- Hostile creatures are saved with the world (`WORLD.md`). Across save and load they keep their places, their health and their state. Saving and loading never makes a hostile creature vanish; it vanishes only by the rules in this section.
- When the world's difficulty is peaceful, every hostile creature vanishes at once (`DIFFICULTY.md`).
- A creature that vanishes drops nothing. Only death gives drops.

## Arrows

- An arrow flies in an arc: it falls a little as it flies, and the archer aims higher to make up for it.
- An arrow that the archer shot stays in the world where it comes to rest, whether it missed or not, and the player can pick it up like any item (`ITEMS.md`).
- An arrow that misses sticks in the block it hit, and stays there until the player picks it up or it disappears.
- An archer that fights back against a tamed wolf shoots at that wolf. Its arrow hurts the wolf it is aimed at, taking as much health as it would take from the player on the current difficulty (`game-mechanics/TOOLS-AND-WEAPONS.md`). It flies past every other creature.
- A landed arrow is not a lasting part of the world. An arrow that is not picked up disappears some time after it comes to rest, while its chunk is loaded. How long is data in `game-mechanics/MISC.md` (Items on the ground).
- When the chunk of a landed arrow is unloaded, the arrow is removed at once. It does not wait for the chunk to load again, as other items on the ground do (`ITEMS.md`).
- Arrows lying in the world are not part of a saved game: they are not saved with the world and are gone when it is loaded again (`WORLD.md`).

## How creatures move

- Creatures of the land walk on blocks. They are stopped by solid blocks, fall when nothing is below, and climb a one-block step, as the player does (`PLAYER.md`). They can climb stairs, as the player does (`BLOCKS.md`). A placed bed is such a step: creatures climb onto it and over it. They never pass through a solid block. A long creature may reach into a wall it faces with its head or its tail.
- A fence is too high for any creature to jump over (`BLOCKS.md`), so the player can pen animals in with fences. No creature can pass through or jump over a closed fence gate, as with a fence (`BLOCKS.md`). Creatures can walk through an open fence gate.
- Creatures find their way around blocks to where they want to go. When there is no way, they stay or wander instead of pushing against a wall.
- Friendly creatures avoid walking off a high drop and avoid walking into water on their own.
- A creature of the land that ends up in water swims at the surface and makes for the nearest shore (`FLUIDS.md`). Flowing water pushes creatures as it pushes the player.
- The fish swims in the water and stays in it.
- No MVP creature flies, digs or places blocks, and only the murkling climbs walls (see Climbing). The only way a creature changes the world is the cackler's blast.
- Creatures do not walk through each other or through the player; they push each other aside a little.

## Climbing

origin: original.

- The murkling climbs straight up the side of a wall of any height and over its top, to reach the player it hunts or the place where it last saw them. A fence and a closed fence gate do not stop it.
- It climbs walls only. It does not crawl along ceilings, so an overhang it cannot get around stops it.
- The player can see that it is climbing.
- When the way on leads down a drop of more than 3 blocks, such as the other side of a wall it has climbed, it does not climb down: it jumps and takes fall damage.

## Leaping

origin: original.

- A murkling that hunts the player, or fights a tamed wolf, leaps at its target when the target is near and the way to it is clear. It leaps no higher or lower than a one-block difference in height. Between leaps it runs up and bites.
- It flies toward the place where its target was when it jumped and does not steer in the air, so the player can step aside.
- It bites on landing, only if it reaches its target.

## The cackler's blast

origin: original.

- When the cackler sees the player and has come close, it stops and laughs.
- If the player gets far enough away before the laugh ends, it calms down, does not explode and hunts again.
- Otherwise it explodes when the laugh ends. The cackler is gone and drops nothing.
- A cackler that is killed before the blast does not explode. A cackler that vanishes does not explode.
- The blast hurts the player and every creature near it, a tamed wolf included, by the damage rule (`TOOLS-AND-WEAPONS.md`), and pushes them away. It hurts more the nearer they are. The exception for a player who has just returned from death is in `PLAYER.md` (Death and return).
- The blast destroys the blocks near it. Bedrock and obsidian survive. The blocks immediately around the centre of the blast leave nothing. Every other block it destroys leaves what breaking it with the right tool gives, as items to pick up.
- What a destroyed furnace holds drops as items to pick up.
- The blast destroys the items that were lying on the ground near it, landed arrows included. The items the blast itself leaves survive it.
- Water makes no difference to the blast: under water it destroys, hurts and pushes as anywhere else.
- The blast destroys the same blocks on every difficulty level and in both game modes. In creative mode it does not hurt the player.
- A cackler that a tamed wolf attacks does not fight the wolf: its only attack stays its blast, set off by the player.

## Wandering and fleeing

- A friendly creature that is not disturbed wanders slowly around where it is, stops, grazes and looks about. It keeps to its own area and does not travel far.
- A friendly creature tries to run away when it is attacked: it runs away from whatever hurt it, faster than it wanders, for a short while, and then calms down and wanders again.
- Friendly creatures never fight back. Hostile creatures and wild wolves fight back when attacked (see Attacking).

## Pointing at a creature

- The creature that the crosshair points at, within the reach for hitting (`PLAYER.md`), is highlighted in the same way as a block (`CONTROLS.md`), so the player can see which creature an action will reach. The crosshair can point at any part of a creature's body that is seen, its head and tail included (`game-mechanics/CREATURES.md`, Creatures: hit boxes).
- The player uses an item on a creature with the right mouse button while pointing at it (`CONTROLS.md`): feeding wheat or wheat seeds, giving bones to a wolf, making a tamed wolf sit or stand up again, and taking wool with scissors.

## Following wheat

- When the player holds wheat in hand, nearby friendly creatures of the land follow the player, keeping close to them.
- When the player puts the wheat away, or moves too far from them, they stop following and wander again. How near "nearby" is, is data in `game-mechanics/CREATURES.md`.
- The fish does not follow the player.

## Breeding

origin: reference (breeding animals by feeding them).

- The player breeds friendly creatures of the land by feeding them wheat, and the fish by feeding it wheat seeds (`ITEMS.md`). The player feeds a creature by pointing at it and using the right mouse button with the food in hand (see Pointing at a creature). Each feeding uses up one wheat or one wheat seeds.
- When two creatures of the same kind have each been fed, they come together and a young creature of their kind appears next to them (see Young creatures).
- Only full-grown creatures breed. A young creature cannot breed.
- A creature that has bred cannot breed again for a while. How long is data in `game-mechanics/CREATURES.md`.
- A bred creature is a friendly creature like any other: it stays in the world and is saved with it.

## Taming

origin: reference (taming a wild animal).

- The player tames a wolf by giving it bones, with the right mouse button while pointing at it. Each bone given is used up. Whether one bone is enough, or how many it takes, is data in `game-mechanics/CREATURES.md`.
- A wolf that has been tamed shows it by its look. It belongs to the player who tamed it: it never attacks that player, and never vanishes.
- A tamed wolf follows its player wherever the player goes.
- A tamed wolf helps its player fight. When a creature attacks the player, or the player attacks a creature, the player's tamed wolf attacks that creature too. This includes a friendly creature that the player attacks.
- A player's tamed wolves never attack each other, also when the player hits one of them.
- A tamed wolf gives up on a creature that gets far from its player, or that it cannot reach for a long time.
- A sitting wolf does not join in. Only a tamed wolf that is not sitting helps its player fight.
- The player makes a tamed wolf sit by pointing at it and using the right mouse button. A sitting wolf stays where it is and does not follow. Using the right mouse button on a sitting wolf again makes it stand up, and it follows its player again.
- A wolf that is already fighting the player cannot be tamed until it has calmed down.
- Only wolves and horses can be tamed in the MVP.

## Horses

origin: reference (a tamed animal that is saddled and ridden); taming it with wheat is original.

- The player tames a horse by feeding it wheat, with the right mouse button while pointing at it. Each wheat is used up. How many it takes is data in `game-mechanics/CREATURES.md`. A tamed horse shows it by its look and never vanishes.
- Once tamed, a horse is fed wheat to breed, like the other friendly creatures.
- The player puts a saddle (`ITEMS.md`) on a tamed, grown horse by using it on the horse. A horse that is not tamed, and a young one, takes no saddle.
- Using a saddled horse with no saddle in hand mounts it. The player then steers it with the movement keys and the view, it jumps with space, and Control dismounts.
- A ridden horse is clearly faster than a running player, and climbs a step of one block without jumping.
- A saddled horse that is not ridden stays near where it was left. Ducking and using it with an empty hand takes the saddle off.
- A killed horse drops the saddle it wears.

## Attacking

- A hostile creature goes after the player only when it sees them (see Sight). When it sees the player, it follows them, finding its way around blocks, and attacks when it is close enough to reach them. The cackler attacks with its blast. The archer attacks from a distance by shooting arrows, and needs a clear line of flight to the player. It keeps its distance, draws its bow before each shot, and lowers it when the player takes cover or gets out of range.
- A wild wolf follows and attacks too, but only a player who hurt it, on every difficulty level, peaceful included. A tamed wolf that is not sitting attacks a creature that attacks its player or that its player attacks, a friendly creature included (see Taming).
- A hostile creature fights back when it is attacked: it attacks whatever attacked it, a tamed wolf included (for the cackler, see The cackler's blast). A friendly creature that is attacked tries to run away instead (see Wandering and fleeing).
- An attack is a hit as stated in the damage rule (`TOOLS-AND-WEAPONS.md`). How much each kind of creature hurts is data in `game-mechanics/CREATURES.md`; for hostile creatures it depends on the difficulty (`DIFFICULTY.md`).
- Before each hit the player can see the creature strike, and can hear it.
- A player who gets out of reach, or behind a block, before the hit lands is not hit. A creature may keep moving while it strikes.
- Hostile creatures seek out only the player. They never attack friendly creatures or each other; the one exception is fighting back against what attacked them, such as a tamed wolf. Wolves do not hunt friendly creatures on their own; a tamed wolf attacks one only when its player attacks it.

## Sight

origin: original.

The rules of this section are for hostile creatures.

- A hostile creature sees only what is in front of it, within a fixed angle like that of the player's view at its starting field of view, and no farther than its greatest view distance. It does not see through solid blocks, and for now not through glass blocks or glass panes either. Neither the player's field of view setting nor the size or shape of the screen changes what creatures see.
- A player who comes into that sight is seen, and the creature follows them.
- When it loses sight of the player, it walks to the place where it last saw them and looks around for them there.
- If it sees the player again, it follows them again. If it does not, it gives up and wanders.
- A creature that is hurt by a player it does not see turns towards where the hit came from and looks for them there, by the same rules.
- A player behind a creature, or beyond its view distance, is not seen.
- Hostile creatures ignore a player in creative mode: they do not see, follow or attack them, even when that player hurts them.

## Health and death

- Every creature has health. The player hurts a creature by hitting it with the hand, a tool or a weapon (`TOOLS-AND-WEAPONS.md`). Creatures are also hurt by long falls, by running out of air under water (see Air below), and by fire and lava (`FIRE.md`, `FLUIDS.md`). How damage lowers health is the damage rule in `TOOLS-AND-WEAPONS.md`; the amounts are data in `game-mechanics/README.md`.
- A creature's health comes back slowly over time, up to its maximum. How fast is data in `game-mechanics/CREATURES.md`.
- A creature that is hurt shows it at once, by sight and by sound, and is pushed back a little.
- When a creature's health runs out, it dies. The player sees it fall and fade away, and it leaves its drops where it died as items to pick up (`ITEMS.md`).
- A creature dies only when its health runs out, except the cackler, which is also gone when it explodes. It never dies by vanishing, and neither vanishing nor exploding gives drops.
- A fish out of the water dies.

## Air

- Creatures of the land have air, as the player does (`FLUIDS.md`). While a creature's head is under water, its air runs down; when the air is empty, it is hurt over time and can drown. A creature that swims at the surface keeps its head out of the water and does not drown.
- How long a creature's air lasts is data in `game-mechanics/CREATURES.md`.

## What creatures drop

- **Cows** drop **raw beef**, **pigs** drop **raw pork** and **chickens** drop **raw chicken**, foods (`ITEMS.md`, `FOOD-AND-HUNGER.md`).
- **Chickens** also lay **eggs** now and then while alive (see The MVP creatures above). How often is data in `game-mechanics/CREATURES.md`.
- **Sheep** drop **wool** and **raw mutton** when killed. Scissors take wool from a living sheep without killing it, and the wool grows back (`ITEMS.md`).
- The **fish** creature drops the **fish** item, a food (`ITEMS.md`, `FOOD-AND-HUNGER.md`). The same item also comes from the fishing rod. How many is data in `game-mechanics/CREATURES.md`.
- **Young creatures** drop nothing.
- **Wolves** drop **bones** (`ITEMS.md`).
- **Hostile creatures** drop **bones**, for now, and not every time. The **archer** drops **string** besides. How often and how many are data in `game-mechanics/CREATURES.md`.
- Drops are the same whatever killed the creature: the hand, a tool, a weapon, a fall or drowning. The one exception is a creature that dies while burning: it drops its meat cooked (`FIRE.md`).
- Each drop names its item by the item's full id (`ITEMS.md`).

## Difficulty

- On peaceful, no hostile creatures appear, and every hostile creature in the world vanishes when the world is set to peaceful (`DIFFICULTY.md`).
- On easy, medium and hard, hostile creatures appear where the light level is low enough (see Where and when creatures appear). A harder level never has fewer of them than an easier one, and they never hurt the player less.
- Difficulty does not change friendly creatures: where they appear, how many there are, how they behave and what they drop are the same on every level.
- Wolves appear on every level, peaceful included, and a wolf that the player hurts fights back on every level, peaceful included.
- Difficulty does not change how hard a wolf bites: a wolf's bite hurts the same on every level.
- Difficulty does not change how much the player hurts a creature.
- How many hostile creatures appear and how much they hurt at each level are numbers in `game-mechanics/CREATURES.md`.

## Game modes

- Friendly and neutral creatures appear and behave the same in survival and in creative mode (`GAME-MODES.md`).
- Hostile creatures appear in creative mode as the difficulty allows, as in survival (`DIFFICULTY.md`), but they ignore a player in creative mode (see Sight; `GAME-MODES.md`).

## Rules

- Creatures are part of the world: every creature, friendly, neutral and hostile, is saved with the world (`WORLD.md`). Hostile creatures still vanish as stated in Where creatures vanish. Arrows lying in the world are not saved (see Arrows).
- A saved creature keeps its kind, its place, the way it faces, its health and, where they apply to it: whether it is young and how far it has grown; the wait before it can breed again; whether a sheep has its wool and how long until it grows back; how long until a chicken lays its next egg; whether it is tamed, by which player, and whether it sits; whether a horse is saddled; how long it still goes on burning (`FIRE.md`, `FLUIDS.md`).
- Not kept: what a creature has noticed, is hunting or is angry at, a push it is under, how far a hostile creature has faded in daylight, its air under water and its short protection after damage. After a load it starts these anew. A creature that is dying when the world is saved is not saved and leaves no drops.
- In multiplayer, the server decides where creatures appear, where they go, what they attack and how much they hurt (`MULTIPLAYER.md`). Every player sees the same creatures in the same places.
- The same creatures behave the same way on every platform (`PLATFORMS.md`).

## Open questions

- None open in this section.

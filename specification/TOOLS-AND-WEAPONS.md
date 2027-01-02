# Tools and weapons

This file states which tools and weapons the MVP has, how the player fights with them, how they wear out, and the damage rule that the player and every creature share. It is part of the MVP (`SPECIFICATION.md`). Numbers, such as how much each weapon hurts and how much health each creature has, are data in `game-mechanics/README.md`, which the operator writes.

The tools themselves, what each one breaks and the tool tiers are in `ITEMS.md`. How tools and weapons are crafted is in `RECIPES.md`. The creatures are in `MOBS.md`.

## Tools and weapons in the MVP

These are goals; the full list and every number are data in `game-mechanics/README.md`.

- **Tools.** The pickaxe, the shovel, the axe and the hoe, each in six materials: wood, stone, copper, iron, gold and diamond (`ITEMS.md`). Tools are for breaking blocks; the hoe is for working soil. Besides these, the scissors, made in iron only, take wool from a sheep without killing it, the lighter starts fire, and the fishing rod catches fish (`ITEMS.md`).
- **Pickaxe tiers.** A pickaxe of a better material gives the drop of harder blocks (`ITEMS.md`, Tool tiers). The diamond pickaxe is the only tool that mines obsidian: broken with it, obsidian drops itself. The hand and every other tool, the other pickaxes included, break obsidian with no drop (`BLOCKS.md`, Breaking rules).
- **Sword.** The one weapon of the MVP, in the same six materials. That is six swords. A sword is for hitting creatures. origin: reference (a crafted hand weapon in material tiers).
- A sword used on blocks works like the hand. Every tool hurts a creature it hits, by its kind and material (see Hit damage). The axe hurts creatures too. The hoe is not a weapon: it hurts a creature no more than the hand does.
- Tools and weapons are carried in the inventory and used from the hotbar like any item (`ITEMS.md`). A player switches between them by choosing the hotbar slot.
- The player has no bow or other weapon that strikes from a distance in the MVP (whether one is wanted is an open question below), and no shield. One hostile creature, the archer, shoots arrows at the player from a distance (`MOBS.md`).

## Sword tiers

- A sword of a better material hurts more. From weakest to strongest: wood, stone, iron, diamond.
- A gold sword hurts as much as a wood sword.
- A copper sword hurts as much as a stone sword.
- Every sword hurts more than the hand, and more than a pickaxe, a shovel or a hoe of the same material. An axe hurts more than a sword of the same material.
- How much each sword hurts is data in `game-mechanics/TOOLS-AND-WEAPONS.md`.

## Hit damage

- Each tool and each sword deals a hit damage that grows with its material: a better material never hurts less. A gold tool or sword hurts as much as the wood one of the same kind, and a copper one as much as the stone one.
- The kind matters as well as the material. From the most hurt to the least, for one material: the axe, the sword, the shovel, the pickaxe, the hoe.
- The hoe hurts alike in every material.
- The bare hand deals the least: no tool or sword hurts less than the hand.
- How much the hand and each tool and sword hurt is data in `game-mechanics/TOOLS-AND-WEAPONS.md`.

## Fighting

- The player hits the creature they look at, within reach, with the left mouse button, the same action that breaks blocks (`PLAYER.md`, `CONTROLS.md`). The reach for hitting is separate from the reach for breaking blocks, and shorter in survival mode (`PLAYER.md`); it is data in `game-mechanics/PLAYER.md` (Reach).
- Every left click on a creature is a hit and hurts it.
- **Recovery after a hit.** After each hit, and after the player switches the item in hand, the item needs a short time to recover before it hits at full strength. A hit before then deals only part of the full damage. The part grows the longer the player waited, slowly at first and faster towards the end, and never falls below a fixed smallest part. Once the item has recovered, waiting longer adds nothing. So clicking faster gives more hits, but each hurts less, and well-timed hits deal the most damage. A hit at a creature or a player starts the recovery again, also when it does no damage. In a shared world the server decides how far the item has recovered.
- **Attack speed.** Each item has its own attack speed, and its recovery time follows from it: a faster item recovers sooner. The sword is slower than the bare hand. The recovery rule and each item's attack speed are data in `game-mechanics/TOOLS-AND-WEAPONS.md` (Attack cooldown).
- The player sees and hears every hit land.
- The player cannot hit through a solid block.
- **Hitting another player.** When both are in survival mode, a player hits another player as they hit a creature: with the same reach, the same damage for the item in hand, the same recovery, short protection and wear. When either of the two is in creative mode, the hit does nothing to the player aimed at: no damage and no push. Difficulty does not change what players deal to each other.
- **A hit player leaves the ground.** A player hit by another player is pushed back and also makes a small hop. This carries them over an edge they stand at: neither ducking nor holding the key that keeps a player from walking off an edge (`CONTROLS.md`) holds them back from that push.
- Hitting is hard work and makes hunger fall faster (`FOOD-AND-HUNGER.md`).

## The damage rule

This rule holds for every living thing in the MVP: the player and every creature. It is stated only here; other files refer to it.

- **Health.** Every living thing has health, up to a maximum for its kind. The player's maximum and each creature's maximum are data in `game-mechanics/PLAYER.md` and `game-mechanics/CREATURES.md`.
- **Damage.** Damage is an amount that lowers health. Health never goes below zero.
- **Sources of damage.** In the MVP, damage comes from:
  - a hit: the player hitting a creature or another player, a hostile creature or a wolf the player hurt hitting the player, an archer's arrow hitting the player, the cackler's blast hurting the player or a creature, a tamed wolf hitting a creature that attacked its player or that its player attacks, or a hostile creature fighting back against a tamed wolf that attacked it (`MOBS.md`);
  - a fall from a height: the higher the fall, the more damage; a fall into water deep enough hurts less or not at all (`FLUIDS.md`);
  - running out of air under water, for the player and for creatures (`FLUIDS.md`, `MOBS.md`);
  - starving, for the player only (`FOOD-AND-HUNGER.md`);
  - poisoning, for the player only, until it wears off; it cannot kill the player (`FOOD-AND-HUNGER.md`);
  - fire, and burning for a short time after leaving fire, for the player and for creatures (`FIRE.md`);
  - lava, and burning for some time after leaving lava, for the player and for creatures (`FLUIDS.md`).
- **How much a hit deals.** A hit deals the damage of what struck it. For the player that is the item in hand: the hand, any item, a tool or a sword. The damage depends on that item's kind (sword, axe, other tool, or any other item) and on its material. For a creature it is the attack of its kind (`MOBS.md`); for the archer, that is the arrow it shot. Every amount is data in `game-mechanics/TOOLS-AND-WEAPONS.md` and `game-mechanics/CREATURES.md`.
- **The damage formula of a hit.** A hit with an item is worked out in this order. It starts from the item's base damage, its value in the damage tables. The bonus from status effects on the attacker that raise hit damage is added to it. If the hit is a critical hit, that sum is multiplied by the critical multiplier; otherwise it stays unchanged. When a hit is critical is not yet written (see Open questions). Last, the weapon's sharpness bonus is added. The formula and its numbers are data in `game-mechanics/TOOLS-AND-WEAPONS.md` (Damage formula).
- **Sharpness.** Sharpness is a property of the weapon itself, not something added to it from outside. A weapon has a sharpness level, and a higher level adds more damage. The bonus is a fixed amount for each level, added to the hit after the critical multiplier, so a critical hit does not multiply it. The bonus for each level is data in `game-mechanics/TOOLS-AND-WEAPONS.md` (Sharpness).
- **Difficulty.** Difficulty changes only the damage the player takes from hostile creatures and from starving (`DIFFICULTY.md`). It does not change damage from falls or from running out of air. It never changes the damage the player deals to a creature. A harder level never makes the player take less damage than an easier one.
- **Nothing reduces damage in the MVP.** The MVP has no armour and no other protection that reduces damage (see below). The short time after returning from death, in which nothing can hurt the player, is in `PLAYER.md` (Death and return).
- **Being hit.** A living thing that is hit shows it at once, by sight and by sound, and is pushed back a little, away from what hit it. The push never moves it through a block. The exception for a player who has just returned from death is in `PLAYER.md` (Death and return).
- **Short protection.** After a living thing takes damage, there is a short moment in which it takes no further damage. So many hits in quick succession do not add up faster than this moment allows. Its length is data in `game-mechanics/TOOLS-AND-WEAPONS.md`, the same for the player and for creatures. It also holds for the player's hits on a creature: clicking faster than the moment allows adds no damage. A hit ignored this way also does not push the target back and does not wear the tool or sword. Poisoning stands outside this protection: its damage is taken even within the moment, and it starts no moment of its own.
- **Death.** When health reaches zero, the living thing dies. The player dies and returns as stated in `PLAYER.md`. A creature dies and leaves its drops as stated in `MOBS.md`.
- **Healing.** Health comes back only as its owner's file says: for the player, while fed well enough (`FOOD-AND-HUNGER.md`, `DIFFICULTY.md`) and never while the player's air is empty under water (`FLUIDS.md`, Air under water); for creatures, slowly over time (`MOBS.md`).
- **Same everywhere.** The same hit deals the same damage on every platform (`PLATFORMS.md`). In multiplayer the server decides every hit and every amount of damage (`MULTIPLAYER.md`).
- **Creative mode.** The player cannot be hurt in creative mode: no source of damage lowers the player's health there, falls and running out of air included (`GAME-MODES.md`). Creatures follow this rule in both modes.

## Wear

Tools and swords wear out with use. The fishing rod is the one exception: it is not worn out by use (`ITEMS.md`).

- Every tool and sword wears a little with each use: a tool with each block it breaks, a hoe with each block it tills, scissors each time they take wool, the lighter each time it starts a fire, a sword with each hit. A tool also wears when it hits a creature, and a sword when it breaks a block, each as much as from any other use.
- In creative mode no tool or sword wears (`GAME-MODES.md`).
- The player can see how worn a tool or sword is.
- A tool or sword made of a better material lasts longer. Gold is the exception: a gold hoe wears out sooner than a wood hoe. A hoe tills alike in every material; its material changes only how long it lasts. How long each lasts is data in `game-mechanics/TOOLS-AND-WEAPONS.md`.
- When it is worn out, it breaks and is gone. The player sees and hears it break.
- A worn tool or sword cannot be repaired.
- A worn tool or sword never stacks with another item, because it carries its own wear.

## Not in the MVP

Armour and other protection that reduces damage are in `proposals/ARMOUR.md`. Weapons with which the player strikes from a distance, such as a bow, are not in the MVP and have no proposal yet; the archer's arrows are a creature's attack, not a weapon of the player. Repairing tools and swords is not in the MVP.

## Open questions

- Is a weapon with which the player strikes from a distance, such as a bow, wanted in the MVP? (The hostile archer shoots arrows; this asks only about the player.)
- When is a hit a critical hit, and how does the player see it?
- How does the recovery after a hit combine with the damage formula: which terms of the formula does the recovery part scale?
- How does a weapon get its sharpness level, which weapons can have one, and what is the highest level? What name does the player see for it?
- Which status effects that raise hit damage does the MVP have, if any?

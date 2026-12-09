# Tools and weapons

This file states which tools and weapons the MVP has, how the player fights with them, whether they wear out, and the damage rule that the player and every creature share. It is part of the MVP (`SPECIFICATION.md`). Numbers, such as how much each weapon hurts and how much health each creature has, are data in `GAME-SPEC.md`, which the operator writes and which does not exist yet.

The tools themselves, what each one breaks and the tool tiers are in `ITEMS.md`. How tools and weapons are crafted is in `RECIPES.md`. The creatures are in `MOBS.md`.

## Tools and weapons in the MVP

These are goals; the full list and every number are data in `GAME-SPEC.md`.

- **Tools.** The pickaxe, the shovel and the axe, each in six materials: wood, stone, copper, iron, gold and diamond (`ITEMS.md`). Tools are for breaking blocks.
- **Sword.** The one weapon of the MVP, in the same six materials. That is six swords. A sword is for hitting creatures. origin: reference (a crafted hand weapon in material tiers).
- A sword used on blocks works like the hand. A tool used to hit a creature hurts it like the hand (see the open questions).
- Tools and weapons are carried in the inventory and used from the hotbar like any item (`ITEMS.md`). A player switches between them by choosing the hotbar slot.
- The MVP has no bow or other weapon that strikes from a distance, and no shield.

## Sword tiers

- A sword of a better material hurts more. From weakest to strongest: wood, stone, copper, iron, diamond.
- Gold is soft: a gold sword hurts as much as a wood sword. This matches gold in the tool tiers, where gold is fast but reaches least far (`ITEMS.md`). The operator confirms (open question below).
- Every sword hurts more than the hand, and more than any tool.
- How much each sword hurts is data in `GAME-SPEC.md`.

## Fighting

- The player hits the creature they look at, within reach, with the same action that breaks blocks (`PLAYER.md`). The reach for hitting is the same as for breaking, or shorter; it is data in `GAME-SPEC.md`.
- Each hit is one blow. Holding the action down does not hit faster than the damage rule allows (see the short protection below).
- The player sees and hears every hit land.
- The player cannot hit through a solid block.
- In the MVP the player can hit only creatures. Other players are not in the MVP (`MULTIPLAYER.md`, `RELEASES.md`).
- Hitting is hard work and makes hunger fall faster (`FOOD-AND-HUNGER.md`).

## The damage rule

This rule holds for every living thing in the MVP: the player and every creature. It is stated only here; other files refer to it.

- **Health.** Every living thing has health, up to a maximum for its kind. The player's maximum and each creature's maximum are data in `GAME-SPEC.md`.
- **Damage.** Damage is an amount that lowers health. Health never goes below zero.
- **Sources of damage.** In the MVP, damage comes from:
  - a hit: the player hitting a creature, or a hostile creature hitting the player;
  - a fall from a height: the higher the fall, the more damage; a fall into water deep enough hurts less or not at all (`FLUIDS.md`);
  - running out of air under water (`FLUIDS.md`);
  - starving, for the player only (`FOOD-AND-HUNGER.md`).
- **How much a hit deals.** A hit deals the damage of what struck it. For the player that is the item in hand: the hand, a tool or a sword. For a creature that is the attack of its kind (`MOBS.md`). Every amount is data in `GAME-SPEC.md`.
- **Difficulty.** Difficulty changes only the damage the player takes: from hostile creatures and from starving (`DIFFICULTY.md`). It never changes the damage the player deals to a creature. A harder level never makes the player take less damage than an easier one. Whether it changes damage from falls and from running out of air is an open question in `DIFFICULTY.md`.
- **Nothing reduces damage in the MVP.** The MVP has no armour and no other protection (see below).
- **Being hit.** A living thing that is hit shows it at once, by sight and by sound, and is pushed back a little, away from what hit it. The push never moves it through a block.
- **Short protection.** After a living thing takes damage, there is a short moment in which it takes no further damage. So many hits in quick succession do not add up faster than this moment allows. Its length is data in `GAME-SPEC.md`, the same for the player and for creatures.
- **Death.** When health reaches zero, the living thing dies. The player dies and returns as stated in `PLAYER.md`. A creature dies and leaves its drops as stated in `MOBS.md`.
- **Healing.** Health comes back only as its owner's file says: for the player, while fed well enough (`FOOD-AND-HUNGER.md`, `DIFFICULTY.md`); for creatures, see the open question in `MOBS.md`.
- **Same everywhere.** The same hit deals the same damage on every platform (`PLATFORMS.md`). In multiplayer the server decides every hit and every amount of damage (`MULTIPLAYER.md`).

Whether the player can be hurt in creative mode is an open question in `GAME-MODES.md`. Until it is decided, this rule applies in survival mode.

## Wear

Whether tools and weapons wear out in the MVP is not decided (open question below). If the operator decides that they do, these goals hold:

- Every tool and sword wears a little with each use: a tool with each block it breaks, a sword with each hit.
- The player can see how worn a tool or sword is.
- A tool or sword made of a better material lasts longer. How long each lasts is data in `GAME-SPEC.md`.
- When it is worn out, it breaks and is gone. The player sees and hears it break.
- A worn tool or sword never stacks with another item, because it carries its own wear.

If tools and weapons do not wear out, they last forever, and none of the goals in this section applies.

## Not in the MVP

Armour and other protection that reduces damage are in `proposals/ARMOUR.md`. Weapons that strike from a distance, such as a bow, are not in the MVP and have no proposal yet.

## Open questions

- Do tools and swords wear out in the MVP, or do they last forever? (Carried from the former proposal and from `ITEMS.md`.)
- If they wear out, can a worn tool or sword be repaired?
- Does a gold sword hurt as much as a wood sword, as this file says, or does gold sit elsewhere in the order? The operator confirms.
- Does the axe hurt creatures more than the hand, as a second weapon, or only the sword?
- Does the player hit harder with a well-timed blow than with fast repeated clicking, or is every hit the same?
- Is the reach for hitting the same as the reach for breaking blocks?
- Is a weapon that strikes from a distance, such as a bow, wanted in the MVP?

## Sources

- Operator decision, 2026-12-09: tools and weapons are part of the MVP; armour is not in the operator's MVP list.
- Operator brief, 2026-12-09.
- The former proposal `proposals/TOOLS-AND-WEAPONS.md` (removed; its goals on tools, wear and weapons are restated here, and its inventory goals are carried as open questions in `ITEMS.md`).
- The sword, the sword tiers and the damage rule: spec writer's own design, inspired by the reference game; no reference material was read or copied.

# Tools and weapons

This file states which tools and weapons the MVP has, how the player fights with them, how they wear out, and the damage rule that the player and every creature share. It is part of the MVP (`SPECIFICATION.md`). Numbers, such as how much each weapon hurts and how much health each creature has, are data in `GAME-SPEC.md`, which the operator writes.

The tools themselves, what each one breaks and the tool tiers are in `ITEMS.md`. How tools and weapons are crafted is in `RECIPES.md`. The creatures are in `MOBS.md`.

## Tools and weapons in the MVP

These are goals; the full list and every number are data in `GAME-SPEC.md`.

- **Tools.** The pickaxe, the shovel, the axe and the hoe, each in six materials: wood, stone, copper, iron, gold and diamond (`ITEMS.md`). Tools are for breaking blocks; the hoe is for working soil. Besides these, the scissors, made in iron only, take wool from a sheep without killing it, and the fishing rod catches fish (`ITEMS.md`).
- **Sword.** The one weapon of the MVP, in the same six materials. That is six swords. A sword is for hitting creatures. origin: reference (a crafted hand weapon in material tiers).
- A sword used on blocks works like the hand. Every tool hurts a creature it hits, by its kind and material (see How much a hit deals). The axe hurts creatures too. The hoe hurts creatures like the other tools; it is not a weapon.
- Tools and weapons are carried in the inventory and used from the hotbar like any item (`ITEMS.md`). A player switches between them by choosing the hotbar slot.
- The player has no bow or other weapon that strikes from a distance in the MVP (whether one is wanted is an open question below), and no shield. One hostile creature, the archer, shoots arrows at the player from a distance (`MOBS.md`).

## Sword tiers

- A sword of a better material hurts more. From weakest to strongest: wood, stone, copper, iron, diamond.
- Gold is soft: a gold sword hurts as much as a wood sword. The operator confirms (open question below).
- Every sword hurts more than the hand, and more than any tool.
- How much each sword hurts is data in `GAME-SPEC.md`.

## Fighting

- The player hits the creature they look at, within reach, with the left mouse button, the same action that breaks blocks (`PLAYER.md`, `CONTROLS.md`). The reach for hitting is the same as the reach for breaking blocks; it is data in `GAME-SPEC.md`.
- Every left click on a creature is a hit and hurts it.
- There is no well-timed blow: every hit with the same item deals the same damage, however long the player waited before it. Only clicking faster gives more hits.
- The player sees and hears every hit land.
- The player cannot hit through a solid block.
- In the MVP the player can hit only creatures. Other players are not in the MVP (`MULTIPLAYER.md`, `RELEASES.md`).
- Hitting is hard work and makes hunger fall faster (`FOOD-AND-HUNGER.md`).

## The damage rule

This rule holds for every living thing in the MVP: the player and every creature. It is stated only here; other files refer to it.

- **Health.** Every living thing has health, up to a maximum for its kind. The player's maximum and each creature's maximum are data in `GAME-SPEC.md`.
- **Damage.** Damage is an amount that lowers health. Health never goes below zero.
- **Sources of damage.** In the MVP, damage comes from:
  - a hit: the player hitting a creature, a hostile creature or a wolf the player hurt hitting the player, an archer's arrow hitting the player, a tamed wolf hitting a creature that attacked its player or that its player attacks, or a hostile creature fighting back against a tamed wolf that attacked it (`MOBS.md`);
  - a fall from a height: the higher the fall, the more damage; a fall into water deep enough hurts less or not at all (`FLUIDS.md`);
  - running out of air under water, for the player and for creatures (`FLUIDS.md`, `MOBS.md`);
  - starving, for the player only (`FOOD-AND-HUNGER.md`);
  - poisoning, for the player only, until it wears off; it can kill a player whose health is too low (`FOOD-AND-HUNGER.md`).
- **How much a hit deals.** A hit deals the damage of what struck it. For the player that is the item in hand: the hand, any item, a tool or a sword. The damage depends on that item's kind (sword, axe, other tool, or any other item) and on its material. For a creature it is the attack of its kind (`MOBS.md`); for the archer, that is the arrow it shot. Every amount is data in `GAME-SPEC.md`.
- **Difficulty.** Difficulty changes only the damage the player takes from hostile creatures and from starving (`DIFFICULTY.md`). It does not change damage from falls or from running out of air. It never changes the damage the player deals to a creature. A harder level never makes the player take less damage than an easier one.
- **Nothing reduces damage in the MVP.** The MVP has no armour and no other protection (see below).
- **Being hit.** A living thing that is hit shows it at once, by sight and by sound, and is pushed back a little, away from what hit it. The push never moves it through a block.
- **Short protection.** After a living thing takes damage, there is a short moment in which it takes no further damage. So many hits in quick succession do not add up faster than this moment allows. Its length is data in `GAME-SPEC.md`, the same for the player and for creatures. (Whether it limits the player's fast clicking on creatures is an open question below.)
- **Death.** When health reaches zero, the living thing dies. The player dies and returns as stated in `PLAYER.md`. A creature dies and leaves its drops as stated in `MOBS.md`.
- **Healing.** Health comes back only as its owner's file says: for the player, while fed well enough (`FOOD-AND-HUNGER.md`, `DIFFICULTY.md`); for creatures, slowly over time (`MOBS.md`).
- **Same everywhere.** The same hit deals the same damage on every platform (`PLATFORMS.md`). In multiplayer the server decides every hit and every amount of damage (`MULTIPLAYER.md`).
- **Creative mode.** The player cannot be hurt in creative mode: no source of damage lowers the player's health there, falls and running out of air included (`GAME-MODES.md`). Creatures follow this rule in both modes.

## Wear

Tools and swords wear out with use. The fishing rod is the one exception: it is not worn out by use (`ITEMS.md`).

- Every tool and sword wears a little with each use: a tool with each block it breaks, a hoe with each block it tills, scissors each time they take wool, a sword with each hit.
- The player can see how worn a tool or sword is.
- A tool or sword made of a better material lasts longer. How long each lasts is data in `GAME-SPEC.md`.
- When it is worn out, it breaks and is gone. The player sees and hears it break.
- A worn tool or sword cannot be repaired.
- A worn tool or sword never stacks with another item, because it carries its own wear.

## Not in the MVP

Armour and other protection that reduces damage are in `proposals/ARMOUR.md`. Weapons with which the player strikes from a distance, such as a bow, are not in the MVP and have no proposal yet; the archer's arrows are a creature's attack, not a weapon of the player. Repairing tools and swords is not in the MVP.

## Open questions

- Does a gold sword hurt as much as a wood sword, as this file says, or does gold sit elsewhere in the order? The operator confirms.
- Is a weapon with which the player strikes from a distance, such as a bow, wanted in the MVP? (The hostile archer shoots arrows; this asks only about the player.)
- Does the short protection after damage also apply to the player's hits on a creature, so that clicking faster than it allows adds no damage?
- Does a tool wear when it hits a creature, and does a sword wear when it breaks a block?
- Do tools and swords wear in creative mode?

## Sources

- Operator decision, 2026-12-09: tools and weapons are part of the MVP; armour is not in the operator's MVP list.
- Operator brief, 2026-12-09.
- Operator answers, 2026-12-09 (open questions): tools and swords wear out and cannot be repaired; the axe hurts creatures; every left click on a creature hurts it, by the item in hand, its kind and its material; no well-timed blow, only fast clicking counts; the reach for hitting equals the reach for breaking; the hoe is a tool, not a weapon; difficulty does not change damage from falls or drowning; the player cannot be hurt in creative mode.
- Operator answers, 2026-12-09 (second round): a creature's health comes back over time; creatures can drown; wolves fight back when hurt; scissors from iron ingots take wool from a sheep.
- Operator answers, 2026-12-09 (third round): a hostile archer shoots arrows at the player; a tamed wolf attacks whatever attacks its player; the fishing rod catches fish.
- Operator answers, 2026-12-09 (fourth round): the fishing rod does not wear out and burns as fuel; poisoning damages the player and wears off after some time.
- Operator answers, 2026-12-09 (fifth round): a wolf's bite damages the player; a tamed wolf helps the player fight; poisoning can kill the player if health is too low.
- The former proposal `proposals/TOOLS-AND-WEAPONS.md` (removed; its goals on tools, wear and weapons are restated here, and its inventory goals in `ITEMS.md`).
- The sword, the sword tiers and the damage rule: spec writer's own design, inspired by the reference game; no reference material was read or copied.

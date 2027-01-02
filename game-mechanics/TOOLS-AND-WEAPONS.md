# Tools and weapons

Hit damage, the damage formula, sharpness, the attack cooldown and wear of tools and swords. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Hitting creatures

All damage is in health points per hit (HP); 1 HP is half a segment of the health bar ([Player](PLAYER.md)). The values are not powers of two, because they keep the reference game's values. The reference game's material above diamond is listed for completeness only; it is not in the MVP.

The bare hand deals 1 HP. Status: reference [wiki].

Sword damage (`specification/TOOLS-AND-WEAPONS.md`, Sword tiers, Hit damage):

| Sword | Damage | Status |
|---|---|---|
| Wood | 4 | operator [wiki] |
| Gold | 4 | operator [wiki]: the same as wood |
| Stone | 5 | operator [wiki] |
| Copper | 5 | operator: the same as stone |
| Iron | 6 | operator [wiki] |
| Diamond | 7 | operator [wiki] |
| Material above diamond | 8 | reference [wiki]; not in the MVP |

Tool damage, by kind and material (`specification/TOOLS-AND-WEAPONS.md`, Hit damage):

| Material | Axe | Pickaxe | Shovel | Hoe | Status |
|---|---|---|---|---|---|
| Wood | 7 | 2 | 2.5 | 1 | reference [wiki] |
| Gold | 7 | 2 | 2.5 | 1 | reference [wiki] |
| Stone | 9 | 3 | 3.5 | 1 | reference [wiki] |
| Copper | 9 | 3 | 3.5 | 1 | reference [wiki] |
| Iron | 9 | 4 | 4.5 | 1 | reference [wiki] |
| Diamond | 9 | 5 | 5.5 | 1 | reference [wiki] |
| Material above diamond | 10 | 6 | 6.5 | 1 | reference [wiki]; not in the MVP |

- Shovel: the source writes each shovel value with a suffix "× 1.25" whose meaning is not confirmed. Only the base value is recorded here. Status: reference [wiki] for the base value; the suffix is open.
- The hoe deals the hand's damage, 1 HP, in every material. Status: operator.
- A hit with any other item, the scissors included, deals the hand's damage, 1 HP. Status: operator.

## Damage formula

The damage of a hit with an item (`specification/TOOLS-AND-WEAPONS.md`, The damage rule). Status: reference [wiki].

damage = (base damage + effects) × critical + sharpness

| Term | Meaning | Value | Status |
|---|---|---|---|
| base damage | The item's hit damage in HP, from the tables in Hitting creatures | per item | as in those tables |
| effects | The sum of the bonuses from status effects on the attacker that raise hit damage | per effect and level: open | open |
| critical | 1.5 for a critical hit, 1 for any other hit | 1.5 or 1 | reference [wiki]; when a hit is critical is open (issue #382) |
| sharpness | The weapon's flat sharpness bonus in HP (Sharpness) | per level: open | open |

- The sharpness bonus is added after the critical multiplier, so a critical hit does not multiply it. Status: operator.
- The attack-cooldown multiplier (Attack cooldown) multiplies the whole damage of this formula. Status: operator.

## Sharpness

Sharpness is a level-based flat bonus in HP that a weapon carries, added to each hit after the critical multiplier (Damage formula). It is a part of the damage formula in this game, not a separate thing put on the weapon; the reference game handles it differently, and the difference is deliberate. Status: operator.

Open numbers, not yet decided:
- The bonus for each sharpness level, and the highest level. The one known reference point: the reference game's fifth level adds 3 HP. Status: reference [wiki], for comparison only; not decided for this game.
- Which weapons carry sharpness, and how a weapon gets its level.

## Attack cooldown

After a hit, and after the player switches the item in hand, the item recovers before it hits at full strength (`specification/TOOLS-AND-WEAPONS.md`, Fighting). Both formulas: status reference [wiki].

- Cooldown time: T = 20 / attack speed, in ticks ([Breaking times](BREAKING-TIMES.md), Time).
- Damage multiplier, t ticks after the last hit or item switch: clamp(0.2 + ((t + 0.5) / T)² × 0.8, 0.2, 1). The multiplier is never below 0.2 and never above 1.

| Item | Wood | Stone | Iron | Gold | Diamond | Status |
|---|---|---|---|---|---|---|
| Sword | 1.6 | 1.6 | 1.6 | 1.6 | 1.6 | reference [wiki] |
| Axe | 0.8 | 0.8 | 0.9 | 1 | 1 | reference [wiki] |
| Pickaxe | 1.2 | 1.2 | 1.2 | 1.2 | 1.2 | reference [wiki] |
| Shovel | 1 | 1 | 1 | 1 | 1 | reference [wiki] |
| Hoe | 1 | 2 | 3 | 1 | 4 | reference [wiki] |

- The bare hand, and every item that is no sword and no tool of this table, the scissors included, has attack speed 4. Status: reference [wiki].
- Every hit at a creature or another player starts the recovery again, also a hit that the short protection ignores. Switching the item in hand starts it too. Nothing else does. Status: operator.
- A hit is never refused for coming early. It deals less. Push back and wear are as for any other hit. Status: operator.
- In a shared world the server counts the recovery in its own ticks, from the hits and switches it receives. What a game says about its own recovery is not used. Status: operator.

## Short protection and push back

`specification/TOOLS-AND-WEAPONS.md` (The damage rule).

- The short protection after damage lasts 10 ticks (half a second), for the player and for creatures, the player's hits on a creature included. Not a power of two: it is the time between two hurts from lava ([Lava](FLUIDS.md)). Status: operator.
- A hit pushes the target back 1 block. Status: operator.
- A player hit by another player is also lifted 0.4 blocks off the ground. Not a power of two: a small hop, well under a jump. Status: open, starting value.

## Other damage rules: open

These damage rules of the reference game are not decided for this game. Each is open until the operator decides it.

- Sweep attacks: a sword hit that also hurts creatures next to the target.
- Damage reduction by armour and by armour's protection bonus (armour is not in the MVP; `proposals/ARMOUR.md`).
- Damage reduction by a status effect that lowers damage taken.
- The rules of damage types: which kinds of damage the protections and reductions above apply to.
- Creature-specific rules: bonus or reduced damage against particular creatures.

## Wear

Uses of every tool and sword, by material (`specification/ITEMS.md`, Basic tools; `specification/TOOLS-AND-WEAPONS.md`, Wear). The axe, pickaxe, shovel, hoe and sword of one material last equally long. A hoe wears by one use for each block it tills. Each comes in six materials: wood, stone, copper, iron, gold and diamond. The reference game's material above diamond is not in the MVP. Status: operator.

| Material | Uses | Status |
|---|---|---|
| Wood | 59 | operator [wiki] |
| Gold | 32 | operator [wiki] |
| Stone | 131 | operator [wiki] |
| Copper | 190 | operator [wiki] |
| Iron | 250 | operator [wiki] |
| Diamond | 1561 | operator [wiki] |

- Tilling is the same for the hoe of every material: the reference game's hoe tills alike in every material. Status: operator.
- The uses are not powers of two, because they keep the reference game's values.
- A tool that hits a creature and a sword that breaks a block each wear by one use. Status: operator.
- The iron scissors last 238 uses. Status: operator [wiki].
- The lighter lasts 64 uses. Status: operator.
- The fishing rod does not wear out (`specification/ITEMS.md`).

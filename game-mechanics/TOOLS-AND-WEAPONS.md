# Tools and weapons

Hit damage and wear of tools and swords. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Hitting creatures

All damage is in health points per hit (HP); 1 HP is half a heart of the health bar ([Player](PLAYER.md)). The values are not powers of two, because they keep the reference game's values. The reference game's material above diamond is listed for completeness only; it is not in the MVP.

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
- The hoe deals 1 HP in every material. Status: reference [wiki].

Open numbers, not yet decided (`specification/TOOLS-AND-WEAPONS.md`):
- The damage of a hit with any other item, and with the scissors.
- The length of the short protection after damage.

## Wear

Hoe uses, by material (`specification/ITEMS.md`, Basic tools; `specification/TOOLS-AND-WEAPONS.md`, Wear). A hoe wears by one use for each block it tills. The hoe comes in six materials: wood, stone, copper, iron, gold and diamond. The reference game's material above diamond is not in the MVP. Status: operator.

| Hoe | Uses | Status |
|---|---|---|
| Wood | 59 | operator [wiki] |
| Gold | 32 | operator [wiki] |
| Stone | 131 | operator [wiki] |
| Copper | 190 | operator [wiki] |
| Iron | 250 | operator [wiki] |
| Diamond | 1561 | operator [wiki] |

- Tilling is the same for the hoe of every material: the reference game's hoe tills alike in every material. Status: operator.
- The uses are not powers of two, because they keep the reference game's values.

Open numbers, not yet decided (`specification/TOOLS-AND-WEAPONS.md`):
- How many uses each other tool and each sword lasts, by material, the iron scissors included. The fishing rod does not wear out (`specification/ITEMS.md`).

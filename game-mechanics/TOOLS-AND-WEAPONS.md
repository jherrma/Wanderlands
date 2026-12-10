# Tools and weapons

Hit damage and wear of tools and swords. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Hitting creatures

Sword damage, in health points per hit (`specification/TOOLS-AND-WEAPONS.md`, Sword tiers):

| Sword | Damage | Status |
|---|---|---|
| Wood | 4 | operator [wiki] |
| Gold | 4 | operator [wiki]: the same as wood |
| Stone | 5 | operator [wiki] |
| Copper | 5 | operator: the same as stone |
| Iron | 6 | operator [wiki] |
| Diamond | 7 | operator [wiki] |

The values are not powers of two, because they keep the reference game's values.

Open numbers, not yet decided (`specification/TOOLS-AND-WEAPONS.md`):
- The damage of a hit with the hand, with any other item, and with each tool, by kind (axe, pickaxe, shovel, hoe, scissors) and by material.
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

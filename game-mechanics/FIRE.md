# Fire

How fire starts, spreads, burns and goes out, flammability, and fire damage. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Fire

`specification/FIRE.md`, `specification/FLUIDS.md` (Lava and fire). Times are in seconds; for the tick see [Breaking times](BREAKING-TIMES.md), Time. Fire gives light 15 ([Light sources](LIGHT.md)).

Spreading and going out:
- Fire tries to spread, burn and age once every 1.5 to 2 seconds, at a random moment within that range. Status: template, to confirm.
- How long fire has burned is counted as its age, in steps from 0 to 15. Status: reference. At each try the age grows by one step with a chance of 1 in 3. Status: template, to confirm.
- Fire spreads only to flammable blocks: in the MVP, every wooden block (see the table below). Status: operator.
- Fire reaches empty places 1 block to each side (diagonals included), 1 block down and up to 4 blocks up. Status: template, to confirm.
- The spread chance for an empty place: the highest spread value among the flammable blocks next to that place, plus 40, divided by the fire's age plus 30. Difficulty plays no part: the chance is the same on every level (`specification/FIRE.md`). Status: operator. The place catches fire when a random whole number from 0 up to a base is at most that chance. The base is 100 within 1 block, and 200, 300 or 400 for places 2, 3 or 4 blocks up. Status: template, to confirm.
- Fire whose age is above 3 goes out at its next tick (its next try) when no flammable block is next to it, or when the block beneath it has no solid top surface. Fire with no solid top surface beneath it goes out even when a flammable block is next to it. So fire never floats, as `specification/FIRE.md` says; the reference rule and that rule agree. Status: reference.
- Water puts fire out (`specification/FLUIDS.md`, Water and fire). Status: reference.
- An item lying in the world that fire reaches burns and is destroyed, as in lava ([Lava](FLUIDS.md)). Status: operator.
- Rain puts fire out too. Rain is not in the MVP; once it is, rain on fire, or on a place beside it, puts it out at each try with a chance of 20 percent plus 3 percent for each step of its age. Status: reference that rain puts fire out; the chance: template, to confirm.

Flammability of each flammable block kind: the spread value says how readily fire spreads to it, the burn value how fast it burns down. Both are relative: a higher value is faster.

| Block | Spread value | Burn value | Status |
|---|---|---|---|
| Logs (every tree type) | open | 5 | spread value open; burn value template, to confirm |
| Planks (every tree type) | open | 20 | spread value open; burn value template, to confirm |
| Wooden stairs (every tree type) | 5 | 20 | template, to confirm |
| Fence | 5 | 20 | template, to confirm |
| Fence gate | 5 | 20 | template, to confirm |
| Wooden door | 5 | 20 | template, to confirm |
| Leaves (every tree type) | open | 60 | spread value open; burn value template, to confirm |
| Saplings (every tree type) | open | open | open |
| Workbench | open | open | open |
| Chest | open | open | open |
| Bed | open | open | open |

## Fire: starting

`specification/FIRE.md` (Open questions: lighting fire, lightning).

- In the reference game fire starts from flint and steel, from a fire charge, from lava next to flammable blocks, and from lightning. Status: reference, for the reference game. Which of these the MVP has is open (`specification/FIRE.md`); lava is in the MVP.
- Lava alone does not start a fire on blocks that are not flammable. Status: reference.

Lava and fire:
- Lava starts fires in the 3 by 1 by 3 area above it: the empty place directly above the lava and the 8 places around that one at the same level. Such a place catches fire from lava only when it touches a flammable block. Status: operator.
- Difficulty does not change how lava starts fires or how the fire spreads. Status: operator.

## Fire: damage

- Standing in fire: 1 point of damage every tick, which the protection after damage cuts to 1 point every 0.5 seconds. Status: reference.
- Burning outside fire: 1 point of damage every second. Status: reference.
- A creature goes on burning for about 8 seconds (160 ticks) after it leaves the fire. Status: reference.
- How long the player goes on burning after leaving the fire. Status: open.

## Fire: open numbers

- How a burn value turns into the time a block takes to burn down. The reference wiki does not give it. Status: open.
- How often lava tries to start a fire. Status: open.
- The spread values of logs, planks and leaves. A summary of the reference wiki page gives ignition odds of logs 5, planks 5, leaves 30, wool 30 and hay 60. They are unverified from a summary of the wiki page and must not be used as values. Status: open.
- Difficulty and spread: in the reference game, difficulty changes the spread chance, adding 0 on peaceful, 1 on easy, 2 on normal and 3 on hard in the ignition formula. This game leaves difficulty out: fire spreads the same on every level (Fire). Status: operator.

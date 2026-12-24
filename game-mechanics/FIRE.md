# Fire

How fire starts, spreads, burns and goes out, flammability, and fire damage. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Fire

`specification/FIRE.md`, `specification/FLUIDS.md` (Lava and fire). Times are in seconds; for the tick see [Breaking times](BREAKING-TIMES.md), Time. Fire gives light 15 ([Light sources](LIGHT.md)).

Spreading and going out:
- Fire tries to spread, burn and age once every 1.5 to 2 seconds, at a random moment within that range. Status: template, to confirm.
- How long fire has burned is counted as its age, in steps from 0 to 15. Status: reference. At each try the age grows by one step with a chance of 1 in 3. Status: template, to confirm.
- Fire spreads only to flammable blocks: in the MVP, every wooden block, grass, high grass and flowers (see the table below). Status: operator.
- At each try, each flammable block that shares a face with the fire burns away with a chance of its burn value in 200, leaving air. Status: operator. On average a block next to fire lasts about 3 seconds for grass and flowers, 6 for leaves, 17 for planks and 70 for logs.
- Fire reaches empty places 1 block to each side (diagonals included), 1 block down and up to 4 blocks up. Status: template, to confirm.
- The spread chance for an empty place: the highest spread value among the flammable blocks next to that place, plus 40, divided by the fire's age plus 30. Difficulty plays no part: the chance is the same on every level (`specification/FIRE.md`). Status: operator. The place catches fire when a random whole number from 0 up to a base is at most that chance. The base is 100 within 1 block, and 200, 300 or 400 for places 2, 3 or 4 blocks up. Status: template, to confirm.
- Fire whose age is above 3 goes out at its next tick (its next try) when no flammable block is next to it, or when the block beneath it has no solid top surface. Fire with no solid top surface beneath it goes out even when a flammable block is next to it. So fire never floats, as `specification/FIRE.md` says; the reference rule and that rule agree. Status: reference.
- Water puts fire out (`specification/FLUIDS.md`, Water and fire). Status: reference.
- An item lying in the world that fire reaches burns and is destroyed, as in lava ([Lava](FLUIDS.md)). Status: operator.
- Rain puts fire out too. Rain is not in the MVP; once it is, rain on fire, or on a place beside it, puts it out at each try with a chance of 20 percent plus 3 percent for each step of its age. Status: reference that rain puts fire out; the chance: template, to confirm.

Flammability of each flammable block kind: the spread value says how readily fire spreads to it, the burn value how fast it burns down. Both are relative: a higher value is faster.

| Block | Spread value | Burn value | Status |
|---|---|---|---|
| Logs (every tree type) | 5 | 5 | operator |
| Planks (every tree type) | 5 | 20 | operator |
| Wooden stairs (every tree type) | 5 | 20 | operator |
| Fence | 5 | 20 | operator |
| Fence gate | 5 | 20 | operator |
| Wooden door | 5 | 20 | operator |
| Workbench | 5 | 20 | operator |
| Chest | 5 | 20 | operator |
| Bed | 30 | 60 | operator |
| Leaves (every tree type) | 30 | 60 | operator |
| Saplings (every tree type) | 60 | 100 | open, starting value |
| Grass, high grass, flowers | 60 | 100 | operator |

## Fire: starting

`specification/FIRE.md` (Open questions: lighting fire, lightning).

- In the MVP fire starts from the lighter, from lava next to flammable blocks and from fire that spreads. Status: operator.
- The lighter wears by one use each time it starts a fire, and lasts 64 uses ([Tools and weapons](TOOLS-AND-WEAPONS.md)). Status: operator.
- Lava alone does not start a fire on blocks that are not flammable. Status: reference.

Lava and fire:
- Lava starts fires in the 3 by 1 by 3 area above it: the empty place directly above the lava and the 8 places around that one at the same level. Such a place catches fire from lava only when it touches a flammable block. Status: operator.
- Lava tries once every 1.5 to 2 seconds, at a random moment within that range, and each such place then catches fire with a chance of 1 in 10. Status: operator.
- Difficulty does not change how lava starts fires or how the fire spreads. Status: operator.

## Fire: damage

- Standing in fire: 1 point of damage every tick, which the protection after damage cuts to 1 point every 0.5 seconds. Status: reference.
- Burning outside fire: 1 point of damage every second. Status: reference.
- A creature goes on burning for about 8 seconds (160 ticks) after it leaves the fire. Status: reference.
- The player also goes on burning for 8 seconds (160 ticks) after leaving the fire. Staying longer in the fire does not make it longer. Status: operator.
- Fire sets the player or a creature burning after 1 second (20 ticks) in it without a break. Status: operator.

## Fire: difficulty

- In the reference game, difficulty changes the spread chance. This game leaves difficulty out: fire spreads the same on every level (Fire). Status: operator.

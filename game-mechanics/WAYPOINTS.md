# Waypoints

The numbers of `specification/WAYPOINTS.md`. Part of `game-mechanics/`: the index is [README.md](README.md), the status words are in [CONVENTIONS.md](CONVENTIONS.md).

## Waypoint names

- A waypoint name is at most 32 characters (2 to the power of 5). Status: operator.

## Number of waypoints

- A player has at most 100 waypoints in a world; no more can be added. Status: operator.

## Waypoint markers

- A waypoint that is not tracked shows its marker while it is less than 32 blocks from the player (2 to the power of 5), measured in a straight line. Status: operator.
- A marker the player does not look at has an opacity of 25 % (2 to the power of -2 of solid). Status: operator.
- A marker is solid while the crosshair is within 4 degrees of the middle of its picture (2 to the power of 2). Status: operator.

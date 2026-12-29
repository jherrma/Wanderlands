# Compass and waypoints

This file states the compass and the waypoints a player keeps with it. It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `game-mechanics/WAYPOINTS.md`.

## The compass

- The compass is an item (`ITEMS.md`). It is crafted (`RECIPES.md`). origin: reference (an item that helps the player find the way).
- With the compass in hand, the right mouse button opens the compass screen (`CONTROLS.md`). When the player points at a usable block, the right mouse button uses that block and the compass screen does not open.
- The compass is not used up and does not wear out.

## Waypoints

origin: original.

- A waypoint is a named place in a world.
- Each player has their own waypoints in each world. They are saved with the world (`WORLD.md`, Saves) and load back with it.
- Waypoints belong to the player, not to a compass. They stay when the player drops or loses the compass, and when the player dies. Every compass shows the same ones.

## The compass screen

- The screen lists the player's waypoints by name, the oldest first. With no waypoints, it says that there are none.
- The player can add a new waypoint, track one, stop tracking it, and delete one.
- **Add.** The player is asked for a name. On confirming, a waypoint of that name is made where the player stands at that moment. A name must hold at least one character other than a space; until it does, it cannot be confirmed. The longest name is data in `game-mechanics/WAYPOINTS.md` (Waypoint names). Two waypoints may have the same name. Cancelling makes no waypoint. The most waypoints a player can have in a world is data in `game-mechanics/WAYPOINTS.md` (Number of waypoints); no more can be added.
- While the player types a name, the keys type and do nothing else. With a controller, the name is typed on the on-screen keyboard (`CONTROLS.md`, On-screen keyboard).
- **Track.** At most one waypoint is tracked at a time. Choosing another one to track ends the tracking of the first. The list shows which one is tracked. The tracked waypoint stays tracked after a save and a load.
- **Delete.** The player is asked to confirm. A confirmed delete removes the waypoint for good. Deleting the tracked waypoint leaves none tracked.
- Escape closes the screen.

## Waypoints in the HUD

- A waypoint near the player shows in the HUD: a marker at the waypoint's place in the view, with its name. How near is data in `game-mechanics/WAYPOINTS.md` (Waypoint markers).
- The tracked waypoint shows its marker at every distance.
- Markers, the tracked waypoint's included, show whatever the player holds, also without a compass.
- The inventory screen has a button that switches the markers on and off (`INTERFACE.md`, Inventory screen). They are on for a new player. The choice belongs to the player in that world and is saved with it.
- The compass is needed to create, track and delete waypoints: these are done on the compass screen only.
- A marker shows through blocks and terrain.
- A marker is very transparent while the player does not look at it. It is solid while the crosshair is on it. How transparent, and how close the crosshair must be, are data in `game-mechanics/WAYPOINTS.md` (Waypoint markers).
- A waypoint outside the view, such as one behind the player, shows no marker.
- A marker changes nothing in play: it does not block the view of the block highlight and cannot be clicked.

## Open questions

- None at present.

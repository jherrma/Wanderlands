# Controller

The numbers for the game controller. The controls themselves are in `specification/CONTROLS.md`; these are the values.

- Look turn speed for the right stick, at full push: 180 degrees per second at the start, adjustable from 60 to 360 degrees per second in steps of 10. Status: operator.
- Dead zone: a stick less than 15 % off its centre counts as at rest, the same for both sticks; the player cannot change it. Status: operator.
- Time window for pressing W twice quickly to run: 14 ticks (0.7 second). Status: operator.
- Held right trigger or left mouse button: hits repeat every 0.5 seconds (10 ticks). Status: operator.
- Held left trigger or right mouse button: placing and using repeat every 0.2 seconds (4 ticks). Status: operator.
- Held direction in a menu: the selection moves again after 0.4 seconds, then every 0.1 seconds. Status: proposed.
- Time window for pressing space twice quickly to start or stop flying in creative mode: 7 ticks (0.35 second). Status: operator.
- Time window for pressing the bottom face button twice quickly to start or stop flying: the same as for space, 7 ticks. Status: operator.


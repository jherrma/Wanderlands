# Signals

This file states how signals work: copper wire, the devices that send a signal and the blocks that answer one. It is part of the MVP (`SPECIFICATION.md`). Numbers are data in `game-mechanics/SIGNALS.md`.

## Signals and strength

- A signal has a strength, from none up to a highest value. A place with any strength above none is **powered**.
- Devices send a signal at the highest strength. A signal loses strength with every piece of wire it runs along, so it reaches only a limited number of pieces.
- When the last thing that sends a signal stops, everything it powered stops being powered. Wire never keeps itself powered, a closed loop of wire included.
- The same blocks and the same actions always give the same result, whatever order the blocks were placed in.
- Signals are saved with the world (`WORLD.md`): a world opened again is as it was left, and a button that was pressed comes up after the time it had left.
- Signals keep working while the player is away, within the simulation distance, as a burning furnace does (`BLOCKS.md`).

## Copper wire

origin: reference (a powder laid on the ground that carries a signal).

- **Making it.** Copper ore gives raw copper, the furnace turns raw copper into a copper ingot, and a copper ingot is crafted into several pieces of copper wire (`RECIPES.md`).
- **Placing.** The player places wire with the right mouse button on the top of a full solid block. It lies flat on it. It cannot be placed on walls or ceilings.
- **Passable and breakable.** The player and creatures walk over and through wire. It breaks at once, by hand and with any tool, and drops one copper wire.
- **Support.** When the block under a wire goes away, or water or lava flows into its place, the wire is removed. It drops as an item, except in lava, which destroys it.
- **Joining.** Wire joins by itself to wire, and to every lever, button, pressure plate, wooden door and fence gate, directly beside it. It joins and lets go at once as blocks are placed and broken. Diagonal places on the same level do not join.
- **Up and down.** Wire joins to wire one block higher or lower beside it, running up the side of the block between them. A solid block directly above the lower wire cuts this join.
- **Shapes.** The wire on a block shows exactly where it leads:
  - joined to nothing: a dot;
  - joined to one side or to two opposite sides: a straight line across the block;
  - joined to two sides next to each other: a corner;
  - joined to three sides: a T junction;
  - joined to four sides: a crossing;
  - joined upwards: the line also runs up the side of that block.
- **Junctions.** The player makes a junction by placing wire beside a line: the line turns into a T junction or a crossing by itself. Every arm of a junction carries the signal. Two wires side by side always join.
- **Where a wire leads.** A powered wire powers the block it lies on and, at the end of each arm, what that arm points at. A dot powers only the block under it. What the player sees is what is powered.
- **Look.** Wire without a signal is a dull, dark copper. Powered wire is bright copper with a warm glow, brighter the stronger the signal. The wire gives no light to the blocks around it. The item in the inventory is a small coil of copper wire.

## Devices that send a signal

A lever and a button are set on the top, a side or the underside of a full solid block. A pressure plate lies on top of a full solid block. All are passable. All break by hand and give themselves back. When the block that holds one goes away, or flowing water reaches it, it breaks off and drops; lava destroys it. A device powers the block that holds it, the wire and blocks directly beside it, and the doors and gates directly beside it.

- **Lever.** origin: reference (a switch that stays where it is put). The player uses it with the right mouse button to switch it on or off. It stays so until it is used again. The handle shows which way it stands.
- **Button: wooden button and stone button.** origin: reference (a switch that springs back). Using it presses it: it sends a signal for a short time and then comes up by itself. The wooden button stays down longer than the stone button. An arrow stuck in a wooden button holds it down until the arrow is gone. Using a button that is down does nothing.
- **Pressure plate: wooden pressure plate and stone pressure plate.** origin: reference (a plate that answers to weight). It sends a signal while something is on it, and for a short time after. The stone plate answers to players and creatures. The wooden plate also answers to items and arrows lying on it.

## Blocks that answer a signal

A block is powered when a powered wire leads to it or lies on it, when a device that is on touches it, or when it touches a powered solid block.

- **Solid blocks pass a signal on.** A full solid block that holds a device that is on passes the signal to every wire, door and gate touching it, on any side, above or below. A full solid block that only wire powers passes it to doors and gates touching it, and not to other wire.
- Blocks that are not full solid blocks, such as glass panes, leaves, stairs and fences, pass no signal on.
- **Wooden door.** It opens when it becomes powered and closes when it stops being powered. A signal to either half moves the whole door, and a signal to either door of a double door moves both (`BLOCKS.md`).
- **Fence gate.** It opens when it becomes powered and closes when it stops being powered.
- **By hand.** The player can still open and close a door or a fence gate by hand, powered or not. It stays as the player left it until the signal to it next starts or stops.
- **Fences** do not answer a signal.

## Sounds and controls

- Switching a lever on and off, a button going down and coming up, and a pressure plate going down and coming up each make a sound. A door or a gate moved by a signal sounds as when moved by hand (`SOUND.md`).
- The lever and the buttons are usable blocks (`BLOCKS.md`, `CONTROLS.md`).

## Open questions

- Should there be a piece that lets two wires cross without joining?
- Should there also be plates that send a stronger signal the more is on them, or an iron door that only a signal opens?
- Should a later release add devices that invert, delay or compare a signal, lamps, or blocks that move other blocks?
- Should wire be placeable on walls and ceilings?
- Should a wooden button or a wooden pressure plate burn (`FIRE.md`)?
- Can wire, levers, buttons and plates share their place with still water?

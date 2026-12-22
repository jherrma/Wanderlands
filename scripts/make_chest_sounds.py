#!/usr/bin/env python3
"""Builds the sounds of a chest opening and closing, finished with SoundCraft.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). No recording
and no sample from others goes into these sounds: each one is synthesised
here from noise and from decaying sine waves, with the building blocks of
`scripts/make_block_sounds.py`. They creak like an old wooden door, longer
and lower than the door of `scripts/make_door_sounds.py`:

- opening: the lid comes loose (a soft, dull knock), then its dry hinges
  creak while it swings up, slowly at first and faster towards the end;
- closing: the hinges creak as the lid comes down, slower and slower, then
  the lid falls shut (a low, hollow thud of wood with a small bounce).

A creak is wood that sticks and slips: a row of small knocks, each of which
makes the boards ring for a moment. The knocks follow each other so quickly
that they run together into a rough, groaning tone, whose pitch follows
their rate.

The number of variants, two each, and the length limits come from
game-mechanics/SOUND.md (Loudness and length, "Chest opens or closes").
Each variant is drawn from a random generator seeded with the sound's name,
so the same script always makes the same sounds, and is levelled as the
block sounds are; the game sets the relative loudness.

The takes are written as 24 bit, 44.1 kHz mono WAV files to a temporary
folder, and SoundCraft (`soundcraft-cli convert`, TOOLS.md) turns each into
the finished 16 bit WAV `assets/sounds/blocks/chest_<open|close>_<n>.wav`,
dithered. Needs numpy, scipy and `soundcraft-cli` (path in $SOUNDCRAFT_CLI,
else on PATH). Run it from the repository root:

    python3 scripts/make_chest_sounds.py
"""

import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))

from make_block_sounds import (  # noqa: E402
    OUT_DIR,
    SR,
    band,
    finish,
    norm,
    ring,
    rng_for,
    seconds,
    soundcraft,
    thump,
    wood_ring,
    write_wav24,
)

# Variants and length limits in seconds (game-mechanics/SOUND.md).
VARIANTS = 2
LENGTH = (0.4, 0.8)


def creak(n, rng, start, length, rates, amp):
    """An old hinge: knocks whose rate glides from the first of `rates` to the
    second, in knocks per second, each ringing in the boards of the chest."""
    knocks = np.zeros(n)
    at, end = start, start + length
    while at < end:
        done = (at - start) / length
        # Quiet at both ends, and uneven: no slip is like the last.
        loud = np.sin(np.pi * (0.06 + 0.9 * done)) ** 0.7 * rng.uniform(0.55, 1.0)
        sample = int(at * SR)
        if sample < n:
            knocks[sample] += loud
        rate = rates[0] * (rates[1] / rates[0]) ** done
        # The hinge catches now and then: a wavering rate and uneven gaps.
        rate *= 1.0 + 0.12 * np.sin(2 * np.pi * 5.5 * (at - start))
        at += rng.uniform(0.9, 1.1) / rate
    # How the boards answer one knock: a few tones of wood, dying at once.
    m = int(0.05 * SR)
    base = rng.uniform(330, 400)
    tones = [base * k for k in (1.0, 1.93, 2.84, 4.3, 6.1)]
    answer = ring(m, rng, tones, [0.011, 0.009, 0.007, 0.004, 0.003], [0.8, 1.0, 0.7, 0.4, 0.2])
    creaking = norm(np.convolve(knocks, answer)[:n])
    # The dry rub of wood on wood under it: much quieter, and swelling and
    # fading with the creak.
    near = np.convolve(np.abs(creaking), np.ones(400) / 400, mode="same")
    rub = norm(band(rng.standard_normal(n), 700, 3200)) * norm(near)
    return amp * (creaking + 0.12 * rub)


def shifted(x, start):
    """`x`, `start` seconds later."""
    out = np.zeros(len(x))
    offset = int(start * SR)
    out[offset:] = x[: len(x) - offset]
    return out


def chest(event, rng, n):
    if event == "open":
        x = wood_ring(n, rng, 0.45, rng.uniform(150, 180), decay=0.035)
        length = rng.uniform(0.5, 0.6)
        return x + creak(n, rng, rng.uniform(0.03, 0.05), length, (38, rng.uniform(105, 130)), 0.8)
    # Closing: the lid comes down, falls shut and bounces once.
    down = rng.uniform(0.3, 0.36)
    x = creak(n, rng, 0.0, down, (rng.uniform(95, 115), 45), 1.3)
    x += wood_ring(n, rng, 1.0, rng.uniform(105, 130), start=down, decay=0.075)
    x += shifted(thump(n, rng, 70, 0.06, 1.1), down)
    bounce = down + rng.uniform(0.07, 0.09)
    x += wood_ring(n, rng, 0.3, rng.uniform(130, 155), start=bounce, decay=0.04)
    # The room inside the box answers the thud.
    hollow = band(rng.standard_normal(n), 120, 420) * np.exp(-seconds(n) / 0.05)
    return x + shifted(0.4 * norm(hollow), down)


def main():
    cli = soundcraft()
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        for event in ("open", "close"):
            for i in range(1, VARIANTS + 1):
                name = f"chest_{event}_{i}"
                rng = rng_for(name)
                n = int(SR * (LENGTH[1] + 0.3))
                x = finish(chest(event, rng, n), LENGTH)
                raw = Path(tmp) / f"{name}.wav"
                write_wav24(raw, x)
                out = OUT_DIR / f"{name}.wav"
                subprocess.run(
                    [cli, "convert", str(raw), str(out), "--bit-depth", "16", "--dither"],
                    check=True,
                    stdout=subprocess.DEVNULL,
                )
                print(f"{out}  {len(x) / SR:.3f} s")


if __name__ == "__main__":
    main()

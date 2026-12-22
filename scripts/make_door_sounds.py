#!/usr/bin/env python3
"""Builds the sounds of a wooden door opening and closing, finished with SoundCraft.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). No recording
and no sample from others goes into these sounds: each one is synthesised
here from noise and from decaying sine waves, with the building blocks of
`scripts/make_block_sounds.py`:

- opening: the latch lifts (a small, bright click), then the hinge turns (a
  short creak: a thin, wavering tone that rises a little, with a dry rasp of
  noise under it), and the panel swings with a soft, hollow knock of wood;
- closing: a short creak as the panel swings back, then the panel meets the
  frame (a firm, low knock of wood with a thump) and the latch drops into
  place (a click right after the knock).

The number of variants, two each, and the length limits come from
game-mechanics/SOUND.md (Loudness and length, "Wooden door opens or
closes"). Each variant is drawn from a random generator seeded with the
sound's name, so the same script always makes the same sounds, and is
levelled as the block sounds are; the game sets the relative loudness.

The takes are written as 24 bit, 44.1 kHz mono WAV files to a temporary
folder, and SoundCraft (`soundcraft-cli convert`, TOOLS.md) turns each into
the finished 16 bit WAV `assets/sounds/blocks/wooden_door_<open|close>_<n>.wav`,
dithered. Needs numpy, scipy and `soundcraft-cli` (path in $SOUNDCRAFT_CLI,
else on PATH). Run it from the repository root:

    python3 scripts/make_door_sounds.py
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
    burst,
    finish,
    rng_for,
    seconds,
    soundcraft,
    thump,
    wood_ring,
    write_wav24,
)

# Variants and length limits in seconds (game-mechanics/SOUND.md).
VARIANTS = 2
LENGTH = (0.2, 0.4)


def creak(n, rng, start, length, f0, amp):
    """A hinge creak: a thin tone that wavers and rises a little, made rough
    by quick pulses, with a rasp of noise in the same band."""
    t = seconds(n)
    inside = (t >= start) & (t < start + length)
    local = np.clip((t - start) / length, 0.0, 1.0)
    # The pitch rises by up to a fifth over the creak and wavers.
    rise = rng.uniform(1.15, 1.45)
    wobble = 1.0 + 0.04 * np.sin(2 * np.pi * rng.uniform(9, 17) * t)
    freq = f0 * (1.0 + (rise - 1.0) * local) * wobble
    phase = 2 * np.pi * np.cumsum(freq) / SR
    tone = np.sin(phase) + 0.5 * np.sin(2 * phase + 0.3) + 0.25 * np.sin(3 * phase + 1.1)
    # Stick and slip: the tone comes in quick, uneven pulses.
    pulse_rate = rng.uniform(55, 90)
    pulses = 0.5 + 0.5 * np.sign(np.sin(2 * np.pi * pulse_rate * t + rng.uniform(0, 6)))
    pulses = np.convolve(pulses, np.ones(40) / 40, mode="same")
    envelope = np.sin(np.pi * local) ** 0.6 * inside
    rasp = band(rng.standard_normal(n), f0 * 1.5, f0 * 6.0) * 0.35
    return amp * (tone * pulses + rasp) * envelope


def click(n, rng, start, amp):
    """The latch: a small, bright click."""
    return burst(n, rng, 2500, 9000, 0.0015, amp, start=start)


def door(event, rng, n):
    if event == "open":
        x = click(n, rng, 0.0, 0.7)
        creak_start = rng.uniform(0.02, 0.04)
        x += creak(n, rng, creak_start, rng.uniform(0.16, 0.24), rng.uniform(420, 620), 0.45)
        x += wood_ring(n, rng, 0.35, rng.uniform(180, 230), start=creak_start, decay=0.04)
        return x
    # Closing: the swing back, the knock against the frame, the latch.
    swing = rng.uniform(0.08, 0.12)
    x = creak(n, rng, 0.0, swing, rng.uniform(380, 520), 0.25)
    x += wood_ring(n, rng, 1.0, rng.uniform(140, 175), start=swing, decay=0.06)
    shifted = np.zeros(n)
    knock = thump(n, rng, 85, 0.04, 1.0)
    offset = int(swing * SR)
    shifted[offset:] = knock[: n - offset]
    x += shifted
    x += click(n, rng, swing + rng.uniform(0.012, 0.025), 0.5)
    return x


def main():
    cli = soundcraft()
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        for event in ("open", "close"):
            for i in range(1, VARIANTS + 1):
                name = f"wooden_door_{event}_{i}"
                rng = rng_for(name)
                n = int(SR * (LENGTH[1] + 0.3))
                x = finish(door(event, rng, n), LENGTH)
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

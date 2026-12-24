#!/usr/bin/env python3
"""Builds the item sounds: the eating bite, a tool or sword that breaks and
an item that is picked up, finished with SoundCraft.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). No recording
and no sample from others goes into these sounds: each one is synthesised
here from noise, the way the real event makes its sound. A bite is a soft
crunch: a few small clusters of noise grains (the food breaking between the
teeth) over a soft low thump (the jaw closing), with no tone in it. A tool
that breaks is a dry snap (the handle giving way), a short ring of the struck
head and a few pieces that knock down after it. A pickup is an item slipped
into a bag: a short brush of cloth that ends in a soft, muted pat.

The variants and the lengths are those of game-mechanics/SOUND.md, Loudness
and length (eating bite: 3 variants, 0.1 to 0.2 s; tool or sword breaks: 1
variant, 0.3 to 0.6 s; pickup: 3 variants, 0.05 to 0.12 s). Each variant is
drawn from a random generator seeded with the sound's name, so the same script
always makes the same sounds. Each take is levelled like the block sounds
(the loudest 50 ms at -18 dBFS RMS, peaks at most -1 dBFS); the game sets
the loudness of the group.

The helpers are those of make_block_sounds.py. The takes are written as
24 bit, 44.1 kHz mono WAV files to a temporary folder, and SoundCraft
(`soundcraft-cli convert`, TOOLS.md) turns each into the finished 16 bit WAV
`assets/sounds/items/<name>_<n>.wav`, dithered. Needs numpy, scipy and
`soundcraft-cli` (path in $SOUNDCRAFT_CLI, else on PATH). Run it from the
repository root:

    python3 scripts/make_item_sounds.py
"""

import subprocess
import tempfile
from pathlib import Path

import numpy as np

import make_block_sounds as b

OUT_DIR = Path("assets/sounds/items")

# Variants and length in seconds (game-mechanics/SOUND.md, Loudness and length).
BITE_VARIANTS = 3
BITE_LENGTH = (0.1, 0.2)
TOOL_BREAK_VARIANTS = 1
TOOL_BREAK_LENGTH = (0.3, 0.6)
PICKUP_VARIANTS = 3
PICKUP_LENGTH = (0.05, 0.12)


def bite(rng, n):
    """The raw take of one bite."""
    crunch = b.noise_grains(n, rng, count=int(rng.integers(28, 40)), start=0.004, spread=0.07, lo=900, hi=4500, grain_ms=(0.8, 2.5), shape="uniform", amp=0.5)
    soft_crunch = b.lowpass(crunch, 3500)
    # The jaw closing: a soft, low thump under the first crunch.
    jaw = b.thump(n, rng, 110, 0.03, amp=1.0)
    return b.norm(soft_crunch + jaw)


def tool_break(rng, n):
    """The raw take of a tool or sword that breaks."""
    x = b.burst(n, rng, 900, 9000, 0.006, 1.0)
    x += b.noise_grains(n, rng, count=30, start=0.0, spread=0.06, lo=1200, hi=7000, grain_ms=(0.3, 1.2), amp=0.6)
    x += b.wood_ring(n, rng, 0.8, 240, decay=0.04)
    x += b.stone_ring(n, rng, 0.45, 1500, 4200, 5, (0.03, 0.07))
    x += b.thump(n, rng, 120, 0.03, 0.5)
    for start in (0.13, 0.22, 0.34):
        x += b.wood_ring(n, rng, 0.3, rng.uniform(320, 620), start=start, decay=0.025)
        x += b.burst(n, rng, 1500, 7000, 0.004, 0.2, start=start)
    return b.norm(x)


def pickup(rng, n):
    """The raw take of one item picked up."""
    t = b.seconds(n)
    pat = rng.uniform(0.032, 0.04)
    # The brush of cloth: it swells towards the pat and stops there.
    swell = np.where(t < pat, (t / pat) ** 1.5, np.exp(-(t - pat) / 0.008))
    brush = b.norm(b.band(rng.standard_normal(n), 900, rng.uniform(3200, 4200))) * swell
    # The pat: the item meets the bottom of the bag, dull and soft.
    x = 0.35 * brush
    late = int(pat * b.SR)
    x[late:] += b.thump(n - late, rng, rng.uniform(170, 230), 0.014, amp=0.9)
    x += b.burst(n, rng, 250, 1100, 0.01, 0.5, start=pat, rise_ms=1.5)
    return b.norm(x)


# Name, variants, length limits and maker of each item sound.
SOUNDS = [
    ("eating_bite", BITE_VARIANTS, BITE_LENGTH, bite),
    ("tool_break", TOOL_BREAK_VARIANTS, TOOL_BREAK_LENGTH, tool_break),
    ("pickup", PICKUP_VARIANTS, PICKUP_LENGTH, pickup),
]


def main():
    cli = b.soundcraft()
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        for sound, variants, length, take in SOUNDS:
            for i in range(1, variants + 1):
                name = f"{sound}_{i}"
                n = int(b.SR * (length[1] + 0.3))
                x = b.finish(take(b.rng_for(name), n), length)
                raw = Path(tmp) / f"{name}.wav"
                b.write_wav24(raw, x)
                out = OUT_DIR / f"{name}.wav"
                subprocess.run([cli, "convert", str(raw), str(out), "--bit-depth", "16", "--dither"], check=True, stdout=subprocess.DEVNULL)
                print(f"{out}  {len(x) / b.SR:.3f} s")


if __name__ == "__main__":
    main()

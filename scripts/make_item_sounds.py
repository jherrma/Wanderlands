#!/usr/bin/env python3
"""Builds the item sounds: the eating bite, finished with SoundCraft.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). No recording
and no sample from others goes into these sounds: each one is synthesised
here from noise, the way the real event makes its sound. A bite is a soft
crunch: a few small clusters of noise grains (the food breaking between the
teeth) over a soft low thump (the jaw closing), with no tone in it.

The variants and the length are those of game-mechanics/SOUND.md, Loudness
and length (eating bite: 3 variants, 0.1 to 0.2 s). Each variant is drawn
from a random generator seeded with the sound's name, so the same script
always makes the same sounds. Each take is levelled like the block sounds
(the loudest 50 ms at -18 dBFS RMS, peaks at most -1 dBFS); the game sets
the loudness of the group.

The helpers are those of make_block_sounds.py. The takes are written as
24 bit, 44.1 kHz mono WAV files to a temporary folder, and SoundCraft
(`soundcraft-cli convert`, TOOLS.md) turns each into the finished 16 bit WAV
`assets/sounds/items/eating_bite_<n>.wav`, dithered. Needs numpy, scipy and
`soundcraft-cli` (path in $SOUNDCRAFT_CLI, else on PATH). Run it from the
repository root:

    python3 scripts/make_item_sounds.py
"""

import subprocess
import tempfile
from pathlib import Path

import make_block_sounds as b

OUT_DIR = Path("assets/sounds/items")

# Variants and length in seconds (game-mechanics/SOUND.md, Loudness and length).
BITE_VARIANTS = 3
BITE_LENGTH = (0.1, 0.2)


def bite(rng, n):
    """The raw take of one bite."""
    crunch = b.noise_grains(n, rng, count=int(rng.integers(28, 40)), start=0.004, spread=0.07, lo=900, hi=4500, grain_ms=(0.8, 2.5), shape="uniform", amp=0.5)
    soft_crunch = b.lowpass(crunch, 3500)
    # The jaw closing: a soft, low thump under the first crunch.
    jaw = b.thump(n, rng, 110, 0.03, amp=1.0)
    return b.norm(soft_crunch + jaw)


def main():
    cli = b.soundcraft()
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        for i in range(1, BITE_VARIANTS + 1):
            name = f"eating_bite_{i}"
            n = int(b.SR * (BITE_LENGTH[1] + 0.3))
            x = b.finish(bite(b.rng_for(name), n), BITE_LENGTH)
            raw = Path(tmp) / f"{name}.wav"
            b.write_wav24(raw, x)
            out = OUT_DIR / f"{name}.wav"
            subprocess.run([cli, "convert", str(raw), str(out), "--bit-depth", "16", "--dither"], check=True, stdout=subprocess.DEVNULL)
            print(f"{out}  {len(x) / b.SR:.3f} s")


if __name__ == "__main__":
    main()

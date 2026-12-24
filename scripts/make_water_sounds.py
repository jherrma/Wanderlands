#!/usr/bin/env python3
"""Builds the sounds of the player's eyes going under water and coming back
out, finished with SoundCraft.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). No recording
and no sample from others goes into these sounds: each one is synthesised
here from noise and short tones, in three parts:

- a soft swish: water noise that swells in and dies away, dull for going
  under and bright for coming out. It keeps its colour and holds next to
  nothing below 350 Hz, so that it is neither a thump nor a whirl;
- fine splashing: many short grains of noise;
- a few drops: short tones, each at a fixed pitch.

The number of variants, one each, and the length limits come from
game-mechanics/SOUND.md (Loudness and length, "Eyes go under" and "Eyes come
out"). Each is drawn from a random generator seeded with a fixed name, that
of the take chosen by ear, so the same script always makes the same sounds.
Each is levelled as the block sounds are; the game sets the relative
loudness.

The helpers are those of make_block_sounds.py. The takes are written as
24 bit, 44.1 kHz mono WAV files to a temporary folder, and SoundCraft
(`soundcraft-cli convert`, TOOLS.md) turns each into the finished 16 bit WAV
`assets/sounds/water/<name>_<n>.wav`, dithered. Needs numpy, scipy and
`soundcraft-cli` (path in $SOUNDCRAFT_CLI, else on PATH). Run it from the
repository root:

    python3 scripts/make_water_sounds.py
"""

import subprocess
import tempfile
from pathlib import Path

import numpy as np

import make_block_sounds as b

OUT_DIR = Path("assets/sounds/water")

# Length limits in seconds (game-mechanics/SOUND.md, Loudness and length).
LENGTH = (0.3, 0.5)

# Below this, in Hz, a take is faded out steeply, so that no low thump is left.
LOWEST = 350


def swell(n):
    """The loudness of the swish: it rises softly over 50 ms, with no knock at
    the start, and dies away."""
    t = b.seconds(n)
    rise = 0.5 - 0.5 * np.cos(np.pi * np.clip(t / 0.05, 0, 1))
    return rise * np.exp(-np.clip(t - 0.07, 0, None) / 0.08)


def swish(n, rng, lo, hi):
    """Water noise between `lo` and `hi` Hz whose loudness ripples a little."""
    ripple = b.lowpass(rng.standard_normal(n), 18)
    ripple = 1 + 0.35 * ripple / np.max(np.abs(ripple))
    return b.norm(b.band(rng.standard_normal(n), lo, hi)) * swell(n) * ripple


def splashing(n, rng, lo, hi):
    """Fine splashing: short grains of noise between `lo` and `hi` Hz."""
    return b.norm(b.noise_grains(n, rng, 26, 0.03, 0.3, lo, hi, grain_ms=(4.0, 14.0)))


def drops(n, rng, lo, hi):
    """Five drops: tones between `lo` and `hi` Hz that die at once. The pitch
    of a drop stays the same: tones that slide sound like a whirl."""
    x = np.zeros(n)
    for _ in range(5):
        first = int((0.08 + 0.26 * rng.random() ** 1.3) * b.SR)
        t = b.seconds(n - first)
        tone = np.exp(rng.uniform(np.log(lo), np.log(hi)))
        loud = rng.uniform(0.4, 1.0) * np.exp(-t / 0.011) * b.attack(n - first, 1.5)
        x[first:] += loud * np.sin(2 * np.pi * tone * t)
    return x


def take(rng, n, water, tones, splash_amp, drop_amp):
    """The raw take of one sound: its swish in the band `water`, its drops in
    the band `tones` (both Hz)."""
    lo, hi = water
    x = swish(n, rng, lo, hi)
    x += splash_amp * splashing(n, rng, lo * 1.3, hi * 1.5)
    x += drop_amp * drops(n, rng, *tones)
    return b.norm(b.highpass(b.highpass(x, LOWEST), LOWEST))


# Name of each sound, one variant each, the name its random generator is
# seeded with, and what `take` needs: the band of the swish, the band of the
# drops, the loudness of the splashing and of the drops.
SOUNDS = [
    ("eyes_under", "C_under", (450, 1500), (500, 900), 0.25, 0.35),
    ("eyes_out", "C_out", (900, 4000), (1000, 1900), 0.3, 0.3),
]


def main():
    cli = b.soundcraft()
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        for sound, seed, *parts in SOUNDS:
            name = f"{sound}_1"
            n = int(b.SR * (LENGTH[1] + 0.3))
            x = b.finish(take(b.rng_for(seed), n, *parts), LENGTH)
            raw = Path(tmp) / f"{name}.wav"
            b.write_wav24(raw, x)
            path = OUT_DIR / f"{name}.wav"
            subprocess.run([cli, "convert", str(raw), str(path), "--bit-depth", "16", "--dither"], check=True, stdout=subprocess.DEVNULL)
            print(f"{path}  {len(x) / b.SR:.3f} s")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Builds the sounds of the player's eyes going under water and coming back
out, finished with SoundCraft.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). No recording
and no sample from others goes into these sounds: each one is synthesised
here from noise and from the ringing of air bubbles, the way real water
makes its sound:

- going under: the water closes over the ears (a rush of noise that turns
  dull and low as it closes), then a few bubbles rise past;
- coming out: the water runs off the ears (a dull rush that opens and turns
  bright), then a few drops fall back into the water.

A bubble in water rings like a small bell that dies at once, and its tone
climbs as it nears the surface: a short sine that rises in pitch.

The number of variants, one each, and the length limits come from
game-mechanics/SOUND.md (Loudness and length, "Eyes go under" and "Eyes come
out"). Each is drawn from a random generator seeded with the sound's name,
so the same script always makes the same sounds, and is levelled as the
block sounds are; the game sets the relative loudness.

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


def rush(n, rng, cutoff, loud):
    """Water rushing: noise whose upper edge follows `cutoff` (Hz for each
    sample) and whose loudness follows `loud`. The moving edge is a fade
    between a few fixed ones."""
    noise = rng.standard_normal(n)
    edges = np.geomspace(200, 6400, 11)
    layers = np.array([b.lowpass(noise, edge) for edge in edges])
    # Every layer at the same loudness, so that the rush does not grow
    # quiet only for turning dull.
    layers /= np.sqrt(np.mean(layers**2, axis=1, keepdims=True))
    place = np.interp(np.log(cutoff), np.log(edges), np.arange(len(edges)))
    low = np.minimum(place.astype(int), len(edges) - 2)
    share = place - low
    at = np.arange(n)
    return ((1 - share) * layers[low, at] + share * layers[low + 1, at]) * loud


def bubble(n, rng, start, tone, tau, amp):
    """One bubble or drop: a sine that climbs from `tone` and dies away."""
    x = np.zeros(n)
    first = int(start * b.SR)
    t = b.seconds(n - first)
    freq = tone * (1.0 + rng.uniform(5, 9) * t)
    phase = 2 * np.pi * np.cumsum(freq) / b.SR
    x[first:] = amp * np.sin(phase) * np.exp(-t / tau) * b.attack(n - first, 2.0)
    return x


def under(rng, n):
    """The raw take of the eyes going under."""
    t = b.seconds(n)
    cutoff = 220 + 2600 * np.exp(-t / 0.045)
    loud = b.attack(n, 12.0) * np.exp(-t / 0.11)
    x = 0.32 * rush(n, rng, cutoff, loud)
    x += b.thump(n, rng, 85, 0.06, amp=0.5)
    for start in (0.09, 0.15, 0.19, 0.27):
        x += bubble(n, rng, start + rng.uniform(-0.01, 0.01), rng.uniform(260, 520), 0.03, rng.uniform(0.12, 0.22))
    return b.norm(x)


def out(rng, n):
    """The raw take of the eyes coming back out."""
    t = b.seconds(n)
    cutoff = 300 + 4200 * (1 - np.exp(-t / 0.07))
    loud = (1 - np.exp(-t / 0.03)) * np.exp(-t / 0.085)
    x = 0.45 * rush(n, rng, cutoff, loud)
    for start in (0.17, 0.24, 0.31):
        x += bubble(n, rng, start + rng.uniform(-0.015, 0.015), rng.uniform(700, 1300), 0.016, rng.uniform(0.08, 0.14))
    return b.norm(x)


# Name and maker of each sound, one variant each.
SOUNDS = [("eyes_under", under), ("eyes_out", out)]


def main():
    cli = b.soundcraft()
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        for sound, take in SOUNDS:
            name = f"{sound}_1"
            n = int(b.SR * (LENGTH[1] + 0.3))
            x = b.finish(take(b.rng_for(name), n), LENGTH)
            raw = Path(tmp) / f"{name}.wav"
            b.write_wav24(raw, x)
            path = OUT_DIR / f"{name}.wav"
            subprocess.run([cli, "convert", str(raw), str(path), "--bit-depth", "16", "--dither"], check=True, stdout=subprocess.DEVNULL)
            print(f"{path}  {len(x) / b.SR:.3f} s")


if __name__ == "__main__":
    main()

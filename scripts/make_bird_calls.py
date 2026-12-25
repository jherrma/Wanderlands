#!/usr/bin/env python3
"""Builds the calls of the birds, three for each kind (game-mechanics/BIRDS.md,
Calls), from field recordings of real birds.

The recordings are from xeno-canto and dedicated to the public domain (CC0-1.0);
ATTRIBUTION.md names each one and who made it. The repository holds only the
piece of each recording that is used, `assets-src/sounds/birds/<bird>_call_<n>.flac`.
The table TAKES says where in the recording it was cut.

Each piece loses the rumble and hum below the bird's voice (and, for the robin,
another bird above it), its ends are faded, and it is levelled as the ear hears
it to the loudness of the birds' other sounds (`make_bird_sounds.py`). SoundCraft
writes the finished file `assets/sounds/creatures/<bird>_call_<n>.wav`
(`export_sounds.py`). Needs numpy, scipy, ffmpeg and `soundcraft-cli`. Run it from
the repository root, for all birds or for those named:

    python3 scripts/make_bird_calls.py [bird ...]

To cut the pieces anew after changing TAKES, download the recordings from
https://xeno-canto.org/<number> to a folder, named `XC<number>.<ending>`, and name
the folder first:

    python3 scripts/make_bird_calls.py --cut <folder> [bird ...]
"""

import subprocess
import sys
from pathlib import Path

import numpy as np
from scipy import signal

import export_sounds
import make_block_sounds as b

SR = export_sounds.SR
OUT_DIR = Path("assets/sounds/creatures")
PIECES = Path("assets-src/sounds/birds")

# (xeno-canto number, start, end) of each call, in seconds. An end inside a longer
# song lies in the gap between two notes.
TAKES = {
    "sparrow": [(1152146, 0.09, 0.49), (1152146, 2.59, 2.95), (1152146, 5.51, 5.83)],
    "blue_tit": [(973366, 0.02, 1.15), (973366, 5.96, 7.14), (973366, 14.79, 15.93)],
    "robin": [(1185224, 1.52, 2.62), (1185223, 1.12, 2.06), (1185223, 2.52, 3.36)],
    "blackbird": [(1078474, 0.11, 0.94), (1078474, 1.055, 2.05), (1078474, 2.63, 3.72)],
    "owl": [(835723, 0.98, 2.42), (835723, 4.08, 4.88), (835723, 4.89, 6.60)],
}
# What is kept of each kind's recordings, in Hz, and the fade at the end in seconds.
VOICE = {
    "sparrow": (1200, 16000, 0.08),
    "blue_tit": (2500, 16000, 0.03),
    "robin": (1800, 7500, 0.08),
    "blackbird": (1100, 16000, 0.06),
    "owl": (400, 5000, 0.25),
}
FADE_IN = 0.008


def cut(folder, kind):
    """Cuts the pieces of `kind` out of the whole recordings in `folder`."""
    PIECES.mkdir(parents=True, exist_ok=True)
    for n, (number, start, end) in enumerate(TAKES[kind], 1):
        found = sorted(Path(folder).glob(f"XC{number}.*"))
        if not found:
            sys.exit(f"XC{number} is not in {folder}")
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(found[0]), "-map", "0:a:0", "-map_metadata", "-1",
                        "-af", f"atrim={start}:{end},asetpts=PTS-STARTPTS", "-ac", "1", "-ar", str(SR), "-sample_fmt", "s16",
                        "-fflags", "+bitexact", "-flags:a", "+bitexact", str(PIECES / f"{kind}_call_{n}.flac")], check=True)


def read(path):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-ac", "1", "-ar", str(SR), "-f", "f32le", "-"],
                         check=True, stdout=subprocess.PIPE).stdout
    return np.frombuffer(raw, "<f4").astype(float)


def call(kind, n):
    low, high, fade_out = VOICE[kind]
    x = read(PIECES / f"{kind}_call_{n}.flac")
    x = signal.sosfiltfilt(signal.butter(3, [low, high], btype="bandpass", fs=SR, output="sos"), x)
    for seconds, end in ((FADE_IN, slice(None)), (fade_out, slice(None, None, -1))):
        k = int(seconds * SR)
        x[end][:k] *= 0.5 - 0.5 * np.cos(np.pi * np.arange(k) / k)
    return b.levelled(x, b.ear_weighted(x), -20)


def main(args):
    folder = None
    if args[:1] == ["--cut"]:
        if len(args) < 2:
            sys.exit("--cut needs the folder of the recordings")
        folder, args = args[1], args[2:]
    unknown = [k for k in args if k not in TAKES]
    if unknown:
        sys.exit(f"unknown bird: {', '.join(unknown)}; known: {', '.join(TAKES)}")
    kinds = args or list(TAKES)
    if folder:
        for kind in kinds:
            cut(folder, kind)
    export_sounds.export(OUT_DIR, ((f"{kind}_call_{n}", call(kind, n)) for kind in kinds for n in (1, 2, 3)))


if __name__ == "__main__":
    main(sys.argv[1:])

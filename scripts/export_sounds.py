"""Writes the finished takes of the sound scripts as the files the game loads.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). Each take is
written as a 24 bit, 44.1 kHz mono WAV file to a temporary folder, and
SoundCraft (`soundcraft-cli convert`, TOOLS.md) turns it into the 16 bit WAV of
the game, dithered. Needs numpy and `soundcraft-cli` (path in $SOUNDCRAFT_CLI,
else on PATH).
"""

import os
import shutil
import subprocess
import sys
import tempfile
import wave
from pathlib import Path

import numpy as np

SR = 44100


def soundcraft():
    cli = os.environ.get("SOUNDCRAFT_CLI") or shutil.which("soundcraft-cli")
    if not cli:
        sys.exit("soundcraft-cli not found: set SOUNDCRAFT_CLI or put it on PATH (TOOLS.md, SoundCraft)")
    return cli


def write_wav24(path, x):
    pcm = np.clip(np.round(x * (2**23 - 1)), -(2**23), 2**23 - 1).astype("<i4")
    raw = pcm.tobytes()
    data = b"".join(raw[i : i + 3] for i in range(0, len(raw), 4))
    with wave.open(str(path), "wb") as f:
        f.setnchannels(1)
        f.setsampwidth(3)
        f.setframerate(SR)
        f.writeframes(data)


def export(folder, takes):
    """Writes every (name, take) of `takes` to `<folder>/<name>.wav`."""
    cli = soundcraft()
    folder.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        raw = Path(tmp) / "take.wav"
        for name, x in takes:
            write_wav24(raw, x)
            out = folder / f"{name}.wav"
            subprocess.run([cli, "convert", str(raw), str(out), "--bit-depth", "16", "--dither"], check=True, stdout=subprocess.DEVNULL)
            print(f"{out}  {len(x) / SR:.3f} s")

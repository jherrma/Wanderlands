#!/usr/bin/env python3
"""Builds the cries of the birds: the sounds each kind makes when it is hurt and
when it dies (game-mechanics/SOUND.md, Loudness and length). Their calls are
recordings of real birds: `make_bird_calls.py`.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). No recording and no
sample from others goes into these sounds, and none was imitated: every note is
written below.

A note is a whistle whose pitch follows a drawn curve, with overtones, a second,
slightly different voice (a bird has two), breath that follows the pitch, and
small random wander in pitch and strength. Hurt, a bird gives one or two harsh
cries in its own register; dying, a shaking one that sinks and runs out of breath.

Every take goes through SoundCraft for a softer top and a little of the space of
a tree's crown. Loudness is levelled as the ear hears it, the same for every
file; the game sets the loudness of the group. Each take is drawn from a random
generator seeded with the sound's name, so the same script always makes the same
sounds. SoundCraft (`soundcraft-cli`, TOOLS.md) also writes the finished 16 bit
WAV `assets/sounds/creatures/<bird>_<event>_<n>.wav`, dithered. Needs numpy,
scipy and `soundcraft-cli` (path in $SOUNDCRAFT_CLI, else on PATH). Run it from
the repository root, for all birds or for those named:

    python3 scripts/make_bird_sounds.py [bird ...]
"""

import json
import subprocess
import sys
import tempfile
import warnings
from pathlib import Path

import numpy as np
from scipy.interpolate import PchipInterpolator
from scipy.io import wavfile

import make_block_sounds as b
import export_sounds

SR = b.SR
OUT_DIR = Path("assets/sounds/creatures")
# Variants and length in seconds (game-mechanics/SOUND.md, Loudness and length).
HURT = (2, (0.2, 0.5))
DEATH = (1, (0.4, 1.0))


# ------------------------------------------------------------ a bird's voice


def drift(rng, n, hz):
    """Slow random wander, about -1 to 1."""
    x = b.lowpass(rng.standard_normal(n + SR // 4), hz)[SR // 4 :]
    return x / (np.std(x) * 2 + 1e-12)


def note(rng, length, pitch, shape=None, overtones=(0.06, 0.02), breath=0.05, second=0.12,
         flutter=(0, 0), rough=(0, 0)):
    """One note. `pitch` is Hz at evenly spaced moments, or (place, Hz) pairs;
    `shape` is (place, strength) pairs. `flutter` is (times per second, share of
    the pitch), `rough` is (times per second, share of the strength)."""
    length *= rng.uniform(0.95, 1.05)
    n = int(length * SR)
    t = np.arange(n) / SR
    u = np.linspace(0, 1, n)
    if not isinstance(pitch[0], tuple):
        pitch = list(zip(np.linspace(0, 1, len(pitch)), pitch))
    places, hz = zip(*pitch)
    f = np.exp(PchipInterpolator(places, np.log(hz))(u))
    f *= rng.uniform(0.985, 1.015) * (1 + 0.004 * drift(rng, n, 25))
    f *= 1 + flutter[1] * np.sin(2 * np.pi * flutter[0] * t + rng.uniform(0, 6))
    phase = 2 * np.pi * np.cumsum(f) / SR
    x = np.sin(phase)
    for k, amount in enumerate(overtones, 2):
        x += amount * np.sin(k * phase + rng.uniform(0, 6)) * (k * f < 11000)
    # The other side of the syrinx: a touch flat, and coming and going.
    x += second * np.sin(phase * 0.994 + rng.uniform(0, 6)) * (0.6 + 0.4 * drift(rng, n, 12))
    # Breath: noise that sits around the pitch, wherever that is.
    x += breath * (b.norm(b.lowpass(rng.standard_normal(n), 500)) * np.sin(phase * 1.003)) * 2
    x *= 1 - rough[1] * (0.5 + 0.5 * np.sin(2 * np.pi * rough[0] * t + rng.uniform(0, 6)))
    x *= 1 + 0.12 * drift(rng, n, 18)
    shape = shape or [(0, 0), (0.25, 1), (0.6, 0.8), (1, 0)]
    places, strength = zip(*shape)
    env = np.clip(PchipInterpolator(places, strength)(u), 0, None)
    edge = min(n // 3, int(0.007 * SR))  # no click at either end
    ramp = 0.5 - 0.5 * np.cos(np.pi * np.arange(edge) / edge)
    env[:edge] *= ramp
    env[-edge:] *= ramp[::-1]
    return x * env


def phrase(parts):
    """Joins (gap before it in seconds, strength, note) parts."""
    out, at = np.zeros(int(2.2 * SR)), 0
    for gap, strength, x in parts:
        at += int(gap * SR)
        out[at : at + len(x)] += strength * x
        at += len(x)
    return out[:at]


# ------------------------------------------------------------- hurt and dying

# The pitch around which each kind cries, in Hz, and how rough its voice is.
CRIES = {"sparrow": (3000, 0.5), "blue_tit": (4200, 0.35), "robin": (3400, 0.4), "blackbird": (2500, 0.55), "owl": (1150, 0.6)}


def cry(kind, rng, event, variant):
    pitch, rough = CRIES[kind]

    def harsh(length, *bend, shape=None, shake=0):
        return note(rng, length, tuple(pitch * k for k in bend), shape or [(0, 0), (0.12, 1), (0.6, 0.8), (1, 0)],
                    overtones=(0.35, 0.15), breath=0.3, second=0.4, flutter=(rng.uniform(22, 28), shake),
                    rough=(rng.uniform(110, 140), rough))

    if event == "death":
        return phrase([(0, 1.0, harsh(0.16, 1.0, 1.35, 1.1)),
                       (0.03, 0.8, harsh(0.45, 1.15, 0.95, 0.75, 0.6, shape=[(0, 0), (0.1, 1), (0.5, 0.5), (1, 0)], shake=0.06))])
    if variant == 1:
        return harsh(0.22, 1.0, 1.4, 1.15, 0.9)
    return phrase([(0, 0.9, harsh(0.09, 1.1, 1.45, 1.2)), (0.025, 1.0, harsh(0.15, 1.15, 1.35, 0.95))])


# ------------------------------------------------------------------ SoundCraft


def soundcraft(lines, out):
    """Runs the engine commands `lines` on a new session and returns its mix, mono."""
    script = out.with_suffix(".txt")
    first = ("session.new", {"name": "bird", "sample_rate": SR})
    script.write_text("".join(f"{name} {json.dumps(args)}\n" for name, args in [first, *lines]))
    end = ("file.bounce_mix", {"path": str(out), "format": "wav", "bit_depth": "32f", "dither": False})
    with script.open("a") as f:
        f.write(f"{end[0]} {json.dumps(end[1])}\n")
    subprocess.run([export_sounds.soundcraft(), "script", str(script)], check=True, stdout=subprocess.DEVNULL)
    return read(out)


def read(path):
    with warnings.catch_warnings():  # SoundCraft writes an extra chunk that scipy skips
        warnings.simplefilter("ignore", wavfile.WavFileWarning)
        rate, x = wavfile.read(path)
    assert rate == SR, f"{path} is at {rate} Hz"
    x = x.astype(float) / (np.iinfo(x.dtype).max if x.dtype.kind == "i" else 1)
    return x.mean(axis=1) if x.ndim > 1 else x


def in_the_tree(x, limits, tmp):
    """Softens the top and adds the close, leafy space of a crown."""
    dry = tmp / "dry.wav"
    export_sounds.write_wav24(dry, b.norm(np.concatenate([x, np.zeros(int(0.6 * SR))])) * 0.5)
    eq = {"hpf_on": 1, "hpf_freq": 900, "lpf_on": 1, "lpf_freq": 8000,
          "high_mid_freq": 4500, "high_mid_gain": -2.5, "high_mid_q": 0.8}
    room = {"mix": 14, "pre_delay": 9, "decay": 0.35, "size": 25, "damping": 4500, "width": 0, "low_cut": 150}
    wet = soundcraft([
        ("track.new", {"kind": "audio", "format": "mono", "name": "call"}),
        ("file.import_audio", {"path": str(dry), "track": "call", "at": 0, "new_tracks": False}),
        ("mix.insert", {"track": "call", "slot": 0, "plugin": "eq_7band", "params": eq}),
        ("mix.insert", {"track": "call", "slot": 1, "plugin": "room_reverb", "params": room}),
    ], tmp / "wet.wav")
    wet = b.trim(wet, limits)
    fade = int(0.08 * SR)  # the tail dies away, however long the cry is
    wet[-fade:] *= 0.5 + 0.5 * np.cos(np.pi * np.arange(fade) / fade)
    return b.levelled(wet, b.ear_weighted(wet), -20)


def takes(kinds):
    with tempfile.TemporaryDirectory() as folder:
        tmp = Path(folder)
        for kind in kinds:
            for event, (variants, length) in {"hurt": HURT, "death": DEATH}.items():
                for variant in range(1, variants + 1):
                    name = f"{kind}_{event}_{variant}"
                    yield name, in_the_tree(cry(kind, b.rng_for(name), event, variant), length, tmp)


def main(names):
    unknown = [k for k in names if k not in CRIES]
    if unknown:
        sys.exit(f"unknown bird: {', '.join(unknown)}; known: {', '.join(CRIES)}")
    export_sounds.export(OUT_DIR, takes(names or CRIES))


if __name__ == "__main__":
    main(sys.argv[1:])

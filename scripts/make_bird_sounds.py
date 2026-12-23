#!/usr/bin/env python3
"""Builds the sounds of the birds: three calls for each kind
(game-mechanics/BIRDS.md, Calls), and the sounds it makes when it is hurt and
when it dies (game-mechanics/SOUND.md, Loudness and length).

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). No recording and no
sample from others goes into these sounds, and none was imitated: every note is
written below.

A day bird's note is a whistle whose pitch follows a drawn curve, with weak
overtones, a second, slightly different voice (a bird has two), breath that
follows the pitch, and small random wander in pitch and strength. The kinds
differ in register, rhythm and tone:

- sparrow: a few separate, short, slightly rough chirps, middle register
- blue tit: one to three thin high notes, then a quick low trill
- robin: a hurried, rippling phrase of many different notes that falls away
- blackbird: a few slow, round, low whistles, then a faint twitter
- owl: low, breathy hoots, the last one long and sinking

The variants of a kind are different phrases, not one phrase at other pitches.
Hurt, a bird gives one or two harsh cries in its own register; dying, a shaking
one that sinks and runs out of breath.

The owl's tone is SoundCraft's subtractive synth, played from notes with glide;
its sinking end is SoundCraft's pitch shifter, automated. Python adds the breath.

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

SR = b.SR
OUT_DIR = Path("assets/sounds/creatures")
# Variants and length in seconds (game-mechanics/BIRDS.md, Calls;
# game-mechanics/SOUND.md, Loudness and length).
CALL = (3, (0.3, 1.2))
OWL_CALL = (3, (0.8, 2.0))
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


# -------------------------------------------------------------- the day birds


def sparrow(rng, variant):
    def chirp(length, *pitch, rough=0.45):
        return note(rng, length, pitch, [(0, 0), (0.18, 1), (0.5, 0.75), (0.75, 0.5), (1, 0)], overtones=(0.24, 0.09),
                    breath=0.16, second=0.25, rough=(rng.uniform(85, 105), rough))

    if variant == 1:  # three even chirps, the last one drawn down
        return phrase([(0, 0.85, chirp(0.10, 2350, 3250, 2700, 2300)),
                       (0.13, 1.0, chirp(0.11, 2450, 3400, 2750, 2350)),
                       (0.16, 0.8, chirp(0.15, 2500, 3150, 2550, 2050))])
    if variant == 2:  # a short one and a long, questioning one that turns up
        return phrase([(0, 0.8, chirp(0.075, 3000, 2600, 2250)),
                       (0.09, 1.0, chirp(0.19, 2300, 3100, 2500, 2450, 2950, 2800, rough=0.35))])
    # a quick pair, a rest, a quick pair
    return phrase([(0, 0.75, chirp(0.07, 2500, 3200, 2700)),
                   (0.05, 1.0, chirp(0.10, 2700, 3350, 2500, 2200)),
                   (0.22, 0.7, chirp(0.065, 2400, 3050, 2650)),
                   (0.055, 0.9, chirp(0.12, 2600, 3200, 2350, 2150))])


def blue_tit(rng, variant):
    def high(length, *pitch):
        return note(rng, length, pitch, [(0, 0), (0.3, 1), (0.7, 0.85), (1, 0)], overtones=(0.03,), breath=0.05, second=0.1)

    def trill(count, start, end, first_gap, gap, slower=1.0):
        parts = []
        for i in range(count):
            f = start * (end / start) ** (i / max(1, count - 1))
            x = note(rng, 0.036, (f * 1.13, f, f * 0.9), [(0, 0), (0.25, 1), (1, 0)], overtones=(0.10, 0.03), breath=0.08)
            swell = 0.7 + 0.3 * np.sin(np.pi * (i + 0.7) / count)
            parts.append((first_gap if i == 0 else gap * slower**i * rng.uniform(0.92, 1.08), swell, x))
        return parts

    if variant == 1:  # two high notes and a level trill
        return phrase([(0, 0.65, high(0.10, 4550, 4700, 4600)), (0.055, 0.7, high(0.11, 4600, 4650, 4450))]
                      + trill(7, 3350, 3150, 0.05, 0.029))
    if variant == 2:  # three quick steps down, then a short trill that falls
        return phrase([(0, 0.6, high(0.065, 4800, 4700)), (0.04, 0.65, high(0.065, 4450, 4350)),
                       (0.04, 0.7, high(0.075, 4150, 4000))] + trill(5, 3300, 2750, 0.06, 0.034))
    # one long, bending high note, then a long trill that runs down like a spring
    return phrase([(0, 0.65, high(0.19, 4250, 4700, 4650, 4500))] + trill(9, 3450, 3050, 0.06, 0.020, slower=1.10))


def robin(rng, variant):
    def n(length, *pitch, **more):
        return note(rng, length, pitch, more.pop("shape", None), overtones=(0.05, 0.015), breath=0.05, second=0.16, **more)

    fall = [(0, 0), (0.15, 1), (0.5, 0.7), (1, 0)]
    if variant == 1:  # a thin start, a ripple, a long sigh
        return phrase([(0, 0.55, n(0.12, 3900, 4150, 3700)),
                       (0.02, 0.8, n(0.05, 2900, 3300)), (0.012, 0.9, n(0.045, 3750, 3400)),
                       (0.012, 0.85, n(0.05, 2800, 3150)), (0.012, 0.9, n(0.045, 3600, 3300)),
                       (0.015, 0.8, n(0.05, 2700, 2950)),
                       (0.03, 1.0, n(0.24, 3500, 3300, 2700, 2350, shape=fall)),
                       (0.03, 0.4, n(0.07, 2900, 2600))])
    if variant == 2:  # a low call, a shimmer high above it, three drops
        return phrase([(0, 0.8, n(0.13, 2350, 2500, 2950)),
                       (0.03, 0.75, n(0.24, 3650, 3850, 3800, 3500, flutter=(27, 0.045))),
                       (0.04, 0.9, n(0.075, 3300, 2700)), (0.025, 0.75, n(0.075, 3000, 2450)),
                       (0.03, 0.6, n(0.13, 2750, 2350, 2150, shape=fall))])
    # a run climbing in little hooks, a wavering note at the top, a tumble
    return phrase([(0, 0.6, n(0.06, 2500, 2300, 2650)), (0.018, 0.7, n(0.055, 2850, 2600, 2950)),
                   (0.018, 0.8, n(0.055, 3200, 2950, 3350)), (0.02, 0.9, n(0.22, 3700, 3500, 3650, 3350, flutter=(13, 0.025))),
                   (0.03, 0.8, n(0.04, 4000, 3600)), (0.012, 0.8, n(0.04, 3500, 3100)), (0.012, 0.75, n(0.045, 3050, 2700)),
                   (0.015, 0.6, n(0.12, 2650, 2450, 2500, 2350, shape=fall))])


def blackbird(rng, variant):
    def flute(length, *pitch, **more):
        return note(rng, length, pitch, [(0, 0), (0.2, 0.9), (0.55, 1), (0.8, 0.7), (1, 0)], overtones=(0.10, 0.035),
                    breath=0.06, second=0.10, flutter=more.get("flutter", (6, 0.006)))

    def twitter(first_gap, *pitches):
        return [(first_gap if i == 0 else 0.014, 0.20 - 0.02 * i,
                 note(rng, 0.045, (f, f * 1.22, f * 0.95), overtones=(0.12,), breath=0.2, rough=(120, 0.4)))
                for i, f in enumerate(pitches)]

    if variant == 1:  # up, over the top, and a long low rest
        return phrase([(0, 0.8, flute(0.17, 1650, 1700, 1950)), (0.035, 1.0, flute(0.19, 2250, 2320, 2150)),
                       (0.05, 0.9, flute(0.27, 1500, 1720, 1700, 1600))] + twitter(0.05, 2900, 3300, 2700))
    if variant == 2:  # one long note that yodels between two pitches, and an answer
        return phrase([(0, 1.0, flute(0.38, (0, 1900), (0.30, 1950), (0.42, 1530), (0.62, 1550), (0.75, 2080), (1, 2000))),
                       (0.09, 0.8, flute(0.24, 1750, 1420, 1450))] + twitter(0.04, 2600, 3100))
    # three short steps and a slow swoop down
    return phrase([(0, 0.7, flute(0.10, 2050, 2100)), (0.035, 0.8, flute(0.10, 1720, 1760)),
                   (0.035, 0.85, flute(0.11, 1980, 2230)),
                   (0.05, 1.0, flute(0.33, 2350, 2200, 1700, 1500, 1520, flutter=(9, 0.012)))] + twitter(0.04, 3200, 2800, 3000))


# -------------------------------------------------------------------- the owl

# (start, length in seconds, MIDI note, velocity). The first note of each list is
# only there for the next one to glide away from; it is cut off.
LEAD = 0.4
OWL = {
    # a call, a rest, two quick hoots that lead into the long one
    1: [(0.00, 0.38, 65, 88), (0.62, 0.11, 63, 62), (0.80, 0.74, 65, 100)],
    # two long, low hoots, the second one lower
    2: [(0.00, 0.50, 63, 95), (0.80, 0.78, 61, 90)],
    # three soft, even hoots, then a longer, higher one
    3: [(0.00, 0.15, 62, 66), (0.30, 0.15, 62, 76), (0.60, 0.17, 63, 86), (0.94, 0.66, 66, 98)],
}


def owl(rng, variant, tmp):
    hoots = OWL[variant]
    ticks = lambda s: round(s * 1920)  # 960 ticks a beat at 120 beats a minute
    lines = [
        ("track.new", {"kind": "instrument", "format": "mono", "name": "owl", "instrument": "subtractive_synth"}),
        ("mix.instrument", {"track": "owl", "plugin": "subtractive_synth", "params": {
            "osc1_wave": 2, "osc2_wave": 3, "osc2_semitones": 12, "osc2_detune": 4, "osc_mix": 16,
            "cutoff": 900, "resonance": 0, "filter_env_amount": 12, "filter_attack": 90, "filter_decay": 400,
            "amp_attack": 45, "amp_decay": 500, "amp_sustain": 75, "amp_release": 90, "glide": 90, "velocity": 70}}),
        ("midi.new_clip", {"track": "owl", "start": 0, "end": {"seconds": 3}}),
        ("event.midi_note", {"clip": 2, "pitch": hoots[0][2] - 3, "start_ticks": 0, "length_ticks": 60, "velocity": 1}),
    ]
    for start, length, pitch, velocity in hoots:
        lines.append(("event.midi_note", {"clip": 2, "pitch": pitch, "start_ticks": ticks(LEAD + start),
                                          "length_ticks": ticks(length), "velocity": velocity}))
    # The long hoots swell and sink: the pitch shifter follows a drawn line.
    lines.append(("mix.insert", {"track": "owl", "slot": 0, "plugin": "pitch_shifter", "params": {"semitones": 0}}))
    bend = [(0, 0.0)]
    for start, length, _, _ in hoots:
        if length > 0.3:
            s = LEAD + start
            bend += [(s, 0.0), (s + 0.45 * length, 0.5), (s + 0.65 * length, 0.2), (s + length, -1.4), (s + length + 0.12, -2.0), (s + length + 0.16, 0.0)]
    for at, semitones in bend:
        lines.append(("automation.set_point", {"track": "owl", "param": "plugin:a:semitones", "at": {"seconds": at}, "value": semitones}))
    x = soundcraft(lines, tmp / "owl_tone.wav")[int(LEAD * SR) :]
    x = b.norm(x)
    # Breath: air rushing through the same throat, as strong as the tone is, a little ahead of it.
    env = b.lowpass(np.abs(x), 14)
    air = b.norm(b.band(rng.standard_normal(len(x)), 260, 620)) * 0.38 + b.norm(b.band(rng.standard_normal(len(x)), 700, 1700)) * 0.05
    t = np.arange(len(x)) / SR
    tremor = 1 + 0.10 * np.sin(2 * np.pi * rng.uniform(5.0, 6.5) * t + rng.uniform(0, 6)) + 0.05 * drift(rng, len(x), 9)
    end = int((hoots[-1][0] + hoots[-1][1] + 0.16) * SR)
    return (x * tremor + air * env / np.max(env))[:end]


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
    subprocess.run([b.soundcraft(), "script", str(script)], check=True, stdout=subprocess.DEVNULL)
    return read(out)


def read(path):
    with warnings.catch_warnings():  # SoundCraft writes an extra chunk that scipy skips
        warnings.simplefilter("ignore", wavfile.WavFileWarning)
        rate, x = wavfile.read(path)
    assert rate == SR, f"{path} is at {rate} Hz"
    x = x.astype(float) / (np.iinfo(x.dtype).max if x.dtype.kind == "i" else 1)
    return x.mean(axis=1) if x.ndim > 1 else x


def in_the_tree(x, limits, hoot, tmp):
    """Softens the top and adds the close, leafy space of a crown."""
    dry = tmp / "dry.wav"
    b.write_wav24(dry, b.norm(np.concatenate([x, np.zeros(int(0.6 * SR))])) * 0.5)
    eq = {"hpf_on": 1, "hpf_freq": 150 if hoot else 900, "lpf_on": 1, "lpf_freq": 2500 if hoot else 8000,
          "high_mid_freq": 4500, "high_mid_gain": 0 if hoot else -2.5, "high_mid_q": 0.8}
    room = {"mix": 18 if hoot else 14, "pre_delay": 14 if hoot else 9, "decay": 0.7 if hoot else 0.35,
            "size": 45 if hoot else 25, "damping": 2500 if hoot else 4500, "width": 0, "low_cut": 150}
    wet = soundcraft([
        ("track.new", {"kind": "audio", "format": "mono", "name": "call"}),
        ("file.import_audio", {"path": str(dry), "track": "call", "at": 0, "new_tracks": False}),
        ("mix.insert", {"track": "call", "slot": 0, "plugin": "eq_7band", "params": eq}),
        ("mix.insert", {"track": "call", "slot": 1, "plugin": "room_reverb", "params": room}),
    ], tmp / "wet.wav")
    wet = b.trim(wet, limits)
    fade = int(0.08 * SR)  # the tail dies away, however long the call is
    wet[-fade:] *= 0.5 + 0.5 * np.cos(np.pi * np.arange(fade) / fade)
    return b.levelled(wet, b.ear_weighted(wet), -20)


CALLS = {"sparrow": sparrow, "blue_tit": blue_tit, "robin": robin, "blackbird": blackbird, "owl": owl}


def main(names):
    unknown = [k for k in names if k not in CALLS]
    if unknown:
        sys.exit(f"unknown bird: {', '.join(unknown)}; known: {', '.join(CALLS)}")
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as folder:
        tmp = Path(folder)
        for kind in names or CALLS:
            calls = OWL_CALL if kind == "owl" else CALL
            for event, (variants, length) in {"call": calls, "hurt": HURT, "death": DEATH}.items():
                for variant in range(1, variants + 1):
                    name = f"{kind}_{event}_{variant}"
                    rng = b.rng_for(name)
                    hoot = kind == "owl" and event == "call"
                    if hoot:
                        x = owl(rng, variant, tmp)
                    elif event == "call":
                        x = CALLS[kind](rng, variant)
                    else:
                        x = cry(kind, rng, event, variant)
                    x = in_the_tree(x, length, hoot, tmp)
                    b.write_wav24(tmp / "out.wav", x)
                    out = OUT_DIR / f"{name}.wav"
                    subprocess.run([b.soundcraft(), "convert", str(tmp / "out.wav"), str(out), "--bit-depth", "16", "--dither"],
                                   check=True, stdout=subprocess.DEVNULL)
                    print(f"{out}  {len(x) / SR:.3f} s")


if __name__ == "__main__":
    main(sys.argv[1:])

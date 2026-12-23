#!/usr/bin/env python3
"""Builds the sounds of each creature kind, finished with SoundCraft: the one it
makes now and then, the one when it is hurt and the one when it dies, and for a
kind that strikes up close the one as it strikes.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). No recording
and no sample from others goes into these sounds: each one is synthesised
here the way a throat makes it. A train of pulses (the voice) with a little
breath is shaped by a few resonances (the mouth), which move as the mouth
opens and closes. The kinds differ in how low the voice is, how it moves, how
rough it is and how the sound is broken up:

- cow: one long low moo that swells as the mouth opens
- pig: a few short, rough, very low grunts
- sheep: one shaking bleat, higher than the cow
- chicken: a row of short clucks, the last one drawn up
- horse: a high whinny that shakes and falls
- fish: a few round bubbles, no voice
- wolf: one clear howl that rises, holds and falls
- gloomer: a very low, breathy groan that sinks
- murkling: a thin hiss with dry clicks in it
- archer: two quiet hummed notes behind the wrap over its mouth
- cackler: a hurried, high mutter of broken syllables, not its laugh

Hurt and dying, a kind keeps its voice and its mouth: hurt it gives one short
cry that jumps up and drops, and dying a longer one that sinks and runs out of
breath. The fish has no voice: hurt it slaps the water, and dying its bubbles
sink and stop. The murkling hisses sharply, and dying its clicks slow down.

The cackler's laugh is a run of short barks of its high voice, each a little
quicker and shriller than the last, that breaks into one long shaking shriek. It
is as long as the laugh in game-mechanics/CREATURES.md, The cackler's blast.

Striking, the gloomer heaves a rough growl up while its arms swing through the
air, the murkling hisses once, faster and faster, into the snap of its jaws, and
the wolf snarls low between its teeth and snaps them shut.

While it hunts, the murkling chitters: a quick run of sharp, dry clicks, each with a
short thin squeak in it, that hurries and rises.

The archer's shot is its bow, not its voice: the string snaps and hums low for a
moment as the arrow hisses away.

The variants and the lengths are those of game-mechanics/SOUND.md, Loudness
and length (Creatures: now and then, hurt, death and strike). Each variant is drawn from a random generator seeded with the sound's
name, so the same script always makes the same sounds. Each take is levelled
like the block sounds; the game sets the loudness of the group.

The helpers are those of make_block_sounds.py. SoundCraft
(`soundcraft-cli convert`, TOOLS.md) turns each take into the finished 16 bit
WAV `assets/sounds/creatures/<kind>_<event>_<n>.wav`, dithered. Needs numpy,
scipy and `soundcraft-cli` (path in $SOUNDCRAFT_CLI, else on PATH). Run it
from the repository root, for all kinds or for those named:

    python3 scripts/make_creature_sounds.py [kind ...]
"""

import subprocess
import sys
import tempfile
from pathlib import Path

import make_block_sounds as b
import numpy as np
from scipy import signal

OUT_DIR = Path("assets/sounds/creatures")

# Variants and length in seconds (game-mechanics/SOUND.md, Loudness and length).
EVENTS = {"call": (3, (0.3, 1.2)), "hurt": (2, (0.2, 0.5)), "death": (1, (0.4, 1.0))}
STRIKE = (2, (0.2, 0.4))
LAUGH = (2, (1.4, 1.5))
SHOOT = (2, (0.15, 0.3))
CHITTER = (3, (0.2, 0.5))


def curve(n, points):
    """A smooth curve over n samples through (place from 0 to 1, value) points."""
    places, values = zip(*points)
    x = np.interp(np.linspace(0, 1, n), places, values)
    k = max(3, n // 20)
    pad = np.pad(x, k, mode="edge")
    return np.convolve(pad, np.hanning(k) / np.sum(np.hanning(k)), mode="same")[k:-k]


def voice(rng, pitch, rough=0.01, breath=0.05, soft=1.2):
    """A train of voice pulses at the pitches `pitch` (Hz, one for each sample).

    `rough` shakes each moment's pitch and strength, `breath` mixes noise in, and
    a higher `soft` takes more of the high harmonics away."""
    n = len(pitch)
    wander = b.lowpass(rng.standard_normal(n), 40)
    wander /= np.max(np.abs(wander)) + 1e-12
    phase = np.cumsum(pitch * (1 + 3 * rough * wander)) / b.SR
    x = np.zeros(n)
    for k in range(1, 60):
        audible = pitch * k < 9000
        if not audible.any():
            break
        x += np.sin(2 * np.pi * k * phase) * audible / k**soft
    x *= 1 + 8 * rough * b.lowpass(rng.standard_normal(n), 60)
    x = b.norm(x)
    return x + breath * b.norm(b.highpass(rng.standard_normal(n), 300))


def mouth(x, resonances):
    """Shapes x by resonances (Hz, width in Hz, strength)."""
    out = np.zeros(len(x))
    for f, width, amp in resonances:
        num, den = signal.iirpeak(f, f / width, fs=b.SR)
        out += amp * signal.lfilter(num, den, x)
    return out


def opening(x, closed, opened, how_far):
    """x through a mouth that moves from `closed` to `opened` as how_far goes from 0 to 1."""
    return mouth(x, closed) * (1 - how_far) + mouth(x, opened) * how_far


def put(out, x, start):
    s = int(start * b.SR)
    m = min(len(x), len(out) - s)
    if m > 0:
        out[s : s + m] += x[:m]


def samples(length):
    return int(length * b.SR)


def cow(rng, n):
    m = samples(rng.uniform(0.95, 1.1))
    base = rng.uniform(108, 122)
    pitch = base * curve(m, [(0, 0.92), (0.3, 1.12), (0.7, 1.05), (1, 0.8)])
    x = voice(rng, pitch, rough=0.008, breath=0.04)
    x = opening(x, [(260, 90, 1.0), (750, 160, 0.15)], [(480, 120, 1.0), (880, 160, 0.6), (2300, 300, 0.12)],
                curve(m, [(0, 0), (0.25, 0.15), (0.5, 1), (0.8, 0.8), (1, 0.2)]))
    return x * curve(m, [(0, 0), (0.15, 0.6), (0.5, 1), (0.85, 0.7), (1, 0)])


def pig(rng, n):
    out = np.zeros(n)
    at = 0.0
    for _ in range(int(rng.integers(2, 4))):
        m = samples(rng.uniform(0.11, 0.17))
        pitch = rng.uniform(62, 80) * curve(m, [(0, 1.0), (0.4, 1.25), (1, 0.8)])
        x = voice(rng, pitch, rough=0.08, breath=0.55, soft=0.7)
        x = mouth(x, [(380, 130, 1.0), (1150, 220, 0.7), (2100, 400, 0.25)])
        put(out, b.norm(x * curve(m, [(0, 0), (0.12, 1), (0.6, 0.7), (1, 0)])) * rng.uniform(0.7, 1), at)
        at += m / b.SR + rng.uniform(0.04, 0.09)
    return out


def sheep(rng, n):
    m = samples(rng.uniform(0.65, 0.85))
    t = b.seconds(m)
    shake = np.sin(2 * np.pi * rng.uniform(8.5, 10.5) * t)
    pitch = rng.uniform(265, 310) * curve(m, [(0, 0.95), (0.2, 1.06), (1, 0.9)]) * (1 + 0.035 * shake)
    x = voice(rng, pitch, rough=0.015, breath=0.12, soft=0.8)
    x = mouth(x, [(780, 150, 1.0), (1650, 220, 0.8), (2700, 350, 0.35)])
    return x * (0.62 + 0.38 * shake) * curve(m, [(0, 0), (0.08, 1), (0.7, 0.8), (1, 0)])


def chicken(rng, n):
    out = np.zeros(n)
    at, count = 0.0, int(rng.integers(3, 5))
    base = rng.uniform(470, 540)
    for i in range(count):
        last = i == count - 1
        m = samples(rng.uniform(0.2, 0.26) if last else rng.uniform(0.05, 0.07))
        rise = [(0, 0.9), (0.5, 1.25), (1, 1.6)] if last else [(0, 1.3), (1, 0.85)]
        x = voice(rng, base * curve(m, rise), rough=0.02, breath=0.12, soft=1.0)
        x = mouth(x, [(1050, 260, 1.0), (2300, 400, 0.6), (3600, 600, 0.25)])
        put(out, b.norm(x * curve(m, [(0, 0), (0.1, 1), (0.6, 0.7), (1, 0)])) * (0.9 if last else 0.75), at)
        at += m / b.SR + rng.uniform(0.07, 0.12)
    return out


def horse(rng, n):
    m = samples(rng.uniform(1.0, 1.15))
    t = b.seconds(m)
    shake = np.sin(2 * np.pi * np.cumsum(curve(m, [(0, 13), (1, 9)])) / b.SR)
    pitch = rng.uniform(820, 920) * curve(m, [(0, 0.75), (0.12, 1.1), (0.4, 0.95), (1, 0.42)])
    pitch *= 1 + curve(m, [(0, 0.01), (0.3, 0.06), (1, 0.09)]) * shake
    x = voice(rng, pitch, rough=0.015, breath=0.3, soft=1.1)
    x = mouth(x, [(900, 350, 1.0), (1900, 450, 0.7), (3100, 700, 0.35)])
    x *= 0.75 + 0.25 * shake
    return x * curve(m, [(0, 0), (0.08, 0.9), (0.4, 1), (0.8, 0.5), (1, 0)]) * np.minimum(1, t / 0.02)


def fish(rng, n):
    out = np.zeros(n)
    at = 0.0
    for _ in range(int(rng.integers(4, 7))):
        m = samples(rng.uniform(0.05, 0.09))
        f = rng.uniform(330, 620)
        pitch = f * np.linspace(1.0, rng.uniform(1.5, 1.9), m) ** 1.5
        x = np.sin(2 * np.pi * np.cumsum(pitch) / b.SR) * np.exp(-b.seconds(m) / 0.028) * b.attack(m, 4)
        put(out, x * rng.uniform(0.5, 1) * np.linspace(1, 0, m), at)
        at += rng.uniform(0.06, 0.15)
    return out


def wolf(rng, n):
    m = samples(rng.uniform(1.05, 1.18))
    pitch = rng.uniform(400, 450) * curve(m, [(0, 0.62), (0.25, 1.0), (0.65, 1.03), (1, 0.72)])
    pitch *= 1 + 0.006 * np.sin(2 * np.pi * 5 * b.seconds(m))
    x = voice(rng, pitch, rough=0.003, breath=0.02, soft=2.2)
    x = mouth(x, [(430, 260, 1.0), (900, 260, 0.35)])
    return x * curve(m, [(0, 0), (0.2, 0.8), (0.6, 1), (1, 0)])


def gloomer(rng, n):
    m = samples(rng.uniform(1.0, 1.15))
    pitch = rng.uniform(56, 64) * curve(m, [(0, 1.1), (0.3, 1.0), (1, 0.7)])
    x = voice(rng, pitch, rough=0.05, breath=0.45, soft=0.9)
    x = opening(x, [(210, 80, 1.0), (520, 140, 0.4)], [(330, 110, 1.0), (640, 160, 0.5), (1500, 400, 0.08)],
                curve(m, [(0, 0), (0.4, 1), (1, 0)]))
    return x * curve(m, [(0, 0), (0.25, 1), (0.6, 0.8), (1, 0)])


def murkling(rng, n):
    m = samples(rng.uniform(0.55, 0.8))
    hiss = b.norm(b.band(rng.standard_normal(m), 3200, 7500)) * curve(m, [(0, 0), (0.3, 0.45), (0.7, 0.3), (1, 0)])
    out = np.zeros(n)
    put(out, hiss, 0)
    at = rng.uniform(0.03, 0.08)
    while at < m / b.SR - 0.06:
        click = b.ring(samples(0.03), rng, [rng.uniform(1900, 2600), rng.uniform(3600, 4800)], [0.004, 0.003], [1.0, 0.6])
        put(out, click * rng.uniform(0.5, 1), at)
        at += rng.uniform(0.045, 0.12)
    return out


def archer(rng, n):
    out = np.zeros(n)
    base = rng.uniform(150, 170)
    up = rng.choice([1.19, 0.84, 1.26])
    at = 0.0
    for ratio, length in [(1.0, rng.uniform(0.28, 0.36)), (up, rng.uniform(0.42, 0.55))]:
        m = samples(length)
        x = voice(rng, base * ratio * curve(m, [(0, 0.97), (0.2, 1), (1, 0.98)]), rough=0.006, breath=0.1, soft=1.6)
        x = mouth(x, [(240, 100, 1.0), (1050, 200, 0.12)])
        put(out, b.norm(x * curve(m, [(0, 0), (0.2, 1), (0.7, 0.8), (1, 0)])), at)
        at += length + rng.uniform(0.02, 0.05)
    return out


def cackler(rng, n):
    out = np.zeros(n)
    at = 0.0
    mouths = [[(400, 110, 1.0), (1900, 250, 0.5)], [(650, 130, 1.0), (1150, 200, 0.7)], [(320, 90, 1.0), (2300, 300, 0.45)],
              [(550, 120, 1.0), (900, 180, 0.7)]]
    for _ in range(int(rng.integers(5, 8))):
        m = samples(rng.uniform(0.06, 0.12))
        start, end = rng.uniform(210, 380, 2)
        x = voice(rng, np.linspace(start, end, m), rough=0.03, breath=0.2, soft=0.9)
        x = mouth(x, mouths[int(rng.integers(len(mouths)))] + [(3000, 500, 0.2)])
        put(out, b.norm(x * curve(m, [(0, 0), (0.15, 1), (0.7, 0.8), (1, 0)])) * rng.uniform(0.6, 1), at)
        at += m / b.SR + rng.uniform(0.01, 0.06)
    return out


KINDS = {f.__name__: f for f in (cow, pig, sheep, chicken, horse, fish, wolf, gloomer, murkling, archer, cackler)}

# The throat of each kind with a voice: its pitch in a cry (Hz), how rough and
# how breathy it is, how soft, its mouth, and how long a cry and its last one
# are (s).
THROATS = {
    "cow": (165, 0.02, 0.12, 1.0, [(480, 130, 1.0), (900, 170, 0.7), (2300, 300, 0.2)], 0.40, 0.92),
    "pig": (420, 0.05, 0.25, 0.6, [(900, 220, 1.0), (1700, 300, 0.8), (3000, 500, 0.4)], 0.30, 0.70),
    "sheep": (380, 0.03, 0.18, 0.7, [(820, 160, 1.0), (1700, 230, 0.8), (2800, 350, 0.4)], 0.32, 0.75),
    "chicken": (820, 0.04, 0.2, 0.9, [(1250, 300, 1.0), (2500, 420, 0.7), (3800, 600, 0.3)], 0.22, 0.52),
    "horse": (620, 0.05, 0.35, 0.9, [(850, 330, 1.0), (1900, 450, 0.7), (3000, 700, 0.35)], 0.36, 0.92),
    "wolf": (640, 0.015, 0.08, 1.3, [(700, 260, 1.0), (1400, 300, 0.5)], 0.24, 0.80),
    "gloomer": (92, 0.07, 0.5, 0.7, [(340, 120, 1.0), (700, 170, 0.6), (1600, 400, 0.15)], 0.42, 0.95),
    "archer": (205, 0.025, 0.2, 1.3, [(300, 110, 1.0), (1050, 220, 0.25)], 0.28, 0.75),
    "cackler": (470, 0.05, 0.25, 0.8, [(650, 140, 1.0), (1500, 250, 0.7), (3000, 500, 0.3)], 0.30, 0.85),
}
# How many times in a second a kind's voice shakes, and by how much.
SHAKES = {"sheep": (10, 0.05), "horse": (12, 0.07), "chicken": (22, 0.05), "cackler": (17, 0.12)}


def cry(kind, rng, dying):
    """A cry of a kind with a voice: short, or its last."""
    pitch, rough, breath, soft, resonances, short, last = THROATS[kind]
    m = samples((last if dying else short) * rng.uniform(0.94, 1.06))
    if dying:
        bend = [(0, 0.95), (0.12, 1.1), (0.5, 0.8), (1, 0.45)]
        loud = [(0, 0), (0.05, 1), (0.4, 0.75), (0.8, 0.25), (1, 0)]
    else:
        bend = [(0, 0.8), (0.2, rng.uniform(1.15, 1.3)), (1, 0.75)]
        loud = [(0, 0), (0.08, 1), (0.5, 0.7), (1, 0)]
    pitch = pitch * rng.uniform(0.94, 1.06) * curve(m, bend)
    if kind in SHAKES:
        rate, by = SHAKES[kind]
        pitch = pitch * (1 + by * np.sin(2 * np.pi * rate * b.seconds(m)))
    x = b.norm(mouth(voice(rng, pitch, rough, breath, soft), resonances))
    if dying:
        # The voice gives way to breath.
        sigh = b.norm(mouth(rng.standard_normal(m), [(f, 3 * w, a) for f, w, a in resonances]))
        x = x + 0.35 * sigh * curve(m, [(0, 0), (0.4, 0.3), (0.7, 1), (1, 0.8)])
    return x * curve(m, loud)


def fish_cry(rng, dying):
    m = samples(rng.uniform(0.75, 0.85) if dying else rng.uniform(0.24, 0.3))
    out = np.zeros(m)
    slap = samples(0.12)
    put(out, b.norm(b.band(rng.standard_normal(slap), 500, 3200)) * np.exp(-b.seconds(slap) / 0.022) * b.attack(slap, 2), 0)
    at, step, base = 0.05, 0.05, rng.uniform(480, 560)
    while at < m / b.SR - 0.07:
        k = samples(0.07)
        sweep = base * np.linspace(1.0, 1.5, k)
        bubble = np.sin(2 * np.pi * np.cumsum(sweep) / b.SR) * np.exp(-b.seconds(k) / 0.022) * b.attack(k, 3) * np.linspace(1, 0, k)
        put(out, 0.7 * bubble * (1 - 0.6 * at / (m / b.SR)), at)
        at += step
        step *= 1.45 if dying else 1.1
        base *= 0.86 if dying else 1.08
    return out


def murkling_cry(rng, dying):
    m = samples(rng.uniform(0.8, 0.9) if dying else rng.uniform(0.26, 0.34))
    loud = [(0, 0), (0.06, 1), (0.4, 0.45), (1, 0)]
    out = b.norm(b.band(rng.standard_normal(m), 2600, 7500)) * curve(m, loud) * 0.7
    out += 0.5 * b.norm(voice(rng, 1500 * curve(m, [(0, 1.0), (0.15, 1.25), (1, 0.6)]), 0.05, 0.2, 1.4)) * curve(m, loud)
    at, step = 0.02, 0.03
    while at < m / b.SR - 0.04:
        put(out, 0.8 * b.ring(samples(0.03), rng, [rng.uniform(1900, 2600), rng.uniform(3600, 4800)], [0.004, 0.003], [1.0, 0.6]), at)
        at += step
        step *= 1.4 if dying else 1.05
    return out


def gloomer_strike(rng):
    m = samples(rng.uniform(0.36, 0.39))
    pitch, _, _, _, resonances, _, _ = THROATS["gloomer"]
    pitch = pitch * rng.uniform(0.9, 1.0) * curve(m, [(0, 0.8), (0.6, 1.5), (1, 1.1)])
    growl = b.norm(mouth(voice(rng, pitch, 0.12, 0.4, 0.6), resonances))
    swing = b.norm(b.band(rng.standard_normal(m), 300, 1400))
    return growl * curve(m, [(0, 0), (0.15, 0.7), (0.6, 1), (1, 0)]) + 0.6 * swing * curve(m, [(0, 0), (0.5, 0.1), (0.75, 1), (1, 0)])


def murkling_strike(rng):
    m = samples(rng.uniform(0.24, 0.28))
    out = 0.8 * b.norm(b.band(rng.standard_normal(m), 2200, 7000)) * curve(m, [(0, 0), (0.6, 1), (0.75, 0.1), (1, 0)])
    snap = samples(0.05)
    for start in (0.0, 0.012):
        click = b.ring(snap, rng, [rng.uniform(1100, 1500), rng.uniform(2600, 3400)], [0.008, 0.005], [1.0, 0.7])
        put(out, 1.6 * click, 0.75 * m / b.SR + start)
    return out


def murkling_chitter(rng):
    out = np.zeros(samples(0.5))
    at, step, pitch = 0.0, rng.uniform(0.042, 0.05), rng.uniform(1900, 2200)
    end = rng.uniform(0.32, 0.42)
    while at < end:
        m = samples(0.026)
        squeak = b.norm(voice(rng, pitch * curve(m, [(0, 1.3), (1, 0.85)]), 0.04, 0.3, 1.0)) * curve(m, [(0, 0), (0.15, 1), (1, 0)])
        click = b.ring(m, rng, [rng.uniform(2400, 3000), rng.uniform(4200, 5400)], [0.003, 0.002], [1.0, 0.8])
        put(out, (click + 0.45 * squeak) * rng.uniform(0.7, 1), at)
        at += step
        step *= 0.96
        pitch *= 1.02
    return out


def archer_shoot(rng):
    m = samples(rng.uniform(0.24, 0.28))
    t = b.seconds(m)
    f0 = rng.uniform(120, 140) * (1 + 0.25 * np.exp(-t / 0.02))
    phase = 2 * np.pi * np.cumsum(f0) / b.SR
    hum = sum(a * np.sin(k * phase) * np.exp(-t * k / 0.09) for k, a in ((1, 1.0), (2, 0.6), (3, 0.45), (5, 0.2)))
    snap = b.norm(b.band(rng.standard_normal(m), 900, 5000)) * np.exp(-t / 0.008)
    hiss = b.norm(b.band(rng.standard_normal(m), 1800, 6500)) * curve(m, [(0, 0), (0.15, 1), (0.4, 0.5), (1, 0)])
    return (b.norm(hum) + 0.8 * snap + 0.35 * hiss) * b.attack(m, 1) * curve(m, [(0, 1), (0.8, 0.8), (1, 0)])


def cackler_laugh(rng):
    n = samples(1.5)
    out = np.zeros(n)
    _, rough, breath, soft, resonances, _, _ = THROATS["cackler"]
    at, step, pitch = 0.0, rng.uniform(0.15, 0.17), rng.uniform(330, 380)
    while at < 0.92:
        m = samples(0.62 * step)
        x = voice(rng, pitch * curve(m, [(0, 1.25), (0.3, 1.1), (1, 0.75)]), rough, 0.35, soft)
        bark = b.norm(mouth(x, resonances)) * curve(m, [(0, 0), (0.08, 1), (0.5, 0.7), (1, 0)])
        put(out, bark * rng.uniform(0.7, 0.9), at)
        at += step
        step *= 0.93
        pitch *= rng.uniform(1.05, 1.1)
    m = n - samples(at)
    shake = 1 + 0.14 * np.sin(2 * np.pi * rng.uniform(13, 16) * b.seconds(m))
    x = voice(rng, pitch * 1.15 * shake * curve(m, [(0, 0.9), (0.4, 1.25), (1, 0.8)]), rough, breath, soft)
    put(out, b.norm(mouth(x, resonances)) * curve(m, [(0, 0), (0.08, 1), (0.75, 0.9), (1, 0)]), at)
    return out


def wolf_strike(rng):
    m = samples(rng.uniform(0.3, 0.36))
    pitch = rng.uniform(105, 125) * curve(m, [(0, 0.85), (0.6, 1.35), (1, 1.1)])
    snarl = mouth(voice(rng, pitch, 0.14, 0.5, 0.5), [(620, 200, 1.0), (1500, 320, 0.8), (2700, 500, 0.4)])
    out = b.norm(snarl) * curve(m, [(0, 0), (0.15, 0.6), (0.6, 1), (0.75, 0.15), (1, 0)])
    snap = samples(0.05)
    for start in (0.0, 0.009):
        click = b.ring(snap, rng, [rng.uniform(750, 1000), rng.uniform(1900, 2500)], [0.010, 0.006], [1.0, 0.6])
        put(out, 1.4 * click, 0.75 * m / b.SR + start)
    return out


STRIKES = {"gloomer": gloomer_strike, "murkling": murkling_strike, "wolf": wolf_strike}


def take(kind, event, rng):
    """One take of the sound of the kind for the event."""
    if event == "strike":
        return STRIKES[kind](rng)
    if event == "chitter":
        return murkling_chitter(rng)
    if event == "shoot":
        return archer_shoot(rng)
    if event == "laugh":
        return cackler_laugh(rng)
    if event == "call":
        return KINDS[kind](rng, samples(EVENTS["call"][1][1] + 0.3))
    dying = event == "death"
    if kind == "fish":
        return fish_cry(rng, dying)
    if kind == "murkling":
        return murkling_cry(rng, dying)
    return cry(kind, rng, dying)


def main(names):
    unknown = [k for k in names if k not in KINDS]
    if unknown:
        sys.exit(f"unknown creature: {', '.join(unknown)}; known: {', '.join(KINDS)}")
    cli = b.soundcraft()
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        for kind in names or KINDS:
            events = EVENTS | ({"strike": STRIKE} if kind in STRIKES else {}) | ({"laugh": LAUGH} if kind == "cackler" else {}) | ({"shoot": SHOOT} if kind == "archer" else {}) | ({"chitter": CHITTER} if kind == "murkling" else {})
            for event, (variants, length) in events.items():
                for i in range(1, variants + 1):
                    name = f"{kind}_{event}_{i}"
                    x = b.finish(b.norm(take(kind, event, b.rng_for(name))), length)
                    raw = Path(tmp) / f"{name}.wav"
                    b.write_wav24(raw, x)
                    out = OUT_DIR / f"{name}.wav"
                    subprocess.run([cli, "convert", str(raw), str(out), "--bit-depth", "16", "--dither"], check=True, stdout=subprocess.DEVNULL)
                    print(f"{out}  {len(x) / b.SR:.3f} s")


if __name__ == "__main__":
    main(sys.argv[1:])

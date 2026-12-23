#!/usr/bin/env python3
"""Builds the block sounds: step, landing, dig, break and place for every
block material, finished with SoundCraft.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). No recording
and no sample from others goes into these sounds: each one is synthesised
here from noise and from decaying sine waves, the way the real event makes
its sound:

- an impact is a short, low thump (the weight landing) and a click (the
  first touch), and, for glass, the ringing of the struck body (a few
  decaying sine waves at its resonant frequencies);
- stone, planks and logs are dull, solid knocks with designs of their own,
  in solid_knocks.py;
- a loose material (earth, sand, gravel, snow, grass, leaves, cloth) is a
  swarm of tiny grains, each a short burst of noise or a tiny ringing
  pebble, scattered in time and filtered to the material's band;
- a break is a crack followed by debris: grains or pieces that fall and
  settle, densest at first;
- a placed block of any material is set down with its whole weight: a very
  dull, heavy thud, and only a muffled trace of the material on it.

The materials and their block kinds, and the number of variants of each
sound, are those of game-mechanics/SOUND.md. Each variant is drawn from a
random generator seeded with the sound's name, so the same script always
makes the same sounds. Every take is levelled towards the same loudness
(the loudest 50 ms at -18 dBFS RMS; for the knocks of stone, planks and
logs and for every placed block at -20, weighted the way the ear hears low
tones),
but its peaks stay at most -1 dBFS, so a take with sharp peaks ends up a
little quieter; the game sets the relative loudness of each group.

The takes are written as 24 bit, 44.1 kHz mono WAV files to a temporary
folder, and SoundCraft (`soundcraft-cli convert`, TOOLS.md) turns each into
the finished 16 bit WAV `assets/sounds/blocks/<material>_<event>_<n>.wav`,
dithered. Needs numpy, scipy and `soundcraft-cli` (path in $SOUNDCRAFT_CLI,
else on PATH). Run it from the repository root, naming the materials to
build, or none to build them all:

    python3 scripts/make_block_sounds.py [material ...]
"""

import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
import wave
from pathlib import Path

import numpy as np
from scipy import signal

sys.path.insert(0, str(Path(__file__).resolve().parent))

import solid_knocks  # noqa: E402

SR = 44100
OUT_DIR = Path("assets/sounds/blocks")

# Variants per event (game-mechanics/SOUND.md, Loudness and length).
VARIANTS = {"step": 4, "land": 2, "dig": 4, "break": 3, "place": 3}

# Length limits in seconds per event (game-mechanics/SOUND.md). Glass
# breaking is the glass shatter, which is longer.
LENGTH = {
    "step": (0.08, 0.2),
    "land": (0.1, 0.25),
    "dig": (0.05, 0.15),
    "break": (0.3, 0.6),
    "place": (0.1, 0.3),
}
GLASS_BREAK_LENGTH = (0.6, 1.0)

MATERIALS = ["earth", "grass", "sand", "gravel", "snow", "stone", "planks", "log", "plant", "glass", "cloth"]


# ---------------------------------------------------------------- building blocks


def seconds(n_samples):
    return np.arange(n_samples) / SR


def band(x, lo, hi, order=2):
    """Band-pass filter between lo and hi Hz."""
    hi = min(hi, SR * 0.45)
    sos = signal.butter(order, [lo, hi], btype="bandpass", fs=SR, output="sos")
    return signal.sosfilt(sos, x)


def lowpass(x, f, order=2):
    sos = signal.butter(order, f, btype="lowpass", fs=SR, output="sos")
    return signal.sosfilt(sos, x)


def highpass(x, f, order=2):
    sos = signal.butter(order, f, btype="highpass", fs=SR, output="sos")
    return signal.sosfilt(sos, x)


def attack(n, ms):
    """A ramp from 0 to 1 over ms milliseconds, then 1."""
    k = max(1, int(SR * ms / 1000))
    env = np.ones(n)
    env[: min(k, n)] = np.linspace(0.0, 1.0, min(k, n))
    return env


def thump(n, rng, f0, tau, amp=1.0):
    """The low thud of a weight landing: a sine that drops in pitch and dies away."""
    t = seconds(n)
    f0 = f0 * rng.uniform(0.9, 1.1)
    freq = f0 * (1.0 + 0.8 * np.exp(-t / 0.008))
    phase = 2 * np.pi * np.cumsum(freq) / SR
    return amp * np.sin(phase) * np.exp(-t / tau) * attack(n, 1.0)


def burst(n, rng, lo, hi, tau, amp=1.0, start=0.0, rise_ms=0.5):
    """A burst of band-limited noise that dies away: a click, a scuff, a puff."""
    out = np.zeros(n)
    s = int(start * SR)
    if s >= n:
        return out
    m = n - s
    t = seconds(m)
    x = band(rng.standard_normal(m), lo, hi)
    x /= np.max(np.abs(x)) + 1e-12
    out[s:] = amp * x * np.exp(-t / tau) * attack(m, rise_ms)
    return out


def ring(n, rng, freqs, decays, amps, start=0.0):
    """A struck body ringing: decaying sines at its resonant frequencies."""
    out = np.zeros(n)
    s = int(start * SR)
    if s >= n:
        return out
    m = n - s
    t = seconds(m)
    for f, d, a in zip(freqs, decays, amps):
        if f >= SR * 0.45:
            continue
        out[s:] += a * np.exp(-t / d) * np.sin(2 * np.pi * f * t + rng.uniform(0, 2 * np.pi))
    out[s:] *= attack(m, 0.3)
    return out


def grain_times(rng, count, start, spread, shape="decay"):
    """When the grains of a swarm fall: decaying density, or evenly over spread."""
    if shape == "decay":
        times = start + rng.exponential(spread / 3.0, count)
        times = times[times < start + spread]
    else:
        times = start + rng.uniform(0, spread, count)
    return np.sort(times)


def noise_grains(n, rng, count, start, spread, lo, hi, grain_ms=(0.6, 3.0), shape="decay", amp=1.0):
    """A swarm of tiny noise grains, filtered to the band lo to hi."""
    x = np.zeros(n)
    for t0 in grain_times(rng, count, start, spread, shape):
        s = int(t0 * SR)
        length = int(SR * rng.uniform(*grain_ms) / 1000)
        if s + length >= n or length < 2:
            continue
        g = rng.standard_normal(length) * np.exp(-np.linspace(0, 4, length))
        x[s : s + length] += g * rng.lognormal(0, 0.6)
    x = band(x, lo, hi)
    peak = np.max(np.abs(x))
    return amp * x / peak if peak > 0 else x


def ringing_grains(n, rng, count, start, spread, f_lo, f_hi, decay_ms, shape="decay", amp=1.0, modes=2):
    """A swarm of tiny ringing pieces: pebbles, chips, shards."""
    x = np.zeros(n)
    for t0 in grain_times(rng, count, start, spread, shape):
        s = int(t0 * SR)
        if s >= n - 32:
            continue
        m = min(n - s, int(SR * decay_ms[1] / 1000 * 6))
        t = seconds(m)
        base = np.exp(rng.uniform(np.log(f_lo), np.log(f_hi)))
        g = np.zeros(m)
        for k in range(modes):
            f = base * (1.0 + k * rng.uniform(0.6, 1.9))
            d = rng.uniform(*decay_ms) / 1000 / (1 + 0.5 * k)
            g += np.exp(-t / d) * np.sin(2 * np.pi * f * t + rng.uniform(0, 2 * np.pi)) / (1 + k)
        g *= attack(m, 0.15)
        x[s : s + m] += g * rng.lognormal(0, 0.5)
    peak = np.max(np.abs(x))
    return amp * x / peak if peak > 0 else x


def norm(x):
    peak = np.max(np.abs(x))
    return x / peak if peak > 0 else x


# ---------------------------------------------------------------- materials

# Each material function gets the event, the random generator and the
# buffer length, and returns the raw take. "strength" makes landing heavier
# than a step.


def earth(event, rng, n):
    s = {"step": 0.6, "land": 1.0, "dig": 0.8, "break": 1.0}[event]
    if event == "break":
        x = thump(n, rng, 85, 0.05, 0.7)
        x += burst(n, rng, 200, 1800, 0.06, 0.8)
        x += noise_grains(n, rng, 160, 0.01, 0.42, 300, 3500, (1, 5), amp=0.7)
        x += noise_grains(n, rng, 30, 0.05, 0.35, 120, 700, (4, 12), amp=0.5)
        return x
    x = thump(n, rng, 95 if event != "land" else 70, 0.03 * s + 0.01, 0.8 * s)
    x += burst(n, rng, 180, 1600 if event != "dig" else 2600, 0.03 + 0.02 * s, 0.7 * s)
    x += noise_grains(n, rng, int(30 * s), 0.004, 0.09 + 0.05 * s, 700, 3500, (0.8, 3), amp=0.25 * s)
    return x


def grass(event, rng, n):
    x = earth(event, rng, n) * 0.8
    count = {"step": 140, "land": 200, "dig": 90, "break": 260}[event]
    spread = {"step": 0.11, "land": 0.15, "dig": 0.07, "break": 0.4}[event]
    # The blades: a dry, crisp crunch above the thud.
    x += noise_grains(n, rng, count, 0.003, spread, 2200, 9000, (0.4, 2.0), shape="even", amp=0.55)
    return x


def sand(event, rng, n):
    count = {"step": 420, "land": 600, "dig": 300, "break": 900}[event]
    spread = {"step": 0.13, "land": 0.18, "dig": 0.08, "break": 0.45}[event]
    shape = "decay" if event == "break" else "even"
    # Sand is a dense, fine hiss of grains with little body.
    x = noise_grains(n, rng, count, 0.003, spread, 1400, 7500, (0.3, 1.5), shape=shape, amp=0.9)
    x *= np.exp(-seconds(n) / (spread * 0.9))
    x += thump(n, rng, 110, 0.02, 0.35 if event != "land" else 0.6)
    x += burst(n, rng, 400, 2500, spread * 0.4, 0.3)
    return x


def gravel(event, rng, n):
    count = {"step": 45, "land": 70, "dig": 30, "break": 140}[event]
    spread = {"step": 0.14, "land": 0.18, "dig": 0.08, "break": 0.45}[event]
    # Gravel: a crunch of small stones knocking on each other.
    x = ringing_grains(n, rng, count, 0.002, spread, 1600, 5500, (2, 7), amp=0.8)
    x += noise_grains(n, rng, count * 3, 0.002, spread, 900, 6000, (0.5, 2.5), amp=0.45)
    x += thump(n, rng, 95, 0.025, 0.5 if event != "land" else 0.8)
    return x


def snow(event, rng, n):
    count = {"step": 260, "land": 360, "dig": 160, "break": 420}[event]
    spread = {"step": 0.15, "land": 0.18, "dig": 0.08, "break": 0.42}[event]
    # Snow: a soft, packed crunch, duller than sand, with a faint squeak.
    x = noise_grains(n, rng, count, 0.004, spread, 700, 3800, (0.8, 3.0), shape="even", amp=0.8)
    x *= np.exp(-seconds(n) / (spread * 0.8))
    x += burst(n, rng, 150, 900, spread * 0.5, 0.45)
    x += ringing_grains(n, rng, count // 12, 0.01, spread * 0.7, 900, 1800, (3, 8), amp=0.08, modes=1)
    x += thump(n, rng, 90, 0.025, 0.3 if event != "land" else 0.55)
    return x


def stone_ring(n, rng, amp, low=700, high=3600, count=6, decay=(0.006, 0.02), start=0.0):
    freqs = np.sort(np.exp(rng.uniform(np.log(low), np.log(high), count)))
    decays = rng.uniform(*decay, count)
    amps = rng.uniform(0.3, 1.0, count) * amp
    return ring(n, rng, freqs, decays, amps, start)


def wood_ring(n, rng, amp, f0, start=0.0, decay=0.04):
    f0 = f0 * rng.uniform(0.9, 1.1)
    ratios = [1.0, 2.3, 3.9, 5.4, 7.1]
    freqs = [f0 * r * rng.uniform(0.97, 1.03) for r in ratios]
    decays = [decay * rng.uniform(0.8, 1.2) / (1 + 0.6 * i) for i in range(len(ratios))]
    amps = [amp * a for a in (1.0, 0.6, 0.35, 0.2, 0.1)]
    return ring(n, rng, freqs, decays, amps, start)


def plant(event, rng, n):
    count = {"step": 140, "land": 180, "dig": 90, "break": 260}[event]
    spread = {"step": 0.14, "land": 0.18, "dig": 0.08, "break": 0.38}[event]
    # Leaves rustling against each other, with a soft swish.
    x = noise_grains(n, rng, count, 0.004, spread, 2500, 10000, (0.5, 2.5), shape="even", amp=0.7)
    x *= np.sin(np.pi * np.clip(seconds(n) / (spread + 0.01), 0, 1)) ** 0.7
    x += burst(n, rng, 500, 2800, spread * 0.5, 0.35, rise_ms=12)
    if event == "break":
        # Twigs snapping.
        for _ in range(rng.integers(2, 5)):
            t0 = rng.uniform(0.0, 0.2)
            x += burst(n, rng, 2000, 7000, 0.002, 0.5, start=t0)
            x += ring(n, rng, [rng.uniform(1400, 2600)], [0.006], [0.25], start=t0)
    return x


def glass_ring(n, rng, amp, low, high, count, decay, start=0.0):
    freqs = np.exp(rng.uniform(np.log(low), np.log(high), count))
    decays = rng.uniform(*decay, count)
    amps = rng.uniform(0.3, 1.0, count) * amp
    return ring(n, rng, freqs, decays, amps, start)


def glass(event, rng, n):
    if event == "break":
        # The shatter: a sharp crack, then shards falling and tinkling.
        x = burst(n, rng, 1500, 14000, 0.02, 1.0)
        x += glass_ring(n, rng, 0.7, 2000, 7000, 10, (0.05, 0.2))
        x += ringing_grains(n, rng, 110, 0.01, 0.75, 2500, 10000, (15, 90), amp=0.85, modes=3)
        x += noise_grains(n, rng, 200, 0.0, 0.5, 3000, 14000, (0.2, 1.0), amp=0.35)
        return x
    heavy = event == "land"
    # A hard tap on a pane: a click and a short, high ring.
    x = burst(n, rng, 2500, 12000, 0.002, 0.6)
    x += glass_ring(n, rng, 0.45 if event != "dig" else 0.6, 2200, 6500, 5, (0.02, 0.06))
    x += thump(n, rng, 110, 0.015 if not heavy else 0.03, 0.5 if not heavy else 0.8)
    return x


def cloth(event, rng, n):
    spread = {"step": 0.12, "land": 0.16, "dig": 0.07, "break": 0.35}[event]
    # Fabric and a soft filling: a muffled thud and a low rustle.
    x = thump(n, rng, 120, 0.03 if event != "land" else 0.05, 0.7)
    x += burst(n, rng, 200, 1200, spread * 0.45, 0.5, rise_ms=4)
    x += noise_grains(n, rng, int(spread * 900), 0.005, spread, 800, 4000, (1.0, 4.0), shape="even", amp=0.3)
    return lowpass(x, 3500)


def placed(material, rng, n):
    """A block set down: its weight as a slow, low thud, and on it what its
    material sounds like under that weight, muffled."""
    # Hz of the thud, its decay in seconds, the Hz above which the material is
    # muffled, the material's level.
    f0, tau, top, level = {
        "earth": (78, 0.045, 520, 0.55),
        "grass": (84, 0.040, 650, 0.6),
        "sand": (88, 0.034, 800, 0.75),
        "gravel": (80, 0.040, 750, 0.7),
        "snow": (92, 0.036, 620, 0.8),
        "plant": (98, 0.030, 850, 0.8),
        "glass": (108, 0.032, 900, 0.5),
        "cloth": (86, 0.042, 420, 0.7),
    }[material]
    t = seconds(n)
    if material == "glass":
        # A pane in its frame: held on all sides, so its tones die at once.
        x = ring(n, rng, [370, 560, 830], [0.016, 0.012, 0.008], [1.0, 0.8, 0.5])
    elif material == "gravel":
        # The stones press into each other once, too dull to rattle.
        x = noise_grains(n, rng, 60, 0.002, 0.07, 180, 900, (4, 10))
    elif material == "earth":
        x = burst(n, rng, 120, 700, 0.03, rise_ms=4)
    elif material == "cloth":
        x = burst(n, rng, 100, 500, 0.05, rise_ms=10)
    else:
        # Sand, snow, grass and leaves give way in one soft press.
        length = {"sand": 0.035, "snow": 0.05, "grass": 0.04, "plant": 0.055}[material]
        x = burst(n, rng, 200, 1500, length, rise_ms=8)
    x = norm(lowpass(x, top, 4)) * level
    f0 *= rng.uniform(0.94, 1.06)
    body = np.sin(2 * np.pi * np.cumsum(f0 * (1 + 0.5 * np.exp(-t / 0.012))) / SR)
    # A little an octave up, so that small speakers play the thud too.
    upper = np.sin(2 * np.pi * 2.1 * f0 * t) * np.exp(-t / (tau * 0.6))
    x += (body * np.exp(-t / tau) + 0.35 * upper) * attack(n, 5.0)
    return lowpass(x, top)


MATERIAL_FN = {
    "earth": earth,
    "grass": grass,
    "sand": sand,
    "gravel": gravel,
    "snow": snow,
    "plant": plant,
    "glass": glass,
    "cloth": cloth,
}


# ---------------------------------------------------------------- finishing


def rng_for(name):
    seed = int.from_bytes(hashlib.sha256(name.encode()).digest()[:8], "little")
    return np.random.default_rng(seed)


def trim(x, limits):
    """Cuts a take where it can no longer be heard, 50 dB under its peak,
    smoothed, and fades it out."""
    lo, hi = limits
    env = np.convolve(np.abs(x), np.ones(220) / 220, mode="same")
    peak = np.max(env)
    loud = np.nonzero(env > peak * 10 ** (-50 / 20))[0]
    end = loud[-1] + 1 if len(loud) else len(x)
    end = int(np.clip(end, lo * SR, hi * SR))
    x = x[:end].copy()
    fade = min(len(x) // 4, int(0.02 * SR))
    x[-fade:] *= np.linspace(1.0, 0.0, fade) ** 2
    return x


def ear_weighted(x):
    """A take as the ear hears it at a moderate level (B-weighting): the
    lowest tones count for less."""
    n = 2 * len(x)
    f2 = np.fft.rfftfreq(n, 1 / SR) ** 2
    w = 12194**2 * f2**1.5 / ((f2 + 20.6**2) * np.sqrt(f2 + 158.5**2) * (f2 + 12194**2))
    return np.fft.irfft(np.fft.rfft(x, n) * w * 10 ** (0.17 / 20), n)[: len(x)]


def levelled(x, heard, level):
    """`x` with the loudest 50 ms of `heard` at `level` dBFS RMS, and its own
    peaks at most -1 dBFS."""
    w = int(0.05 * SR)
    power = np.convolve(heard**2, np.ones(w) / w, mode="valid") if len(x) > w else np.array([np.mean(heard**2)])
    rms = np.sqrt(np.max(power))
    x = x * (10 ** (level / 20) / max(rms, 1e-9))
    p = np.max(np.abs(x))
    if p > 10 ** (-1 / 20):
        x *= 10 ** (-1 / 20) / p
    return x


def finish(x, limits):
    """Trims, fades and levels a raw take."""
    x = trim(highpass(x, 35), limits)  # no rumble below hearing
    return levelled(x, x, -18)


def finish_low(x, limits):
    """As `finish`, for takes of low tones: levelled as the ear hears them, to
    the -20 dB at which the takes of `finish` are heard on average."""
    x = trim(x, limits)
    return levelled(x, ear_weighted(x), -20)


def write_wav24(path, x):
    pcm = np.clip(np.round(x * (2**23 - 1)), -(2**23), 2**23 - 1).astype("<i4")
    raw = pcm.tobytes()
    data = b"".join(raw[i : i + 3] for i in range(0, len(raw), 4))
    with wave.open(str(path), "wb") as f:
        f.setnchannels(1)
        f.setsampwidth(3)
        f.setframerate(SR)
        f.writeframes(data)


def soundcraft():
    cli = os.environ.get("SOUNDCRAFT_CLI") or shutil.which("soundcraft-cli")
    if not cli:
        sys.exit("soundcraft-cli not found: set SOUNDCRAFT_CLI or put it on PATH (TOOLS.md, SoundCraft)")
    return cli


def build(material, cli, tmp):
    for event, count in VARIANTS.items():
        limits = GLASS_BREAK_LENGTH if (material, event) == ("glass", "break") else LENGTH[event]
        for i in range(1, count + 1):
            name = f"{material}_{event}_{i}"
            rng = rng_for(name)
            n = int(SR * (limits[1] + 0.3))
            if material in solid_knocks.DESIGNS:
                x = finish_low(solid_knocks.knock(material, event, i, limits[1]), limits)
            elif event == "place":
                x = finish_low(highpass(placed(material, rng, n), 35), limits)
            else:
                x = finish(MATERIAL_FN[material](event, rng, n), limits)
            raw = Path(tmp) / f"{name}.wav"
            write_wav24(raw, x)
            out = OUT_DIR / f"{name}.wav"
            subprocess.run([cli, "convert", str(raw), str(out), "--bit-depth", "16", "--dither"], check=True, stdout=subprocess.DEVNULL)
            print(f"{out}  {len(x) / SR:.3f} s")


def main(names):
    unknown = [m for m in names if m not in MATERIALS]
    if unknown:
        sys.exit(f"unknown material: {', '.join(unknown)}; known: {', '.join(MATERIALS)}")
    cli = soundcraft()
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        for material in names or MATERIALS:
            build(material, cli, tmp)


if __name__ == "__main__":
    main(sys.argv[1:])

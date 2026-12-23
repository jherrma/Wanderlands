"""The knocks of stone, planks and logs, for make_block_sounds.py.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md): synthesised from
decaying sine waves and a little filtered noise, with no recording.

Each material has four designs, chosen by ear by the operator to be dull and
solid (specification/SOUND.md, Goals). They differ in how the blow starts, what
follows it and how it fades. A material's four dig taps are one blow of each
design, so digging mixes them. The other events reuse the designs, lower,
heavier or softer.

The random draws of the dig taps and breaks are those of the versions the
operator heard: a change to their order or to a design's name changes the
sounds.
"""

import hashlib
import zlib

import numpy as np
from scipy import signal

SR = 44100

# ---------------------------------------------------------------- designs

# Stone: one round thud.
# thump: (Hz, decay in ms, level).  tones: the struck body, likewise.
# puff:  the blow's muffled noise, (low Hz, high Hz, decay in ms, level) or None.
# rise:  onset in ms, longer is softer.  top: everything above is cut, Hz.
STONE = {
    "stone_1": dict(thump=(105, 24, 1.0), tones=[(178, 14, 0.35)], puff=None, rise=7, top=300),
    "stone_2": dict(thump=(135, 18, 1.0), tones=[(236, 11, 0.45), (331, 8, 0.25)], puff=None, rise=4, top=550),
    "stone_3": dict(thump=(165, 13, 0.9), tones=[(290, 9, 0.4), (415, 7, 0.35), (610, 5, 0.2)],
                    puff=(150, 600, 6, 0.35), rise=2.5, top=900),
    "stone_4": dict(thump=(190, 10, 0.8), tones=[(370, 7, 0.4), (585, 6, 0.4), (840, 5, 0.35), (1130, 4, 0.2)],
                    puff=(250, 1100, 4, 0.4), rise=1.5, top=1500),
}

# Wood is built from layers with their own timing, for depth. Its body has many
# uneven, very short partials: one ringing note is what sounds hollow.
BOARD = [1, 1.37, 1.83, 2.21, 2.76, 3.4, 4.15]
TRUNK = [1, 1.29, 1.62, 2.08, 2.55, 3.3]

# contact: ms the striker stays on the wood; longer is softer and darker.
# body:    (lowest Hz, its decay in ms, how fast higher partials die, level).
# modes:   the body's partials as ratios.  tilt: how much weaker the higher are.
# weight:  (Hz, start of its downward glide as a factor, swell in ms, decay in
#          ms, level): the mass behind the surface.
# fibre:   (grains, spread in ms, low Hz, high Hz, grain ms, level) or None.
# second:  (delay in ms, level, pitch factor) of a second contact, or None.
# bed:     (low Hz, high Hz, decay in ms, level): quiet noise behind the blow.
# drive:   soft saturation that binds the layers.  top: everything above is cut.
# debris:  (pieces, spread in ms, level) that settle after a break.
STRUCK_WOOD = {
    # Cushioned: soft start, warm and full.
    "planks_1": dict(contact=2.9, body=(385, 15, 0.7, 1.3), modes=BOARD, tilt=0.8,
                     weight=(180, 1.2, 10, 18, 0.32), fibre=None, second=None,
                     bed=(180, 600, 22, 0.16), drive=1.2, top=1200, debris=(3, 215, 0.45)),
    # Tight: a firm start, then gone quickly.
    "planks_4": dict(contact=1.3, body=(410, 6, 0.4, 1.3), modes=BOARD, tilt=0.4,
                     weight=(150, 1.9, 2, 12, 0.38), fibre=(4, 6, 400, 1300, 2.0, 0.35), second=None,
                     bed=(300, 1200, 5, 0.15), drive=2.4, top=1900, debris=(3, 220, 0.6)),
    # Heavy trunk: a soft touch, then the weight swells up behind it.
    "log_1": dict(contact=4.2, body=(190, 17, 0.6, 1.3), modes=TRUNK, tilt=0.8,
                  weight=(90, 1.2, 16, 28, 0.6), fibre=None, second=None,
                  bed=(120, 420, 30, 0.16), drive=1.5, top=750, debris=(2, 220, 0.5)),
    # Chop: a firm bite, then a second, deeper thud.
    "log_3": dict(contact=1.7, body=(200, 10, 0.5, 1.1), modes=TRUNK, tilt=0.35,
                  weight=(98, 1.4, 5, 20, 0.55), fibre=(5, 14, 300, 1100, 2.5, 0.4), second=(20, 1.0, 0.72),
                  bed=(200, 800, 12, 0.12), drive=1.7, top=1400, debris=(4, 225, 0.6)),
    # Dense green wood: one thunk whose pitch drops quickly.
    "log_4": dict(contact=2.6, body=(190, 11, 0.6, 0.8), modes=TRUNK, tilt=0.6,
                  weight=(92, 2.5, 2, 26, 1.0), fibre=None, second=None,
                  bed=(150, 700, 9, 0.12), drive=2.0, top=1000, debris=(3, 220, 0.5)),
}

# contact, drive, top: as above.
# layers: (lowest Hz, partials as ratios, how much weaker the higher ones are,
#         decay in ms, how much faster the higher ones die, swell in ms,
#         downward bend as a factor, bend time in ms, level) each.
#         The hit's weight acts on every layer but the first.
# settle: (ms after a break, level) of one soft thud as the block comes to rest.
SMOOTH_WOOD = {
    # Thick tabletop: a firm knock, then the board underneath answers.
    "planks_2": dict(contact=1.7,
                     layers=[(430, BOARD, 0.6, 7, 0.6, 0, 1.0, 1, 1.0),
                             (225, [1, 1.52, 2.1, 2.8], 0.0, 17, 0.35, 8, 1.0, 1, 0.7)],
                     drive=1.3, top=1500, settle=(195, 0.32)),
    # Springy board: it gives under the blow, so its tone bends down.
    "planks_3": dict(contact=2.4,
                     layers=[(395, [1, 1.42, 1.95, 2.6, 3.3], 0.1, 12, 0.35, 0, 1.4, 11, 1.2),
                             (185, [1], 0, 12, 0, 3, 1.3, 11, 0.16)],
                     drive=1.6, top=1500, settle=(215, 0.36)),
    # Round trunk: wood and weight together; the depth fades last.
    "log_2": dict(contact=2.6,
                  layers=[(380, [1, 1.37, 1.83], 0.3, 13, 0.8, 0, 1.0, 1, 1.0),
                          (190, [1, 1.62], 0.3, 21, 0.4, 2, 1.06, 15, 0.8),
                          (86, [1], 0, 30, 0, 5, 1.1, 15, 0.6)],
                  drive=1.6, top=1000, settle=(165, 0.3)),
}

# Where and how each blow on wood lands, well apart from each other: (place on
# the block, contact, weight, fibre, delay of a second contact, how long the
# body lasts), the last five as factors.
HITS = [(0.13, 0.75, 0.65, 1.1, 1.25, 0.8), (0.29, 1.4, 1.1, 0.7, 0.8, 1.3),
        (0.40, 0.95, 0.8, 1.0, 1.0, 1.1), (0.50, 1.15, 1.4, 0.9, 0.62, 0.75)]
EVEN_HIT = 2  # the middling one of HITS, whose take shows a design best

# Which designs the variants of an event come from, in order.
DESIGNS = {
    "stone": {"step": (1, 2, 3, 4), "dig": (1, 2, 3, 4), "land": (2, 3), "break": (2, 3, 4), "place": (2, 3, 4)},
    "planks": {"step": (1, 2, 3, 4), "dig": (1, 2, 3, 4), "land": (1, 2), "break": (1, 2, 3), "place": (1, 2, 3)},
    "log": {"step": (1, 2, 3, 4), "dig": (1, 2, 3, 4), "land": (1, 2), "break": (1, 2, 4), "place": (1, 2, 4)},
}
# How an event differs from a dig tap, as factors: (pitch, length, softness of
# the contact, weight, where everything above is cut).
EVENTS = {
    "step": (1.0, 0.8, 1.6, 0.9, 0.8),
    "land": (0.85, 1.5, 1.6, 1.6, 0.75),
}
# The same for a placed block, which is set down with its whole weight: very
# dull and heavy. A log is low and long as it is.
PLACED = {
    "stone": (0.68, 2.4, 1.8, 2.0, 0.55),
    "planks": (0.7, 2.4, 1.8, 2.4, 0.55),
    "log": (0.85, 1.6, 1.6, 1.7, 0.6),
}
DIG = (1, 1, 1, 1, 1)


def factors(material, event):
    return PLACED[material] if event == "place" else EVENTS.get(event, DIG)

# ---------------------------------------------------------------- helpers


def butter(x, f, kind, order=2):
    return signal.sosfilt(signal.butter(order, f, btype=kind, fs=SR, output="sos"), x)


def unit(x):
    return x / (np.abs(x).max() + 1e-12)


def noise(rng, n, lo, hi):
    return unit(butter(rng.standard_normal(n + 2000), [lo, hi], "bandpass")[2000:])


def fade_in(x, ms):
    k = int(SR * ms / 1000)
    x[:k] *= 0.5 - 0.5 * np.cos(np.pi * np.arange(k) / k)


def fade_out(x, seconds):
    k = int(SR * seconds)
    x[-k:] *= 0.5 + 0.5 * np.cos(np.pi * np.arange(k) / k)


# ---------------------------------------------------------------- stone


def stone_knock(v, rng, n, event):
    t = np.arange(n) / SR
    pitch, longer, soft, heavy, dark = (0.78, 2.3, 1, 1, 1) if event == "break" else factors("stone", event)
    pitch *= rng.uniform(0.96, 1.04)
    f, d, a = v["thump"]
    sweep = f * pitch * (1 + 0.5 * np.exp(-t / 0.008))
    x = a * heavy * np.sin(2 * np.pi * np.cumsum(sweep) / SR) * np.exp(-t / (d * longer / 1000))
    for f, d, a in v["tones"]:
        f *= pitch * rng.uniform(0.98, 1.02)
        a *= rng.uniform(0.85, 1.15)
        # The tones lengthen less than the thump, so that nothing rings.
        x += a * np.sin(2 * np.pi * f * t) * np.exp(-t / (d * longer**0.6 / 1000))
    if v["puff"]:
        lo, hi, d, a = v["puff"]
        p = butter(rng.standard_normal(n + 2000), [lo, hi], "bandpass")[2000:]
        # Nothing but the thud when a stone is set down.
        a = 0 if event == "place" else a
        x += a * p / np.std(p) / 2 * np.exp(-t / (d * longer**0.6 / 1000))
    fade_in(x, v["rise"] * soft)
    x = butter(butter(x, v["top"] * dark, "lowpass", 4), 35, "highpass")
    fade_out(x, 0.03)
    return x


# ---------------------------------------------------------------- wood


def struck_body(v, rng, n, place, contact, pitch, longer):
    """A short push driving many short-lived partials. The place of the hit
    decides which partials speak, as on a real board."""
    t = np.arange(n) / SR
    f0, d, die, _ = v["body"]
    ring = np.zeros(n)
    for k, ratio in enumerate(v["modes"]):
        a = ratio ** -v["tilt"] * (0.08 + 0.92 * abs(np.sin(np.pi * (k + 1) * place)))
        # Two close partials each: they drift apart and roughen the decay.
        for side in (0.975, 1.03):
            f = f0 * ratio * pitch * side * rng.uniform(0.985, 1.015)
            ring += a * rng.uniform(0.7, 1.0) * np.sin(2 * np.pi * f * t) * np.exp(
                -t / (d * longer * ratio**-die / 1000))
    k = max(8, int(SR * contact / 1000))
    push = signal.windows.hann(k) * (1 + 0.35 * noise(rng, k, 200, 2500))
    return unit(signal.fftconvolve(ring, push)[:n])


def fibres(v, rng, n, amount, longer):
    """Grain giving way at the blow: soft little bursts, thinning out."""
    count, spread, lo, hi, ms, a = v["fibre"]
    x = np.zeros(n)
    for _ in range(int(count * longer)):
        at = int(SR * min(rng.exponential(spread * longer / 2.2), spread * longer * 1.5) / 1000)
        k = int(SR * ms * rng.uniform(0.7, 1.8) / 1000)
        if at + k < n:
            centre = np.exp(rng.uniform(np.log(lo), np.log(hi)))
            grain = noise(rng, k, centre * 0.75, centre * 1.3) * signal.windows.hann(k)
            x[at : at + k] += grain * rng.uniform(0.25, 1) * np.exp(-at / SR * 1000 / (spread * longer))
    return a * amount * unit(x)


def struck_knock(v, rng, n, hit, pitch, longer):
    place, soft, heavy, rough, gap, lasts = hit
    t = np.arange(n) / SR
    contact = v["contact"] * soft
    x = v["body"][3] * struck_body(v, rng, n, place, contact, pitch, lasts * longer**0.4)
    f, glide, swell, d, a = v["weight"]
    f *= pitch * rng.uniform(0.97, 1.03)
    phase = 2 * np.pi * np.cumsum(f * (1 + (glide - 1) * np.exp(-t / 0.012))) / SR
    x += a * heavy * unit(np.sin(phase) * (1 - np.exp(-t * 1000 / swell)) * np.exp(-t * 1000 / (d * longer)))
    if v["fibre"]:
        x += fibres(v, rng, n, rough, longer)
    lo, hi, d, a = v["bed"]
    x += a * noise(rng, n, lo, hi) * (1 - np.exp(-t / 0.004)) * np.exp(-t * 1000 / (d * longer))
    if v["second"]:
        delay, a, lower = v["second"]
        s = int(SR * delay * gap * longer**0.6 / 1000)
        place2 = (place + 0.23) % 0.5
        x[s:] += a * rng.uniform(0.85, 1.1) * struck_body(
            v, rng, n - s, place2, contact * 1.4, pitch * lower, longer**0.4)
    return x


def struck_debris(v, rng, n, x):
    """A few pieces of the same wood coming to rest after a break."""
    pieces, spread, a = v["debris"]
    for k in range(pieces):
        at = int(SR * (45 + 1.25 * spread * (k + rng.uniform(0.1, 0.9)) / pieces) / 1000)
        piece = struck_body(v, rng, n - at, rng.uniform(0.1, 0.5), v["contact"] * 1.5, rng.uniform(0.8, 1.15), 1.0)
        x[at:] += piece * a * rng.uniform(0.5, 1) * 0.85**k


def smooth_layer(spec, rng, n, place, pitch, longer, swell_by):
    f0, ratios, tilt, d, die, swell, bend, bend_ms, _ = spec
    ms = np.arange(n) / SR * 1000
    warp = np.cumsum(1 + (bend - 1) * np.exp(-ms / bend_ms)) / SR
    x = np.zeros(n)
    for k, ratio in enumerate(ratios):
        a = ratio**-tilt * (0.12 + 0.88 * abs(np.sin(np.pi * (k + 1) * place)))
        for side in (0.99, 1.01):
            f = f0 * ratio * pitch * side * rng.uniform(0.992, 1.008)
            x += a * np.sin(2 * np.pi * f * warp) * np.exp(-ms / (d * longer * ratio**-die))
    if swell:
        x *= 1 - np.exp(-ms / (swell * swell_by))
    return x


def smooth_knock(v, rng, n, hit, pitch, longer):
    place, soft, heavy, _, gap, lasts = hit
    x = np.zeros(n)
    for i, spec in enumerate(v["layers"]):
        part = smooth_layer(spec, rng, n, place, pitch, longer * lasts if i == 0 else longer, gap)
        x += spec[-1] * (heavy if i else 1) * unit(part)
    push = signal.windows.hann(int(SR * v["contact"] * soft / 1000))
    return unit(signal.fftconvolve(x, push)[:n])


def wood_knock(name, rng, n, event, i):
    """One blow on wood, with the hit `i` of HITS."""
    struck = name in STRUCK_WOOD
    v = STRUCK_WOOD[name] if struck else SMOOTH_WOOD[name]
    knock = struck_knock if struck else smooth_knock
    dark = 1
    if event == "break":
        # Lower and longer: the block gives way, then comes to rest.
        pitch, longer = (0.8, 1.9) if struck else (0.82, 2.1)
        x = knock(v, rng, n, HITS[i], pitch * rng.uniform(0.97, 1.03), longer)
        if struck:
            struck_debris(v, rng, n, x)
        else:
            after, a = v["settle"]
            s = int(SR * after * rng.uniform(0.9, 1.1) / 1000)
            x[s:] += a * knock(v, rng, n - s, (0.5, 3.0, 1.5, 0, 1, 1), 0.7, 1.9)
    else:
        pitch, longer, soft, heavy, dark = factors(name.split("_")[0], event)
        place, contact, weight, *rest = HITS[i]
        hit = (place, contact * soft, weight * heavy, *rest)
        x = knock(v, rng, n, hit, pitch * [1.0, 0.975, 1.025, 0.99][i], longer)
    x = np.tanh(v["drive"] * x / np.abs(x).max()) / np.tanh(v["drive"])
    fade_in(x, 1.5)
    x = butter(butter(x, v["top"] * dark, "lowpass", 4), 40, "highpass")
    fade_out(x, 0.12 if event == "break" else 0.05)
    return x


# ---------------------------------------------------------------- takes


def heard_takes(name):
    """The four dig taps and three breaks of a design, as the operator heard
    them: all drawn, in this order, from one generator seeded with its name."""
    rng = np.random.default_rng(zlib.crc32(name.encode()))
    if name in STONE:
        v = STONE[name]
        return [stone_knock(v, rng, int(SR * 0.14), "dig") for _ in range(4)], [
            stone_knock(v, rng, int(SR * 0.32), "break") for _ in range(3)]
    return [wood_knock(name, rng, int(SR * 0.15), "dig", i) for i in range(4)], [
        wood_knock(name, rng, int(SR * 0.46), "break", i) for i in range(3)]


def knock(material, event, variant, longest):
    """The variant (from 1) of an event, at most `longest` seconds, unlevelled."""
    name = f"{material}_{DESIGNS[material][event][variant - 1]}"
    if event == "dig":
        return heard_takes(name)[0][EVEN_HIT]
    if event == "break":
        return heard_takes(name)[1][variant - 1]
    seed = hashlib.sha256(f"{material}_{event}_{variant}".encode()).digest()[:8]
    rng = np.random.default_rng(int.from_bytes(seed, "little"))
    n = int(SR * longest)
    if material == "stone":
        return stone_knock(STONE[name], rng, n, event)
    return wood_knock(name, rng, n, event, variant - 1)

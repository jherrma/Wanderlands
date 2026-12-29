"""The world tracks meadow, lagoon, hills, tinker, footpath, mist and hearth.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). `make_music.py` renders them.
"""

import itertools
import math
import random
import re

from score import clashes, control, midi_file, p, tick, tuning, varlen

LUFS = -21      # between breeze (-20) and stillness (-22)

# name: (General MIDI program, lowest, highest note we use, sustained?, lead that is corrected and shaped?)
INSTR = {
    "recorder": (74, "F4", "D6", True, True), "ocarina": (79, "C4", "F6", True, True),
    "flute": (73, "C4", "C7", True, True), "horn": (60, "B1", "F5", True, True),
    "viola": (41, "C3", "E5", True, True), "enghorn": (69, "E3", "A5", True, True),
    "cello": (42, "C2", "A4", True, False),
    "jazzgtr": (26, "E2", "E5", False, False), "marimba": (12, "A2", "C7", False, False),
    "kalimba": (108, "C4", "C6", False, False), "guitar": (24, "E2", "E5", False, False),
    "harp": (46, "C2", "C6", False, False), "piano": (0, "A1", "C6", False, False),
    "epiano": (4, "E2", "C6", False, False), "musicbox": (10, "C5", "C7", False, False),
    "upright": (32, "E1", "G3", False, False),
    "fretless": (35, "E1", "G3", False, False), "bass": (43, "E1", "G3", True, False),
    "slowstr": (49, "C2", "C6", True, False), "warmpad": (89, "E2", "C6", True, False),
}

# instrument: (first note, cents to add per note, decibels to add per note), from measuring every note of the
# SoundFont: some of its samples are up to 12 cents off, and the recorder's differ by 10 dB
CORRECT = {
    "recorder": (60, [-6, -6, -5, -5, -5, -5, -5, -4, -4, -4, -4, -4, -4, -11, -10, -6, -5, -4, -7, -7, -4, -4, -3, -3, -6, -6, -6, -6, -6, -6, -6, -6],
        [1, 1, 1, 0, 1, 1, 0, 0, 1, 1, 1, 1, 1, 4, 4, 1, 1, -2, -1, 0, -4, -4, -1, -2, -4, -4, -4, -4, -3, -3, -4, -3]),
    "ocarina": (60, [0, 0, -1, -1, -1, -1, -1, -1, -2, -2, -1, -2, -2, -2, -2, -2, -2, -2, -2, -2, -2, -2, -2, -2, -2, -2, -2, -2, -2, -2, -2, -2],
        [0, 0, -1, -1, 0, 0, -1, -1, 1, 1, 0, 0, 1, 1, 1, 1, 0, 0, 0, 1, 1, 0, 1, 0, 0, 1, 0, 0, 1, 1, 0, 1]),
    "flute": (60, [-6, -6, -6, -7, -8, -8, -5, -5, -5, -3, -4, -3, 0, 1, 1, 1, -3, -2, -2, -1, -1, -1, -6, -6, -6, -2, -2, -2, -2, -2, -2, -2],
        [1, 1, 1, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1, 1, 0, -1, -1, -1, 1, 1, 0, -1, -2, -2, -2, -3, -3, -1, -2, -3, -2]),
    "horn": (43, [-2, -2, -2, -2, -3, -3, -1, -1, 0, -1, -2, -2, -3, -3, -3, -3, -3, -3, -3, -2, -2, -2, -4, -4, -4, -3, -3, -3, -4, -4, -4, -4, -4, -4, -4],
        [1, 1, 1, 0, 0, 1, -1, -1, 1, 1, 0, 0, 1, 1, 1, 1, -1, -1, -1, 0, 0, -1, 0, -1, -1, 0, -1, 0, 1, 1, 0, 1, 1, 1, 1]),
    "viola": (48, [-2, -3, -2, -3, -3, -3, -6, -6, -6, 1, 1, 1, 1, 1, 1, 2, 1, 1, -12, -12, -12, -6, -6, -6, 2, 2, 3, 2, 2, 2, 2, 2, 2, 0],
        [-1, -1, -1, -1, 0, 1, -1, -1, 0, 0, -1, -1, 1, 0, 0, 1, 1, 0, 1, 1, 1, -1, 0, -1, 1, 1, 1, 0, 1, 1, 3, 4, 4, 0]),
    "enghorn": (52, [4, -1, 0, 0, 2, 2, 2, 4, 4, 4, 2, 2, 1, 1, 1, 2, 1, 2, 1, 1, 1, 9, 9, 9, 8, 8, 8, 8, 8, 8],
        [2, 1, 1, 0, 2, 2, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0, -1, 1, 1, 1, 1, -2, -1, -2, -2, -1, -2, -2, -1, -1]),
}

# a grand made to sound felted: a slower attack takes the hammer off, two low passes take the shine off
ATTACK = {"piano": .004}                                                    # seconds
FILTER = {"piano": "lowpass=f=1200:p=2,lowpass=f=2200:p=2"}

QUALITY = {"": (0, 4, 7), "m": (0, 3, 7), "7": (0, 4, 7, 10), "m7": (0, 3, 7, 10), "maj7": (0, 4, 7, 11),
           "sus2": (0, 2, 7), "sus4": (0, 5, 7), "add9": (0, 2, 4, 7), "madd9": (0, 2, 3, 7), "5": (0, 7)}


def parse(chord):
    name, _, low = chord.partition("/")
    root, q = re.fullmatch(r"([A-G][#b]?)(.*)", name).groups()
    r = p(root + "4") % 12
    return [(r + x) % 12 for x in QUALITY[q]], p((low or root) + "4") % 12


class Piece:
    """chords: names in a row, each `slot` beats long (a bar if not given)"""

    filters, gains, lufs, loop = FILTER, {}, LUFS, False

    def __init__(self, name, seed, bpm, meter, chords, mix, slot=None, slow=(), denominator=2):
        self.name, self.seed, self.bpm, self.meter, self.mix = name, seed, bpm, meter, mix
        self.chords, self.slot, self.denominator = chords.split(), slot or meter, denominator
        self.beats = len(self.chords) * self.slot
        self.bars = self.beats // meter
        # slow: factors of the tempo for the last bars
        self.tempo = [(self.beats - meter * (len(slow) - i), bpm * f) for i, f in enumerate(slow)]
        self.notes = {k: [] for k in mix}

    def chord(self, t):
        return self.chords[min(int(t // self.slot), len(self.chords) - 1)]

    def bar(self, b):
        return self.chord((b - 1) * self.meter)

    def put(self, part, t, dur, note, vel):
        self.notes[part].append((t, dur, note if isinstance(note, int) else p(note), vel))

    def tune(self, part, bar, text, vel, octave=0):
        """bars parted by '|', each 'A4:1.5 B4:.5 -:1'"""
        for i, measure_ in enumerate(text.split("|")):
            t, start = 0.0, (bar - 1 + i) * self.meter
            for tok in measure_.split():
                n, d = tok.split(":")
                if n != "-":
                    self.put(part, start + t, float(d), p(n) + 12 * octave, vel + (3 if t == 0 else 0))
                t += float(d)
            assert t <= self.meter or bar + i == self.bars, (self.name, part, bar + i, t)

    def low(self, chord, lo):
        """the chord's bass note, the first at or above lo"""
        lo = p(lo)
        return lo + (parse(chord)[1] - lo) % 12

    def voices(self, lo, hi, n, center, rootless=False):
        """a voicing per chord, each moving as little as it can from the one before
        rootless: leave the root of a major seventh chord to the bass"""
        out, prev = [], None
        for c in self.chords:
            tones, _ = parse(c)
            tones = tones[1:] if rootless and "maj7" in c else tones
            pool = [k for k in range(p(lo), p(hi) + 1) if k % 12 in tones]
            best = None
            for v in itertools.combinations(pool, n):
                if any(b - a in (1, 13) for a, b in itertools.combinations(v, 2)) or v[-1] - v[0] > 19:
                    continue
                missing = len(set(tones[:3]) - {k % 12 for k in v})
                move = sum(abs(a - b) for a, b in zip(v, prev)) if prev else 0
                cost = 8 * missing + move + .8 * abs(sum(v) / n - p(center))
                if best is None or cost < best[0]:
                    best = (cost, v)
            prev = best[1]
            out.append(prev)
        return out

    def pad(self, part, bars, lo, hi, n, center, vel, last=0, rootless=False):
        """held chords; a chord that stays is not struck again"""
        vs = self.voices(lo, hi, n, center, rootless)
        per = self.meter // self.slot
        i = (bars[0] - 1) * per
        end = bars[-1] * per
        while i < end:
            j = i + 1
            while j < end and self.chords[j] == self.chords[i] and j - i < 2:
                j += 1
            tail = last if j == len(self.chords) else 0
            for k in vs[i]:
                self.put(part, i * self.slot, (j - i) * self.slot + tail, k, vel)
            i = j

    def check(self):
        """What is wrong with the notes: out of range, not in the chord, a lead over itself, or a clash."""
        bad = []
        for part, notes in self.notes.items():
            _, lo, hi, _, lead = INSTR[self.mix[part][0]]
            notes.sort()
            for i, (t, d, n, v) in enumerate(notes):
                chord = self.chord(t)
                where = f"{part} bar {int(t // self.meter) + 1} beat {t % self.meter + 1:g} note {n}"
                after = notes[i + 1] if i + 1 < len(notes) else None
                if not p(lo) <= n <= p(hi):
                    bad.append(where + " out of range")
                if lead and after and after[0] < t + d - .01:
                    bad.append(where + " overlaps the next note of a single voice")
                if n % 12 not in parse(chord)[0] + [parse(chord)[1]]:
                    # a passing note is short and moves on by step
                    if not (after and abs(after[2] - n) <= 2 and d <= 1):
                        bad.append(where + f" not in {chord}")
                elif self.slot < self.meter and lead:
                    later = self.chord(t + d - .6)
                    if later != chord and n % 12 not in parse(later)[0]:
                        bad.append(where + " held into a chord it is not in")
        return bad + clashes(self.notes)

    def midi(self, part):
        """The MIDI file of one part."""
        ch, (ins, _, pan, rev) = list(self.mix).index(part), self.mix[part]
        prog, _, _, sustained, lead = INSTR[ins]
        ev = [(0, 0, b"\xff\x03" + varlen(len(part)) + part.encode()), (0, 0, bytes([0xC0 | ch, prog]))]
        for c, v in ((7, 100), (10, pan), (91, rev), (93, 0), (11, 85 if lead else 110), *tuning()):
            ev.append((0, 1, control(ch, c, v)))
        if ins in ATTACK:       # SoundFont parameter 34, the attack; from 1 ms, in steps of 2 timecents
            data = 8192 + round((1200 * math.log2(ATTACK[ins]) + 12000) / 2)
            for c, v in ((99, 120), (98, 34), (6, data >> 7), (38, data & 127), (99, 127), (98, 127)):
                ev.append((0, 1, control(ch, c, v)))
        rng = random.Random(self.seed + part)           # small human unevenness, always the same
        for t, d, n, v in sorted(self.notes[part]):
            on = tick(t + (0 if t == 0 else rng.uniform(-.012, .018)))
            off = max(on + 40, tick(t + d - (.03 if sustained else .01)))
            v = max(1, min(127, v + rng.randint(-4, 4)))
            ev += [(on, 3, bytes([0x90 | ch, n, v])), (off, 2, bytes([0x80 | ch, n, 0]))]
            if lead:
                level = 85
                if ins in CORRECT:
                    first, cents, db = CORRECT[ins]
                    bend = 8192 + round(40.96 * cents[n - first])
                    ev.append((on, 2.5, bytes([0xE0 | ch, bend & 127, bend >> 7])))
                    level *= 10 ** (db[n - first] / 40)
                for k in range(9):                      # a held note swells, then sinks
                    x = k / 8
                    swell = 1 + .2 * min(d, 3) / 3 * (1 - abs(2 * x - .8) / 1.2)
                    ev.append((on + round((off - on) * x), 1, control(ch, 11, level * swell)))
        return midi_file(self, self.denominator, ev)


# ---------------------------------------------------------------- 04: recorder, 6/8, G major, verse and refrain
def meadow():
    A1, A2 = "G C G/B D Em C Am7 D ", "G C G/B D Em C D7 G "
    B, C = "Em Bm C G Am Em C D ", "C D Em Em C D G D "
    s = Piece("meadow", "04-meadow", 150, 6, "G C G D " + A1 + A2 + B + "G C G D " + A2 + C + B + A2 + "C G C G", {
        "recorder": ("recorder", 0, 72, 60), "viola": ("viola", -4, 50, 65), "guitar": ("guitar", -5, 46, 50),
        "upright": ("upright", -10, 64, 40), "slowstr": ("slowstr", -13, 64, 85)},
        slow=(.94, .84), denominator=3)
    v = s.voices("G3", "G4", 3, "C4")
    for b in range(1, s.bars + 1):
        lo, (x, y, z), t = s.low(s.bar(b), "E2"), v[b - 1], (b - 1) * 6
        if b == s.bars:
            for i, n in enumerate((lo, x, y, z)):
                s.put("guitar", t + .35 * i, 9 - .35 * i, n, 58)
            break
        alone = b <= 4 or 29 <= b <= 32
        # (beat, note): the lilt of the metre, with a breath in every bar once the tune plays
        fig = (((0, lo), (1, x), (2, y), (3, z), (4, y), (5, x)) if alone else
               ((0, lo), (2, y), (3, z), (5, x)) if b % 2 else ((0, lo), (2, x), (3, y), (4, z)))
        for i, (at, n) in enumerate(fig):
            s.put("guitar", t + at, 6 - at, n, 64 if at == 0 else 50 if at == 3 else 44)
        if b >= 13 and not 29 <= b <= 32:
            s.put("upright", t, 3, lo if lo >= p("E2") else lo + 12, 66)
            if b % 2 == 0:
                s.put("upright", t + 3, 3, lo, 52)
    verse = "B4:2 D5:1 G5:3|E5:2 G5:1 E5:3|D5:2 B4:1 G4:2 B4:1|A4:5|B4:2 E5:1 G5:3|E5:2 D5:1 C5:3|"
    s.tune("recorder", 5, verse + "C5:2 B4:1 A4:2 G4:1|A4:5", 70)
    s.tune("recorder", 13, verse + "C5:2 B4:1 A4:2 F#4:1|G4:5", 72)
    refrain = "G5:3 F#5:1 E5:2|F#5:3 D5:3|E5:2 D5:1 C5:2 E5:1|D5:5|C5:2 D5:1 E5:3|B4:2 E5:1 G5:3|E5:2 C5:1 G4:3|A4:5"
    s.tune("recorder", 21, refrain, 74)
    s.tune("recorder", 33, verse + "C5:2 B4:1 A4:2 F#4:1|G4:5", 72)
    s.tune("viola", 33, "D4:6|E4:6|D4:6|F#4:5|G4:6|E4:6|F#4:6|D4:5", 58)
    s.tune("viola", 41, "E4:3 G4:3|F#4:3 A4:3|G4:2 F#4:1 E4:3|B3:5|C4:3 E4:3|D4:2 E4:1 F#4:3|G4:5|F#4:5", 74)
    s.tune("recorder", 49, refrain, 74)
    s.tune("viola", 49, "B3:6|D4:6|C4:6|B3:5|E4:6|G4:6|E4:6|F#4:5", 58)
    s.tune("recorder", 57, "D5:1 B4:1 D5:1 G5:3|E5:2 G5:1 C6:3|B5:2 G5:1 D5:3|A5:5|G5:2 E5:1 B4:3|"
           "C5:2 D5:1 E5:3|C5:2 B4:1 A4:2 F#4:1|G4:5", 72)
    s.tune("viola", 57, "D4:6|E4:6|G4:6|F#4:5|E4:6|G4:6|F#4:6|D4:5", 60)
    s.tune("recorder", 65, "E5:3 C5:3|D5:5|-:3 E5:3|D5:9", 66)
    s.pad("slowstr", (49, 68), "G3", "E5", 3, "C4", 50, last=3)
    return s


# ---------------------------------------------------------------- 05: ocarina over a turning harp figure, 5/4, D flat major
def lagoon():
    A = "Db Gbmaj7 Bbm7 Ab Db Gbmaj7 Ebm7 Ab "
    s = Piece("lagoon", "05-lagoon", 80, 5, "Db Db " + A + A + "Gbmaj7 Ab Bbm7 Fm Gbmaj7 Ebm7 Ab Ab Bbm7 Gbmaj7 Bbm7 Gbmaj7 "
              + A + "Db Db", {
        "ocarina": ("ocarina", 0, 58, 75), "harp": ("harp", -5, 74, 65), "warmpad": ("warmpad", -11, 64, 70),
        "fretless": ("fretless", -8, 64, 40)}, slow=(.94, .82))
    v = s.voices("C4", "Ab5", 4, "F4")      # above the harp notes that are sharp in the SoundFont
    for b in range(1, s.bars + 1):
        t, ns = (b - 1) * 5, v[b - 1]
        if b == s.bars:
            for i, n in enumerate(ns):
                s.put("harp", t + i * .4, 6 - i * .4, n, 54 - 3 * i)
            s.put("fretless", t, 7, s.low(s.bar(b), "Ab1"), 56)
            break
        # (beat, voice): three and two, still turning, but four bars pass before it comes round, and all notes ring
        fig = (((0, 0), (1, 2), (2, 3), (3, 1)), ((0, 0), (1.5, 2), (3, 3)), ((0, 1), (1, 2), (2, 3), (4, 2)),
               ((0, 0), (3, 2)))[(b - 1) % 4]
        if 19 <= b <= 26:                                 # the refrain: hardly more than the outline
            fig = ((0, 0), (3, 2)) if b % 2 else ((0, 1), (2, 3))
        if b <= 2 or 27 <= b <= 30:                       # alone: flowing
            fig = ((0, 0), (.5, 1), (1, 2), (2, 3), (3, 2), (4, 1))
        for at, k in fig:
            s.put("harp", t + at, 5 - at, ns[k], 60 if at == 0 else 50)
        if b >= 7:
            lo = s.low(s.bar(b), "Ab1")
            s.put("fretless", t, 2.9, lo, 62)
            s.put("fretless", t + 3, 1.9, lo if b % 2 else lo + 7 if (lo + 7) % 12 in parse(s.bar(b))[0] else lo, 52)
    s.tune("ocarina", 3, "-:1 Ab4:1 Db5:1 F5:2|Db5:3 Bb4:2|-:1 Db5:1 F5:1 Ab5:2|Eb5:4|"
           "-:1 F5:1 Ab5:1 Db6:2|Bb5:3 F5:2|Gb5:2 Eb5:1 Db5:2|Eb5:4", 66)
    s.tune("ocarina", 11, "F5:1.5 Eb5:.5 Db5:1 Ab4:2|Bb4:2 Db5:3|F5:1.5 Eb5:.5 Db5:1 F5:2|Eb5:4|"
           "-:1 Ab5:1 F5:1 Ab5:2|Bb5:2 Db6:1 Bb5:2|Gb5:3 Eb5:2|C5:4", 68)
    s.tune("ocarina", 19, "Bb4:2 Db5:2 F5:1|Eb5:4 C5:1|Db5:2 F5:2 Ab5:1|Ab5:2 F5:1 C5:2|F5:2 Db5:1 Bb4:2|"
           "Eb5:3 Gb5:2|Ab5:3 Eb5:2|C5:4", 70)
    s.tune("ocarina", 31, "-:1 Ab4:1 Db5:1 F5:2|Db5:2 F5:1 Bb5:2|Ab5:3 F5:2|Eb5:4|-:1 F5:1 Ab5:1 Db6:2|"
           "Bb5:3 F5:2|Gb5:2 Eb5:1 Db5:2|C5:3 Eb5:2|Db5:4|-:2 Ab4:5", 66)
    s.pad("warmpad", (1, 40), "Ab3", "Db5", 3, "Db4", 54, last=2)
    return s


# ---------------------------------------------------------------- 06: horn and strings, a slow chorale, E flat major
def hills():
    A = "Eb Eb Ab Eb/G Cm Cm Bb Bb Ab Ab Eb/G Cm Fm7 Fm7 Bb Bb "
    A2 = "Eb Eb Ab Eb/G Cm Cm Bb/D Bb Ab Ab Eb/G Cm Fm7 Bb Eb Eb "
    B = "Cm Cm Gm Gm Ab Ab Eb/G Eb Fm Fm Cm Cm Db Db Bb Bb "
    s = Piece("hills", "06-hills", 60, 4, "Eb Eb Ab Bb " + A + B + "Eb/G Ab Fm7 Bb Cm Ab Bbsus4 Bb " + A2 + "Ab Bb Cm Ab Eb/G Ab Eb Eb", {
        "horn": ("horn", 0, 58, 85), "flute": ("flute", -2, 80, 80), "slowstr": ("slowstr", -7, 64, 80),
        "cello": ("cello", -9, 48, 65), "bass": ("bass", -13, 64, 50)}, slot=2, slow=(.92, .82))
    s.pad("slowstr", (1, s.bars), "Bb3", "Ab5", 3, "Eb4", 58, last=3)
    # the cellos walk: a step between two bass notes a third or more apart
    lows = [s.low(c, "Eb2") for c in s.chords]
    i = 0
    while i < len(lows):
        j = i + 1
        while j < len(lows) and lows[j] == lows[i] and j - i < 2:
            j += 1
        s.put("cello", i * 2, (j - i) * 2 + (3 if j == len(lows) else 0), lows[i], 62)
        if i >= 20:
            low = lows[i] - 12 if lows[i] - 12 >= p("E1") else lows[i]
            s.put("bass", i * 2, (j - i) * 2 + (3 if j == len(lows) else 0), low, 56)
        i = j
    tune = "Bb3:2 Eb4:2|C4:1.5 Eb4:.5 G4:2|G4:2 F4:1 Eb4:1|F4:3|Ab4:2 Eb4:2|G4:2 Eb4:2|"
    s.tune("horn", 3, tune + "F4:1.5 Eb4:.5 C4:2|D4:3", 70)
    s.tune("flute", 11, "G5:3 Eb5:1|D5:3 Bb4:1|C5:2 Eb5:2|G5:3|Ab5:3 F5:1|Eb5:2 G5:2|F5:3 Ab5:1|F5:3", 68)
    s.tune("horn", 15, "-:2 C4:2|G4:3|-:4|F4:3", 56)
    s.tune("horn", 23, tune + "F4:2 D4:2|Eb4:3", 74)
    s.tune("flute", 23, "-:2 Bb5:2|Ab5:2 Bb5:2|G5:3 -:1|-:2 Bb4:1 D5:1|Eb5:2 C5:2|Bb4:2 Eb5:2|Ab5:2 F5:2|G5:3", 60)
    s.tune("horn", 31, "Eb4:2 D4:2|-:2 C4:2|Bb3:2 C4:2|Bb3:6", 62)
    s.tune("flute", 31, "-:4|Eb5:2 -:2|-:4|-:2 G5:4", 56)
    return s


# ---------------------------------------------------------------- 07: layers of plucked figures, C mixolydian, 4/4
def tinker():
    L, M = "Cadd9 Bb F C ", "Am7 F C G Am7 F G G "
    s = Piece("tinker", "07-tinker", 92, 4, L * 4 + L * 2 + M + L + L * 2 + M + L * 2, {
        "flute": ("flute", 0, 54, 60), "jazzgtr": ("jazzgtr", -5, 82, 45), "epiano": ("epiano", -5, 64, 60),
        "kalimba": ("kalimba", -14, 46, 80), "marimba": ("marimba", -18, 88, 60),
        "upright": ("upright", -9, 64, 30)}, slow=(.94, .84))
    v = s.voices("C4", "A5", 4, "F4")
    w = s.voices("C4", "G5", 3, "F4")
    e = s.voices("G3", "E5", 3, "C4")
    # The kalimba only opens and closes the piece and drops a few notes into the gaps between the tunes.
    # (beat, voice) per bar: no bar repeats within a section, and some are empty.
    drops = {1: ((0, 0), (1, 2), (2.5, 1)), 2: ((0, 0), (1.5, 2)), 3: ((1, 0), (2.5, 3)), 4: ((0, 2),),
             6: ((1.5, 1), (3, 2)), 9: ((2.5, 2),), 12: ((1, 1), (2.5, 0)), 15: ((2, 2),), 16: ((1.5, 0),),
             33: ((0, 2), (1.5, 1)), 34: ((2.5, 0),), 36: ((1, 0), (2, 2)),
             57: ((3, 1),), 58: ((3, 2),), 59: ((3, 0),)}
    for b, notes in drops.items():
        for at, k in notes:
            s.put("kalimba", (b - 1) * 4 + at, min(2, 4 - at), v[b - 1][k], 50)
    for b in range(1, s.bars + 1):
        t, gs, es = (b - 1) * 4, w[b - 1], e[b - 1]
        if b == s.bars:
            for i, n in enumerate(es):
                s.put("epiano", t + .2 * i, 5, n, 48)
            s.put("upright", t, 5, "C2", 54)
            break
        # soft held chords carry the harmony that the kalimba used to spell out
        for i, n in enumerate(es):
            s.put("epiano", t + (.08 if b % 2 else .5) * i, 4 - (.08 if b % 2 else .5) * i, n, 50 - 3 * i)
        if 5 <= b <= 32 or 37 <= b <= 56:
            lo = s.low(s.bar(b), "E1")
            s.put("upright", t, 2.4, lo, 60)
            if b % 2 == 0:
                s.put("upright", t + 2.5, 1.4, lo, 50)
        if (9 <= b <= 24 or 37 <= b <= 44) and b % 2:   # a guitar chord behind the beat, every second bar
            for i, n in enumerate(gs):
                s.put("jazzgtr", t + 1 + .04 * i, 1.8, n, 42)
        if 45 <= b <= 56 and b % 4 in (1, 2):            # low marimba, two bars of four, in the second verse only
            for at, k in (((0, 0), (1.5, 1)) if b % 4 == 1 else ((1, 2),)):
                s.put("marimba", t + at, 1.5, gs[k] - 12, 48)
    s.tune("flute", 17, "-:.5 E5:1 G5:.5 E5:2|D5:1.5 F5:.5 D5:1 Bb4:1|-:.5 C5:1 A4:.5 C5:2|G4:3|"
           "-:.5 E5:1 G5:.5 C6:2|Bb5:1.5 F5:.5 D5:2|-:.5 C5:1 F5:.5 A5:1 F5:1|E5:3", 66)
    lead = ("A4:1.5 C5:.5 E5:2|C5:1.5 A4:.5 F4:2|G4:1.5 C5:.5 E5:2|D5:3|C5:1.5 A4:.5 E4:2|F4:1 A4:1 C5:2|"
            "B4:1.5 A4:.5 G4:1 D4:1|D4:3")
    s.tune("jazzgtr", 25, lead, 70)
    s.tune("flute", 37, "G5:1.5 E5:.5 D5:1 E5:1|F5:2.5 -:.5 D5:1|C5:1.5 A4:.5 F4:1 A4:1|C5:3|"
           "-:.5 G5:1 E5:.5 G5:2|Bb5:1 F5:1 D5:2|C5:1.5 F5:.5 A5:2|G5:3", 66)
    s.tune("jazzgtr", 45, lead, 68)
    s.tune("flute", 46, "-:2 A5:2|G5:3|-:2 B4:1 D5:1|E5:3|-:2 F5:1 A5:1|G5:3|-:4", 56)
    s.tune("flute", 57, "-:.5 E5:1 G5:.5 E5:2|D5:3|-:.5 C5:1 A4:.5 C5:2|G4:4", 58)
    return s


# ---------------------------------------------------------------- 08: a round for two recorders over a drone, A dorian
def footpath():
    a, b_, c = "Am D ", "C G ", "Em Am "
    s = Piece("footpath", "08-footpath", 74, 4, a * 2 + a * 4 + b_ * 4 + a * 2 + c * 4 + a * 4 + a + "Am Am", {
        "recorder": ("recorder", 0, 40, 65), "recorder2": ("recorder", -1, 90, 80),
        "guitar": ("guitar", -7, 64, 50), "cello": ("cello", -7, 64, 60)}, slow=(.92, .8))
    drone = {"Am": "A2 E3", "D": "A2 D3", "C": "G2 C3", "G": "G2 D3", "Em": "E2 B2"}
    v = s.voices("G3", "C5", 3, "C4")
    for b in range(1, s.bars + 1):
        t, last = (b - 1) * 4, b == s.bars
        for n in drone[s.bar(b)].split():
            s.put("cello", t, 6 if last else 4, n, 58)
        x, y, z = v[b - 1]
        root = s.low(s.bar(b), "E2")
        if last:
            for i, n in enumerate(("A2", "E3", "A3", "E4")):
                s.put("guitar", t + .15 * i, 5, n, 56)
        elif b <= 4 or 21 <= b <= 24:                     # alone: fingers rolling over a chord that rings
            for i, n in enumerate((root, x, y, z, y, x, z, y)):
                s.put("guitar", t + i / 2, 4 - i / 2, n, (66, 48, 50, 56, 48, 46, 52, 46)[i])
        elif b % 2:                                       # under the round: thumb and a few open notes
            for at, n in ((0, root), (1, x), (2, z), (3, y)):
                s.put("guitar", t + at, 4 - at, n, 62 if at == 0 else 46)
        else:
            for at, n in ((0, root), (1.5, y), (2.5, x)):
                s.put("guitar", t + at, 4 - at, n, 60 if at == 0 else 46)
    one = "A4:2 C5:1 E5:1|F#5:1.5 E5:.5 D5:2|E5:2 C5:1 A4:1|A4:1 D5:1 F#5:2|E5:1 G5:1 E5:2|D5:3"
    one = one.replace("G5:1 E5:2", "A5:1 E5:2")
    two = "G5:2 E5:1 C5:1|D5:1.5 C5:.5 B4:2|C5:1 E5:1 G5:2|B5:2 G5:1 D5:1|E5:3 C5:1|D5:3"
    three = "B4:1 E5:1 G5:2|A5:1 E5:1 C5:2|G5:1 F#5:1 E5:2|C5:1 B4:1 A4:2|B4:3 E5:1|A4:3"
    for bar, text, first in ((5, one, 0), (13, two, 0), (25, three, 1), (33, one, 1)):
        parts = ("recorder", "recorder2")
        s.tune(parts[first], bar, text, 68)
        s.tune(parts[1 - first], bar + 2, text, 62)
    s.tune("recorder", 41, "-:4|-:2 F#5:1 D5:1|E5:4|A4:6", 60)
    s.tune("recorder2", 41, "C5:3|-:4|C5:2 A4:1 C5:1|E5:6", 56)
    return s


# ---------------------------------------------------------------- 09: ocarina and distant horn, F sharp minor, 6/4
def mist():
    s = Piece("mist", "09-mist", 66, 6, "F#m7 Dmaj7 F#m7 Dmaj7 A E F#m7 Bm7 Dmaj7 E Bm7 F#m7 Gmaj7 Dmaj7 Bm7 Gmaj7 E "
              "F#m7 Dmaj7 F#m7 Dmaj7 A E Bm7 Dmaj7 F#m7 F#m", {
        "ocarina": ("ocarina", 0, 76, 100), "horn": ("horn", -3, 40, 110), "harp": ("harp", -4, 52, 80),
        "warmpad": ("warmpad", -8, 64, 80), "fretless": ("fretless", -8, 64, 45)}, slow=(.94, .84))
    v = s.voices("C4", "B5", 4, "F#4", rootless=True)
    for b in range(1, s.bars + 1):
        t, c, ns = (b - 1) * 6, s.bar(b), v[b - 1]
        lo = s.low(c, "D2")
        # a quick rise at the head of the bar, then one or two single notes; the notes G#3 to B3 are sharp: left out
        for i, n in enumerate((lo, *ns)):
            s.put("harp", t + i * .22, 6 - i * .22, n, 66 - 3 * i)
        if b % 3 == 1 and b < s.bars:
            s.put("harp", t + 4, 2, ns[-1], 50)
        elif b % 3 == 2:
            s.put("harp", t + 3, 3, ns[-2], 50)
            s.put("harp", t + 4.5, 1.5, ns[-1], 46)
        if b >= 3 and b not in (18, 19):
            s.put("fretless", t, 5 if b < s.bars else 7, lo if lo <= p("G2") else lo - 12, 60)
    s.tune("ocarina", 3, "C#5:3 E5:1 F#5:2|F#5:4|E5:2 C#5:1 A4:3|B4:5|-:2 A4:1 C#5:1 E5:2|D5:3 F#5:3|"
           "C#5:4 A4:2|G#4:5", 64)
    s.tune("horn", 11, "F#3:3 B3:3|C#4:5|D4:3 B3:3|A3:5|B3:2 D4:2 F#4:2|D4:3 F#4:3|E4:5", 64)
    s.tune("ocarina", 20, "C#5:3 E5:1 F#5:2|A5:4|E5:2 C#5:1 E5:3|B5:4 G#5:2|F#5:3 D5:3|C#5:4|A4:2 C#5:4|F#4:7", 62)
    s.tune("horn", 21, "-:3 A3:3|-:6|-:2 B3:3|-:6|-:3 F#3:3", 50)
    s.pad("warmpad", (1, 27), "A3", "C#5", 3, "D4", 54, last=2, rootless=True)
    return s


# ---------------------------------------------------------------- 10: a slow waltz tune and its variations, B flat major
def hearth():
    T, V2 = "Bb Gm Eb F Dm Eb F7 Bb ", "Gm Dm Eb Bb Cm Gm Cm D "
    s = Piece("hearth", "10-hearth", 78, 3, T + T + "Gm Dm Eb F " + V2 + T + T + "Gm7 Ebmaj7 Cm7 F Dm Cm F7 Gm "
              "Eb F Dm Gm Eb F7 Bb Bb", {
        "tune": ("piano", -1, 60, 50), "piano": ("piano", -6, 60, 50), "flute": ("flute", 0, 76, 65), "enghorn": ("enghorn", -1, 48, 65),
        "horn": ("horn", 0, 52, 80), "musicbox": ("musicbox", -3, 84, 80), "slowstr": ("slowstr", -9, 64, 80),
        "upright": ("upright", -10, 64, 40)}, slow=(.93, .85, .76))
    v = s.voices("Bb3", "A4", 3, "D4")
    theme = "D5:2 Bb4:1|D5:2 G5:1|G5:1 F5:1 Eb5:1|C5:3|D5:1 F5:1 A5:1|G5:2 Eb5:1|Eb5:1 C5:1 A4:1|Bb4:3"
    for b in range(1, s.bars + 1):
        t, c, ns = (b - 1) * 3, s.bar(b), v[b - 1]
        lo = s.low(c, "Bb1")
        if b == s.bars:
            for i, n in enumerate((lo, *ns)):
                s.put("piano", t + .15 * i, 5, n, 50)
            break
        if 29 <= b <= 36:                                 # the music box alone over strings
            continue
        s.put("piano", t, 2.9, lo, 58)
        if 9 <= b <= 20:                                  # broken
            for i, n in enumerate((ns[0], ns[1], ns[2], ns[1])):
                s.put("piano", t + 1 + i / 2, 1, n, 44)
        else:                                             # after the beat
            for at in ((1, 2) if b % 2 else (1,)):
                for i, n in enumerate(ns):
                    s.put("piano", t + at + .02 * i, .9 if b % 2 else 1.8, n, 40)
        if b >= 13:
            s.put("upright", t, 2, lo, 60)
    s.tune("tune", 1, theme, 68)
    s.tune("flute", 9, "D5:1 F5:.5 D5:.5 Bb4:1|D5:1 Bb4:.5 D5:.5 G5:1|G5:1.5 F5:.5 Eb5:1|C5:2|D5:.5 F5:.5 A5:2|"
           "G5:1 Bb5:1 G5:1|F5:1 Eb5:1 C5:1|D5:2.5", 66)
    s.tune("tune", 17, "D5:2 Bb4:1|A4:2 F4:1|G4:1 Bb4:1 Eb5:1|C5:3", 62)
    s.tune("enghorn", 21, "D5:2 Bb4:1|A4:2 F4:1|G4:1 Bb4:1 Eb5:1|D5:3|C5:1 Eb5:1 C5:1|Bb4:2 G4:1|Eb5:2 C5:1|D5:3", 66)
    s.tune("musicbox", 29, theme, 60, octave=1)
    s.tune("horn", 37, theme, 68, octave=-1)
    s.tune("flute", 37, "-:3|Bb4:2 D5:1|Bb5:3|A5:2.6|-:3|Eb5:1 G5:1 Bb5:1|A5:2 C6:1|Bb5:2.6", 56)
    s.tune("tune", 45, theme, 64)
    s.tune("horn", 45, "Bb3:3|G3:3|C4:3|A3:3|A3:3|C4:3|A3:3|D4:2.6", 54)
    s.tune("flute", 53, "G5:2 Bb5:1|A5:2 F5:1|F5:2 D5:1|D5:2.6", 62)
    s.tune("horn", 57, "Eb4:2 G4:1|F4:2 Eb4:1|D4:3|D4:5", 62)
    s.pad("slowstr", (21, 60), "Bb3", "Bb4", 3, "D4", 50, last=2)
    # softening takes more from high notes than from low ones: give it back by touch
    s.notes["tune"] = [(t, d, n, v + max(0, n - 69)) for t, d, n, v in s.notes["tune"]]
    return s


def pieces():
    return [meadow(), lagoon(), hills(), tinker(), footpath(), mist(), hearth()]

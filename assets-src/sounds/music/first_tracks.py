"""The main menu theme and the world tracks breeze and stillness.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). `make_music.py` renders them.
"""

import random
import re

from score import clashes, control, midi_file, p, tick, tuning, varlen

# name: (General MIDI program, lowest, highest comfortable note, sustained?)
INSTR = {
    "guitar": (24, "E2", "E5", False), "harp": (46, "C2", "C6", False),
    "vibes": (11, "F3", "F6", False), "celesta": (8, "C4", "C8", False),
    "glock": (9, "G5", "C8", False), "epiano": (4, "E1", "C6", False),
    "upright": (32, "E1", "G3", False), "bass": (43, "E1", "G3", True),
    "strings": (48, "C2", "C6", True), "slowstr": (49, "C2", "C6", True),
    "flute": (73, "C4", "C7", True), "cello": (42, "C2", "A4", True),
    "horn": (60, "B1", "F5", True),
}


class Piece:
    filters = {}

    def __init__(self, name, seed, bpm, meter, chords, mix, gains, lufs, tempo=(), loop=False):
        self.name, self.seed, self.bpm, self.meter = name, seed, bpm, meter
        self.chords, self.slot = chords, meter      # one chord name per bar
        self.mix = mix              # part: (instrument, dB against the lead, pan 0-127, reverb 0-127)
        self.gains = gains          # dB for the parts whose place was set by ear, not from the mix
        self.lufs, self.tempo, self.loop = lufs, tempo, loop
        self.notes = {k: [] for k in mix}

    def add(self, part, bar, beat, dur, note, vel):
        """bar counts from 1, beat from 0"""
        self.notes[part].append(((bar - 1) * self.meter + beat, dur, p(note), vel))

    def line(self, part, bar, text, vel):
        """'A4:1.5 B4:.5 -:1' from the start of a bar; '-' rests"""
        t = 0.0
        for tok in text.split():
            n, d = tok.split(":")
            if n != "-":
                # the first beat of a bar and higher notes lean a little
                self.add(part, bar, t, float(d), n, vel + (3 if t % self.meter == 0 else 0))
            t += float(d)

    def check(self):
        """What is wrong with the notes: out of range, not in the chord, or a clash."""
        bad = []
        for part, notes in self.notes.items():
            _, lo, hi, _ = INSTR[self.mix[part][0]]
            notes.sort()
            for i, (t, d, n, v) in enumerate(notes):
                chord = self.chords[int(t // self.meter)]
                where = f"{part} bar {int(t // self.meter) + 1} beat {t % self.meter + 1:g} note {n}"
                if not p(lo) <= n <= p(hi):
                    bad.append(where + " out of range")
                if n % 12 not in tones(chord):
                    after = notes[i + 1] if i + 1 < len(notes) else None
                    # a passing note is short and moves on by step, or is very short
                    if not (after and (d <= .5 or abs(after[2] - n) <= 2 and d <= 1)):
                        bad.append(where + f" not in {chord}")
        return bad + clashes(self.notes)

    def midi(self, part):
        """The MIDI file of one part."""
        ch, (ins, _, pan, rev) = list(self.mix).index(part), self.mix[part]
        prog, _, _, sustained = INSTR[ins]
        ev = [(0, 0, b"\xff\x03" + varlen(len(part)) + part.encode()), (0, 0, bytes([0xC0 | ch, prog]))]
        for c, v in ((7, 100), (10, pan), (91, rev), (93, 0), (11, 110), *tuning()):
            ev.append((0, 1, control(ch, c, v)))
        rng = random.Random(self.seed + part)           # small human unevenness, always the same
        for t, d, n, v in sorted(self.notes[part]):
            on = tick(t + (0 if t == 0 else rng.uniform(-.012, .018)))
            off = max(on + 40, tick(t + d - (.03 if sustained else .01)))
            v = max(1, min(127, v + rng.randint(-4, 4)))
            ev += [(on, 3, bytes([0x90 | ch, n, v])), (off, 2, bytes([0x80 | ch, n, 0]))]
            if part in ("flute", "flute2", "cello", "horn"):        # a held note breathes: swells, then sinks
                for k in range(9):
                    x = k / 8
                    level = 92 + (24 * min(d, 3) / 3) * (1 - abs(2 * x - .8) / 1.2)
                    ev.append((on + round((off - on) * x), 1, control(ch, 11, level)))
        return midi_file(self, 2, ev)


def tones(chord):
    m = re.fullmatch(r"([A-G][#b]?)(.*)", chord.split("/")[0])
    r = p(m[1] + "4") % 12
    steps = {"": (0, 4, 7), "m": (0, 3, 7), "7": (0, 4, 7, 10), "m7": (0, 3, 7, 10), "maj7": (0, 4, 7, 11),
             "sus2": (0, 2, 7)}[m[2]]
    return {(r + x) % 12 for x in steps}


# ---------------------------------------------------------------- 1. menu
def up(note):
    return note[:-1] + str(int(note[-1]) + 1)


def up_line(text):
    return re.sub(r"([A-G][#b]?)(\d)", lambda m: up(m[0]), text)


def menu():
    A = "D A/C# G/B D/A".split()
    ch = (["D", "G/D"] + A + "G D/F# Em7 A".split() + A + "G D/F# A7 D".split()      # 1-18  tune, twice
          + "Bm F#m G D G D/F# Em7 A".split() + "D A/C# G D".split()                 # 19-30 middle part, reminder
          + "G D/F# Em7 D G Bm C A".split() + "Em7 F#m G A Bm G Em7 A7".split()      # 31-46 horn tune, climb
          + A + "G D/F# A7 Bm".split()                                               # 47-54 tune in two voices
          + "Bm F#m G D Em7 Bm G A".split()                                          # 55-62 quiet, minor
          + "Bm F#m G D G D/F# Em7 A7".split()                                       # 63-70 middle part, varied
          + A + "G D/F# A7 D".split()                                                # 71-78 tune, everyone
          + "G D/F# A7 D".split() + "G/D D A7".split())                              # 79-85 close, way back
    s = Piece("menu", "1-menu", 100, 3, ch, {
        "flute": ("flute", 0, 70, 60), "flute2": ("flute", 0, 50, 70),
        "horn": ("horn", -9, 80, 75), "guitar": ("guitar", -5, 48, 45),
        "harp": ("harp", -8, 86, 60), "strings": ("strings", -10, 64, 75),
        "upright": ("upright", -9, 64, 45), "glock": ("glock", -17, 92, 75),
        "hornlead": ("horn", -1, 76, 75),
    }, {"flute": 3.0, "flute2": 3.0, "horn": -1.7, "guitar": 0.6, "harp": 3.6, "strings": -5.3, "upright": 2.1,
        "glock": 2.4}, -19, tempo=((240, 95), (243, 90), (246, 100)), loop=True)
    gtr = {  # low, middle, middle, high
        "D": "D3 A3 D4 F#4", "G/D": "D3 B3 D4 G4", "A/C#": "C#3 A3 C#4 E4", "G/B": "B2 G3 B3 D4",
        "D/A": "A2 A3 D4 F#4", "G": "G2 G3 B3 D4", "D/F#": "F#2 A3 D4 F#4", "Em7": "E2 G3 B3 D4",
        "A": "A2 A3 C#4 E4", "A7": "A2 G3 C#4 E4", "Bm": "B2 F#3 B3 D4", "F#m": "F#2 A3 C#4 F#4",
        "C": "C3 G3 C4 E4"}
    pad = {  # close, moving by step
        "D": "D3 A3 F#4", "G/D": "D3 B3 G4", "A/C#": "C#3 A3 E4", "G/B": "B2 G3 D4", "D/A": "A2 A3 F#4",
        "G": "G2 B3 D4", "D/F#": "F#2 A3 D4", "Em7": "B2 G3 D4", "A": "A2 A3 E4", "A7": "A2 G3 C#4",
        "Bm": "B2 F#3 D4", "F#m": "F#2 A3 C#4", "C": "C3 G3 E4"}
    for b, c in enumerate(ch, 1):
        lo, m1, m2, hi = gtr[c].split()
        horn_tune, quiet, home = 31 <= b <= 38, 55 <= b <= 62, b >= 83
        if horn_tune:                                # the harp carries the horn, the guitar rests on the bass
            s.add("guitar", b, 0, 3, lo, 66)
            s.add("guitar", b, 2, 1, m2, 50)
            for i, n in enumerate([m1, m2, hi, up(m1), hi]):
                s.add("harp", b, .5 + i * .5, 2.5 - i * .5, n, 62 + 2 * i)
        elif quiet:                                  # a plain waltz
            s.add("guitar", b, 0, 3, lo, 70)
            for t in (1, 2):
                for i, n in enumerate([m1, m2, hi]):
                    s.add("guitar", b, t + .03 * i, .9, n, 50 - 4 * (t == 2))
        else:
            order = [lo, m1, m2, hi, m2, m1] if b % 2 else [lo, m2, m1, hi, m1, m2]
            soft = 8 if home else 0
            for i, n in enumerate(order):
                s.add("guitar", b, i * .5, 3 - i * .5, n, (74 if i == 0 else 56 + 4 * (i == 3)) - soft)
        if 11 <= b <= 82 and not 55 <= b <= 58:
            v = 58 if horn_tune or quiet or b > 78 else 70 if b >= 71 else 66
            for n in pad[c].split():
                s.add("strings", b, 0, 3, n, v)
        if 11 <= b <= 82 and not horn_tune and not quiet:
            s.add("upright", b, 0, 1.5, lo, 74)
            if b % 2 == 0 and b != 82:
                s.add("upright", b, 2, 1, lo, 56)
        if 19 <= b <= 26 or 63 <= b <= 78:           # harp ripples, falling the second time round
            ns = [m1, m2, hi] if b < 71 else [hi, m2, m1]
            for i, n in enumerate(ns):
                s.add("harp", b, .5 + i * .5, 2.4 - i * .5, up(n), 60 + 3 * i)
    tune = ["A4:1.5 B4:.5 F#5:1", "E5:2 C#5:1", "B4:1.5 C#5:.5 D5:1", "A4:2.6"]
    first = tune + ["B4:1.5 D5:.5 G5:1", "F#5:2 D5:1", "E5:1.5 F#5:.5 G5:1", "E5:2.6"]
    second = tune + ["B4:1.5 D5:.5 G5:1", "A5:2 F#5:1", "E5:1.5 F#5:.5 C#5:1", "D5:2.6"]
    middle = ["D5:1 F#5:1.5 E5:.5", "C#5:2 A4:1", "B4:1 D5:1.5 C#5:.5", "A4:2.6",
              "B4:1 D5:1.5 E5:.5", "F#5:2 D5:1", "G5:1.5 F#5:.5 E5:1", "E5:2.6"]

    def play(part, bar, bars, vel):
        for i, t in enumerate(bars):
            s.line(part, bar + i, t, vel)
    play("flute2", 3, first, 76)
    play("flute", 11, second, 80)
    # the first verse is one flute over the guitar; the second verse becomes a duet
    play("flute2", 15, ["G4:1.5 B4:.5 D5:1", "D5:2 A4:1", "C#5:2 A4:1", "A4:2.6"], 62)
    play("flute2", 19, [up_line(t) for t in middle[:4]], 70)     # a bright answer above the tune
    play("flute", 23, middle[4:], 78)
    play("flute", 27, ["A4:1.5 B4:.5 F#5:1", "E5:2 C#5:1", "B4:1.5 D5:.5 E5:1", "F#5:2.8"], 72)
    # the tune's first step and leap, now from the fourth below and in the horn
    play("hornlead", 31, ["D4:1.5 E4:.5 B4:1", "A4:2 F#4:1", "E4:1.5 F#4:.5 G4:1", "F#4:2.6",
                          "D4:1.5 E4:.5 B4:1", "D5:2 B4:1", "C5:1.5 B4:.5 G4:1", "A4:2.6"], 74)
    play("flute2", 39, ["G4:1 B4:2", "A4:1 C#5:2", "B4:1 D5:2", "C#5:1 E5:1.8"], 74)
    play("flute", 43, ["F#5:1.5 E5:.5 D5:1", "G5:2 D5:1", "E5:1.5 F#5:.5 G5:1", "E5:2.6"], 78)
    play("flute", 47, second, 80)
    play("flute2", 47, ["F#4:2 D5:1", "C#5:2 A4:1", "G4:2 B4:1", "F#4:2.6",
                        "G4:1.5 B4:.5 D5:1", "D5:2 A4:1", "C#5:2 A4:1", "F#4:2.6"], 62)
    play("flute2", 55, ["B4:1.5 C#5:.5 F#5:1", "A5:2 F#5:1", "G5:1.5 A5:.5 B5:1", "A5:2.6",
                        "G5:1.5 F#5:.5 E5:1", "D5:2 F#5:1", "B5:1.5 A5:.5 G5:1", "A5:2.6"], 64)
    play("flute", 63, ["D5:.5 E5:.5 F#5:2", "C#5:1.5 B4:.5 A4:1", "B4:1 D5:1 G5:1", "F#5:2.6",
                       "G5:1 F#5:.5 E5:.5 D5:1", "A5:2 F#5:1", "G5:1.5 F#5:.5 E5:1", "E5:2.6"], 78)
    play("flute2", 65, ["G4:3", "A4:2 F#4:1", "G4:2 B4:1", "D5:2 A4:1", "B4:3", "A4:1 G4:1 C#5:.8"], 60)
    play("flute", 71, tune + ["B4:1.5 D5:.5 G5:1", "A5:2 F#5:1", "E5:1.5 D5:.5 C#5:1", "D5:2.6"], 82)
    play("flute2", 71, ["D4:1 F#4:1 A4:1", "A4:2 E4:1", "D4:1 G4:1 B4:1", "F#4:2.6",
                        "G4:2 B4:1", "D5:2 A4:1", "G4:2 E4:1", "F#4:2.6"], 62)
    play("flute2", 79, ["B4:1.5 C#5:.5 D5:1", "A4:2 F#4:1", "G4:1.5 F#4:.5 E4:1", "D4:3"], 70)
    # horn: a slow answer under the fuller parts
    slow = ["F#3:3", "E3:3", "D3:3", "F#3:3", "G3:3", "A3:3", "G3:3", "F#3:2.6"]
    play("horn", 11, slow, 62)
    play("horn", 23, ["D4:3", "A3:3", "B3:3", "A3:2.6"], 62)
    play("horn", 43, ["B3:3", "B3:3", "G3:3", "A3:2.6"], 62)
    play("horn", 47, slow, 62)
    play("horn", 71, ["F#3:3", "A3:3", "G3:3", "A3:3", "B3:3", "A3:3", "G3:3", "F#3:2.6"], 66)
    for b, beat, n in [(11, 2, "F#6"), (13, 2, "D6"), (15, 2, "G6"), (18, 1, "A6"), (27, 2, "F#6"),
                       (30, 1, "A6"), (30, 2, "D7"), (34, 2, "A6"), (38, 2, "E6"), (58, 1, "F#6"), (58, 2, "A6"),
                       (62, 1, "E6"), (62, 2, "A6"), (66, 2, "A6"), (71, 2, "F#6"), (72, 2, "A6"), (73, 2, "D6"),
                       (75, 2, "G6"), (76, 2, "A6"), (78, 1, "A6"), (78, 2, "D7"), (82, 1, "F#6"), (82, 2, "A6")]:
        s.add("glock", b, beat, 1 if b == 82 and beat == 2 else 2, n, 58)
    return s


# ---------------------------------------------------------------- 2. breeze
def breeze():
    ch = ("Fmaj7 Dm7 Bbmaj7 Csus2 Fmaj7 Am7 Bbmaj7 C Dm7 Am7 Gm7 Bbmaj7 C F "      # 1-14  opening
          "Dm7 Gm7 C Fmaj7 Bbmaj7 Gm7 Csus2 C "                                     # 15-22 the flute's part
          "Fmaj7 Ebmaj7 Bbmaj7 Fmaj7 Dm7 Ebmaj7 Gm7 Csus2 "                         # 23-30 thin and bright
          "Fmaj7 Dm7 Bbmaj7 C Am7 Dm7 Gm7 C Bbmaj7 C F").split()                    # 31-41 opening, answered; end
    s = Piece("breeze", "2-day", 66, 4, ch, {
        "vibes": ("vibes", 0, 78, 80), "flute": ("flute", -1, 52, 75),
        "harp": ("harp", -3, 44, 70), "slowstr": ("slowstr", -8, 64, 85),
        "bass": ("bass", -12, 64, 50),
    }, {"vibes": 16.4, "harp": 8.1, "slowstr": -3.2, "bass": 0.1}, -20, tempo=((156, 62), (160, 56)))
    harp = {  # rolled gently; only four notes, then room
        "Fmaj7": "F2 C3 A3 E4", "Dm7": "D2 A2 F3 C4", "Bbmaj7": "Bb2 F3 A3 D4", "Csus2": "C3 G3 C4 D4",
        "Am7": "A2 E3 G3 C4", "C": "C3 G3 C4 E4", "Gm7": "G2 D3 F3 Bb3", "F": "F2 C3 A3 C4",
        "Ebmaj7": "Eb2 Bb2 G3 D4"}
    pad = {"Fmaj7": "A3 C4 E4", "Dm7": "A3 C4 F4", "Bbmaj7": "A3 D4 F4", "Csus2": "G3 C4 D4", "Am7": "G3 C4 E4",
           "C": "G3 C4 E4", "Gm7": "G3 Bb3 D4", "F": "A3 C4 F4", "Ebmaj7": "G3 Bb3 D4"}
    root = {"F": "F2", "D": "D2", "B": "Bb1", "C": "C2", "A": "A1", "G": "G1", "E": "Eb2"}
    last = len(ch)
    for b, c in enumerate(ch, 1):
        thin = 23 <= b <= 30
        for i, n in enumerate(harp[c].split()):
            t = ([0, 1, 1.5, 2] if b % 2 else [0, .5, 1, 2.5])[i]
            if thin:
                t = [0, 1, 2, 3][i] if b % 2 else [0, .5, 1, 1.5][i]
            if b in (14, last):
                t = i * .25
            s.add("harp", b, t, (6 if b == last else 4) - t, n, 68 - 4 * i)
        if b >= 3 and b != 23:
            for n in pad[c].split():
                s.add("slowstr", b, 0, 6 if b == last else 4, n, 52 if b < 9 or thin else 60)
        if b >= 5 and not thin:
            s.add("bass", b, 0, 6 if b == last else 3.8, root[c[0]], 58)
    for b, t in {2: "-:2 A4:1 C5:1", 3: "D5:4", 4: "-:2 G4:2", 5: "-:1 C5:1 E5:2", 6: "-:.5 G5:1.5 E5:2",
                 9: "-:1 F5:1.5 D5:1.5", 10: "-:1 C5:3", 11: "-:2 Bb4:1 D5:1", 12: "F5:4", 14: "-:1 C5:1 A5:4",
                 18: "-:2 E5:1 C5:1", 22: "-:1 G4:1 C5:1 E5:1",
                 23: "-:1 A4:1 C5:1 E5:1", 24: "D5:2 G5:2", 25: "F5:3 D5:1", 26: "C5:3.5", 27: "-:1 F5:1 A5:2",
                 28: "G5:3 D5:1", 29: "-:1 Bb4:1 D5:2", 30: "C5:2 G4:2",
                 31: "-:1 C5:1 E5:2", 32: "-:3 C5:1", 33: "D5:4", 35: "-:1 G5:1 E5:2", 36: "F5:2 D5:2",
                 39: "-:2 F5:1 D5:1", 41: "-:1 C5:1 F5:1 A5:3"}.items():
        s.line("vibes", b, t, 66)
    for b, t in {7: "-:1 D4:1 F4:1 A4:1", 8: "G4:3.4", 12: "-:2 D4:1 F4:1", 13: "G4:2 E4:2", 14: "F4:3.4",
                 15: "-:2 F4:1 A4:1", 16: "Bb4:3 G4:1", 17: "G4:2 E4:2", 18: "A4:3", 19: "D5:3 C5:1",
                 20: "Bb4:2 G4:2", 21: "G4:3.4",
                 32: "-:1 F4:1 A4:2", 33: "-:2 D4:1 F4:1", 34: "G4:3.4", 37: "-:1 D4:1 F4:1 Bb4:1",
                 38: "G4:2 E4:2", 39: "D4:2 F4:2", 40: "G4:2 E4:2", 41: "F4:5"}.items():
        if b <= 14 or b in (37, 38):     # high at first, low and warm in its own part
            t = up_line(t)
        s.line("flute", b, t, 62)
    return s


# ---------------------------------------------------------------- 3. stillness
def stillness():
    ch = ("Em7 Em7 A/E Em7 Cmaj7 G/B Am7 D Em7 Cmaj7 Am7 Em "                       # 1-12  opening
          "Cmaj7 G/B Am7 Em7 Cmaj7 D Bm7 Em7 "                                      # 13-20 the cello climbs
          "Am7 Em7 A/E Em7 Cmaj7 D "                                                # 21-26 celesta alone with the keys
          "Em7 A/E Em7 G/B Am7 D Cmaj7 Am7 Em").split()                             # 27-35 the cello returns; end
    s = Piece("stillness", "3-night", 56, 4, ch, {
        "cello": ("cello", 0, 54, 85), "celesta": ("celesta", -6, 88, 100),
        "epiano": ("epiano", -3, 70, 70), "slowstr": ("slowstr", -7, 64, 95),
        "bass": ("bass", -10, 64, 50),
    }, {"cello": 7.2, "celesta": 9.9, "epiano": 8.3, "slowstr": -0.8, "bass": 2.5}, -22, tempo=((132, 53), (136, 48)))
    keys = {"Em7": "E2 B2 G3 D4", "A/E": "E2 A2 E3 C#4", "Cmaj7": "C2 G2 E3 B3", "G/B": "B1 G2 D3 B3",
            "Am7": "A1 E2 C3 G3", "D": "D2 A2 F#3 A3", "Em": "E2 B2 G3 B3", "Bm7": "B1 F#2 D3 A3"}
    pad = {"Em7": "G3 B3 D4", "A/E": "A3 C#4 E4", "Cmaj7": "G3 B3 E4", "G/B": "G3 B3 D4",
           "Am7": "G3 C4 E4", "D": "F#3 A3 D4", "Em": "G3 B3 E4", "Bm7": "F#3 A3 D4"}
    root = {"Em7": "E2", "A/E": "E2", "Cmaj7": "C2", "G/B": "B1", "Am7": "A1", "D": "D2", "Em": "E2", "Bm7": "B1"}
    last = len(ch)
    for b, c in enumerate(ch, 1):
        still = 21 <= b <= 26
        for i, n in enumerate(keys[c].split()):
            t = i * (.3 if b in (12, last) else .5 if still else 1 if b % 2 else .75)
            s.add("epiano", b, t, (6 if b == last else 4) - t, n, 58 - 3 * i)
        if b not in (21, 22):
            for n in pad[c].split():
                s.add("slowstr", b, 0, 6 if b == last else 4, n, 46 if b < 5 or still else 52)
        if b >= 5 and not still:
            s.add("bass", b, 0, 6 if b == last else 3.8, root[c], 52)
    for b, t in {2: "-:2 B3:2", 3: "C#4:3 A3:1", 4: "G3:3.5", 5: "-:2 E3:1 G3:1", 6: "B3:3 A3:1",
                 7: "G3:2 E3:2", 8: "F#3:3.5", 10: "G3:2 B3:2", 11: "A3:3 G3:1", 12: "E3:3.6",
                 13: "-:2 E3:1 G3:1", 14: "D4:3 B3:1", 15: "C4:3 A3:1", 16: "B3:3.5", 17: "-:1 G3:1 B3:1 E4:1",
                 18: "D4:2 A3:2", 19: "F#3:2 B3:2", 20: "G3:3.6",
                 27: "-:2 B3:2", 28: "C#4:2 E4:2", 29: "D4:2 B3:2", 30: "G3:3 A3:1", 31: "G3:2 C4:2",
                 32: "A3:2 F#3:2", 33: "G3:2 B3:2", 34: "A3:3 G3:1", 35: "E3:5.5"}.items():
        s.line("cello", b, t, 64)
    for b, t in {1: "-:1 B5:1.5 G5:1.5", 4: "-:1 B5:1 E6:2", 6: "-:2 D6:2", 8: "-:2 A5:1 D6:1", 9: "B5:1 -:.5 G5:1.5 D5:1",
                 11: "-:2.5 E6:1.5", 12: "-:1 B5:1 E6:2", 16: "-:2 D6:1 G5:1", 20: "-:1 B5:1 D6:2",
                 21: "-:1 E5:1 G5:1 C6:1", 22: "B5:3", 23: "-:1 A5:1 C#6:2", 24: "B5:2 G5:2", 25: "-:1 E5:1 G5:2",
                 26: "F#5:1 A5:1 D6:2", 29: "-:2.5 G5:1.5", 32: "-:2 A5:1 D6:1", 35: "-:1 G5:1 B5:1 E6:3"}.items():
        s.line("celesta", b, t, 54)
    return s


def pieces():
    return [menu(), breeze(), stillness()]

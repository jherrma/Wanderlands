"""What the two modules of tracks share: note names, chord checks and MIDI files.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). Python standard library only.
"""

import math
import re
import struct

TPB = 480       # MIDI ticks in a beat
PITCH = 444     # the A above middle C, in Hz
PC = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}


def p(name):
    """Note name to MIDI number, C4 = 60."""
    m = re.fullmatch(r"([A-G])([#b]?)(\d)", name)
    return PC[m[1]] + {"#": 1, "b": -1, "": 0}[m[2]] + 12 * (int(m[3]) + 1)


def clashes(notes_by_part):
    """Notes a semitone apart that sound together for more than half a beat."""
    every = sorted((t, t + d, n, part) for part, ns in notes_by_part.items() for t, d, n, v in ns)
    found = []
    for i, a in enumerate(every):
        for b in every[i + 1:]:
            if b[0] >= a[1]:
                break
            if min(a[1], b[1]) - b[0] > .5 and abs(a[2] - b[2]) in (1, 13):
                found.append(f"semitone clash {a} {b}")
    return found


def tick(beat):
    return max(0, round(beat * TPB))


def varlen(n):
    out = [n & 127]
    while n := n >> 7:
        out.insert(0, n & 127 | 128)
    return bytes(out)


def control(channel, number, value):
    return bytes([0xB0 | channel, number, max(0, min(127, round(value)))])


def tuning():
    """The control changes that tune a channel to PITCH (registered parameter 1, fine tuning)."""
    # 8192 is one semitone. FluidSynth drops fractions of a cent, so it gets the nearest whole one:
    # 16 cents up instead of 15.67, which is 444.09 Hz.
    tune = 8192 + round(81.92 * (round(1200 * math.log2(PITCH / 440)) + .02))
    return (101, 0), (100, 1), (6, tune >> 7), (38, tune & 127), (101, 127), (100, 127)


def chunk(events):
    events.sort(key=lambda e: (e[0], e[1]))
    data, now = b"", 0
    for t, _, msg in events:
        data += varlen(t - now) + msg
        now = t
    data += b"\0\xff\x2f\0"
    return b"MTrk" + struct.pack(">I", len(data)) + data


def midi_file(piece, denominator, events):
    """A MIDI file of one part of `piece`: its tempo and metre (the lower number as a power of two), and `events`."""
    def tempo(bpm):
        return b"\xff\x51\x03" + round(6e7 / bpm).to_bytes(3, "big")
    head = [(0, 0, tempo(piece.bpm)), (0, 0, bytes([0xff, 0x58, 4, piece.meter, denominator, 24, 8]))]
    head += [(tick(b), 0, tempo(v)) for b, v in piece.tempo]
    return b"MThd" + struct.pack(">IHHH", 6, 1, 2, TPB) + chunk(head) + chunk(events)

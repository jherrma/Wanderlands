#!/usr/bin/env python3
"""Makes the soundtrack: the main menu theme and the nine tracks for play in the world.

Original work for Wanderlands, GPL-3.0 (see ATTRIBUTION.md). The notes are written in
`first_tracks.py` and `world_tracks.py`. FluidSynth plays them with the instruments of the
SoundFont FluidR3 (MIT, `assets/music/FluidR3-MIT.txt`), and FFmpeg mixes and encodes them
(TOOLS.md, Music). Uses the Python standard library only. Run it from anywhere, for all tracks
or for those named:

    python3 assets-src/sounds/music/make_music.py [--wav <folder>] [track ...]

It checks the notes against the chords and the instruments' ranges, stops on a problem, and
writes `assets/music/<track>.ogg`. With --wav it also keeps each track as it was before the
encoding, `<folder>/<track>.wav`. The SoundFont's path can be set in $SOUNDFONT.

Every instrument is rendered alone, measured and set to its place in the mix, so the balance
does not depend on how loud the SoundFont recorded each instrument.
"""

import argparse
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

import first_tracks
import world_tracks

OUT = Path(__file__).resolve().parents[3] / "assets/music"
SOUNDFONT = os.environ.get("SOUNDFONT", "/usr/share/soundfonts/FluidR3_GM.sf2")
RATE = 48000


def run(*cmd):
    try:
        r = subprocess.run([str(c) for c in cmd], capture_output=True, text=True)
    except FileNotFoundError:
        sys.exit(f"{cmd[0]} not found: install it (TOOLS.md, Music)")
    if r.returncode:
        sys.exit(f"{cmd[0]} failed:\n{r.stderr[-2000:]}")
    return r.stderr


def ffmpeg(*args):
    return run("ffmpeg", "-y", "-hide_banner", "-nostats", *args)


def loudness(path):
    """The loudness of the whole file, in LUFS."""
    out = ffmpeg("-i", path, "-af", "ebur128=peak=true", "-f", "null", "-")
    return float(re.search(r"I:\s+(-?[\d.]+|-inf)", out[out.rindex("Summary:"):])[1])


def seconds(piece):
    """How long the bars of `piece` last."""
    beats = len(piece.chords) * piece.slot
    marks = [(0, piece.bpm), *piece.tempo, (beats, 0)]
    return sum((b2 - b1) * 60 / v for (b1, v), (b2, _) in zip(marks, marks[1:]))


def render(piece, tmp):
    """Plays and mixes `piece`; returns the finished WAV file."""
    stems, gains = [], []
    for part, (instrument, level, _, _) in piece.mix.items():
        midi, wav = tmp / f"{piece.name}-{part}.mid", tmp / f"{piece.name}-{part}.wav"
        midi.write_bytes(piece.midi(part))
        run("fluidsynth", "-ni", "-q", "-r", RATE, "-g", "0.6", "-O", "float", "-T", "wav",
            "-o", "synth.chorus.active=0", "-o", "synth.reverb.room-size=0.75", "-o", "synth.reverb.damp=0.4",
            "-o", "synth.reverb.width=0.9", "-o", "synth.reverb.level=0.7", "-F", wav, SOUNDFONT, midi)
        if instrument in piece.filters:
            filtered = tmp / f"{piece.name}-{part}-filtered.wav"
            ffmpeg("-i", wav, "-af", piece.filters[instrument], "-c:a", "pcm_f32le", filtered)
            wav = filtered
        stems.append(wav)
        gains.append(piece.gains[part] if part in piece.gains else level - loudness(wav) - 24)
    end = seconds(piece)
    length = end + 4
    graph = "".join(f"[{i}]volume={g:.2f}dB,apad=whole_dur={length:.4f}[a{i}];" for i, g in enumerate(gains))
    graph += "".join(f"[a{i}]" for i in range(len(stems)))
    graph += f"amix={len(stems)}:normalize=0:duration=longest,highpass=f=35,"
    if piece.loop:      # stop on the bar line and lay what still rings over the start, so the repeat has no seam
        cut = round(end * RATE)
        graph += (f"asplit[x][y];[x]atrim=end_sample={cut}[body];[y]atrim=start_sample={cut},asetpts=PTS-STARTPTS,"
                  "afade=t=out:st=1:d=2.5[ring];[body][ring]amix=2:normalize=0:duration=first")
    else:
        graph += f"atrim=0:{length:.2f},afade=t=out:st={length - 4:.2f}:d=4:curve=qsin"
    mixed, out = tmp / f"{piece.name}-mixed.wav", tmp / f"{piece.name}.wav"
    ffmpeg(*[x for wav in stems for x in ("-i", wav)], "-filter_complex", graph, "-c:a", "pcm_f32le", mixed)
    ffmpeg("-i", mixed, "-af", f"volume={piece.lufs - loudness(mixed):.2f}dB", "-ar", RATE, "-c:a", "pcm_s16le", out)
    return out


def encode(wav, ogg):
    """Encodes a finished track. The same WAV file gives the same OGG file."""
    ffmpeg("-i", wav, "-map_metadata", "-1", "-c:a", "libvorbis", "-q:a", "5",
           "-fflags", "+bitexact", "-flags:a", "+bitexact", ogg)


def main():
    pieces = {s.name: s for s in first_tracks.pieces() + world_tracks.pieces()}
    options = argparse.ArgumentParser(description="Makes the soundtrack.")
    options.add_argument("--wav", type=Path, metavar="folder", help="also keep each track as WAV in this folder")
    options.add_argument("tracks", nargs="*", metavar="track", help=", ".join(pieces))
    args = options.parse_args()
    if unknown := set(args.tracks) - set(pieces):
        options.error(f"no such track: {', '.join(sorted(unknown))}")
    problems = [f"{s.name}: {problem}" for s in pieces.values() for problem in s.check()]
    if problems:
        sys.exit("\n".join(problems))
    if not Path(SOUNDFONT).is_file():
        sys.exit(f"{SOUNDFONT} not found: install FluidR3 or set SOUNDFONT (TOOLS.md, Music)")
    OUT.mkdir(parents=True, exist_ok=True)
    for name in args.tracks or pieces:
        with tempfile.TemporaryDirectory() as tmp:
            wav = render(pieces[name], Path(tmp))
            if args.wav:
                args.wav.mkdir(parents=True, exist_ok=True)
                (args.wav / f"{name}.wav").write_bytes(wav.read_bytes())
            encode(wav, OUT / f"{name}.ogg")
        print(OUT / f"{name}.ogg", flush=True)


if __name__ == "__main__":
    main()

# Asset tools for Wanderlands

The key words MUST, MUST NOT, SHOULD, SHOULD NOT and MAY are used as in RFC 2119 and RFC 8174.

This guide says which tool makes which kind of asset, how an agent drives it, and where the
result goes. The approved tools are TextureCraft, VectorCraft, MaterialCraft, SoundCraft, PhotoCraft
and FigCraft (the ArtCraft apps by storytold) and Blender, FluidSynth to play the music, and FFmpeg to mix it and to encode OGG. The rules in `AGENTS.md` still apply, above all rules 19
to 22.

- Every asset MUST have its provenance recorded in the same change, as rule 21 and
  `ATTRIBUTION.md` (How to add a credit) say.
- The engine is Bevy (Engine, below). Assets MUST be exported as plain files (PNG, glTF/GLB,
  OGG/WAV, SVG), never as engine-specific resources. Import settings belong to the engine work.
- The editable source of an asset (the tool's project file) SHOULD be committed next to its export
  under `assets-src/`, so the asset can be changed later without redrawing it.

## Which tool for which job

| Job | Tool | Input | Output | How an agent drives it |
| --- | --- | --- | --- | --- |
| Block textures (tiling faces, plants, crack stages) | Our own script (Python 3, standard library only) | pixel maps and palette in `assets-src/textures/block_art.py` | PNG, 16 by 16, 8 bit, sRGB | `python3 assets-src/textures/make_block_textures.py`; see `## Block textures` |
| Item, status, equipment, warning and button icons, and the pictures of keys and controller buttons | Our own script (Python 3, standard library only) | shapes in `assets-src/textures/icon_art.py`, tones and block pictures from `block_art.py` | PNG, 64 by 64 (items, equipment), 36 by 36 (keys and buttons) and 32 by 32 (the others), 8 bit, sRGB | `python3 assets-src/textures/make_icons.py`; see `## Icons` |
| The two scenes behind the main menu | Our own script (Python 3, standard library only) and FigCraft | plain rectangles in `assets-src/scenes/make_scenes.py` | PNG, 2560 by 1440, 8 bit, sRGB | `python3 assets-src/scenes/make_scenes.py`; see `## Main menu scenes` |
| Logos, menu art and other vector art | VectorCraft | `.vectorcraft` (JSON) or SVG | SVG master, PNG at fixed sizes | `vectorcraft-cli run --in … --export …`, or `mcp` with automation roots |
| Materials (PBR sets for blocks or entities) | MaterialCraft | `.sbs` or `.mcraft` | PNG base colour, normal, roughness, metallic, height, AO | `materialcraft-cli export <file> <dir> --format png` |
| Creature models with their textures | Our own script (Python 3, standard library only) | boxes and their pixel pictures in `assets-src/creatures/creature_art.py`, tones from `block_art.py` | GLB (glTF 2.0 binary) with the texture inside | `python3 assets-src/creatures/make_creature_models.py`; see `## Creature models` |
| Textures painted on a model | TextureCraft | GLB from Blender, `.mcmat` from MaterialCraft | PNG texture set, optional textured GLB | `texturecraft-cli` CLI or MCP |
| Sound effects | SoundCraft | WAV/FLAC/MP3/OGG recordings we made, built-in synths | WAV, then OGG through FFmpeg (see the OGG row below) | `soundcraft-cli run … --bounce out.wav`, or `soundcraft-cli mcp` |
| Music | Our own script (Python 3, standard library only), FluidSynth and FFmpeg | notes in `assets-src/sounds/music/first_tracks.py` and `world_tracks.py`, instruments of the SoundFont FluidR3 | OGG Vorbis, 48 kHz, stereo | `python3 assets-src/sounds/music/make_music.py`; see `## Music` |
| Other 3D models, such as items | Blender | `.blend` | GLB (glTF 2.0 binary) | `blender -b file.blend --python export.py` (see Blender) |
| Fonts | Inter (OFL-1.1) for the interface, Liberation Mono (OFL-1.1) for the debug overlay; Ark Pixel Font kept in the repository for now; English only for now, Noto Sans fallbacks only for later languages | TTF/OTF from the font's release | TTF/OTF in `assets/fonts/<name>/` with `OFL.txt` | Not a tool job: see `## Fonts` |
| Mockups | FigCraft, Blender | our own scripts | pictures for the operator to approve, kept in the git-ignored `plan/`, never committed | no mockups go into the repository |
| Pixel art (16 to 64 px textures and icons) | Pixelorama (people), PhotoCraft (agents) | `.pxo` (Pixelorama) or `.pcraft` (PhotoCraft) in `assets-src/` | PNG at real size, 8 bit, sRGB | `photocraft-cli` / `mcp --headless`; Pixelorama CLI for export only. See `## Pixel-art editor` |
| OGG encoding of finished sounds | FFmpeg | WAV | OGG Vorbis | `ffmpeg -i in.wav -c:a libvorbis -q:a 5 out.ogg`; see `## FFmpeg` |

## Block textures

- **Source:** `assets-src/textures/block_art.py` holds every block picture as a map of 16 rows of 16
  letters, with the tones of each material (`game-mechanics/ART-STYLE.md`, Block textures). It is the
  one source of these pictures: a script that draws the icon of a block imports it, so that the block
  and its icon stay alike.
- **Rebuild:** `python3 assets-src/textures/make_block_textures.py` writes
  `assets/textures/blocks/*.png` and `assets/textures/env/crack_*.png`. It stops before writing when a
  natural face breaks the rules for marks. The PNG files are never edited by hand.

## Icons

- **Source:** `assets-src/textures/icon_art.py` holds every icon as a short list of flat shapes. It
  takes its tones, and the pixels of the blocks' faces, from `block_art.py`.
- **Rebuild:** `python3 assets-src/textures/make_icons.py` writes `assets/ui/icons/items/*.png`,
  `assets/ui/icons/controls/*.png` (keys, mouse and controller buttons) and `assets/ui/icons/*.png`, and the player's figure, the arrow to a result and the furnace's flame
  to `assets/ui/pictures/`, at twice the size each has on screen (`game-mechanics/INTERFACE.md`,
  Interface: icons). Run it again after a change to `block_art.py`. The PNG files are never edited by
  hand.
- The plain status, equipment, button and key icons are white, for the interface to paint in its own colour.

## Creature models

- **Source:** `assets-src/creatures/creature_art.py` holds every creature as a list of boxes, the
  picture on each face, and the parts that move with their joints. It takes the tones of the blocks
  from `block_art.py`. The birds are in `bird_art.py`, by the same means but with 32 pixels to a block
  (`game-mechanics/ART-STYLE.md`); each has a look as it sits and one as it flies. The figure of
  the player is among the creatures (`player`), by the shapes and tones of its picture
  (`assets-src/textures/icon_art.py`).
- **Rebuild:** `python3 assets-src/creatures/make_creature_models.py` writes
  `assets/models/creatures/<look>.glb`, one file for each look (a kind, its young form, and states
  such as `sheep_shorn`). The files are never edited by hand, and the same source gives the same files.
- **Conventions:** 1 unit is 1 block; y is up and the creature faces -z; the origin is on the ground in
  the middle of the creature's length and width. Each part is a node at its joint, with no turn and no
  scale at rest; `left` and `right` are the creature's own. A creature has the height of
  `game-mechanics/CREATURES.md`, Creatures: sizes, so its pixels are up to an eighth larger or 4 %
  smaller than those of a block. The texture is read without smoothing. The files hold no animation, light or camera.

## Main menu scenes

- **Source:** `assets-src/scenes/make_scenes.py` draws the day scene and the night scene from plain
  rectangles, 1280 by 720 units, and has FigCraft render them at twice that size. It holds the scenes
  only; interface mockups stay out of the repository.
- **Rebuild:** `python3 assets-src/scenes/make_scenes.py` writes `assets/ui/scenes/day.png` and
  `night.png`; with a folder as its argument it writes there instead, to compare first. It needs
  `figcraft-cli` on the PATH. With version 0.21.0 it gives the committed files to the byte. The PNG
  files are never edited by hand, and the FigCraft documents it makes on the way are not kept.
- **FigCraft:** https://github.com/storytold/figcraft, MIT OR Apache-2.0, alpha (v0.21.0, 2026-12-16).

## TextureCraft

- **For:** painting textures onto meshes in layers, with masks, generators and baked mesh maps,
  then exporting texture sets. Use it for mob textures.
- **Repository:** https://github.com/storytold/texturecraft. Latest release v0.7.2
  (2026-12-08), last commit 2026-12-09. The README calls it "in active development" and lists
  unsigned builds and missing features (pen pressure on Linux and macOS, Alembic animation).
- **Licence:** MIT OR Apache-2.0, at our option. Both are allowed by `AGENTS.md` rule 22.
  The app's logos and brand assets are under a separate brand licence; we MUST NOT use them.
- **Agent interface (documented, not run by us):** `texturecraft-cli` is a CLI and a stdio MCP
  server. Headless: `texturecraft-cli mcp --headless --read-root <dir> --write-root <dir>`
  (`--automation-read-root` / `--automation-write-root` also work). One-shot jobs:
  `texturecraft-cli new|bake|export|render`. Install with `cargo install --path
  apps/texturecraft-cli --locked` from a checkout, or use the CLI from a release.
- **Formats:** reads glTF/GLB, FBX, COLLADA, USD, Alembic, OBJ, PLY, STL and MaterialCraft
  `.mcmat`; writes PNG, JPEG, TGA, TIFF, BMP, WebP, EXR, HDR (8, 16 or 32 bit), and textured OBJ,
  GLB or USD. Project file: `.tcraft`.
- **Our layout:** `assets/textures/mobs/<mob>/<map>.png`; sources in
  `assets-src/textures/…/<name>.tcraft`.
- **Limits:** built for high-resolution PBR painting. Very small pixel-art textures (16 or 32 px)
  are not its focus; whether a crisp pixel workflow works well is not verified.

## VectorCraft

- **For:** HUD elements, menus, logos of our own, and any flat 2D art drawn as vectors.
- **Repository:** https://github.com/storytold/vectorcraft. Latest release v0.25.3
  (2026-12-07), last commit 2026-12-09. The README says **alpha** (2026-11-30).
- **Licence:** MIT OR Apache-2.0. Allowed by rule 22. Brand assets excluded, as above.
- **Agent interface (documented, not run by us):** `vectorcraft-cli mcp --headless`, or
  `vectorcraft-cli mcp --automation-read-root <dir> --automation-write-root <dir>` (roots make it
  headless). Batch: `vectorcraft-cli run --in <file>.vectorcraft --export <out>`. An `export-set`
  command takes formats, a directory and a scale.
- **Formats:** native `.vectorcraft` (documented JSON); SVG, PDF and `.ai` in and out; PNG, JPEG
  and WebP out; SVGZ, GIF, TIFF, BMP and more on open.
- **Our layout:** SVG master in `assets-src/ui/<name>.vectorcraft` and `assets/ui/<name>.svg`.
- **Limits:** alpha; about 65% ready for real illustration work by its own estimate. Fonts used in
  text follow the rules in `## Fonts`.

## MaterialCraft

- **For:** node-based procedural materials that tile seamlessly. Exports full PBR map sets for blocks and entities.
  The faces of the blocks are not made with it (see `## Block textures`).
- **Repository:** https://github.com/storytold/materialcraft. Latest release v0.5.0
  (2026-12-07), last commit 2026-12-09. In active development; its old procedural library was
  removed and the node catalog is being rebuilt.
- **Licence:** MIT OR Apache-2.0. Allowed by rule 22. Brand assets excluded.
- **Agent interface (documented, not run by us):** `materialcraft-cli mcp --headless
  --automation-read-root <dir> --automation-write-root <dir>`. One-shot:
  `materialcraft-cli new pbr <file>.sbs --name <graph>`, `materialcraft-cli export <file>.sbs
  <dir> --format png --depth 8`, `--set <input>=<value>` for graph inputs, and `publish` to make
  an `.mcmat` for TextureCraft.
- **Formats:** project as `.sbs` with a `resources/` folder, or a self-contained `.mcraft` ZIP;
  `.mcmat` for TextureCraft; maps out as PNG, JPEG, TGA, BMP, WebP, EXR or HDR at 8, 16 or
  32 bit; a MaterialX profile on export.
- **Our layout:** `assets/materials/<name>/{basecolor,normal,roughness,metallic,height,ao}.png`;
  sources in `assets-src/materials/<name>.mcraft`. Use 8 bit PNG except height (16 bit).
- **Limits:** the `.sbs` file is a third-party product's format. We MUST NOT open `.sbs` files
  or material packs made by others; only our own graphs. Fewer nodes than mature tools.

## SoundCraft

- **For:** recording, editing, layering and mixing sound effects. It can also arrange simple music, but our
  music is made another way (see `## Music`).
- **Repository:** https://github.com/storytold/soundcraft. Latest release v0.21.0
  (2026-11-29), last commit 2026-12-09. The README says **pre-alpha** (record, edit, mix and
  bounce work end to end).
- **Licence:** MIT OR Apache-2.0. Allowed by rule 22. Brand assets excluded.
- **Agent interface (documented, not run by us):** `soundcraft-cli mcp --headless`, or
  `soundcraft-cli mcp --automation-read-root <dir> --automation-write-root <dir>`. Batch:
  `soundcraft-cli run --in <session>.scraft --cmd '<command>=<json>' --bounce out.wav`.
  `soundcraft-cli commands --json` lists every command.
- **Formats:** session file `.scraft`; reads WAV, AIFF, FLAC, MP3, AAC, Ogg Vorbis, Opus and
  MIDI; writes WAV (PCM or float) and FLAC, and Standard MIDI Files. It does **not** write OGG.
- **Our layout:** `assets/sounds/<group>/<name>.wav` for the sounds the game loads today, `.ogg` once it loads OGG
  (see `## FFmpeg`); sessions in `assets-src/sounds/<name>.scraft`. The block sounds
  (`assets/sounds/blocks/<material>_<event>_<n>.wav`) have no session: our script
  `scripts/make_block_sounds.py` synthesises them with numpy and scipy, and `soundcraft-cli convert`
  turns each take into the finished 16-bit WAV. Run it from the repository root:
  `python3 scripts/make_block_sounds.py [material ...]`. The designs of stone, planks and logs are in
  `scripts/solid_knocks.py`. The item sounds
  (`assets/sounds/items/<name>_<n>.wav`, the eating bite, a tool that breaks and an item
  picked up) come the same way from
  `python3 scripts/make_item_sounds.py`, the sounds of the eyes going under water and coming out
  (`assets/sounds/water/eyes_<under|out>_<n>.wav`) from
  `python3 scripts/make_water_sounds.py`, the sounds of a wooden door opening and closing
  (`assets/sounds/blocks/wooden_door_<open|close>_<n>.wav`) from
  `python3 scripts/make_door_sounds.py`, those of a chest
  (`assets/sounds/blocks/chest_<open|close>_<n>.wav`) from
  `python3 scripts/make_chest_sounds.py`, and those
  of creatures (`assets/sounds/creatures/<kind>_<event>_<n>.wav`) from
  `python3 scripts/make_creature_sounds.py [kind ...]`, for the birds when they are hurt or die from
  `python3 scripts/make_bird_sounds.py [bird ...]`. The calls of the birds are recordings of real
  birds: `python3 scripts/make_bird_calls.py [bird ...]` filters and levels the pieces of them in
  `assets-src/sounds/birds/` (FLAC, read with FFmpeg). What they all do to write a finished take as a
  file is in `scripts/export_sounds.py`.
- **Limits:** pre-alpha. Recordings we import MUST be made by us (or allowed licence, recorded).

## Music

The soundtrack is the main menu theme, `assets/music/menu.ogg`, and the tracks for play in the
world, the other files `assets/music/<track>.ogg` (`game-mechanics/SOUND.md`, Music). Our script
`assets-src/sounds/music/make_music.py` makes them:

```
python3 assets-src/sounds/music/make_music.py [--wav <folder>] [track ...]
```

- **Notes:** written in code by us, in `first_tracks.py` (menu, breeze, stillness) and
  `world_tracks.py` (the other seven). The script checks them against the chords and the ranges of
  the instruments and stops on a problem.
- **Tuning:** A = 444 Hz.
- **Instruments:** the General MIDI SoundFont FluidR3 (`FluidR3_GM.sf2` version 3.1, SHA-256
  `74594e8f4250680adf590507a306655a299935343583256f3b722c48a1bc1cb0`), MIT. Install it from the
  system's packages (`soundfont-fluid` on Arch Linux, `fluid-soundfont-gm` on Debian), or name the
  file in `$SOUNDFONT`. It is not in the repository. The music holds its sampled instruments, so its
  copyright and permission notice, `assets/music/FluidR3-MIT.txt`, MUST stay next to the tracks and
  go with every copy of them.
- **Sound:** FluidSynth (https://www.fluidsynth.org) plays each instrument alone, and FFmpeg mixes,
  levels and encodes. FluidSynth is LGPL-2.1-or-later, a tool we run, not a dependency, like FFmpeg.
- **The same again:** with FluidSynth 2.6.4 and FFmpeg 9.1 the script writes the committed files again, bit for
  bit. Other versions may differ in details nobody hears.
- **Loop:** what still rings at the end of the menu theme is laid over its start, so it repeats
  without a seam. The other tracks fade out.
- **In the game:** `src/sound/music/` picks the tracks and plays them. A track is decoded while it
  is heard (`src/assets/music.rs`), with the decoder of the engine's own audio library.

## FFmpeg

- **For:** encoding finished sounds and music as OGG Vorbis, which is far smaller than WAV. The
  compression is lossy, so WAV or the sound's script stays the source.
- **Website:** https://ffmpeg.org.
- **Licence:** LGPL-2.1-or-later, or GPL, depending on the build. FFmpeg is a tool we run, not a
  dependency, so `AGENTS.md` rule 22 does not apply to it, and the files it writes carry none of
  its licence.
- **Command:** `ffmpeg -i in.wav -c:a libvorbis -q:a 5 out.ogg`.
- **Not yet done:** the lookup reads sounds as WAV only. Sounds move to OGG in the change that teaches it to.
  The music is OGG already.

## Python packages for the sound scripts

The sound scripts need NumPy and SciPy. Install them into a `.venv` at the repository root, which
git ignores, and run the scripts with its Python:

```
python3 -m venv .venv
.venv/bin/pip install numpy scipy
.venv/bin/python3 scripts/make_block_sounds.py
```

## Blender

- **For:** modelling, UV-unwrapping, rigging and animating items and props; exporting GLB. The
  creatures are made by our own script (see `## Creature models`).
- **Website:** https://www.blender.org.
- **Licence:** GPL-2.0-or-later. That licence governs Blender's code, not what we make with it.
  The manual says: "The GPL only applies to the Blender application and not the artwork you
  create with it" (https://docs.blender.org/manual/en/latest/getting_started/about/license.html).
  So using Blender as an app and exporting GLB files is allowed, and exported models carry no
  Blender licence. Blender is a tool, not a dependency, so AGENTS.md rule 22 does not apply to it.
- **Rules for Blender:**
  - Agents MUST NOT read or copy Blender's source code into this repository or into specs.
  - Agents MUST NOT commit Blender add-ons, or add-on or script code taken from others, to this
    repository. Add-ons are GPL.
  - Our own scripts that `import bpy` to export models are ours and are licensed GPL-3.0, the
    repository licence (stated here; it changes only as `AGENTS.md` rule 24 says). They MAY be committed under `tools/blender/`, with a header
    that names the licence. Scripts or add-ons taken from others MUST NOT be committed.
  - `.blend` files SHOULD go in `assets-src/models/`, with packed images removed or recorded.
- **Agent interface:** Blender runs without a window: `blender -b <file>.blend --python
  <script>.py --python-exit-code 1 -- <script args>`. `-b`/`--background` runs without the UI;
  `-P`/`--python` runs a script file; `--python-exit-code` makes a Python error fail the run.
  The script exports with `bpy.ops.export_scene.gltf(filepath=…, export_format='GLB')`.
  Sources: https://docs.blender.org/manual/en/latest/advanced/command_line/arguments.html and
  https://docs.blender.org/api/current/bpy.ops.export_scene.html. No MCP server is part of
  Blender; third-party Blender MCP add-ons MUST NOT be used unless a change to this file, approved by the
  operator, allows them (`AGENTS.md` rule 24).
- **Our layout:** `assets/models/items/<item>.glb` (creatures: `## Creature models`); textures
  from TextureCraft go beside them or are embedded in the GLB, not both.
- **Limits:** argument order matters (they run in order); with `-b` the audio device is off.

## Fonts

- **Interface font:** Inter (SIL Open Font License 1.1), a proportional typeface, for all
  interface and in-game text, as the approved interface mockups use it
  (`specification/INTERFACE.md`). **Debug overlay font:** Liberation Mono (SIL Open Font
  License 1.1), a fixed-width typeface, for the debug overlay only. The files are
  `assets/fonts/inter/InterVariable.ttf`, one variable font with every weight, and
  `assets/fonts/liberation-mono/LiberationMono-Bold.ttf`, each with its `OFL.txt` beside it.
- **Ark Pixel Font** stays in the repository for now, but the game does not load it. What follows
  describes it.
- **Former recommendation:** Ark Pixel Font, 12 px, proportional, outline TTF or OTF, as the font for the
  interface and in-game text. It is one author's own design under one licence (OFL-1.1), drawn on a
  12 px grid, and covers Latin, most Greek and Cyrillic, kana and most common CJK ideographs.
  **Scope for now: English only.** The first release offers English, which Ark covers fully, so no
  fallback font is needed yet. The code SHOULD still look up fonts per language, so more languages
  can be added later. Korean waits for a cleaner pixel font: Fusion is not used (see below), and
  no Korean fallback is added until a language needs it. The Noto Sans fallbacks (OFL-1.1) are
  kept in mind for Greek, Cyrillic and Arabic, for when those languages are added.
- **Licence check:** each licence below was read from the font's own `OFL.txt` (or `ofl.md`) in
  its repository, or from the `OFL.txt` in the `google/fonts` repository, on 2026-12-09.

| Font (author) | Source | Files | Scripts covered | Not covered | Pixel grid | Last release |
| --- | --- | --- | --- | --- | --- | --- |
| Ark Pixel Font (TakWolf) | https://github.com/TakWolf/ark-pixel-font, licence `LICENSE-OFL` | TTF, OTF, WOFF/WOFF2, BDF, PCF, OTB | Latin incl. Extended-A; Greek 99/135, Cyrillic 153/256 of the block; kana; CJK 18,715 ideographs (12 px) | Hangul syllables, Arabic; rest of Greek/Cyrillic | 10 and 12 px; crisp at whole multiples (12, 24, 36 px) | 2026.11.10 |
| Fusion Pixel Font (TakWolf) | https://github.com/TakWolf/fusion-pixel-font, licence `LICENSE-OFL` | as Ark | Ark plus all 11,172 Hangul syllables and more CJK (38,213 chars at 12 px) | Arabic; rest of Greek/Cyrillic | 8, 10, 12 px; whole multiples | 2026.11.10 |
| Tiny5 (Stefan Schmidt) | https://github.com/Gissio/font_tiny5, licence `OFL.txt` | TTF (variable) | Latin, Vietnamese, Greek, Cyrillic, Armenian | CJK, Korean, Arabic | 5 px letters; crisp at 8 px steps | 2.007 (2026-10-30) |
| Pixelify Sans (Stefie Justprince) | https://github.com/googlefonts/Pixelify-Sans, licence `ofl/pixelifysans/OFL.txt` in `google/fonts` | TTF (variable weight) | Latin, Latin extended, Cyrillic | Greek, CJK, Korean, Arabic | pixel-style; exact grid not verified | updated in `google/fonts` 2026-12-02 |
| Press Start 2P (CodeMan38) | `ofl/pressstart2p` in https://github.com/google/fonts, licence `OFL.txt` | TTF | Latin, Latin extended, Greek, Cyrillic | CJK, Korean, Arabic | 8 px; crisp at 8, 16, 24 px | 2012 font; metadata 2026-03-25 |

- **Rejected for now:**
  - Press Start 2P: its own description says its glyphs are based on 1980s Namco arcade fonts.
    That conflicts with `AGENTS.md` rule 19 (no fonts copied from another product). It also has a
    Reserved Font Name.
  - Fusion Pixel Font: it is stitched from several fonts. Its Korean glyphs come from Galmuri,
    whose author says some glyphs are not his own work and that the font is inspired by the
    Nintendo DS font. Its 8 px Japanese glyphs come from Misaki, which has its own licence, not
    OFL-1.1. Fusion MUST NOT be used unless a change to this file, approved by the operator, allows it
    (`AGENTS.md` rule 24).
  - Galmuri (OFL-1.1, Korean and Japanese): for the same reason as Fusion.
- **Fallback font:** if the pixel font lacks a script of a language we add, the game needs a
  second font for that language. Noto Sans is OFL-1.1, verified from `OFL.txt` in
  https://github.com/notofonts/latin-greek-cyrillic (release NotoSans-v2.015, 2024-11-20). For
  Arabic, Noto Sans Arabic (https://github.com/notofonts/arabic, `OFL.txt`, OFL-1.1). For Korean,
  Noto Sans CJK (https://github.com/notofonts/noto-cjk, `Sans/LICENSE`, OFL-1.1). The fallback is
  not a pixel font, so it looks smoother than the pixel text.
- **Rules for fonts:**
  - A font's licence follows `AGENTS.md` rule 22, and its licence file and credit follow rule 21
    and `ATTRIBUTION.md` (How to add a credit).
  - A font we change MUST NOT keep a Reserved Font Name listed in its `OFL.txt`.
  - The game MUST load outline TTF or OTF files. WOFF, BDF, PCF and OTB are for other uses, and the
    `ms.bitmap.ttf` builds hold bitmaps only.
  - Pixel text SHOULD be drawn at a whole multiple of the font's grid size, with font smoothing
    off, so each font pixel is a whole number of screen pixels.
  - Texture packs MAY replace any built-in font. An asset-pack font follows the same licence rules.
- **Our layout:** `assets/fonts/<name>/<file>.ttf` or `.otf` with `OFL.txt` beside it, for example
  `assets/fonts/ark-pixel-12px/ark-pixel-12px-proportional-latin.otf` and
  `assets/fonts/ark-pixel-12px/OFL.txt`; fallbacks in `assets/fonts/noto-sans/`,
  `assets/fonts/noto-sans-arabic/`, `assets/fonts/noto-sans-cjk/`. Ark ships per-language builds
  (latin, zh-Hans, zh-Hant, ja, ko); pick the one for the language.
- **Not verified:** whether Ark's Greek and Cyrillic subsets cover every letter of a
  given language (check its `docs/info-12px-proportional.md` per language) is unchecked.

## Pixel-art editor

- **Recommendation:** people SHOULD use **Pixelorama** for 16 to 64 px textures and icons. It is
  made for pixel art, MIT-licensed, free, and has indexed colour, palettes, tile mode for seamless
  block faces, tilemaps and animation. Agents SHOULD use **PhotoCraft** (an ArtCraft app) through
  its headless MCP server or CLI, with the Pencil tool, Indexed Color mode and Nearest Neighbor
  resampling. Agents MAY also write small PNGs directly from code (art "generated in code", rule 21)
  and export people's Pixelorama files with Pixelorama's CLI.
- **Tool licences:** an editor is a tool, not a dependency, so `AGENTS.md` rule 22 does not apply
  to it. A tool's licence (including GPL) governs the tool's own code, not the images we make with
  it. Files that come with a tool (brushes, palettes, scripts, sample art) MUST NOT be committed
  unless their licence is allowed by rule 22 and recorded. Commercial products MUST NOT be used.

| Editor | Licence | Commercial? | Platforms | Pixel-art features | Export | Agent interface | Maturity |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Pixelorama | MIT (`LICENSE`) | No (free; also listed on Steam) | Windows, macOS, Linux, web | pixel-perfect lines, indexed mode, palettes, grids, tile mode, tilemap layers, animation, pixel-art scaling | PNG, sprite sheet, animated PNG, GIF, video | CLI: `--export`, `--spritesheet`, `--output`, `--scale`, `--frames`, `--split-layers`, `--json` (export only); GDScript extensions | v1.2.4 (2026-11-03), last commit 2026-12-09 |
| PhotoCraft (ArtCraft) | MIT OR Apache-2.0 | No | Windows, macOS, Linux, FreeBSD, web | Pencil, Indexed Color mode, Nearest Neighbor resample and export scaling, grid with snapping; no animation or tilemap | PNG (8/16 bit), GIF, indexed (palette) PNG, many more | `photocraft-cli run`, `batch`, `mcp` (headless) | v0.24.4 (2026-12-09), last commit 2026-12-09 |
| LibreSprite | GPL-2.0 (`LICENSE.txt`) | No | Windows, macOS, Linux, Android | layers, frames, onion skin, palettes, tiled mode, indexed colour | PNG, sprite sheet + JSON, GIF | `--batch`, `--save-as`, `--sheet`, `--scale`, `--script` (JavaScript) | v1.3 (2026-10-02), last commit 2026-11-21 |
| Piskel | Apache-2.0 (`LICENSE`) | No | web; desktop builds | frames, onion skin, palettes, pixel tools | PNG, sprite sheet, GIF | none found | last release v0.15.0 (2018-11-25), last commit 2026-11-29 |
| Krita | GPL-3.0 | No | Windows, macOS, Linux | pixel-art brushes, nearest-neighbour scaling, grid, animation; indexed mode not verified | PNG, sequences | `krita <file> --export --export-filename <out>` (Krita 5.3 manual); Python scripting | 6.0.x tags, last commit 2026-12-09 |
| GIMP | GPL-3.0 (`COPYING`) | No | Windows, macOS, Linux | Pencil, indexed mode, grid, interpolation None (from general knowledge, not verified) | PNG, indexed PNG | batch mode and Script-Fu/Python: not verified | 3.2.8 (2026-11-02) |
| Aseprite | proprietary EULA (`EULA.txt`) | **Yes, paid: excluded** | | | | | |
| TextureCraft, VectorCraft, MaterialCraft | MIT OR Apache-2.0 | No | | built for PBR painting, vectors and procedural maps; not pixel editors | | see their sections | |

- **Why these:** Pixelorama has every pixel-art feature we need and runs on all our platforms and in
  the browser, with no licence or price issue. PhotoCraft is the only candidate whose every command
  can be driven headless over MCP, and it is already in the ArtCraft family. LibreSprite is the
  runner-up for people and has a real batch CLI, but it is a fork of an old Aseprite. Piskel has had
  no release since 2018. Krita and GIMP work but are general painting tools.
- **Our layout:** Pixelorama projects in `assets-src/textures/<group>/<name>.pxo`;
  PhotoCraft projects as `.pcraft` in the same folders. Textures SHOULD be saved at their real size (16, 32 or
  64 px), PNG, 8 bit, sRGB; scaling up is the engine's job, with nearest-neighbour sampling.
- **Not verified:** none of the editors was installed or run. Whether Pixelorama's `--export`
  works without a display, how stable the `.pxo` format is, and whether Pixelorama's Steam listing
  is paid; whether PhotoCraft's Pencil paints without anti-aliasing at 16 px and how well its MCP
  tools suit pixel work; GIMP's batch mode; Krita 6's command-line options (the manual checked was
  for 5.3).

## Engine

The game is built with Bevy, in Rust. The Bevy version is pinned in `Cargo.toml` (`AGENTS.md` rule 25).

## Networking

The game and the server speak our own protocol, written down in `PROTOCOL.md`, over QUIC (the `quinn` crate, encrypted with the `ring` crate). `bevy_quinnet` is not used, for its licences and what it logs. The connection, joining and leaving are in `src/multiplayer/`. The messages, how they are written with the `postcard` crate and how they are checked when they are read are in `src/protocol/`. A world played alone runs in one process and opens no port. Playing alone, a host's game and a dedicated server share one path through the game's rules: using, hitting, clicking in slots and dropping check for themselves what a player can do (`src/player/denial.rs` says why not), for every player alike. The player whose own game has the world goes through these rules directly, in the frame they act in: that game keeps no second copy of the world and sends itself no messages, so nothing is slower than it has to be. For a guest the host only reads the wish from a message and answers it. What only a connection needs, such as a guest's click on a slot that has changed meanwhile, the host checks besides. The rules are one group of plugins, `RulesPlugins` in `src/rules.rs`, which needs no window, graphics chip, sound device, picture or sound; `tests/specs/rules_without_a_window.rs` runs them so. What belongs to one player is kept with that player, never once for the whole game, and the rules ask the input kept with each player, never a device; `tests/specs/two_players.rs` plays two in one world. Opening a world to the network adds connections to the world that is already played (`Host` in `src/multiplayer/host.rs`). A guest's game shows the land it is sent in the same world type as its own, but makes none and runs no rules in it (`SharedWorld` in `src/app_state.rs`). It moves its own player at once and is put right by the host. What else the player does it only asks for (`src/multiplayer/asks.rs`); the host does it by the rules of its own player (`src/multiplayer/deeds.rs`) and tells what came of it. Other players are entities with a `Body` in both, so they are drawn the same way. Delay, loss and reordering are tested on their own, as the in-memory carrier has none. The dedicated server is the program `wanderlands-server` (`src/bin/server.rs`, `src/server/`): the same library and the same host, without a window and without a player of its own. While nobody is on it, its world stands still (`SharedWorld::Empty`). Its settings are in `server.toml` in the data folder, in TOML so that they can have comments; `src/server/starting.rs` holds what a first start writes, from which every starting value comes. The `toml_edit` crate replaces a password there by its hash (PBKDF2 with SHA-256, 600,000 rounds, from the `ring` crate) and leaves the rest as it is. Its owner's orders are typed into the program (`src/server/console.rs`), and banned usernames are kept in `banned_players.json`. A password is checked beside the game's thread, as that takes longer than a tick. Open worlds are found on the local network by DNS-SD over multicast DNS (the `mdns-sd` crate, `src/multiplayer/discovery.rs`). Signing in to a server (`PROTOCOL.md`, Sign-in) works with any service that speaks OpenID Connect, such as Google, Keycloak or Authentik. The owner of the server enters it in the settings; the project registers no app anywhere. The server, not the game, is the client of the service (`src/multiplayer/sign_in/`). The `openidconnect` crate makes the requests and checks the tokens, and no code of ours does. The `ureq` crate carries them, with `rustls`, `ring` and the certificates the system trusts (`rustls-native-certs`), as the lists of certificates that come as crates have a licence rule 22 does not allow. What the service is asked is asked beside the game's thread. The accounts are in `accounts.json` in the data folder of the server; a character is kept in the world under the first username of its account, so a save has the same form with and without sign-in.

## Asset lookup

The lookup is in `src/assets/`: code asks for every asset by its logical name, `namespace:kind/name` (for example `wanderlands:block/grass_block`, `wanderlands:sound/block/stone_step_1`, `wanderlands:font/latin`), never by file. Only the lookup's tables of built-in assets (textures, fonts, models, sounds, music) name files in `assets/`, so a new asset file gets a line there; `tests/no_built_in_asset_paths.rs` enforces this. A broken asset is reported by name and the next source is asked; a missing one never crashes (placeholder texture, silent sound, music track passed over, the engine's built-in font kept), and logs a warning that names it. The interface font takes the place of the engine's built-in font; a font of another script is accepted. Text gets its look from `interface_text`. Font files need their licence and attribution (`TOOLS.md`, Fonts; `tests/fonts_ship_with_their_licence.rs`). What counts as a broken sound or font is in the doc comments of `src/assets/` and `src/text/`.

## Game tick and movement

The code is in `src/player/`. The game tick (`game-mechanics/BREAKING-TIMES.md`, Time) runs on Bevy's `FixedUpdate`, independent of the frame rate; the camera is drawn between the last two ticks; the mouse turns the view every frame, outside the tick (platform details: `src/player/view.rs`). A tick MUST use only `f32` operations IEEE 754 defines to the bit (add, subtract, multiply, divide, square root, rounding, comparison, `next_up`, `next_down`) and sine and cosine from `bevy::math::ops` (made identical on every target by Bevy's `libm` feature). Never use the standard library's `sin`, `cos`, `powf` or other transcendental `f32` methods in a tick. A test replays a fixed input and compares the final position to the bit.

## Scripting

A spike (issue 777), not yet a mod API. Scripts are Luau, run through the `mlua` crate (Luau,
vendored). Luau was chosen because scripts are untrusted input (AGENTS.md rule 35): it has a
built-in sandbox and an interrupt hook that stops a script that never ends.

- Luau accepts Lua 5.1 syntax but is not exactly Lua 5.1; it adds types and some functions and
  drops others (no `io`, `os` or `debug` in the sandbox).
- Building it needs a C++17 compiler (Linux: `gcc-c++` or `g++`; Windows: MSVC; macOS: Xcode tools).
- Each script has its own Lua state, a sandbox, a work budget and a memory limit. The budget and
  the limit are first guesses; no spec sets them yet (`src/scripting/`). A script that runs too
  long or asks for too much memory is stopped, and the error names the script. One call of a library
  function is one step, but a search in a text counts by the length of both texts and a sort by its
  comparisons (`src/scripting/measured.rs`). The top level of a script may also run for 2 seconds at
  most, and `loadstring` takes 256 KiB. What is left: a script of 256 KiB that joins or compares
  very long texts again and again without a loop or a call can still take minutes.
- A script gives the same result every time and on every computer (`src/scripting/steady.rs`).
  `math.random`, `math.randomseed`, `math.noise`, `math.lerp`, `math.map`, `collectgarbage`,
  `gcinfo` and `require` are not available, and using one is an error that names it. Sine,
  logarithm, power and the like come from the `libm` crate, not from the system. The sign `^` is
  refused before the script runs, with its line: use `math.pow` or multiply. The text of a table or
  a function is its type, not its address. One thing is left to the author of a script: `pairs` has
  no fixed order for a table whose keys are tables or functions.
- A script is source text; compiled scripts are refused.
- Player movement and the game tick stay in Rust. Scripts never touch them.

**Definition scripts.** A script calls `item{...}`, `block{...}`, `stone{...}`, `creature{...}`,
`recipe{...}`, `furnace{...}` and, in the base game only, `vein{...}`, which only record what it
defines. All items of the base game (name, picture, food, fuel, tool, damage), its tool materials,
the block table (dirt, grass block, tilled dirt, sand, gravel, workbench), the stone family, all
creature kinds (health, sizes, speeds, attacks, drops, sounds, gaits), the ore veins and pockets of
world generation, and all crafting and furnace recipes are scripts in `data/scripts/core/`, built into the program
(`src/assets/built_in.rs`); those files use every format and are the reference for it. Other block
kinds (wood, leaves, the furnace and so on) keep their shape and behaviour in Rust; what every block
says (its sound, light, whether it burns and whether it survives a blast, how hard it is to break,
which tools it takes, what it gives by which chances and states, and whether those joined to it come
down with it, as a tree does) is in the scripts for them too, with `properties{...}`. So is where it
can be: whether the player can place it, what it stands on and whether it breaks with that, whether
another block, a tree, water or a falling block takes its place, the space kept free over it, whether
it is solid, and whether light and sight pass it and how much light that takes. This is only data:
light, collision and drawing read it for every block, on many threads, and never call a script. The
game finds out what stands where (`src/blocks/place.rs`) and holds what depends on a shape: how high a
solid block is, which way a placed one faces, and how doors, beds, chests, stairs and fences fill
their places and join. How long a block
of some hardness takes to break, also for a player off the ground or under water, is the function
`break_time` in `breaking.lua`, which has the pause after a block too; the game asks it once
for every case when the scripts are loaded and keeps the answers with the definitions, so breaking a
block calls no script. In the same way it asks `meets` in `falling.lua` once for every kind of block
what a falling block does there: whether it falls through and leaves or crushes the block, breaks or
lands. So blocks that fall call no script either; which ones fall, and how fast, are `falls` in
`blocks.lua` and the engine's gravity. How furnaces work is asked in the same way, in `smelting.lua`:
`rules` says once how long smelting takes, what a player can put into each slot and whether a new
input starts over, and `work` says for every case (whether it burns, has something to smelt, room for
the output and fuel) what a furnace does in a tick: whether it lights fuel, burns down and smelts on.
However many furnaces there are, they call no script while they work; the engine counts their ticks
and moves their items.
How water and lava spread is asked in the same way, in `fluids.lua`: `pace` says how
many ticks they take from one block to the next, `enters` what happens to each kind of block in their
way, `goes` whether they go down or to the sides, `level_beside`, `level_fed` and `turns_still` which
level they have, that is how far they come, when they dry up and when water turns still, and
`lava_becomes` and `water_under_lava_becomes` which block they make when they meet. The engine keeps
which places are due, finds out what is around each and changes the blocks (`src/fluids/`). It calls
no script for that: a large flood updates thousands of places in one tick, and one call for each would
make that tick about twice as long. The random bits of a drop come from the place and the time, in Rust.
How damage hurts is asked in the same way, in `hits.lua`: `rules` says what the bare hand takes,
how far a hit pushes and how high a player hit by another hops, and `hit` says for every case (where
the damage comes from, who takes it, the game mode, whether they are still protected, sleep or have
just returned after death) whether it hurts, for how long it protects from more and whether it pushes
and makes the target hop. So hurting many at once, as a blast does, calls no script for that rule.
`rules` in `striking.lua` says how far a creature reaches and when its hit lands, and `begins` in which cases one begins a strike. The engine keeps the health, finds the way of a push (straight away from what hit) and stops
it at blocks. How creatures vanish is asked in the same way, in `vanishing.lua`: `lives_on` which
natures can be on which difficulty, `near_return` how near to a returning player they vanish,
`vanishes` by which chance one far away or left alone does, `fades` at which light of the sky, where
and whether wet one fades, and `rules` the distances and times. The engine finds out what is around
each creature and counts the ticks. When creatures call and chitter by themselves is asked in
`calling.lua`, for every case of flying, sitting, hunting and dying; how often is in the kind, and the
engine draws. The sounds of being hurt, dying, striking, shooting and laughing are told by the engine
when that happens.
Two more scripts are asked once for numbers alone. `rules` in `daylight.lua` says how long a day is, at
which time a new world starts, when it gets dark and for how long, and how bright the open sky is by
night. The light falls and rises evenly in between, which stays in Rust, as the light level is looked
up on many threads and the picture follows it in every frame. `rules` in `carrying.lua` says how many
items a slot holds, how near a player picks something up, and after how long an item or an arrow on
the ground disappears. Without `daylight.lua` it is always day; without `carrying.lua` nothing is
picked up and nothing disappears.
What a creature does follows from
its definition and the scripts below, never from which kind it is. Only the base game uses `properties`, `tool_material` and `vein`:
a mod says what `properties` says in its own `block` and `stone`, its tools are of the materials
there are, its creatures appear and vanish by the base game's rules, and it changes nothing world generation
makes. Where the veins lie is worked out in Rust, from the seed.

**Behaviour scripts.** A behaviour script defines global functions that the game calls during play,
each call within a work budget of its own. They are in `data/scripts/core/`. In `murkling.lua`,
`leap` says whether a murkling leaps, how high and how far up or down. The engine calls it only for
a murkling that could leap, and does what needs the blocks: it finds out whether the way is clear,
and moves the body. In `striking.lua`, `goes_on` says for a creature
in the middle of a strike whether the hit lands now or it may strike again. In `shooting.lua`, `shoot` says when an archer draws, shoots
and lowers its bow. In `blast.lua`, `heeds`, `laughs` and `laughs_on` say when a cackler laughs, calms
down and explodes; `takes`, asked for each place at the first blast of a kind, which blocks go and
which of them leave something; and `hurts` how much a blast takes from someone and how far it pushes
them by how near they are. The engine asks only about creatures that hunt, fight or are in the middle
of an attack. It finds out who is in reach, aims and flies arrows, counts the ticks and takes the
blocks away (`src/creatures/`). When one of these scripts fails, that attack ends and none begins
again. In `fire.lua`, `lights` says where the lighter starts a fire, `lava_wait` how
long lava waits until it tries next to start fires and `lava_lights` whether a place just above it
that touches a flammable block catches fire then; `wait` says how long a fire waits until its next try
and `burns` whether it burns at all then; `try` says how old it is from then on, or that it goes out;
`reaches`, `catches` and `burns_down` say how far it spreads, which places catch fire and which blocks
burn down. The engine finds out what is around the fire and the lava, changes the blocks, and gives
the random numbers, drawn from the seed of the world. In `appearing.lua`,
`new_land` says which creatures appear in a chunk that is made for the first time, `new_group` whether
and where a new group comes near a player, and `hostile` whether and where a hostile creature comes
that is due for a player; `rules` and `hostile_most` say, once, how often it is asked, how many hostile
creatures can be around a player and by which chance one falls due, and `carries_hostile` on which
solid blocks they appear. Its `land` draws, tells of the land, the blocks, the light, the players
and the creatures there, and finds room for a body; the script explains it. The engine keeps which
chunks had their creatures. In `birds.lua`, `rules` says once on which block birds sit, how near a
player drives them off, how fast they fly, how many there are around a player, and at which times of
the day those of the day and those of the night come and leave. `day_bird`, `owl_in` and `owl` say
which bird comes for a player and where, `sits` how long a bird sits, `moves_on` what it does when it
sat for that long, is driven off or finds no seat (it flies to another seat, sits on or leaves),
`leaves_in` when it leaves at the end of its time and `leaves_to` in which direction. The engine asks
only when one of these has to be decided, so a bird that sits or flies calls no script. It counts the
ticks, looks for seats and for free ways to them, and moves the birds (`src/creatures/birds.rs`). In
`burning.lua`, `tick`
says how much fire, lava and burning hurt someone in a tick and how long they burn on. The engine
asks it only for the player and creatures who touch fire or lava or burn, and takes the health by
the damage rule. In `air.lua`, `breathe` says how much air a tick under water or out of it leaves the
player or a creature of the land and how much drowning hurts, and `dies_out_of_water` whether a
creature of the water dies out of it. In `sleeping.lua`, `can_sleep` says who can sleep in a bed,
`passes` when the night passes and `night` how long that takes and when the players wake; the engine
finds the hostile creature nearest to the bed and moves the time of day (`src/player/sleeping.rs`). In `creature_life.lua`, `heal` says how many health points a
hurt creature gets back, and `leaves` which items a dead one leaves; the engine gives it the drops
of the creature's kind and a function for random numbers. In `hunger.lua`, `work` says how much
exhaustion each thing a player does costs, `exhaust` what a tick leaves of the bar, saturation and
exhaustion, `starve` and `heal` how much health a tick with an empty bar takes and a tick of healing
gives, `eating_lasts` how long eating takes and who can start it, `eat` what a food gives, and
`difficulty_set` what setting the world to another difficulty does to the bar. In
`poisoning.lua`, `ate` says whether a meal poisons and for how long, and `tick` how much that hurts.
In `falls.lua`, `fall` says how much a fall hurts the player or a creature, `fall_in_lava` what a
tick in lava leaves of a fall, `block_lands` how much a block hurts the player it lands on, and
`buried` how much being inside it does. In `returning.lua`, `dies` says whether a player who dies
drops what they carry, `returns_at` whether they return at their bed, `good_place` what makes a place
near the world's original spawn point good to return at, `has` what health, food and air a player who
returned has, and `safe` for how long nothing hurts them. The engine finds the place, as that looks at
thousands of blocks. The level of hunger at which running ends stays a number in Rust, as movement reads it. In
`using.lua`, `use_block` says what a click does on a block
that can be used, such as a door or a bed, `use_item` what the item in hand does on a block besides being placed
(tilling, planting, piling up snow, bonemeal, buckets), and `tread` what falling onto a block or
running across it does to it. `use_item` gets a table with what the engine knows of the player, the
item, the block and the places above and beside it, with functions for what takes long to find out,
and gives back a table of wishes (put a block, set its states, take it away, grow a tree, use the item
up, wear it, turn it into another); the engine checks them and carries them out
(`src/player/item_use.rs`). Its wishes and what it is told are explained in the script. A new use of
an item is a new case there. A script is told about one player at a time and never which one: it MUST
NOT keep anything about a player from one call to the next.

A behaviour script that fails is reported and not called again in that world; every script starts
anew when the player leaves a world (`init_script`, `src/scripting/each_world.rs`). A script called in a
game tick uses only basic operations, as the tick does. Mods have no behaviour scripts yet.

**World generation.** The numbers and tables of new land are in five scripts, besides the veins in
`ores.lua`: `land.lua` (which biome lies where, how high the land is and what its surface is made of),
`waters.lua` (rivers, lakes and oases), `caves.lua` (caves, ravines and their openings), `plants.lua`
(grass and flowers in each biome) and `trees.lua` (the shapes of trees, their crowns, and which
trees grow in each biome and how densely). Each has a function `rules` that gives them all; `crown` in
`trees.lua` gives the layers of leaves of a crown for each shape and height of trunk. The game asks
once, when it loads the base game's scripts, checks every number and keeps the answers
(`src/scripting/world_rules/`). Land is made on many threads, a chunk in one or two milliseconds with
hundreds of thousands of looks at these numbers, so no script is called then. The methods stay in Rust
(`src/worldgen/`): noise, the way of rivers, finding places for lakes, carving, how far trees stand
apart and the uneven outline of a crown. When one of these scripts fails, new land lacks what it is
about; without `land.lua` it is flat grass. Mods do not change world generation.

**Blocks over time.** One kind of behaviour script says how a kind of block changes by itself;
`crops.lua`, `tilled_dirt.lua` and `leaf_decay.lua` in `data/scripts/core/` are the examples, and
`src/scripting/block_changes.rs` is what each new one is built on. The script is not asked in every
tick. It gives a wait, the game counts it, and the script is asked again when it is over. Leaves have
no wait: `decays` gives once what holds them and by which chance they decay in a tick, the game
draws, and the script is asked about those that are hit.

- `wait(block)` gives the ticks the block waits, at least 1, or nil for one that waits for nothing.
  It is asked when a block starts to wait and again when what the wait depends on changes.
- `becomes(block)` gives what becomes of the block now: `{ set = { ... } }` for the states it gets,
  where a state it does not name stays; `{ take = true }` for one that goes and leaves air, with
  `gives = "right_tool"` if it leaves what the right tool gets of it; or nil for one that stays as
  it is. Crops and tilled dirt can only `set`, leaves can only be taken.
- `block:id(x, y, z)` gives the id of the block that far away, nil for none, and
  `block:state(name, x, y, z)` one of its states: a number for a state that `blocks.lua` declares as
  one, otherwise text, nil where it has none. Without `x, y, z` they tell of the block itself. All
  blocks are as they were before any of those asked about in the same tick changed.
- `block:draw(count)` gives a random whole number from 0 up to, but not including, `count`: another
  one at each call and each tick. `block:own_draw(count)` always gives the same one for a place. Both
  follow from the world's seed, the place and the name of the script's stream, `draw` from the tick
  too, never from a thread or from the order of the blocks.
- What the engine alone knows comes as a second table, such as the times water has lain near tilled
  dirt. What must hold in every tick for the wait to go on, such as the light a crop needs
  (`grows_where`) and how far away water counts (`water_within`), is a rule the script gives once;
  the engine checks it.
- Limits are counted in steps, as for creatures: 20,000 for one block and 200,000 for all that are
  asked about at once. Blocks left over are asked about in the next tick; their wait counts on. No
  spec sets these numbers yet.
- A script MUST NOT keep anything about a block from one call to the next. Once it failed, its blocks
  stay as they are.

The engine counts, finds the light and the water (and keeps what it found until a block near changes),
changes the blocks and saves the waits.

**Creature behaviours.** One kind of behaviour script says what creatures do. It calls
`behaviour(name, { is_for = function(kind) ... end, before_move = function(me) ... end })` while it
loads; `fighting_back.lua`, `hunting.lua`, `wolves.lua`, `fleeing.lua` and `wandering.lua` in
`data/scripts/core/` are the examples. `is_for` says once for each kind whether the behaviour is for
it; without it, it is for all. In every tick, after the players moved and before the
creatures do, the game calls `before_move` for each creature (`src/scripting/creature_behaviours.rs`,
`src/creatures/minds.rs`). It returns true if it keeps the creature busy; then the less important
behaviours are not asked and forget what they remembered. The most important script is loaded first
(`CREATURE_SCRIPTS` in `src/assets/built_in.rs`). Scripts only decide.
The game finds ways, moves bodies and looks at blocks. The kinds that hunt are asked first, then
they shoot and laugh, and then all others are asked, so that a tamed wolf joins in at once.

- `me` tells how the creature is: `x`, `y`, `z`; `moved_x`, `moved_z` (its last tick); `home_x`,
  `home_z`; `kind` (`id`, `swims`, `wanders`, `area`, `flees`, `strikes`, `shoots`, `hunts` with `speed` and
  `sees`, `defends` with `speed`, `lets_go`, `angry` and `unreached`); `way` (`"going"`, `"arrived"`,
  `"none"` for no way there, or nil without a goal); `tamed`; `yaw`, the way it looks; `hurt_x`,
  `hurt_y`, `hurt_z`, where an attack came from that hurt it since the last tick, or nil; `hit_x`,
  `hit_y`, `hit_z`, where the player stood who hit it, and `hit_by`, that player's `id`; `attacker`, the number of the creature that
  attacked it; `sits`; `laughing`, before its blast; and for a tamed one `foes`, the numbers of the
  creatures that its player hit or that attacked its player since the last tick, or nil.
- `me.memory` is a table for whatever the behaviour remembers of this creature. It is not saved.
- Draws: `me:whole(least, most)`, `me:number(least, most)`. They follow from the world's creature
  seed, the creature's number, the tick and the behaviour's name.
- Questions: `me:place_to_stand(x, y, z)` gives a place near there, or nil. `me:players()` is a list
  of tables with `x`, `y`, `z`, `dead`, `creative` and `id`, a number by which to know that player again; `me:owner()` the one a tamed creature belongs
  to; `me:creature(number)` a table with `x`, `y`, `z` and `tamed`, or nil if that one is dead, gone
  or not loaded. These tables hold for this tick only. `me:sees(player, farthest)` says whether it
  sees them, `me:reaches(creature)` whether it can strike that one from where it stands, and
  `me:ground_below(x, y, z)` gives the place on the ground there.
- Wishes: `me:go(x, y, z, speed, within)` (a new goal, to which it looks for a way anew), `me:stop()`, `me:stand_at_ease()` (it may feed and look
  about in this tick). A creature that no behaviour keeps busy stands.
- Whom it is after has to be said in every tick; one that says nothing is after nobody.
  `me:hunt(player, speed, shoots)` goes for a player it sees, up walls too if its kind climbs, and
  `me:fight(player_or_creature, speed, shoots)` for any foe; both face it, look for a line of flight
  if it `shoots`, and give the place on the ground where it is. `me:search()` hunts without seeing
  the player; then `me:turn(by)` turns it if it stands and `me:face(x, z)` even if it walks.
  `me:hold()` leaves whom it is after as it was. How it strikes, shoots, leaps and explodes once it is
  near enough is decided in the behaviour scripts above.
- The creatures are shared out by number over eight parts, each with its own Lua state, which run on
  as many threads as there are. The number of threads never changes the result. So a script MUST NOT
  keep anything about creatures outside `me.memory`: another creature may be in another part.
- Limits are counted in steps (function calls and loop passes; a place to stand counts 200; `sees`,
  `reaches`, `ground_below`, `hunt` and `fight` count 100 each), never in time: 20,000 for one call,
  and in a tick 50,000 for the creatures of a part that hunt and as many for its others. Creatures
  left over keep their goal and whom they are after, and are asked first in the next tick. No spec sets these numbers yet.
- A behaviour that fails or does too much is off for all creatures until the player enters a world
  again. The player reads it once.

**Mods.** Every `.lua` file in the `mods` folder of the data folder is loaded when a world opens
and adds items, blocks, creatures and recipes (crafting and furnace) to the base game's, for that
world only: when the player leaves it, the base game's alone are there (`src/mods/`). A new world
uses those in the folder, at most 64 (`game-mechanics/PACKS.md`), and its save lists them (`packs` in
the metadata: each one's id and version, which is its digest until packs have a format). From then on
it uses the mods it lists and no others; a save without a list is treated as a new world. A mod that
is missing stays listed. The menu asks before it opens a world whose mods are missing or changed. A
guest's game uses the mods the server names, if it has them all (`PROTOCOL.md`, Packs and scripts).
One program plays one world at a time, so the content of the open world is asked for in one place
(`content::active`), and changes only while no world is open.
`examples/mods/ruby.lua` is an example. A mod cannot use the namespace `wanderlands`, cannot
define an id that exists and can use only items that exist. A recipe may replace a base game
recipe by naming its id (`replaces`); two recipes that would match the same grid, or two furnace
recipes that take the same input, are otherwise a load error that names both, and neither is
used. A mod that fails is reported by its file name and left out. Loading scripts from packs stays
deferred.

## Packs

The goals are in `specification/PACKS.md`. Not built yet, except that loose scripts in the `mods` folder add content (Scripting, Mods). Packs replace that folder.

- A pack is a folder, or a `.zip` of it, in `packs/` of the data folder. Its manifest is `pack.toml`: `id`, `version` (semantic), `name`, `author`, `licence` (SPDX id), `kind` (`asset` or `feature`), `rules` (the version of the pack rules), `needs` (ids with lowest versions) and `changes` (the base game rules it changes).
- Assets are under `assets/`, at a path made from the logical name (Asset lookup): `assets/<namespace>/<kind>/<name>.<extension>`. Scripts are under `scripts/`: definition scripts and behaviour scripts, as in `data/scripts/core/`.
- Pictures are PNG, sounds WAV or Ogg Vorbis, models glTF binary (`.glb`), fonts TrueType or OpenType, names and texts in the translation files' format.
- A path in an archive that is absolute or leaves the pack makes the whole pack invalid. Sizes are checked while unpacking, not after.

## Not allowed

- Assets from other games MUST NOT be used, traced, sampled, re-coloured or used as a base. This
  includes the reference game and Meowlands (Meowlands assets MUST NOT be used in any form, rule 17).
- Commercial products MUST NOT be used in the asset pipeline, whether as a tool or to make assets.
  LoopCraft and Aseprite are excluded.
- Stock art, sound or music MUST NOT be used unless its licence is allowed by `AGENTS.md` rule 22,
  with a licence file and an `ATTRIBUTION.md` line in the same change. "Free to
  download", "royalty free" and CC-BY-SA/NC/ND are not enough.
- Third-party Blender add-ons and other GPL, LGPL or AGPL files taken from others MUST NOT be
  committed to the repository. The repository's own GPL-3.0 files are allowed (the repository licence; it changes only as
  `AGENTS.md` rule 24 says).
- Assets MUST NOT be made by opening, reading, extracting or copying reference-game files
  (textures, models, sounds, palettes, atlases), nor by tracing screenshots or video frames.
- Presets, brushes, sample materials and fonts bundled with a tool MAY be used only after checking
  the tool's `ATTRIBUTION.md`; the source is then recorded in ours.
- AI-generated assets from outside services are not covered by this guide; ask the operator.

## Verified / not verified

- **Verified** (from repository files and GitHub metadata, 2026-12-09): licences of all ArtCraft
  apps (MIT OR Apache-2.0), latest releases and last commits, the CLI and MCP commands and the
  formats as their READMEs and docs describe them; Blender's command-line flags, the glTF export
  operator and the GPL note, from the Blender manual and API docs.
- **Not verified:** of the ArtCraft apps and Blender, only FigCraft (see `## Main menu scenes`) was installed or run. Whether each CLI and headless MCP
  server works as documented, export quality at 16 or 32 px, the exact
  `export_format` value list in Blender, and the Blender Foundation's exact position on scripts
  that use `bpy` (blender.org's licence page could not be fetched) are unchecked.

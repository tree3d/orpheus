# Orpheus

[![Version](https://img.shields.io/github/v/release/tree3d/orpheus?label=version&color=e9b03c)](https://github.com/tree3d/orpheus/releases/latest)
[![Tests](https://github.com/tree3d/orpheus/actions/workflows/check.yml/badge.svg)](https://github.com/tree3d/orpheus/actions/workflows/check.yml)
[![Licence: MIT](https://img.shields.io/badge/licence-MIT-1e3a8a)](LICENSE)

**Make instrumental tunes and learn to play them**, on octave mandolin, classical guitar, mandolin or ukulele.
It runs on your own computer, and it's free.

![A Roman mosaic of Orpheus playing his lyre to the animals, above a row of tunes](docs/home.webp)

Every tune has an animal. Each bar you can play cleanly lays more of its mosaic, until the whole animal is there.

- **Two levels.** Play the melody alone, or with a bass and easy chords under it, worked out for your instrument. The AI recordings can have them too.
- **Compose.** Sketch four new tunes at a time in a folk, baroque or opera style (no AI needed), describe one to an AI, paste ABC, or start with empty bars.
- **Loud and quiet.** Opera sketches go from whispered suspense, with silences, to dramatic climaxes. You hear it, and see it in the score.
- **Practise.** Every note shows its string, fret and finger. Slow down, loop, count in, and mute any part.
- **Play along.** Have a band recorded for a tune, from a folk session to a film score, and play the melody over it at any tempo.
- **Be heard.** Play into the microphone, and Orpheus marks the notes it didn't hear.
- **Climb.** Each clean pass raises the tempo, up to full speed.
- **Rework.** Edit notes, transpose, simplify, ornament, harmonise, or turn a straight tune into a lilting one.
- **Take away.** PDF, MIDI, ABC and LilyPond files.

![Practising The Kesh: coloured tiles on four strings, with keys for tempo, loop and volume](docs/practice.webp)

## Get it

**On Windows 10 or 11:** download the newest `Orpheus-…-windows.zip` from [Releases](../../releases), unpack it, and
double-click `Orpheus.exe`. It opens in your browser. Nothing has to be installed.

The first time, Windows may say it protected your PC, because Orpheus isn't signed by a registered company. Press
**More info**, then **Run anyway**. If you'd rather not, build it yourself as described below.

Your tunes are kept as plain files in `%LOCALAPPDATA%\Orpheus\data`, so a new version can simply replace the old one.
Nothing leaves your computer: there are no accounts, no tracking and no ads.

The AI part is optional and needs a strong NVIDIA graphics card. Double-click **Install AI music** to add it, and see
[what your computer needs](#what-your-computer-needs) first.

| | |
|---|---|
| ![Four sketched jigs to choose from](docs/compose.webp) | ![Editing the notes of Greensleeves on a grid](docs/workshop.webp) |

## Build it yourself

You need [Rust](https://rustup.rs) 1.88 or newer and [Node](https://nodejs.org) 22 or newer.

```sh
cd web
npm install
npm run build
cd ../server
cargo run --release
```

Then open http://127.0.0.1:5758. Only your own computer can reach it. Built like this, it keeps your tunes in `data` in
this folder. It should also work on macOS and Linux, but has only been tried on Windows.

To work on the code, keep `cargo run` going in `server` and run `npm run dev` in `web`, which serves
http://localhost:5757 and reloads as you type.

[LilyPond](https://lilypond.org) is an optional extra: with it, "Print" becomes "Save PDF". Put it on your `PATH`, or
set `ORPHEUS_LILYPOND` to the program.

## AI tunes and recordings (YuE2)

**You only need a GPU for this part.** Sketches, practice, playback, listening, editing and exports run on any ordinary
computer. YuE2 runs entirely on your own machine, with no account or cloud service.

### What your computer needs

| | Minimum | Recommended |
|---|---|---|
| Graphics card | NVIDIA with 12 GB of memory, RTX 30 series or newer | NVIDIA with 24 GB, which is what YuE2's authors ask for |
| NVIDIA driver | 580 or newer | The latest |
| System memory | 16 GB | 32 GB |
| Free disk space | 13 GB | 13 GB, on an SSD |
| System | Windows 11 or Linux, 64-bit | |
| Python | 3.12 | |

- **How the minimum was found.** On an RTX 5090 limited to what a 12 GB card can offer, a four-minute tune recorded
  with a peak of 10 GB. A 10 GB limit was enough for a 40-second tune but not for the long one, and 8 GB was too little
  for either. No real card of those sizes has been tried yet.
- **Speed.** At those limits, the RTX 5090 took about 25 seconds for the 40-second tune and two and a half minutes for
  the four-minute one. Slower cards take longer.
- **Not tested.** Orpheus has only run YuE2 on Windows 11 with an RTX 5090. Linux is what YuE2's authors use. RTX 20
  cards may work. AMD, Intel and Apple GPUs don't work with this setup.
- **Backgrounds.** "Play along with" in the practice room records a band that follows the tune's chords and leaves out the
  melody. Orpheus finds the beat in it and puts it on the practice clock, so it keeps up with loops and slower tempos.
- **Plucked, not bowed.** YuE2 likes to bring in a cello or fiddle. Orpheus gives it the tune the way a solo player would
  play it, picking the chord under long notes, and has a part that still sounds bowed played again. That can take
  several minutes for a long tune. The tune itself doesn't change.
- YuE2 leaves the GPU five minutes after its last job. Until then it keeps the model ready.

### Install it

With the Windows download, double-click **Install AI music**. It asks first, and says what is missing if it can't.

If you built Orpheus yourself, run this in its folder on Windows:

```sh
python -m venv yue2/.venv
yue2/.venv/Scripts/python -m pip install -r yue2/requirements.txt
yue2/.venv/Scripts/python yue2/worker.py download
```

On Linux, write `bin` instead of `Scripts`. The last two steps download about 2 GB and 7.8 GB. Orpheus finds YuE2 by
itself the next time you open a page.

YuE2 is licensed for **non-commercial use only** (CC BY-NC 4.0).

### Settings

| Variable | Default |
|---|---|
| `ORPHEUS_PORT` | `5758` |
| `ORPHEUS_DATA` | `%LOCALAPPDATA%\Orpheus\data`, or `data` in this folder if you built it yourself |
| `ORPHEUS_WEB` | `pages` beside the program, or `web/.output/public` |
| `ORPHEUS_LILYPOND` | `lilypond` on your `PATH` |
| `ORPHEUS_YUE2_PYTHON` | the Python in `%LOCALAPPDATA%\Orpheus\yue2\.venv`, or in `yue2/.venv` |
| `ORPHEUS_YUE2_MODELS` | `%LOCALAPPDATA%\Orpheus\yue2\models`, or `yue2/models` |
| `ORPHEUS_YUE2_MEMORY` | the GPU memory that is free when YuE2 starts, in GB, at most 24. Set it lower to leave more for other programs |

## How it fits together

One list of notes, with exact fractions for time, is the only source of truth. The score, tab, fingering, sound, MIDI
and ABC are all worked out from it, so they always agree.

```text
web/       Nuxt app: pages, player, microphone listening
server/    Rust: everything musical, storage, and running YuE2
  instruments/   one file per instrument: tuning, reach, sound
  starters/      the tunes a new library begins with
yue2/      the small Python script that calls YuE2, which only exists as a Python package
tools/     how the pictures were made, and how the download is built
data/      your tunes, recordings and progress, as plain files (not in git)
```

`CHECKLIST.md` records what is done, what isn't, and why things are the way they are.

## Tests

```sh
cd server && cargo test && cargo clippy --all-targets
cd web && npm test && npm run typecheck
```

To build the Windows download, run `powershell -File tools/release/package.ps1`. Pushing a tag such as `v0.1.0` does the
same on GitHub and drafts a release.

## Helping

Bug reports, ideas and pull requests are welcome. The most useful things right now are **players**: is the fingering
comfortable, do the sketched tunes sound good, does "Listen to me" hear your instrument? `CHECKLIST.md` lists what isn't
finished. A new instrument is one JSON file, one picture and one line of code.

## Credits and licences

Orpheus's own code and pictures are under the [MIT licence](LICENSE).

- **YuE2** is a separate project by [its authors](https://github.com/multimodal-art-projection/YuE), under CC BY-NC 4.0.
  Orpheus contains none of its code or weights. If you use it, you install it yourself and its terms apply to you.
- **LilyPond** (GPL) is run as a separate program if you have it.
- Scores in the browser are drawn by [VexFlow](https://vexflow.com) (MIT). The typefaces are Handjet and Alegreya Sans
  (SIL Open Font License).
- The starter tunes are traditional, apart from "Ode to Joy" by Beethoven. All are long out of copyright.
- The real tunes that the tests compare sketches with are traditional or long out of copyright. The Bach and Barbella
  follow public domain scores of the [Mutopia Project](https://www.mutopiaproject.org).
- The pictures were generated with GPT Image 2.5 Sunburst.
- The Windows download lists the licences of everything inside it in `THIRD-PARTY.txt`.

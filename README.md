# Orpheus

Make instrumental tunes and learn to play them, on octave mandolin, classical guitar, mandolin or ukulele.

- **Compose.** Sketch four dance tunes at a time (no AI needed), describe one to YuE2, paste ABC, or start with empty bars.
- **Practise.** Every note shows its string, fret and finger. Slow down, loop, count in, and mute any part.
- **Be heard.** Play into the microphone, and Orpheus marks the notes it didn't hear.
- **Play along.** Have a band recorded for a tune, from a folk session to a film score, and play the melody over it at any tempo.
- **Climb.** Each clean pass raises the tempo. Bars played clean at full tempo are laid as tiles in the tune's mosaic.
- **Rework.** Edit notes, transpose, simplify, ornament, harmonise, or turn a straight tune into a lilting one.
- **Take away.** PDF, MIDI, ABC and LilyPond files.

## Run it

You need [Rust](https://rustup.rs) and [Node](https://nodejs.org) 22 or newer.

```sh
cd web
npm install
npm run build
cd ../server
cargo run --release
```

Then open http://127.0.0.1:5758. Only your own computer can reach it.

To work on the code, keep `cargo run` going in `server` and run `npm run dev` in `web`, which serves
http://127.0.0.1:5757 and reloads as you type.

### Optional extras

| Extra | What it adds | How |
|---|---|---|
| [LilyPond](https://lilypond.org) | "Save PDF" instead of the browser's own printing | Put it on your `PATH`, or set `ORPHEUS_LILYPOND` to the program |
| YuE2 | Tunes from a description, and full recordings | Needs an NVIDIA GPU, see below |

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

From this folder on Windows:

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
| `ORPHEUS_DATA` | `data` in this folder |
| `ORPHEUS_WEB` | `web/.output/public` |
| `ORPHEUS_LILYPOND` | `lilypond` on your `PATH` |
| `ORPHEUS_YUE2_PYTHON` | the Python in `yue2/.venv` |
| `ORPHEUS_YUE2_MODELS` | `yue2/models` |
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
tools/     how the pictures were made
data/      your tunes, recordings and progress, as plain files (not in git)
```

`CHECKLIST.md` records what is done, what isn't, and why things are the way they are.

## Tests

```sh
cd server && cargo test && cargo clippy --all-targets
cd web && npm test && npm run typecheck
```

## Credits and licences

- **YuE2** is a separate project by [its authors](https://github.com/multimodal-art-projection/YuE), under CC BY-NC 4.0.
  Orpheus contains none of its code or weights. If you use it, you install it yourself and its terms apply to you.
- **LilyPond** (GPL) is run as a separate program if you have it.
- Scores in the browser are drawn by [VexFlow](https://vexflow.com) (MIT). The typefaces are Handjet and Alegreya Sans
  (SIL Open Font License).
- The starter tunes are traditional, apart from "Ode to Joy" by Beethoven. All are long out of copyright.
- The pictures were generated with GPT Image 2.5 Sunburst.
- No licence has been chosen for Orpheus itself yet.

# Orpheus

Make instrumental tunes and learn to play them, on octave mandolin, classical guitar, mandolin or ukulele.

- **Compose.** Sketch four dance tunes at a time (no AI needed), describe one to YuE2, paste ABC, or start with empty bars.
- **Practise.** Every note shows its string, fret and finger. Slow down, loop, count in, and mute any part.
- **Be heard.** Play into the microphone, and Orpheus marks the notes it didn't hear.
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
| YuE2 | Tunes from a description, and full recordings | Run a music gateway and set `ORPHEUS_GATEWAY` (default `http://127.0.0.1:3000`) |

### Settings

| Variable | Default |
|---|---|
| `ORPHEUS_PORT` | `5758` |
| `ORPHEUS_DATA` | `data` in this folder |
| `ORPHEUS_WEB` | `web/.output/public` |

## How it fits together

One list of notes, with exact fractions for time, is the only source of truth. The score, tab, fingering, sound, MIDI
and ABC are all worked out from it, so they always agree.

```text
web/       Nuxt app: pages, player, microphone listening
server/    Rust: everything musical, storage, and the YuE2 adapter
  instruments/   one file per instrument: tuning, reach, sound
  starters/      the tunes a new library begins with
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

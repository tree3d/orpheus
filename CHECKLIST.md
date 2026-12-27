# Orpheus: development checklist

The live state of the build, kept so that anyone can stop it or take it over at any point.

**Marks:** `[x]` done and checked · `[~]` started, not finished or not checked · `[ ]` not started

**Last updated:** 2026-12-27, small fixes from the owner's first use
**Working on now:** nothing. Next: the owner listens and plays, then see "What could come next"
Nothing has been pushed.

---

## Take over from here

1. Read "What this is" and "Decisions" below. They explain the choices that are not visible in the code.
2. Continue from the first item that is not `[x]`.
3. When you finish an item, mark it, and update the three lines at the top.

### Outside things it relies on

| Thing | Where | Needed for | State |
|---|---|---|---|
| Image gateway | `http://127.0.0.1:3000` | Making pictures (build time only) | Running |
| YuE2 | `yue2/.venv` and `yue2/models` (not in git, 10 GB) | Optional: AI plans and recordings | Installed, RTX 5090 |
| LilyPond | `PATH` or `ORPHEUS_LILYPOND` | Optional: PDF printing | **Not installed on this machine.** Tested with a temporary copy of 2.26.0 |
| Node 24, Rust 1.99 | installed | Building | OK |

The app must work without any of the optional ones.

---

## What this is

An app to **create and learn instrumental music** on plucked instruments. A Rust server holds all the musical logic;
a Nuxt app is the face.

**The look:** Roman "Orpheus mosaics" show Orpheus surrounded by the animals he charmed. The whole UI is that mosaic.
Notes are tesserae laid on strings. Controls are a bestiary instead of the usual icon set (tortoise = slower,
hare = faster, ouroboros = loop, octopus = ink a PDF), and every one also has a text label. Learning a tune lays the
tiles of its animal, bar by bar.

## Decisions

| Decision | Why |
|---|---|
| The tune's note list is the only source of truth; score, tab, audio, MIDI and ABC all derive from it | Finding 1: it is why they agree note for note |
| Times are exact fractions of a quarter note, sent as strings such as `"3/2"` | Bar arithmetic can't drift; triplets survive |
| Tunes store repeats folded, and the server unfolds them for sound | Print folded, play unfolded |
| Practice audio is synthesised in Rust as separate stems on one clock | Any tempo, loop or mute is just another render |
| YuE2 is optional; none of its code or weights are in this repo | CC BY-NC 4.0; see findings section 6 |
| Rust starts, queues, times and stops YuE2 (`yue2.rs`); only a small script is Python (`yue2/worker.py`) | YuE2 is a PyTorch package. Rewriting the model in Rust would put code derived from its licence in this repo |
| The worker stops after five idle minutes, after any failure, and when whoever asked leaves the page | Ending the process is the one sure way to free the GPU |
| ABC reader and writer are our own | Same licence reason |
| Tunes, takes and progress are plain files, not a database | Easy to read, copy and share |
| Tile colour means the fretting finger | The colour teaches something |
| Pictures use `gpt-image-2.5-sunburst-2026-09-08` | The pinned Sunburst snapshot in the gateway |
| Nuxt runs as a client-only app that the Rust server can also serve | One process to run once built |

### Learned about YuE2's ABC (from two live plans, seeds 7 and 8)

- Music comes in blocks of up to 4 bars, alternating `V: Vocal` and `V: Ins`.
- `Z`, `Z3`, `Z4` are whole-bar rests. A tie is a trailing `-`, and can cross a block.
- The melody moves between voices: often `Vocal` in verses and `Ins` in intros. The reader must merge them.
- Chord symbols can come mid-bar (`z24"Dm"z8`).
- The metre can change mid-tune (`M:3/8` for one bar), and sections can be any length.

---

## 1. Pictures (`tools/assets`)

Remake with `node generate.mjs [name ...]`. Originals are kept in `tools/assets/raw` (not in git, 1 paid call each).

- [x] Prompt manifest and generator script (`manifest.mjs`, `generate.mjs`, `slice.mjs`)
- [x] Control icons, 24 in two sheets, cut out by shape. **Dark ones vanish on blue, so always show them on pale stone**
- [x] Orpheus frieze for the library page. The left third is empty on purpose, for the title
- [x] Ten animal medallions
- [x] Four instruments. Known flaw: both mandolins have 6 tuning pegs, not 8
- [x] Favicon (the songbird control)
- [x] Every picture looked at by eye

## 2. Rust server (`server`)

`cargo run` serves `http://127.0.0.1:5758`. Settings: `ORPHEUS_PORT`, `ORPHEUS_DATA`, `ORPHEUS_WEB`,
`ORPHEUS_LILYPOND`, `ORPHEUS_YUE2_PYTHON`, `ORPHEUS_YUE2_MODELS`, `ORPHEUS_YUE2_MEMORY`. 43 tests pass, clippy is clean.

**Core**
- [x] Tune model: fractions, sections, repeats, endings, validation (`tune.rs`, `time.rs`, `theory.rs`)
- [x] Instrument profiles, one JSON file each: classical guitar, octave mandolin, mandolin, ukulele (`instruments/`)
- [x] Fingering search, with a "stay in first position" option (`fingering.rs`). No player has reviewed it
- [x] Chord shapes worked out per tuning (`instrument.rs`)
- [x] Engraving data: note values, ties, triplets, spelling (`engrave.rs`)

**Making music**
- [x] Sketch composer: seeded, no AI model needed (`sketch.rs`)
- [x] Arranger: transpose, simplify, ornament, harmony line, straight to lilting (`arrange.rs`)
- [x] ABC writer for YuE2, reader for YuE2 and ordinary folk ABC (`abc/`)

**Sound and files**
- [x] Plucked-string synth, stems: melody, harmony, backing, click (`synth.rs`, `stems.rs`). Within 3 cents
- [x] MIDI export (`export.rs`)
- [x] LilyPond source and PDF: six tunes engraved cleanly with 2.26.0, PDF saved from the browser

**YuE2 (optional)**
- [x] Runs without the gateway (`yue2.rs`, `yue2/worker.py`): plan, render, queue, leaving mid-job, killed server, too
      little memory, not installed, and stopping when idle all tried live
- [ ] Tried on Linux, or on a real card with less than 32 GB
- [x] Recordings stored with their style, seed and ABC (`takes.rs`). One real take of The Kesh made and checked
- [x] Take checker, tried on the owner's four real recordings: it found the known 1% fast backing and the clipping,
      and called a mismatched score Bad
- [x] Time map from score to recording (`align.rs`)
- [x] Backgrounds to practise over: chords without the melody (`band.rs`), finding the beat (`beat.rs`), and stretching
  the recording onto the practice clock without changing its pitch (`stretch.rs`). It is served as the backing stem, so
  the player needed nothing new. The check goes by the weakest four bars, and a band that loses the beat is tried again.
  Bands with a good check landed within 10 ms of the click at full tempo and 25 ms at 60%, measured separately
- [x] Plucked recordings: a solo version of the score for YuE2 (`solo.rs`), a check that finds a bow and when it
  comes in (`plucked.rs`), and playing on again from just before it (`takes.rs`). See "Learned about getting a plucked
  sound". The owner has not listened to the new recordings yet

**Service**
- [x] Library, takes and progress stored as files (`library.rs`)
- [x] HTTP API (`api.rs`), tried live
- [x] Starter tunes, five, all traditional or long out of copyright (`starters/`)
- [x] Serves the built web app
- [x] Tests pass, no compiler or clippy warnings

## 3. Web app (`web`)

`npm run dev` serves `http://127.0.0.1:5757` and passes `/api` on to the Rust server, which must be running too.
`npm run build` makes the version the Rust server hands out. 11 unit tests pass, types are clean.
Everything marked `[x]` was tried in headless Edge against the release build, with no console errors.

- [x] Type and colour system (`assets/main.css`), API client (`utils/api.ts`), shared types (`utils/types.ts`)
- [x] Bestiary controls (`StoneKey.vue`) and tile-laying medallions (`BeastMedallion.vue`)
- [x] Library: the mosaic floor of tunes (`pages/index.vue`)
- [x] "Tunes" scrolls to the tunes from any page, and the name at the top scrolls back up (`app.vue`)
- [x] Tuning under every instrument, and a note with octaves, pairs and a high string for the chosen one (`words.ts`)
- [x] Compose: sketches, YuE2 drafts (`pages/compose.vue`)
- [~] Compose: pasted ABC and empty bars. The server side is tested; the two buttons were not pressed in a browser
- [x] Tile view (`TileFloor.vue`) and score view, drawn by VexFlow (`ScoreView.vue`)
- [x] Player: play, loop, count-in, tempo (`composables/usePlayer.ts`)
- [~] Player: jumping between tempos mid-tune works in code, but nobody has listened to it
- [x] Play along with a recorded band: choose, record and delete (`PracticeBand.vue`)
- [x] A volume slider under every part, down to mute (`PartKey.vue`). Measured: a muted part is silent
- [~] The same **by ear**: nobody has listened yet, least of all to slowed-down drums, where hits may sound doubled
- [x] Tempo ladder and bar-by-bar progress (`TempoLadder.vue`, `PracticeRoom.vue`)
- [x] Microphone listening, allowing for ringing notes (`utils/hearing.ts`, `composables/useEar.ts`).
      Through a fake browser microphone: right notes 8 of 8, two wrong notes both named, silence 0 of 8
- [~] The same with a **real instrument in a real room**: not tried
- [x] Practice suggestions: hard bars and missed bars
- [x] The same pinned bar of keys in Practice, Workshop and Recordings (`DeckBar.vue`). In the Workshop it always shows
  Save and Delete, and says when something isn't saved. Ctrl S, Ctrl Z and the space bar work there too
- [x] Workshop: note editor and arranger (`TuneWorkshop.vue`, `NoteGrid.vue`)
- [x] Recordings: render, check results, follow the cursor, jump by bar (`TuneRecordings.vue`)
- [x] Phone width: no sideways overflow on library, practice or compose
- [~] Keyboard and reduced motion: built in, only the space bar and the note editor's keys were tried

## 4. Finish

- [x] Whole app used in a browser, with screenshots checked
- [x] README: run it, YuE2 credit and licence note
- [x] `.gitignore`
- [x] Commit

## What could come next

- [ ] Exercises written around what the player keeps missing (findings, teaching feature 6)
- [ ] The same tune at several difficulty levels side by side. "Simplify" makes one easier version today
- [ ] Fold repeated bars in YuE2 drafts, which come out long and written in full
- [ ] Show the harmony line in the tile view, not only play it
- [ ] Pickup bars. They are padded with a rest to a whole bar today
- [ ] More instruments: one JSON file, one picture and one line in `instrument.rs` each

---

## Open questions for the owner

- **Licence for this code.** None chosen yet. Without one, others have no clear permission to reuse it.
- **Listening.** Automated checks can't say whether it sounds good. A person has to listen to the synth and sketches.

- **Fingering.** Every note is right, but no player has said whether the hand positions are comfortable.

## Known problems

- The listener can't tell a repeated note from one still ringing, so playing it once may count for both. It also
  accepts a note an octave out.
- "Clean" in a sketch's fingering or a take's checks says nothing about musical quality.
- Both mandolin pictures show 6 tuning pegs instead of 8.
- The "Steady" check loses its place in slow tunes whose bars are nearly alike. A four-minute lullaby that kept time,
  one beat late, was marked as wandering by 6 seconds. The cursor that follows such a take can be off as well.
- A background for the four-minute lullaby has not been made: other programs held most of the GPU, and tunes that long
  need about 12 GB free. Strings can come out with a soft beat, and the page says so.
- YuE2 gives no progress, so a recording only shows time elapsed.
- The jig imports with 352 notes where the findings say 345. The ABC file really has 352; the findings counted the
  original note list.

## Learned about getting a plucked sound

Recordings kept coming out like a cello. About 170 takes, most of them short, with different settings showed:

- **It is mostly the score, not the words.** Given a bare melody with long notes, YuE2 brings in something that can hold
  them. The words "plucked", "crisp pick attack" and so on were already there and did not prevent it.
- **What works, together:** picking chord notes under every long note and through long rests (`solo.rs`), writing the tune as one section, and
  asking for a single unaccompanied player. In samples of 10 to 16 seconds, before any replaying, The Kesh went from 1
  fully plucked take in 5 to 5 in 5. Scarborough Fair reached 4 in 5 with guitar wording; it had been 1 in 5.
  Through the app, with replaying, all eight takes of three short tunes on the four instruments came out plucked
  throughout, and the lullaby went from 35% bowed to between 1% and 3%.
- **What isn't enough by itself:** stronger text guidance (`cfg_scale`; it also adds a noisy wash), plucked genres instead of "folk",
  leaving out the chords, writing it an octave higher, picking long notes again on the same pitch, or a plucked lead-in.
  The lead-in made it worse: YuE2 takes it as an accompaniment and brings in a soloist when the tune starts.
- **A take often starts plucked and turns bowed.** YuE2 carries on in the sound it already has, so replaying from just
  before the change is better than starting over.
- **Telling them apart:** overtones of plucked notes fade by 25 to 45 dB a second, bowed ones by under 5. The limit is 14.
  Steady soft strings behind clear plucking can pass.

## Learned about running YuE2 on Windows

- PyTorch for Windows has no FlashAttention, though it lists it. `worker.py` works around that in two places: composing
  uses cuDNN, and making the sound works in blocks of 512. Without the blocks a four-minute tune needed over 19 GB.
- Loading PyTorch hangs if standard input is a pipe that another thread is reading. The worker keeps its pipes private.
- The same seed does not give the same result twice.
- YuE2 often improvises on after the end of a score: The Kesh lasts 38 seconds, and takes came out up to 147 seconds
  long, with the tune itself played correctly first. So Orpheus tells it how long the tune is, and fades out if it is
  still playing. Takes made before that, through the gateway, can still run long.

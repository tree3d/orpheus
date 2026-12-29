# Orpheus: development checklist

The live state of the build, kept so that anyone can stop it or take it over at any point.

**Marks:** `[x]` done and checked · `[~]` started, not finished or not checked · `[ ]` not started

**Last updated:** 2026-12-29, version 0.3.0: an opera style, with loud, quiet and silence
**Working on now:** a player's verdict on opera. The intermediate level and its recordings need one too, by hand and by ear

---

## Take over from here

1. Read "What this is" and "Decisions" below. They explain the choices that are not visible in the code.
2. Continue from the first item that is not `[x]`.
3. When you finish an item, mark it, and update the three lines at the top.

### Outside things it relies on

| Thing | Where | Needed for |
|---|---|---|
| Node 22+, Rust 1.88+ | installed | Building |
| YuE2 | see the README | Optional: tunes from a description, recordings, bands |
| LilyPond | `PATH` or `ORPHEUS_LILYPOND` | Optional: PDF files. Tested with 2.26.0 |
| An image service | `ORPHEUS_GATEWAY` | Only to make new pictures with `tools/assets` |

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
| The tune's note list is the only source of truth; score, tab, audio, MIDI and ABC all derive from it | It is why they agree note for note |
| Times are exact fractions of a quarter note, sent as strings such as `"3/2"` | Bar arithmetic can't drift; triplets survive |
| Tunes store repeats folded, and the server unfolds them for sound | Print folded, play unfolded |
| Practice audio is synthesised in Rust as separate stems on one clock | Any tempo, loop or mute is just another render |
| YuE2 is optional; none of its code or weights are in this repo | Its licence is CC BY-NC 4.0, for non-commercial use only |
| Rust starts, queues, times and stops YuE2 (`yue2.rs`); only a small script is Python (`yue2/worker.py`) | YuE2 is a PyTorch package. Rewriting the model in Rust would put code derived from its licence in this repo |
| The worker stops after five idle minutes, after any failure, and when whoever asked leaves the page | Ending the process is the one sure way to free the GPU |
| ABC reader and writer are our own | Same licence reason |
| Tunes, takes and progress are plain files, not a database | Easy to read, copy and share |
| Tile colour means the fretting finger | The colour teaches something |
| Pictures use `gpt-image-2.5-sunburst-2026-09-08` | A pinned version, so that new pictures match the old ones |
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
`ORPHEUS_LILYPOND`, `ORPHEUS_YUE2_PYTHON`, `ORPHEUS_YUE2_MODELS`, `ORPHEUS_YUE2_MEMORY`. 62 tests pass, clippy is clean.

**Core**
- [x] Tune model: fractions, sections, repeats, endings, validation (`tune.rs`, `time.rs`, `theory.rs`)
- [x] Instrument profiles, one JSON file each: classical guitar, octave mandolin, mandolin, ukulele (`instruments/`)
- [x] Fingering search, with a "stay in first position" option (`fingering.rs`). It weighs what each finger does, at the
      speed of the tune. Which frets a finger reaches, and with what strain, is in each instrument's file. A player found
      the first version sliding the little finger: on octave mandolin, one note in 14 of real tunes did. Now none do
- [x] Intermediate level: a bass and easy chords under any tune that has chords (`fuller.rs`), for each instrument. It
      looks for one hand pose for as long as possible, prefers open strings, and never asks for more than three pressed
      fingers. The score, tab, sound, MIDI and PDF all have it, and it keeps its own practice progress
- [ ] The same **judged by a player**, above all on guitar, mandolin and ukulele
- [x] Chord shapes worked out per tuning (`instrument.rs`)
- [x] Engraving data: note values, ties, triplets, spelling (`engrave.rs`)

**Making music**
- [x] Sketch composer: seeded, no AI model needed (`sketch.rs`)
- [x] Sketches in a style: folk and baroque, 14 dances (`style.rs`, rules in `styles/*.json`). Written from the outside
      in: form, light and shade, skeleton, surface. No bar is taken from an existing tune. See "Learned about style"
- [x] Opera: five scenes (aria, lament, barcarolle, storm, overture) in which tension rules height, loudness, rhythm and
      silence together (`styles/opera.json`, moods in `style.rs`). See "Learned about opera"
- [ ] The same judged by a player
- [x] Upbeats, with first and second endings that lead into each repeat, in the dances that have them
- [x] Written for the chosen instrument: from its lowest string to the seventh fret of its highest. In flat keys, which
      have few open strings on a mandolin, a prelude can still climb
- [x] Returning bars are played a little differently, and tunes made together have different layouts
- [x] The same judged by a player: "much less boring and more interesting"
- [x] Placing a tune in the octave where it lies best under the hand, not the nearest one that fits (`arrange.rs`)
- [x] Arranger: transpose, simplify, ornament, harmony line, straight to lilting (`arrange.rs`)
- [x] ABC writer for YuE2, reader for YuE2 and ordinary folk ABC (`abc/`)

**Sound and files**
- [x] Plucked-string synth, stems: melody, harmony, backing, click (`synth.rs`, `stems.rs`). Within 3 cents
- [x] MIDI export (`export.rs`)
- [x] Loud and quiet (`Tune::dynamics`): from `pp` to `ff`, with swells. Measured in the sound of an aria, the peak is 16 dB
      above the hush and the silences are silent. In the tiles, the score, MIDI and LilyPond source
- [ ] Loud and quiet in ABC files, in the Workshop as something to edit, and in YuE2 recordings, which also fill silences
- [ ] The marks on a printed PDF: written, but not yet seen on paper
- [x] LilyPond source and PDF: six tunes engraved cleanly with 2.26.0, PDF saved from the browser

**YuE2 (optional)**
- [x] Runs YuE2 by itself (`yue2.rs`, `yue2/worker.py`): plan, render, queue, leaving mid-job, killed server, too
      little memory, not installed, and stopping when idle all tried live
- [ ] Tried on Linux, or on a real card with less than 32 GB
- [x] Recordings stored with their style, seed and ABC (`takes.rs`). One real take of The Kesh made and checked
- [x] Take checker, tried on four real recordings: it found the known 1% fast backing and the clipping,
      and called a mismatched score Bad
- [x] Time map from score to recording (`align.rs`)
- [x] Backgrounds to practise over: chords without the melody (`band.rs`), finding the beat (`beat.rs`), and stretching
  the recording onto the practice clock without changing its pitch (`stretch.rs`). It is served as the backing stem, so
  the player needed nothing new. The check goes by the weakest four bars, and a band that loses the beat is tried again.
  Bands with a good check landed within 10 ms of the click at full tempo and 25 ms at 60%, measured separately
- [x] Recordings of the intermediate level: the melody and what goes under it are two takes, put together bar by bar
  (`solo.rs`, `duet.rs`). See "Learned about chords and YuE2"
- [ ] The same judged **by ear**
- [x] Plucked recordings: a solo version of the score for YuE2 (`solo.rs`), a check that finds a bow and when it
  comes in (`plucked.rs`), and playing on again from just before it (`takes.rs`). See "Learned about getting a plucked
  sound". Judged by measurement; more ears are welcome

**Service**
- [x] Library, takes and progress stored as files (`library.rs`)
- [x] HTTP API (`api.rs`), tried live
- [x] Starter tunes, five, all traditional or long out of copyright (`starters/`)
- [x] Serves the built web app
- [x] Tests pass, no compiler or clippy warnings

## 3. Web app (`web`)

`npm run dev` serves `http://127.0.0.1:5757` and passes `/api` on to the Rust server, which must be running too.
`npm run build` makes the version the Rust server hands out. 14 unit tests pass, types are clean.
Everything marked `[x]` was tried in headless Edge against the release build, with no console errors.

- [x] Type and colour system (`assets/main.css`), API client (`utils/api.ts`), shared types (`utils/types.ts`)
- [x] Bestiary controls (`StoneKey.vue`) and tile-laying medallions (`BeastMedallion.vue`)
- [x] Library: the mosaic floor of tunes (`pages/index.vue`)
- [x] "Tunes" scrolls to the tunes from any page, and the name at the top scrolls back up (`app.vue`)
- [x] Tuning under every instrument, and a note with octaves, pairs and a high string for the chosen one (`words.ts`)
- [x] Compose: sketches with a style and light and shade; YuE2 drafts (`pages/compose.vue`)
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
- [x] The grid holds still while a note is dragged. In 0.1.0 it grew at the top meanwhile, and the note ran away
- [x] Recordings: render, check results, follow the cursor, jump by bar (`TuneRecordings.vue`)
- [x] Phone width: no sideways overflow on library, practice or compose
- [~] Keyboard and reduced motion: built in, only the space bar and the note editor's keys were tried

## 4. Finish

- [x] Whole app used in a browser, with screenshots checked
- [x] README: run it, YuE2 credit and licence note
- [x] `.gitignore`
- [x] MIT licence
- [x] Windows download that runs from any folder (`tools/release`), tried with an empty user folder
- [x] Tests on every push, on Windows and Linux, and a draft release for every version tag (`.github/workflows`)
- [ ] An icon for the program, and a signature so that Windows doesn't warn about it
- [ ] macOS and Linux downloads. The tests pass on Linux, but nobody has played on either

## What could come next

- [ ] Tremolo on long loud notes, as mandolin players do. Opera would gain most from it
- [ ] More styles: a file of rules in `styles/`, a few lines in `style.rs` and one in `compose.vue`
- [ ] Pieces by great composers in the library, for playing
- [ ] A warning when a tune has notes too fast to play
- [ ] Exercises written around what the player keeps missing
- [ ] A hard level. It would build on `fuller.rs`
- [ ] Fold repeated bars in YuE2 drafts, which come out long and written in full
- [ ] Show the harmony line in the tile view, not only play it
- [ ] Pickup bars when reading ABC. They are padded with a rest to a whole bar today, and repeated with it
- [ ] More instruments: one JSON file, one picture and one line in `instrument.rs` each

---

## Open questions for players

- **Listening.** Automated checks can't say whether it sounds good. A person has to listen to the synth and sketches.

- **Fingering.** Every note is right, and one player of the octave mandolin has reviewed some of it. Guitar, mandolin and
  ukulele players haven't yet.

## Known problems

- The listener can't tell a repeated note from one still ringing, so playing it once may count for both. It also
  accepts a note an octave out.
- "Clean" in a sketch's fingering or a take's checks says nothing about musical quality.
- Both mandolin pictures show 6 tuning pegs instead of 8.
- The "Steady" check loses its place in slow tunes whose bars are nearly alike. A four-minute lullaby that kept time,
  one beat late, was marked as wandering by 6 seconds. The cursor that follows such a take can be off as well.
- Backgrounds for tunes of four minutes are untested; they need about 12 GB of free GPU memory. Strings can come out
  with a soft beat, and the page says so.
- YuE2 gives no progress, so a recording only shows time elapsed.

## Learned about tunes worth playing

- **Six tunes were judged blind by a player**, five drafted by YuE2 and one plain sketch. All were called boring, though
  nearly all passed the numeric checks. Those checks find mistakes; they don't find music.
- **The player's complaints could be measured.** Real tunes change string on 29 to 55% of their notes on an octave
  mandolin, and the drafts on 14 to 20%, with up to 35 notes in a row on one string.
- **YuE2 at higher temperature** gave wilder drafts, and at 1.5 mostly broken ones. Asked in words, it kept to the metre
  in half of them; with the first lines of the score written for it, in all 18.
- **A tune put together from bars of real tunes** was rejected by the player as a stitched sheet of recognisable bars,
  even with rules for joining them. Taking one or two pieces for a whole style was the other mistake.

## Learned about style

What a style is made of, and what `styles/*.json` holds:

- **Baroque phrases are chains of patterns** that composers learned by heart, each with its chords, main melody notes
  and bass, and its place in a phrase: openings, answers, sequences, bridges, cadences. The list is in
  [Open Music Theory](https://viva.pressbooks.pub/openmusictheory/chapter/galant-schemas-summary/), after Gjerdingen.
- **A baroque dance** has two repeated parts. The first goes to the fifth, or in minor to the relative major or minor
  fifth; the second travels and comes home, often [rhyming with the first cadence](https://en.wikipedia.org/wiki/Binary_form).
  A phrase is [opening, spinning out, close](https://en.wikipedia.org/wiki/Fortspinnung). Each dance has its own rhythm.
- **One line, two voices.** Solo string music leaps between a higher and a lower line, each moving by step.
- **An Irish dance tune** is an eight-bar strain and a second, higher one, the "turn". Phrases repeat with small changes,
  the third strays most, and the last returns. It swings between two chords and often
  leaves out a note or two of the scale.
- **Tension** comes from [harmony, the number of notes and height](https://www.media.mit.edu/publications/a-quantitative-parametric-model-of-musical-tension),
  but **height must not simply follow it**. When it did, 71% of the folk sketches climbed steadily and most ended high.
  A player saw it in the pictures at once. Real tunes move in waves: they turn back all the time, mostly close low, and
  have their high point anywhere. The line now has its own waves, a different one for each phrase, and a test guards it.
- **Any good line** has one high point, turns back after a leap, and passes through foreign notes by step.

Tests write about 1,500 tunes. Of the bars with more than four notes, fewer than 1 in 200 also occur in the 36 real scores
they are compared with, and never two in a row.

## Learned about opera

- **A climax is a process**, not a loud place. [A study of climaxes in verismo opera](https://mtosmt.org/ojs/index.php/mto/article/view/542/72)
  (Ji Yeon Lee) describes a steady beginning, an intensification that climbs, swells and hurries through ever shorter
  phrases, a short delay, the high point, and a release. Phrases here have these jobs as moods: `theme`, `surge`, `brink`,
  `peak`, `fall`.
- **The climax that fails** is the strongest trick in it: where the peak should come there is a whisper or silence, and a
  greater wave starts from there. That is the mood `plunge`.
- **Suspense** is low, soft and slow, with repeated notes, half steps, a diminished seventh or the Neapolitan chord, and a
  rest at the end. A lament goes over [a bass that falls a fourth](https://en.wikipedia.org/wiki/Lament_bass).
- **A [Rossini crescendo](https://dictionary.onmusic.org/terms/2945-rossini_crescendo)** repeats one phrase, each time higher,
  louder and fuller. The overture is built on it.
- **Here height does follow tension**, which was wrong for folk tunes. It works because the waves break: nearly every
  scene rises more than once and all fall at the end. Tests hold it to that.
- **Nothing may lie above a quiet melody.** Open high strings over it, which suit other tunes, take the darkness away.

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

## Learned about chords and YuE2

YuE2 plays one written line faithfully, and not much more. In 48 short takes of three pieces of eight bars, the share of
written notes that could be found in the sound was:

| How the bass and chords were asked for | Bass | Melody |
|---|---|---|
| Not at all | 0.16 | 0.82 |
| In words ("with a bass line and chords") | 0.17 | 0.78 |
| As chords in the score, `[A,Ec]` | 0.20 | 0.57 |
| As a second voice | 0.19 | 0.74 |
| Rolled into the one line, from the bass up | 0.32 | 0.63 |
| **As a line of its own, in a second take** | **0.48 to 0.59** | |

This is a rough measure. Wrong notes, as a control, score 0.29 to 0.46 in the first five rows and 0.12 to 0.38 in the last,
so only the last row has more bass than chance. The octave mandolin did best there (0.50 to 0.75), the guitar worst
(0.31 to 0.38).

In whole recordings by Orpheus, seven of seven had the second take laid under every bar, mostly in 45 to 125 seconds. YuE2
sometimes plays the melody an octave higher than written, and makes the lowest octave of a guitar thin.

The synth, which plays every note, scores 0.44 to 0.92 for the bass on this strict test. A line picked in quarter notes
came out steadier and more plucked than one with a note only where the bass is.

## Learned about running YuE2 on Windows

- PyTorch for Windows has no FlashAttention, though it lists it. `worker.py` works around that in two places: composing
  uses cuDNN, and making the sound works in blocks of 512. Without the blocks a four-minute tune needed over 19 GB.
- Loading PyTorch hangs if standard input is a pipe that another thread is reading. The worker keeps its pipes private.
- The same seed does not give the same result twice.
- YuE2 often improvises on after the end of a score: The Kesh lasts 38 seconds, and takes came out up to 147 seconds
  long, with the tune itself played correctly first. So Orpheus tells it how long the tune is, and fades out if it is
  still playing.

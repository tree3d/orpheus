<script setup lang="ts">
// The same tune on paper: notation over tab, drawn by VexFlow from the server's engraving data.
import type * as Vex from 'vexflow'
import type { BarRange } from '~/utils/range'
import type { Instrument, Room } from '~/utils/types'
import { toNumber } from '~/utils/time'
import { chordName, signatureOf } from '~/utils/words'

const props = defineProps<{
  room: Room
  instrument: Instrument
  picked?: BarRange | null
  position: () => number | null
}>()
const emit = defineEmits<{ pick: [range: BarRange] }>()

const page = useTemplateRef('page')
const cursor = useTemplateRef('cursor')
const { perRow, width } = usePerRow(page)
const picking = useBarPicking((range) => emit('pick', range))

interface DrawnBar {
  row: number
  left: number
  width: number
  /** Where moments of the bar were drawn: quarter notes against pixels. */
  marks: [at: number, x: number][]
}

const TOP = 34
const drawn = shallowRef<DrawnBar[]>([])
const failure = ref('')
const rows = computed(() => rowsOf(props.room.bars, perRow.value))
// A second voice hangs its stems below the staff.
const tabTop = computed(() => (props.room.under.length ? 126 : 84))
const LOUDNESS = 26
const rowHeight = computed(() => tabTop.value + TOP + 40 + props.instrument.strings.length * 13 + (props.room.tune.dynamics ? LOUDNESS : 0))

const LENGTHS: Record<number, string> = { 1: 'w', 2: 'h', 4: 'q', 8: '8', 16: '16', 32: '32' }
/** The major key with each signature, from seven flats to seven sharps. */
const SIGNATURES = ['Cb', 'Gb', 'Db', 'Ab', 'Eb', 'Bb', 'F', 'C', 'G', 'D', 'A', 'E', 'B', 'F#', 'C#']

function drawRow(vf: typeof Vex, host: HTMLElement, row: number, out: DrawnBar[]) {
  const { tune, bars, playing } = props.room
  const members = rows.value[row]!
  const renderer = new vf.Renderer(host as HTMLDivElement, vf.Renderer.Backends.SVG)
  renderer.resize(width.value, rowHeight.value)
  const ctx = renderer.getContext()
  const sharps = signatureOf(tune.key)
  const key = SIGNATURES[sharps + 7] ?? 'C'
  const lead = 62 + Math.abs(sharps) * 11 + (row === 0 ? 26 : 0)
  const share = (width.value - lead - 4) / perRow.value
  let x = 1
  let beforeNote: Vex.StaveNote | null = null
  let beforeTied = false

  members.forEach((index, column) => {
    const bar = bars[index]!
    const first = column === 0
    const barWidth = share + (first ? lead : 0)
    const stave = new vf.Stave(x, TOP - 12, barWidth)
    const tab = new vf.TabStave(x, tabTop.value + 6, barWidth, { numLines: props.instrument.strings.length })
    if (first) {
      stave.addClef('treble', 'default', props.room.bars.length && writtenUp.value ? '8vb' : undefined).addKeySignature(key)
      if (row === 0) stave.addTimeSignature(tune.metre.join('/'))
      tab.addClef('tab')
    }
    if (bar.repeat_start) stave.setBegBarType(vf.Barline.type.REPEAT_BEGIN)
    if (bar.repeat_end) stave.setEndBarType(vf.Barline.type.REPEAT_END)
    else if (index === bars.length - 1) stave.setEndBarType(vf.Barline.type.END)
    if (bar.ending) {
      const [previous, next] = [bars[index - 1]?.ending === bar.ending, bars[index + 1]?.ending === bar.ending]
      const kind = vf.Volta.type
      stave.setVoltaType(previous && next ? kind.MID : previous ? kind.END : next ? kind.BEGIN : kind.BEGIN_END, `${bar.ending}.`, 15)
    }

    const twoVoices = bar.under.length > 0
    const notes = bar.events.map((event) => {
      const duration = LENGTHS[event.value]! + 'd'.repeat(event.dots)
      if (!event.note) {
        const rest = new vf.StaveNote({ keys: ['b/4'], duration: `${duration}r`, alignCenter: event.value === 1 })
        if (event.dots) vf.Dot.buildAndAttach([rest])
        return rest
      }
      const { letter, alter, octave } = event.note.spelled
      const accidental = alter < 0 ? 'b'.repeat(-alter) : '#'.repeat(alter)
      const note = new vf.StaveNote({ keys: [`${letter.toLowerCase()}${accidental}/${octave}`], duration, ...(twoVoices ? { stemDirection: vf.Stem.UP } : { autoStem: true }) })
      if (event.dots) vf.Dot.buildAndAttach([note])
      return note
    })
    const frets = bar.events.map((event) => {
      const duration = LENGTHS[event.value]! + 'd'.repeat(event.dots)
      if (!event.note) return new vf.GhostNote({ duration })
      const { string, fret } = event.note.place
      return new vf.TabNote({ positions: [{ str: string + 1, fret }], duration })
    })
    const triplets = [...new Set(bar.events.map((e) => e.triplet).filter((t) => t !== null))]
    const brackets = triplets.flatMap((id) => {
      const inside = <T,>(all: T[]) => all.filter((_, i) => bar.events[i]!.triplet === id)
      new vf.Tuplet(inside(frets), { numNotes: 3, notesOccupied: 2 })
      return new vf.Tuplet(inside(notes), { numNotes: 3, notesOccupied: 2 })
    })
    const lowNotes = bar.under.map((event) => {
      const duration = LENGTHS[event.value]! + 'd'.repeat(event.dots)
      if (!event.notes.length) return new vf.GhostNote({ duration })
      const keys = event.notes.map(({ spelled: { letter, alter, octave } }) => `${letter.toLowerCase()}${alter < 0 ? 'b'.repeat(-alter) : '#'.repeat(alter)}/${octave}`)
      const note = new vf.StaveNote({ keys, duration, stemDirection: vf.Stem.DOWN })
      if (event.dots) vf.Dot.buildAndAttach([note], { all: true })
      return note
    })
    const lowFrets = bar.under.map((event) => {
      const duration = LENGTHS[event.value]! + 'd'.repeat(event.dots)
      if (!event.notes.length) return new vf.GhostNote({ duration })
      return new vf.TabNote({ positions: event.notes.map(({ place }) => ({ str: place.string + 1, fret: place.fret })), duration })
    })
    for (const id of new Set(bar.under.map((e) => e.triplet).filter((t) => t !== null))) {
      for (const voice of [lowNotes, lowFrets]) new vf.Tuplet(voice.filter((_, i) => bar.under[i]!.triplet === id), { numNotes: 3, notesOccupied: 2 })
    }
    const time = { numBeats: tune.metre[0], beatValue: tune.metre[1] }
    const upper = new vf.Voice(time).setMode(vf.Voice.Mode.SOFT).addTickables(notes)
    const lower = new vf.Voice(time).setMode(vf.Voice.Mode.SOFT).addTickables(frets)
    const lows = twoVoices ? [lowNotes, lowFrets].map((v) => new vf.Voice(time).setMode(vf.Voice.Mode.SOFT).addTickables(v)) : []
    vf.Accidental.applyAccidentals([upper, ...lows.slice(0, 1)], key)
    const compound = tune.metre[1] === 8 && tune.metre[0] % 3 === 0
    const beams = vf.Beam.generateBeams(notes, { groups: [compound ? new vf.Fraction(3, 8) : new vf.Fraction(1, 4)], ...(twoVoices ? { stemDirection: vf.Stem.UP } : {}) })

    const start = Math.max(stave.getNoteStartX(), tab.getNoteStartX())
    stave.setNoteStartX(start)
    tab.setNoteStartX(start)
    new vf.Formatter()
      .joinVoices([upper, ...lows.slice(0, 1)])
      .joinVoices([lower, ...lows.slice(1)])
      .format([upper, lower, ...lows], x + barWidth - start - 14)
    stave.setContext(ctx).draw()
    tab.setContext(ctx).draw()
    upper.draw(ctx, stave)
    lower.draw(ctx, tab)
    lows[0]?.draw(ctx, stave)
    lows[1]?.draw(ctx, tab)
    beams.forEach((b) => b.setContext(ctx).draw())
    brackets.forEach((b) => b.setContext(ctx).draw())

    notes.forEach((note, i) => {
      const event = bar.events[i]!
      if (beforeTied && beforeNote && event.note) {
        new vf.StaveTie({ firstNote: beforeNote, lastNote: note, firstIndexes: [0], lastIndexes: [0] }).setContext(ctx).draw()
      }
      beforeNote = note
      beforeTied = !!event.note?.tied
    })

    const marks = notes.map((note, i): [number, number] => [toNumber(bar.events[i]!.at), bar.events[i]!.note ? note.getAbsoluteX() : start])
    marks.push([playing.bar_length, x + barWidth])
    out[index] = { row, left: x, width: barWidth, marks }
    x += barWidth
  })
}

/** Profiles with an octave clef print an octave above what sounds. */
const writtenUp = computed(() => {
  const event = props.room.bars.flatMap((b) => b.events).find((e) => e.note)
  if (!event?.note) return false
  const { letter, alter, octave } = event.note.spelled
  const written = 12 * (octave + 1) + [9, 11, 0, 2, 4, 5, 7][letter.charCodeAt(0) - 65]! + alter
  return written > props.room.tune.melody[event.note.index]!.pitch
})

let turn = 0
async function draw() {
  const mine = ++turn
  if (!width.value) return
  const vf = await import('vexflow')
  await document.fonts.ready
  await nextTick()
  if (mine !== turn || !page.value) return
  const out: DrawnBar[] = []
  try {
    page.value.querySelectorAll<HTMLElement>('.ink').forEach((host, row) => {
      host.replaceChildren()
      drawRow(vf, host, row, out)
    })
    drawn.value = out
    failure.value = ''
  } catch (e) {
    failure.value = `This score couldn't be drawn (${e instanceof Error ? e.message : e}). The tile view still works.`
  }
}
watch([() => props.room, width, perRow], draw, { flush: 'post', immediate: true })

function xAt(bar: DrawnBar, at: number): number {
  const next = bar.marks.findIndex(([t]) => t > at)
  if (next <= 0) return next === 0 ? bar.marks[0]![1] : bar.left + bar.width
  const [[t0, x0], [t1, x1]] = [bar.marks[next - 1]!, bar.marks[next]!]
  return x0 + ((at - t0) / (t1 - t0)) * (x1 - x0)
}

const inPicked = (bar: number) => !!props.picked && bar >= props.picked.from && bar <= props.picked.to
let lastRow = -1

useEveryFrame(() => {
  const at = props.position()
  const mark = cursor.value
  if (!mark || !page.value) return
  mark.hidden = at === null || !drawn.value.length
  if (at === null) return void (lastRow = -1)
  const { bar_length, bars } = props.room.playing
  const played = Math.min(Math.floor(at / bar_length + 1e-6), bars.length - 1)
  const bar = drawn.value[bars[played]!]
  const line = bar && page.value.querySelectorAll<HTMLElement>('.line')[bar.row]
  if (!bar || !line) return
  mark.style.height = `${rowHeight.value - 12}px`
  mark.style.transform = `translate(${xAt(bar, at - played * bar_length) - 5}px, ${line.offsetTop + 8}px)`
  if (bar.row !== lastRow) {
    lastRow = bar.row
    keepInView(line)
  }
})
</script>

<template>
  <div class="paper">
    <p v-if="failure" class="trouble">{{ failure }}</p>
    <div ref="page" class="page">
      <div v-for="(row, r) in rows" :key="r" class="line" :style="{ height: `${rowHeight}px` }">
        <template v-for="bar in row" :key="bar">
          <div
            v-if="drawn[bar]"
            class="bar"
            :class="{ picked: inPicked(bar) }"
            :style="{ left: `${drawn[bar]!.left}px`, width: `${drawn[bar]!.width}px` }"
            @pointerdown="picking.press(bar, $event)"
            @pointerenter="picking.extend(bar)"
          />
          <template v-if="drawn[bar]">
            <span
              v-for="chord in room.bars[bar]!.chords"
              :key="`${bar} ${chord.at}`"
              class="chord"
              :style="{ left: `${xAt(drawn[bar]!, chord.at)}px` }"
              >{{ chordName(chord.symbol) }}</span
            >
            <BarLoudness
              v-if="room.tune.dynamics"
              class="loudness"
              :bar="room.bars[bar]!"
              :place="(at) => ((xAt(drawn[bar]!, at) - drawn[bar]!.left) / drawn[bar]!.width) * 100"
              :style="{ left: `${drawn[bar]!.left}px`, width: `${drawn[bar]!.width}px` }"
            />
          </template>
        </template>
        <div class="ink" aria-hidden="true" />
      </div>
      <div ref="cursor" class="cursor" hidden />
    </div>
  </div>
</template>

<style scoped>
.paper {
  padding: 26px clamp(8px, 2vw, 28px) 16px;
  background: #fbfcfa;
  color: var(--ink);
  user-select: none;
}

.page {
  position: relative;
}

.line {
  position: relative;
  break-inside: avoid;
}

.ink {
  position: absolute;
  inset: 0;
  pointer-events: none;
}

.bar {
  position: absolute;
  inset-block: 14px 2px;
  cursor: pointer;
  touch-action: pan-y;
}

.bar:hover {
  background: rgb(233 176 60 / 0.12);
}

.bar.picked {
  background: rgb(233 176 60 / 0.28);
}

.chord {
  position: absolute;
  top: -3px;
  font-weight: 700;
  pointer-events: none;
}

.loudness {
  position: absolute;
  bottom: 6px;
  pointer-events: none;
}

.cursor {
  position: absolute;
  top: 0;
  left: 0;
  width: 12px;
  background: rgb(43 68 156 / 0.35);
  pointer-events: none;
}

@media print {
  .paper {
    padding: 0;
  }

  .bar {
    background: none !important;
  }
}
</style>

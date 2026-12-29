<script setup lang="ts">
// The tune as tiles laid along the strings. Length is time, the number is the fret, the colour is the finger.
import type { BarRange } from '~/utils/range'
import type { Instrument, Room } from '~/utils/types'
import { toNumber } from '~/utils/time'
import { chordName } from '~/utils/words'

const props = defineProps<{
  room: Room
  instrument: Instrument
  picked?: BarRange | null
  best?: Record<string, number>
  missed?: Set<number>
  /** Where the music is, in played quarter notes. */
  position: () => number | null
}>()
const emit = defineEmits<{ pick: [range: BarRange] }>()

const floor = useTemplateRef('floor')
const cursor = useTemplateRef('cursor')
const { perRow } = usePerRow(floor)
const picking = useBarPicking((range) => emit('pick', range))
const rows = computed(() => rowsOf(props.room.bars, perRow.value))

const tiles = computed(() =>
  props.room.bars.map((bar, i) => {
    let last = bar.events[0]?.note && i > 0 ? props.room.bars[i - 1]!.events.at(-1)?.note : null
    return bar.events.flatMap((event) => {
      const held = !!event.note && !!last?.tied && last.index === event.note.index
      last = event.note
      if (!event.note) return []
      const { place, index } = event.note
      const share = 100 / props.room.playing.bar_length
      return {
        index,
        held,
        fret: place.fret,
        finger: place.finger,
        style: {
          left: `${toNumber(event.at) * share}%`,
          width: `calc(${toNumber(event.dur) * share}% - 3px)`,
          '--string': place.string,
        },
      }
    })
  }),
)

/** The bass and chords: narrower tiles, as long as the finger stays down or the string may ring. */
const low = computed(() => {
  const length = props.room.playing.bar_length
  const bars = props.room.bars.map(() => [] as { index: number; held: boolean; fret: number; finger: number; style: Record<string, string | number> }[])
  props.room.under.forEach((under, index) => {
    for (const { place, rings } of under.notes) {
      const from = toNumber(under.at)
      const to = from + toNumber(rings)
      for (let bar = Math.floor(from / length + 1e-6); bar < bars.length && bar * length < to - 1e-6; bar++) {
        const start = Math.max(from, bar * length)
        const share = 100 / length
        bars[bar]!.push({
          index,
          held: start > from,
          fret: place.fret,
          finger: place.finger,
          style: { left: `${(start - bar * length) * share}%`, width: `calc(${(Math.min(to, (bar + 1) * length) - start) * share}% - 3px)`, '--string': place.string },
        })
      }
    }
  })
  return bars
})

const inPicked = (bar: number) => !!props.picked && bar >= props.picked.from && bar <= props.picked.to

let lit: Element[] = []
let litNote = ''
let lastRow: Element | null = null

useEveryFrame(() => {
  const at = props.position()
  const mark = cursor.value
  if (!mark || !floor.value) return
  mark.hidden = at === null
  const { bar_length, bars, notes, under } = props.room.playing
  const sounding = (all: typeof notes) => (at === null ? -1 : (all.findLast((n) => n.at <= at + 1e-6 && at < n.at + n.dur)?.index ?? -1))
  const [melody, chord] = [sounding(notes), sounding(under)]
  const note = `${melody} ${chord}`
  if (note !== litNote) {
    lit.forEach((e) => e.classList.remove('lit'))
    lit = [...floor.value.querySelectorAll(`[data-note="${melody}"], [data-under="${chord}"]`)]
    lit.forEach((e) => e.classList.add('lit'))
    litNote = note
  }
  if (at === null) return void (lastRow = null)
  const playedBar = Math.min(Math.floor(at / bar_length + 1e-6), bars.length - 1)
  const lane = floor.value.querySelector<HTMLElement>(`[data-bar="${bars[playedBar]}"] .lanes`)
  if (!lane) return
  const [home, here] = [floor.value.getBoundingClientRect(), lane.getBoundingClientRect()]
  const along = Math.min(1, at / bar_length - playedBar)
  mark.style.height = `${here.height + 16}px`
  mark.style.transform = `translate(${here.left - home.left + along * here.width}px, ${here.top - home.top - 8}px)`
  const row = lane.closest('.row')
  if (row && row !== lastRow) {
    lastRow = row
    keepInView(row as HTMLElement)
  }
})

/** The section a line opens with. After an upbeat that is the one the upbeat leads into. */
function sectionOf(row: number[]) {
  const opening = row.findLast((bar) => props.room.bars[bar]!.first_in_section)
  return opening === undefined ? undefined : props.room.tune.sections[props.room.bars[opening]!.section]
}
</script>

<template>
  <div ref="floor" class="floor" :style="{ '--strings': instrument.strings.length, '--per-row': perRow }">
    <div v-for="row in rows" :key="row[0]" class="row">
      <p v-if="sectionOf(row)" class="section">
        <span class="lettering">{{ sectionOf(row)!.name }}</span>
        <template v-if="sectionOf(row)!.times === 2">played twice</template>
      </p>
      <ol class="names" aria-hidden="true">
        <li v-for="(name, s) in instrument.string_names" :key="s">{{ name }}</li>
      </ol>
      <div class="bars">
        <div
          v-for="bar in row"
          :key="bar"
          class="bar"
          :class="{ picked: inPicked(bar), first: picked?.from === bar, last: picked?.to === bar }"
          :data-bar="bar"
          @pointerdown="picking.press(bar, $event)"
          @pointerenter="picking.extend(bar)"
        >
          <div class="head">
            <button type="button" class="number" :aria-label="`Pick bar ${bar + 1}`" @click="emit('pick', { from: bar, to: bar })">
              {{ bar + 1 }}
            </button>
            <span v-if="room.bars[bar]!.ending" class="ending">{{ room.bars[bar]!.ending === 1 ? '1st time' : '2nd time' }}</span>
            <span
              v-for="chord in room.bars[bar]!.chords"
              :key="chord.at"
              class="chord"
              :style="{ left: `${(chord.at / room.playing.bar_length) * 100}%` }"
              >{{ chordName(chord.symbol) }}</span
            >
          </div>
          <div class="lanes">
            <span
              v-for="(tile, i) in low[bar]"
              :key="`low ${i}`"
              class="tile low"
              :class="[`finger-${tile.finger}`, { held: tile.held }]"
              :style="tile.style"
              :data-under="tile.index"
              >{{ tile.held ? '' : tile.fret }}</span
            >
            <span
              v-for="(tile, i) in tiles[bar]"
              :key="i"
              class="tile"
              :class="[`finger-${tile.finger}`, { held: tile.held, missed: missed?.has(tile.index) }]"
              :style="tile.style"
              :data-note="tile.index"
              >{{ tile.held ? '' : tile.fret }}</span
            >
          </div>
          <BarLoudness v-if="room.tune.dynamics" class="loudness" :bar="room.bars[bar]!" :place="(at) => (at / room.playing.bar_length) * 100" />
          <div v-if="best" class="laid" :title="`Clean at ${best[bar] ?? 0}% of full tempo`">
            <i :style="{ width: `${best[bar] ?? 0}%` }" />
          </div>
        </div>
      </div>
    </div>
    <div ref="cursor" class="cursor" hidden />
  </div>
</template>

<style scoped>
.floor {
  --lane: 29px;
  position: relative;
  display: grid;
  gap: 22px;
  user-select: none;
}

.row {
  display: grid;
  grid-template-columns: 24px 1fr;
}

.section {
  grid-column: 2;
  display: flex;
  align-items: baseline;
  gap: 12px;
  padding-bottom: 2px;
  color: #c3cfec;
}

.section span {
  color: var(--gold);
  font-size: 1.9rem;
}

.names {
  margin: 30px 0 0;
  padding: 0;
  list-style: none;
  color: #c3cfec;
  font-weight: 700;
}

.names li {
  height: var(--lane);
  line-height: var(--lane);
}

.bars {
  display: grid;
  grid-template-columns: repeat(var(--per-row), 1fr);
}

.bar {
  padding-bottom: 6px;
  cursor: pointer;
  touch-action: pan-y;
}

.bar:hover {
  background: rgb(156 196 234 / 0.08);
}

.bar.picked {
  background: rgb(156 196 234 / 0.2);
}

.head {
  position: relative;
  height: 30px;
  margin-inline: 10px 4px;
}

.number {
  position: absolute;
  top: -13px;
  left: -10px;
  min-width: 24px;
  color: #a9b8e0;
  font-size: 0.78rem;
  text-align: left;
}

.picked .number {
  color: var(--gold);
  font-weight: 700;
}

.ending {
  position: absolute;
  top: -13px;
  left: 18px;
  color: var(--gold);
  font-size: 0.78rem;
}

.chord {
  position: absolute;
  bottom: 1px;
  font-weight: 700;
  font-size: 1.1rem;
}

/* The strings run through the middle of each lane. */
.lanes {
  position: relative;
  height: calc(var(--lane) * var(--strings));
  margin-inline: 10px 4px;
  background: repeating-linear-gradient(transparent 0 calc(var(--lane) / 2 - 1px), #7f94cf calc(var(--lane) / 2 - 1px) calc(var(--lane) / 2 + 1px), transparent calc(var(--lane) / 2 + 1px) var(--lane));
}

.lanes::before {
  content: '';
  position: absolute;
  inset: calc(var(--lane) / 2) auto calc(var(--lane) / 2) -10px;
  width: 2px;
  background: #7f94cf;
}

/* The strings carry on across the gap between bars. */
.lanes::after {
  content: '';
  position: absolute;
  inset: 0 -4px 0 -10px;
  z-index: -1;
  background: inherit;
}

.lanes {
  isolation: isolate;
}

.tile {
  position: absolute;
  top: calc(var(--string) * var(--lane) + 2px);
  height: calc(var(--lane) - 4px);
  padding-left: 7px;
  clip-path: polygon(0 4%, 98% 0, 100% 95%, 2px 100%);
  background: var(--stone-lit);
  color: var(--ink);
  font-weight: 700;
  line-height: calc(var(--lane) - 4px);
  overflow: hidden;
}

.tile:nth-child(even) {
  clip-path: polygon(2px 0, 100% 5%, 98% 100%, 0 96%);
}

/* Bass and chords lie lower than the melody, so that it stays the thing to follow. */
.tile.low {
  top: calc(var(--string) * var(--lane) + 7px);
  height: calc(var(--lane) - 14px);
  font-size: 0.86rem;
  line-height: calc(var(--lane) - 14px);
  opacity: 0.82;
}

.tile.low.held {
  opacity: 0.45;
}

.finger-1 {
  background: var(--gold);
}

.finger-2 {
  background: var(--malachite);
}

.finger-3 {
  background: var(--coral);
}

.finger-4 {
  background: var(--sky);
}

.held {
  opacity: 0.6;
}

.missed {
  background-image: repeating-linear-gradient(135deg, var(--coral-deep) 0 3px, transparent 3px 8px);
}

.lit {
  background: #fff;
  background-image: none;
}

.loudness {
  margin: 4px 4px 0 10px;
  color: var(--gold);
}

.laid {
  height: 5px;
  margin: 7px 4px 0 10px;
  background: var(--lapis-deep);
}

.laid i {
  display: block;
  height: 100%;
  background: repeating-linear-gradient(90deg, var(--malachite) 0 9px, transparent 9px 11px);
}

.cursor {
  position: absolute;
  top: 0;
  left: 0;
  width: 3px;
  background: #fff;
  pointer-events: none;
}
</style>

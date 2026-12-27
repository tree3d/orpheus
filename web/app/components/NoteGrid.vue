<script setup lang="ts">
// A loom for notes: time runs across, pitch runs up. Press an empty spot to lay a note, drag one to move it.
import type { Tune } from '~/utils/types'
import { barCount, barTicks } from '~/utils/time'
import { pitchName } from '~/utils/words'
import { chordsOfBar, place, type EditedNote } from '~/utils/notes'

const props = defineProps<{ tune: Tune; notes: EditedNote[]; step: number; position: () => number | null }>()
const emit = defineEmits<{ change: [notes: EditedNote[]]; chords: [bar: number, text: string] }>()

const ROW = 17
const STEPS = { major: [0, 2, 4, 5, 7, 9, 11], minor: [0, 2, 3, 5, 7, 8, 10], dorian: [0, 2, 3, 5, 7, 9, 10], mixolydian: [0, 2, 4, 5, 7, 9, 10] }

const grid = useTemplateRef('grid')
const scroller = useTemplateRef('scroller')
const cursor = useTemplateRef('cursor')
const selected = ref<number | null>(null)

const bar = computed(() => barTicks(props.tune))
const bars = computed(() => barCount(props.tune))
const perTick = computed(() => (props.tune.metre[1] === 8 ? 58 : 50) / 96)
const width = computed(() => bars.value * bar.value * perTick.value)
const fitting = computed(() => {
  const pitches = props.notes.map((n) => n.pitch)
  const [low, high] = pitches.length ? [Math.min(...pitches), Math.max(...pitches)] : [57, 76]
  return { low: low - 5, high: high + 5 }
})
/** The rows as they were when a drag began. If they grew during it, the note would run away from the pointer. */
const held = shallowRef<{ low: number; high: number } | null>(null)
const range = computed(() => held.value ?? fitting.value)

/** New rows at the top push the rest down. Scrolling along keeps the notes where they were on the screen. */
async function inPlace(change: () => void) {
  const before = range.value.high
  change()
  await nextTick()
  window.scrollBy({ top: (range.value.high - before) * ROW, behavior: 'instant' })
}
const tonic = computed(() => {
  const { tonic } = props.tune.key
  return { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 }[tonic[0]!]! + (tonic.endsWith('#') ? 1 : tonic.endsWith('b') ? 11 : 0)
})
const rows = computed(() => {
  const { low, high } = range.value
  return Array.from({ length: high - low + 1 }, (_, i) => {
    const pitch = high - i
    const above = (pitch - tonic.value + 144) % 12
    return { pitch, name: pitchName(pitch, props.tune.key), inKey: STEPS[props.tune.key.mode].includes(above), home: above === 0 }
  })
})
const beats = computed(() => {
  const beat = props.tune.metre[1] === 8 && props.tune.metre[0] % 3 === 0 ? 144 : (4 * 96) / props.tune.metre[1]
  return Array.from({ length: Math.floor((bars.value * bar.value) / beat) + 1 }, (_, i) => ({ x: i * beat * perTick.value, bar: (i * beat) % bar.value === 0 }))
})

const snap = (ticks: number) => Math.floor(ticks / props.step + 1e-6) * props.step
const end = computed(() => bars.value * bar.value)

function spot(event: PointerEvent) {
  const box = grid.value!.getBoundingClientRect()
  return { ticks: (event.clientX - box.left) / perTick.value, pitch: range.value.high - Math.floor((event.clientY - box.top) / ROW) }
}

let drag: { rest: EditedNote[]; note: EditedNote; grip: number; pitch: number; moved: boolean } | null = null

function press(event: PointerEvent) {
  if (event.button !== 0) return
  const { ticks, pitch } = spot(event)
  const hit = props.notes.findIndex((n) => n.pitch === pitch && ticks >= n.at && ticks < n.at + n.dur)
  grid.value!.setPointerCapture(event.pointerId)
  grid.value!.focus({ preventScroll: true })
  held.value = fitting.value
  if (hit >= 0) {
    const note = props.notes[hit]!
    selected.value = note.at
    drag = { rest: props.notes.filter((_, i) => i !== hit), note, grip: ticks - note.at, pitch, moved: false }
    return
  }
  const at = snap(ticks)
  if (at < 0 || at >= end.value) return
  const note = { at, dur: Math.min(props.step, end.value - at), pitch }
  drag = { rest: props.notes, note, grip: 0, pitch, moved: true }
  selected.value = at
  emit('change', place(props.notes, note))
}

function move(event: PointerEvent) {
  if (!drag) return
  const { ticks, pitch } = spot(event)
  const at = Math.max(0, Math.min(snap(ticks - drag.grip + props.step / 2), end.value - drag.note.dur))
  const next = { ...drag.note, at: drag.grip || drag.moved ? at : drag.note.at, pitch: Math.min(100, range.value.high, Math.max(28, range.value.low, drag.note.pitch + pitch - drag.pitch)) }
  if (!drag.moved && next.pitch === drag.note.pitch && Math.abs(next.at - drag.note.at) < props.step) return
  drag.moved = true
  selected.value = next.at
  emit('change', place(drag.rest, next))
}

function release() {
  drag = null
  void inPlace(() => (held.value = null))
}

function onKey(event: KeyboardEvent) {
  const index = props.notes.findIndex((n) => n.at === selected.value)
  const note = props.notes[index]
  if (!note) return
  const rest = props.notes.filter((_, i) => i !== index)
  const change = (next: Partial<EditedNote>) => {
    const moved = { ...note, ...next }
    if (moved.at < 0 || moved.dur < 12 || moved.at + moved.dur > end.value) return
    selected.value = moved.at
    void inPlace(() => emit('change', place(rest, moved)))
  }
  const actions: Record<string, () => void> = {
    ArrowUp: () => change({ pitch: note.pitch + (event.shiftKey ? 12 : 1) }),
    ArrowDown: () => change({ pitch: note.pitch - (event.shiftKey ? 12 : 1) }),
    ArrowLeft: () => change(event.shiftKey ? { dur: note.dur - props.step } : { at: note.at - props.step }),
    ArrowRight: () => change(event.shiftKey ? { dur: note.dur + props.step } : { at: note.at + props.step }),
    Delete: () => {
      selected.value = null
      emit('change', rest)
    },
    Tab: () => (selected.value = props.notes[index + (event.shiftKey ? -1 : 1)]?.at ?? null),
  }
  const action = event.key === 'Backspace' ? actions.Delete : actions[event.key]
  if (!action || (event.key === 'Tab' && !props.notes[index + (event.shiftKey ? -1 : 1)])) return
  event.preventDefault()
  event.stopPropagation()
  action()
}

useEveryFrame(() => {
  const at = props.position()
  if (!cursor.value || !scroller.value) return
  cursor.value.hidden = at === null
  if (at === null) return
  const x = at * 96 * perTick.value
  cursor.value.style.transform = `translateX(${x}px)`
  const view = scroller.value
  if (x < view.scrollLeft || x > view.scrollLeft + view.clientWidth - 140) view.scrollLeft = x - 60
})
</script>

<template>
  <div class="loom">
    <div class="names" aria-hidden="true">
      <span v-for="row in rows" :key="row.pitch" :class="{ home: row.home }">{{ row.inKey ? row.name : '' }}</span>
    </div>
    <div ref="scroller" class="scroller">
      <div :style="{ width: `${width}px` }">
        <div class="chords">
          <label v-for="b in bars" :key="b" :style="{ width: `${bar * perTick}px` }">
            <span>{{ b }}</span>
            <input
              type="text"
              :value="chordsOfBar(tune, b - 1)"
              :aria-label="`Chords in bar ${b}`"
              spellcheck="false"
              @change="emit('chords', b - 1, ($event.target as HTMLInputElement).value)"
            />
          </label>
        </div>
        <div
          ref="grid"
          class="grid"
          tabindex="0"
          role="application"
          aria-label="Notes. Press to add one. With a note picked: arrows move it, Shift with left or right changes its length, Delete removes it."
          :style="{ height: `${rows.length * ROW}px` }"
          @pointerdown="press"
          @pointermove="move"
          @pointerup="release"
          @pointercancel="release"
          @keydown="onKey"
        >
          <i v-for="(row, r) in rows" :key="row.pitch" class="lane" :class="{ out: !row.inKey, home: row.home }" :style="{ top: `${r * ROW}px` }" />
          <i v-for="beat in beats" :key="beat.x" class="beat" :class="{ strong: beat.bar }" :style="{ left: `${beat.x}px` }" />
          <b
            v-for="n in notes"
            :key="n.at"
            class="note"
            :class="{ selected: n.at === selected }"
            :style="{ left: `${n.at * perTick + 1}px`, width: `${n.dur * perTick - 2}px`, top: `${(range.high - n.pitch) * ROW + 1}px` }"
          />
          <div ref="cursor" class="cursor" hidden />
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.loom {
  display: grid;
  grid-template-columns: 34px 1fr;
}

.names {
  padding-top: 52px;
  font-size: 0.8rem;
}

.names span {
  display: block;
  height: 17px;
  line-height: 17px;
  color: #c3cfec;
}

.names .home {
  color: var(--gold);
  font-weight: 700;
}

.scroller {
  overflow-x: auto;
  padding-bottom: 10px;
}

.chords {
  display: flex;
  height: 52px;
}

.chords label {
  flex: none;
  padding-right: 6px;
}

.chords span {
  display: block;
  color: #a9b8e0;
  font-size: 0.76rem;
  line-height: 1;
}

.chords input {
  min-height: 30px;
  height: 30px;
  padding: 0 6px;
  border: 0;
  background: var(--lapis-lit);
  color: var(--stone-lit);
  font-weight: 700;
}

.grid {
  position: relative;
  overflow: hidden;
  background: var(--lapis-deep);
  cursor: crosshair;
  touch-action: pan-x;
  user-select: none;
}

.lane {
  position: absolute;
  inset-inline: 0;
  height: 16px;
  background: #22387f;
}

.lane.out {
  background: #1a2a63;
}

.lane.home {
  background: #35509f;
}

.beat {
  position: absolute;
  inset-block: 0;
  width: 1px;
  background: var(--lapis-deep);
}

.beat.strong {
  width: 3px;
  background: #7f94cf;
}

.note {
  position: absolute;
  height: 15px;
  clip-path: var(--cut-a);
  background: var(--gold);
  cursor: grab;
}

.note.selected {
  background: #fff;
}

.cursor {
  position: absolute;
  inset-block: 0;
  left: 0;
  width: 3px;
  background: #fff;
  pointer-events: none;
}
</style>

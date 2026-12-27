<script setup lang="ts">
import type { Change, Instrument, Tune } from '~/utils/types'
import { api, messageOf } from '~/utils/api'
import { barCount } from '~/utils/time'
import { fromEdited, setChords, toEdited, type EditedNote } from '~/utils/notes'
import { BEASTS, felt, keyName } from '~/utils/words'

const props = defineProps<{ tune: Tune; instrument: Instrument; hasProgress: boolean }>()
const emit = defineEmits<{ saved: [tune: Tune]; removed: [] }>()

const player = usePlayer()
const draftKey = `orpheus-draft-${props.tune.id}`
const restored = sessionStorage.getItem(draftKey)
const draft = shallowRef<Tune>(restored ? JSON.parse(restored) : props.tune)
const undo = shallowRef<Tune[]>([])
const step = ref(48)
const trouble = ref('')
const busy = ref(false)
const removing = ref(false)
const notes = computed(() => toEdited(draft.value.melody))
const changed = computed(() => JSON.stringify({ ...draft.value, updated: 0 }) !== JSON.stringify({ ...props.tune, updated: 0 }))
const notesChanged = computed(
  () => JSON.stringify([draft.value.melody, draft.value.sections, draft.value.metre]) !== JSON.stringify([props.tune.melody, props.tune.sections, props.tune.metre]),
)

const LENGTHS = [
  { ticks: 24, name: 'Sixteenth' },
  { ticks: 32, name: 'Triplet' },
  { ticks: 48, name: 'Eighth' },
  { ticks: 96, name: 'Quarter' },
  { ticks: 144, name: 'Dotted quarter' },
  { ticks: 192, name: 'Half' },
]

let quiet = 0
function set(next: Tune, label = '') {
  // One drag or a run of typing is one thing to undo.
  const now = Date.now()
  if (label !== 'more' || now - quiet > 700) undo.value = [...undo.value.slice(-60), draft.value]
  quiet = now
  draft.value = next
  trouble.value = ''
  player.stop()
}
watch(draft, (tune) => (changed.value ? sessionStorage.setItem(draftKey, JSON.stringify(tune)) : sessionStorage.removeItem(draftKey)))

function back() {
  const last = undo.value.at(-1)
  if (!last) return
  undo.value = undo.value.slice(0, -1)
  draft.value = last
  player.stop()
}

const setNotes = (next: EditedNote[]) => set({ ...draft.value, melody: fromEdited(next) }, 'more')
const change = <K extends keyof Tune>(field: K, value: Tune[K]) => set({ ...draft.value, [field]: value }, 'more')

async function arrange(kind: Change) {
  busy.value = true
  try {
    set(await api.arrange(draft.value, kind))
  } catch (e) {
    trouble.value = messageOf(e)
  } finally {
    busy.value = false
  }
}

const setTempo = (beats: number) => {
  const ratio = draft.value.tempo / felt(draft.value)
  if (beats >= 20 && beats <= 260) change('tempo', Math.round(beats * ratio * 100) / 100)
}

function addBars() {
  const name = String.fromCharCode(65 + (draft.value.sections.length % 26))
  set({ ...draft.value, sections: [...draft.value.sections, { name, bars: 4, times: 1, endings: 0 }] })
}

async function togglePlay() {
  if (player.state.playing || player.state.loading) return player.stop()
  try {
    // The editor shows bars once each, so it plays them that way too.
    const flat = { ...draft.value, sections: draft.value.sections.map((s) => ({ ...s, times: 1, endings: 0 })) }
    const on = { tune: flat, instrument: props.instrument.id, hand: 'free' as const }
    player.load(on, (await api.room(on)).playing)
    player.state.countIn = false
    await player.play()
  } catch (e) {
    trouble.value = messageOf(e)
  }
}

async function save() {
  busy.value = true
  try {
    const saved = await api.save(draft.value)
    undo.value = []
    draft.value = saved
    sessionStorage.removeItem(draftKey)
    emit('saved', saved)
  } catch (e) {
    trouble.value = messageOf(e)
  } finally {
    busy.value = false
  }
}

async function remove() {
  try {
    await api.remove(props.tune.id)
    sessionStorage.removeItem(draftKey)
    emit('removed')
  } catch (e) {
    trouble.value = messageOf(e)
  }
}

async function take(format: 'mid' | 'abc' | 'ly') {
  try {
    saveFile(await api.file({ tune: draft.value, instrument: props.instrument.id, hand: 'free' }, format), `${props.tune.id}.${format}`)
  } catch (e) {
    trouble.value = messageOf(e)
  }
}
</script>

<template>
  <section aria-label="Workshop">
    <div class="wrap facts">
      <label class="field title">
        <span>Title</span>
        <input type="text" maxlength="80" :value="draft.title" @input="change('title', ($event.target as HTMLInputElement).value)" />
      </label>
      <label class="field">
        <span>Beats a minute</span>
        <input type="number" min="20" max="260" :value="felt(draft)" @change="setTempo(Number(($event.target as HTMLInputElement).value))" />
      </label>
      <label class="field">
        <span>Animal</span>
        <select :value="draft.beast" @change="change('beast', ($event.target as HTMLSelectElement).value)">
          <option v-for="beast in BEASTS" :key="beast" :value="beast">{{ beast[0]!.toUpperCase() + beast.slice(1) }}</option>
        </select>
      </label>
      <p class="key">{{ keyName(draft.key) }}, {{ draft.metre.join('/') }}, {{ barCount(draft) }} bars</p>
    </div>

    <div class="on-lapis bench">
      <div class="wrap">
        <div class="keys">
          <div>
            <StoneKey :icon="player.state.playing || player.state.loading ? 'pause' : 'play'" :label="player.state.playing || player.state.loading ? 'Stop' : 'Play'" @click="togglePlay" />
          </div>
          <div role="group" aria-label="Arrange">
            <StoneKey icon="up" label="Higher" hint="Up one semitone" :disabled="busy" @click="arrange({ kind: 'transpose', semitones: 1 })" />
            <StoneKey icon="down" label="Lower" hint="Down one semitone" :disabled="busy" @click="arrange({ kind: 'transpose', semitones: -1 })" />
            <StoneKey icon="simplify" label="Simplify" hint="Keep only the stronger notes" :disabled="busy" @click="arrange({ kind: 'simplify' })" />
            <StoneKey icon="ornament" label="Ornament" hint="Add turns and passing notes" :disabled="busy" @click="arrange({ kind: 'ornament' })" />
            <StoneKey icon="harmony" label="Harmonise" hint="Write a second voice below the melody" :disabled="busy" @click="arrange({ kind: 'harmonise' })" />
            <StoneKey icon="lilt" :label="draft.metre[1] === 8 ? 'Straighten' : 'Make it lilt'" hint="Swap between straight and lilting time" :disabled="busy" @click="arrange({ kind: 'lilt' })" />
          </div>
          <div role="group" aria-label="Take it away">
            <StoneKey icon="download" label="MIDI" hint="Save a MIDI file" @click="take('mid')" />
            <StoneKey icon="simplify" label="ABC" hint="Save as ABC notation" @click="take('abc')" />
            <StoneKey icon="print" label="LilyPond" hint="Save the engraving source" @click="take('ly')" />
          </div>
        </div>
        <div class="lengths">
          <span id="length-name">New notes</span>
          <div class="choices" role="group" aria-labelledby="length-name">
            <button v-for="l in LENGTHS" :key="l.ticks" type="button" class="choice" :aria-pressed="step === l.ticks" @click="step = l.ticks">{{ l.name }}</button>
          </div>
          <button type="button" class="link" @click="addBars">Add four bars</button>
          <button type="button" class="link" :disabled="!undo.length" @click="back">Undo</button>
        </div>
        <p v-if="trouble || player.state.error" class="trouble" role="alert">{{ trouble || player.state.error }}</p>
        <NoteGrid :tune="draft" :notes="notes" :step="step" :position="player.position" @change="setNotes" @chords="(bar, text) => change('chords', setChords(draft, bar, text))" />
        <p class="soft help">Press to lay a note, drag to move it. Arrows nudge the picked note, Shift with left or right changes its length, Delete removes it.</p>
      </div>
    </div>

    <div class="wrap ending">
      <button type="button" class="act" :disabled="!changed || busy" @click="save"><img src="/art/icon-clean.webp" alt="" />Save changes</button>
      <button v-if="changed" type="button" class="link" @click="set(tune)">Go back to the saved tune</button>
      <p v-if="notesChanged && hasProgress" class="soft">The notes have changed, so saving starts this tune's practice progress again.</p>
      <div class="remove">
        <button v-if="!removing" type="button" class="link" @click="removing = true">Delete this tune</button>
        <template v-else>
          <img src="/art/icon-remove.webp" alt="" />
          Its progress and recordings go too.
          <button type="button" class="link" @click="remove">Delete it</button>
          <button type="button" class="link" @click="removing = false">Keep it</button>
        </template>
      </div>
    </div>
  </section>
</template>

<style scoped>
.facts {
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: 14px 22px;
  padding-block: 16px 20px;
}

.title {
  flex: 1 1 300px;
}

.facts input[type='number'] {
  width: 140px;
}

.key {
  padding-bottom: 10px;
}

.bench {
  padding-block: 20px 16px;
}

.keys {
  display: flex;
  flex-wrap: wrap;
  gap: 12px 26px;
}

.keys > div {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}

.lengths {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 16px;
  margin-block: 18px 14px;
}

.lengths .choice {
  color: var(--ink);
}

.lengths .choice[aria-pressed='true'] {
  background: var(--gold);
}

.lengths .link:disabled {
  opacity: 0.45;
}

.trouble {
  margin-bottom: 12px;
}

.help {
  margin-top: 6px;
  font-size: 0.95rem;
}

.ending {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px 24px;
  padding-block: 22px 60px;
}

.remove {
  display: flex;
  align-items: center;
  gap: 14px;
  margin-left: auto;
}

.remove img {
  width: 44px;
}
</style>

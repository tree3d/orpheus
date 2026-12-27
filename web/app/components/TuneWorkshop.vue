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
const justSaved = ref(false)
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
  justSaved.value = removing.value = false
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
  if (!changed.value || busy.value) return
  busy.value = true
  try {
    const saved = await api.save(draft.value)
    undo.value = []
    draft.value = saved
    sessionStorage.removeItem(draftKey)
    justSaved.value = true
    emit('saved', saved)
  } catch (e) {
    trouble.value = messageOf(e)
  } finally {
    busy.value = false
  }
}

function onKey(event: KeyboardEvent) {
  const key = event.key.toLowerCase()
  const target = event.target as HTMLElement
  const typing = target.closest('input, textarea, select')
  if ((event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey) {
    if (key === 's') void save()
    // While typing, Ctrl Z belongs to the text.
    else if (key === 'z' && !typing) back()
    else return
  } else if (key === ' ' && !typing && !target.closest('button, a')) {
    void togglePlay()
  } else return
  event.preventDefault()
}
onMounted(() => window.addEventListener('keydown', onKey))
onBeforeUnmount(() => window.removeEventListener('keydown', onKey))

const keep = useTemplateRef('keep')
async function askToRemove() {
  trouble.value = ''
  removing.value = !removing.value
  await nextTick()
  // The safe answer gets the focus, so a stray Enter deletes nothing.
  keep.value?.focus()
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
        <div class="lengths">
          <span id="length-name">New notes</span>
          <div class="choices" role="group" aria-labelledby="length-name">
            <button v-for="l in LENGTHS" :key="l.ticks" type="button" class="choice" :aria-pressed="step === l.ticks" @click="step = l.ticks">{{ l.name }}</button>
          </div>
          <button type="button" class="link" @click="addBars">Add four bars</button>
        </div>
        <NoteGrid :tune="draft" :notes="notes" :step="step" :position="player.position" @change="setNotes" @chords="(bar, text) => change('chords', setChords(draft, bar, text))" />
        <p class="soft help">Press to lay a note, drag to move it. Arrows nudge the picked note, Shift with left or right changes its length, Delete removes it.</p>
      </div>
    </div>

    <DeckBar>
      <template #status>
        <span v-if="trouble || player.state.error" class="problem" role="alert">{{ trouble || player.state.error }}</span>
        <template v-else-if="removing">
          <b class="sure">Delete this tune?</b>
          <span>Its progress and recordings go too, and there is no undo.</span>
          <button type="button" class="link" @click="remove">Delete it</button>
          <button ref="keep" type="button" class="link" @click="removing = false">Keep it</button>
        </template>
        <template v-else-if="changed">
          <b class="unsaved">Not saved yet.</b>
          <span v-if="notesChanged && hasProgress">The notes have changed, so saving starts this tune's practice progress again.</span>
          <button type="button" class="link" @click="set(tune)">Go back to the saved tune</button>
        </template>
        <span v-else>{{ justSaved ? 'Saved.' : 'Everything is saved.' }}</span>
      </template>
      <div class="group">
        <StoneKey
          large
          :icon="player.state.playing || player.state.loading ? 'pause' : 'play'"
          :label="player.state.playing || player.state.loading ? 'Stop' : 'Play'"
          hint="Play or stop (space)"
          @click="togglePlay"
        />
        <StoneKey large icon="clean" label="Save" hint="Save your changes (Ctrl S)" :urgent="changed" :disabled="!changed || busy" @click="save" />
        <StoneKey icon="again" label="Undo" hint="Take back the last change (Ctrl Z)" :disabled="!undo.length" @click="back" />
      </div>
      <div class="group" role="group" aria-label="Arrange">
        <StoneKey icon="up" label="Higher" hint="Up one semitone" :disabled="busy" @click="arrange({ kind: 'transpose', semitones: 1 })" />
        <StoneKey icon="down" label="Lower" hint="Down one semitone" :disabled="busy" @click="arrange({ kind: 'transpose', semitones: -1 })" />
        <StoneKey icon="simplify" label="Simplify" hint="Keep only the stronger notes" :disabled="busy" @click="arrange({ kind: 'simplify' })" />
        <StoneKey icon="ornament" label="Ornament" hint="Add turns and passing notes" :disabled="busy" @click="arrange({ kind: 'ornament' })" />
        <StoneKey icon="harmony" label="Harmonise" hint="Write a second voice below the melody" :disabled="busy" @click="arrange({ kind: 'harmonise' })" />
        <StoneKey icon="lilt" :label="draft.metre[1] === 8 ? 'Straighten' : 'Make it lilt'" hint="Swap between straight and lilting time" :disabled="busy" @click="arrange({ kind: 'lilt' })" />
      </div>
      <div class="group" role="group" aria-label="Take it away">
        <StoneKey icon="download" label="MIDI" hint="Save a MIDI file" @click="take('mid')" />
        <StoneKey icon="simplify" label="ABC" hint="Save as ABC notation" @click="take('abc')" />
        <StoneKey icon="print" label="LilyPond" hint="Save the engraving source" @click="take('ly')" />
      </div>
      <div class="group">
        <StoneKey icon="remove" label="Delete" hint="Delete this tune. You are asked first" :pressed="removing || undefined" @click="askToRemove" />
      </div>
    </DeckBar>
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

/* The lengths are needed all the way down a tall grid. */
@media (min-width: 900px) and (min-height: 700px) {
  .lengths {
    position: sticky;
    top: 0;
    z-index: 4;
    margin-block: 0 14px;
    padding-block: 10px;
    background: var(--lapis-deep) url('/art/floor-lapis.svg');
  }
}

.unsaved {
  color: var(--gold);
}

.problem {
  padding-inline: 12px;
  background: var(--stone-lit);
  color: var(--ink);
}

.help {
  margin-top: 6px;
  font-size: 0.95rem;
}

.sure {
  color: var(--coral);
}
</style>

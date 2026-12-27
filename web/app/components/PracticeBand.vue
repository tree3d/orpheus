<script setup lang="ts">
import type { Band, Extras, Instrument, Take, Tune } from '~/utils/types'
import { api, messageOf } from '~/utils/api'
import { clock } from '~/utils/time'

const BANDS: { id: Band; name: string; players: string }[] = [
  { id: 'session', name: 'Folk session', players: 'Strummed guitar, bodhrán, bass and a quiet fiddle' },
  { id: 'strings', name: 'Strings', players: 'Cellos, violas, plucked bass and harp' },
  { id: 'cafe', name: 'Café jazz', players: 'Brushed drums, walking bass and soft piano' },
  { id: 'night', name: 'Late night', players: 'Electric piano, soft drums and round bass' },
  { id: 'film', name: 'Film score', players: 'Slow strings, horns, deep drums and harp' },
  { id: 'own', name: 'Your own', players: 'Only what you describe' },
]

const props = defineProps<{ tune: Tune; fitted: Tune; instrument: Instrument; extras: Extras | null }>()
const emit = defineEmits<{ chosen: [] }>()
/** The background to play along with, or nothing for the plain guitar. */
const background = defineModel<string>('background')

const takes = ref<Take[]>([])
const trouble = ref('')
const asking = ref(false)
const making = ref(false)
const band = ref<Band>('session')
const mood = ref('')
const now = ref(Date.now())
const remembered = useLocalStorage<string | null>(`orpheus-background-${props.tune.id}`, null)

/** Bars and chords have to match, or the band would play a different tune from the player. */
const ground = (t: Tune) => JSON.stringify([t.metre, t.tempo, t.key, t.sections, t.chords])
const usable = computed(() => takes.value.filter((t) => t.status.state === 'ready' && ground(t.tune) === ground(props.fitted)))
const others = computed(() => takes.value.filter((t) => t.status.state === 'ready').length - usable.value.length)
const recording = computed(() => takes.value.find((t) => t.status.state === 'recording'))
const failed = computed(() => takes.value.filter((t) => t.status.state === 'failed'))
const chosen = computed(() => usable.value.find((t) => t.id === background.value))

function nameOf(take: Take) {
  if (take.background === 'own') return take.mood
  const name = BANDS.find((b) => b.id === take.background)?.name ?? 'Background'
  return take.mood ? `${name}, ${take.mood}` : name
}
const beat = (take: Take) => take.report?.checks.find((c) => c.name === 'Beat')

async function refresh() {
  try {
    const wasRecording = recording.value?.id
    takes.value = (await api.takes(props.tune.id)).filter((t) => t.background)
    const done = usable.value.find((t) => t.id === wasRecording)
    if (done) choose(done.id)
  } catch (e) {
    trouble.value = messageOf(e)
  }
}

function choose(id: string | undefined) {
  background.value = id
  remembered.value = id ?? null
  emit('chosen')
}

onMounted(async () => {
  await refresh()
  if (usable.value.some((t) => t.id === remembered.value)) background.value = remembered.value!
})
// Another instrument can need another key, and an edited tune other chords.
watch([usable, () => props.fitted], () => {
  if (background.value && !chosen.value) background.value = undefined
  else if (!background.value && usable.value.some((t) => t.id === remembered.value)) background.value = remembered.value!
})

let timer = 0
watch(recording, (on) => {
  window.clearInterval(timer)
  if (!on) return
  let ticks = 0
  timer = window.setInterval(() => {
    now.value = Date.now()
    if (++ticks % 3 === 0) void refresh()
  }, 1000)
})
onBeforeUnmount(() => window.clearInterval(timer))

async function record() {
  asking.value = true
  trouble.value = ''
  try {
    await api.record(props.tune.id, { instrument: props.instrument.id, background: band.value, mood: mood.value, seed: Math.floor(Math.random() * 1e6) })
    now.value = Date.now()
    making.value = false
    await refresh()
  } catch (e) {
    trouble.value = messageOf(e)
  } finally {
    asking.value = false
  }
}

async function remove(take: Take) {
  if (background.value === take.id) choose(undefined)
  await api.removeTake(props.tune.id, take.id).catch((e) => (trouble.value = messageOf(e)))
  await refresh()
}
</script>

<template>
  <section class="wrap band" aria-label="Backing">
    <div class="row">
      <h2>Play along with</h2>
      <div class="choices" role="group" aria-label="Play along with">
        <button type="button" class="choice" :aria-pressed="!chosen" @click="choose(undefined)">Plain guitar</button>
        <button v-for="take in usable" :key="take.id" type="button" class="choice" :aria-pressed="take.id === chosen?.id" @click="choose(take.id)">
          {{ nameOf(take) }}
        </button>
      </div>
      <button v-if="!recording" type="button" class="link" :aria-expanded="making" @click="making = !making">
        {{ making ? 'Not now' : 'Record a background' }}
      </button>
    </div>

    <p v-if="recording" role="status">
      <b>{{ nameOf(recording) }}</b> is being recorded, {{ clock((now - recording.created) / 1000) }} so far. You can practise meanwhile.
    </p>
    <p v-if="chosen" class="soft">
      {{ beat(chosen)?.detail }}
      <button type="button" class="link" @click="remove(chosen)">Delete this background</button>
    </p>
    <p v-for="take in failed" :key="take.id" class="soft">
      {{ nameOf(take) }} didn't work out. {{ take.status.state === 'failed' ? take.status.reason : '' }}
      <button type="button" class="link" @click="remove(take)">Clear</button>
    </p>
    <p v-if="others" class="soft">{{ others }} more can't be used here: made in another key, or before the tune changed.</p>
    <p v-if="trouble"><span class="trouble" role="alert">{{ trouble }}</span></p>

    <form v-if="making && extras?.yue2.ready" @submit.prevent="record">
      <p>A band plays the chords of this tune and leaves the melody to you. It keeps up when you slow down or loop.</p>
      <fieldset>
        <legend>Who plays</legend>
        <label v-for="b in BANDS" :key="b.id" :class="{ on: band === b.id }">
          <input v-model="band" type="radio" name="band" :value="b.id" />
          <b>{{ b.name }}</b>
          <span>{{ b.players }}</span>
        </label>
      </fieldset>
      <div class="ask">
        <label class="field">
          <span>{{ band === 'own' ? 'What should it sound like?' : 'Mood, if you like' }}</span>
          <input v-model="mood" type="text" maxlength="300" :required="band === 'own'" :placeholder="band === 'own' ? 'hammered dulcimer, hand drums, low drone' : 'warm and hopeful'" />
        </label>
        <button class="act" :disabled="asking"><img src="/art/icon-recording.webp" alt="" />Record it</button>
      </div>
    </form>
    <p v-else-if="making">{{ extras ? extras.yue2.detail : 'Looking for YuE2…' }}</p>
  </section>
</template>

<style scoped>
.band {
  display: grid;
  gap: 8px;
  padding-bottom: 16px;
}

.row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 22px;
}

h2 {
  font: inherit;
  font-weight: 700;
}

.choice {
  max-width: 30ch;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

form {
  display: grid;
  gap: 14px;
  padding-top: 6px;
}

fieldset {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(190px, 1fr));
  gap: 6px;
  margin: 0;
  padding: 0;
  border: 0;
}

legend {
  padding: 0 0 6px;
}

fieldset label {
  position: relative;
  display: grid;
  align-content: start;
  gap: 2px;
  min-height: 82px;
  padding: 12px 16px;
  clip-path: var(--cut-a);
  background: var(--stone-lit);
  cursor: pointer;
}

fieldset label:nth-of-type(even) {
  clip-path: var(--cut-b);
}

fieldset label.on {
  background: var(--lapis);
  color: #fff;
}

fieldset span {
  font-size: 0.92rem;
  line-height: 1.3;
}

/* The whole stone is the control. */
fieldset input {
  position: absolute;
  inset: 0;
  margin: 0;
  opacity: 0;
  cursor: pointer;
}

fieldset label:has(:focus-visible) {
  outline: 3px solid var(--gold);
  outline-offset: -5px;
}

.ask {
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: 14px 20px;
}

.ask .field {
  flex: 1 1 260px;
  max-width: 520px;
}
</style>

<script setup lang="ts">
import type { Extras, Instrument, Level, Room, Take, Tune } from '~/utils/types'
import { api, messageOf } from '~/utils/api'
import { clock } from '~/utils/time'

const props = defineProps<{ tune: Tune; instrument: Instrument; instruments: Instrument[]; extras: Extras | null }>()

const level = defineModel<Level>('level', { required: true })
const takes = ref<Take[]>([])
const mood = ref('')
const trouble = ref('')
const asking = ref(false)
const now = ref(Date.now())
const open = shallowRef<{ take: Take; room: Room } | null>(null)
const playing = ref(false)
const time = ref(0)
const sound = useTemplateRef('sound')

const recording = computed(() => takes.value.some((t) => t.status.state === 'recording'))
const nameOf = (id: string) => props.instruments.find((i) => i.id === id)?.name ?? id

async function refresh() {
  try {
    // Backgrounds live in the practice room, where they are played along to.
    takes.value = (await api.takes(props.tune.id)).filter((t) => !t.background)
  } catch (e) {
    trouble.value = messageOf(e)
  }
}
onMounted(refresh)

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
    await api.record(props.tune.id, { instrument: props.instrument.id, mood: mood.value, level: level.value, seed: Math.floor(Math.random() * 1e6) })
    now.value = Date.now()
    await refresh()
  } catch (e) {
    trouble.value = messageOf(e)
  } finally {
    asking.value = false
  }
}

async function listen(take: Take) {
  if (open.value?.take.id === take.id) {
    if (playing.value) sound.value?.pause()
    else void sound.value?.play()
    return
  }
  try {
    open.value = { take, room: await api.room({ tune: take.tune, instrument: take.instrument, hand: 'free', level: take.level }) }
    await nextTick()
    await sound.value?.play()
  } catch (e) {
    trouble.value = messageOf(e)
  }
}

async function judge(take: Take, kept: boolean) {
  await api.judge(props.tune.id, take.id, take.kept === kept ? null : kept).catch((e) => (trouble.value = messageOf(e)))
  await refresh()
}

async function remove(take: Take) {
  if (open.value?.take.id === take.id) open.value = null
  await api.removeTake(props.tune.id, take.id).catch((e) => (trouble.value = messageOf(e)))
  await refresh()
}

/** From seconds in the recording to a place in the score, by way of the bars the server found. */
function position(): number | null {
  const [current, element] = [open.value, sound.value]
  const starts = current?.take.report?.bar_starts
  if (!starts?.length || !element || (element.paused && element.currentTime === 0)) return null
  const at = element.currentTime
  const next = starts.findIndex((s) => s > at)
  if (next === 0) return 0
  if (next < 0) return null
  const [from, to] = [starts[next - 1]!, starts[next]!]
  return (next - 1 + (at - from) / (to - from)) * current!.room.playing.bar_length
}

/** Pressing a bar goes to the first time it is played. */
function jump(bar: number) {
  const current = open.value
  const start = current?.take.report?.bar_starts[current.room.playing.bars.indexOf(bar)]
  if (sound.value && start !== undefined) sound.value.currentTime = start + 0.01
}
</script>

<template>
  <section aria-label="Recordings">
    <div class="wrap ask">
      <div>
        <h2>Hear it played</h2>
        <p>
          YuE2 performs the score the way a solo player would, picking the chord under long notes. If a cello or fiddle creeps in, Orpheus has that part played
          again, so a take can need several minutes. Every take is different, and you can't slow it down or mute a part.
        </p>
      </div>
      <form v-if="extras?.yue2.ready" @submit.prevent="record">
        <div class="choices" role="group" aria-label="Level">
          <button class="choice" type="button" :aria-pressed="level === 'basic'" @click="level = 'basic'">Basic</button>
          <button
            class="choice"
            type="button"
            :aria-pressed="level === 'intermediate'"
            :disabled="!tune.chords.length"
            title="With bass and chords. They are recorded as a second take and laid under the melody, so it takes about twice as long."
            @click="level = 'intermediate'"
          >
            Intermediate
          </button>
        </div>
        <label class="field">
          <span>Mood, if you like</span>
          <input v-model="mood" type="text" maxlength="300" placeholder="warm and lilting" />
        </label>
        <button class="act" :disabled="asking"><img src="/art/icon-recording.webp" alt="" />Record on {{ instrument.name.toLowerCase() }}</button>
      </form>
      <p v-else class="trouble">{{ extras ? extras.yue2.detail : 'Looking for YuE2…' }} Everything else works without it.</p>
    </div>

    <p v-if="trouble" class="wrap"><span class="trouble" role="alert">{{ trouble }}</span></p>

    <ul class="wrap takes">
      <li v-for="take in takes" :key="take.id" :class="{ open: open?.take.id === take.id }">
        <StoneKey
          :icon="open?.take.id === take.id && playing ? 'pause' : 'play'"
          :label="open?.take.id === take.id && playing ? 'Pause' : 'Play'"
          :disabled="take.status.state !== 'ready'"
          @click="listen(take)"
        />
        <div class="about">
          <h3>{{ nameOf(take.instrument) }}{{ take.level === 'intermediate' ? ' with bass and chords' : '' }}, take {{ take.seed }}</h3>
          <p v-if="take.status.state === 'recording'" role="status">Recording… {{ clock((now - take.created) / 1000) }} so far. There is no way to tell how far along it is.</p>
          <p v-else-if="take.status.state === 'failed'">{{ take.status.reason }}</p>
          <ul v-else class="checks">
            <li v-for="check in take.report?.checks" :key="check.name" :class="check.verdict">
              <b>{{ check.name }}</b> {{ check.detail }}
            </li>
          </ul>
        </div>
        <div class="verdicts">
          <template v-if="take.status.state === 'ready'">
            <button type="button" class="choice" :aria-pressed="take.kept === true" @click="judge(take, true)">Sounds good</button>
            <button type="button" class="choice" :aria-pressed="take.kept === false" @click="judge(take, false)">Not this one</button>
          </template>
          <button v-if="take.status.state !== 'recording'" type="button" class="link" @click="remove(take)">Delete</button>
        </div>
      </li>
    </ul>

    <div v-if="open" class="on-lapis follow">
      <div class="wrap">
        <audio
          ref="sound"
          :key="open.take.id"
          :src="api.takeSound(tune.id, open.take.id)"
          @play="playing = true"
          @pause="playing = false"
          @timeupdate="time = ($event.target as HTMLAudioElement).currentTime"
        />
        <p v-if="!open.take.report?.bar_starts.length" class="soft">This take strays too far from the score to follow it.</p>
        <p v-else class="soft">Press a bar to jump there.</p>
        <TileFloor
          :room="open.room"
          :instrument="instruments.find((i) => i.id === open!.take.instrument)!"
          :position="position"
          @pick="(range) => jump(range.from)"
        />
      </div>
    </div>

    <DeckBar v-if="open">
      <template #status>{{ nameOf(open.take.instrument) }}, take {{ open.take.seed }}</template>
      <div class="group">
        <StoneKey large :icon="playing ? 'pause' : 'play'" :label="playing ? 'Pause' : 'Play'" @click="listen(open.take)" />
      </div>
      <label class="seek">
        <span>{{ clock(time) }}</span>
        <input
          type="range"
          min="0"
          step="0.1"
          :max="open.take.report?.seconds ?? 0"
          :value="time"
          aria-label="Place in the recording"
          @input="sound!.currentTime = Number(($event.target as HTMLInputElement).value)"
        />
        <span>{{ clock(open.take.report?.seconds ?? 0) }}</span>
      </label>
    </DeckBar>
  </section>
</template>

<style scoped>
.ask {
  display: grid;
  grid-template-columns: 1fr 1fr;
  align-items: end;
  gap: 20px 48px;
  padding-block: 26px;
}

.ask p {
  max-width: 62ch;
  margin-top: 8px;
}

form {
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: 12px;
}

form .field {
  flex: 1 1 200px;
}

.takes {
  display: grid;
  gap: 6px;
  padding-block: 0 30px;
  list-style: none;
}

.takes > li {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px 20px;
  padding: 12px 16px 12px 12px;
  background: var(--stone-dim);
}

.takes > li.open {
  background: #c2d2e8;
}

.about {
  flex: 1 1 320px;
}

.checks {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(290px, 1fr));
  gap: 0 24px;
  margin: 2px 0 0;
  padding: 0;
  list-style: none;
  font-size: 0.95rem;
}

.checks li::before {
  content: '';
  display: inline-block;
  width: 13px;
  height: 13px;
  margin-right: 8px;
  vertical-align: -1px;
  clip-path: var(--cut-a);
  background: var(--malachite-deep);
}

.checks .doubtful::before {
  background: var(--gold);
}

.checks .bad::before {
  background: var(--coral-deep);
}

.verdicts {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 5px;
}

.verdicts .link {
  margin-left: 12px;
}

.follow {
  padding-block: 22px 30px;
}

.seek {
  display: grid;
  grid-template-columns: auto 1fr auto;
  align-items: center;
  flex: 1;
  gap: 16px;
  align-self: center;
  min-width: 210px;
  max-width: 820px;
  font-weight: 700;
}

.follow .soft {
  margin-bottom: 26px;
}

@media (max-width: 820px) {
  .ask {
    grid-template-columns: 1fr;
  }
}
</style>

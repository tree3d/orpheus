<script setup lang="ts">
import type { Mode, Tune } from '~/utils/types'
import { api, messageOf } from '~/utils/api'
import { clock } from '~/utils/time'
import { felt, keyName, noteName, originName } from '~/utils/words'

// 1 is the accent, 0 a lighter beat: how each dance is counted.
const FOLK_DANCES = [
  { id: 'jig', name: 'Jig', feel: 'Quick, in threes', beats: [1, 0, 0, 1, 0, 0] },
  { id: 'reel', name: 'Reel', feel: 'Quick, in fours', beats: [1, 0, 0, 0, 1, 0, 0, 0] },
  { id: 'waltz', name: 'Waltz', feel: 'Turning, in three', beats: [1, 0, 0] },
  { id: 'air', name: 'Air', feel: 'Slow and free', beats: [1, 0, 0, 0] },
  { id: 'lullaby', name: 'Lullaby', feel: 'Slow, rocking', beats: [1, 0, 0, 1, 0, 0] },
  { id: 'slipjig', name: 'Slip jig', feel: 'Quick, three threes', beats: [1, 0, 0, 1, 0, 0, 1, 0, 0] },
  { id: 'hornpipe', name: 'Hornpipe', feel: 'Dotted, in fours', beats: [1, 0, 0, 0, 1, 0, 0, 0] },
]
const BAROQUE_DANCES = [
  { id: 'prelude', name: 'Prelude', feel: 'Broken chords', beats: [1, 0, 0, 0, 1, 0, 0, 0] },
  { id: 'reel', name: 'Allemande', feel: 'Running, in fours', beats: [1, 0, 0, 0, 1, 0, 0, 0] },
  { id: 'waltz', name: 'Minuet', feel: 'Poised, in three', beats: [1, 0, 0] },
  { id: 'sarabande', name: 'Sarabande', feel: 'Slow, leaning on two', beats: [0, 1, 0] },
  { id: 'gavotte', name: 'Gavotte', feel: 'Steady, in fours', beats: [1, 0, 1, 0] },
  { id: 'bourree', name: 'Bourrée', feel: 'Quick: long, short, short', beats: [1, 0, 0, 1, 0, 0] },
  { id: 'jig', name: 'Gigue', feel: 'Leaping, in threes', beats: [1, 0, 0, 1, 0, 0] },
]
const SCENES = [
  { id: 'aria', name: 'Aria', feel: 'Slow, singing', beats: [1, 0, 0, 0] },
  { id: 'lament', name: 'Lament', feel: 'Slow, over a falling bass', beats: [1, 0, 0] },
  { id: 'barcarolle', name: 'Barcarolle', feel: 'Rocking on dark water', beats: [1, 0, 0, 1, 0, 0] },
  { id: 'storm', name: 'Storm', feel: 'Fast, in fours', beats: [1, 0, 0, 0, 1, 0, 0, 0] },
  { id: 'overture', name: 'Overture', feel: 'One idea that keeps growing', beats: [1, 0, 1, 0] },
]
const STYLES = [
  { id: 'folk', name: 'Folk', feel: 'A theme, its answer, and a higher turn', dances: FOLK_DANCES },
  { id: 'baroque', name: 'Baroque', feel: 'Two voices in one line, through several keys', dances: BAROQUE_DANCES },
  { id: 'opera', name: 'Opera', feel: 'Quiet suspense, then dramatic uprisings', dances: SCENES },
  { id: 'plain', name: 'Plain', feel: 'A few simple rules', dances: FOLK_DANCES.slice(0, 5) },
]
// For starting with empty bars. The rest are in 4/4.
const METRES: Record<string, [number, number]> = { waltz: [3, 4], sarabande: [3, 4], lament: [3, 4], barcarolle: [6, 8], jig: [6, 8], lullaby: [6, 8], slipjig: [9, 8] }
const TONICS = ['C', 'D', 'E', 'F', 'G', 'A', 'Bb']
const MODES: { id: Mode; feel: string }[] = [
  { id: 'major', feel: 'bright' },
  { id: 'mixolydian', feel: 'bright, earthy' },
  { id: 'dorian', feel: 'dark, hopeful' },
  { id: 'minor', feel: 'dark' },
]

const router = useRouter()
const { instrument, ready } = useInstruments()
const extras = useExtras()
const player = usePlayer()
player.state.countIn = false

const way = ref<'sketch' | 'describe' | 'abc'>('sketch')
const style = ref('folk')
const dance = ref('jig')
const tonic = ref('A')
const mode = ref<Mode>('minor')
const dances = computed(() => STYLES.find((s) => s.id === style.value)!.dances)
const modes = computed(() => (style.value === 'baroque' || style.value === 'opera' ? MODES.filter((m) => m.id === 'major' || m.id === 'minor') : MODES))
// Keep the choices on the page true when a style doesn't have the one that was picked.
watch(style, () => {
  if (!dances.value.some((d) => d.id === dance.value)) dance.value = dances.value[0]!.id
  if (!modes.value.some((m) => m.id === mode.value)) mode.value = mode.value === 'dorian' ? 'minor' : 'major'
})
const busy = ref(55)
const contrast = ref(55)
const prompt = ref('')
const abc = ref('')
const drafts = shallowRef<{ key: string; tune: Tune }[]>([])
const current = ref('')
const trouble = ref('')
const waiting = ref(false)
const waited = ref(0)

const add = (tunes: Tune[]) => {
  drafts.value = [...tunes.map((tune) => ({ key: crypto.randomUUID(), tune })), ...drafts.value].slice(0, 40)
}

async function run(work: () => Promise<Tune[]>) {
  trouble.value = ''
  waiting.value = true
  waited.value = 0
  const timer = window.setInterval(() => waited.value++, 1000)
  try {
    add(await work())
  } catch (e) {
    trouble.value = messageOf(e)
  } finally {
    window.clearInterval(timer)
    waiting.value = false
  }
}

const seed = () => Math.floor(Math.random() * 1_000_000)
const sketch = () =>
  run(async () => {
    await ready
    return api.sketch({
      style: style.value,
      dance: dance.value,
      key: { tonic: tonic.value, mode: mode.value },
      busy: busy.value / 100,
      contrast: contrast.value / 100,
      seed: seed(),
      count: 4,
      instrument: instrument.value!.id,
    })
  })
const describe = () =>
  run(async () => {
    const tune = await api.plan(prompt.value, seed())
    return [{ ...tune, title: prompt.value.trim().slice(0, 60) }]
  })
const readAbc = () => run(async () => [await api.readAbc(abc.value)])
const blank = () => {
  const key = { tonic: tonic.value, mode: mode.value }
  void keep({
    id: '',
    title: 'Untitled',
    beast: 'owl',
    origin: { kind: 'written' },
    metre: METRES[dance.value] ?? [4, 4],
    tempo: 100,
    key,
    sections: [{ name: 'A', bars: 8, times: 1, endings: 0 }],
    melody: [],
    harmony: [],
    chords: [],
    updated: 0,
  })
}

async function listen(draft: { key: string; tune: Tune }) {
  const wasThis = current.value === draft.key && (player.state.playing || player.state.loading)
  player.stop()
  if (wasThis) return
  current.value = draft.key
  try {
    await ready
    const on = { tune: draft.tune, instrument: instrument.value!.id, hand: 'free' as const }
    player.load(on, (await api.room(on)).playing)
    await player.play()
  } catch (e) {
    trouble.value = messageOf(e)
  }
}

async function keep(tune: Tune) {
  try {
    const kept = await api.keep(tune)
    await router.push(`/tune/${kept.id}`)
  } catch (e) {
    trouble.value = messageOf(e)
  }
}

const isOn = (key: string) => current.value === key && (player.state.playing || player.state.loading)
</script>

<template>
  <main class="wrap page">
    <section class="ask" aria-labelledby="compose-title">
      <h1 id="compose-title">Compose</h1>
      <div class="choices ways" role="tablist" aria-label="How to begin">
        <button type="button" role="tab" class="choice" :aria-selected="way === 'sketch'" @click="way = 'sketch'">Sketch</button>
        <button type="button" role="tab" class="choice" :aria-selected="way === 'describe'" @click="way = 'describe'">Describe</button>
        <button type="button" role="tab" class="choice" :aria-selected="way === 'abc'" @click="way = 'abc'">Paste ABC</button>
      </div>

      <form v-if="way === 'sketch'" @submit.prevent="sketch">
        <div class="field">
          <span id="style-name">Style</span>
          <div class="dances styles" role="group" aria-labelledby="style-name">
            <button v-for="s in STYLES" :key="s.id" type="button" class="choice dance" :aria-pressed="style === s.id" @click="style = s.id">
              <b>{{ s.name }}</b>
              <span>{{ s.feel }}</span>
            </button>
          </div>
        </div>
        <div class="field">
          <span id="dance-name">{{ style === 'opera' ? 'Scene' : 'Dance' }}</span>
          <div class="dances" role="group" aria-labelledby="dance-name">
            <button v-for="d in dances" :key="d.id" type="button" class="choice dance" :aria-pressed="dance === d.id" @click="dance = d.id">
              <b>{{ d.name }}</b>
              <span>{{ d.feel }}</span>
              <span class="beats" aria-hidden="true"><i v-for="(b, i) in d.beats" :key="i" :class="{ strong: b }" /></span>
            </button>
          </div>
        </div>
        <div class="field">
          <span id="tonic-name">Home note</span>
          <div class="choices" role="group" aria-labelledby="tonic-name">
            <button v-for="t in TONICS" :key="t" type="button" class="choice" :aria-pressed="tonic === t" @click="tonic = t">{{ noteName(t) }}</button>
          </div>
        </div>
        <div class="field">
          <span id="mode-name">Colour</span>
          <div class="choices" role="group" aria-labelledby="mode-name">
            <button v-for="m in modes" :key="m.id" type="button" class="choice" :aria-pressed="mode === m.id" @click="mode = m.id">
              <b>{{ m.id[0]!.toUpperCase() + m.id.slice(1) }}</b> {{ m.feel }}
            </button>
          </div>
        </div>
        <div class="field">
          <label for="busy">How many notes</label>
          <div class="slider">
            <img src="/art/icon-slower.webp" alt="Few" />
            <input id="busy" v-model.number="busy" type="range" min="0" max="100" />
            <img src="/art/icon-faster.webp" alt="Many" />
          </div>
        </div>
        <div v-if="style !== 'plain'" class="field">
          <label for="contrast">{{ style === 'opera' ? 'Tension' : 'Light and shade' }}</label>
          <div class="slider">
            <span>{{ style === 'opera' ? 'Subtle' : 'Even' }}</span>
            <input id="contrast" v-model.number="contrast" type="range" min="0" max="100" />
            <span>Dramatic</span>
          </div>
        </div>
        <div class="go">
          <button class="act" :disabled="waiting"><img src="/art/icon-compose.webp" alt="" />Sketch four tunes</button>
          <button type="button" class="link" @click="blank">Start with empty bars</button>
        </div>
      </form>

      <form v-else-if="way === 'describe'" @submit.prevent="describe">
        <p v-if="!extras?.yue2.ready" class="trouble">{{ extras ? extras.yue2.detail : 'Looking for YuE2…' }} Sketches work without it.</p>
        <label class="field">
          <span>What should it be like?</span>
          <textarea v-model="prompt" rows="4" maxlength="600" placeholder="A slow haunting Irish air for octave mandolin, minor key, 70 BPM" />
        </label>
        <p class="soft">YuE2 drafts a score you can change. No sound is recorded yet.</p>
        <div class="go">
          <button class="act" :disabled="waiting || !prompt.trim() || !extras?.yue2.ready"><img src="/art/icon-compose.webp" alt="" />Draft a score</button>
          <span v-if="waiting" role="status">Writing, {{ clock(waited) }}. Most drafts take 7 to 20 seconds.</span>
        </div>
      </form>

      <form v-else @submit.prevent="readAbc">
        <label class="field">
          <span>ABC notation</span>
          <textarea v-model="abc" rows="11" spellcheck="false" class="abc" placeholder="X:1&#10;T:My tune&#10;M:6/8&#10;L:1/8&#10;K:G&#10;|:G3 GAB|A3 ABd|…" />
        </label>
        <p class="soft">One melody at a time. Chord names in quotes become the backing.</p>
        <div class="go">
          <button class="act" :disabled="waiting || !abc.trim()"><img src="/art/icon-melody.webp" alt="" />Read this tune</button>
        </div>
      </form>
      <p v-if="trouble || player.state.error" class="trouble" role="alert">{{ trouble || player.state.error }}</p>
    </section>

    <section class="drafts on-lapis" aria-label="Drafts">
      <p v-if="!drafts.length" class="empty">
        <img src="/art/beast-owl.webp" alt="" />
        <span>Drafts appear here. Listen to each, and keep the ones worth learning.</span>
      </p>
      <ul v-else>
        <li v-for="draft in drafts" :key="draft.key" :class="{ on: isOn(draft.key) }">
          <StoneKey :icon="isOn(draft.key) ? 'pause' : 'play'" :label="isOn(draft.key) ? 'Stop' : 'Play'" @click="listen(draft)" />
          <div class="draft">
            <h3>{{ draft.tune.title }}</h3>
            <p class="soft">{{ keyName(draft.tune.key) }}, {{ draft.tune.metre.join('/') }}, {{ felt(draft.tune) }} beats a minute. {{ originName(draft.tune) }}</p>
            <div class="shape"><TuneStrip :tune="draft.tune" /></div>
          </div>
          <button type="button" class="act" @click="keep(draft.tune)">Keep</button>
        </li>
      </ul>
    </section>
  </main>
</template>

<style scoped>
.page {
  display: grid;
  grid-template-columns: minmax(0, 5fr) minmax(0, 7fr);
  align-items: start;
  gap: 32px clamp(28px, 4vw, 60px);
  padding-block: 34px 70px;
}

.ways {
  margin-block: 16px 26px;
}

form {
  display: grid;
  gap: 22px;
}

.dances {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
  gap: 5px;
}

.styles {
  grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
}

.dance {
  display: grid;
  gap: 1px;
  padding: 10px 14px 12px;
  line-height: 1.2;
  text-align: left;
}

.dance b {
  font-size: 1.1rem;
}

.dance span {
  font-size: 0.92rem;
}

.beats {
  display: flex;
  align-items: end;
  gap: 3px;
  height: 18px;
  margin-top: 6px;
}

.beats i {
  width: 11px;
  height: 9px;
  background: var(--mortar);
}

.beats .strong {
  height: 18px;
  background: var(--coral);
}

.slider {
  display: flex;
  align-items: center;
  gap: 14px;
}

.slider img {
  width: 46px;
}

.go {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px 22px;
}

.abc {
  font-family: ui-monospace, Consolas, monospace;
  font-size: 0.86rem;
}

.ask > .trouble {
  margin-top: 18px;
}

.drafts {
  min-height: 420px;
  padding: clamp(14px, 2vw, 26px);
}

.empty {
  display: grid;
  justify-items: center;
  gap: 24px;
  padding-block: 40px;
  text-align: center;
}

.empty img {
  width: 230px;
  border-radius: 50%;
  box-shadow: 0 0 0 6px var(--gold);
}

.empty span {
  max-width: 32ch;
}

.drafts ul {
  display: grid;
  gap: 20px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.drafts li {
  display: grid;
  grid-template-columns: auto 1fr auto;
  align-items: center;
  gap: 16px;
}

.draft {
  min-width: 0;
}

.draft h3 {
  overflow: hidden;
  font-size: 1.15rem;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.draft p {
  font-size: 0.92rem;
}

.shape {
  height: 92px;
  margin-top: 6px;
  background: var(--lapis-deep);
}

li.on .shape {
  box-shadow: 0 0 0 2px var(--gold);
}

.drafts .act {
  padding-inline: 20px;
}

@media (max-width: 940px) {
  .page {
    grid-template-columns: 1fr;
  }
}

@media (max-width: 520px) {
  .drafts li {
    grid-template-columns: auto 1fr;
  }

  .drafts .act {
    grid-column: 2;
    justify-self: start;
  }
}
</style>

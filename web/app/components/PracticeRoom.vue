<script setup lang="ts">
import type { Extras, Hand, Instrument, Level, PlayedNote, Progress, Room, StemName, Tune } from '~/utils/types'
import { api, messageOf } from '~/utils/api'
import { Listener } from '~/utils/hearing'
import { playedRange, type BarRange } from '~/utils/range'
import { chordName, felt, playerOf, plural } from '~/utils/words'

const props = defineProps<{ tune: Tune; instrument: Instrument; progress: Progress | null; extras: Extras | null }>()
const emit = defineEmits<{ progress: [progress: Progress] }>()
const level = defineModel<Level>('level', { required: true })

const player = usePlayer({ mixer: true })
const ear = useEar()
const room = shallowRef<Room | null>(null)
const trouble = ref('')
const view = useLocalStorage<'tiles' | 'score'>('orpheus-view', 'tiles')
const hand = useLocalStorage<Hand>('orpheus-hand', 'free')
const canPrint = computed(() => !!props.extras?.lilypond)
const background = ref<string>()
const picked = ref<BarRange | null>(null)
const missed = ref(new Set<number>())
/** The last complete pass, waiting for the player's own verdict. */
const unjudged = ref<{ bars: number[]; pace: number } | null>(null)
const verdict = ref('')

const parts = computed(() =>
  (
    [
      { stem: 'melody', label: 'Melody', hint: 'Hear the melody, or mute it to play it yourself (M)' },
      { stem: 'harmony', label: 'Harmony', hint: 'Hear the second voice' },
      { stem: 'backing', label: 'Backing', hint: 'Hear the backing (B)' },
      { stem: 'click', label: 'Click', hint: 'Hear the beat all the way through (K)' },
    ] satisfies { stem: StemName; label: string; hint: string }[]
  ).filter((p) => p.stem !== 'harmony' || room.value?.tune.harmony.length),
)

const barsText = (range: BarRange) => (range.from === range.to ? `Bar ${range.from + 1}` : `Bars ${range.from + 1} to ${range.to + 1}`)

let opening = 0
async function open() {
  const mine = ++opening
  trouble.value = ''
  try {
    const on = { tune: props.tune, instrument: props.instrument.id, hand: hand.value, level: level.value }
    const next = await api.room(on)
    if (mine !== opening) return
    room.value = next
    player.load({ ...on, background: background.value }, next.playing)
    missed.value = new Set()
    unjudged.value = null
    verdict.value = ''
    applyRange()
  } catch (e) {
    if (mine === opening) trouble.value = messageOf(e)
  }
}
watch([() => props.tune, () => props.instrument.id, hand, level], open, { immediate: true })
watch(background, (id) => player.setBackground(id))

function applyRange() {
  if (!room.value) return
  const order = room.value.playing.bars
  const range = playedRange(order, picked.value)
  // Without the loop, picked bars are a place to start from rather than all there is to play.
  player.setRange(player.state.loop ? range : { from: range.from, to: order.length })
}

let settling = 0
function pick(range: BarRange | null) {
  picked.value = range
  // Dragging picks many ranges in a row; only the last one should restart the music.
  window.clearTimeout(settling)
  settling = window.setTimeout(applyRange, 180)
}

/** Loops one bar, starting a step above the best clean pass so far, and never faster than it needs. */
function drill(bar: number) {
  player.state.loop = true
  setPace(Math.max(60, (props.progress?.best[bar] ?? 0) + 10))
  pick({ from: bar, to: bar })
}

function toggleLoop() {
  player.state.loop = !player.state.loop
  applyRange()
}

function togglePlay() {
  if (player.state.playing || player.state.loading) return player.stop()
  verdict.value = ''
  missed.value = new Set()
  listener = null
  void player.play()
}

function setPace(pace: number) {
  void player.setPace(Math.min(100, Math.max(50, pace)))
}

// --- Listening ---------------------------------------------------------------------------------------------

let listener: Listener | null = null
let listeningFrom = -1
let melodyBefore = true

async function toggleEar() {
  if (ear.state.open) {
    ear.close()
    player.state.parts.melody = melodyBefore
    listener = null
    return
  }
  // The melody would be graded instead of the player if it came out of the speakers.
  melodyBefore = player.state.parts.melody
  if (await ear.open()) player.state.parts.melody = false
}
onBeforeUnmount(() => {
  if (ear.state.open) player.state.parts.melody = melodyBefore
})

function notesOf(from: number, to: number): PlayedNote[] {
  const { bar_length, notes } = room.value!.playing
  return notes.filter((n) => n.at >= from * bar_length - 1e-6 && n.at < to * bar_length - 1e-6)
}

let currentRange = { from: 0, to: 0 }
useEveryFrame(() => {
  if (!ear.state.open || !room.value || !player.state.playing || player.state.counting) return
  const at = player.position()
  if (at === null) return
  if (!listener) {
    const { bar_length, bars } = room.value.playing
    const order = playedRange(bars, picked.value)
    currentRange = player.state.loop ? order : { from: Math.floor(at / bar_length), to: bars.length }
    // Allow a tenth of a second early, and a third late: sound cards add delay of their own.
    const perSecond = (room.value.tune.tempo * player.state.pace) / 6000
    listener = new Listener(notesOf(currentRange.from, currentRange.to), ear.hertzPerBin(), { early: 0.1 * perSecond, late: 0.33 * perSecond }, room.value.playing.under)
    listeningFrom = currentRange.from
  }
  const spectrum = ear.spectrum()
  if (spectrum) listener.hear({ at, spectrum })
})

player.onPass((pass) => {
  if (!room.value) return
  const { bars } = room.value.playing
  const done = { bars: [...new Set(bars.slice(pass.from, pass.to))], pace: pass.pace }
  if (!ear.state.open || !listener || listeningFrom !== pass.from) {
    unjudged.value = done
    return
  }
  const lost = listener.missed()
  const clean = listener.isClean
  const total = listener.heard.size + lost.length
  missed.value = new Set(lost.map((n) => n.index))
  const { bar_length } = room.value.playing
  const lostBars = [...new Set(lost.map((n) => bars[Math.floor(n.at / bar_length + 1e-6)]!))].sort((a, b) => a - b)
  listener = null
  const where = lostBars.slice(0, 4).map((b) => b + 1).join(', ') + (lostBars.length > 4 ? ' and more' : '')
  verdict.value = clean
    ? `Clean. Heard ${total - lost.length} of ${total} notes.`
    : `Heard ${total - lost.length} of ${total} notes. Look at ${lostBars.length === 1 ? 'bar' : 'bars'} ${where}.`
  void settle(done, clean, lostBars)
})

async function settle(pass: { bars: number[]; pace: number }, clean: boolean, missedBars: number[] = []) {
  unjudged.value = null
  try {
    const next = await api.recordPass(props.tune.id, playerOf(props.instrument, level.value), { ...pass, clean, missed: missedBars })
    emit('progress', next)
    if (clean && pass.pace < 100) {
      setPace(pass.pace + 10)
      if (!ear.state.open) verdict.value = `Clean at ${pass.pace}%. Now ${player.state.pace}%.`
    } else if (clean) {
      verdict.value = `Clean at full tempo. ${plural(pass.bars.length, 'bar is', 'bars are')} laid.`
    } else if (!ear.state.open) {
      verdict.value = player.state.pace > 50 ? 'Once more. Slowing down helps.' : 'Once more.'
    }
  } catch (e) {
    trouble.value = messageOf(e)
  }
}

const judge = (clean: boolean) => {
  const pass = unjudged.value
  if (!pass) return
  // Without the microphone we only know that something in these bars went wrong if it was a short loop.
  void settle(pass, clean, !clean && pass.bars.length <= 2 ? pass.bars : [])
}

// --- What to work on ---------------------------------------------------------------------------------------

const worthLooping = computed(() => {
  if (!room.value) return []
  const troubled = Object.entries(props.progress?.missed ?? {})
    .sort((a, b) => b[1] - a[1])
    .slice(0, 3)
    .map(([bar, count]) => ({ bar: Number(bar), reason: `Missed ${plural(count, 'time')}` }))
  const hard = room.value.hard_bars.filter((h) => !troubled.some((t) => t.bar === h.bar))
  return [...troubled, ...hard].slice(0, 4)
})

const moved = computed(() => {
  const fit = room.value?.fit
  if (!fit) return ''
  if (fit.folded) return `${plural(fit.folded, 'note')} moved by an octave, because the tune is wider than the ${props.instrument.name.toLowerCase()}.`
  if (!fit.semitones) return ''
  const amount = Math.abs(fit.semitones)
  const size = amount % 12 === 0 ? plural(amount / 12, 'octave') : plural(amount, 'semitone')
  return `Moved ${fit.semitones > 0 ? 'up' : 'down'} ${size} to suit the ${props.instrument.name.toLowerCase()}.`
})

const status = computed(() => {
  if (player.state.loading) return 'Tuning up…'
  if (player.state.counting) return 'Counting in…'
  return ear.state.error || player.state.error || verdict.value
})

// --- Keyboard ----------------------------------------------------------------------------------------------

function onKey(event: KeyboardEvent) {
  if (event.ctrlKey || event.metaKey || event.altKey) return
  const target = event.target as HTMLElement
  const key = event.key.toLowerCase()
  // A slider only needs the arrows, so the rest still works right after setting a volume.
  const slider = target.matches('input[type=range]') && !key.startsWith('arrow')
  if (target.closest('input, textarea, select') && !slider) return
  if (key === ' ' && target.closest('button, a, [role=tab]')) return
  const actions: Record<string, () => void> = {
    ' ': togglePlay,
    l: toggleLoop,
    m: () => (player.state.parts.melody = !player.state.parts.melody),
    b: () => (player.state.parts.backing = !player.state.parts.backing),
    k: () => (player.state.parts.click = !player.state.parts.click),
    arrowleft: () => setPace(player.state.pace - 10),
    arrowright: () => setPace(player.state.pace + 10),
    escape: () => pick(null),
  }
  const action = actions[key]
  if (!action) return
  event.preventDefault()
  action()
}
onMounted(() => window.addEventListener('keydown', onKey))
onBeforeUnmount(() => window.removeEventListener('keydown', onKey))

async function printScore() {
  view.value = 'score'
  await nextTick()
  // Give the score a moment to draw before the print window takes over.
  window.setTimeout(() => window.print(), 600)
}

async function savePdf() {
  try {
    const file = await api.file({ tune: props.tune, instrument: props.instrument.id, hand: hand.value, level: level.value }, 'pdf')
    saveFile(file, `${props.tune.id}.pdf`)
  } catch (e) {
    trouble.value = messageOf(e)
  }
}
</script>

<template>
  <section aria-label="Practice">
    <div class="wrap tools no-print">
      <div class="choices" role="group" aria-label="Show the tune as">
        <button class="choice" type="button" :aria-pressed="view === 'tiles'" @click="view = 'tiles'">Tiles</button>
        <button class="choice" type="button" :aria-pressed="view === 'score'" @click="view = 'score'">Score</button>
      </div>
      <div class="choices" role="group" aria-label="Level">
        <button class="choice" type="button" :aria-pressed="level === 'basic'" title="The melody alone" @click="level = 'basic'">Basic</button>
        <button
          class="choice"
          type="button"
          :aria-pressed="level === 'intermediate'"
          :disabled="!tune.chords.length"
          :title="tune.chords.length ? 'With a bass and easy chords, in one hand pose for as long as possible' : 'This tune has no chords yet. Add some in the Workshop.'"
          @click="level = 'intermediate'"
        >
          Intermediate
        </button>
      </div>
      <label class="tick">
        <input type="checkbox" :checked="hand === 'home'" @change="hand = hand === 'home' ? 'free' : 'home'" />
        Stay in first position
      </label>
      <div v-if="worthLooping.length" class="worth">
        <span>Worth looping</span>
        <button v-for="h in worthLooping" :key="h.bar" type="button" class="choice" @click="drill(h.bar)">
          <b>Bar {{ h.bar + 1 }}</b> {{ h.reason }}
        </button>
      </div>
      <button type="button" class="print" @click="canPrint ? savePdf() : printScore()">
        <img src="/art/icon-print.webp" alt="" />{{ canPrint ? 'Save PDF' : 'Print' }}
      </button>
    </div>

    <PracticeBand
      v-if="room"
      v-model:background="background"
      class="no-print"
      :tune="tune"
      :fitted="room.tune"
      :instrument="instrument"
      :extras="extras"
      @chosen="player.state.parts.backing = true"
    />

    <p v-if="trouble" class="wrap"><span class="trouble" role="alert">{{ trouble }}</span></p>

    <div v-if="room" class="stage on-lapis" :class="{ paper: view === 'score' }">
      <div class="wrap">
        <div class="legend no-print">
          <template v-if="view === 'tiles'">
            <span><i class="open" />Open string</span>
            <span><i class="index" />Index</span>
            <span><i class="middle" />Middle</span>
            <span><i class="ring" />Ring</span>
            <span><i class="little" />Little finger</span>
            <span v-if="room.under.length"><i class="under" />Narrow: bass and chords, held as long as they are drawn</span>
          </template>
          <span v-if="moved" class="moved">{{ moved }}</span>
        </div>
        <TileFloor
          v-if="view === 'tiles'"
          :room="room"
          :instrument="instrument"
          :picked="picked"
          :best="progress?.best ?? {}"
          :missed="missed"
          :position="player.position"
          @pick="pick"
        />
        <ScoreView v-else :room="room" :instrument="instrument" :picked="picked" :position="player.position" @pick="pick" />
        <div v-if="Object.keys(room.shapes).length" class="shapes no-print">
          <h3>Chords in this tune</h3>
          <div>
            <ChordShape v-for="(shape, symbol) in room.shapes" :key="symbol" :symbol="String(symbol)" :shape="shape" :title="chordName(String(symbol))" />
          </div>
        </div>
      </div>
    </div>

    <DeckBar v-if="room">
      <template #status>
        <span>{{ status }}</span>
        <span v-if="picked" class="range">
          {{ player.state.loop ? barsText(picked) : `From bar ${picked.from + 1}` }}
          <button type="button" class="link" @click="pick(null)">Whole tune</button>
        </span>
        <span v-else-if="!status">Press a bar to start there, or drag across a few.</span>
      </template>
      <div class="group">
        <StoneKey
          large
          :icon="player.state.playing || player.state.loading ? 'pause' : 'play'"
          :label="player.state.playing || player.state.loading ? 'Stop' : 'Play'"
          hint="Play or stop (space)"
          @click="togglePlay"
        />
        <StoneKey icon="loop" label="Loop" hint="Repeat the picked bars (L)" :pressed="player.state.loop" @click="toggleLoop" />
      </div>
      <TempoLadder :pace="player.state.pace" :bpm="felt(room.tune)" @pace="setPace" />
      <div class="group" role="group" aria-label="Parts">
        <PartKey
          v-for="part in parts"
          :key="part.stem"
          v-model:on="player.state.parts[part.stem]"
          v-model:volume="player.state.volumes[part.stem]"
          :icon="part.stem"
          :label="part.label"
          :hint="part.hint"
        />
      </div>
      <div class="group">
        <StoneKey icon="listen" label="Listen to me" hint="Mark the notes you miss, using the microphone" :pressed="ear.state.open" @click="toggleEar" />
        <template v-if="!ear.state.open">
          <StoneKey icon="clean" label="Clean pass" hint="That pass was right" :disabled="!unjudged" @click="judge(true)" />
          <StoneKey icon="again" label="Again" hint="That pass needs more work" :disabled="!unjudged" @click="judge(false)" />
        </template>
        <p v-else class="tip">Wear headphones, so only you are heard.</p>
      </div>
    </DeckBar>
  </section>
</template>

<style scoped>
.tools {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px 26px;
  padding-block: 14px;
}

.tick {
  display: flex;
  align-items: center;
  gap: 9px;
  min-height: 44px;
  cursor: pointer;
}

.tick input {
  width: 22px;
  height: 22px;
  margin: 0;
  accent-color: var(--lapis);
}

.worth {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 5px;
}

.worth > span {
  margin-right: 6px;
}

.print {
  display: flex;
  align-items: center;
  gap: 6px;
  min-height: 44px;
  margin-left: auto;
  font-weight: 700;
}

.print:hover {
  text-decoration: underline;
}

.print img {
  width: 38px;
  height: 38px;
}

.stage {
  padding-block: 18px 40px;
}

.legend {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 20px;
  min-height: 28px;
  margin-bottom: 14px;
  font-size: 0.92rem;
}

.legend i {
  display: inline-block;
  width: 17px;
  height: 17px;
  margin-right: 7px;
  vertical-align: -3px;
  clip-path: var(--cut-a);
}

.legend .under {
  height: 9px;
  vertical-align: 1px;
  background: var(--stone-lit);
  opacity: 0.8;
}

.open {
  background: var(--stone-lit);
}

.index {
  background: var(--gold);
}

.middle {
  background: var(--malachite);
}

.ring {
  background: var(--coral);
}

.little {
  background: var(--sky);
}

.moved {
  margin-left: auto;
  color: #c3cfec;
}

.shapes {
  margin-top: 34px;
}

.shapes > div {
  display: flex;
  flex-wrap: wrap;
  gap: 14px 30px;
  margin-top: 10px;
}

.range {
  color: var(--gold);
  font-weight: 700;
}

.range .link {
  margin-left: 10px;
  color: var(--stone-lit);
}

.tip {
  max-width: 13ch;
  margin-left: 6px;
  font-size: 0.86rem;
  line-height: 1.2;
}

@media (max-width: 760px) {
  .worth {
    flex-wrap: nowrap;
    max-width: 100%;
    overflow-x: auto;
    white-space: nowrap;
  }

  .worth .choice {
    flex: none;
  }

  .print {
    margin-left: 0;
  }
}

@media print {
  .stage {
    padding: 0;
    background: none;
  }
}
</style>

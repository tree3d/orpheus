<script setup lang="ts">
import type { Level, Progress, Tune } from '~/utils/types'
import { api, messageOf } from '~/utils/api'
import { barCount } from '~/utils/time'
import { felt, keyName, originName, playerOf, plural, tuning, tuningNote } from '~/utils/words'

const TABS = [
  { id: 'practice', name: 'Practice' },
  { id: 'workshop', name: 'Workshop' },
  { id: 'recordings', name: 'Recordings' },
] as const

const route = useRoute()
const router = useRouter()
const id = String(route.params.id)
const { instruments, instrument, chosen, ready } = useInstruments()
const extras = useExtras()
const tune = shallowRef<Tune | null>(null)
const progress = shallowRef<Progress | null>(null)
const trouble = ref('')
const wanted = useLocalStorage<Level>('orpheus-level', 'basic')
// Chords are what the intermediate level is made from.
const level = computed({ get: () => (tune.value?.chords.length ? wanted.value : 'basic'), set: (l) => (wanted.value = l) })

const tab = computed({
  get: () => TABS.find((t) => t.id === route.query.view)?.id ?? 'practice',
  set: (view) => void router.replace({ query: view === 'practice' ? {} : { view } }),
})

onMounted(async () => {
  try {
    const [found] = await Promise.all([api.tune(id), ready])
    tune.value = found
    // A tune with nothing in it yet can only be worked on.
    if (!found.melody.length) tab.value = 'workshop'
  } catch (e) {
    trouble.value = messageOf(e)
  }
})

async function loadProgress() {
  if (!instrument.value) return
  const who = () => playerOf(instrument.value!, level.value)
  const on = who()
  const found = await api.progress(id, on).catch(() => null)
  if (on === who()) progress.value = found
}
watch([instrument, tune, level], loadProgress)

const laid = computed(() => Object.values(progress.value?.best ?? {}).filter((p) => p >= 100).length)
useHead({ title: () => (tune.value ? `${tune.value.title}, Orpheus` : 'Orpheus') })
</script>

<template>
  <main>
    <div v-if="trouble" class="wrap missing">
      <h1>This tune won't open</h1>
      <p>{{ trouble }} <NuxtLink to="/" class="link">Back to your tunes</NuxtLink></p>
    </div>
    <template v-else-if="tune && instrument">
      <div class="wrap top no-print">
        <BeastMedallion :beast="tune.beast" :bars="barCount(tune)" :best="progress?.best ?? {}" />
        <div class="title">
          <h1>{{ tune.title }}</h1>
          <p>
            {{ keyName(tune.key) }}, {{ tune.metre.join('/') }}, {{ felt(tune) }} beats a minute. {{ originName(tune) }}.
            <span class="soft">{{ laid }} of {{ plural(barCount(tune), 'bar') }} laid on {{ instrument.name.toLowerCase() }}.</span>
          </p>
          <div class="choices" role="tablist" aria-label="Rooms">
            <button v-for="t in TABS" :key="t.id" type="button" role="tab" class="choice" :aria-selected="tab === t.id" @click="tab = t.id">{{ t.name }}</button>
          </div>
        </div>
        <div class="choose">
          <div class="instruments" role="group" aria-label="Instrument">
            <button v-for="i in instruments" :key="i.id" type="button" :aria-pressed="i.id === instrument.id" @click="chosen = i.id">
              <img :src="`/art/instrument-${i.id}.webp`" alt="" />
              <span class="kind">{{ i.name }}</span>
              <span class="tuning">{{ tuning(i).join(' ') }}</span>
            </button>
          </div>
          <p class="soft">{{ tuningNote(instrument) }}</p>
        </div>
      </div>
      <h1 class="print-title">{{ tune.title }}</h1>

      <PracticeRoom v-if="tab === 'practice'" v-model:level="level" :tune="tune" :instrument="instrument" :progress="progress" :extras="extras" @progress="progress = $event" />
      <TuneWorkshop v-else-if="tab === 'workshop'" :tune="tune" :instrument="instrument" :has-progress="!!progress?.passes" @saved="tune = $event" @removed="router.push('/')" />
      <TuneRecordings v-else v-model:level="level" :tune="tune" :instrument="instrument" :instruments="instruments" :extras="extras" />
    </template>
  </main>
</template>

<style scoped>
.top {
  display: grid;
  grid-template-columns: 158px 1fr auto;
  align-items: center;
  gap: 16px 36px;
  padding-block: 26px 14px;
}

.title {
  display: grid;
  gap: 10px;
}

.title .choices {
  margin-top: 6px;
}

.instruments {
  display: flex;
  gap: 5px;
}

.choose p {
  margin-top: 8px;
  font-size: 0.92rem;
}

.instruments button {
  display: flex;
  flex-direction: column;
  align-items: center;
  width: 92px;
  font-size: 0.86rem;
  font-weight: 500;
  line-height: 1.1;
}

.kind {
  flex: 1;
}

.tuning {
  margin-top: 4px;
  white-space: nowrap;
}

.instruments img {
  display: block;
  width: 100%;
  height: 116px;
  margin-bottom: 5px;
  object-fit: cover;
  clip-path: var(--cut-a);
  filter: grayscale(0.85) opacity(0.65);
  transition: filter 0.2s;
}

.instruments button:hover img {
  filter: none;
}

.instruments [aria-pressed='true'] {
  font-weight: 700;
}

.instruments [aria-pressed='true'] img {
  filter: none;
  border-bottom: 7px solid var(--gold);
}

.missing {
  padding-block: 60px;
}

.print-title {
  display: none;
}

@media (max-width: 1080px) {
  .top {
    grid-template-columns: 110px 1fr;
  }

  .choose {
    grid-column: 1 / -1;
  }

  .instruments img {
    height: 74px;
  }
}

@media (max-width: 560px) {
  .top {
    grid-template-columns: 66px 1fr;
    align-items: start;
    gap: 14px 24px;
    padding-top: 20px;
  }

  .title .choices {
    grid-column: 1 / -1;
    margin-left: -90px;
  }

  .top h1 {
    font-size: 2.2rem;
  }
}

@media print {
  .print-title {
    display: block;
    margin-bottom: 10mm;
    text-align: center;
  }
}
</style>

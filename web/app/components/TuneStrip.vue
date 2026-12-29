<script setup lang="ts">
// The shape of a tune at a glance: every note a tile, high notes high, and quiet notes dim.
import { toNumber, barCount, loudness } from '~/utils/time'
import type { Tune } from '~/utils/types'

const props = defineProps<{ tune: Tune }>()

const HEIGHT = 100
const bar = computed(() => (props.tune.metre[0] * 4) / props.tune.metre[1])
const length = computed(() => bar.value * barCount(props.tune))
const notes = computed(() => {
  const pitches = props.tune.melody.map((n) => n.pitch)
  const [low, high] = [Math.min(...pitches), Math.max(...pitches)]
  const row = HEIGHT / Math.max(high - low + 1, 12)
  const tonic = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 }[props.tune.key.tonic[0]!]!
  const shift = props.tune.key.tonic.endsWith('#') ? 1 : props.tune.key.tonic.endsWith('b') ? -1 : 0
  const loud = loudness(props.tune)
  return props.tune.melody.map((n) => ({
    light: 0.38 + 0.62 * loud(toNumber(n.at)),
    x: toNumber(n.at),
    width: toNumber(n.dur),
    y: (high - n.pitch) * row,
    height: row,
    home: (n.pitch - tonic - shift + 120) % 12 === 0,
  }))
})
</script>

<template>
  <svg class="strip" :viewBox="`0 0 ${length} ${HEIGHT}`" preserveAspectRatio="none" role="img" :aria-label="`The shape of ${tune.title}`">
    <line v-for="i in Math.floor(length / bar)" :key="i" :x1="i * bar" :x2="i * bar" y1="0" :y2="HEIGHT" />
    <rect
      v-for="(n, i) in notes"
      :key="i"
      :x="n.x + 0.04"
      :y="n.y + 0.6"
      :width="Math.max(n.width - 0.08, 0.05)"
      :height="n.height - 1.2"
      :class="{ home: n.home }"
      :opacity="n.light"
    />
  </svg>
</template>

<style scoped>
.strip {
  display: block;
  width: 100%;
  height: 100%;
}

line {
  stroke: var(--lapis-lit);
  stroke-width: 1;
  vector-effect: non-scaling-stroke;
}

rect {
  fill: var(--sky);
}

.home {
  fill: var(--gold);
}
</style>

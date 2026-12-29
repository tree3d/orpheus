<script setup lang="ts">
// The marks for loud and quiet in one bar. A hairpin over several bars has a piece in each.
import type { EngravedBar } from '~/utils/types'

const props = defineProps<{
  bar: EngravedBar
  /** Where a moment of the bar is, as a percentage of this strip. */
  place: (at: number) => number
}>()

/** Room for the letters, which the hairpin mustn't cross. */
const LETTERS = 24
const pieces = computed(() =>
  props.bar.swells.map(({ from, to, open }) => ({
    open,
    after: props.bar.dynamics.some((d) => Math.abs(d.at - from) < 1e-6) ? LETTERS : 0,
    left: props.place(from),
    width: props.place(to) - props.place(from),
  })),
)
</script>

<template>
  <div class="loudness">
    <svg
      v-for="(p, i) in pieces"
      :key="i"
      viewBox="0 0 100 14"
      preserveAspectRatio="none"
      aria-hidden="true"
      :style="{ left: `calc(${p.left}% + ${p.after}px)`, width: `calc(${p.width}% - ${p.after}px)` }"
    >
      <path :d="`M0 ${7 - p.open[0] * 5.5} L100 ${7 - p.open[1] * 5.5} M0 ${7 + p.open[0] * 5.5} L100 ${7 + p.open[1] * 5.5}`" />
    </svg>
    <span v-for="d in bar.dynamics" :key="d.at" :style="{ left: `${place(d.at)}%` }">{{ d.mark }}</span>
  </div>
</template>

<style scoped>
.loudness {
  position: relative;
  height: 20px;
}

span {
  position: absolute;
  top: -1px;
  font-family: Georgia, 'Times New Roman', serif;
  font-size: 1.05rem;
  font-style: italic;
  font-weight: 700;
  line-height: 20px;
}

svg {
  position: absolute;
  top: 3px;
  height: 14px;
}

path {
  fill: none;
  stroke: currentcolor;
  stroke-width: 1.5;
  vector-effect: non-scaling-stroke;
}
</style>

<script setup lang="ts">
import { chordName } from '~/utils/words'

// String 1 is first in the data; drawn on the right, as the player sees the neck.
const props = defineProps<{ symbol: string; shape: (number | null)[] }>()
const strings = computed(() => [...props.shape].reverse())
const pressed = computed(() => strings.value.filter((f): f is number => !!f))
const start = computed(() => (Math.max(0, ...pressed.value) <= 4 ? 1 : Math.min(...pressed.value)))
const spoken = computed(() => strings.value.map((f) => f ?? 'x').join(' '))
</script>

<template>
  <figure>
    <figcaption>{{ chordName(symbol) }}</figcaption>
    <div class="neck" role="img" :aria-label="`Frets from the lowest string: ${spoken}`" :style="{ '--strings': strings.length }">
      <span v-for="(fret, s) in strings" :key="`top${s}`" class="top">{{ fret === null ? '×' : fret === 0 ? '○' : '' }}</span>
      <template v-for="row in 4" :key="row">
        <span v-for="(fret, s) in strings" :key="`${row}-${s}`" class="cell" :class="{ on: fret === start + row - 1 }" />
      </template>
    </div>
    <small v-if="start > 1">from fret {{ start }}</small>
  </figure>
</template>

<style scoped>
figure {
  display: grid;
  justify-items: center;
  align-content: start;
  gap: 2px;
  margin: 0;
}

figcaption {
  font-weight: 700;
}

.neck {
  display: grid;
  grid-template-columns: repeat(var(--strings), 15px);
  gap: 2px;
}

.top {
  height: 17px;
  font-size: 0.8rem;
  line-height: 17px;
  text-align: center;
}

.cell {
  height: 17px;
  background: var(--lapis-lit);
}

.cell.on {
  background: var(--gold);
}
</style>

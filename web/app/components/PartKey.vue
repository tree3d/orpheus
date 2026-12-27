<script setup lang="ts">
// One part of the music: its key switches it on and off, and the slider under it sets how loud it is, down to nothing.
defineProps<{ icon: string; label: string; hint?: string }>()
const on = defineModel<boolean>('on', { required: true })
const volume = defineModel<number>('volume', { required: true })

function toggle() {
  // Someone who slid it down to nothing wants to hear it again, not a whisper.
  if (!on.value && volume.value < 0.25) volume.value = 1
  on.value = !on.value
}

function slide(event: Event) {
  const to = Number((event.target as HTMLInputElement).value)
  on.value = to > 0
  if (to > 0) volume.value = to
}
</script>

<template>
  <div class="part">
    <StoneKey :icon="icon" :label="label" :hint="hint" :pressed="on" @click="toggle" />
    <input
      type="range"
      min="0"
      max="1.5"
      step="0.05"
      :value="on ? volume : 0"
      :aria-label="`Volume of the ${label.toLowerCase()}`"
      :aria-valuetext="on ? `${Math.round(volume * 100)}%` : 'Muted'"
      :title="`Volume of the ${label.toLowerCase()}`"
      @input="slide"
    />
  </div>
</template>

<style scoped>
.part {
  display: grid;
  justify-items: stretch;
  width: 88px;
}

/* No two stones beside each other are cut alike. */
.part:nth-child(even) :deep(.key) {
  clip-path: var(--cut-b);
}

input::-webkit-slider-thumb {
  width: 18px;
  height: 24px;
  margin-top: -6px;
}

input::-moz-range-thumb {
  width: 14px;
  height: 20px;
}
</style>

<script setup lang="ts">
// A control: one animal on one pale stone, always with its name. A key that can be off goes grey and sinks.
withDefaults(defineProps<{ icon: string; label: string; pressed?: boolean; hint?: string; disabled?: boolean; large?: boolean; urgent?: boolean }>(), {
  // Without this Vue reads a missing `pressed` as false, and plain keys would look switched off.
  pressed: undefined,
})
</script>

<template>
  <button type="button" class="key" :class="{ large, urgent }" :aria-pressed="pressed" :title="hint" :disabled="disabled">
    <img :src="`/art/icon-${icon}.webp`" alt="" draggable="false" />
    <span>{{ label }}</span>
  </button>
</template>

<style scoped>
.key {
  display: grid;
  justify-items: center;
  align-content: center;
  gap: 1px;
  min-width: 78px;
  min-height: 78px;
  padding: 5px 8px 6px;
  clip-path: var(--cut-a);
  background: var(--stone-lit);
  color: var(--ink);
  font-size: 0.86rem;
  font-weight: 700;
  line-height: 1.1;
  transition: background 0.15s;
}

.key:nth-child(even) {
  clip-path: var(--cut-b);
}

.key:nth-child(3n) {
  clip-path: var(--cut-c);
}

.key:hover:not(:disabled) {
  background: #fff;
}

.key:active:not(:disabled) {
  background: var(--gold);
}

.key:focus-visible {
  outline: 3px solid var(--lapis-lit);
  outline-offset: -6px;
}

.key img {
  width: 46px;
  height: 46px;
  transition: filter 0.2s;
}

.large {
  min-width: 104px;
}

.large img {
  width: 54px;
  height: 54px;
}

.urgent:not(:disabled) {
  background: var(--gold);
}

.key[aria-pressed='true'] {
  background: linear-gradient(var(--gold) 0 7px, var(--stone-lit) 7px);
}

.key[aria-pressed='false'],
.key:disabled {
  background: var(--stone-dim);
  color: var(--ink-soft);
}

.key[aria-pressed='false'] img,
.key:disabled img {
  filter: grayscale(1) opacity(0.6);
}
</style>

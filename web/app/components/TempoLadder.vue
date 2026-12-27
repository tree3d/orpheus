<script setup lang="ts">
// Six steps from half speed up to full. A clean pass climbs one.
defineProps<{ pace: number; bpm: number }>()
const emit = defineEmits<{ pace: [pace: number] }>()
const RUNGS = [50, 60, 70, 80, 90, 100]
</script>

<template>
  <div class="ladder" role="group" aria-label="Tempo">
    <StoneKey icon="slower" label="Slower" hint="Slower (left arrow)" :disabled="pace <= RUNGS[0]!" @click="emit('pace', pace - 10)" />
    <div class="rungs">
      <button
        v-for="rung in RUNGS"
        :key="rung"
        type="button"
        :class="{ on: rung <= pace }"
        :style="{ height: `${26 + (rung - 50) * 0.95}px` }"
        :aria-pressed="rung === pace"
        :aria-label="`${rung}% of full tempo`"
        @click="emit('pace', rung)"
      />
      <p>
        <b>{{ pace }}%</b> {{ Math.round((bpm * pace) / 100) }} beats a minute
      </p>
    </div>
    <StoneKey icon="faster" label="Faster" hint="Faster (right arrow)" :disabled="pace >= 100" @click="emit('pace', pace + 10)" />
  </div>
</template>

<style scoped>
.ladder {
  display: flex;
  gap: 5px;
}

.rungs {
  display: grid;
  grid-template: 1fr auto / repeat(6, 32px);
  align-items: end;
  gap: 2px 3px;
}

.rungs button {
  position: relative;
  max-height: 58px;
  background: var(--lapis-lit);
  clip-path: var(--cut-a);
}

.rungs button.on {
  background: var(--malachite);
}

.rungs button[aria-pressed='true'] {
  background: var(--gold);
}

.rungs button:hover {
  filter: brightness(1.15);
}

p {
  grid-column: 1 / -1;
  font-size: 0.8rem;
  line-height: 1.2;
  text-align: center;
  white-space: nowrap;
}
</style>

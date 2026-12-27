<script setup lang="ts">
// The bar of keys along the bottom of a room. Always within reach, like the instrument itself.
</script>

<template>
  <div class="deck on-lapis no-print">
    <div class="status" role="status"><slot name="status" /></div>
    <div class="keys"><slot /></div>
  </div>
</template>

<style scoped>
.deck {
  position: sticky;
  bottom: 0;
  z-index: 5;
  padding: 8px var(--gutter) 12px;
  background-color: var(--lapis-deep);
  background-blend-mode: multiply;
  box-shadow: 0 -4px 0 var(--gold);
}

.status {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 0 18px;
  min-height: 28px;
  padding-bottom: 4px;
  font-size: 0.98rem;
}

.keys {
  display: flex;
  align-items: start;
  justify-content: safe center;
  gap: 26px;
  overflow-x: auto;
}

:slotted(.group) {
  display: flex;
  flex: none;
  align-items: start;
  gap: 5px;
}

@media (max-width: 760px) {
  .keys {
    gap: 12px;
    justify-content: start;
  }
}
</style>

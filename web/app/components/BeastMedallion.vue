<script setup lang="ts">
// A tune's animal. Each bar owns a wedge of the circle, and its tiles are laid as that bar gets up to speed.
// Until then only a faint underdrawing shows, as on an unfinished floor.
const props = defineProps<{ beast: string; bars?: number; best?: Record<string, number> }>()

const CELLS = 34
const canvas = useTemplateRef('canvas')
const src = computed(() => `/art/beast-${props.beast}.webp`)
const unfinished = computed(() => props.bars !== undefined)

interface Cell {
  x: number
  y: number
  turn: number
  luck: number
}

const cells: Cell[] = []
for (let y = 0; y < CELLS; y++) {
  for (let x = 0; x < CELLS; x++) {
    const [dx, dy] = [x + 0.5 - CELLS / 2, y + 0.5 - CELLS / 2]
    if (Math.hypot(dx, dy) > CELLS / 2 + 0.6) continue
    const turn = (Math.atan2(dx, -dy) / (2 * Math.PI) + 1) % 1
    const luck = Math.abs(Math.sin(x * 127.1 + y * 311.7) * 43758.5453) % 1
    cells.push({ x, y, turn, luck })
  }
}

let picture: HTMLImageElement | null = null

function lay() {
  const ctx = canvas.value?.getContext('2d')
  if (!ctx || !picture || !props.bars) return
  const size = ctx.canvas.width
  const cell = size / CELLS
  const part = picture.naturalWidth / CELLS
  ctx.clearRect(0, 0, size, size)
  for (const { x, y, turn, luck } of cells) {
    const pace = props.best?.[Math.floor(turn * props.bars)] ?? 0
    if (luck * 100 >= pace) continue
    ctx.drawImage(picture, x * part, y * part, part, part, x * cell, y * cell, cell + 0.5, cell + 0.5)
  }
}

watch(
  [src, () => props.bars, () => props.best],
  async () => {
    if (!unfinished.value) return
    const next = new Image()
    next.src = src.value
    await next.decode().catch(() => {})
    if (!next.src.endsWith(src.value)) return
    picture = next
    lay()
  },
  { immediate: true, deep: true },
)
onMounted(lay)
</script>

<template>
  <span class="medallion" :class="{ unfinished }">
    <img :src="src" alt="" draggable="false" />
    <canvas v-if="unfinished" ref="canvas" width="476" height="476" aria-hidden="true" />
  </span>
</template>

<style scoped>
.medallion {
  position: relative;
  display: block;
  aspect-ratio: 1;
  overflow: hidden;
  border-radius: 50%;
  background: var(--stone-lit);
  box-shadow:
    0 0 0 5px var(--stone-lit),
    0 0 0 9px var(--lapis);
}

img,
canvas {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
}

.unfinished img {
  filter: grayscale(1) invert(1) contrast(0.75) brightness(1.18);
  opacity: 0.55;
}
</style>

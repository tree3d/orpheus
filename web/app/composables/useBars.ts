import type { BarRange } from '~/utils/range'
import type { EngravedBar } from '~/utils/types'

/** Bars in lines of up to `perRow`, with every section starting a new line, except after an opening upbeat. */
export function rowsOf(bars: Pick<EngravedBar, 'first_in_section'>[], perRow: number): number[][] {
  const rows: number[][] = []
  bars.forEach((bar, i) => {
    const afterUpbeat = i === 1 && perRow > 1
    if ((bar.first_in_section && !afterUpbeat) || rows.at(-1)!.length >= perRow) rows.push([])
    rows.at(-1)!.push(i)
  })
  return rows
}

/** Four bars to a line shows the phrases best; narrower pages get two or one. */
export function usePerRow(element: Readonly<Ref<HTMLElement | null>>) {
  const perRow = ref(4)
  const width = ref(0)
  let watcher: ResizeObserver | null = null
  onMounted(() => {
    watcher = new ResizeObserver(([entry]) => {
      width.value = entry!.contentRect.width
      perRow.value = width.value > 940 ? 4 : width.value > 480 ? 2 : 1
    })
    watcher.observe(element.value!)
  })
  onBeforeUnmount(() => watcher?.disconnect())
  return { perRow, width }
}

/** Press on a bar and drag to another to pick everything between. */
export function useBarPicking(pick: (range: BarRange) => void) {
  const anchor = ref<number | null>(null)
  const extend = (bar: number) => {
    if (anchor.value !== null) pick({ from: Math.min(anchor.value, bar), to: Math.max(anchor.value, bar) })
  }
  const release = () => (anchor.value = null)
  onMounted(() => window.addEventListener('pointerup', release))
  onBeforeUnmount(() => window.removeEventListener('pointerup', release))
  return {
    press(bar: number, event: PointerEvent) {
      if (event.button !== 0) return
      anchor.value = bar
      extend(bar)
    },
    extend,
  }
}

/** Calls back every frame while the component is alive. */
export function useEveryFrame(step: () => void) {
  let frame = 0
  const run = () => {
    step()
    frame = requestAnimationFrame(run)
  }
  onMounted(run)
  onBeforeUnmount(() => cancelAnimationFrame(frame))
}

/** Keeps the line being played in view, without fighting someone who is scrolling. */
export function keepInView(element: HTMLElement) {
  const box = element.getBoundingClientRect()
  if (box.top > 60 && box.bottom < window.innerHeight - 190) return
  const calm = window.matchMedia('(prefers-reduced-motion: reduce)').matches
  window.scrollBy({ top: box.top - window.innerHeight * 0.3, behavior: calm ? 'auto' : 'smooth' })
}

/** Written bars a player has picked, both ends included. */
export interface BarRange {
  from: number
  to: number
}

/**
 * Where picked bars fall in playing order, as played bars with the end left out.
 * Starts at the first time through; picking a second ending therefore includes the repeat that leads to it.
 */
export function playedRange(order: number[], picked: BarRange | null): { from: number; to: number } {
  if (!picked) return { from: 0, to: order.length }
  const from = Math.max(0, order.indexOf(picked.from))
  const to = order.indexOf(picked.to, from)
  return { from, to: (to < 0 ? from : to) + 1 }
}

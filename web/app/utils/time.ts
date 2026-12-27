import type { Fraction, Tune } from './types'

/** Ticks in a quarter note: the finest grid the server accepts, so every time is a whole number of them. */
export const TICKS = 96

export function toNumber(time: Fraction): number {
  const [n, d] = time.split('/').map(Number)
  return n! / (d ?? 1)
}

export function toTicks(time: Fraction): number {
  return Math.round(toNumber(time) * TICKS)
}

export function fromTicks(ticks: number): Fraction {
  let [a, b] = [Math.abs(ticks), TICKS]
  while (b) [a, b] = [b, a % b]
  const [n, d] = [ticks / a, TICKS / a]
  return d === 1 ? `${n}` : `${n}/${d}`
}

export function barTicks(tune: Pick<Tune, 'metre'>): number {
  return (tune.metre[0] * 4 * TICKS) / tune.metre[1]
}

export function barCount(tune: Pick<Tune, 'sections'>): number {
  return tune.sections.reduce((sum, s) => sum + s.bars, 0)
}

export function clock(seconds: number): string {
  const whole = Math.max(0, Math.floor(seconds))
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, '0')}`
}

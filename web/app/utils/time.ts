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

const LEVELS = ['pp', 'p', 'mp', 'mf', 'f', 'ff']

/** How loud each moment is, from 0 for a whisper to 1. A tune without marks is at full strength throughout. */
export function loudness(tune: Pick<Tune, 'dynamics' | 'sections' | 'metre'>): (at: number) => number {
  const end = (barCount(tune) * tune.metre[0] * 4) / tune.metre[1]
  const marks = (tune.dynamics ?? []).map((d) => ({ at: toNumber(d.at), from: LEVELS.indexOf(d.mark) / 5, to: LEVELS.indexOf(d.to ?? d.mark) / 5 }))
  return (at) => {
    const i = marks.findLastIndex((m) => m.at <= at + 1e-6)
    if (i < 0) return 1
    const { at: start, from, to } = marks[i]!
    const until = marks[i + 1]?.at ?? end
    return from + (to - from) * Math.min(1, (at - start) / Math.max(until - start, 1e-6))
  }
}

export function barCount(tune: Pick<Tune, 'sections'>): number {
  return tune.sections.reduce((sum, s) => sum + s.bars, 0)
}

export function clock(seconds: number): string {
  const whole = Math.max(0, Math.floor(seconds))
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, '0')}`
}

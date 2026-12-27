import type { ChordAt, Note, Tune } from './types'
import { barTicks, fromTicks, toTicks } from './time'

/** A melody note in ticks, which the editor can do sums with. */
export interface EditedNote {
  at: number
  dur: number
  pitch: number
}

export const toEdited = (notes: Note[]): EditedNote[] => notes.map((n) => ({ at: toTicks(n.at), dur: toTicks(n.dur), pitch: n.pitch }))
export const fromEdited = (notes: EditedNote[]): Note[] => notes.map((n) => ({ at: fromTicks(n.at), dur: fromTicks(n.dur), pitch: n.pitch }))

/** Puts a note in, trimming or removing whatever it lands on: the melody is one note at a time. */
export function place(notes: EditedNote[], added: EditedNote): EditedNote[] {
  const end = added.at + added.dur
  const rest = notes.flatMap((n) => {
    const nEnd = n.at + n.dur
    if (nEnd <= added.at || n.at >= end) return [n]
    if (n.at < added.at) return [{ ...n, dur: added.at - n.at }]
    if (nEnd > end) return [{ ...n, at: end, dur: nEnd - end }]
    return []
  })
  return [...rest, added].sort((a, b) => a.at - b.at)
}

/** The chords of one bar as text: "G", or "D G" for two that share it. */
export function chordsOfBar(tune: Tune, bar: number): string {
  const length = barTicks(tune)
  const start = bar * length
  return tune.chords
    .filter((c) => toTicks(c.at) < start + length && toTicks(c.at) + toTicks(c.dur) > start)
    .map((c) => c.symbol)
    .join(' ')
}

/** Gives a bar new chords, sharing it evenly between them. */
export function setChords(tune: Tune, bar: number, text: string): ChordAt[] {
  const length = barTicks(tune)
  const [start, end] = [bar * length, (bar + 1) * length]
  const kept = tune.chords.flatMap((c): ChordAt[] => {
    const [from, to] = [toTicks(c.at), toTicks(c.at) + toTicks(c.dur)]
    const parts: [number, number][] = [
      [from, Math.min(to, start)],
      [Math.max(from, end), to],
    ]
    return parts.filter(([a, b]) => b > a).map(([a, b]) => ({ at: fromTicks(a), dur: fromTicks(b - a), symbol: c.symbol }))
  })
  const symbols = text.trim().split(/\s+/).filter(Boolean).slice(0, 4)
  const share = Math.floor(length / Math.max(symbols.length, 1))
  const added = symbols.map((symbol, i): ChordAt => {
    const at = start + i * share
    return { at: fromTicks(at), dur: fromTicks(i === symbols.length - 1 ? end - at : share), symbol }
  })
  return [...kept, ...added].sort((a, b) => toTicks(a.at) - toTicks(b.at))
}
